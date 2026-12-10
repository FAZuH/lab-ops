# Shell completions

Generates the dynamic completion registration for each supported shell,
either to stdout or as files in a directory.

## Sub-features

- `completions bash|zsh|fish|powershell|elvish` prints the script.
- `--dir <path>` writes the shell's conventional filename instead: `lab-ops`, `_lab-ops`, `lab-ops.fish`, `_lab-ops.ps1`, `lab-ops.elv`.
- zsh on stdout drops the leading `#compdef` line so `eval "$(...)"` is safe; a written file keeps it.

## How to get to it (user POV)

```bash
eval "$(lab-ops completions bash)"
eval "$(lab-ops completions zsh)"
lab-ops completions fish --dir ~/.config/fish/completions
```

## Driving it with the lab-ops CLI

```bash
BIN="$PWD/target/debug/lab-ops"
RUN_DIR=/tmp/opencode/verify-lab-ops/$(date -u +%Y%m%dT%H%M%SZ)-completions
mkdir -p "$RUN_DIR/out"

for shell in bash zsh fish powershell elvish; do
  "$BIN" completions "$shell" > "$RUN_DIR/stdout-$shell.txt" 2> "$RUN_DIR/stdout-$shell.err"
  echo $? > "$RUN_DIR/stdout-$shell.exit"
done
"$BIN" completions zsh --dir "$RUN_DIR/out" > "$RUN_DIR/dir.out" 2>&1; echo $? > "$RUN_DIR/dir.exit"
```

Proof: every `*.exit` file is `0`, every stdout file is non-empty,
`$RUN_DIR/out/_lab-ops` exists, and the zsh stdout file has no `#compdef` line
while `$RUN_DIR/out/_lab-ops` does.

## Gotchas

- The `COMPLETE` environment variable only matters to the shell's dynamic
  completion callback; a plain `completions` call is deterministic.
- `--dir` is the output directory, not the filename: the conventional name is
  chosen per shell.