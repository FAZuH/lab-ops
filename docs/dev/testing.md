# Testing Strategy

See [standards.md §7](standards.md#7-testing) for naming conventions, test location rules, and fixture patterns.

## Test Suites

### Run Commands

```bash
cargo test --workspace                              # All tests (excl. Docker)
cargo test -p lab-ops_lab-lib                       # lab-lib crate only
cargo test -p lab-ops_natmap                        # natmap crate only
cargo test -p lab-ops --all-features --test natmap_docker   # natmap Docker integration tests
cargo test -p lab-ops_natmap --test model           # natmap model integration tests
cargo test --doc -p lab-ops_natmap -p lab-ops_lab-lib  # Doc tests only
```

### Tear tests

Property tests (`tear-tests/tests/tear_plan.rs`, `tear-tests/tests/tear_dns.rs`) and the
`PortAllocator` model (`tear-models/port-allocator/`) run via `./dev.sh tear`
(properties through `cargo test`, the model through the `tear` CLI; the model is
skipped with a warning when the CLI is absent). `PBT_PROFILE=nightly` raises the
properties to 1,000 cases each. Bugs found by these tests stay pinned as
`.example(...)` regression cases in the test files.

### Unit Tests (Inline)


#### Test ports

`PortAllocator` reserves by really binding a socket, so a test that hardcodes a
host port collides with anything else holding it — another test run on the same
box, or a service. Tests that bind take their port from
`daemon::tests::test_port()` / `test_ports(n)` instead. Those hand out counted
ports from a band that starts at 21000, which matters twice over: the ports sit
below `EPHEMERAL_PORT_START` (32768) so the daemon's own `allocate_free_port`
scan cannot take one, and the band is offset per process so two concurrent runs
of the same test binary do not land on each other. Never hardcode a port in a
test that reaches `allocate`.


## How Tests Run

`./dev.sh test` executes `cargo test --workspace --all-targets --all-features`. Note that `--all-features` enables `docker-tests` in the root crate, so all test categories are included.

`--all-features` is not decorative. The repo's `.cargo/config.toml` sets
`[build] rustflags = ["--cfg", "feature=\"docker-tests\""]`, which is the
*lowest*-precedence source. Cargo uses exactly one rustflags source, in this
order:

```
RUSTFLAGS env  >  [target.<triple>]  >  [build]
```

So the cfg is dropped by either of two independent triggers:

- a user-level `~/.cargo/config.toml` that defines a `[target.<triple>]` table,
  which replaces `[build]` outright
- any `RUSTFLAGS` that does not itself carry the cfg

Either way everything behind `#[cfg(feature = "docker-tests")]` is compiled
out, and a Docker target reports:

```
0 tests, 0 benchmarks
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

That is a green result for a suite that did not run. Note that on this
machine `~/.bashrc` re-declares the cfg inside `RUSTFLAGS`, which papers over
the second trigger here and nowhere else — so a green Docker suite locally is
not evidence that the cfg reaches the compiler anywhere else.

`--all-features` enables the feature through the feature system instead of
rustflags, so it survives every rustflags override. Any hand-written command
targeting a Docker suite needs it; `dev.sh test` and CI already pass it. If a
Docker target comes back with `0 passed`, check for a `[target.<triple>]`
rustflags table and for `RUSTFLAGS` before suspecting the code.

Beware stale build artifacts when reproducing this: a cached test binary built
while the cfg was in effect will list all its tests even though a fresh
compile of the same command would not. Force a rebuild before concluding
either way.

### Docker Test Requirements

Each Docker test spins up a privileged container, so run them single-threaded:

```bash
cargo test --workspace --all-features -- --test-threads=1
```

`--all-features` is required: see the rustflags note above.

## Common Pitfalls

1. **Docker tests hang**: pass `--test-threads=1` yourself. Nothing in the tree sets it: `.cargo/config.toml` sets only `rustflags`, so the Docker suites run at cargo's default parallelism, where they are currently flaky (#54).
2. **Daemon connection refused**: start the daemon inside the container with `&`, then poll for the socket (`WAIT_SOCKET` in `tests/natmap_docker.rs`). Never a bare `sleep`.
3. **Port binding fails in Docker**: Use `--privileged`. Port allocation requires `CAP_NET_BIND_SERVICE` or root.
4. **State file conflicts**: Not possible as written. `run()` uses `docker run --rm` and mounts no host `/tmp`, so every `/tmp` path inside a test script is already fresh per test. Adding per-test paths is unnecessary.

## Adding New Tests

### Integration Test (Non-Docker)

Add a `#[test]` function to `tests/` or `crates/*/tests/`. Use `env!("CARGO_BIN_EXE_lab-ops")` for binary tests.

### Docker Integration Test

1. Add a `#[test]` function to `tests/natmap_docker.rs`
2. Use `run_in_docker(&[...])` for shell commands
3. Pattern: start daemon → wait → run command → verify output
