# Dayleaf Repository Guidelines

Single-owner repository at `https://github.com/tavricccc/dayleaf` (Apache-2.0).

## Branches & Commits

- **`main` is the main line.** Work on task branches and merge locally into `main`.
- No issue-first ritual and no `dev` branch.
- **Never push to `DEEIX-AI`.**
- Use Conventional Commits in printable ASCII (`type: subject` or `type(scope): subject`). No AI attribution or `Co-authored-by` trailers.
- Keep commits clean and self-contained.

## Verification

Run the checks that match your changes:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --no-fail-fast
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
node release/common/check-release.mjs
node --test release/common/release.test.mjs
```

## Conventions

- **Trilingual UI strings**: user-facing Fluent strings live in `crates/dayleaf-i18n/locales/en-US/`, `zh-CN/`, and `zh-TW/`. Keep all three in sync.
- **Web app**: lives in `cloud/dayleaf-sync-worker/public/`.
- **Single version source of truth**: release version lives in root `VERSION`.
- **Stable platform identifiers**: keep `io.github.tavricccc.dayleaf`, the iOS bundle ID, and the Windows MSI `UpgradeCode` unchanged.

## iOS Development from Windows

Do everything Windows can do on Windows, including building the Rust core. Use the Mac only for Xcode, the simulator, and iOS tests. Do not install Rust on the Mac.

- **SSH**: `ssh macos` (configured in `~/.ssh/config`). Use `ssh -o BatchMode=yes macos '<command>'` in scripts.
- **Shell on Mac**: non-login zsh; pass longer scripts to `ssh macos bash -s`.
- **On the Mac**: clone is in `~/projects/dayleaf`, XcodeGen is unpacked in `~/tools/xcodegen`.
- **Build and open**: commit, then run `bash scripts/ios-mac.sh` in Git Bash on Windows (`DAYLEAF_SIMULATOR="iPad mini (A17 Pro)"` to pick another device; log is `ios/build.log`).
- **One-time setup**: `rustup target add x86_64-apple-ios`.
- **Screenshot**: `ssh macos 'xcrun simctl io booted screenshot /tmp/dayleaf.png'`, then `scp macos:/tmp/dayleaf.png <path>`.

## Build Artifacts & Disk Footprint

- Keep `[profile.dev]` at `debug = false`, `incremental = false`, `strip = "symbols"` in `Cargo.toml`. Never commit `debug = true` or `line-tables-only`.
- Avoid extra `--target-dir` or profile trees; remove temporary target subdirectories when done.
- Keep local `target/` managed by `mbx` (`build_script_execution = false`, automatic GC enabled) and run `mbx gc` when local artifacts grow.
