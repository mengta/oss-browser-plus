#!/usr/bin/env node
'use strict';

// build.mjs — Tauri-only 前端构建：Vue 渲染层 + bridge shim + 静态资源 → dist/
// 用法：node build.mjs [--watch]
// 说明：Tauri 编译期嵌入 frontendDist=../dist，必须先构建本步再执行 cargo build。

import fs from 'fs';
import crypto from 'crypto';
import path from 'path';
import { fileURLToPath } from 'url';
import * as esbuild from 'esbuild';
import vuePlugin from './tools/esbuild-vue-plugin.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = __dirname;
const DIST = path.join(ROOT, 'dist');
const args = process.argv.slice(2);
const OPTS = { watch: args.includes('--watch') };

const TARGET = {
  platform: process.env.PLATFORM || process.platform,
  arch: process.env.ARCH || process.arch,
};
const TARGET_DIR = `${TARGET.platform}-${TARGET.arch}`;

function walk(dir) {
  const out = [];
  if (!fs.existsSync(dir)) return out;
  for (const name of fs.readdirSync(dir).sort()) {
    const p = path.join(dir, name);
    const st = fs.statSync(p);
    if (st.isDirectory()) out.push(...walk(p));
    else out.push(p);
  }
  return out;
}

function toPosix(p) {
  return p.split(path.sep).join('/');
}

function concatWrite(files, dest) {
  let out = '';
  for (const f of files) {
    out += fs.readFileSync(f, 'utf8');
    if (!out.endsWith('\n')) out += '\n';
    out += '\n';
  }
  fs.mkdirSync(path.dirname(dest), { recursive: true });
  fs.writeFileSync(dest, out);
  console.log('--done', toPosix(path.relative(ROOT, dest)), `(${files.length} files)`);
}

function copyTree(srcDir, destDir, { filter } = {}) {
  if (!fs.existsSync(srcDir)) return;
  for (const f of walk(srcDir)) {
    const rel = toPosix(path.relative(srcDir, f));
    if (filter && !filter(rel)) continue;
    const dest = path.join(destDir, rel);
    fs.mkdirSync(path.dirname(dest), { recursive: true });
    fs.copyFileSync(f, dest);
  }
  console.log('--done', toPosix(path.relative(ROOT, destDir)));
}

function taskAppCSS() {
  console.log('--rebuilding app.css...');
  const files = walk(path.join(ROOT, 'app')).filter((p) => p.endsWith('.css'));
  const order = (p) => {
    if (p.endsWith('bootstrap-subset.css')) return 0;
    if (p.endsWith('vscode-theme.css')) return 2;
    return 1;
  };
  files.sort((a, b) => order(a) - order(b) || a.localeCompare(b));
  concatWrite(files, path.join(DIST, 'app.css'));
}

function taskCopyIcons() {
  copyTree(path.join(ROOT, 'app', 'icons'), path.join(DIST, 'icons'));
}

function taskCopyDocs() {
  copyTree(path.join(ROOT, 'release-notes'), path.join(DIST, 'release-notes'));
}

function taskCopyStatic() {
  const allowed = new Set(['flv.js', 'flv-player.html', 'soft-link.svg']);
  copyTree(path.join(ROOT, 'static'), path.join(DIST, 'static'), {
    filter: (rel) => allowed.has(rel),
  });
}

function recalcCspHashes() {
  const file = path.join(DIST, 'index.html');
  if (!fs.existsSync(file)) return;
  let html = fs.readFileSync(file, 'utf8');
  const hashes = [];
  const re = /<script>([\s\S]*?)<\/script>/g;
  let match;
  while ((match = re.exec(html))) {
    hashes.push("'sha256-" + crypto.createHash('sha256').update(match[1], 'utf8').digest('base64') + "'");
  }
  if (hashes.length === 0) {
    console.log('--done CSP hashes: 0');
    return;
  }
  html = html.replace(
    /(<meta http-equiv="Content-Security-Policy" content=")([^"]*)(")/,
    (all, head, csp, tail) =>
      head + csp.replace(/script-src [^;]*/, 'script-src ' + ["'self'"].concat(hashes).join(' ')) + tail
  );
  fs.writeFileSync(file, html);
  console.log('--done CSP hashes (' + hashes.length + ')');
}

function taskCopyIndexTauri() {
  const src = path.join(ROOT, 'app', 'index.tauri.html');
  if (!fs.existsSync(src)) throw new Error('missing app/index.tauri.html');
  fs.copyFileSync(src, path.join(DIST, 'index.html'));
  console.log('--done index.html (tauri)');
  recalcCspHashes();
}

function taskGenPackageTauri() {
  const info = JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8'));
  delete info.devDependencies;
  delete info.ava;
  delete info.build;
  delete info.main;
  delete info.scripts;
  info.scripts = {};
  fs.writeFileSync(path.join(DIST, 'package.json'), JSON.stringify(info, null, 2));
  console.log('--done dist/package.json (tauri)');
}

async function taskBridgeShim() {
  console.log('--rebuilding bridge.js (shim)...');
  await esbuild.build({
    entryPoints: [path.join(ROOT, 'app', 'bridge', 'shim', 'index.ts')],
    bundle: true,
    platform: 'browser',
    format: 'iife',
    target: 'chrome120',
    outfile: path.join(DIST, 'bridge.js'),
    minify: !OPTS.watch,
    legalComments: 'none',
    sourcemap: false,
    define: {
      'process.env.NODE_ENV': JSON.stringify(OPTS.watch ? 'development' : 'production'),
    },
    logLevel: 'silent',
  });
  console.log('--done dist/bridge.js');
}

async function taskRenderer() {
  console.log('--rebuilding app.js (Vue bundle)...');
  await esbuild.build({
    entryPoints: [path.join(ROOT, 'app', 'renderer', 'main.js')],
    bundle: true,
    platform: 'browser',
    format: 'iife',
    target: 'chrome120',
    outfile: path.join(DIST, 'app.js'),
    plugins: [vuePlugin()],
    loader: { '.svg': 'text', '.css': 'css' },
    minify: !OPTS.watch,
    legalComments: 'none',
    sourcemap: false,
    define: {
      'process.env.NODE_ENV': JSON.stringify(OPTS.watch ? 'development' : 'production'),
    },
    logLevel: 'silent',
  });
  console.log('--done dist/app.js');
}

async function runBuild() {
  fs.rmSync(DIST, { recursive: true, force: true });
  fs.mkdirSync(DIST, { recursive: true });
  console.log(`--target ${TARGET_DIR} (tauri)`);
  taskAppCSS();
  taskCopyIndexTauri();
  taskCopyDocs();
  taskCopyIcons();
  taskCopyStatic();
  taskGenPackageTauri();
  await taskBridgeShim();
  await taskRenderer();
  console.log('--build complete (tauri)');
}

function debounce(fn, ms = 200) {
  let t = null;
  return () => {
    clearTimeout(t);
    t = setTimeout(fn, ms);
  };
}

function watchDir(dir, onChange) {
  if (!fs.existsSync(dir)) return;
  try {
    fs.watch(dir, { recursive: process.platform === 'win32' }, (event, filename) => {
      if (filename) onChange(toPosix(filename));
    });
  } catch {
    for (const name of fs.readdirSync(dir)) {
      const p = path.join(dir, name);
      if (fs.statSync(p).isDirectory()) watchDir(p, onChange);
    }
  }
}

function taskWatch() {
  console.log('--watching app/ static/ release-notes/ (Ctrl+C to exit)');
  const reRenderer = debounce(() => taskRenderer().catch((e) => console.error(e)));
  const reBridge = debounce(() => taskBridgeShim().catch((e) => console.error(e)));
  const reCSS = debounce(taskAppCSS);
  const reIndex = debounce(taskCopyIndexTauri);
  const reIcons = debounce(taskCopyIcons);
  const reStatic = debounce(taskCopyStatic);
  const reDocs = debounce(taskCopyDocs);

  watchDir(path.join(ROOT, 'app'), (name) => {
    if (name.startsWith('renderer/') && /\.(js|vue|css)$/.test(name)) reRenderer();
    else if (name.startsWith('bridge/') && /\.(js|ts)$/.test(name)) reBridge();
    else if (name === 'index.tauri.html') reIndex();
    else if (name.endsWith('.css')) reCSS();
    else if (name.startsWith('icons/')) reIcons();
  });
  watchDir(path.join(ROOT, 'static'), reStatic);
  watchDir(path.join(ROOT, 'release-notes'), reDocs);
}

(async () => {
  try {
    await runBuild();
    if (OPTS.watch) taskWatch();
  } catch (e) {
    console.error('[build] FAILED:', e);
    process.exit(1);
  }
})();