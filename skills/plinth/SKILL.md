---
name: plinth
description: Inspect and safely edit local Plinth Markdown workspaces with plinth-cli.
---

# Plinth CLI (`plinth-cli`)

Use `plinth-cli` to read and edit local Markdown notes.

## Check availability

```sh
plinth-cli --version
```

## Core workspace commands

```sh
plinth-cli init [--workspace DIR]
plinth-cli ls [SUBDIR] [--json]
plinth-cli outline FILE [--json]
plinth-cli read FILE [--lines START-END] [--json]
plinth-cli write FILE (--text STR | --stdin | --from PATH) [--expect-rev REV] [--dry-run] [--json]
plinth-cli guide
```

### Safe editing rules for agents

1. **Read before writing**: run `plinth-cli outline FILE` or `plinth-cli read FILE --json` first to capture the file's `rev`.
2. **Prevent concurrent overwrites**: pass `--expect-rev REV` on `write`; exit code `4` (`conflict`) means the file changed on disk since you read it — re-read and retry instead of overwriting blindly.
3. **Preview large edits**: pass `--dry-run` on `write` to inspect line hunks before touching disk.
## Exit codes

- `0`: success
- `1`: I/O or internal error (`io`)
- `2`: usage or invalid argument (`usage` / `bad_args`)
- `3`: file or workspace not found (`not_found`)
- `4`: revision conflict (`conflict`, e.g. `--expect-rev` mismatch)
