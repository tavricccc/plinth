# Dayleaf Repository Collaboration & Git Rules

This file defines the mandatory Git, commit, verification, and release rules for human and AI contributors working in `https://github.com/tavricccc/dayleaf`.

## Issue-First Workflow

Before writing code for any feature, optimization, or bug fix:

1. **Search existing open issues first**: check `gh issue list -R tavricccc/dayleaf --state open` (or GitHub search) to see if an issue already tracks the work.
2. **Create an issue if none exists**: file one following the matching template under `.github/ISSUE_TEMPLATE/` (`bug_report.yml`, `feature_request.yml`, or `documentation.yml`) and claim it immediately via `--assignee @me` (`gh issue create --assignee @me ...`).
3. **Claim an existing open issue**: before starting implementation, assign yourself (`gh issue edit <N> --add-assignee @me`) so progress and ownership stay visible.
4. **Implement and link**: branch from latest `origin/dev`, verify locally, and link the issue in the PR body with `Closes #<N>` or `Fixes #<N>` so merging closes the issue automatically and release notes can reference it directly.

- **Exemptions**: trivial documentation/typo fixes, CI workflow maintenance, and release preparation PRs (`chore: prepare vX.Y.Z`).

## Branches and Pull Requests

- **`dev` is the default integration branch**; **`main` is the release baseline**.
- Both `dev` and `main` are protected by repository rulesets:
  - Never commit directly to `dev` or `main` on shared remotes.
  - Never push directly to `dev` or `main`, never force-push shared branches, and never delete `v*` release tags.
- **Task branches**: always branch from the latest `origin/dev` using `<type>/<topic>` in lowercase English with hyphens (for example `feat/workspace-search`, `fix/windows-ci`, `chore/git-workflow`). Allowed prefixes: `feat/`, `fix/`, `perf/`, `refactor/`, `chore/`, `release/`, `hotfix/`.
- **Development PRs**: target `dev`. Keep each PR focused on a single concern. Development PRs are merged into `dev` with a **merge commit** after required checks pass, and head branches are automatically deleted on merge. Keep every commit in the PR clean and self-contained.
- **Release / promotion PRs**: only `tavricccc/dayleaf:dev` may be merged into `main`, using a **merge commit** (never squash/rebase `dev` into `main`). Every promotion into `main` must advance `VERSION` to an unreleased SemVer string and add matching entries to `CHANGELOG.md` and `CHANGELOG.zh-CN.md`.

## Commit Messages and PR Titles

- Every commit subject and pull request title must use Conventional Commits in printable ASCII:
  - Format: `type: subject` or `type(scope): subject`
  - Allowed `type`: `build`, `chore`, `ci`, `docs`, `feat`, `fix`, `perf`, `refactor`, `revert`, `style`, `test`
  - Optional `scope`: lowercase letters, digits, and hyphens, comma-separated (`a-z0-9` and `-`)
  - `subject`: imperative English description in printable ASCII only (no CJK characters, full-width punctuation, or emoji)
  - Optional body: explain *why* the change is needed, wrapped at 72 columns
- Exempt subjects: `Revert "..."`, `fixup! ...`, `squash! ...`, `amend! ...`, merge commits, and `Merge ...` titles on `dev -> main` PRs.
- Validate locally before pushing:

```bash
bash scripts/check-commits.sh origin/dev HEAD 'chore: describe your PR title'
```

## Pre-PR Verification

Run the local checks that correspond to your changes before opening or updating a pull request (CI enforces them with warnings denied on Windows):

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked --no-fail-fast
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
node release/common/check-release.mjs
node --test release/common/release.test.mjs
```

## iOS Development from Windows

Do everything that Windows can do on Windows, including building the Rust core. Use the Mac only for what needs Xcode: building the Swift app, the simulator, and the iOS tests. Do not install Rust on the Mac.

- **SSH**: connect with `ssh macos`. The address, user, and key belong in `~/.ssh/config` on the Windows machine; never commit them, the repository is public. Use `ssh -o BatchMode=yes macos '<command>'` in scripts so that a missing key fails instead of asking for a password.
- **Shell on the Mac**: commands run in a non-login zsh, which does not read `.zprofile` and stops at a glob that matches nothing. Pass longer scripts to `ssh macos bash -s`.
- **On the Mac**: the clone is in `~/projects/dayleaf`, and XcodeGen is unpacked in `~/tools/xcodegen` (not installed system-wide).
- **Build and open the app**: commit, then run this in Git Bash on Windows:

```bash
bash scripts/ios-mac.sh
```

It builds the Rust core for `x86_64-apple-ios` on Windows, sends the commit and the library to the Mac over SSH, builds the app there, and opens it in the simulator. Nothing is pushed to GitHub. Set `DAYLEAF_SIMULATOR="iPad mini (A17 Pro)"` to pick another device. The full build log is `ios/build.log` on the Mac.

- **One-time setup on Windows**: `rustup target add x86_64-apple-ios`.
- **Edit on Windows only**: the script stops instead of overwriting commits or conflicting edits made on the Mac.
- **Screenshot**: `ssh macos 'xcrun simctl io booted screenshot /tmp/dayleaf.png'`, then `scp macos:/tmp/dayleaf.png <path>`.

## Changelog and Release Notes Standard

- Both `CHANGELOG.md` and `CHANGELOG.zh-CN.md` follow Winc-style categorized release notes under each `## <version> · YYYY-MM-DD` heading (omit empty categories):
  - `CHANGELOG.md`: `### ✨ Feature`, `### ⚡ Optimization`, `### 🐛 Fixed`
  - `CHANGELOG.zh-CN.md`: `### ✨ 新功能`, `### ⚡ 优化与性能`, `### 🐛 问题修复`
- Write one concise, user-facing bullet per change (avoid bundling unrelated changes into one paragraph).
- **Reference rule**: append the resolved Issue link `([#N](https://github.com/tavricccc/dayleaf/issues/N))` at the end of the bullet when an Issue exists; for internal improvements or fixes with no separate Issue, append the PR link `([#N](https://github.com/tavricccc/dayleaf/pull/N))`. Separate multiple links with `, `. Never fabricate numbers for historical commits that had no PR or Issue.
- Keep `CHANGELOG.md` and `CHANGELOG.zh-CN.md` strictly aligned across versions, categories, and references. `node release/common/check-release.mjs` validates both structure and categories.
- GitHub Release bodies are generated automatically by `release/common/publish.mjs` from the matching `CHANGELOG.md` version section, followed by the `### ⏬ Download` asset table and a link to `CHANGELOG.zh-CN.md`.

## Repository Conventions

- **Bilingual UI strings**: user-facing Fluent strings live in `crates/dayleaf-i18n/locales/en-US/` and `crates/dayleaf-i18n/locales/zh-CN/` and must be added/updated in both languages together.
- **Single version source of truth**: release versions live exclusively in root `VERSION`; do not add per-crate versions in `Cargo.toml`.
- **Keep shipped platform identifiers stable**: do **not** change `io.github.tavricccc.dayleaf`, the iOS bundle ID, or the Windows MSI `UpgradeCode` without an explicit, coordinated migration plan.
- See `.github/CONTRIBUTING.md` for coding style and `release/README.md` for the full release runbook.

## Build Artifacts & Disk Footprint

- **Minimize local artifacts aggressively** (disk space wins over local debugger ergonomics): keep `[profile.dev]` at `debug = false`, `incremental = false`, `strip = "symbols"` (and `build-override` / `package."*"` stripped) in `Cargo.toml`. Never re-enable `debug = true` or `line-tables-only` in committed config; enable it only temporarily when actively debugging and revert before commit.
- **No unbounded multi-profile/target sprawl**: avoid creating extra custom `--target-dir` or profile trees (`target/lint`, `target/clippy`, cross-target dirs) unless needed for the current task, and remove temporary target subdirectories when done.
- **Let `mbx` manage & prune targets**: keep local `target/` managed by `mbx` (`build_script_execution = false`, automatic GC enabled) and run `mbx gc` when local artifacts grow.
