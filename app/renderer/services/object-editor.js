// 云端对象开发者工具：编辑器模式识别 / 大小策略 / 保存状态机纯函数层。
// 遵循 file-type.js 的扩展名映射语义，编辑器模式用于 CodeMirror 语言选择与
// 格式化工具推断；MIME Type 与扩展名共同参与识别，无法识别回退 Plain Text。

// 扩展名 → 编辑器模式（fileType CODE_MODES 子集 ∩ 编辑器能力面）
const EXT_MODES = {
  json: 'json',
  json5: 'json5',
  xml: 'xml',
  yaml: 'yaml',
  yml: 'yaml',
  txt: 'text',
  log: 'text',
  conf: 'text',
  properties: 'properties',
  ini: 'properties',
  md: 'markdown',
  markdown: 'markdown',
  html: 'html',
  htm: 'html',
  css: 'css',
  sql: 'sql',
  js: 'javascript',
  mjs: 'javascript',
  ts: 'javascript',
  jsx: 'javascript',
  tsx: 'javascript',
  sh: 'shell',
  bash: 'shell',
};

// Content-Type → 编辑器模式（扩展名缺失/冲突时的兜底判定）
const MIME_MODES = [
  [/application\/json/i, 'json'],
  [/text\/xml|application\/xml/i, 'xml'],
  [/yaml/i, 'yaml'],
  [/text\/html/i, 'html'],
  [/text\/css/i, 'css'],
  [/sql/i, 'sql'],
  [/javascript|ecmascript/i, 'javascript'],
  [/text\/plain|octet-stream-less/i, 'text'],
];

export function editorModeOf(name, mimeType) {
  const lower = String(name || '').toLowerCase();
  const ext = lower.indexOf('.') !== -1 ? lower.substring(lower.lastIndexOf('.') + 1) : '';
  if (ext && EXT_MODES[ext]) {
    return EXT_MODES[ext];
  }
  const mime = String(mimeType || '');
  for (const [pattern, mode] of MIME_MODES) {
    if (pattern.test(mime)) {
      return mode;
    }
  }
  return 'text';
}

// CodeMirror 语言包名映射（CodeEditor.vue / DiffEditor.vue language prop）
export function cmLanguageOf(mode) {
  switch (mode) {
    case 'json':
    case 'json5':
      return 'json';
    case 'javascript':
      return 'javascript';
    case 'xml':
      return 'xml';
    case 'yaml':
      return 'yaml';
    case 'html':
      return 'html';
    case 'css':
      return 'css';
    case 'sql':
      return 'sql';
    case 'markdown':
      return 'markdown';
    default:
      return '';
  }
}

// 二进制/超限判定与现有预览语义保持一致：canPreviewAsCode（扩展名黑名单）之外，
// 工作台增加内容层面判定（utf8Valid=false 视为不可安全编辑）。
export function canOpenInWorkbench(name, utf8Valid) {
  if (utf8Valid === false) return false;
  return true;
}

// 大小策略（需求第八章，阈值结合 5MB 内容读取上限调整）：
//  ≤1MB 直接编辑；1-5MB 提示较大文件仍可编辑；>5MB 超出内容读取上限，拒绝编辑。
export const SIZE_LIMIT_EDIT = 1 * 1024 * 1024;
export const SIZE_LIMIT_MAX = 5 * 1024 * 1024;

export function sizePolicy(size) {
  const bytes = Number(size || 0);
  if (bytes > SIZE_LIMIT_MAX) {
    return { level: 'deny', editable: false, readonly: false, reason: 'too_large' };
  }
  if (bytes > SIZE_LIMIT_EDIT) {
    return { level: 'warn', editable: true, readonly: false, reason: 'large' };
  }
  return { level: 'ok', editable: true, readonly: false, reason: '' };
}

// 保存状态机（需求第十一章）合法流转表；load_failed 为加载失败分支
const STATUS_TRANSITIONS = {
  loading: ['ready', 'load_failed', 'closed'],
  load_failed: ['ready', 'closed'],
  ready: ['dirty', 'saving', 'closed'],
  dirty: ['saving', 'ready', 'closed'],
  saving: ['saved', 'save_failed', 'conflict'],
  saved: ['ready', 'dirty', 'closed'],
  save_failed: ['saving', 'dirty', 'closed'],
  conflict: ['ready', 'dirty', 'closed'],
};

export function canTransitionStatus(from, to) {
  const allowed = STATUS_TRANSITIONS[from];
  return !!allowed && allowed.indexOf(to) !== -1;
}

// Dirty 判定唯一来源：当前内容 vs 基准内容（不依赖按钮点击/undo 栈）
export function isDirty(content, baseContent) {
  return String(content ?? '') !== String(baseContent ?? '');
}

// Save As 对象 key 校验：非空、不以 / 开尾、无反斜杠与相对段
export function validateObjectKey(key) {
  const value = String(key || '').trim();
  if (!value) {
    return { ok: false, message: 'empty key' };
  }
  if (value.startsWith('/') || value.endsWith('/')) {
    return { ok: false, message: 'key must not start or end with /' };
  }
  if (value.includes('\\')) {
    return { ok: false, message: 'key must not contain \\' };
  }
  const segments = value.split('/');
  if (segments.some((s) => s === '' || s === '.' || s === '..')) {
    return { ok: false, message: 'key must not contain relative segments' };
  }
  return { ok: true, value };
}

// Save As 的 Content-Type 推断（复用 file-type 语义的常用子集）
const EXT_CONTENT_TYPES = {
  json: 'application/json',
  xml: 'application/xml',
  yaml: 'text/yaml',
  yml: 'text/yaml',
  txt: 'text/plain',
  log: 'text/plain',
  md: 'text/markdown',
  html: 'text/html',
  htm: 'text/html',
  css: 'text/css',
  js: 'text/javascript',
  mjs: 'text/javascript',
  ts: 'text/typescript',
  sql: 'application/sql',
  sh: 'application/x-sh',
  properties: 'text/plain',
  ini: 'text/plain',
};

export function contentTypeForKey(key) {
  const lower = String(key || '').toLowerCase();
  const ext = lower.indexOf('.') !== -1 ? lower.substring(lower.lastIndexOf('.') + 1) : '';
  return EXT_CONTENT_TYPES[ext] || 'application/octet-stream';
}

// 编辑器模式 → 默认格式化动作
export function primaryFormatAction(mode) {
  switch (mode) {
    case 'json':
    case 'json5':
      return { kind: 'json-format' };
    case 'xml':
      return { kind: 'xml-format' };
    case 'yaml':
      return { kind: 'yaml-format' };
    default:
      return null;
  }
}

// 保存失败分类（需求 7.3），按错误 code/message 归一，用于展示与重试建议
export function classifySaveError(err) {
  const code = String((err && err.code) || '');
  const message = String((err && err.message) || err || '');
  if (code === 'CONFLICT' || /precondition|412/i.test(message)) {
    return { kind: 'conflict' };
  }
  if (code === 'NO_PERMISSION' || /AccessDenied|Forbidden/i.test(message)) {
    return { kind: 'no_permission', retryable: false };
  }
  if (code === 'NETWORK' || code === 'TIMEOUT' || /network|timeout/i.test(message)) {
    return { kind: 'network', retryable: true };
  }
  if (code === 'NOT_FOUND' || /NoSuchKey|NoSuchBucket|404/i.test(message)) {
    return { kind: 'not_found', retryable: false };
  }
  if (code === 'LIMIT_EXCEEDED') {
    return { kind: 'too_large', retryable: false };
  }
  return { kind: 'oss_error', retryable: true };
}

export default {
  editorModeOf,
  cmLanguageOf,
  canOpenInWorkbench,
  sizePolicy,
  canTransitionStatus,
  isDirty,
  validateObjectKey,
  contentTypeForKey,
  primaryFormatAction,
  classifySaveError,
};