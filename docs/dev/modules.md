# Module Reference

## `crates/lab-lib/src/`


### `discovery.rs` — `discovery.yaml` Model

The declaration model for a node's published services, consumed by
`natmap::apply`:

- `DiscoveryConfig {node, defaults, services}` — root of the file. `load(path)` reads and deserializes it. Unknown keys are ignored, so a declaration may carry blocks this model does not know (`nginx:`) and still load
- `published_ports() -> Vec<(&str, u16)>` — every `publish` entry with its service, in port order. A bare claim is never published
- `MatchConfig` — container criteria. `matches(container)` requires every criterion set; an invalid `container_regex` matches nothing
- `ServiceConfig::matches_container(container)` — a service without a `match` block covers every container

## `crates/natmap/src/`

### `apply.rs` — Apply a Declaration

Two entry points over one daemon seam, with no Consul involvement:

**Declarative apply** (`natmap plan` / `natmap apply`):

- `declared_mappings(config) -> (Vec<DeclaredMapping>, Vec<CoveredPort>)` — one mapping per **published** port, from the node's tailnet address to the address its claim answers on. A published port already on the tailnet address or on a wildcard is covered instead. Refuses port 0, a port claimed twice, a claim on something that is not an address, a published port the service does not own, and a missing `tailnet_ip` when anything is published
- `plan(declared, covered, live, prune) -> Plan` — the diff: `create`, `update`, `remove`, `keep` (hand-added, never pruned), `stale` (owned, left without `--prune`), `covered`, `conflicts`. `Plan::drift_message()` / `conflict_message()` word the report
- `converge(apply, config, options) -> Result<Converged>` — refuses conflicts before writing (`Converged::Refused(plan)`, nothing written), then releases handed-over ports, creates and updates, then releases the stale ones (`Converged::Applied(plan)`). `ConvergeOptions {prune, dry_run}`. A declared mapping is written under `service_mapping_key(service)`, never under the bare service name
- `Drift` — the marker `plan` and `apply --dry-run` return when the node does not match; `main.rs` turns it into exit 1 without an error report

**Per-service apply** (the older whole-node path):

- `apply_service(apply, resolved, target) -> Result<u16>` — decide the port, create the mapping (returning the daemon-reported host port), then install the `preserve_src_ip` policy route when the service sets one. An explicit port survives a `Conflict`, `NotFound`, or `Unavailable` response; a rejected dynamic request fails

### `converge.rs` — One Convergence Pass

The tick `apply` runs, and the timer runs through it:

- `tick(apply, declaration, options) -> Result<Tick>` — re-reads the declaration from disk (the file a tick must never cache), converges through the same `apply::converge`, and logs one event. A declaration that cannot be read is an error and writes nothing
- `record(tick, dry_run)` — one canonical log line: at `info` with the change counts when something changed, at `debug` when nothing did

No loop, cursor, or "last applied" marker lives here: scheduling is systemd's (`natmap-converge.timer`), and the daemon's mappings are the only state a tick reads.

### `client.rs` — Typed Client

`pub struct NatmapClient { socket: PathBuf }` — one typed method per daemon operation, speaking the same HTTP-over-Unix-socket protocol as the CLI's `request_json`:

- Docker mapping ops mirror the daemon endpoints: `add_mapping(&str, DockerAddMapRequest) -> Result<DockerPortMap>`, `mappings() -> Result<Vec<DockerPortMap>>` (the daemon's persisted mappings, with their owners), `remove_mapping(&str, u16)` (a mapping the daemon no longer holds is already released, so `NotFound` is success), and `rules() -> Result<Vec<LiveRule>>` (live rules parsed from `iptables-save`).

### `daemon.rs` — API Server & State

The largest module. Contains:

- **`AppState::persist()`**: Atomic write of DaemonState to state.json (via temp file + rename)
- **`reconcile_persisted_entries`**: the persisted half of a reload, against a set of running container ids and their current addresses. A `service:` entry is replayed and kept whatever Docker reports; a container entry is kept only while its container runs. `reconcile_live_portmaps` adds the inspect and untracked-container discovery around it
- **`reserve_mapping_addr`**: the one place a mapping takes its host address — a claim for a locally delivered target, a bound listener otherwise

### `models.rs` — Data Types

Key types:

| Type | Purpose |
|------|---------|
| `is_locally_delivered(addr)` | Whether a DNAT destination is on this host: `input` hook, kernel rule alone, no userspace listener. `DnatConfig::targets_local_delivery()` and `DockerPortMapRequest::targets_local_delivery()` both delegate to it |
| `SERVICE_KEY_PREFIX` / `service_mapping_key` / `is_service_mapping_key` | The `service:` namespace that keeps a declared mapping's state key from being mistaken for a container id |


### `iptables.rs` — IptablesManager

Stateless manager for iptables operations. Key methods:

| Method | Purpose |
|--------|---------|
| `install_dnat()` / `remove_dnat()` | Static DNAT rules. The accept lands in `INPUT` when the destination is loopback (locally delivered), in `FORWARD` otherwise; a loopback rule is installed with `ip6tables` when the destination is IPv6 |
| `install_hairpin()` / `remove_hairpin()` | Static hairpin rules. When `lan_cidr` is set on the config, skips PREROUTING DNAT and uses the LAN subnet as the MASQUERADE source match instead of `0.0.0.0/0` |


### `install.rs` — Systemd Installer

`install_systemd()` function that:
1. Copies the binary to the target path
2. Creates a `natmap` system group
3. Renders the systemd service template (substitutes `{binary}`, `{state_dir}`, `{group}`)
4. With a declaration, also writes `natmap-converge.service` + `natmap-converge.timer` and enables the timer. `render_converge_units(binary, declaration, interval)` is the pure renderer; `DEFAULT_CONVERGE_INTERVAL_SECS` is the default tick interval
4. Writes `/etc/systemd/system/natmap.service`
5. Runs `systemctl daemon-reload` and `systemctl enable --now natmap`

