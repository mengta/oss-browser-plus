import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createApi } from '@app/bridge/shim/index';

let originalXhr;

beforeEach(() => {
  originalXhr = globalThis.XMLHttpRequest;
  delete globalThis.__OSS_SYNC__;
});

afterEach(() => {
  globalThis.XMLHttpRequest = originalXhr;
  delete globalThis.__OSS_SYNC__;
});

function stubXhr(status, body) {
  const calls = [];
  globalThis.XMLHttpRequest = class {
    open(method, url, async) {
      calls.push({ method, url, async });
    }
    setRequestHeader() {}
    send() {
      this.status = status;
      this.responseText = typeof body === 'string' ? body : JSON.stringify(body);
    }
  };
  return calls;
}

describe('shim 凭证同步接线', () => {
  it('无注入同步配置时同步返回 UNAVAILABLE（不返回 Promise）', () => {
    const api = createApi();
    const result = api.credentials.isAvailable();
    expect(result).toMatchObject({ ok: false, code: 'UNAVAILABLE' });
    expect(typeof result.then).toBe('undefined');
  });

  it('有同步配置时走端点并同步返回同构信封', () => {
    globalThis.__OSS_SYNC__ = { token: 'fixture-token', ports: [7123] };
    const calls = stubXhr(200, { ok: true, data: true });
    const api = createApi();

    const result = api.credentials.isAvailable();
    expect(result).toEqual({ ok: true, data: true });
    expect(calls).toHaveLength(1);
    expect(calls[0].method).toBe('POST');
    expect(calls[0].url).toBe('http://127.0.0.1:7123/sync/credentials/isAvailable');
    expect(calls[0].async).toBe(false);
  });

  it('端点 403 时不再换端口，直接降级为 UNAVAILABLE', () => {
    globalThis.__OSS_SYNC__ = { token: 'fixture-token', ports: [7123, 7124] };
    const calls = stubXhr(403, { ok: false, code: 'NO_PERMISSION' });
    const api = createApi();

    expect(api.credentials.protect('YQ==')).toMatchObject({
      ok: false,
      code: 'UNAVAILABLE',
    });
    expect(calls).toHaveLength(1);
  });

  it('digest.sha256Hex 内置同步实现', () => {
    const api = createApi();
    expect(api.digest.sha256Hex('abc')).toEqual({
      ok: true,
      data: 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad',
    });
  });
});

describe('凭证同步方法枚举', () => {
  it('7 个同步方法均为函数且同步返回信封', () => {
    const api = createApi();
    for (const method of [
      'isAvailable',
      'protect',
      'release',
      'aesGcmEncrypt',
      'aesGcmDecrypt',
      'legacyCipher',
      'legacyDecipher',
    ]) {
      const result = api.credentials[method]();
      expect(typeof api.credentials[method]).toBe('function');
      expect(result && typeof result.ok).toBe('boolean');
      expect(typeof result.then).toBe('undefined');
    }
  });
});