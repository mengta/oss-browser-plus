# 定制 OSS Browser Plus

本目录用于定制应用名称、图标与关于信息。修改后重新构建即可。

## 配置

编辑 `custom/index.js`：

- `title`：窗口标题
- `appId`：应用标识（也用于数据目录名与打包产物前缀）
- `appName`：各语言显示名
- `logo_*`：图标源文件
- `about_html`：关于页内容

图标由 `node tools/gen-icons.mjs` 生成到 `app/icons/`，Tauri 构建时使用这些图标。

## 构建

```bash
npm ci
npm run build
cd src-tauri && cargo build -p app --release
cd ..
node tools/pack-tauri.mjs --exe=src-tauri/target/release/app.exe --target=win32-x64
```

产物位于 `releases/oss-browser-plus-<version>-<platform>-<arch>.zip`。三平台发布由 `.github/workflows/release.yml` 在 `v*` tag 上自动完成。