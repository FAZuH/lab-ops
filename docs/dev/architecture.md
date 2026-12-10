# Architecture

## Core Concepts

### Why a Daemon?

The daemon is required because:
- **Port reservation**: Only a long-running process can hold sockets open to reserve ports
- **Crash recovery**: The daemon persists state, enabling clean restart after crashes
- **Docker integration**: Real-time Docker event monitoring requires a persistent process
- **Atomic rule management**: Port binding + iptables as a transactional unit

## Data Flow Diagram

See [../diagrams/crate-structure.png](../diagrams/crate-structure.png) for the module dependency graph.

See [../diagrams/cli-routing.png](../diagrams/cli-routing.png) for how CLI commands route to daemon API endpoints.

See [../diagrams/request-flow.png](../diagrams/request-flow.png) for the sequence of a DNAT rule add request.
