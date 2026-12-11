# Tear tests: property tests (cargo test) + the PortAllocator model (tear CLI).
# The model needs the tear CLI on PATH; without it the properties still run
# and the model is skipped with a warning.
cmd_tear() {
    inf "Running tear property tests..."
    cargo test -p lab-ops_tear-tests --test tear_plan
    cargo test -p lab-ops_tear-tests --test tear_dns
    if command -v tear > /dev/null; then
        inf "Running tear model tests..."
        tear test tear-models/port-allocator/Cargo.toml --runs 200
    else
        wrn "tear CLI not found on PATH; skipping model tests (pipx install tear-cli or cargo install --git https://github.com/anomalyco/tear tear-cli)"
    fi
    scs "Tear tests completed"
}
dev_desc tear "Run tear property tests and PortAllocator model"
