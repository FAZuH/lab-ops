# lab-ops — Agent Instructions

## Dev Commands

- **`.cargo/config.toml` tries to enable `docker-tests`** via `[build] rustflags`, but that is the *lowest*-precedence rustflags source. Cargo uses exactly one: **`RUSTFLAGS` env > `[target.<triple>]` > `[build]`**. So the cfg is dropped by either of two independent triggers: a user-level `~/.cargo/config.toml` that defines a `[target.<triple>]` table, or any `RUSTFLAGS` that does not itself carry the cfg. Either way every `#[cfg(feature = "docker-tests")]` target compiles to zero tests and reports `ok. 0 passed`, a green result for a suite that never ran. **Pass `--all-features` on any command that must include the Docker suites.** It enables the feature through the feature system rather than rustflags, so it survives every rustflags override. `dev.sh test` and CI already do; a hand-written `cargo test` does not.

### Build environment (NixOS host)

`openssl-sys` cannot find OpenSSL here, so **every** cargo command needs
these exported first, in the same shell as the cargo call:

```bash
export OPENSSL_LIB_DIR=/nix/store/7fr737xfi9qw3fzvdsqmnbqid56knndp-openssl-3.6.4/lib
export OPENSSL_INCLUDE_DIR=/nix/store/0la6k2nj90y1716c1znhdm713ia1qgx8-openssl-3.6.4-dev/include
```

- `OPENSSL_DIR` alone is **not** enough: the `-dev` store path has the headers, the other has the `.so` files, and `openssl-sys` rejects a libdir without them.
- Do not "fix" this in `Cargo.toml` — it is the environment, not the code.

## Test Strategy ⚠️

- **Run targeted tests first.** After a change, run the specific test/crate, not the whole suite — it is faster and most changes do not touch the Docker paths.
- **If a test fails, fix and rerun only that test.**
- **⚠️ The full suite may be run without asking.** `./dev.sh all` / `./dev.sh test` run the FULL suite including the Docker integration tests (122+ tests, ~2-3 min) — run them before calling work verified when a change touches the Docker harness, the iptables path, the natmap state file, or the mapping apply path.
- **Nothing enforces `--test-threads=1`.** `.cargo/config.toml` sets only `rustflags`, so the Docker suites run with cargo's default parallelism. Pass `-- --test-threads=1` yourself when you need determinism; they are currently flaky under parallel execution (#54). Each test spins up a privileged Ubuntu container with iptables.

## Key Conventions

From `docs/dev/standards.md`:

- **No custom error types** — `color_eyre::Result`, `bail!()`, `wrap_err()`.
- **No `unwrap()`/`expect()`** outside `LazyLock<Regex>` statics.
- **No glob imports** (`use crate::foo::*`), no redundant module paths (`use crate::foo` + `use crate::foo::Bar`).
- **No `process::exit()` in library code** — only `main.rs`.
- **Workspace `run_cli`** returns `Result<()>`. `natmap::cli::run_cli(cli, use_color)` takes `use_color: bool`.
- **Tracing subscriber initialized ONCE** in root `main.rs`. Workspace crates never init tracing.
- **Root `main.rs` owns the tokio runtime** — workspace crates are `async fn`, no `#[tokio::main]`.
- **Edition 2024** — all crates must set `edition = "2024"`.
- **Structured logging** — no string interpolation in log messages. Message is a static label, variable data goes in fields. See `docs/dev/logging.md`.

## Architecture

- **Converge timer**: `natmap install --from <file>` writes `natmap-converge.service` + `.timer`, a oneshot unit running `natmap apply --from <file> --prune` every `--interval` seconds (default 15). Drift heals without a deploy; a converged tick sends no write and touches no state file.
- **natmap daemon**: central authority for the NAT rules it creates. CLI commands talk Unix socket (`/run/natmap.sock`). State in `/var/lib/natmap/state.json`. `natmap install` creates systemd service. `natmap plan` / `natmap apply --from discovery.yaml` converge the node to its declaration (`ports:` says what a service owns and where it answers, `publish:` says what this node fronts on its tailnet address), and the daemon is the only thing that reconciles (see `docs/adr/0002-natmap-owns-apply.md`). `GET /rules` is a read-only view of the kernel, not an input to any diff.
- **Loopback DNAT destinations**: a rule whose destination is on this host (`127.0.0.1`, `::1`) is delivered locally, so its accept rule goes in `filter/INPUT` (not `FORWARD`) and the daemon holds no userspace port reservation for it. A forwarded destination keeps the `FORWARD`/`NATMAP` path and its reservation. The kernel also needs `route_localnet=1` on the ingress interface; natmap does not set sysctls.

## Updating Docs

| Changed | Update |
|---|---|
| natmap crate | `docs/natmap/usage.md` |
| Root CLI | `docs/lab-ops/usage.md` |
| Code structure | `docs/dev/modules.md` |
| Conventions | `docs/dev/standards.md` |
| Logging standard | `docs/dev/logging.md` |
| Test layout | `docs/dev/testing.md` |
| Architecture | `docs/dev/architecture.md` |
| User-facing commands | `README.md` |

Check `docs/dev/standards.md` §12 (backlog) — remove resolved items.

## Agent skills

### Issue tracker

See `docs/agents/issue-tracker.md`.

### Triage labels

See `docs/agents/triage-labels.md`.

### Domain docs

See `docs/agents/domain.md`.
