import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import AddressBar from '@renderer/components/business/files/AddressBar.vue';
import { createRendererI18n } from '@renderer/i18n/index.js';
import { useFilesStore } from '@renderer/stores/files.js';
import { useAuthStore } from '@renderer/stores/auth.js';

// 地址栏返回上级：bucket 根 → bucket 列表（受 ListBuckets 权限门控）。

function installFilesOss(handlers) {
  window.ossBrowser = window.ossBrowser || {};
  window.ossBrowser.oss = {
    listAllBuckets: handlers.listAllBuckets || (() => Promise.resolve({ ok: true, data: [] })),
    listFiles: handlers.listFiles || (() => Promise.resolve({ ok: true, data: { data: [], marker: null } })),
    checkFileExists:
      handlers.checkFileExists ||
      (() => Promise.reject(Object.assign(new Error('NoSuchKey'), { code: 'NoSuchKey' }))),
  };
}

function mountWith(wrapperComponent) {
  const i18n = createRendererI18n();
  return mount(wrapperComponent, {
    global: { plugins: [createPinia(), i18n] },
  });
}

const mountedWrappers = [];

afterEach(() => {
  while (mountedWrappers.length) {
    try {
      mountedWrappers.pop().unmount();
    } catch (err) {
      /* 已卸载 */
    }
  }
});

beforeEach(() => {
  localStorage.clear();
  window.ossBrowser = window.ossBrowser || {};
  delete window.ossBrowser.oss;
  vi.restoreAllMocks();
  setActivePinia(createPinia());
});

describe('AddressBar：返回上级与 bucket 列表', () => {
  it('goUp：多级回退逐级 pop；无 ListBuckets 权限时 bucket 根按钮禁用', async () => {
    installFilesOss({});
    const wrapper = mountWith(AddressBar);
    mountedWrappers.push(wrapper);
    useAuthStore().listBucketsDenied = true;
    const input = wrapper.find('[data-testid="address-input"]');
    const up = wrapper.find('[data-testid="address-go-up"]');
    await input.setValue('oss://b/docs/2024/');
    await wrapper.find('form').trigger('submit.prevent');
    await flushPromises();
    expect(up.attributes('disabled')).toBeUndefined();

    await up.trigger('click');
    await flushPromises();
    expect(input.element.value).toBe('oss://b/docs/');

    await up.trigger('click');
    await flushPromises();
    expect(input.element.value).toBe('oss://b/');
    expect(up.attributes('disabled')).toBeDefined();

    await up.trigger('click');
    await flushPromises();
    expect(input.element.value).toBe('oss://b/');
  });

  it('goUp：有 ListBuckets 权限时从 bucket 根回到 bucket 列表', async () => {
    installFilesOss({
      listAllBuckets: () => Promise.resolve({ ok: true, data: [{ name: 'b' }] }),
    });
    const wrapper = mountWith(AddressBar);
    mountedWrappers.push(wrapper);
    useAuthStore().listBucketsDenied = false;
    const input = wrapper.find('[data-testid="address-input"]');
    const up = wrapper.find('[data-testid="address-go-up"]');
    await input.setValue('oss://b/');
    await wrapper.find('form').trigger('submit.prevent');
    await flushPromises();
    const files = useFilesStore();
    expect(files.bucket).toBe('b');
    expect(up.attributes('disabled')).toBeUndefined();

    await up.trigger('click');
    await flushPromises();
    expect(files.bucket).toBe('');
    expect(files.isBucketList).toBe(true);
    expect(files.buckets.map((item) => item.name)).toContain('b');
    expect(input.element.value).toBe('oss://');
    expect(up.attributes('disabled')).toBeDefined();
  });
});