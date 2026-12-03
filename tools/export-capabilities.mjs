#!/usr/bin/env node
// RT PREP-01：能力清单冻结导出（api-manifest.js → capabilities.json + capabilities.csv）
// 用法：node tools/export-capabilities.mjs [--out <dir>] [--check] [--expect=electron|tauri]
import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';
import { createRequire } from 'module';

const require = createRequire(import.meta.url);
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const MANIFEST_PATH = path.join(ROOT, 'app/preload/api-manifest.js');
const IPC_PATH = path.join(ROOT, 'app/renderer/services/ipc.js');
const BASELINE_PATH = path.join(ROOT, 'tools/capability-baseline.json');

const args = process.argv.slice(2);
const checkMode = args.includes('--check');
const outFlagIndex = args.findIndex((a) => a === '--out' || a.startsWith('--out='));
let outDir = 'docs/tauri-baseline';
if (outFlagIndex >= 0) {
  const flag = args[outFlagIndex];
  outDir = flag.startsWith('--out=') ? flag.slice(6) : args[outFlagIndex + 1] || '';
  if (!outDir || outDir.startsWith('--')) throw new Error('--out 缺少目录参数');
}
outDir = path.resolve(ROOT, outDir);
const expectArg = (args.find((a) => a.startsWith('--expect=')) || '--expect=electron').slice(9);

function loadManifest() {
  delete require.cache[require.resolve(MANIFEST_PATH)];
  return require(MANIFEST_PATH);
}

// 超时口径与 app/renderer/services/ipc.js:1-16 同源；此处内联并读取源文件常量做一致性自检
function ipcTimeouts() {
  const src = fs.readFileSync(IPC_PATH, 'utf8');
  const pick = (name) => {
    const m = src.match(new RegExp('export\\s+const\\s+' + name + '\\s*=\\s*(\\d+)'));
    return m ? Number(m[1]) : null;
  };
  const values = { DEFAULT_TIMEOUT: pick('DEFAULT_TIMEOUT'), DIALOG_TIMEOUT: pick('DIALOG_TIMEOUT'), MAIL_TIMEOUT: pick('MAIL_TIMEOUT') };
  if (!values.DEFAULT_TIMEOUT || !values.DIALOG_TIMEOUT || !values.MAIL_TIMEOUT) {
    throw new Error('无法从 app/renderer/services/ipc.js 读取超时常量');
  }
  return values;
}

function build() {
  const manifest = loadManifest();
  const timeouts = ipcTimeouts();
  const resolveTimeout = (domain, method) => {
    if (domain === 'transfer') return 0;
    if (domain === 'system' && method === 'showOpenDialog') return timeouts.DIALOG_TIMEOUT;
    if (domain === 'mail' && (method === 'sendTest' || method === 'send')) return timeouts.MAIL_TIMEOUT;
    return timeouts.DEFAULT_TIMEOUT;
  };

  const domains = [];
  const rows = [];
  const totals = { domains: 0, methods: 0, exposed: 0, sync: 0, events: 0 };

  for (const domain of Object.keys(manifest.domains || {})) {
    const entry = manifest.domains[domain] || {};
    const methods = entry.methods || {};
    const outMethods = [];
    for (const method of Object.keys(methods)) {
      const meta = methods[method] || {};
      const exposed = meta.expose !== false;
      const sync = meta.sync === true;
      const row = {
        name: method,
        exposed,
        sync,
        timeoutMs: resolveTimeout(domain, method),
        channel: meta.channel === undefined ? null : meta.channel,
        scope: meta.scope || '',
        purpose: meta.purpose || '',
        params: meta.params || '',
        result: meta.result || '',
      };
      outMethods.push(row);
      rows.push({
        domain,
        method,
        exposed: exposed ? 'true' : 'false',
        sync: sync ? 'true' : 'false',
        timeoutMs: String(row.timeoutMs),
        channel: row.channel === null ? '' : String(row.channel),
        scope: row.scope,
        purpose: row.purpose,
      });
      totals.methods += 1;
      if (exposed) totals.exposed += 1;
      if (sync) totals.sync += 1;
    }
    domains.push({ name: domain, note: entry.note || '', methods: outMethods });
    totals.domains += 1;
  }

  const events = Object.keys(manifest.events || {}).map((name) => {
    const meta = manifest.events[name] || {};
    return {
      name,
      domain: meta.domain || '',
      subscribe: meta.subscribe || null,
      unsubscribe: meta.unsubscribe || null,
      payload: meta.payload || '',
      note: meta.note || '',
    };
  });
  totals.events = events.length;

  const json = {
    generatedFrom: 'app/preload/api-manifest.js',
    manifestVersion: manifest.version || '',
    totals,
    domains,
    events,
  };

  const header = ['domain', 'method', 'exposed', 'sync', 'timeoutMs', 'channel', 'scope', 'purpose'];
  const csvCell = (value) => {
    const text = String(value == null ? '' : value);
    return /[",\n\r]/.test(text) ? '"' + text.replace(/"/g, '""') + '"' : text;
  };
  const csv = [header.join(',')]
    .concat(rows.map((r) => header.map((h) => csvCell(r[h])).join(',')))
    .join('\n') + '\n';

  return { json: JSON.stringify(json, null, 2) + '\n', csv, totals };
}

function checkBaseline(totals) {
  if (!fs.existsSync(BASELINE_PATH)) return [];
  const baseline = JSON.parse(fs.readFileSync(BASELINE_PATH, 'utf8'));
  const expected = baseline[expectArg];
  if (!expected) return [];
  const problems = [];
  for (const key of ['domains', 'methods', 'exposed', 'sync', 'events']) {
    if (expected[key] !== totals[key]) {
      problems.push(`基数不符（${expectArg}）：${key} 期望 ${expected[key]}，实测 ${totals[key]}`);
    }
  }
  return problems;
}

function firstDiff(expected, actual) {
  const e = expected.split('\n');
  const a = actual.split('\n');
  const n = Math.max(e.length, a.length);
  for (let i = 0; i < n; i += 1) {
    if ((e[i] || '') !== (a[i] || '')) return `第 ${i + 1} 行不同：期望 ${JSON.stringify(e[i] || '')}，实测 ${JSON.stringify(a[i] || '')}`;
  }
  return '内容一致';
}

function main() {
  const built = build();
  fs.mkdirSync(outDir, { recursive: true });
  const targets = [
    { file: path.join(outDir, 'capabilities.json'), content: built.json },
    { file: path.join(outDir, 'capabilities.csv'), content: built.csv },
  ];

  const baselineProblems = checkBaseline(built.totals);

  if (checkMode) {
    const problems = baselineProblems.slice();
    for (const target of targets) {
      if (!fs.existsSync(target.file)) {
        problems.push(`缺少导出文件 ${path.relative(ROOT, target.file)}`);
        continue;
      }
      const actual = fs.readFileSync(target.file, 'utf8');
      if (actual !== target.content) {
        problems.push(`${path.relative(ROOT, target.file)} 已过期：${firstDiff(target.content, actual)}`);
      }
    }
    if (problems.length > 0) {
      console.error(`FAIL：导出校验不通过（${problems.length} 项）`);
      for (const p of problems) console.error('  ✗ ' + p);
      process.exit(1);
    }
    console.log(
      `PASS：能力清单导出一致（域 ${built.totals.domains} / 方法 ${built.totals.methods} / 暴露 ${built.totals.exposed} / 同步 ${built.totals.sync} / 事件 ${built.totals.events}）`
    );
    return;
  }

  for (const target of targets) {
    fs.writeFileSync(target.file, target.content, 'utf8');
  }
  console.log(
    `导出完成：域 ${built.totals.domains} / 方法 ${built.totals.methods} / 暴露 ${built.totals.exposed} / 同步 ${built.totals.sync} / 事件 ${built.totals.events}`
  );
  for (const target of targets) console.log('  · ' + path.relative(ROOT, target.file));
  if (baselineProblems.length > 0) {
    console.error(`FAIL：基数基线校验不通过（${baselineProblems.length} 项）`);
    for (const p of baselineProblems) console.error('  ✗ ' + p);
    process.exit(1);
  }
}

main();