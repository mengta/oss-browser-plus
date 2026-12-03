#!/usr/bin/env node
// RT PREP-04：Golden 向量生成（以现有 Node 实现为准，供 Rust 侧逐字节对齐）
// 用法：node tools/gen-golden.mjs [--check]
// 输出：test/fixtures/tauri-golden/*.json（每个文件含 cases:[{input, expected}]）
import fs from 'fs';
import path from 'path';
import crypto from 'crypto';
import { createRequire } from 'module';
import { fileURLToPath } from 'url';

const require = createRequire(import.meta.url);
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const OUT_DIR = path.join(ROOT, 'test/fixtures/tauri-golden');
const CRED_SRC = path.join(ROOT, 'app/preload/capabilities/credentials.js');
const checkMode = process.argv.includes('--check');

const signUtils = require(path.join(ROOT, 'node_modules/ali-oss/lib/common/signUtils'));
const crc64 = require(path.join(ROOT, 'node/crc64/pure-js'));
const b64 = (buf) => Buffer.from(buf).toString('base64');

// 与 app/preload/capabilities/credentials.js:111-119 同构（iv‖tag‖ct）
function gcmEncrypt(key, iv, plain) {
  const cipher = crypto.createCipheriv('aes-256-gcm', key, iv);
  const ct = Buffer.concat([cipher.update(plain), cipher.final()]);
  return b64(Buffer.concat([iv, cipher.getAuthTag(), ct]));
}

function gcmDecrypt(key, payload) {
  const buf = Buffer.from(payload, 'base64');
  const iv = buf.subarray(0, 12);
  const tag = buf.subarray(12, 28);
  const ct = buf.subarray(28);
  const decipher = crypto.createDecipheriv('aes-256-gcm', key, iv);
  decipher.setAuthTag(tag);
  return Buffer.concat([decipher.update(ct), decipher.final()]);
}

// 与 credentials.js:22-37/66-79 同源
const LEGACY_DEFAULT_KEY = Buffer.from('x82m#*lx8vv', 'utf8');
const LEGACY_SPEC = {
  aes128: { keyLen: 16, ivLen: 16, algo: 'aes-128-cbc' },
  aes192: { keyLen: 24, ivLen: 16, algo: 'aes-192-cbc' },
  aes256: { keyLen: 32, ivLen: 16, algo: 'aes-256-cbc' },
};

function evpBytesToKey(password, keyLen, ivLen) {
  const passBuf = Buffer.isBuffer(password) ? password : Buffer.from(String(password), 'utf8');
  const total = keyLen + ivLen;
  const blocks = [];
  let length = 0;
  let prev = Buffer.alloc(0);
  while (length < total) {
    prev = crypto.createHash('md5').update(Buffer.concat([prev, passBuf])).digest();
    blocks.push(prev);
    length += prev.length;
  }
  const all = Buffer.concat(blocks);
  return { key: all.subarray(0, keyLen), iv: all.subarray(keyLen, total) };
}

function legacyCipher(plain, keyB64, algorithm) {
  const spec = LEGACY_SPEC[algorithm || 'aes192'];
  const key = keyB64 ? Buffer.from(keyB64, 'base64') : LEGACY_DEFAULT_KEY;
  const ki = evpBytesToKey(key, spec.keyLen, spec.ivLen);
  const cipher = crypto.createCipheriv(spec.algo, ki.key, ki.iv);
  return cipher.update(String(plain), 'utf8', 'hex') + cipher.final('hex');
}

function assertConstantsUnchanged() {
  const src = fs.readFileSync(CRED_SRC, 'utf8');
  const checks = [
    ['GCM_IV_LEN = 12', /GCM_IV_LEN\s*=\s*12/],
    ['GCM_TAG_LEN = 16', /GCM_TAG_LEN\s*=\s*16/],
    ['LEGACY_DEFAULT_ALGORITHM = aes192', /LEGACY_DEFAULT_ALGORITHM\s*=\s*'aes192'/],
    ['LEGACY_DEFAULT_KEY 字节', /0x78, 0x38, 0x32, 0x6d, 0x23, 0x2a, 0x6c, 0x78, 0x38, 0x76, 0x76/],
  ];
  for (const [label, re] of checks) {
    if (!re.test(src)) throw new Error('credentials.js 常量漂移：' + label + '（请同步 gen-golden.mjs 与 Rust 实现）');
  }
}

function buildGcm() {
  const key = Buffer.alloc(32, 0x2a);
  const ivs = [0, 1, 2, 3, 4, 5].map((i) => Buffer.concat([Buffer.alloc(11, i), Buffer.from([0xa0 + i])]));
  const plains = ['', 'a', 'oss-browser', '中文口令', '{"accessKeySecret":"LTAI-FIXTURE-SECRET"}', 'x'.repeat(1024)];
  const cases = ivs.map((iv, i) => ({
    input: { keyB64: b64(key), ivB64: b64(iv), plainB64: b64(Buffer.from(plains[i], 'utf8')) },
    expected: { cipherB64: gcmEncrypt(key, iv, Buffer.from(plains[i], 'utf8')) },
  }));
  for (const item of cases) {
    const back = gcmDecrypt(key, item.expected.cipherB64).toString('base64');
    if (back !== item.input.plainB64) throw new Error('GCM 向量自检失败');
  }
  return {
    documentedFrom: 'app/preload/capabilities/credentials.js:111-132（iv12‖tag16‖ct，AES-256-GCM）',
    note: '生产路径使用随机 IV；Rust 侧测试需接受外部 IV 入参以逐字节比对。',
    cases,
  };
}

function buildLegacy() {
  const cases = [];
  const combos = [
    { algorithm: 'aes128', plain: 'a', keyB64: '' },
    { algorithm: 'aes128', plain: '旧版密文兼容 aes128', keyB64: b64(Buffer.from('k1-128', 'utf8')) },
    { algorithm: 'aes192', plain: 'a', keyB64: '' },
    { algorithm: 'aes192', plain: '旧版密文兼容 aes192 默认密钥', keyB64: b64(LEGACY_DEFAULT_KEY) },
    { algorithm: 'aes256', plain: 'A', keyB64: b64(Buffer.from('k2-256-longer-seed', 'utf8')) },
    { algorithm: 'aes256', plain: 'x'.repeat(512), keyB64: '' },
  ];
  for (const item of combos) {
    const expected = legacyCipher(item.plain, item.keyB64, item.algorithm);
    const spec = LEGACY_SPEC[item.algorithm];
    const key = item.keyB64 ? Buffer.from(item.keyB64, 'base64') : LEGACY_DEFAULT_KEY;
    const ki = evpBytesToKey(key, spec.keyLen, spec.ivLen);
    const decipher = crypto.createDecipheriv(spec.algo, ki.key, ki.iv);
    const back = decipher.update(expected, 'hex', 'utf8') + decipher.final('utf8');
    if (back !== item.plain) throw new Error('legacy 向量自检失败');
    cases.push({ input: item, expected: { cipherHex: expected } });
  }
  return {
    documentedFrom: 'app/preload/capabilities/credentials.js:66-79/134-148（EVP_BytesToKey MD5 单轮无盐 + AES-CBC + hex）',
    cases,
  };
}

function signatureCase(label, { method, resourcePath, headers, parameters, expires, accessKeyId, accessKeySecret }) {
  const canonicalString = signUtils.buildCanonicalString.call(
    signUtils,
    method,
    resourcePath,
    { headers: headers || {}, parameters: parameters || {} },
    expires
  );
  const signature = signUtils.computeSignature(accessKeySecret, canonicalString);
  return {
    label,
    input: { method, resourcePath, headers: headers || {}, parameters: parameters || {}, expires: expires || null, accessKeyId },
    expected: { canonicalString, signature, authorization: 'OSS ' + accessKeyId + ':' + signature },
  };
}

function buildSignature() {
  const ak = 'LTAI-FIXTURE-ACCESS';
  const sk = 'LTAI-FIXTURE-SECRET';
  const cases = [
    signatureCase('path-style GET bucket 无参数', { method: 'GET', resourcePath: '/demo-bucket', accessKeyId: ak, accessKeySecret: sk }),
    signatureCase('PUT 对象带 content-type/md5', {
      method: 'PUT',
      resourcePath: '/demo-bucket/a.txt',
      headers: { 'Content-Type': 'text/plain', 'Content-MD5': 'XrY7u+Ae7tCTyyK7j1rNww==' },
      accessKeyId: ak,
      accessKeySecret: sk,
    }),
    signatureCase('x-oss 头乱序输入需排序', {
      method: 'GET',
      resourcePath: '/demo-bucket/photo.jpg',
      headers: { 'x-oss-meta-b': '2', 'X-OSS-META-A': ' 1 ', 'x-oss-object-acl': 'private' },
      accessKeyId: ak,
      accessKeySecret: sk,
    }),
    signatureCase('带 parameters 排序（acl/uploads）', {
      method: 'GET',
      resourcePath: '/demo-bucket',
      parameters: { uploads: '', acl: '' },
      accessKeyId: ak,
      accessKeySecret: sk,
    }),
    signatureCase('虚拟主机 style 资源串（/key）', {
      method: 'GET',
      resourcePath: '/deep/dir/中文 对象.txt',
      accessKeyId: ak,
      accessKeySecret: sk,
    }),
    signatureCase('x-oss-date + security-token', {
      method: 'GET',
      resourcePath: '/demo-bucket/token.txt',
      headers: { 'x-oss-security-token': 'CAIS-FIXTURE', 'x-oss-date': 'Sat, 29 Nov 2026 00:00:00 GMT' },
      accessKeyId: ak,
      accessKeySecret: sk,
    }),
    signatureCase('DELETE bucket（expires 模式）', {
      method: 'DELETE',
      resourcePath: '/empty-bucket',
      expires: '1764374400',
      accessKeyId: ak,
      accessKeySecret: sk,
    }),
    signatureCase('自定义域名 path-style 前缀', {
      method: 'HEAD',
      resourcePath: '/oss-browser-plus/release/app.zip',
      headers: { 'Content-Type': 'application/zip' },
      parameters: { 'x-oss-process': '' },
      accessKeyId: ak,
      accessKeySecret: sk,
    }),
  ];
  return {
    documentedFrom: 'node_modules/ali-oss@6.23.0/lib/common/signUtils.js（buildCanonicalString + computeSignature）',
    note: 'resourcePath 已含 bucket 时为 path-style；仅对象键时为 virtual-host/自定义域名形态。',
    cases,
  };
}

function buildCrc64() {
  const inputs = ['123456789', '', '中文对象名', 'a'.repeat(1024), 'crc64-ecma-check'];
  const cases = inputs.map((text) => {
    const value = crc64.crc64(Buffer.from(text, 'utf8'));
    return { input: { utf8: text, utf8B64: b64(Buffer.from(text, 'utf8')) }, expected: { crc64: String(value) } };
  });
  return { documentedFrom: 'node/crc64/pure-js（crc64-ecma 字符串输出）', cases };
}

function snapshotOf(entry, prog, extra) {
  const total = prog.total || 0;
  const base = {
    taskId: entry.taskId,
    type: entry.type,
    status: entry.status || 'waiting',
    percent: total ? Math.round((prog.loaded / total) * 100) : 0,
    prog: { loaded: prog.loaded || 0, total: total },
    speed: extra.speed || 0,
    message: extra.message || '',
    ecCode: extra.ecCode || '',
    requestId: extra.requestId || '',
    from: extra.from,
    to: extra.to,
    checkPoints: extra.checkPoints,
    crc64Str: extra.crc64Str,
    hashCrc64ecma: extra.hashCrc64ecma,
  };
  if (extra.status) base.status = extra.status;
  if (extra.percent !== undefined) base.percent = extra.percent;
  if (extra.retryTimes !== undefined) base.retryTimes = extra.retryTimes;
  return base;
}

function buildSnapshot() {
  const cases = [
    {
      input: { taskId: 'up-1', type: 'upload', prog: { loaded: 0, total: 100 }, extra: { status: 'waiting', from: 'C:/tmp/a.txt', to: 'oss://b/a.txt' } },
      expected: snapshotOf({ taskId: 'up-1', type: 'upload' }, { loaded: 0, total: 100 }, { status: 'waiting', from: 'C:/tmp/a.txt', to: 'oss://b/a.txt' }),
    },
    {
      input: { taskId: 'up-2', type: 'upload', prog: { loaded: 37, total: 100 }, extra: { status: 'started', speed: 2048, retryTimes: 1, from: 'C:/tmp/b.bin', to: 'oss://b/b.bin' } },
      expected: snapshotOf({ taskId: 'up-2', type: 'upload' }, { loaded: 37, total: 100 }, { status: 'started', speed: 2048, retryTimes: 1, from: 'C:/tmp/b.bin', to: 'oss://b/b.bin' }),
    },
    {
      input: { taskId: 'down-3', type: 'download', prog: { loaded: 100, total: 100 }, extra: { status: 'finished', percent: 100, message: 'boom', ecCode: 'EC001', requestId: 'req-1' } },
      expected: snapshotOf({ taskId: 'down-3', type: 'download' }, { loaded: 100, total: 100 }, { status: 'finished', percent: 100, message: 'boom', ecCode: 'EC001', requestId: 'req-1' }),
    },
  ];
  return {
    documentedFrom: 'node/capabilities/transfer.js:73-92（snapshot 字段集合与 percent 取整规则）',
    note: 'status 字面量仅 waiting/started/paused/failed/finished/canceled；retryTimes 仅 statuschange 事件追加。',
    cases,
  };
}

function buildProgName() {
  const cases = ['LTAI-FIXTURE-ACCESS', '', 'ak-with-中文'].map((ak) => {
    const hash = crypto.createHash('sha256').update(String(ak), 'utf8').digest('hex');
    return {
      input: { prefix: 'upprog_', ak },
      expected: { newName: 'upprog_' + hash.slice(0, 16) + '.json', legacyName: 'upprog_' + ak + '.json', sha256Hex: hash },
    };
  });
  return { documentedFrom: 'app/renderer/services/prog-naming.js（sha256 前 16 hex + 旧命名并列）', cases };
}

const LEVELDB_DIR = path.join(ROOT, 'test/fixtures/legacy-userdata/local-storage/leveldb');

function extractLocalStorageKeys(file) {
  const text = fs.readFileSync(file, 'latin1');
  const keys = new Set();
  for (const hit of text.matchAll(/_file:\/\/[\x00\x01]{1,2}([A-Za-z0-9._-]{2,40})/g)) keys.add(hit[1]);
  return [...keys].sort();
}

function buildLeveldb() {
  const ldb = path.join(LEVELDB_DIR, '000003.ldb');
  const log = path.join(LEVELDB_DIR, '000004.log');
  if (!fs.existsSync(ldb) || !fs.existsSync(log)) {
    return {
      documentedFrom: 'Electron userData/Local Storage/leveldb',
      status: 'pending',
      reason: '样本缺失（test/fixtures/legacy-userdata/local-storage/leveldb）；先执行 tools/scrub-fixtures.mjs --collect。',
      cases: [],
    };
  }
  const ldbKeys = extractLocalStorageKeys(ldb);
  const logKeys = extractLocalStorageKeys(log);
  const union = [...new Set([...ldbKeys, ...logKeys])].sort();
  return {
    documentedFrom: 'Electron userData/Local Storage/leveldb（PREP-03 采集样本）',
    note: '弱断言：以 latin1 扫描 `_file://\\x00|\\x01<key>` 得到的键集合；严格字节级 SSTable/WAL 向量在 B1-113/114 解析器落地后替换本组期望值。',
    cases: [
      { input: { file: 'local-storage/leveldb/000003.ldb' }, expected: { keys: ldbKeys } },
      { input: { file: 'local-storage/leveldb/000004.log' }, expected: { keys: logKeys } },
      { input: { files: ['local-storage/leveldb/000003.ldb', 'local-storage/leveldb/000004.log'] }, expected: { keys: union } },
    ],
  };
}

function main() {
  assertConstantsUnchanged();
  const files = {
    'gcm.json': buildGcm(),
    'legacy-cbc.json': buildLegacy(),
    'signature-v1.json': buildSignature(),
    'crc64.json': buildCrc64(),
    'snapshot.json': buildSnapshot(),
    'prog-name.json': buildProgName(),
    'leveldb.json': buildLeveldb(),
  };
  fs.mkdirSync(OUT_DIR, { recursive: true });
  const problems = [];
  for (const [name, data] of Object.entries(files)) {
    const content = JSON.stringify(data, null, 2) + '\n';
    const target = path.join(OUT_DIR, name);
    if (checkMode) {
      if (!fs.existsSync(target)) problems.push('缺少 ' + name);
      else if (fs.readFileSync(target, 'utf8') !== content) problems.push(name + ' 与当前实现不一致');
    } else {
      fs.writeFileSync(target, content, 'utf8');
    }
  }
  if (checkMode) {
    if (problems.length > 0) {
      console.error('FAIL：golden 向量与实现不一致');
      for (const p of problems) console.error('  ✗ ' + p);
      process.exit(1);
    }
    console.log('PASS：golden 向量与当前实现一致（7 个文件）');
    return;
  }
  const counts = Object.entries(files).map(([name, data]) => name + '=' + (data.cases || []).length);
  console.log('生成完成：' + counts.join(', '));
  console.log('  · test/fixtures/tauri-golden/');
}

main();