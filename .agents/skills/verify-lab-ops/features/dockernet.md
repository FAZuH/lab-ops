# dockernet

Lists Docker containers with their networks, IP addresses, and published/target
port bindings as a table.

## Sub-features

- One row per container network attachment (a container on two networks is two rows).
- Port bindings rendered as `host -> target/proto`.
- IPv4 and IPv6 addresses both printed; headers colorized only when ANSI is on.
- Docker unreachable: the command fails with an error instead of printing an empty table.

## How to get to it (user POV)

```bash
lab-ops dockernet
lab-ops --color never dockernet
```

## Driving it with the lab-ops CLI

```bash
BIN="$PWD/target/debug/lab-ops"
RUN_DIR=/tmp/opencode/verify-lab-ops/$(date -u +%Y%m%dT%H%M%SZ)-dockernet
mkdir -p "$RUN_DIR"

docker run -d --rm --name verify-dockernet -p 127.0.0.1::8080/tcp busybox:latest sleep 120 > "$RUN_DIR/container-id" 2> "$RUN_DIR/docker-run.err" || {
  echo "Docker unavailable or image pull failed" >&2; exit 1; }

"$BIN" --color never dockernet > "$RUN_DIR/dockernet.out" 2> "$RUN_DIR/dockernet.err"; echo $? > "$RUN_DIR/dockernet.exit"

docker rm -f verify-dockernet > /dev/null 2>&1
```

Proof: exit is `0`, and the table has a row naming `verify-dockernet` with its
IP address and the published host port mapped to `8080/tcp`.

## Gotchas

- Starts a real container: name it uniquely (`verify-dockernet`) and remove
  exactly that container in cleanup.
- Never assert on other containers' rows; only on the one you started.
- If Docker is absent (the doctor says so), report the surface unverified
  instead of faking it.