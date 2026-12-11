//! Tear model test for lab-lib's PortAllocator.
//!
//! The test drives the real allocator through allocate / claim / release
//! sequences over three loopback addresses and asserts, from replies alone,
//! that no address is ever reserved twice without an intervening release.
//! State is the minimum the replies themselves provide: which kind of
//! reservation (1 = bound, 2 = claimed) each address currently holds. A
//! snapshot cannot show a double reservation — the second insert overwrites
//! the first in the allocator's map — so this much reply-derived state is
//! necessary, and no more is kept.
//!
//! An ExternalHold action binds a listener outside the allocator (another
//! process holding the port): allocate must then refuse, claim need not.
//!
//! Run with: tear test tear-models/port-allocator/Cargo.toml --runs 200

use std::net::IpAddr;
use std::net::SocketAddr;
use std::sync::Arc;

use lab_ops_lab_lib::TransportProtocol;
use lab_ops_lab_lib::port::PortAllocator;
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use tear_host::Choice;
use tear_host::Failure;
use tear_host::Host;
use tear_host::HostCtx;
use tear_host::Hosts;
use tear_host::Sent;
use tear_host::Test;
use tear_host::TestInfo;
use tear_host::World;
use tear_host::expect_eq;
use tear_host::serve_tests;

const PORTS: [u16; 3] = [19101, 19102, 19103];

fn addr(idx: usize) -> SocketAddr {
    SocketAddr::new(IpAddr::from([127, 0, 0, 1]), PORTS[idx])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PortAction {
    Allocate { idx: usize, udp: bool },
    Claim { idx: usize },
    Release { idx: usize },
    ReleaseAll,
    ExternalHold { idx: usize },
    ExternalRelease { idx: usize },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reply {
    Ok,
    Err(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snap {
    allocated: Vec<bool>,
    external: Vec<bool>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct PortState {
    held: [i8; 3],
    external: [bool; 3],
}

pub struct AllocApp {
    rt: tokio::runtime::Runtime,
    alloc: Arc<PortAllocator>,
    cache: [bool; 3],
    external: [Option<std::net::TcpListener>; 3],
    skip_claims: bool,
}

impl AllocApp {
    fn open(ctx: &HostCtx) -> Result<Self, Failure> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|e| Failure::assert("open", format!("runtime: {e}")))?;
        Ok(Self {
            rt,
            alloc: Arc::new(PortAllocator::new()),
            cache: [false; 3],
            external: [None, None, None],
            skip_claims: ctx.bug.as_deref() == Some("claim-no-check"),
        })
    }

    fn refresh(&mut self) {
        for (idx, slot) in self.cache.iter_mut().enumerate() {
            *slot = self.rt.block_on(self.alloc.is_allocated(addr(idx)));
        }
    }

    fn apply(&mut self, action: PortAction) -> Reply {
        let reply = match action {
            PortAction::Allocate { idx, udp } => {
                let proto = if udp {
                    TransportProtocol::Udp
                } else {
                    TransportProtocol::Tcp
                };
                match self.rt.block_on(self.alloc.allocate(addr(idx), proto)) {
                    Ok(()) => Reply::Ok,
                    Err(e) => Reply::Err(format!("{e:#}")),
                }
            }
            PortAction::Claim { idx } => {
                if self.skip_claims {
                    // Planted bug (--plant-bug): claim reports success
                    // without reserving the address.
                    Reply::Ok
                } else {
                    match self.rt.block_on(self.alloc.claim(addr(idx))) {
                        Ok(()) => Reply::Ok,
                        Err(e) => Reply::Err(format!("{e:#}")),
                    }
                }
            }
            PortAction::Release { idx } => {
                self.rt.block_on(self.alloc.deallocate(addr(idx)));
                Reply::Ok
            }
            PortAction::ReleaseAll => {
                self.rt.block_on(self.alloc.deallocate_all());
                Reply::Ok
            }
            PortAction::ExternalHold { idx } => {
                if self.external[idx].is_some() {
                    Reply::Err("already held externally".to_owned())
                } else {
                    match std::net::TcpListener::bind(addr(idx)) {
                        Ok(listener) => {
                            self.external[idx] = Some(listener);
                            Reply::Ok
                        }
                        Err(e) => Reply::Err(format!("{e}")),
                    }
                }
            }
            PortAction::ExternalRelease { idx } => {
                self.external[idx] = None;
                Reply::Ok
            }
        };
        self.refresh();
        reply
    }
}

pub struct AllocHost;

impl Host for AllocHost {
    type App = AllocApp;
    type Action = PortAction;
    type Reply = Reply;
    type Snap = Snap;

    fn open(&self, ctx: &HostCtx) -> Result<AllocApp, Failure> {
        AllocApp::open(ctx)
    }

    fn act(
        &self,
        app: &mut AllocApp,
        action: PortAction,
        _ctx: &HostCtx,
    ) -> Result<Reply, Failure> {
        Ok(app.apply(action))
    }

    fn observe(&self, app: &AllocApp, _ctx: &HostCtx) -> Option<Snap> {
        Some(Snap {
            allocated: app.cache.to_vec(),
            external: app.external.iter().map(Option::is_some).collect(),
        })
    }
}

pub struct PortAllocatorTest;

impl Test for PortAllocatorTest {
    type State = PortState;
    type Action = PortAction;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: "port-allocator-reserve".to_owned(),
            description: Some(
                "allocate/claim/release sequences never reserve an address twice".to_owned(),
            ),
            max_steps: Some(12),
            bug: Some("claim-no-check".to_owned()),
            services: None,
            hosts: vec!["ports".to_owned()],
            concurrency: None,
            allow_pending: None,
            processes: None,
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host("ports", AllocHost)
    }

    fn state(&self) -> PortState {
        PortState::default()
    }

    fn choices(&self, _w: &World<'_, PortState>) -> Vec<Choice<PortAction>> {
        let mut choices = Vec::new();
        for idx in 0..PORTS.len() {
            choices.push(Choice::exact(PortAction::Allocate { idx, udp: false }).weight(2));
            choices.push(Choice::exact(PortAction::Allocate { idx, udp: true }));
            choices.push(Choice::exact(PortAction::Claim { idx }).weight(2));
            choices.push(Choice::exact(PortAction::Release { idx }));
            choices.push(Choice::exact(PortAction::ExternalHold { idx }));
            choices.push(Choice::exact(PortAction::ExternalRelease { idx }));
        }
        choices.push(Choice::exact(PortAction::ReleaseAll));
        choices
    }

    fn act(&self, w: &mut World<'_, PortState>, action: PortAction) -> Result<(), Failure> {
        w.send("ports", action);
        Ok(())
    }

    fn reply(
        &self,
        w: &mut World<'_, PortState>,
        sent: &Sent,
        reply: Value,
    ) -> Result<(), Failure> {
        let action: PortAction = sent
            .decode()
            .map_err(|e| Failure::assert("reply-decode", format!("{e}")))?;
        let reply: Reply = serde_json::from_value(reply)
            .map_err(|e| Failure::assert("reply-decode", format!("{e}")))?;
        match (action, &reply) {
            (PortAction::ExternalHold { idx }, Reply::Ok) => {
                if w.state.external[idx] {
                    return Err(Failure::assert(
                        "external-double-hold",
                        format!("address {} held externally twice", addr(idx)),
                    ));
                }
                w.state.external[idx] = true;
            }
            (PortAction::ExternalRelease { idx }, _) => w.state.external[idx] = false,
            (PortAction::Release { idx }, _) => w.state.held[idx] = 0,
            (PortAction::ReleaseAll, _) => w.state.held = [0; 3],
            (PortAction::Allocate { idx, .. }, Reply::Ok)
            | (PortAction::Claim { idx }, Reply::Ok) => {
                let kind = if matches!(action, PortAction::Allocate { .. }) {
                    1
                } else {
                    2
                };
                if matches!(action, PortAction::Allocate { udp: false, .. })
                    && w.state.external[idx]
                {
                    return Err(Failure::assert(
                        "external-holder-ignored",
                        format!(
                            "allocate TCP {} succeeded while another holder owns the port",
                            addr(idx)
                        ),
                    ));
                }
                if w.state.held[idx] != 0 {
                    return Err(Failure::assert(
                        "double-reserve",
                        format!(
                            "address {} reserved again (held kind {}, new kind {}) with no intervening release",
                            addr(idx),
                            w.state.held[idx],
                            kind
                        ),
                    ));
                }
                w.state.held[idx] = kind;
            }
            _ => {}
        }
        Ok(())
    }

    fn check(&self, w: &World<'_, PortState>) -> Result<(), Failure> {
        let Some(snap) = w.snapshot("ports") else {
            return Err(Failure::assert("snapshot", "ports snapshot missing"));
        };
        let snap: Snap = serde_json::from_value(snap.clone())
            .map_err(|e| Failure::assert("snapshot-decode", format!("{e}")))?;
        let held: Vec<bool> = w.state.held.iter().map(|k| *k != 0).collect();
        expect_eq!("snapshot-held", snap.allocated, held);
        expect_eq!(
            "snapshot-external",
            snap.external,
            w.state.external.to_vec()
        );
        Ok(())
    }
}

fn main() {
    let tests: Vec<Box<dyn tear_host::ErasedTest>> = vec![Box::new(PortAllocatorTest)];
    if let Err(err) = serve_tests(tests) {
        eprintln!("port-allocator host error: {err}");
        std::process::exit(1);
    }
}
