# DNS zone conversion (cf2ansible, cf2terra)

Turns a BIND zone file into Cloudflare DNS configuration: Ansible tasks or
Terraform resources. Pure CLI work: no daemon, no root, no network.

## Sub-features

- `cf2ansible <zone-file> [zone-name]` emits `community.general.cloudflare_dns` tasks.
- `cf2terra <zone-file> [zone-name] [--zone-id-var <var>]` emits `cloudflare_record` resources.
- Record types: A, AAAA, CNAME, MX, TXT, SRV, TLSA, NS (TLSA is Ansible-only).
- SOA records are skipped; the apex keeps the zone name; SRV/TLSA names are split into service/proto/port fields.
- `; cf_tags=cf-proxied:true|false` on A/AAAA/CNAME sets the Cloudflare proxy flag.
- A TTL of 1 is omitted from the output; any other TTL is emitted.

## How to get to it (user POV)

```bash
lab-ops cf2ansible tests/domain1.id.txt
lab-ops cf2terra tests/domain0.com.txt
lab-ops cf2ansible tests/domain1.id.txt example.com   # zone name override
```

The four `tests/domain*.txt` files are real zone fixtures covering every supported record type.

## Driving it with the lab-ops CLI

```bash
BIN="$PWD/target/debug/lab-ops"
RUN_DIR=/tmp/opencode/verify-lab-ops/$(date -u +%Y%m%dT%H%M%SZ)-dns
mkdir -p "$RUN_DIR"

"$BIN" cf2ansible tests/domain1.id.txt > "$RUN_DIR/01-ansible.yaml" 2> "$RUN_DIR/01-ansible.err"; echo $? > "$RUN_DIR/01-ansible.exit"
"$BIN" cf2terra    tests/domain0.com.txt > "$RUN_DIR/02-terraform.tf" 2> "$RUN_DIR/02-terraform.err"; echo $? > "$RUN_DIR/02-terraform.exit"
```

Prove from the artifacts, not from vibes:

```bash
grep -q 'community.general.cloudflare_dns' "$RUN_DIR/01-ansible.yaml"
grep -q 'api_token: "{{ cloudflare_api_token }}"' "$RUN_DIR/01-ansible.yaml"
grep -q 'cloudflare_record' "$RUN_DIR/02-terraform.tf"
test ! -s "$RUN_DIR/01-ansible.err"
```

## Gotchas

- `zone-name` is the second positional argument, not a flag; `--zone-id-var` is Terraform-only.
- A malformed zone file fails with a color_eyre report on stderr and a non-zero exit: a valid failure-path proof, not a harness break.
- Output is the product: compare fields inside the YAML/HCL, not the exact formatting (indentation, quoting, order are not the contract).