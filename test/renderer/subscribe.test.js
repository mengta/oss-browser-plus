import { describe, expect, it, vi } from 'vitest';
import { SubscriptionRegistry, idPrefix, pickId } from '@app/bridge/shim/subscribe';

function deferred() {
  let resolve;
  const promise = new Promise((done) => {
    resolve = done;
  });
  return { promise, resolve };
}

function fakeEvents() {
  const unlisten = vi.fn();
  const listen = vi.fn(() => Promise.resolve(unlisten));
  return { events: { listen }, listen, unlisten };
}

describe('订阅 ID 语义', () => {
  it('同步返回 sub-N / window-N / drag-N 形式的 ID', () => {
    const { events } = fakeEvents();
    const registry = new SubscriptionRegistry(events);

    expect(registry.subscribe('transfer', 'transfer:progress', () => {})).toBe('sub-1');
    expect(registry.subscribe('upgrade', 'upgrade:state', () => {})).toBe('sub-2');
    expect(registry.subscribe('system', 'window:maximized-changed', () => {})).toBe('window-3');
    expect(registry.subscribe('system', 'tauri://drag-drop', () => {})).toBe('drag-4');
    expect(idPrefix('system', 'tauri://drag-drop')).toBe('drag');
  });

  it('pickId 兼容 {ok,data} 信封与裸值', () => {
    expect(pickId({ ok: true, data: 'sub-9' })).toBe('sub-9');
    expect(pickId('sub-9')).toBe('sub-9');
    expect(pickId({ ok: false, code: 'UNAVAILABLE' })).toEqual({ ok: false, code: 'UNAVAILABLE' });
  });
});

describe('订阅生命周期', () => {
  it('注册完成前退订不泄漏监听', async () => {
    const pending = deferred();
    const unlisten = vi.fn();
    const listen = vi.fn(() => pending.promise);
    const registry = new SubscriptionRegistry({ listen });

    const id = registry.subscribe('transfer', 'transfer:progress', () => {});
    expect(registry.unsubscribe(id)).toBe(true);
    expect(registry.count()).toBe(0);

    pending.resolve(unlisten);
    await Promise.resolve();
    await Promise.resolve();

    expect(unlisten).toHaveBeenCalledTimes(1);
    expect(registry.activeIds()).toEqual([]);
  });

  it('两个域订阅互不串扰，退订一个不影响另一个', async () => {
    const handlers = {};
    const unlistenCalls = [];
    const listen = vi.fn((event, handler) => {
      handlers[event] = handler;
      const fn = vi.fn();
      unlistenCalls.push(fn);
      return Promise.resolve(fn);
    });
    const registry = new SubscriptionRegistry({ listen });

    const transferEvents = [];
    const upgradeEvents = [];
    const transferId = registry.subscribe('transfer', 'transfer:progress', (payload) => transferEvents.push(payload));
    const upgradeId = registry.subscribe('upgrade', 'upgrade:state', (payload) => upgradeEvents.push(payload));
    await Promise.resolve();
    await Promise.resolve();

    handlers['transfer:progress']({ payload: { taskId: 't1', percent: 10 } });
    handlers['upgrade:state']({ payload: { state: 'checking' } });

    expect(transferEvents).toEqual([{ taskId: 't1', percent: 10 }]);
    expect(upgradeEvents).toEqual([{ state: 'checking' }]);

    expect(registry.unsubscribe(transferId)).toBe(true);
    handlers['transfer:progress']({ payload: { taskId: 't1', percent: 20 } });
    expect(transferEvents).toHaveLength(1);

    handlers['upgrade:state']({ payload: { state: 'ready' } });
    expect(upgradeEvents).toHaveLength(2);
    expect(registry.count()).toBe(1);
    expect(registry.unsubscribe('sub-404')).toBe(false);
    expect(registry.unsubscribe(upgradeId)).toBe(true);
    expect(registry.count()).toBe(0);
    expect(unlistenCalls[0]).toHaveBeenCalledTimes(1);
  });
});