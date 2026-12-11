# natmap daemon and NAT rules (privileged)

The real daemon owns iptables rules, port reservations, and `state.json`. It
needs root and the kernel's netfilter facilities, so drive it only inside a
privileged Docker container, never on this host.

## Sub-features

- `daemon --state <file> --socket <path> --socket-group <group>`: long-lived authority; rebuilds rules from state on start.
- `dnat`, `snat`, `hairpin`, `policy-route`: rule CRUD over the Unix socket.
- `ls` (table or `--json`): reads the kernel view.
- `clear`: removes all managed rules and resets state.
- `docker add|rm|remap`: container mappings (needs the Docker socket available).
- `save`, `fwd`: host iptables dump and the `ip_forward` toggle.

## How to get to it (user POV)

On a node:

```bash
sudo lab-ops natmap install
sudo lab-ops natmap dnat --ext-ip 100.64.0.10 --int-ip 127.0.0.1 --ports 9100
sudo lab-ops natmap ls
```

## Driving it with the repo's Docker harness

The repo already ships the harness: `tests/natmap_docker.rs` builds
`lab-ops-natmap-test:latest` (ubuntu + iptables) and runs each scenario in
`docker run --privileged` with the built binary bind-mounted. Run one
scenario, not the world:

```bash
export OPENSSL_LIB_DIR=/nix/store/7fr737xfi9qw3fzvdsqmnbqid56knndp-openssl-3.6.4/lib
export OPENSSL_INCLUDE_DIR=/nix/store/0la6k2nj90y1716c1znhdm713ia1qgx8-openssl-3.6.4-dev/include
cargo build --bin lab-ops
cargo test -p lab-ops --all-features --test natmap_docker -- --test-threads=1
```

For a manual drive inside the container, model it on `run_in_docker()` in
`tests/natmap_docker.rs`: on this NixOS host the binary needs `/nix` mounted
and its OpenSSL lib on the loader path, which that function handles with a
wrapper. Do not improvise the mount set.

## Gotchas

- Never run this on the host: `clear` and rule changes hit the machine's real
  iptables, and `install` writes systemd units.
- The daemon is long-lived: background it, wait for the socket, then kill that
  PID. Kill by PID, never by name.
- Docker suites share the host Docker daemon; serialize with `--test-threads=1`.
- These suites are slower than the rest: run one targeted scenario before the whole file.