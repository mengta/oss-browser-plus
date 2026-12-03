import { afterEach, describe, expect, it, vi } from 'vitest';
import { createApi } from '@app/bridge/shim/index';

function makeTauri() {
  const listeners = [];
  const resolvers = [];
  const invoke = vi.fn(
    () =>
      new Promise((resolve) => {
        resolvers.push(resolve);
      })
  );
  const listen = vi.fn(async (event, handler) => {
    listeners.push({ event, handler });
    return vi.fn();
  });
  globalThis.__TAURI__ = { core: { invoke }, event: { listen } };
  return {
    invoke,
    listen,
    listeners,
    resolve: (value) => {
      const resolve = resolvers.shift();
      if (resolve) resolve(value);
    },
    resolveAll: (value) => {
      resolvers.splice(0).forEach((resolve) => resolve(value));
    },
  };
}

afterEach(() => {
  delete globalThis.__TAURI__;
});

describe('oss 批量进度桥接', () => {
  it('deleteFiles 把回调转成 progressId，仅投递匹配事件', async () => {
    const ctx = makeTauri();
    const api = createApi();
    const progress = vi.fn();
    const pending = api.oss.deleteFiles(
      { accessKeyId: 'ak' },
      'cn-hangzhou',
      'demo',
      [{ path: 'a.txt', name: 'a.txt', isFile: true }],
      progress
    );

    await vi.waitFor(() => expect(ctx.listen).toHaveBeenCalledTimes(1));

    const args = ctx.invoke.mock.calls[0][1].args;
    const progressId = args[args.length - 1].progressId;
    expect(typeof progressId).toBe('string');
    expect(args.some((item) => typeof item === 'function')).toBe(false);
    expect(ctx.listen.mock.calls[0][0]).toBe('oss:progress');

    const handler = ctx.listen.mock.calls[0][1];
    handler({ payload: { progressId: 'other', progress: { current: 99 } } });
    expect(progress).not.toHaveBeenCalled();

    handler({ payload: { progressId, progress: { current: 1, total: 2, errorCount: 0 } } });
    expect(progress).toHaveBeenCalledWith({ current: 1, total: 2, errorCount: 0 });

    ctx.resolve({ ok: true, data: [] });
    await pending;
  });

  it('命令返回后注销监听，无残留', async () => {
    const unlisten = vi.fn();
    globalThis.__TAURI__ = {
      core: { invoke: vi.fn().mockResolvedValue({ ok: true, data: [] }) },
      event: { listen: vi.fn(async () => unlisten) },
    };
    const api = createApi();
    await api.oss.deleteFiles(
      { accessKeyId: 'ak' },
      'cn',
      'demo',
      [{ path: 'a.txt', name: 'a.txt', isFile: true }],
      () => {}
    );
    expect(unlisten).toHaveBeenCalledTimes(1);
  });

  it('两路批量操作 progressId 互不串扰', async () => {
    const ctx = makeTauri();
    const api = createApi();
    const first = vi.fn();
    const second = vi.fn();
    const pendingFirst = api.oss.deleteFiles({ accessKeyId: 'ak' }, 'cn', 'demo', [], first);
    const pendingSecond = api.oss.deleteFiles({ accessKeyId: 'ak' }, 'cn', 'demo', [], second);
    await vi.waitFor(() => expect(ctx.listen).toHaveBeenCalledTimes(2));

    const ids = ctx.invoke.mock.calls.map((call) => call[1].args[call[1].args.length - 1].progressId);
    expect(ids[0]).not.toBe(ids[1]);

    const handlers = ctx.listen.mock.calls.map((call) => call[1]);
    handlers[1]({ payload: { progressId: ids[1], progress: { current: 2 } } });
    expect(first).not.toHaveBeenCalled();
    expect(second).toHaveBeenCalledWith({ current: 2 });

    ctx.resolveAll({ ok: true, data: [] });
    await pendingFirst;
    await pendingSecond;
  });

  it('copyFiles 保持位置参数并追加 progressId', async () => {
    const ctx = makeTauri();
    const api = createApi();
    const items = [{ path: 'dir/', name: 'dir', isFolder: true, bucket: 'src' }];
    const target = { bucket: 'dst', key: 'target/' };
    const pending = api.oss.copyFiles(
      { accessKeyId: 'ak' },
      'cn',
      items,
      target,
      () => {},
      true,
      'renamed'
    );

    await vi.waitFor(() => expect(ctx.invoke).toHaveBeenCalledTimes(1));
    const args = ctx.invoke.mock.calls[0][1].args;
    expect(args[1]).toBe('cn');
    expect(args[2]).toEqual(items);
    expect(args[3]).toEqual(target);
    expect(args[4]).toBe(true);
    expect(args[5]).toBe('renamed');
    expect(args[6]).toEqual({ progressId: expect.any(String) });

    ctx.resolve({ ok: true, data: [] });
    await pending;
  });

  it('无回调时保持原参数直连命令', async () => {
    globalThis.__TAURI__ = {
      core: { invoke: vi.fn().mockResolvedValue({ ok: true, data: [] }) },
      event: { listen: vi.fn() },
    };
    const api = createApi();
    await api.oss.deleteFiles({ accessKeyId: 'ak' }, 'cn', 'demo', []);
    expect(globalThis.__TAURI__.event.listen).not.toHaveBeenCalled();
    expect(globalThis.__TAURI__.core.invoke).toHaveBeenCalledWith('oss_delete_files', {
      args: [{ accessKeyId: 'ak' }, 'cn', 'demo', []],
    });
  });
});