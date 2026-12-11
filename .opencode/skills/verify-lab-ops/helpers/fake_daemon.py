#!/usr/bin/env python3
"""Answer natmap client requests over a Unix socket with one canned body.

Verification scaffolding for the verify-lab-ops skill: it lets an agent drive
`lab-ops natmap plan` and `apply --dry-run` without root or iptables. It only
ever answers 200 with a `GET /mappings` body, so it must never be used for a
drive that would write.

Usage:
  fake_daemon.py <socket> [--body none|declared] [--service NAME] [--port N]
                 [--tailnet IP] [--log FILE]

The socket is created at <socket>; the process runs until SIGTERM/SIGINT and
removes the socket on exit. Every request line is appended to --log.
"""

import argparse
import json
import os
import signal
import socket
import threading


def no_mappings():
    return {"docker": [], "dnats": [], "snats": [], "hairpins": [], "policy_routes": []}


def declared_mapping(service, port, tailnet):
    return {
        "docker": [
            {
                "id": 1,
                "request": {
                    "host_addr": f"{tailnet}:{port}",
                    "container_addr": f"127.0.0.1:{port}",
                    "proto": "tcp",
                },
                "container_id": f"service:{service}",
                "container_name": service,
                "rule_comment": f"natmap:service:{service}:{port}",
                "owner": service,
            }
        ],
        "dnats": [],
        "snats": [],
        "hairpins": [],
        "policy_routes": [],
    }


def main():
    parser = argparse.ArgumentParser(description="Fake natmap daemon for verification.")
    parser.add_argument("socket")
    parser.add_argument("--body", choices=["none", "declared"], default="none")
    parser.add_argument("--service", default="fazuh-uptime")
    parser.add_argument("--port", type=int, default=39001)
    parser.add_argument("--tailnet", default="100.64.0.17")
    parser.add_argument("--log")
    args = parser.parse_args()

    if args.body == "none":
        body = json.dumps(no_mappings()).encode()
    else:
        body = json.dumps(declared_mapping(args.service, args.port, args.tailnet)).encode()

    if os.path.exists(args.socket):
        os.unlink(args.socket)
    server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    server.bind(args.socket)
    server.listen(16)
    server.settimeout(0.2)

    stop = threading.Event()
    signal.signal(signal.SIGTERM, lambda *_: stop.set())
    signal.signal(signal.SIGINT, lambda *_: stop.set())

    try:
        while not stop.is_set():
            try:
                conn, _ = server.accept()
            except socket.timeout:
                continue
            conn.settimeout(5)
            request = b""
            while b"\r\n\r\n" not in request:
                chunk = conn.recv(4096)
                if not chunk:
                    break
                request += chunk
            line = request.split(b"\r\n", 1)[0].decode("latin-1")
            if args.log:
                with open(args.log, "a", encoding="utf-8") as log:
                    log.write(line + "\n")
            conn.sendall(
                b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n"
                + f"Content-Length: {len(body)}\r\n\r\n".encode()
                + body
            )
            conn.close()
    finally:
        server.close()
        if os.path.exists(args.socket):
            os.unlink(args.socket)


if __name__ == "__main__":
    main()