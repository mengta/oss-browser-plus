#!/usr/bin/env node
// RT B0-021：把 node/i18n 的三语语言包收敛为 Rust 侧可内嵌的 locales.json
// 用法：node tools/gen-bootstrap.mjs [--check]
import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';
import { createRequire } from 'module';

const require = createRequire(import.meta.url);
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const I18N_DIR = path.join(ROOT, 'node', 'i18n');
const OUT = path.join(ROOT, 'src-tauri', 'app', 'assets', 'locales.json');
const checkMode = process.argv.slice(2).includes('--check');

function normalizeLocales(locales) {
  const out = {};
  if (!locales || typeof locales !== 'object') return out;
  for (const key of Object.keys(locales)) {
    const entry = locales[key];
    if (!entry || typeof entry !== 'object') continue;
    out[key] = {
      label: typeof entry.label === 'string' ? entry.label : key,
      content:
        entry.content && typeof entry.content === 'object' && !Array.isArray(entry.content) ? entry.content : {},
    };
  }
  return out;
}

function build() {
  delete require.cache[require.resolve(I18N_DIR)];
  const locales = normalizeLocales(require(I18N_DIR));
  return JSON.stringify(locales, null, 2) + '\n';
}

function main() {
  const content = build();
  const keys = Object.keys(JSON.parse(content));
  if (checkMode) {
    if (!fs.existsSync(OUT)) {
      console.error('FAIL：缺少 src-tauri/app/assets/locales.json');
      process.exit(1);
    }
    const actual = fs.readFileSync(OUT, 'utf8');
    if (actual !== content) {
      console.error('FAIL：locales.json 与 node/i18n 不一致');
      process.exit(1);
    }
    console.log(`PASS：locales.json 已同步（${keys.join(', ')}）`);
    return;
  }
  fs.mkdirSync(path.dirname(OUT), { recursive: true });
  fs.writeFileSync(OUT, content, 'utf8');
  console.log(`生成完成：${keys.join(', ')}（${Buffer.byteLength(content)} 字节）`);
}

main();