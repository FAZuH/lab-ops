# lab-ops feature map

One file per user-facing feature this repo can be driven through. Start with
`../SKILL.md` (launch, doctor, evidence, cleanup), then open the matching file.

| Feature | Surface | Needs |
| --- | --- | --- |
| [dns-zone-conversion](dns-zone-conversion.md) | `lab-ops cf2ansible` / `cf2terra` | built binary |
| [natmap-plan-apply](natmap-plan-apply.md) | `lab-ops natmap plan` / `apply` | built binary, python3 |
| [shell-completions](shell-completions.md) | `lab-ops completions` | built binary |
| [dockernet](dockernet.md) | `lab-ops dockernet` | Docker |
| [natmap-daemon-rules](natmap-daemon-rules.md) | `lab-ops natmap daemon` + rule commands | Docker (privileged container) |

Each file answers: what the feature is, how a user reaches it, how to drive it
with the harness, and what proves it worked. When a drive reveals a new trap,
add it to that feature's Gotchas instead of hiding it in a retry.