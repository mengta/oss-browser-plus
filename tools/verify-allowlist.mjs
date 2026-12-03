#!/usr/bin/env node
'use strict';

// Tauri-only 能力对账：app/bridge/api-manifest.js ↔ capabilities.generated.ts ↔ generated.rs
// 用法：node tools/verify-allowlist.mjs [--target=tauri]

import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';
import { createRequire } from 'module';

const require = createRequire(import.meta.url);
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const MANIFEST_PATH = path.join(ROOT, 'app/bridge/api-manifest.js');
const TS_PATH = path.join(ROOT, 'app/bridge/capabilities.generated.ts');
const RS_PATH = path.join(ROOT, 'src-tauri/crates/bridge/src/generated.rs');
const CAPABILITIES_PATH = path.join(ROOT, 'src-tauri/capabilities/default.json');

const notes = [];
const violations = [];

function rel(file) {
  return path.relative(ROOT, file).split(path.sep).join('/');
}

function loadManifest() {
  delete require.cache[require.resolve(MANIFEST_PATH)];
  return require(MANIFEST_PATH);
}

function toSnake(name) {
  return name
    .replace(/([a-z0-9])([A-Z])/g, '$1_$2')
    .replace(/([A-Z]+)([A-Z][a-z])/g, '$1_$2')
    .toLowerCase();
}

function expectedSurface(manifest) {
  const commands = [];
  const domains = new Set();
  let exposed = 0;
  for (const domain of Object.keys(manifest.domains || {})) {
    domains.add(domain);
    for (const [method, meta] of Object.entries(manifest.domains[domain].methods || {})) {
      if ((meta || {}).expose === false) continue;
      commands.push(domain + '_' + toSnake(method));
      exposed += 1;
    }
  }
  return { commands, domains, events: Object.keys(manifest.events || {}), exposed };
}

function parseRust(source) {
  const commands = [...source.matchAll(/CommandSpec \{ domain: "([^"]+)", method: "([^"]+)", command: "([^"]+)"(?:, sync: (?:true|false))?, timeout: TimeoutClass::(\w+) \}/g)].map((m) => m[3]);
  const events = [...source.matchAll(/EventSpec \{ name: "([^"]+)"/g)].map((m) => m[1]);
  const declared = {};
  for (const key of ['COMMAND_COUNT', 'DOMAIN_COUNT', 'EVENT_COUNT']) {
    const m = source.match(new RegExp('pub const ' + key + ': usize = (\\d+);'));
    declared[key] = m ? Number(m[1]) : null;
  }
  return { commands, events, declared };
}

function parseTs(source) {
  const commands = [...source.matchAll(/\{ domain: "([^"]+)", method: "([^"]+)", command: "([^"]+)"(?:, expose: (?:true|false))?, sync: (?:true|false), timeoutMs: (?:\d+|null) \}/g)].map((m) => m[3]);
  const exposed = [...source.matchAll(/\{ domain: "([^"]+)", method: "([^"]+)", command: "([^"]+)", expose: (true|false), sync: (?:true|false), timeoutMs: (?:[\d]+|null) \}/g)]
    .filter((m) => m[4] === 'true')
    .map((m) => m[3]);
  const events = [...source.matchAll(/\{ name: "([^"]+)", domain: "/g)].map((m) => m[1]);
  return { commands, exposed, events };
}

function compare(label, expectedList, actualList) {
  const expected = new Set(expectedList);
  const actual = new Set(actualList);
  const missing = [...expected].filter((x) => !actual.has(x));
  const extra = [...actual].filter((x) => !expected.has(x));
  if (missing.length) violations.push(`[${label}] 缺失 ${missing.length} 项：${missing.join(', ')}`);
  if (extra.length) violations.push(`[${label}] 多出 ${extra.length} 项：${extra.join(', ')}`);
}

const missing = [TS_PATH, RS_PATH].filter((file) => !fs.existsSync(file));
if (missing.length) {
  for (const file of missing) violations.push(`缺少生成物 ${rel(file)}（先跑 node tools/gen-capabilities.mjs）`);
} else {
  const manifest = loadManifest();
  const expected = expectedSurface(manifest);
  const ts = parseTs(fs.readFileSync(TS_PATH, 'utf8'));
  const rust = parseRust(fs.readFileSync(RS_PATH, 'utf8'));

  compare('T1 manifest↔generated.rs', expected.commands, rust.commands);
  compare('T1 manifest↔capabilities.generated.ts', expected.commands, ts.exposed);
  compare('T1 capabilities.generated.ts↔generated.rs', ts.exposed, rust.commands);
  compare('T1 事件', expected.events, rust.events);
  compare('T1 事件（TS）', expected.events, ts.events);

  const counts = {
    COMMAND_COUNT: expected.commands.length,
    DOMAIN_COUNT: expected.domains.size,
    EVENT_COUNT: expected.events.length,
  };
  for (const [key, expectedValue] of Object.entries(counts)) {
    if (rust.declared[key] === null) violations.push(`[T1] generated.rs 缺少常量 ${key}`);
    else if (rust.declared[key] !== expectedValue) {
      violations.push(`[T1] generated.rs ${key} 期望 ${expectedValue}，实测 ${rust.declared[key]}`);
    }
  }
  const total = Object.values(manifest.domains || {}).reduce(
    (acc, domain) => acc + Object.keys(domain.methods || {}).length,
    0
  );
  if (ts.commands.length !== total) {
    violations.push(`[T1] capabilities.generated.ts 方法总数与清单不等（实测 ${ts.commands.length}）`);
  }
  notes.push(
    `[T1] Tauri 三方对账：命令 ${rust.commands.length} / 域 ${counts.DOMAIN_COUNT} / 事件 ${counts.EVENT_COUNT} / TS 登记 ${ts.commands.length}（含 expose=false）`
  );
}

if (!fs.existsSync(CAPABILITIES_PATH)) {
  notes.push('[T2] src-tauri/capabilities/default.json 不存在');
} else {
  const raw = fs.readFileSync(CAPABILITIES_PATH, 'utf8');
  for (const plugin of ['fs', 'http', 'shell']) {
    if (new RegExp('"(' + plugin + ')[:\\-]').test(raw)) {
      violations.push(`[T2] capabilities/default.json 不得声明 ${plugin} 插件权限`);
    }
  }
  notes.push('[T2] capabilities/default.json 未声明 fs/http/shell 插件权限');
}

console.log('verify-allowlist：Tauri 能力清单三方对账 + 插件白名单');
for (const note of notes) console.log('  · ' + note);

if (violations.length > 0) {
  console.error(`\nFAIL：检出 ${violations.length} 项违规`);
  for (const item of violations) console.error('  ✗ ' + item);
  process.exit(1);
}

console.log('PASS：能力清单与生成物一致');