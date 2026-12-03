import { createHash } from 'node:crypto';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { createPath } from '@app/bridge/shim/path';
import { sha256Hex } from '@app/bridge/shim/sha256';

const win = createPath('win32');
const posix = createPath('linux');

const PATH_CASES = [
  { method: 'dirname', impl: 'pathDirname', args: ['C:\\a\\b'] },
  { method: 'dirname', impl: 'pathDirname', args: ['C:\\a'] },
  { method: 'dirname', impl: 'pathDirname', args: ['C:\\'] },
  { method: 'dirname', impl: 'pathDirname', args: ['a'] },
  { method: 'dirname', impl: 'pathDirname', args: ['/a/b/'] },
  { method: 'basename', impl: 'pathBasename', args: ['C:\\a\\b\\'] },
  { method: 'basename', impl: 'pathBasename', args: ['/a/b.txt'] },
  { method: 'join', impl: 'pathJoin', args: ['C:\\a', 'b', '..', 'c'] },
  { method: 'join', impl: 'pathJoin', args: ['/a', 'b', '..', 'c'] },
  { method: 'relative', impl: 'pathRelative', args: ['C:\\a\\b', 'C:\\a\\c'] },
  { method: 'relative', impl: 'pathRelative', args: ['/a/b', '/a/c/d'] },
  { method: 'relative', impl: 'pathRelative', args: ['/a/b', '/a/b'] },
];

const NORMALIZE_CASES = ['C:/a//b/../c', 'C:\\..\\a', '/a//b/../c', 'a/./b', '', '/'];

describe('path 双语义与 node:path 对齐', () => {
  it('win32 与 posix 12 组方法调用结果与 node:path 一致', () => {
    for (const testCase of PATH_CASES) {
      const isWin = testCase.args[0].includes(':') || testCase.args[0].includes('\\');
      const target = isWin ? win : posix;
      const oracle = isWin ? path.win32 : path.posix;
      expect(target[testCase.impl](...testCase.args), `${testCase.method}(${testCase.args.join(', ')})`).toBe(
        oracle[testCase.method](...testCase.args)
      );
    }
  });

  it('normalize 与 node:path 一致', () => {
    for (const input of NORMALIZE_CASES) {
      const isWin = input.includes(':') || input.includes('\\');
      expect((isWin ? win : posix).normalize(input), input).toBe((isWin ? path.win32 : path.posix).normalize(input));
    }
  });

  it('win32 与 posix 分隔符不同', () => {
    expect(win.sep).toBe('\\');
    expect(posix.sep).toBe('/');
    expect(posix.pathJoin('/a', 'b')).toBe('/a/b');
    expect(win.pathJoin('C:\\a', 'b')).toBe('C:\\a\\b');
  });
});

describe('sha256 纯 JS 兜底', () => {
  const inputs = ['', 'abc', 'a'.repeat(200), 'oss-browser-plus 迁移', '{"text":"中文与 emoji 🚀"}'];

  it('输出与 node:crypto 一致', () => {
    for (const input of inputs) {
      const expected = createHash('sha256').update(input, 'utf8').digest('hex');
      expect(sha256Hex(input), input).toBe(expected);
    }
  });

  it('输出为 64 位小写十六进制', () => {
    expect(sha256Hex('abc')).toMatch(/^[0-9a-f]{64}$/);
    expect(sha256Hex('abc')).toBe('ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad');
  });
});