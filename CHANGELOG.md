## 0.3.1 (2026-12-11)

## 0.3.0 (2026-11-03)

### Changed (breaking)

- A published port now DNATs to the address the service answers on, which is normally loopback.
- Ports and publication are separate facts. `ports` names what a service answers on; `publish`
  names the subset the node fronts on its tailnet address. A declaration with `ports` and no
  `publish` creates no mapping, where it previously created one per declared port.
- A published port must be owned by the service that publishes it and may be published once.
  `node.tailnet_ip` is required only when `publish` is non-empty.

### Added

- `natmap apply --from <declaration> [--prune]`, recording the owning service per port.
- `natmap-converge.timer`, converging a node to its declaration every 15 seconds.

### Fixed

- A declared mapping is replayed from state after a daemon restart.
- A loopback target no longer opens a competing userspace listener.

## 0.2.2 (2026-10-15)

## 0.2.1 (2026-10-11)

### Fixed

- Fixed DNAT rules pointing at stale container IPs after reboot.
- Fixed network events acting on the network id instead of the container id.

## 0.2.0 (2026-10-04)

### Added

- Added `GET /rules` endpoint to natmap daemon that returns live NAT rules.
- Added value `0` to `host_port`, which asks the natmap daemon for a free host port.

### Changed

- Changed host-port allocation so the natmap daemon assigns the ports.
- Changed natmap to refuse to start when its state file is corrupt instead of reading it as empty.

### Fixed

- Fixed error logs hiding the real cause behind a generic message
- Fixed port reservation failing when a port is released and immediately re-allocated.
- Fixed full sync failure removing services that were already registered.
- Fixed stale multiport forwarding rules not being removed.

## 0.1.28 (2026-07-12)


### New Features

* Support UDP port reservation in PortAllocator ([2fefbc0](https://github.com/FAZuH/lab-ops/commit/2fefbc07f9cb3927e4f2bd8a4f87ad2806f689a8))


### Bug Fixes

* Fix DNAT sync short circuiting on single failure ([1e4476c](https://github.com/FAZuH/lab-ops/commit/1e4476c2e5065fcd12c930bb8adc5d5fa5a62964))

## 0.1.27 (2026-07-09)


### ⚠ BREAKING CHANGES

* Remove deprecated nginx-sync subcommand

### New Features

* Store all domains in Consul Meta.domains ([6fe8054](https://github.com/FAZuH/lab-ops/commit/6fe805435f67bfa46e2bde58d1ca177e471d532d))


### Code Refactoring

* Remove deprecated nginx-sync subcommand ([e398049](https://github.com/FAZuH/lab-ops/commit/e398049b3071e0ea17ca895268dadc1d61f463f2))

## 0.1.26 (2026-07-05)


### Bug Fixes

* Fix cross-host traffic collision when multiple nodes expose the same port via natmap (e.g. port 9000 on sg-1). DNAT rules now filter by destination host IP. ([08d371d](https://github.com/FAZuH/lab-ops/commit/08d371d...)) ([f8d5af8](https://github.com/FAZuH/lab-ops/commit/f8d5af866d67efcf4d536dcc8ee3789d0c69c15e))

## 0.1.25 (2026-07-01)


### Bug Fixes

* Fix port reservation failures right after container restart ([2439b66](https://github.com/FAZuH/lab-ops/commit/2439b66edb1122ecf002adbea9b8a950aba009e9))

## 0.1.24 (2026-06-23)


### Bug Fixes

* Fix cannot access Docker containers via natmap localhost port mappings. ([f1cb5f9](https://github.com/FAZuH/lab-ops/commit/f1cb5f963948c89ffcb88ff44e544a252d05948f))