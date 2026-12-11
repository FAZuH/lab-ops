---
name: verify-lab-ops
description: Drive the real lab-ops CLI (and natmap against an isolated fake daemon) to prove behavior end to end in this repo. Use when a change needs proof beyond tests, when asked to verify a lab-ops feature, or before calling CLI/natmap work done.
---

# Verify lab-ops

Prove behavior by running the real `lab-ops` binary the way a user would, capturing evidence, and cleaning up only what you started. `cargo test` is the harness; a drive of the binary is the proof.

## Launch

Short-lived CLI: build once, then every drive is a fresh process.

```bash
export OPENSSL_LIB_DIR=/nix/store/7fr737xfi9qw3fzvdsqmnbqid56knndp-openssl-3.6.4/lib
export OPENSSL_INCLUDE_DIR=/nix/store/0la6k2nj90y1716c1znhdm713ia1qgx8-openssl-3.6.4-dev/include
cargo build --bin lab-ops
BIN="$PWD/target/debug/lab-ops"
```

Both exports are required on this NixOS host: `openssl-sys` needs the headers and the `.so` from two different store paths (see `AGENTS.md`; update the paths if the store entries change). `target/` is a symlink to a shared build cache, so a stale build can surface bogus errors: `cargo clean -p lab-ops` first if that happens.

Ready when `"$BIN" --version` prints `lab-ops <version from Cargo.toml>` and exits 0. There is no server to keep alive for the CLI. The natmap daemon is a separate privileged long-lived process: verify it only through the container harness in [features/natmap-daemon-rules.md](features/natmap-daemon-rules.md), never against the system instance.

## Doctor

Read-only check that the instance is worth driving. Run it first when anything looks off.

```bash
BIN="${BIN:-$PWD/target/debug/lab-ops}"
test -x "$BIN" && "$BIN" --version
cargo metadata --no-deps --format-version 1 | jq -r '.packages[] | select(.name=="lab-ops") | .version'
docker info >/dev/null 2>&1 && echo "docker: ok" || echo "docker: absent (dockernet and docker mappings cannot be verified)"
id -u    # 0 only inside the privileged-container harness
ls -l /run/natmap.sock 2>/dev/null || echo "no system natmap daemon (nothing to avoid)"
```

Worth driving when the binary version matches `Cargo.toml` and the binary is newer than the sources you changed; otherwise rebuild. Docker is needed only for [dockernet](features/dockernet.md) and the docker-mapping parts of [natmap-daemon-rules](features/natmap-daemon-rules.md).

## Drive

Open the feature file for what you are proving:

- [dns-zone-conversion](features/dns-zone-conversion.md) - `cf2ansible` / `cf2terra` over the zone fixtures
- [natmap-plan-apply](features/natmap-plan-apply.md) - `plan` / `apply --dry-run` exit contract against an isolated fake daemon
- [shell-completions](features/shell-completions.md) - completions for every shell
- [dockernet](features/dockernet.md) - Docker container network listing
- [natmap-daemon-rules](features/natmap-daemon-rules.md) - real daemon, NAT rules, iptables (privileged container only)

Always pass `--socket <temp path>` to natmap commands. Never point a drive at `/run/natmap.sock`.

## Evidence

One directory per proof, outside the repo:

```
/tmp/opencode/verify-lab-ops/<UTC-stamp>-<slug>/
  command.txt            # the exact commands run
  01-step.out            # stdout of each step
  01-step.err            # stderr of each step
  01-step.exit           # exit code of each step
  daemon-requests.log    # when the fake daemon was used
```

Standards:

- Drive the real entry point (the binary), not internal functions or test-only hooks.
- Capture the action and the resulting state: output plus exit code, and the side effect that proves it (only `GET` lines in the request log for a dry run; no file written).
- A green `cargo test` is not proof of the user path; cite it alongside, not instead.
- Evidence outlives cleanup. Never delete a run directory to tidy up.

## Cleanup

Kill only what you started, by PID:

```bash
kill "$DAEMON_PID" 2>/dev/null; wait "$DAEMON_PID" 2>/dev/null
rm -rf "$RUN_DIR"
```

Never `pkill`/`killall` by name, never stop the system `natmap` daemon, never run `natmap clear` against `/run/natmap.sock`. Cleanup removes instances and scratch state; the evidence directory stays.

## Helpers

- `helpers/fake_daemon.py` (executable) - a Unix-socket HTTP server that answers every request with one canned `GET /mappings` body and logs each request line. Its invocation is shown in [features/natmap-plan-apply.md](features/natmap-plan-apply.md). It is read-only by design: never drive a write path against it.