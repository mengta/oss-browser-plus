// 云端对象开发者工具：格式化 / 压缩 / 校验 / 转义纯函数层（无 Vue、无 OSS 依赖）。
// 约定：
//  - 所有操作返回 { ok:true, value, warnings? } 或 { ok:false, error:{ message, line?, col?, code? } }；
//  - 失败绝不返回部分结果，调用方保证编辑器内容不被覆盖；
//  - XML 仅做缩进重排与字符转义，不解析外部实体（浏览器 DOMParser 无 XXE 面）；
//  - 大文本设置格式化上限，超限返回 FORMAT_TOO_LARGE，避免主线程卡死。
import * as yaml from 'js-yaml';

// 与对象内容读取上限（5MB）对齐：能读进来的才允许格式化
export const MAX_FORMAT_SIZE = 5 * 1024 * 1024;

// ---------- 错误定位辅助 ----------
export function offsetToLineCol(text, offset) {
  const safeOffset = Math.max(0, Math.min(offset == null ? 0 : offset, text.length));
  const before = String(text).slice(0, safeOffset);
  const lines = before.split('\n');
  return { line: lines.length, col: lines[lines.length - 1].length + 1 };
}

function parseErrorAt(text, err) {
  const message = String((err && err.message) || err || 'parse error');
  const match = message.match(/position (\d+)/i);
  if (match) {
    const pos = offsetToLineCol(text, Number(match[1]));
    return { message, line: pos.line, col: pos.col };
  }
  return { message };
}

// ---------- JSON 语法扫描定位 ----------
// 新版 V8 的 JSON.parse SyntaxError 不再包含 "position N"，改为自写
// RFC 8259 子集扫描器，给出首个违规位置（行/列），保证错误定位可用。
function scanJson(text) {
  const n = text.length;
  let i = 0;
  const stack = [];
  // expect: value | valueOrClose | keyOrClose | colon | commaOrClose | done
  let expect = 'value';

  function skipWs() {
    while (i < n && (text[i] === ' ' || text[i] === '\t' || text[i] === '\n' || text[i] === '\r')) {
      i += 1;
    }
  }

  function fail(message, offset) {
    return { message, offset: offset == null ? i : offset };
  }

  function scanString() {
    i += 1;
    while (i < n) {
      const c = text[i];
      if (c === '\\') {
        const e = text[i + 1];
        if (e === undefined || '"\\/:bfnrt'.indexOf(e) === -1) {
          return fail('invalid escape sequence', i);
        }
        if (e === 'u') {
          if (!/^[0-9a-fA-F]{4}$/.test(text.slice(i + 2, i + 6))) {
            return fail('invalid \\u escape', i);
          }
          i += 6;
        } else {
          i += 2;
        }
      } else if (c === '"') {
        i += 1;
        return null;
      } else if (c < ' ') {
        return fail('unescaped control character in string', i);
      } else {
        i += 1;
      }
    }
    return fail('unterminated string', i);
  }

  function scanNumber() {
    const start = i;
    if (text[i] === '-') i += 1;
    if (!(text[i] >= '0' && text[i] <= '9')) {
      return fail('invalid number', start);
    }
    if (text[i] === '0') {
      i += 1;
    } else {
      while (i < n && text[i] >= '0' && text[i] <= '9') i += 1;
    }
    if (text[i] === '.') {
      i += 1;
      if (!(text[i] >= '0' && text[i] <= '9')) return fail('invalid number', i);
      while (i < n && text[i] >= '0' && text[i] <= '9') i += 1;
    }
    if (text[i] === 'e' || text[i] === 'E') {
      i += 1;
      if (text[i] === '+' || text[i] === '-') i += 1;
      if (!(text[i] >= '0' && text[i] <= '9')) return fail('invalid number', i);
      while (i < n && text[i] >= '0' && text[i] <= '9') i += 1;
    }
    return null;
  }

  function afterValue() {
    if (stack.length === 0) return 'done';
    return 'commaOrClose';
  }

  function scanValue() {
    if (text[i] === '{') {
      stack.push('{');
      i += 1;
      expect = 'keyOrClose';
      return null;
    }
    if (text[i] === '[') {
      stack.push('[');
      i += 1;
      expect = 'valueOrClose';
      return null;
    }
    if (text[i] === '"') {
      const err = scanString();
      if (err) return err;
      // 'value' 状态下的字符串一定是值（对象 key 只从 keyOrClose 分支进入）
      expect = afterValue();
      return null;
    }
    if (
      text.startsWith('true', i) ||
      text.startsWith('false', i) ||
      text.startsWith('null', i)
    ) {
      if (text.startsWith('true', i)) {
        i += 4;
      } else if (text.startsWith('false', i)) {
        i += 5;
      } else {
        i += 4;
      }
      expect = afterValue();
      return null;
    }
    if (text[i] === '-' || (text[i] >= '0' && text[i] <= '9')) {
      const err = scanNumber();
      if (err) return err;
      expect = afterValue();
      return null;
    }
    return fail('unexpected token "' + text[i] + '"');
  }

  for (;;) {
    skipWs();
    if (i >= n) {
      if (expect === 'done') return null;
      return fail('unexpected end of input');
    }
    const c = text[i];
    if (expect === 'done') {
      return fail('unexpected trailing content');
    }
    if (expect === 'valueOrClose' && c === ']') {
      stack.pop();
      i += 1;
      expect = afterValue();
      continue;
    }
    if (expect === 'keyOrClose' && c === '}') {
      stack.pop();
      i += 1;
      expect = afterValue();
      continue;
    }
    if (expect === 'value' || expect === 'valueOrClose') {
      const err = scanValue();
      if (err) return err;
      continue;
    }
    if (expect === 'keyOrClose') {
      if (c === '"') {
        const err = scanString();
        if (err) return err;
        expect = 'colon';
        continue;
      }
      return fail('expected object key');
    }
    if (expect === 'colon') {
      if (c === ':') {
        i += 1;
        expect = 'value';
        continue;
      }
      return fail('expected ":"');
    }
    if (expect === 'commaOrClose') {
      if (c === ',') {
        i += 1;
        expect = stack[stack.length - 1] === '{' ? 'keyOrClose' : 'valueOrClose';
        continue;
      }
      if (c === ']' && stack[stack.length - 1] === '[') {
        stack.pop();
        i += 1;
        expect = afterValue();
        continue;
      }
      if (c === '}' && stack[stack.length - 1] === '{') {
        stack.pop();
        i += 1;
        expect = afterValue();
        continue;
      }
      return fail('expected "," or closing bracket');
    }
    return fail('unexpected token "' + c + '"');
  }
}

function jsonScanErrorAt(text) {
  try {
    const result = scanJson(String(text));
    return result;
  } catch (err) {
    return null;
  }
}

function jsonErrorAt(text, err) {
  const scanned = jsonScanErrorAt(text);
  if (scanned) {
    const pos = offsetToLineCol(text, scanned.offset);
    return { message: scanned.message, line: pos.line, col: pos.col };
  }
  return parseErrorAt(text, err);
}

// ---------- JSON ----------
export function jsonFormat(text, indent = 2) {
  const indentValue = indent === 'tab' ? '\t' : indent;
  try {
    const value = JSON.parse(text);
    return { ok: true, value: JSON.stringify(value, null, indentValue) + '\n' };
  } catch (err) {
    return { ok: false, error: jsonErrorAt(text, err) };
  }
}

export function jsonMinify(text) {
  try {
    const value = JSON.parse(text);
    return { ok: true, value: JSON.stringify(value) };
  } catch (err) {
    return { ok: false, error: jsonErrorAt(text, err) };
  }
}

export function jsonValidate(text) {
  try {
    JSON.parse(text);
    return { ok: true, value: null };
  } catch (err) {
    return { ok: false, error: jsonErrorAt(text, err) };
  }
}

// JSON 字符串转义：把任意文本变成一个合法的 JSON 字符串字面量（含首尾引号）
export function jsonEscape(text) {
  return { ok: true, value: JSON.stringify(text) };
}

// JSON 字符串反转义：接受带引号或不含引号的 JSON 字符串内容
export function jsonUnescape(text) {
  let input = String(text);
  try {
    if (input.charAt(0) !== '"' || input.charAt(input.length - 1) !== '"') {
      input = '"' + input + '"';
    }
    return { ok: true, value: JSON.parse(input) };
  } catch (err) {
    return { ok: false, error: { message: (err && err.message) || 'invalid JSON escape' } };
  }
}

// ---------- XML ----------
// 仅缩进重排：不解析实体引用、不解析 DTD（天然无 XXE）；
// 保留声明、注释、CDATA、属性结构。
function xmlTokenize(text) {
  const tokens = [];
  let i = 0;
  const len = text.length;
  while (i < len) {
    if (text.startsWith('<!--', i)) {
      const end = text.indexOf('-->', i + 4);
      const stop = end === -1 ? len : end + 3;
      tokens.push({ kind: 'comment', text: text.slice(i, stop) });
      i = stop;
    } else if (text.startsWith('<![CDATA[', i)) {
      const end = text.indexOf(']]>', i + 9);
      const stop = end === -1 ? len : end + 3;
      tokens.push({ kind: 'cdata', text: text.slice(i, stop) });
      i = stop;
    } else if (text.charAt(i) === '<') {
      const end = text.indexOf('>', i);
      if (end === -1) {
        tokens.push({ kind: 'text', text: text.slice(i) });
        i = len;
      } else {
        tokens.push({ kind: 'tag', text: text.slice(i, end + 1) });
        i = end + 1;
      }
    } else {
      const end = text.indexOf('<', i);
      const stop = end === -1 ? len : end;
      tokens.push({ kind: 'text', text: text.slice(i, stop) });
      i = stop;
    }
  }
  return tokens;
}

function isSelfClosing(tag) {
  // <b/> / <b /> 形式：以 "/>" 结尾
  return /\/\s*>\s*$/.test(tag);
}

function isClosingTag(tag) {
  return /^<\/[^>]*>\s*$/.test(tag);
}

function tagNameOf(tag) {
  const match = tag.match(/^<\s*\/?\s*([\w:.-]+)/);
  return match ? match[1] : '';
}

function isDeclarationOrDoctype(tag) {
  // <?xml ...?> 声明与 <!DOCTYPE ...> 不改变嵌套深度
  const lower = tag.toLowerCase();
  return lower.startsWith('<?') || lower.startsWith('<!doctype');
}

export function xmlFormat(text, indent = 2) {
  if (text.length > MAX_FORMAT_SIZE) {
    return { ok: false, error: { message: 'format input too large', code: 'FORMAT_TOO_LARGE' } };
  }
  const indentValue = indent === 'tab' ? '\t' : ' '.repeat(indent);
  const tokens = xmlTokenize(text);
  const out = [];
  let depth = 0;
  let pendingText = '';

  function flushText() {
    if (!pendingText.trim()) {
      pendingText = '';
      return;
    }
    if (out.length) {
      out.push('\n' + indentValue.repeat(depth));
    }
    out.push(pendingText.trim());
    pendingText = '';
  }

  for (let k = 0; k < tokens.length; k += 1) {
    const token = tokens[k];
    if (token.kind === 'text') {
      pendingText += token.text;
      continue;
    }
    flushText();
    const raw = token.text.trim();
    if (!raw) continue;
    // 短文本内联：<a x="1">v</a> 保持单行（开标签 + 非空白文本 + 匹配的闭合标签）
    const isTag = token.kind === 'tag' && !isClosingTag(raw) && !isSelfClosing(raw) && !isDeclarationOrDoctype(raw);
    if (isTag && tokens[k + 1] && tokens[k + 1].kind === 'text' && tokens[k + 1].text.trim()) {
      const closeToken = tokens[k + 2];
      if (
        closeToken &&
        closeToken.kind === 'tag' &&
        isClosingTag(closeToken.text.trim()) &&
        tagNameOf(raw) === tagNameOf(closeToken.text.trim())
      ) {
        if (out.length) {
          out.push('\n' + indentValue.repeat(depth));
        }
        out.push(raw + tokens[k + 1].text.trim() + closeToken.text.trim());
        k += 2;
        continue;
      }
    }
    if (token.kind === 'tag' && isClosingTag(raw)) {
      depth = Math.max(0, depth - 1);
    }
    if (out.length) {
      out.push('\n' + indentValue.repeat(depth));
    }
    out.push(raw);
    if (token.kind === 'comment' || token.kind === 'cdata') continue;
    if (token.kind === 'tag' && isDeclarationOrDoctype(raw)) continue;
    if (token.kind === 'tag' && !isSelfClosing(raw) && !isClosingTag(raw)) {
      depth += 1;
    }
  }
  flushText();
  const value = out.join('') + '\n';
  return { ok: true, value };
}

export function xmlMinify(text) {
  if (text.length > MAX_FORMAT_SIZE) {
    return { ok: false, error: { message: 'minify input too large', code: 'FORMAT_TOO_LARGE' } };
  }
  const tokens = xmlTokenize(text);
  const out = [];
  for (const token of tokens) {
    if (token.kind === 'text') {
      // 仅剔除标签之间的纯空白文本节点，保留有意义的文本内容
      if (!token.text.trim()) continue;
      out.push(token.text.replace(/\s+/g, ' '));
    } else {
      out.push(token.text);
    }
  }
  return { ok: true, value: out.join('') };
}

// 浏览器 DOMParser 校验：不解析外部实体（无 XXE 面）
export function xmlValidate(text) {
  if (typeof DOMParser === 'undefined') {
    return { ok: false, error: { message: 'DOMParser unavailable', code: 'INTERNAL' } };
  }
  const parser = new DOMParser();
  const doc = parser.parseFromString(text, 'application/xml');
  const parseError = doc.querySelector('parsererror');
  if (parseError) {
    return { ok: false, error: { message: parseError.textContent.trim() } };
  }
  return { ok: true, value: null };
}

const XML_ESCAPE_MAP = { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&apos;' };
const XML_UNESCAPE_MAP = {
  '&lt;': '<',
  '&gt;': '>',
  '&quot;': '"',
  '&apos;': "'",
  '&#39;': "'",
  '&amp;': '&',
};

export function xmlEscape(text) {
  return { ok: true, value: String(text).replace(/[&<>"']/g, (ch) => XML_ESCAPE_MAP[ch]) };
}

export function xmlUnescape(text) {
  return {
    ok: true,
    value: String(text).replace(/&(?:lt|gt|quot|apos|#39|amp);/g, (entity) => XML_UNESCAPE_MAP[entity] || entity),
  };
}

// ---------- YAML ----------
function yamlDumpOptions(indent) {
  return {
    indent: indent === 4 ? 4 : 2,
    lineWidth: 120,
    noRefs: true,
    sortKeys: false,
    schema: yaml.JSON_SCHEMA,
  };
}

export function yamlFormat(text, indent = 2) {
  try {
    // loadAll 支持多文档（--- 分隔），dump 逐文档输出保持多文档结构
    const docs = yaml.loadAll(text, undefined, { schema: yaml.JSON_SCHEMA });
    const value = docs
      .map((doc) => yaml.dump(doc, yamlDumpOptions(indent)))
      .join('\n---\n\n');
    return { ok: true, value: value.endsWith('\n') ? value : value + '\n' };
  } catch (err) {
    return { ok: false, error: yamlError(text, err) };
  }
}

function yamlError(text, err) {
  // js-yaml YAMLException 提供 mark.line/mark.column（0 基）
  const mark = err && err.mark;
  if (mark && typeof mark.line === 'number') {
    return {
      message: String(err.reason || err.message || 'YAML parse error'),
      line: mark.line + 1,
      col: (mark.column || 0) + 1,
    };
  }
  return { message: String((err && err.message) || err || 'YAML parse error') };
}

export function yamlValidate(text) {
  try {
    yaml.loadAll(text, undefined, { schema: yaml.JSON_SCHEMA });
    return { ok: true, value: null };
  } catch (err) {
    return { ok: false, error: yamlError(text, err) };
  }
}

// YAML → JSON：多文档输出为 JSON 文档数组字符串；报告类型变化（日期/正则/undefined 值丢失）
export function yamlToJson(text) {
  try {
    const docs = yaml.loadAll(text, undefined, { schema: yaml.JSON_SCHEMA });
    const warnings = [];
    for (const doc of docs) {
      collectYamlTypeWarnings(doc, warnings);
    }
    const values = docs.length === 1 ? docs[0] : docs;
    return {
      ok: true,
      value: JSON.stringify(values, null, 2) + '\n',
      warnings,
    };
  } catch (err) {
    return { ok: false, error: yamlError(text, err) };
  }
}

function collectYamlTypeWarnings(node, warnings, path = '$') {
  if (node instanceof Date) {
    warnings.push({ path, message: 'Date value converted to ISO string' });
    return;
  }
  if (node === undefined) {
    warnings.push({ path, message: 'undefined value dropped' });
    return;
  }
  if (node && typeof node === 'object') {
    if (Array.isArray(node)) {
      node.forEach((item, i) => collectYamlTypeWarnings(item, warnings, path + '[' + i + ']'));
    } else {
      for (const key of Object.keys(node)) {
        collectYamlTypeWarnings(node[key], warnings, path + '.' + key);
      }
    }
  }
}

export function jsonToYaml(text, indent = 2) {
  try {
    const value = JSON.parse(text);
    return { ok: true, value: yaml.dump(value, yamlDumpOptions(indent)) };
  } catch (err) {
    return { ok: false, error: jsonErrorAt(text, err) };
  }
}

// ---------- 通用文本转义工具 ----------
export function htmlEscape(text) {
  return {
    ok: true,
    value: String(text)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;'),
  };
}

export function htmlUnescape(text) {
  return {
    ok: true,
    value: String(text)
      .replace(/&lt;/g, '<')
      .replace(/&gt;/g, '>')
      .replace(/&quot;/g, '"')
      .replace(/&#39;/g, "'")
      .replace(/&apos;/g, "'")
      .replace(/&#(\d+);/g, (_, num) => String.fromCodePoint(Number(num)))
      .replace(/&amp;/g, '&'),
  };
}

export function urlEncode(text) {
  try {
    return { ok: true, value: encodeURIComponent(String(text)) };
  } catch (err) {
    return { ok: false, error: { message: String((err && err.message) || err) } };
  }
}

export function urlDecode(text) {
  try {
    return { ok: true, value: decodeURIComponent(String(text).replace(/\+/g, ' ')) };
  } catch (err) {
    return { ok: false, error: { message: (err && err.message) || 'invalid URL encoding' } };
  }
}

function bytesToBase64(bytes) {
  let binary = '';
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode.apply(null, bytes.subarray(i, i + chunk));
  }
  return btoa(binary);
}

function base64ToBytes(base64) {
  const normalized = String(base64).replace(/\s+/g, '');
  const padded = normalized.endsWith('==') ? normalized : normalized;
  const binary = atob(padded);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) {
    bytes[i] = binary.charCodeAt(i);
  }
  return bytes;
}

export function base64Encode(text) {
  try {
    const bytes = new TextEncoder().encode(String(text));
    return { ok: true, value: bytesToBase64(bytes) };
  } catch (err) {
    return { ok: false, error: { message: String((err && err.message) || err) } };
  }
}

export function base64Decode(text) {
  try {
    const bytes = base64ToBytes(text);
    return { ok: true, value: new TextDecoder('utf-8').decode(bytes) };
  } catch (err) {
    return { ok: false, error: { message: (err && err.message) || 'invalid base64' } };
  }
}

export function unicodeEscape(text) {
  const value = String(text).replace(/[\u0080-\uffff]/g, (ch) => {
    const code = ch.charCodeAt(0).toString(16).padStart(4, '0');
    return '\\u' + code;
  });
  return { ok: true, value };
}

export function unicodeUnescape(text) {
  const value = String(text).replace(/\\u([0-9a-fA-F]{4})/g, (_, hex) =>
    String.fromCharCode(parseInt(hex, 16)));
  return { ok: true, value };
}

export default {
  offsetToLineCol,
  jsonFormat,
  jsonMinify,
  jsonValidate,
  jsonEscape,
  jsonUnescape,
  xmlFormat,
  xmlMinify,
  xmlValidate,
  xmlEscape,
  xmlUnescape,
  yamlFormat,
  yamlValidate,
  yamlToJson,
  jsonToYaml,
  htmlEscape,
  htmlUnescape,
  urlEncode,
  urlDecode,
  base64Encode,
  base64Decode,
  unicodeEscape,
  unicodeUnescape,
};