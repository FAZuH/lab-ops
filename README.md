<div align="center">

<img src="assets/logo.svg" alt="lab-ops logo" width="128">

# lab-ops

**Homelab operations toolkit: Docker networking, DNS zone conversion, and iptables NAT management.**

</div>

<hr>

<div align="center">
● <a href="#installation">Installation</a> ﻿ ● <a href="#usage">Usage</a> ﻿ ● <a href="#docs">Docs</a> ﻿ ● <a href="#license">License</a>
</div>

## Installation

```bash
# From crates.io
cargo install lab-ops

# From git
cargo install --git https://github.com/FAZuH/lab-ops

# From a local checkout
cargo install --path .
```

Or download a prebuilt binary from [Releases](https://github.com/FAZuH/lab-ops/releases) and put it on your `$PATH`.

For natmap daemon setup, see [natmap Usage](docs/natmap/usage.md).

## Usage

```bash
lab-ops dockernet                                   # list container IPs and port bindings
lab-ops natmap plan --from discovery.yaml           # show what a declaration would change
lab-ops natmap apply --from discovery.yaml          # converge this node to the declaration
lab-ops completions bash                            # print shell completions to stdout
```

See the [Usage Guide](docs/lab-ops/usage.md) for every command, global options, and shell completion setup.

## Docs

### User guides

- [Usage Guide](docs/lab-ops/usage.md): every `lab-ops` command, global options, and shell completions
- [natmap Usage](docs/natmap/usage.md): daemon, static DNAT, Docker port mappings, and plan/apply

### Developer docs

- [Architecture](docs/dev/architecture.md): workspace layout and module seams
- [Module Reference](docs/dev/modules.md): every crate and source file
- [Testing Strategy](docs/dev/testing.md): test suites and how to run them
- [Codebase Standards](docs/dev/standards.md): conventions every change must follow

## License

[MIT](https://spdx.org/licenses/MIT.html)
