#!/usr/bin/env node
// RT B0-020 / B5-506 前置：Tauri 产物打包（dist + 可执行文件 + custom/ 与 release-notes/ 注入）
// 用法：node tools/pack-tauri.mjs [--dry-run] [--dist=dist] [--out=releases] [--exe=<path>]
// 注意：仅能打包当前平台的产物；跨平台包需在对应系统或 CI matrix 构建。
import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';
import { createRequire } from 'module';
import { spawnSync } from 'child_process';

const require = createRequire(import.meta.url);
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
const dryRun = args.includes('--dry-run');
const argOf = (name) => {
  const hit = args.find((a) => a.startsWith(`--${name}=`));
  return hit ? hit.slice(name.length + 3) : '';
};

const DIST = path.resolve(ROOT, argOf('dist') || 'dist');
const OUT_DIR = path.resolve(ROOT, argOf('out') || 'releases');

function loadCustom() {
  const entry = path.join(ROOT, 'custom', 'index.js');
  if (!fs.existsSync(entry)) return {};
  try {
    delete require.cache[require.resolve(entry)];
    return require(entry);
  } catch (error) {
    console.warn(`custom/index.js 读取失败，使用默认值：${error.message}`);
    return {};
  }
}

function targetName() {
  const explicit = argOf('target');
  if (explicit) return explicit;
  if (process.env.PLATFORM && process.env.ARCH) return `${process.env.PLATFORM}-${process.env.ARCH}`;
  return `${process.platform}-${process.arch}`;
}

function exeName(custom, pkg) {
  const base = custom.appId || pkg.name || 'oss-browser';
  return process.platform === 'win32' ? base + '.exe' : base;
}

function resolveExecutable() {
  const explicit = argOf('exe');
  if (explicit) {
    const resolved = path.resolve(ROOT, explicit);
    if (!fs.existsSync(resolved)) {
      console.error(`TAURI_EXE_MISSING: ${explicit}`);
      process.exit(1);
    }
    return resolved;
  }
  const binary = process.platform === 'win32' ? 'app.exe' : 'app';
  const candidates = [
    path.join(ROOT, 'src-tauri', 'target', 'release', binary),
    path.join(ROOT, 'src-tauri', 'target', 'debug', binary),
  ];
  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) return candidate;
  }
  console.error(
    `TAURI_EXE_MISSING: 未找到可执行文件，请先 cargo build -p app --release；候选：${candidates
      .map((item) => path.relative(ROOT, item))
      .join(', ')}`
  );
  process.exit(1);
}

function injections(custom) {
  const items = [];
  const png = path.join(ROOT, 'custom', 'icon-256.png');
  if (fs.existsSync(png)) items.push({ from: png, to: path.join(DIST, 'icons', 'icon.png') });
  const ico = path.join(ROOT, 'custom', 'icon.ico');
  if (fs.existsSync(ico)) items.push({ from: ico, to: path.join(DIST, 'icons', 'icon.ico') });
  const icns = path.join(ROOT, 'custom', 'icon.icns');
  if (fs.existsSync(icns)) items.push({ from: icns, to: path.join(DIST, 'icons', 'icon.icns') });
  const notes = path.join(ROOT, 'release-notes');
  if (fs.existsSync(notes)) items.push({ from: notes, to: path.join(DIST, 'release-notes') });
  if (custom.logo_png && fs.existsSync(custom.logo_png)) {
    items.push({ from: custom.logo_png, to: path.join(DIST, 'icons', 'logo.png') });
  }
  return items;
}

function copyItem(item) {
  const stat = fs.statSync(item.from);
  if (stat.isDirectory()) {
    fs.mkdirSync(item.to, { recursive: true });
    for (const name of fs.readdirSync(item.from)) {
      const from = path.join(item.from, name);
      const to = path.join(item.to, name);
      if (fs.statSync(from).isDirectory()) copyItem({ from, to });
      else {
        fs.mkdirSync(path.dirname(to), { recursive: true });
        fs.copyFileSync(from, to);
      }
    }
    return;
  }
  fs.mkdirSync(path.dirname(item.to), { recursive: true });
  fs.copyFileSync(item.from, item.to);
}

function rel(file) {
  return path.relative(ROOT, file).split(path.sep).join('/');
}

function archiveName(custom, pkg, target) {
  const appId = custom.appId || pkg.name || 'oss-browser';
  const version = custom.version || pkg.version || '0.0.0';
  return `${appId}-${version}-${target}.zip`;
}

function archive(stagedDir, artifact) {
  if (process.platform === 'win32') {
    return spawnSync(
      'powershell',
      [
        '-NoProfile',
        '-NonInteractive',
        '-Command',
        `Compress-Archive -Path '${stagedDir}\\*' -DestinationPath '${artifact}' -Force`,
      ],
      { stdio: 'inherit' }
    );
  }
  return spawnSync('tar', ['-a', '-c', '-f', path.relative(ROOT, artifact), '-C', stagedDir, '.'], {
    stdio: 'inherit',
    cwd: ROOT,
  });
}

function main() {
  const custom = loadCustom();
  const pkg = JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8'));
  const target = targetName();
  const artifact = path.join(OUT_DIR, archiveName(custom, pkg, target));
  const exe = resolveExecutable();
  const items = injections(custom);
  const required = ['index.html', 'app.js', 'app.css', 'bridge.js', 'package.json'];

  if (!fs.existsSync(DIST)) {
    console.error(`TAURI_DIST_MISSING: ${rel(DIST)} not found（先跑 npm run build -- --tauri）`);
    process.exit(1);
  }
  const missing = required.filter((name) => !fs.existsSync(path.join(DIST, name)));
  if (missing.length > 0) {
    console.error(`TAURI_DIST_INCOMPLETE: ${missing.join(', ')}`);
    process.exit(1);
  }

  console.log(`pack-tauri: dist=${rel(DIST)} target=${target}`);
  console.log(`  产物: ${rel(artifact)}`);
  console.log(`  可执行: ${rel(exe)} -> ${exeName(custom, pkg)}`);
  console.log('  注入清单:');
  if (items.length === 0) console.log('    （无 custom/release-notes 注入）');
  for (const item of items) console.log(`    ${rel(item.from)} -> ${rel(item.to)}`);

  if (dryRun) {
    console.log('DRY-RUN: 未复制、未打包');
    return;
  }

  for (const item of items) copyItem(item);
  fs.mkdirSync(OUT_DIR, { recursive: true });

  const stagedDir = path.join(OUT_DIR, `.staging-${process.pid}`);
  fs.rmSync(stagedDir, { recursive: true, force: true });
  fs.mkdirSync(stagedDir, { recursive: true });
  copyItem({ from: DIST, to: stagedDir });
  copyItem({ from: exe, to: path.join(stagedDir, exeName(custom, pkg)) });

  try {
    const result = archive(stagedDir, artifact);
    if (result.status !== 0) {
      console.error(`TAURI_ARCHIVE_FAILED: archive exited ${result.status}`);
      process.exit(1);
    }
  } finally {
    fs.rmSync(stagedDir, { recursive: true, force: true });
  }
  console.log(`PASS: ${rel(artifact)}`);
}

main();