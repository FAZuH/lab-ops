# lab-ops Usage Guide

## Installation

```bash
cargo build --release
sudo cp target/release/lab-ops /usr/local/bin/
```

## dockernet

Lists Docker container network information.

```bash
lab-ops dockernet
```

Displays a table with container names, network names, IP addresses, and port bindings. Table headers are colorized when ANSI is enabled.

---

## cf2ansible

Converts BIND DNS zone files into Ansible tasks for Cloudflare DNS management.

Uses the `community.general.cloudflare_dns` module to manage DNS records for a Cloudflare zone.

```bash
lab-ops cf2ansible /path/to/zone-file.txt

# Override the zone name (defaults to SOA record)
lab-ops cf2ansible /path/to/zone-file.txt example.com
```

Output is YAML with tasks using `community.general.cloudflare_dns`.

### Supported record types

`A`, `AAAA`, `CNAME`, `MX`, `TXT`, `SRV`, `TLSA`, `NS`

### Cloudflare proxied status

Annotate `A`, `AAAA`, or `CNAME` records with an inline comment to set the Cloudflare proxy flag:

```
example.com.  1  IN  A  203.0.113.1  ; cf_tags=cf-proxied:true
mail.example.com.  1  IN  A  192.0.2.1  ; cf_tags=cf-proxied:false
```

Each task outputs an `api_token` variable reference (`{{ cloudflare_api_token }}`). Set this in your Ansible vars or vault.

---

## cf2terra

Converts BIND DNS zone files into Terraform `cloudflare_record` resources.

```bash
lab-ops cf2terra /path/to/zone-file.txt

# Override the zone name (defaults to SOA record)
lab-ops cf2terra /path/to/zone-file.txt example.com

# Specify a custom zone ID variable
lab-ops cf2terra /path/to/zone-file.txt example.com --zone-id-var var.cloudflare_zone_id
```

### Supported record types

`A`, `AAAA`, `CNAME`, `MX`, `TXT`, `SRV`, `NS` (TLSA not supported by the Terraform provider)

### Cloudflare proxied status

Same inline annotation syntax as `cf2ansible` — add `; cf_tags=cf-proxied:true|false` on `A`, `AAAA`, or `CNAME` records.

---

## natmap

```bash
lab-ops natmap <command> [args...]
```

Manage iptables NAT rules for static VMs and dynamic Docker port remapping. All rule management commands communicate with the natmap daemon via Unix socket. See [docs/natmap/usage.md](../natmap/usage.md) for full documentation.
