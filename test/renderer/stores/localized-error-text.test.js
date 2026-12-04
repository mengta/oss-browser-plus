import { describe, it, expect } from 'vitest';
import { localizedErrorText } from '@renderer/stores/files.js';

// 错误文案友好化：四类已知错误走 i18n key，未知错误保留原始 code + message。
const tr = (key) => key;

describe('localizedErrorText：用户可见错误归一化', () => {
  it('权限类映射到 noPermission', () => {
    expect(localizedErrorText({ code: 'NO_PERMISSION' }, tr)).toBe('files.error.noPermission');
    expect(localizedErrorText({ code: 'AccessDenied', message: 'Forbidden' }, tr)).toBe(
      'files.error.noPermission'
    );
  });

  it('不存在/参数/网络分别映射', () => {
    expect(localizedErrorText({ code: 'NoSuchBucket', message: 'HTTP 404' }, tr)).toBe(
      'files.error.notFound'
    );
    expect(
      localizedErrorText(
        { code: 'NETWORK', message: 'network error: HTTP 400 InvalidArgument: Invalid Argument' },
        tr
      )
    ).toBe('files.error.invalidArgument');
    expect(localizedErrorText({ code: 'NETWORK', message: 'network error: timeout' }, tr)).toBe(
      'files.error.network'
    );
    expect(localizedErrorText({ code: 'NETWORK', message: 'HTTP 500 InternalError' }, tr)).toBe(
      'files.error.network'
    );
  });

  it('未知错误保留 code + message', () => {
    expect(localizedErrorText({ code: 'Unknown', message: 'boom' }, tr)).toBe('Unknown: boom');
  });
});