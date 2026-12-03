import { describe, expect, it, vi } from 'vitest';
import { DragDropBridge, DRAG_DROP_EVENT, basename } from '@app/bridge/shim/dragdrop';
import { createApi, dragDrop } from '@app/bridge/shim/index';

function fakeEvents() {
  let handler = null;
  const unlisten = vi.fn();
  const listen = vi.fn((event, callback) => {
    if (event === DRAG_DROP_EVENT) handler = callback;
    return Promise.resolve(unlisten);
  });
  return {
    events: { listen },
    listen,
    unlisten,
    emit: (payload) => handler && handler({ payload }),
  };
}

const FILES = ['C:\\Users\\fixture\\a.txt', 'C:\\Users\\fixture\\b.log', 'C:\\Users\\fixture\\dir\\c.png', '..\\rel\\note.txt'];

describe('拖拽路径桥', () => {
  it('3 文件 + 1 目录按原样投递（相对路径不被规范化）', () => {
    const bridge = new DragDropBridge(null);
    const received = [];
    bridge.subscribe((paths) => received.push(paths));

    bridge.handlePayload({ paths: FILES });

    expect(received).toHaveLength(1);
    expect(received[0]).toEqual(FILES);
  });

  it('attach 后由 tauri://drag-drop 事件驱动，并能按文件名命中缓存', async () => {
    const fake = fakeEvents();
    const bridge = new DragDropBridge(fake.events);
    const received = [];
    bridge.subscribe((paths) => received.push(paths));

    await bridge.attach();
    expect(fake.listen).toHaveBeenCalledWith(DRAG_DROP_EVENT, expect.any(Function));

    fake.emit({ paths: FILES });
    expect(received[0]).toEqual(FILES);

    expect(bridge.getPathForFile({ name: 'a.txt' })).toEqual({ ok: true, data: FILES[0] });
    expect(bridge.getPathForFile({ name: 'c.png' })).toEqual({ ok: true, data: FILES[2] });
    expect(basename('..\\rel\\note.txt')).toBe('note.txt');
  });

  it('非拖拽来源返回 UNAVAILABLE 且不抛错', () => {
    const bridge = new DragDropBridge(null);
    expect(() => bridge.getPathForFile(null)).not.toThrow();
    expect(bridge.getPathForFile({ name: 'never-dropped.txt' })).toMatchObject({
      ok: false,
      code: 'UNAVAILABLE',
    });

    const api = createApi();
    expect(api.system.getPathForFile({ name: 'never-dropped.txt' })).toMatchObject({
      ok: false,
      code: 'UNAVAILABLE',
    });

    dragDrop.handlePayload({ paths: ['C:\\tmp\\dropped.txt'] });
    expect(api.system.getPathForFile({ name: 'dropped.txt' })).toEqual({
      ok: true,
      data: 'C:\\tmp\\dropped.txt',
    });
    expect(api.system.subscribeDragDrop(() => {})).toMatch(/^drag-\d+$/);
  });
});