#!/usr/bin/env node
// RT PREP-03：旧数据样本采集与脱敏校验
// 用法：
//   node tools/scrub-fixtures.mjs --collect          采集本机 v2.0.0 旧数据，脱敏后写入 test/fixtures/legacy-userdata
//   node tools/scrub-fixtures.mjs --dir <dir>        只校验目录内无真实凭证（默认校验 test/fixtures/legacy-userdata）
// 红线：源文件只读，不删除/不重命名；任何未经脱敏的内容不得写入仓库目录。
import fs from 'fs';
import os from 'os';
import path from 'path';
import { fileURLToPath } from 'url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const OUT_DIR = path.join(ROOT, 'test/fixtures/legacy-userdata');
const args = process.argv.slice(2);
const collectMode = args.includes('--collect');
const dirArgIndex = args.indexOf('--dir');
const scanDir = dirArgIndex >= 0 && args[dirArgIndex + 1] ? path.resolve(ROOT, args[dirArgIndex + 1]) : OUT_DIR;

const AK_PATTERN = /LTAI[0-9A-Za-z]{12,}/g;
const AK_ALLOWED = /^LTAI-FIXTURE-/;
const SECRET_JSON_PATTERN = /("(?:accessKeySecret|secretAccessKey|securityToken|password|pass|mailPass)"\s*:\s*")([^"]{8,})(")/g;

function maskAk(match) {
  const prefix = 'LTAI-FIXTURE-';
  if (match.length <= prefix.length) return prefix.slice(0, match.length);
  return prefix + 'X'.repeat(match.length - prefix.length);
}

function maskText(text) {
  return text
    .replace(AK_PATTERN, (m) => (AK_ALLOWED.test(m) ? m : maskAk(m)))
    .replace(SECRET_JSON_PATTERN, (all, head, value, tail) => head + 'X'.repeat(value.length) + tail);
}

function maskBytes(buf) {
  // 以 latin1（1 字节 : 1 码元）做字节级等长替换，避免 UTF-8/UTF-16 往返破坏 SSTable/WAL 二进制结构
  const latin1 = buf.toString('latin1');
  const masked = maskText(latin1);
  if (masked === latin1) return buf;
  return Buffer.from(masked, 'latin1');
}

const LEVEVLDB_FILES = /^(?:.*\.(?:ldb|log)|CURRENT|MANIFEST-\d+|LOG(?:\.old)?)$/;
const HOME_FILES = /^(?:upprog_|downprog_|fav_).*\.json$/;

function listFiles(dir, filter) {
  if (!fs.existsSync(dir)) return [];
  return fs
    .readdirSync(dir)
    .filter((name) => filter.test(name))
    .map((name) => path.join(dir, name));
}

function collect() {
  const appData = process.env.APPDATA || path.join(os.homedir(), 'AppData/Roaming');
  const leveldbDir = path.join(appData, 'oss-browser/Local Storage/leveldb');
  const homeDir = path.join(os.homedir(), '.oss-browser');

  const sources = [
    { dir: leveldbDir, filter: LEVEVLDB_FILES, out: path.join(OUT_DIR, 'local-storage/leveldb') },
    { dir: homeDir, filter: HOME_FILES, out: path.join(OUT_DIR, 'home') },
  ];

  const written = [];
  for (const source of sources) {
    const files = listFiles(source.dir, source.filter);
    if (files.length === 0) {
      console.warn('  · 跳过（无匹配文件）：' + source.dir);
      continue;
    }
    fs.mkdirSync(source.out, { recursive: true });
    for (const file of files) {
      const raw = fs.readFileSync(file);
      const masked = maskBytes(raw);
      const maskedName = path.basename(file).replace(AK_PATTERN, (m) => maskAk(m));
      fs.writeFileSync(path.join(source.out, maskedName), masked);
      written.push(path.relative(ROOT, path.join(source.out, maskedName)));
    }
  }

  // 只读目录场景样本：单账号收藏副本，测试用例将其置为只读后验证降级
  const readonlyDir = path.join(OUT_DIR, 'readonly-home');
  fs.mkdirSync(readonlyDir, { recursive: true });
  const favSample = '{"items":["oss://demo-bucket/readonly/"],"note":"readonly-scenario-fixture"}\n';
  fs.writeFileSync(path.join(readonlyDir, 'fav_LTAI-FIXTURE-READONLY.json'), favSample);
  written.push(path.relative(ROOT, path.join(readonlyDir, 'fav_LTAI-FIXTURE-READONLY.json')));

  const ldbCount = written.filter((f) => f.endsWith('.ldb')).length;
  const logCount = written.filter((f) => /\.log$/i.test(f)).length;
  const legacyProg = written.filter((f) => /(?:upprog_|downprog_)(?!e3b0c44298fc1c14|[0-9a-f]{16}\.json).*\.json$/i.test(f));
  console.log(`采集完成：${written.length} 个文件（.ldb ${ldbCount} / .log ${logCount}）`);
  for (const file of written) console.log('  · ' + file);
  console.log(`旧命名进度候选：${legacyProg.length}`);
  if (ldbCount < 1 || logCount < 1) {
    console.error('FAIL：样本不满足最低要求（需 ≥1 个 .ldb、≥1 个 .log）');
    process.exit(1);
  }
}

function walk(dir, out = []) {
  if (!fs.existsSync(dir)) return out;
  for (const name of fs.readdirSync(dir)) {
    const p = path.join(dir, name);
    if (fs.statSync(p).isDirectory()) walk(p, out);
    else out.push(p);
  }
  return out;
}

function verify() {
  const files = walk(scanDir);
  if (files.length === 0) {
    console.error('FAIL：目录为空或不存在：' + path.relative(ROOT, scanDir));
    process.exit(1);
  }
  const violations = [];
  for (const file of files) {
    const rel = path.relative(ROOT, file).split(path.sep).join('/');
    for (const part of rel.split('/')) {
      for (const hit of part.match(AK_PATTERN) || []) {
        if (!AK_ALLOWED.test(hit)) violations.push(`${rel}：文件名含真实 AK ${hit.slice(0, 6)}***`);
      }
    }
    const buf = fs.readFileSync(file);
    for (const encoding of ['utf8', 'utf16le']) {
      const text = buf.toString(encoding);
      for (const hit of text.match(AK_PATTERN) || []) {
        if (!AK_ALLOWED.test(hit)) violations.push(`${rel}：内容含真实 AK（${encoding}）${hit.slice(0, 6)}***`);
      }
    }
  }
  const ldbCount = files.filter((f) => f.endsWith('.ldb')).length;
  const logCount = files.filter((f) => /\.log$/i.test(f)).length;
  console.log(
    `校验范围：${path.relative(ROOT, scanDir)}（${files.length} 文件 / .ldb ${ldbCount} / .log ${logCount}）`
  );
  if (violations.length > 0) {
    console.error(`FAIL：检出 ${violations.length} 处未脱敏凭证`);
    for (const item of violations) console.error('  ✗ ' + item);
    process.exit(1);
  }
  if (ldbCount < 1 || logCount < 1) {
    console.error('FAIL：样本缺少 .ldb 或 .log');
    process.exit(1);
  }
  console.log('PASS：零真实凭证命中，样本结构满足最低要求');
}

if (collectMode) collect();
verify();