# 定制 OSS Browser Plus

本目录用于定制应用名称、图标与关于信息。修改后重新构建即可。

## 配置

编辑 `custom/index.js`：

- `title`：窗口标题
- `appId`：应用标识（也用于数据目录名与打包产物前缀）
- `appName`：各语言显示名
- `logo_*`：图标源文件
- `about_html`：关于页内容

## 图标（单源维护）

Logo 只需修改本目录的 4 个文件，其余位置由生成器自动同步：

- `icon.png`：512×512（关于页 logo 源）
- `icon-256.png`：256×256（Tauri 打包图标源）
- `icon.ico`：多尺寸（16–256）
- `icon.icns`：macOS

```bash
node tools/gen-icons.mjs        # 同步到 src-tauri/icons/ 与 app/icons/
node tools/gen-icons.mjs --check  # CI 校验一致性
```

## 构建

```bash
npm ci
npm run build
cd src-tauri && cargo build -p app --release
cd ..
node tools/pack-tauri.mjs --exe=src-tauri/target/release/app.exe --target=win32-x64
```

产物位于 `releases/oss-browser-plus-<version>-<platform>-<arch>.zip`。三平台发布由 `.github/workflows/release.yml` 在 `v*` tag 上自动完成。