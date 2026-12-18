import { describe, it, expect } from 'vitest';
import * as f from '@renderer/services/object-formatters.js';
import {
  editorModeOf,
  cmLanguageOf,
  sizePolicy,
  canTransitionStatus,
  isDirty,
  validateObjectKey,
  contentTypeForKey,
  primaryFormatAction,
  classifySaveError,
} from '@renderer/services/object-editor.js';
import { offsetToLineCol } from '@renderer/services/object-formatters.js';

// ---------- JSON ----------
describe('object-formatters: JSON', () => {
  it('formatPretty 输出 2 空格缩进', () => {
    const r = f.jsonFormat('{"name":"oss","enabled":true,"items":[1,2,3]}', 2);
    expect(r.ok).toBe(true);
    expect(r.value).toBe(
      '{\n  "name": "oss",\n  "enabled": true,\n  "items": [\n    1,\n    2,\n    3\n  ]\n}\n'
    );
  });

  it('format 支持 4 空格与 tab 缩进', () => {
    const r4 = f.jsonFormat('{"a":1}', 4);
    expect(r4.value).toBe('{\n    "a": 1\n}\n');
    const rt = f.jsonFormat('{"a":1}', 'tab');
    expect(rt.value).toBe('{\n\t"a": 1\n}\n');
  });

  it('minify 去除空白', () => {
    const r = f.jsonMinify('{\n  "a": 1,\n  "b": [1, 2]\n}');
    expect(r.ok).toBe(true);
    expect(r.value).toBe('{"a":1,"b":[1,2]}');
  });

  it('format 失败保留原文并返回行列定位', () => {
    const bad = '{\n  "a": 1,\n  "b": ,\n}';
    const r = f.jsonFormat(bad);
    expect(r.ok).toBe(false);
    expect(r.value).toBeUndefined();
    expect(r.error.line).toBeGreaterThan(0);
    expect(r.error.col).toBeGreaterThan(0);
  });

  it('validate 合法/非法', () => {
    expect(f.jsonValidate('{"a":1}').ok).toBe(true);
    const r = f.jsonValidate('not json');
    expect(r.ok).toBe(false);
    expect(r.error.message).toBeTruthy();
  });

  it('escape/unescape 往返', () => {
    const raw = 'a"b\nc\té';
    const esc = f.jsonEscape(raw);
    expect(esc.ok).toBe(true);
    expect(esc.value.charAt(0)).toBe('"');
    const un = f.jsonUnescape(esc.value);
    expect(un.value).toBe(raw);
    const un2 = f.jsonUnescape('plain\\ttext');
    expect(un2.value).toBe('plain\ttext');
    const unBad = f.jsonUnescape('\\q"invalid');
    expect(unBad.ok).toBe(false);
  });

  it('offsetToLineCol 1 基行列', () => {
    expect(offsetToLineCol('ab\ncd', 0)).toEqual({ line: 1, col: 1 });
    expect(offsetToLineCol('ab\ncd', 3)).toEqual({ line: 2, col: 1 });
    expect(offsetToLineCol('ab\ncd', 4)).toEqual({ line: 2, col: 2 });
  });
});

// ---------- XML ----------
describe('object-formatters: XML', () => {
  it('format 缩进重排并保留声明', () => {
    const r = f.xmlFormat('<?xml version="1.0"?><root><a x="1">v</a><b/></root>', 2);
    expect(r.ok).toBe(true);
    expect(r.value).toBe(
      '<?xml version="1.0"?>\n<root>\n  <a x="1">v</a>\n  <b/>\n</root>\n'
    );
  });

  it('format 保留注释与 CDATA', () => {
    const r = f.xmlFormat('<r><!-- note --><![CDATA[<raw>&]]></r>');
    expect(r.ok).toBe(true);
    expect(r.value).toContain('<!-- note -->');
    expect(r.value).toContain('<![CDATA[<raw>&]]>');
  });

  it('minify 只剔除标签间空白', () => {
    const r = f.xmlMinify('<a>\n  <b> x </b>\n</a>');
    expect(r.ok).toBe(true);
    expect(r.value).toBe('<a><b> x </b></a>');
  });

  it('escape/unescape 五个特殊字符', () => {
    const esc = f.xmlEscape('<a & "b" \'c\'>');
    expect(esc.value).toBe('&lt;a &amp; &quot;b&quot; &apos;c&apos;&gt;');
    const un = f.xmlUnescape(esc.value);
    expect(un.value).toBe('<a & "b" \'c\'>');
  });

  it('validate 非法 XML 返回错误', () => {
    const r = f.xmlValidate('<a><b></a>');
    expect(r.ok).toBe(false);
    expect(r.error.message).toBeTruthy();
    expect(f.xmlValidate('<a x="1"/>').ok).toBe(true);
  });
});

// ---------- YAML ----------
describe('object-formatters: YAML', () => {
  it('format 重排缩进', () => {
    const r = f.yamlFormat('name:   oss\nitems:   [1,2]', 2);
    expect(r.ok).toBe(true);
    expect(r.value).toBe('name: oss\nitems:\n  - 1\n  - 2\n');
  });

  it('validate 非法 YAML 返回行列', () => {
    const r = f.yamlValidate('a: [1,\nb: }');
    expect(r.ok).toBe(false);
    expect(r.error.line).toBeGreaterThan(0);
  });

  it('yamlToJson 输出 JSON（JSON_SCHEMA，日期保持字符串）', () => {
    const r = f.yamlToJson('when: 2026-01-01\nn: 1');
    expect(r.ok).toBe(true);
    const parsed = JSON.parse(r.value);
    expect(parsed.n).toBe(1);
    // JSON_SCHEMA 下日期保持字符串，不产生 Date 类型变化告警
    expect(r.warnings.length).toBe(0);
  });

  it('多文档 YAML loadAll 保持文档数', () => {
    const r = f.yamlToJson('---\na: 1\n---\na: 2');
    expect(r.ok).toBe(true);
    const arr = JSON.parse(r.value);
    expect(Array.isArray(arr)).toBe(true);
    expect(arr.length).toBe(2);
  });

  it('jsonToYaml 转换', () => {
    const r = f.jsonToYaml('{"a":1,"b":{"c":[1,2]}}');
    expect(r.ok).toBe(true);
    expect(r.value).toBe('a: 1\nb:\n  c:\n    - 1\n    - 2\n');
  });
});

// ---------- 通用转义 ----------
describe('object-formatters: 通用转义', () => {
  it('HTML escape/unescape 往返', () => {
    const raw = '<div class="a">&\'</div>';
    expect(f.htmlUnescape(f.htmlEscape(raw).value).value).toBe(raw);
  });

  it('URL encode/decode 往返', () => {
    const raw = 'a b/c?d=é';
    expect(f.urlDecode(f.urlEncode(raw).value).value).toBe(raw);
    expect(f.urlDecode('%zz').ok).toBe(false);
  });

  it('Base64 UTF-8 往返', () => {
    const raw = 'hello 世界';
    expect(f.base64Decode(f.base64Encode(raw).value).value).toBe(raw);
    expect(f.base64Decode('!!!').ok).toBe(false);
  });

  it('Unicode escape/unescape', () => {
    const esc = f.unicodeEscape('aé中');
    expect(esc.value).toBe('a\\u00e9\\u4e2d');
    expect(f.unicodeUnescape(esc.value).value).toBe('aé中');
  });
});

// ---------- object-editor services ----------
describe('object-editor: 编辑器模式识别', () => {
  const cases = [
    ['a.json', '', 'json'],
    ['a.json5', '', 'json5'],
    ['a.xml', '', 'xml'],
    ['a.yaml', '', 'yaml'],
    ['a.yml', '', 'yaml'],
    ['a.txt', '', 'text'],
    ['a.log', '', 'text'],
    ['a.conf', '', 'text'],
    ['a.js', '', 'javascript'],
    ['a.mjs', '', 'javascript'],
    ['a.ts', '', 'javascript'],
    ['a.html', '', 'html'],
    ['a.htm', '', 'html'],
    ['a.css', '', 'css'],
    ['a.sql', '', 'sql'],
    ['a.md', '', 'markdown'],
    ['a.sh', '', 'shell'],
    ['a.bash', '', 'shell'],
    ['a.properties', '', 'properties'],
    ['a.ini', '', 'properties'],
    ['unknown.xyz', '', 'text'],
    ['', 'application/json', 'json'],
    ['', 'text/xml; charset=utf-8', 'xml'],
    ['noext', 'application/yaml', 'yaml'],
  ];
  it.each(cases)('%s + %s → %s', (name, mime, expected) => {
    expect(editorModeOf(name, mime)).toBe(expected);
  });

  it('cmLanguageOf 映射', () => {
    expect(cmLanguageOf('json')).toBe('json');
    expect(cmLanguageOf('javascript')).toBe('javascript');
    expect(cmLanguageOf('text')).toBe('');
    expect(cmLanguageOf('yaml')).toBe('yaml');
  });

  it('primaryFormatAction 按类型返回', () => {
    expect(primaryFormatAction('json')).toEqual({ kind: 'json-format' });
    expect(primaryFormatAction('xml')).toEqual({ kind: 'xml-format' });
    expect(primaryFormatAction('yaml')).toEqual({ kind: 'yaml-format' });
    expect(primaryFormatAction('text')).toBeNull();
  });
});

describe('object-editor: 大小策略', () => {
  it('≤1MB 直接编辑', () => {
    expect(sizePolicy(512 * 1024).level).toBe('ok');
    expect(sizePolicy(512 * 1024).editable).toBe(true);
  });
  it('1-5MB 提示但可编辑', () => {
    const p = sizePolicy(3 * 1024 * 1024);
    expect(p.level).toBe('warn');
    expect(p.editable).toBe(true);
  });
  it('>5MB 拒绝', () => {
    expect(sizePolicy(6 * 1024 * 1024).editable).toBe(false);
  });
});

describe('object-editor: 状态机与 Dirty', () => {
  const flows = [
    ['loading', 'ready', true],
    ['loading', 'load_failed', true],
    ['ready', 'dirty', true],
    ['ready', 'saving', true],
    ['dirty', 'saving', true],
    ['saving', 'saved', true],
    ['saving', 'save_failed', true],
    ['saving', 'conflict', true],
    ['save_failed', 'saving', true],
    ['conflict', 'ready', true],
    ['conflict', 'dirty', true],
    ['dirty', 'closed', true],
    // 非法流转
    ['ready', 'saved', false],
    ['saving', 'ready', false],
    ['saved', 'saving', false],
    ['conflict', 'saving', false],
    ['load_failed', 'saving', false],
    ['saved', 'conflict', false],
  ];
  it.each(flows)('%s → %s = %s', (from, to, expected) => {
    expect(canTransitionStatus(from, to)).toBe(expected);
  });

  it('Dirty 只由内容比较决定', () => {
    expect(isDirty('abc', 'abc')).toBe(false);
    expect(isDirty('abc', 'abd')).toBe(true);
    expect(isDirty('', '')).toBe(false);
  });
});

describe('object-editor: Save As', () => {
  const badKeys = ['', '  ', '/a', 'a/', 'a\\b', 'a//b', 'a/../b', 'a/./b'];
  it.each(badKeys)('非法 key: %s', (key) => {
    expect(validateObjectKey(key).ok).toBe(false);
  });
  it('合法 key', () => {
    expect(validateObjectKey('config/app.json')).toEqual({ ok: true, value: 'config/app.json' });
  });
  it('contentTypeForKey 推断', () => {
    expect(contentTypeForKey('a.json')).toBe('application/json');
    expect(contentTypeForKey('a.yaml')).toBe('text/yaml');
    expect(contentTypeForKey('a.xyz')).toBe('application/octet-stream');
  });
});

describe('object-editor: 保存错误分类', () => {
  it('CONFLICT → conflict', () => {
    expect(classifySaveError({ code: 'CONFLICT' }).kind).toBe('conflict');
  });
  it('权限 → no_permission 不可重试', () => {
    const r = classifySaveError({ code: 'NO_PERMISSION' });
    expect(r.kind).toBe('no_permission');
    expect(r.retryable).toBe(false);
  });
  it('网络 → network 可重试', () => {
    expect(classifySaveError({ code: 'NETWORK' }).kind).toBe('network');
    expect(classifySaveError({ code: 'TIMEOUT' }).retryable).toBe(true);
  });
  it('超限 → too_large', () => {
    expect(classifySaveError({ code: 'LIMIT_EXCEEDED' }).kind).toBe('too_large');
  });
  it('其他 → oss_error', () => {
    expect(classifySaveError({ code: 'NoSuchThing' }).kind).toBe('oss_error');
  });
});