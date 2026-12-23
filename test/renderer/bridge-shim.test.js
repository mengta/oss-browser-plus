import { afterEach, describe, expect, it, vi } from 'vitest';
import { CAPABILITIES, DOMAINS } from '@app/bridge/capabilities.generated';
import { createApi, install } from '@app/bridge/shim/index';

const exposed = CAPABILITIES.filter((spec) => spec.expose);

afterEach(() => {
  delete globalThis.__TAURI__;
  delete globalThis.__OSS_BOOTSTRAP__;
});

describe('bridge shim 能力枚举', () => {
  it('按生成清单暴露 11 域 / 122 方法（object-editor 新增 saveObjectAs 后基线）', () => {
    const api = createApi();
    expect(Object.keys(api).sort()).toEqual([...DOMAINS].sort());

    let total = 0;
    for (const domain of DOMAINS) {
      const expected = exposed
        .filter((spec) => spec.domain === domain)
        .map((spec) => spec.method)
        .sort();
      expect(Object.keys(api[domain]).sort()).toEqual(expected);
      total += Object.keys(api[domain]).length;
    }
    expect(total).toBe(122);
    expect(exposed.every((spec) => typeof api[spec.domain][spec.method] === 'function')).toBe(true);
  });

  it('install 把 API 挂到目标对象', () => {
    const target = {};
    install(target);
    expect(Object.keys(target.ossBrowser).sort()).toEqual([...DOMAINS].sort());
  });
});

describe('bridge shim 信封语义', () => {
  it('透传 Rust 信封、包装裸值并原样转发位置参数', async () => {
    const invoke = vi.fn().mockResolvedValueOnce({ ok: true, data: 7 }).mockResolvedValueOnce(42);
    globalThis.__TAURI__ = { core: { invoke } };

    const api = createApi();
    await expect(api.oss.listFiles('bucket', 'prefix')).resolves.toEqual({ ok: true, data: 7 });
    await expect(api.oss.listFiles('bucket')).resolves.toEqual({ ok: true, data: 42 });
    expect(invoke).toHaveBeenNthCalledWith(1, 'oss_list_files', { args: ['bucket', 'prefix'] });
  });

  it('调用异常归一为 ok:false 信封并保留 requestId', async () => {
    globalThis.__TAURI__ = {
      core: { invoke: vi.fn().mockRejectedValue({ code: 'NETWORK', message: 'boom', requestId: 'rid-1' }) },
    };
    const api = createApi();
    const result = await api.oss.listFiles({});
    expect(result).toMatchObject({ ok: false, code: 'NETWORK', message: 'boom', requestId: 'rid-1' });
  });

  it('缺少 __TAURI__ 时返回 UNAVAILABLE', async () => {
    const api = createApi();
    const result = await api.system.openExternal('https://example.com');
    expect(result).toMatchObject({ ok: false, code: 'UNAVAILABLE' });
  });

  it('Tauri 未注册命令归一为 UNAVAILABLE（不再冒 INTERNAL）', async () => {
    globalThis.__TAURI__ = {
      core: { invoke: vi.fn().mockRejectedValue('Command oss_list_all_buckets not found') },
    };
    const api = createApi();
    const result = await api.oss.listAllBuckets();
    expect(result).toMatchObject({ ok: false, code: 'UNAVAILABLE' });
    expect(String(result.message)).toContain('oss.listAllBuckets');
  });

  it('bootstrap.get 从注入快照同步返回', () => {
    const api = createApi();
    expect(api.bootstrap.get()).toMatchObject({ ok: false, code: 'UNAVAILABLE' });

    globalThis.__OSS_BOOTSTRAP__ = { appTitle: 'OSS Browser', appVersion: '2.0.0' };
    expect(api.bootstrap.get()).toEqual({ ok: true, data: { appTitle: 'OSS Browser', appVersion: '2.0.0' } });
  });
});

describe('bridge shim 降级', () => {
  it('清单缺失时仅保留 4 个最小方法且返回 UNAVAILABLE', async () => {
    const api = createApi([]);
    expect(Object.keys(api).sort()).toEqual(['bootstrap', 'system']);
    expect(Object.keys(api.system).sort()).toEqual(['getStaticServerPort', 'openExternal', 'showOpenDialog']);
    expect(Object.keys(api.bootstrap)).toEqual(['get']);

    await expect(api.system.getStaticServerPort()).resolves.toMatchObject({ ok: false, code: 'UNAVAILABLE' });
    await expect(api.bootstrap.get()).resolves.toMatchObject({ ok: false, code: 'UNAVAILABLE' });
  });
});