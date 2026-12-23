import { describe, it, expect, beforeEach } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import { createPinia, getActivePinia } from 'pinia';
import ObjectEditorWorkbench from '@renderer/components/business/object-editor/ObjectEditorWorkbench.vue';
import ObjectMetadataPanel from '@renderer/components/business/object-editor/ObjectMetadataPanel.vue';
import CodeEditor from '@renderer/components/base/CodeEditor.vue';
import CodeModal from '@renderer/components/business/preview/CodeModal.vue';
import { createRendererI18n } from '@renderer/i18n/index.js';
import { useUiStore } from '@renderer/stores/ui.js';

// 云端对象开发者工具工作台组件契约（需求 3.2/5/6/7/11/12）

const BUCKET_INFO = { region: 'cn-x', bucket: 'demo-bucket' };
const OBJECT_INFO = { name: 'app.json', path: 'config/app.json', size: 8, type: 'application/json' };

let ossCalls = [];
let saveContentQueue = [];
let saveObjectAsQueue = [];
let getContentQueue = [];

function installOss(overrides) {
  ossCalls = [];
  saveContentQueue = [];
  saveObjectAsQueue = [];
  getContentQueue = [];
  const oss = Object.assign(
    {
      getContent: (auth, region, bucket, key) => {
        ossCalls.push(['getContent', region, bucket, key]);
        const next = getContentQueue.shift();
        return Promise.resolve({ ok: true, data: next || { content: '{"a":1}', etag: '"etag-1"', contentType: 'application/json', size: 8, utf8Valid: true } });
      },
      saveContent: (auth, region, bucket, key, content, isCodeSave, expectedEtag) => {
        ossCalls.push(['saveContent', region, bucket, key, content, expectedEtag]);
        const next = saveContentQueue.shift();
        if (next && next.reject) {
          return Promise.resolve({ ok: false, code: next.code, message: next.message });
        }
        return Promise.resolve({ ok: true, data: { etag: '"etag-new"' } });
      },
      saveObjectAs: (auth, region, bucket, key, content, options) => {
        ossCalls.push(['saveObjectAs', region, bucket, key, content, options]);
        const next = saveObjectAsQueue.shift();
        if (next && next.reject) {
          return Promise.resolve({ ok: false, code: next.code, message: next.message });
        }
        return Promise.resolve({ ok: true, data: { etag: '"etag-as"', existed: false } });
      },
      getMeta: () => {
        ossCalls.push(['getMeta']);
        return Promise.resolve({
          ok: true,
          data: { ETag: 'etag-1', ContentType: 'application/json', ContentLength: 8, StorageClass: 'Standard', LastModified: 'Wed, 16 Dec 2026 00:00:00 GMT', Metadata: { owner: 'alice' } },
        });
      },
      getACL: () => {
        ossCalls.push(['getACL']);
        return Promise.resolve({ ok: true, data: { acl: 'default' } });
      },
      listAllBuckets: () => Promise.resolve({ ok: true, data: [] }),
      listFiles: () => Promise.resolve({ ok: true, data: [], marker: null }),
      getFileInfo: () => Promise.resolve({ ok: true, data: {} }),
      signatureUrl2: () => Promise.resolve({ ok: true, data: 'https://b.example.com/x' }),
    },
    overrides || {}
  );
  window.ossBrowser = window.ossBrowser || {};
  window.ossBrowser.oss = oss;
  window.ossBrowser.system = window.ossBrowser.system || {};
  window.ossBrowser.system.clipboardWriteText = () => Promise.resolve({ ok: true });
  window.ossBrowser.system.getStaticUrl = () => Promise.resolve({ ok: true, data: 'http://127.0.0.1:1/x' });
  return oss;
}

function mountWorkbench(props, pinia) {
  return mount(ObjectEditorWorkbench, {
    props: Object.assign(
      { objectInfo: OBJECT_INFO, bucketInfo: BUCKET_INFO, fileType: { type: 'code', ext: ['json'] } },
      props || {}
    ),
    global: { plugins: [pinia || getActivePinia() || createPinia(), createRendererI18n()] },
  });
}

async function mountLoaded() {
  const pinia = getActivePinia() || createPinia();
  const wrapper = mountWorkbench(null, pinia);
  await flushPromises();
  return wrapper;
}

function editContent(wrapper, next) {
  wrapper.findComponent(CodeEditor).vm.$emit('update:modelValue', next);
  return flushPromises();
}

beforeEach(() => {
  installOss();
});

describe('ObjectEditorWorkbench: 加载与状态栏', () => {
  it('加载成功：info bar / 状态栏 / Dirty=false', async () => {
    const wrapper = await mountLoaded();
    const info = wrapper.find('[data-testid="workbench-info"]').text();
    expect(info).toContain('oss://demo-bucket/config/app.json');
    expect(info).toContain('JSON');
    expect(wrapper.find('[data-testid="editor-status-ready"]').exists()).toBe(true);
    expect(wrapper.find('[data-testid="dirty-state-no"]').exists()).toBe(true);
    wrapper.unmount();
  });

  it('编辑内容后 Dirty=true，撤销回原文后 Dirty=false', async () => {
    const wrapper = await mountLoaded();
    await editContent(wrapper, '{"a":2}');
    expect(wrapper.find('[data-testid="dirty-state-yes"]').exists()).toBe(true);

    await editContent(wrapper, '{"a":1}');
    expect(wrapper.find('[data-testid="dirty-state-no"]').exists()).toBe(true);
    wrapper.unmount();
  });

  it('JSON 语法错误在状态栏与提示条展示', async () => {
    const wrapper = await mountLoaded();
    await editContent(wrapper, '{"a":');
    // 防抖 500ms
    await new Promise((resolve) => setTimeout(resolve, 700));
    expect(wrapper.find('[data-testid="syntax-error"]').exists()).toBe(true);
    wrapper.unmount();
  });
});

describe('ObjectEditorWorkbench: 格式化工具', () => {
  it('格式化按钮应用 JSON Pretty Print 且进入 Dirty', async () => {
    const wrapper = await mountLoaded();
    await editContent(wrapper, '{"a":1,"b":[1,2]}');
    await wrapper.find('[data-testid="tool-format"]').trigger('click');
    await flushPromises();
    expect(wrapper.findComponent(CodeEditor).props('modelValue')).toContain('"a": 1');
    expect(wrapper.find('[data-testid="dirty-state-yes"]').exists()).toBe(true);
    wrapper.unmount();
  });

  it('格式化失败保留原始内容', async () => {
    const wrapper = await mountLoaded();
    await editContent(wrapper, 'not json {');
    await wrapper.find('[data-testid="tool-format"]').trigger('click');
    await flushPromises();
    expect(wrapper.findComponent(CodeEditor).props('modelValue')).toBe('not json {');
    wrapper.unmount();
  });

  it('转义菜单：base64 编码作用于全文', async () => {
    const wrapper = await mountLoaded();
    await wrapper.find('[data-testid="tool-escape"]').trigger('click');
    const menu = wrapper.find('[data-testid="escape-menu"]');
    expect(menu.exists()).toBe(true);
    await wrapper.find('[data-testid="tool-base64-encode"]').trigger('click');
    await flushPromises();
    expect(wrapper.findComponent(CodeEditor).props('modelValue')).toBe(btoa('{"a":1}'));
    wrapper.unmount();
  });
});

describe('ObjectEditorWorkbench: 安全保存流程', () => {
  it('保存：先覆盖确认，确认后 saveContent 携带基准 ETag，状态 saved', async () => {
    const wrapper = await mountLoaded();
    await editContent(wrapper, '{"a":2}');

    await wrapper.find('[data-testid="workbench-save"]').trigger('click');
    const confirm = wrapper.find('[data-testid="object-save-confirm"]');
    expect(confirm.exists()).toBe(true);
    expect(confirm.text()).toContain('demo-bucket');
    expect(confirm.text()).toContain('config/app.json');

    await wrapper.find('[data-testid="save-confirm-ok"]').trigger('click');
    await flushPromises();

    const saveCall = ossCalls.find((c) => c[0] === 'saveContent');
    expect(saveCall).toEqual(['saveContent', 'cn-x', 'demo-bucket', 'config/app.json', '{"a":2}', 'etag-1']);
    expect(wrapper.find('[data-testid="editor-status-saved"]').exists()).toBe(true);
    expect(wrapper.find('[data-testid="dirty-state-no"]').exists()).toBe(true);
    wrapper.unmount();
  });

  it('取消保存：不发起 saveContent，保持 Dirty', async () => {
    const wrapper = await mountLoaded();
    await editContent(wrapper, '{"a":2}');
    await wrapper.find('[data-testid="workbench-save"]').trigger('click');
    await wrapper.find('[data-testid="save-confirm-cancel"]').trigger('click');
    await flushPromises();
    expect(ossCalls.some((c) => c[0] === 'saveContent')).toBe(false);
    expect(wrapper.find('[data-testid="dirty-state-yes"]').exists()).toBe(true);
    wrapper.unmount();
  });

  it('无修改点保存：提示且不弹确认', async () => {
    const wrapper = await mountLoaded();
    await wrapper.find('[data-testid="workbench-save"]').trigger('click');
    await flushPromises();
    expect(wrapper.find('[data-testid="object-save-confirm"]').exists()).toBe(false);
    expect(ossCalls.some((c) => c[0] === 'saveContent')).toBe(false);
    wrapper.unmount();
  });

  it('保存冲突：进入冲突处理界面，本地内容保留', async () => {
    saveContentQueue.push({ reject: true, code: 'CONFLICT', message: 'object changed' });
    const wrapper = await mountLoaded();
    await editContent(wrapper, '{"a":2}');
    await wrapper.find('[data-testid="workbench-save"]').trigger('click');
    await wrapper.find('[data-testid="save-confirm-ok"]').trigger('click');
    await flushPromises();

    const conflict = wrapper.find('[data-testid="object-conflict"]');
    expect(conflict.exists()).toBe(true);
    expect(wrapper.find('[data-testid="editor-status-conflict"]').exists()).toBe(true);
    expect(wrapper.findComponent(CodeEditor).props('modelValue')).toBe('{"a":2}');

    // 取消冲突处理 → 保留本地（Dirty 保持）
    await wrapper.find('[data-testid="conflict-cancel"]').trigger('click');
    await flushPromises();
    expect(wrapper.find('[data-testid="dirty-state-yes"]').exists()).toBe(true);
    wrapper.unmount();
  });

  it('保存失败：错误详情界面 + 本地内容保留 + 可重试', async () => {
    saveContentQueue.push({ reject: true, code: 'NETWORK', message: 'network unreachable' });
    const wrapper = await mountLoaded();
    await editContent(wrapper, '{"a":2}');
    await wrapper.find('[data-testid="workbench-save"]').trigger('click');
    await wrapper.find('[data-testid="save-confirm-ok"]').trigger('click');
    await flushPromises();

    const overlay = wrapper.find('[data-testid="save-error-overlay"]');
    expect(overlay.exists()).toBe(true);
    expect(overlay.text()).toContain('network unreachable');
    expect(wrapper.findComponent(CodeEditor).props('modelValue')).toBe('{"a":2}');
    expect(wrapper.find('[data-testid="dirty-state-yes"]').exists()).toBe(true);

    // 重试成功
    await wrapper.find('[data-testid="save-error-retry"]').trigger('click');
    await flushPromises();
    expect(wrapper.find('[data-testid="editor-status-saved"]').exists()).toBe(true);
    wrapper.unmount();
  });

  it('非 UTF-8 文件禁止保存', async () => {
    getContentQueue.push({ content: 'lossy', etag: '"e1"', utf8Valid: false, size: 8, contentType: 'text/plain' });
    const wrapper = await mountLoaded();
    expect(wrapper.find('[data-testid="workbench-save"]').attributes('disabled')).toBeDefined();
    expect(wrapper.find('[data-testid="workbench-utf8-warn"]').exists()).toBe(true);
    wrapper.unmount();
  });
});

describe('ObjectEditorWorkbench: 关闭保护', () => {
  it('Dirty 编辑器关闭必须确认；放弃修改后才 emit close', async () => {
    const wrapper = await mountLoaded();
    await editContent(wrapper, '{"a":2}');
    // BaseModal 的 × 按钮
    await wrapper.find('[data-testid="base-modal-close"]').trigger('click');
    expect(wrapper.find('[data-testid="close-confirm"]').exists()).toBe(true);
    expect(wrapper.emitted('close')).toBeUndefined();

    await wrapper.find('[data-testid="close-discard"]').trigger('click');
    await flushPromises();
    expect(wrapper.emitted('close')).toBeTruthy();
    wrapper.unmount();
  });

  it('无修改时直接关闭', async () => {
    const wrapper = await mountLoaded();
    await wrapper.find('[data-testid="base-modal-close"]').trigger('click');
    expect(wrapper.find('[data-testid="close-confirm"]').exists()).toBe(false);
    expect(wrapper.emitted('close')).toBeTruthy();
    wrapper.unmount();
  });
});

describe('ObjectEditorWorkbench: Diff 与元数据', () => {
  it('未修改时 Diff 状态为 clean；修改后为 dirty', async () => {
    const wrapper = await mountLoaded();
    await wrapper.find('[data-testid="tab-diff"]').trigger('click');
    expect(wrapper.find('[data-testid="diff-status-clean"]').exists()).toBe(true);

    await editContent(wrapper, '{"a":2}');
    expect(wrapper.find('[data-testid="diff-status-dirty"]').exists()).toBe(true);
    wrapper.unmount();
  });

  it('元数据 Tab：加载 getMeta/getACL 并渲染字段与复制按钮', async () => {
    const wrapper = await mountLoaded();
    await wrapper.find('[data-testid="tab-metadata"]').trigger('click');
    await flushPromises();

    expect(ossCalls.some((c) => c[0] === 'getMeta')).toBe(true);
    expect(ossCalls.some((c) => c[0] === 'getACL')).toBe(true);
    const panel = wrapper.find('[data-testid="object-metadata"]');
    expect(panel.text()).toContain('config/app.json');
    expect(panel.text()).toContain('etag-1');
    expect(panel.text()).toContain('Standard');
    expect(panel.text()).toContain('owner = alice');
    expect(panel.find('[data-testid="metadata-copy-etag"]').exists()).toBe(true);
    wrapper.unmount();
  });

  it('元数据加载失败独立显示错误，不影响编辑器', async () => {
    installOss({
      getMeta: () => Promise.resolve({ ok: false, code: 'OSS_ERROR', message: 'meta boom' }),
      getACL: () => Promise.resolve({ ok: false, code: 'NO_PERMISSION', message: 'acl denied' }),
    });
    const wrapper = await mountLoaded();
    await wrapper.find('[data-testid="tab-metadata"]').trigger('click');
    await flushPromises();

    expect(wrapper.find('[data-testid="metadata-error"]').text()).toContain('meta boom');
    expect(wrapper.findComponent(CodeEditor).props('modelValue')).toBe('{"a":1}');
    wrapper.unmount();
  });

  it('元数据面板：不支持的字段显示为不支持且无复制按钮', () => {
    const pinia = getActivePinia() || createPinia();
    const wrapper = mount(ObjectMetadataPanel, {
      props: {
        metadata: { ETag: 'etag-1', ContentType: 'application/json' },
        acl: '',
        aclError: 'denied',
        bucket: 'demo-bucket',
        region: 'cn-x',
        objectKey: 'config/app.json',
      },
      global: { plugins: [pinia, createRendererI18n()] },
    });
    const text = wrapper.text();
    expect(text).toContain('etag-1');
    expect(text).toContain('不支持');
    expect(wrapper.find('[data-testid="metadata-copy-cacheControl"]').exists()).toBe(false);
    wrapper.unmount();
  });
});

describe('ObjectEditorWorkbench: Save As', () => {
  it('打开 Save As、非法路径提示、合法路径保存成功', async () => {
    window.confirm = () => false;
    const wrapper = await mountLoaded();
    await wrapper.find('[data-testid="workbench-saveas"]').trigger('click');

    const input = wrapper.find('[data-testid="save-as-key"]');
    expect(input.exists()).toBe(true);
    await input.setValue('bad//key');
    expect(wrapper.find('[data-testid="save-as-invalid"]').exists()).toBe(true);

    await input.setValue('backup/app-copy.json');
    saveObjectAsQueue.push({ existed: false });
    await wrapper.find('[data-testid="save-as-confirm"]').trigger('click');
    await flushPromises();

    const call = ossCalls.find((c) => c[0] === 'saveObjectAs');
    expect(call[3]).toBe('backup/app-copy.json');
    expect(call[5]).toMatchObject({ overwrite: false, contentType: 'application/json' });
    // Save As 不改变当前对象编辑状态
    expect(wrapper.find('[data-testid="dirty-state-no"]').exists()).toBe(true);
    wrapper.unmount();
  });
});

describe('CodeModal → 工作台入口', () => {
  it('预览弹窗提供开发者工作台按钮：压栈 object-editor 并关闭预览', async () => {
    const pinia = getActivePinia() || createPinia();
    const ui = useUiStore(pinia);
    const wrapper = mount(CodeModal, {
      props: {
        objectInfo: OBJECT_INFO,
        bucketInfo: BUCKET_INFO,
        fileType: { type: 'code', ext: ['json'] },
      },
      global: { plugins: [pinia, createRendererI18n()] },
    });
    await flushPromises();

    const button = wrapper.find('[data-testid="code-open-workbench"]');
    expect(button.exists()).toBe(true);
    await button.trigger('click');
    await flushPromises();

    expect(ui.isOpen('object-editor')).toBe(true);
    expect(wrapper.emitted('close')).toBeTruthy();
    wrapper.unmount();
    ui.closeAll(null);
  });
});