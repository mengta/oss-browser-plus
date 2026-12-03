# OSS Browser Plus

> **oss-browser-plus** is a maintained fork of [aliyun/oss-browser](https://github.com/aliyun/oss-browser). We keep the upstream git history and Apache-2.0 license, and build our own upgrade and optimization work on top of it.

OSS Browser Plus is a desktop client for Alibaba Cloud OSS / Apsara Stack OSS. The Electron runtime has been removed; the application now runs on **Tauri 2 + a Rust workspace + a Vue 3 renderer**.

## Architecture

- **Shell**: Tauri 2 (WebView2 / WKWebView / WebKitGTK) with a frameless VS Code-style window.
- **Rust backend**: `src-tauri/` workspace with `oss`, `credential`, `storage`, `transfer`, `bridge`, `migrator`, `media-server`, `ram-sts`, `logging`, `mail`, `upgrade` and `updater-helper` crates.
- **Renderer**: Vue 3 + Pinia + Vue Router; CodeMirror 6, dayjs, inline SVG icons, `qrcode-generator`.
- **Capability contract**: `app/bridge/api-manifest.js` is the single source of truth. `tools/gen-capabilities.mjs` generates the TypeScript bridge and Rust command registry; `verify-allowlist` checks the three surfaces stay in sync.
- **No Node.js in the renderer**: every OS / OSS / credential / transfer / upgrade operation goes through the typed `window.ossBrowser` bridge.

## Credentials and data

- AK/SK are encrypted with an OS-protected master key (Windows Credential Manager / macOS Keychain / Linux Secret Service).
- App data lives in `%APPDATA%\oss-browser-plus` on Windows (`~/Library/Application Support/oss-browser-plus` on macOS, `$XDG_DATA_HOME/oss-browser-plus` on Linux).
- Legacy Electron data (`%APPDATA%\oss-browser`, `~/.oss-browser`) is migrated on first start: settings, auth history, mail config, encrypted DEK and transfer progress/favorites.
- Logs redact AK/SK, tokens, passwords, cookies and authorization headers.

## UI and real-account behavior

- Dark+ / Light+ themes, command palette (`Ctrl+Shift+P`), breadcrumb address bar, transfer dock, virtualized file list.
- Accounts limited to a single bucket/directory can sign in even when `ListBuckets` is denied; a full object path can be used as the preset OSS path and resolved through HeadObject.
- OSS V1 request signing uses the raw object key for `CanonicalizedResource` while the URL path is percent-encoded, so keys containing `=`, `+`, spaces or CJK characters work correctly.
- Download probes HEAD first and falls back to `GET Range: bytes=0-0`, surfacing OSS `Code` / `RequestId` when permissions or signatures fail.

## Development

```bash
# Node.js 24 + Rust stable (MSVC on Windows)
npm ci

# 1) build the frontend into dist/ (Tauri embeds it at compile time)
npm run build

# 2) run the desktop app
npm run dev
# equivalently: cargo run --manifest-path src-tauri/Cargo.toml -p app

# 3) local Windows package
cd src-tauri && cargo build -p app --release
cd .. && node tools/pack-tauri.mjs --exe=src-tauri/target/release/app.exe --target=win32-x64
```

Quality gates:

```bash
npm run lint:ci
npm run test:renderer        # Vitest
npm test                     # config parser (ava)
npm run verify:allowlist     # manifest ↔ generated TS/Rust
npm run verify:capabilities  # generated files are fresh
npm run verify:version       # package / tauri.conf / Cargo consistency
npm run gate:line

# Rust
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Tauri E2E (requires a built app; credential-dependent cases skip)
npm run e2e
```

## Release

Pushing a `v*` tag runs `.github/workflows/release.yml`, builds **Windows x64 / Linux x64 / macOS x64** Tauri packages and publishes them to GitHub Releases:

- `oss-browser-plus-<version>-win32-x64.zip`
- `oss-browser-plus-<version>-linux-x64.zip`
- `oss-browser-plus-<version>-darwin-x64.zip`

Latest release: **v2.0.0** — see [Releases](https://github.com/mengta/oss-browser-plus/releases). Full history: [all-releases.md](all-releases.md).

## License and credits

[Apache License 2.0](LICENSE), inherited from the upstream [aliyun/oss-browser](https://github.com/aliyun/oss-browser). Thanks to the upstream authors and all contributors of the OSS ecosystem.