//! Tear property tests for lab_ops_natmap::apply::plan.
//!
//! Stateless whole-contract checks over small generated declared/live sets
//! (ports 80/443, two services, wildcard/specific host IPs) — no shadow diff.
//!
//! Run with: cargo test -p lab-ops_tear-tests --test tear_plan

use lab_ops_natmap::apply::CoveredPort;
use lab_ops_natmap::apply::DeclaredMapping;
use lab_ops_natmap::apply::LiveMapping;
use lab_ops_natmap::apply::plan;
use lab_ops_natmap::models::TransportProtocol;
use tear_pbt::prelude::*;

fn proto() -> Gen<TransportProtocol> {
    r#gen::u8_range(0..=1).map(|n| {
        if n == 0 {
            TransportProtocol::Tcp
        } else {
            TransportProtocol::Udp
        }
    })
}

fn declared_gen() -> Gen<Vec<DeclaredMapping>> {
    r#gen::unique_vec_by(
        r#gen::tuple((
            r#gen::constant_from([80u16, 443]),
            r#gen::constant_from(["svc-a", "svc-b"]),
            r#gen::constant_from(["192.0.2.1", "0.0.0.0"]),
            r#gen::constant_from(["127.0.0.1", "192.0.2.9"]),
            proto(),
        ))
        .map(
            |(port, service, host_ip, target_ip, proto)| DeclaredMapping {
                service: service.to_owned(),
                host_ip: host_ip.to_owned(),
                port,
                target_ip: target_ip.to_owned(),
                proto,
            },
        ),
        0..=2,
        |m| m.port,
    )
}

fn other_live_gen() -> Gen<Vec<LiveMapping>> {
    r#gen::vec(
        r#gen::tuple((
            r#gen::constant_from([80u16, 443]),
            r#gen::option(r#gen::constant_from(["svc-a", "svc-b"])),
            r#gen::constant_from(["192.0.2.1", "0.0.0.0"]),
            r#gen::constant_from(["127.0.0.1", "192.0.2.9"]),
            r#gen::constant_from([80u16, 443]),
            proto(),
        )),
        0..=4,
    )
    .map(|rows| {
        rows.into_iter()
            .enumerate()
            .map(
                |(i, (port, owner, host_ip, target_ip, target_port, proto))| LiveMapping {
                    id: format!("live-{i}"),
                    owner: owner.map(str::to_owned),
                    host_ip: host_ip.to_owned(),
                    host_port: port,
                    target_ip: target_ip.to_owned(),
                    target_port,
                    proto,
                },
            )
            .collect()
    })
}

/// A case that always contains an exact live match for the first declared
/// port (when any is declared), plus random extra live mappings that may
/// shadow it. Exact matches are too rare under fully random generation to
/// reach the invariant, so build them in instead of filtering.
fn plan_case_gen() -> Gen<(Vec<DeclaredMapping>, Vec<LiveMapping>, bool)> {
    declared_gen().flat_map(|declared| {
        let exact = declared.first().cloned();
        r#gen::tuple((other_live_gen(), r#gen::bool())).map(move |(mut extra, prune)| {
            let mut live = Vec::new();
            if let Some(wanted) = &exact {
                live.push(LiveMapping {
                    id: "live-exact".to_owned(),
                    owner: Some(wanted.service.clone()),
                    host_ip: wanted.host_ip.clone(),
                    host_port: wanted.port,
                    target_ip: wanted.target_ip.clone(),
                    target_port: wanted.port,
                    proto: wanted.proto,
                });
            }
            live.append(&mut extra);
            for (i, mapping) in live.iter_mut().enumerate() {
                mapping.id = format!("live-{i}");
            }
            (declared.clone(), live, prune)
        })
    })
}

fn exact_match(mapping: &LiveMapping, wanted: &DeclaredMapping) -> bool {
    mapping.owner.as_deref() == Some(wanted.service.as_str())
        && mapping.host_ip == wanted.host_ip
        && mapping.host_port == wanted.port
        && mapping.target_ip == wanted.target_ip
        && mapping.target_port == wanted.port
        && mapping.proto == wanted.proto
}

#[tear_pbt::test]
fn plan_contract() {
    property(
        (declared_gen(), other_live_gen(), r#gen::bool()),
        |cx, (declared, live, prune)| {
            let covered = vec![CoveredPort {
                service: "svc-a".to_owned(),
                port: 80,
                address: "192.0.2.1".to_owned(),
            }];
            let result = plan(&declared, &covered, &live, prune);

            cx.collect(if prune { "prune" } else { "no-prune" });
            cx.collect(if live.is_empty() {
                "live-empty"
            } else {
                "live-nonempty"
            });

            prop_assert_eq!(&result.covered, &covered, "covered-passthrough");
            prop_assert!(
                prune || result.remove.is_empty(),
                "remove-without-prune: {:?}",
                result.remove
            );
            prop_assert!(
                !prune || result.stale.is_empty(),
                "stale-with-prune: {:?}",
                result.stale
            );

            let hand_ids: Vec<&str> = live
                .iter()
                .filter(|m| m.owner.is_none())
                .map(|m| m.id.as_str())
                .collect();
            let actioned: Vec<&str> = result
                .remove
                .iter()
                .chain(result.stale.iter())
                .map(|m| m.id.as_str())
                .chain(result.update.iter().map(|u| u.live.id.as_str()))
                .collect();
            for id in &hand_ids {
                prop_assert!(
                    !actioned.contains(id),
                    "hand-added-removed: {id} in {actioned:?}"
                );
            }

            let bucket_ids: Vec<&str> = actioned
                .iter()
                .copied()
                .chain(result.keep.iter().map(|m| m.id.as_str()))
                .collect();
            let mut sorted = bucket_ids.clone();
            sorted.sort_unstable();
            sorted.dedup();
            prop_assert_eq!(
                bucket_ids.len(),
                sorted.len(),
                "live-in-two-buckets: {bucket_ids:?}"
            );

            let declared_ports: Vec<u16> = declared.iter().map(|w| w.port).collect();
            for port in result.create.iter().map(|w| w.port) {
                prop_assert!(declared_ports.contains(&port), "create-undeclared: {port}");
            }
            for port in result.conflicts.iter().map(|c| c.port) {
                prop_assert!(
                    declared_ports.contains(&port),
                    "conflict-undeclared: {port}"
                );
            }
            for update in &result.update {
                prop_assert!(
                    declared_ports.contains(&update.wanted.port),
                    "update-undeclared: {}",
                    update.wanted.port
                );
                prop_assert_eq!(
                    update.live.owner.as_deref(),
                    Some(update.wanted.service.as_str()),
                    "update-owner-mismatch"
                );
            }

            for pair in result.create.windows(2) {
                prop_assert!(
                    (pair[0].port, &pair[0].service) <= (pair[1].port, &pair[1].service),
                    "create-unsorted: {:?}",
                    result.create
                );
            }
            for pair in result.remove.windows(2) {
                prop_assert!(
                    (pair[0].host_port, &pair[0].host_ip) <= (pair[1].host_port, &pair[1].host_ip),
                    "remove-unsorted: {:?}",
                    result.remove
                );
            }
            for mapping in &result.remove {
                prop_assert!(
                    prune && mapping.owner.is_some(),
                    "remove-not-pruned-owned: {:?}",
                    mapping
                );
            }
            for mapping in &result.stale {
                prop_assert!(
                    !prune && mapping.owner.is_some(),
                    "stale-not-unpruned-owned: {:?}",
                    mapping
                );
            }
            for mapping in &result.keep {
                prop_assert!(
                    mapping.owner.is_none(),
                    "keep-not-hand-added: {:?}",
                    mapping
                );
            }
            let live_ids: Vec<&str> = live.iter().map(|m| m.id.as_str()).collect();
            for conflict in &result.conflicts {
                prop_assert!(
                    live_ids.contains(&conflict.holder.as_str()),
                    "conflict-holder-missing: {:?}",
                    conflict
                );
            }

            // Every declared mapping is accounted for exactly once: created,
            // updated, refused as a conflict, or already exactly satisfied
            // (silent). A silent declared mapping must have an exact live
            // match — anything else means plan dropped it on the floor.
            for wanted in &declared {
                let in_create = result
                    .create
                    .iter()
                    .any(|w| w.port == wanted.port && w.service == wanted.service);
                let in_update = result
                    .update
                    .iter()
                    .any(|u| u.wanted.port == wanted.port && u.wanted.service == wanted.service);
                let in_conflict = result
                    .conflicts
                    .iter()
                    .any(|c| c.port == wanted.port && c.service == wanted.service);
                let buckets = [in_create, in_update, in_conflict]
                    .iter()
                    .filter(|b| **b)
                    .count();
                prop_assert!(
                    buckets <= 1,
                    "declared-in-two-buckets: {:?} create={} update={} conflict={}",
                    wanted,
                    in_create,
                    in_update,
                    in_conflict
                );
                if buckets == 0 {
                    prop_assert!(
                        live.iter().any(|m| exact_match(m, wanted)),
                        "declared-dropped: {:?} live {:?} plan {:?}",
                        wanted,
                        live,
                        result
                    );
                }
            }
        },
    )
    .check();
}

/// A declared port that a live mapping already matches exactly needs no
/// action: not created, not updated, not refused as a conflict, even when
/// a wildcard hand-added mapping on the same port sorts ahead of the exact
/// one. The minimal case below is the regression pin for that shadowing.
#[tear_pbt::test]
fn plan_exact_match_is_clean() {
    let minimal = (
        vec![DeclaredMapping {
            service: "svc-a".to_owned(),
            host_ip: "192.0.2.1".to_owned(),
            port: 443,
            target_ip: "127.0.0.1".to_owned(),
            proto: TransportProtocol::Tcp,
        }],
        vec![
            LiveMapping {
                id: "live-0".to_owned(),
                owner: Some("svc-a".to_owned()),
                host_ip: "192.0.2.1".to_owned(),
                host_port: 443,
                target_ip: "127.0.0.1".to_owned(),
                target_port: 443,
                proto: TransportProtocol::Tcp,
            },
            LiveMapping {
                id: "live-1".to_owned(),
                owner: None,
                host_ip: "0.0.0.0".to_owned(),
                host_port: 443,
                target_ip: "127.0.0.1".to_owned(),
                target_port: 80,
                proto: TransportProtocol::Tcp,
            },
        ],
        false,
    );
    property(plan_case_gen(), |cx, (declared, live, prune)| {
        let result = plan(&declared, &[], &live, prune);
        for wanted in &declared {
            if live.iter().any(|m| exact_match(m, wanted)) {
                cx.collect("exact-present");
                prop_assert!(
                    !result
                        .create
                        .iter()
                        .any(|w| w.port == wanted.port && w.service == wanted.service),
                    "exact-match-created: port {} service {}",
                    wanted.port,
                    wanted.service
                );
                prop_assert!(
                    !result
                        .conflicts
                        .iter()
                        .any(|c| c.port == wanted.port && c.service == wanted.service),
                    "exact-match-conflicted: port {} service {} live {:?} plan {:?}",
                    wanted.port,
                    wanted.service,
                    live,
                    result
                );
                prop_assert!(
                    !result
                        .update
                        .iter()
                        .any(|u| u.wanted.port == wanted.port
                            && u.wanted.service == wanted.service),
                    "exact-match-updated: port {} service {}",
                    wanted.port,
                    wanted.service
                );
            }
        }
    })
    .example(minimal)
    .failure_dir("none")
    .check();
}
