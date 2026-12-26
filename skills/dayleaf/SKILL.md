---
name: dayleaf
description: Inspect and safely edit local Dayleaf Markdown workspaces with dayleaf-cli.
---

# Dayleaf CLI (`dayleaf-cli`)

Use `dayleaf-cli` to read and edit local Markdown notes.

## Check availability

```sh
dayleaf-cli --version
```

## Core workspace commands

```sh
dayleaf-cli init [--workspace DIR]
dayleaf-cli ls [SUBDIR] [--json]
dayleaf-cli outline FILE [--json]
dayleaf-cli read FILE [--lines START-END] [--json]
dayleaf-cli write FILE (--text STR | --stdin | --from PATH) [--expect-rev REV] [--dry-run] [--json]
dayleaf-cli guide
```

### Safe editing rules for agents

1. **Read before writing**: run `dayleaf-cli outline FILE` or `dayleaf-cli read FILE --json` first to capture the file's `rev`.
2. **Prevent concurrent overwrites**: pass `--expect-rev REV` on `write`; exit code `4` (`conflict`) means the file changed on disk since you read it — re-read and retry instead of overwriting blindly.
3. **Preview large edits**: pass `--dry-run` on `write` to inspect line hunks before touching disk.
## Exit codes

- `0`: success
- `1`: I/O or internal error (`io`)
- `2`: usage or invalid argument (`usage` / `bad_args`)
- `3`: file or workspace not found (`not_found`)
- `4`: revision conflict (`conflict`, e.g. `--expect-rev` mismatch)
