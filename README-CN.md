# OSS Browser Plus

> **oss-browser-plus** fork 自 [aliyun/oss-browser](https://github.com/aliyun/oss-browser)，保留上游提交记录与 Apache-2.0 许可，并在其基础上持续进行升级与优化。

OSS Browser Plus 是阿里云 OSS / 专有云 OSS 桌面客户端。Electron 运行时已移除，当前版本基于 **Tauri 2 + Rust workspace + Vue 3 渲染层**。

## 架构

- **外壳**：Tauri 2（Windows WebView2 / macOS WKWebView / Linux WebKitGTK），VS Code 风格无边框窗口。
- **Rust 后端**：`src-tauri/` workspace，包含 `oss`、`credential`、`storage`、`transfer`、`bridge`、`migrator`、`media-server`、`ram-sts`、`logging`、`mail`、`upgrade`、`updater-helper` 等 crate。
- **渲染层**：Vue 3 + Pinia + Vue Router；CodeMirror 6、dayjs、内联 SVG 图标、`qrcode-generator`。
- **能力契约**：`app/bridge/api-manifest.js` 是唯一来源，`tools/gen-capabilities.mjs` 生成 TypeScript bridge 与 Rust 命令注册表，`verify-allowlist` 校验三方一致。
- **渲染层无 Node.js**：系统、OSS、凭证、传输、升级等操作全部经类型化的 `window.ossBrowser` bridge。

## 凭证与数据

- AK/SK 使用系统保护的 master key 加密（Windows 凭据管理器 / macOS Keychain / Linux Secret Service）。
- 应用数据目录：Windows 为 `%APPDATA%\oss-browser-plus`，macOS 为 `~/Library/Application Support/oss-browser-plus`，Linux 为 `$XDG_DATA_HOME/oss-browser-plus`。
- 首次启动自动迁移旧 Electron 数据（`%APPDATA%\oss-browser`、`~/.oss-browser`）：设置、AK 历史、邮件配置、加密 DEK、传输进度/收藏。
- 日志对 AK/SK、token、密码、Cookie、Authorization 等字段脱敏。

## UI 与真实账号适配

- Dark+ / Light+ 双主题、命令面板（`Ctrl+Shift+P`）、面包屑地址栏、传输面板、虚拟滚动文件列表。
- 只有单个 Bucket / 目录权限的账号，即使 `ListBuckets` 被拒也可登录；预设 OSS 路径可填完整对象地址，通过 HeadObject 直接展示。
- OSS V1 签名使用原始 object key 作为 `CanonicalizedResource`，URL 路径单独百分号编码；因此包含 `=`、`+`、空格、中文的目录/文件可正常下载。
- 下载先探测 HEAD，失败时回退 `GET Range: bytes=0-0`，并透出 OSS `Code` / `RequestId`，便于定位权限或签名问题。

## 开发

```bash
# Node.js 24 + Rust stable（Windows 需 MSVC）
npm ci

# 1) 构建前端到 dist/（Tauri 编译期嵌入）
npm run build

# 2) 启动桌面应用
npm run dev
# 等价：cargo run --manifest-path src-tauri/Cargo.toml -p app

# 3) 本地 Windows 打包
cd src-tauri && cargo build -p app --release
cd .. && node tools/pack-tauri.mjs --exe=src-tauri/target/release/app.exe --target=win32-x64
```

质量门禁：

```bash
npm run lint:ci
npm run test:renderer        # Vitest
npm test                     # 配置解析器（ava）
npm run verify:allowlist     # manifest ↔ 生成的 TS/Rust
npm run verify:capabilities  # 生成物是否最新
npm run verify:version       # package / tauri.conf / Cargo 版本一致
npm run gate:line

# Rust
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Tauri E2E（需先构建应用；依赖凭证的用例自动 skip）
npm run e2e
```

## 发布

推送 `v*` tag 后，`.github/workflows/release.yml` 会构建 **Windows x64 / Linux x64 / macOS x64** 三个 Tauri 包并发布到 GitHub Releases：

- `oss-browser-plus-<version>-win32-x64.zip`
- `oss-browser-plus-<version>-linux-x64.zip`
- `oss-browser-plus-<version>-darwin-x64.zip`

最新版本：**v2.0.1** — 见 [Releases](https://github.com/mengta/oss-browser-plus/releases)。历史版本见 [all-releases.md](all-releases.md)。

## 许可与致谢

[Apache License 2.0](LICENSE)，继承自上游 [aliyun/oss-browser](https://github.com/aliyun/oss-browser)。感谢上游作者与 OSS 生态的贡献者。