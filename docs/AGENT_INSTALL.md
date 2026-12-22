# Installing Plinth CLI & Skill for AI Agents

These instructions are for an AI coding agent (Claude Code, Codex, Cursor, or another assistant) when a user asks to connect or install the Plinth skill and CLI. Follow the steps in order. Ask the user before modifying their shell profile.

Plinth is a local-first Markdown writing workspace. Your notes stay standard `.md` files on disk, while the headless **`plinth-cli`** tool reads and writes workspace documents safely (with `--expect-rev` optimistic locking, local write locks, `--dry-run` diffs, and `--json` output). The `plinth` skill (`skills/plinth/`) teaches your agent how to use it.

---

## 1. Check or Install `plinth-cli`

First check if `plinth-cli` is already on `PATH`:

```sh
plinth-cli --version
```

If it prints `plinth-cli <version>`, proceed to Step 2. Otherwise:

- **Windows**: `plinth-cli.exe` sits beside `plinth.exe` in the installation folder (or add it to user `PATH`).
- **From Source Checkout**:

  ```sh
  cargo build --release -p plinth-cli
  ```

  Then use `target/release/plinth-cli.exe`, or add its folder to the user `PATH`.

---

## 2. Install the Plinth Skill

The universal skill lives in `skills/plinth/` (`SKILL.md`). Install it with the [skills](https://github.com/vercel-labs/skills) CLI (requires Node.js):

### Claude Code

```sh
npx skills add DEEIX-AI/plinth -g -a claude-code -y
```

### Codex

```sh
npx skills add DEEIX-AI/plinth -g -a codex -y
```

### Other Agents

```sh
npx skills add DEEIX-AI/plinth -g -y
```

Without Node.js, copy `skills/plinth/` directly into your agent's skills folder (e.g., `~/.claude/skills/plinth/` or `~/.agents/skills/plinth/`).

---

## 3. Verify

```sh
plinth-cli --version
plinth-cli ls --workspace <WORKSPACE_DIR> --json
plinth-cli guide
```
