import { describe, it, expect } from 'vitest';
import { mount } from '@vue/test-utils';
import DropZone from '@renderer/components/base/DropZone.vue';

function mountZone() {
  return mount(DropZone, { global: { stubs: { transition: false } } });
}

describe('DropZone：拖拽取路径', () => {
  it('getPathForFile 返回 { ok, data } 时取 data 作为路径', async () => {
    window.ossBrowser.system.getPathForFile = () => ({ ok: true, data: 'C:/tmp/a.txt' });
    const wrapper = mountZone();

    await wrapper.find('[data-testid="drop-zone"]').trigger('drop', {
      dataTransfer: { files: [{ name: 'a.txt' }] },
    });

    expect(wrapper.emitted('dropped').slice(-1)[0][0]).toEqual(['C:/tmp/a.txt']);
    wrapper.unmount();
  });

  it('桥接失败时回退 File.path（Electron < 32）', async () => {
    window.ossBrowser.system.getPathForFile = () => ({ ok: false, code: 'INTERNAL', message: 'failed' });
    const wrapper = mountZone();

    await wrapper.find('[data-testid="drop-zone"]').trigger('drop', {
      dataTransfer: { files: [{ name: 'b.txt', path: 'D:/tmp/b.txt' }] },
    });

    expect(wrapper.emitted('dropped').slice(-1)[0][0]).toEqual(['D:/tmp/b.txt']);
    wrapper.unmount();
  });

  it('Tauri 拖拽路径数组直接消费（3 文件 + 1 目录，相对路径保留）', async () => {
    let deliver = null;
    window.ossBrowser.system.subscribeDragDrop = (callback) => {
      deliver = callback;
      return 'drag-1';
    };
    const wrapper = mountZone();

    expect(typeof deliver).toBe('function');
    deliver(['C:/tmp/a.txt', 'C:/tmp/b.log', 'C:/tmp/c.png', '..\\rel\\note.txt']);
    await wrapper.vm.$nextTick();

    expect(wrapper.emitted('dropped').slice(-1)[0][0]).toEqual([
      'C:/tmp/a.txt',
      'C:/tmp/b.log',
      'C:/tmp/c.png',
      '..\\rel\\note.txt',
    ]);
    wrapper.unmount();
  });

  it('Tauri 路径后 300ms 内的 DOM drop 不再重复投递', async () => {
    let deliver = null;
    window.ossBrowser.system.subscribeDragDrop = (callback) => {
      deliver = callback;
      return 'drag-2';
    };
    window.ossBrowser.system.getPathForFile = () => ({ ok: false, code: 'UNAVAILABLE' });
    const wrapper = mountZone();

    deliver(['C:/tmp/a.txt']);
    await wrapper.vm.$nextTick();
    await wrapper.find('[data-testid="drop-zone"]').trigger('drop', {
      dataTransfer: { files: [{ name: 'a.txt' }] },
    });

    expect(wrapper.emitted('dropped')).toHaveLength(1);
    wrapper.unmount();
  });

  it('无 subscribeDragDrop 时回退 getPathForFile 且不抛错', async () => {
    delete window.ossBrowser.system.subscribeDragDrop;
    window.ossBrowser.system.getPathForFile = () => ({ ok: true, data: 'C:/tmp/fallback.txt' });
    const wrapper = mountZone();

    await wrapper.find('[data-testid="drop-zone"]').trigger('drop', {
      dataTransfer: { files: [{ name: 'fallback.txt' }] },
    });

    expect(wrapper.emitted('dropped').slice(-1)[0][0]).toEqual(['C:/tmp/fallback.txt']);
    wrapper.unmount();
  });
});