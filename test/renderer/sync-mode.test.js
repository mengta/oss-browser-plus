import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  configFromGlobals,
  resetSyncResolution,
  resolveSyncMode,
  syncCall,
  syncUrl,
} from '@app/bridge/shim/sync';

const config = { baseUrl: 'http://127.0.0.1:7123/', token: 'fixture-token' };

beforeEach(() => {
  resetSyncResolution();
  delete globalThis.__OSS_SYNC__;
});

function fakeTransport(status, body) {
  return { post: vi.fn(() => ({ status, body: typeof body === 'string' ? body : JSON.stringify(body) })) };
}

describe('同步模式选择', () => {
  it('端点 / 内置 / 异步三级降级', () => {
    expect(resolveSyncMode(config, false)).toBe('endpoint');
    expect(resolveSyncMode(null, true)).toBe('builtin');
    expect(resolveSyncMode(null, false)).toBe('async');
    expect(resolveSyncMode({ baseUrl: '', token: '' }, false)).toBe('async');
  });

  it('端点 URL 去除重复斜杠', () => {
    expect(syncUrl(config, 'digest', 'sha256Hex')).toBe('http://127.0.0.1:7123/sync/digest/sha256Hex');
  });
});

describe('同步端点调用', () => {
  it('端点可用时同步返回同构信封并携带令牌（Origin 由浏览器注入）', () => {
    const transport = fakeTransport(200, { ok: true, data: 'abc123' });
    const result = syncCall({ domain: 'digest', method: 'sha256Hex', payload: { text: 'abc' }, config, transport });

    expect(result).toEqual({ ok: true, data: 'abc123' });
    expect(transport.post).toHaveBeenCalledTimes(1);
    const [url, payload, headers] = transport.post.mock.calls[0];
    expect(url).toBe('http://127.0.0.1:7123/sync/digest/sha256Hex');
    expect(payload).toEqual({ text: 'abc' });
    expect(headers['x-oss-token']).toBe('fixture-token');
    expect(headers.origin).toBeUndefined();
  });

  it('首个端口未监听时按候选端口回退', () => {
    const transport = {
      post: vi.fn((url) => {
        if (url.indexOf(':7123') >= 0) throw new Error('ECONNREFUSED');
        return { status: 200, body: JSON.stringify({ ok: true, data: 'from-7124' }) };
      }),
    };
    const candidates = ['http://127.0.0.1:7123', 'http://127.0.0.1:7124'];
    const result = syncCall({
      domain: 'credentials',
      method: 'isAvailable',
      config: { baseUrl: candidates[0], token: 't', candidates },
      transport,
    });

    expect(result).toEqual({ ok: true, data: 'from-7124' });
    expect(transport.post).toHaveBeenCalledTimes(2);
    expect(transport.post.mock.calls[1][0]).toContain(':7124');
  });

  it('从注入的 __OSS_SYNC__ 构造候选配置', () => {
    globalThis.__OSS_SYNC__ = { token: 'fixture-token', ports: [7125, 7126] };
    const resolved = configFromGlobals();
    expect(resolved).toMatchObject({ token: 'fixture-token', baseUrl: 'http://127.0.0.1:7125' });
    expect(resolved.candidates).toEqual(['http://127.0.0.1:7125', 'http://127.0.0.1:7126']);

    globalThis.__OSS_SYNC__ = {};
    expect(configFromGlobals()).toBeNull();
  });

  it('端点抛错或非 200 时降级到内置实现', () => {
    const throwing = {
      post: vi.fn(() => {
        throw new Error('connection refused');
      }),
    };
    let called = 0;
    const builtin = () => {
      called += 1;
      return { ok: true, data: 'builtin' };
    };

    expect(syncCall({ domain: 'credentials', method: 'isAvailable', config, transport: throwing, builtin })).toEqual({
      ok: true,
      data: 'builtin',
    });
    expect(called).toBe(1);

    const forbidden = fakeTransport(403, { ok: false, code: 'NO_PERMISSION' });
    expect(syncCall({ domain: 'credentials', method: 'protect', config, transport: forbidden, builtin })).toEqual({
      ok: true,
      data: 'builtin',
    });
  });

  it('无端点且无内置实现时异步返回 UNAVAILABLE', async () => {
    const result = syncCall({ domain: 'credentials', method: 'protect' });
    await expect(result).resolves.toMatchObject({ ok: false, code: 'UNAVAILABLE' });
    expect(resolveSyncMode(undefined, false)).toBe('async');
  });
});