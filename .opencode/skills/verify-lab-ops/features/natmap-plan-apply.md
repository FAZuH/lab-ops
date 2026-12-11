# natmap declarative plan/apply

`plan` and `apply --dry-run` read a node's `discovery.yaml`, ask the daemon
what mappings exist, and print the diff. They never write. `apply` converges
and is the only writer. The exit code is the contract: 0 converged, 1 drift or
refusal.

## Sub-features

- `plan --from <file> [--prune] [--json]` prints create/update/release/stale/keep/covered/conflict rows; exits 1 on drift.
- `apply --from <file> [--prune] [--dry-run]` converges; `--dry-run` is `plan` by another name.
- Ownership arbitration: a port owned by another service is a `conflict` row plus a refusal naming both services.
- `--json` renders the same plan as a machine-readable object.

## How to get to it (user POV)

A node operator edits `nodes/<node>/discovery.yaml` and runs:

```bash
sudo lab-ops natmap apply --from /etc/auto-discover/discovery.yaml --prune
```

or lets the converge timer do the same tick every 15 s. `plan` is the read-only preview.

## Driving it with the lab-ops CLI + fake daemon

These drives only read from the daemon, so an isolated fake daemon on a temp
Unix socket replaces root + iptables:

```bash
BIN="$PWD/target/debug/lab-ops"
RUN_DIR=/tmp/opencode/verify-lab-ops/$(date -u +%Y%m%dT%H%M%SZ)-plan
mkdir -p "$RUN_DIR"
SOCK="$RUN_DIR/natmap.sock"

python3 .opencode/skills/verify-lab-ops/helpers/fake_daemon.py "$SOCK" --body none --log "$RUN_DIR/daemon-requests.log" &
DAEMON_PID=$!
for i in $(seq 1 100); do [ -S "$SOCK" ] && break; sleep 0.05; done
[ -S "$SOCK" ] || { echo "fake daemon never bound $SOCK" >&2; exit 1; }

cat > "$RUN_DIR/discovery.yaml" <<'YAML'
node:
  name: verify-node
  tailnet_ip: 100.64.0.17
services:
  fazuh-uptime:
    type: docker
    ports:
      - port: 39001
    publish: [39001]
YAML

# 1. drift: the daemon holds nothing, the declaration wants one mapping.
"$BIN" natmap --socket "$SOCK" plan --from "$RUN_DIR/discovery.yaml" > "$RUN_DIR/01-plan-drift.out" 2>&1; echo $? > "$RUN_DIR/01-plan-drift.exit"

# 2. dry run: identical answer, and the request log must show reads only.
"$BIN" natmap --socket "$SOCK" apply --from "$RUN_DIR/discovery.yaml" --dry-run > "$RUN_DIR/02-apply-dry.out" 2>&1; echo $? > "$RUN_DIR/02-apply-dry.exit"

kill "$DAEMON_PID"; wait "$DAEMON_PID" 2>/dev/null

# 3. converged: restart the daemon holding the mapping the declaration asks for.
python3 .opencode/skills/verify-lab-ops/helpers/fake_daemon.py "$SOCK" --body declared --service fazuh-uptime --port 39001 --log "$RUN_DIR/daemon-requests.log" &
DAEMON_PID=$!
for i in $(seq 1 100); do [ -S "$SOCK" ] && break; sleep 0.05; done
"$BIN" natmap --socket "$SOCK" plan --from "$RUN_DIR/discovery.yaml" > "$RUN_DIR/03-plan-converged.out" 2>&1; echo $? > "$RUN_DIR/03-plan-converged.exit"
kill "$DAEMON_PID"; wait "$DAEMON_PID" 2>/dev/null
```

Expected proof:

- `01-plan-drift.exit` is `1`, and the output names `create` and `100.64.0.17:39001`.
- `02-apply-dry.exit` is `1`, and `daemon-requests.log` holds only `GET ...` lines (no POST).
- `03-plan-converged.exit` is `0`, and the output says `converged`.

For the ownership refusal, start the declared daemon again and plan a
declaration naming a different service on the same port (`fazuh-grafana`):
the output row says `conflict` and stderr names both services.

## Gotchas

- The fake daemon answers every request with 200 and the canned body. It is a read-only stand-in: never run a write-path drive (`apply` on a drifting node) against it, the result would be a lie.
- Exit 1 from `plan` is the answer (drift), not a crash. Read the output before calling it a failure.
- Always pass the temp `--socket`. The system daemon at `/run/natmap.sock` holds the user's real state: never plan, apply, clear, or kill against it.
- Real writes, the ownership ledger, and iptables effects belong to [natmap-daemon-rules](natmap-daemon-rules.md).