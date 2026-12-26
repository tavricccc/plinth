# Installing Dayleaf CLI & Skill for AI Agents

These instructions are for an AI coding agent (Claude Code, Codex, Cursor, or another assistant) when a user asks to connect or install the Dayleaf skill and CLI. Follow the steps in order. Ask the user before modifying their shell profile.

Dayleaf is a local-first Markdown writing workspace. Your notes stay standard `.md` files on disk, while the headless **`dayleaf-cli`** tool reads and writes workspace documents safely (with `--expect-rev` optimistic locking, local write locks, `--dry-run` diffs, and `--json` output). The `dayleaf` skill (`skills/dayleaf/`) teaches your agent how to use it.

---

## 1. Check or Install `dayleaf-cli`

First check if `dayleaf-cli` is already on `PATH`:

```sh
dayleaf-cli --version
```

If it prints `dayleaf-cli <version>`, proceed to Step 2. Otherwise:

- **Windows**: `dayleaf-cli.exe` sits beside `dayleaf.exe` in the installation folder (or add it to user `PATH`).
- **From Source Checkout**:

  ```sh
  cargo build --release -p dayleaf-cli
  ```

  Then use `target/release/dayleaf-cli.exe`, or add its folder to the user `PATH`.

---

## 2. Install the Dayleaf Skill

The universal skill lives in `skills/dayleaf/` (`SKILL.md`). Install it with the [skills](https://github.com/vercel-labs/skills) CLI (requires Node.js):

### Claude Code

```sh
npx skills add tavricccc/dayleaf -g -a claude-code -y
```

### Codex

```sh
npx skills add tavricccc/dayleaf -g -a codex -y
```

### Other Agents

```sh
npx skills add tavricccc/dayleaf -g -y
```

Without Node.js, copy `skills/dayleaf/` directly into your agent's skills folder (e.g., `~/.claude/skills/dayleaf/` or `~/.agents/skills/dayleaf/`).

---

## 3. Verify

```sh
dayleaf-cli --version
dayleaf-cli ls --workspace <WORKSPACE_DIR> --json
dayleaf-cli guide
```
