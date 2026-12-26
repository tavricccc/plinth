# Dayleaf

A day-by-day notebook of plain Markdown files: today's page, diary, tasks, and notes. Runs on Windows, iPhone/iPad, and the web, with an optional self-hosted sync server on Cloudflare Workers and MCP tools.

[中文](README.zh-CN.md)

## Build

- **Windows desktop**: `cargo build --release -p dayleaf`
- **CLI**: `cargo build --release -p dayleaf-cli`
- **iOS**: build the Rust core on Windows with `bash scripts/ios-mac.sh` (see `AGENTS.md` for Mac setup)
- **Web app & sync server**: `cloud/dayleaf-sync-worker/` (static web app in `cloud/dayleaf-sync-worker/public/`)

## Credits

Dayleaf is an independent derivative work licensed under the Apache License 2.0. It is based on [Plinth](https://github.com/DEEIX-AI/plinth) (Copyright 2026 Loosand and Plinth contributors) and [Winc](https://github.com/DEEIX-AI/Winc) (Copyright 2026 Chenyme and DEEIX AI). See [NOTICE](NOTICE) for full attributions and third-party licenses.
