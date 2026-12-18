import { describe, it, expect, beforeEach, vi } from 'vitest';
import { createPinia, setActivePinia } from 'pinia';
import { useObjectEditor } from '@renderer/composables/useObjectEditor.js';

// 云端对象开发者工具核心逻辑（useObjectEditor）契约测试：
// 基准管理 / Dirty / 条件写保存 / 冲突 / 失败恢复 / Save As / 元数据。

const BUCKET_INFO = { region: 'cn-x', bucket: 'demo-bucket' };
const OBJECT_INFO = { name: 'app.json', path: 'config/app.json', size: 64, type: 'application/json' };

let ossCalls = [];
let getContentQueue = [];
let saveContentQueue = [];
let saveObjectAsQueue = [];

function installOssBridge() {
  ossCalls = [];
  getContentQueue = [];
  saveContentQueue = [];
  saveObjectAsQueue = [];
  const oss = {
    getContent: (auth, region, bucket, key) => {
      ossCalls.push(['getContent', region, bucket, key]);
      const next = getContentQueue.shift();
      if (next instanceof Error) {
        return Promise.resolve({ ok: false, code: 'OSS_ERROR', message: next.message });
      }
      return Promise.resolve({ ok: true, data: next || { content: '' } });
    },
    saveContent: (auth, region, bucket, key, content, isCodeSave, expectedEtag) => {
      ossCalls.push(['saveContent', region, bucket, key, content, expectedEtag]);
      const next = saveContentQueue.shift();
      if (next && next.reject) {
        return Promise.resolve({ ok: false, code: next.code, message: next.message });
      }
      return Promise.resolve({ ok: true, data: { etag: (next && next.etag) || '"etag-new"' } });
    },
    saveObjectAs: (auth, region, bucket, key, content, options) => {
      ossCalls.push(['saveObjectAs', region, bucket, key, content, options]);
      const next = saveObjectAsQueue.shift();
      if (next && next.reject) {
        return Promise.resolve({ ok: false, code: next.code, message: next.message });
      }
      return Promise.resolve({
        ok: true,
        data: { etag: '"etag-as"', existed: !!(next && next.existed) },
      });
    },
    getMeta: (auth, region, bucket, key) => {
      ossCalls.push(['getMeta', key]);
      return Promise.resolve({
        ok: true,
        data: { ETag: 'etag-1', ContentType: 'application/json', ContentLength: 64, Metadata: { owner: 'alice' } },
      });
    },
    getACL: (auth, region, bucket, key) => {
      ossCalls.push(['getACL', key]);
      return Promise.resolve({ ok: true, data: { acl: 'default' } });
    },
    listAllBuckets: () => Promise.resolve({ ok: true, data: [] }),
    listFiles: () => Promise.resolve({ ok: true, data: [], marker: null }),
  };
  window.ossBrowser = window.ossBrowser || {};
  window.ossBrowser.oss = oss;
  return oss;
}

function createEditor() {
  return useObjectEditor(OBJECT_INFO, BUCKET_INFO);
}

beforeEach(() => {
  setActivePinia(createPinia());
  installOssBridge();
});

describe('useObjectEditor: 加载与基准', () => {
  it('load 记录基准内容与 ETag，status ready', async () => {
    getContentQueue.push({ content: '{"a":1}', etag: '"etag-1"', lastModified: 'Wed, 16 Dec 2026 00:00:00 GMT', contentType: 'application/json', size: 8, utf8Valid: true });
    const editor = createEditor();
    const result = await editor.load();

    expect(result.ok).toBe(true);
    expect(editor.status.value).toBe('ready');
    expect(editor.baseContent.value).toBe('{"a":1}');
    expect(editor.content.value).toBe('{"a":1}');
    expect(editor.baseEtag.value).toBe('etag-1');
    expect(editor.dirty.value).toBe(false);
    expect(editor.mode.value).toBe('json');
    expect(ossCalls[0]).toEqual(['getContent', 'cn-x', 'demo-bucket', 'config/app.json']);
  });

  it('load 失败进入 load_failed 且不丢错误信息', async () => {
    getContentQueue.push(new Error('network down'));
    const editor = createEditor();
    const result = await editor.load();

    expect(result.ok).toBe(false);
    expect(editor.status.value).toBe('load_failed');
    expect(editor.loadError.value).toBe('network down');
  });

  it('编辑后 Dirty=true，恢复原文后 Dirty=false（内容比较为准）', async () => {
    getContentQueue.push({ content: 'abc', etag: 'e1' });
    const editor = createEditor();
    await editor.load();

    editor.content.value = 'abcd';
    expect(editor.dirty.value).toBe(true);

    // 模拟撤销：内容回到基准
    editor.content.value = 'abc';
    expect(editor.dirty.value).toBe(false);
  });

  it('非 UTF-8 内容：utf8Valid=false，editable=false', async () => {
    getContentQueue.push({ content: 'lossy', utf8Valid: false, etag: 'e1' });
    const editor = createEditor();
    await editor.load();

    expect(editor.utf8Valid.value).toBe(false);
    expect(editor.editable.value).toBe(false);
  });

  it('大文件策略：>5MB 不可编辑', async () => {
    getContentQueue.push({ content: 'x', size: 6 * 1024 * 1024, etag: 'e1' });
    const editor = createEditor();
    await editor.load();
    expect(editor.sizeWarn.value.editable).toBe(false);
    expect(editor.editable.value).toBe(false);
  });
});

describe('useObjectEditor: 安全保存', () => {
  it('保存成功：以基准 ETag 条件写，基准推进、Dirty 清除、状态 saved', async () => {
    getContentQueue.push({ content: 'old', etag: '"etag-base"' });
    saveContentQueue.push({ etag: '"etag-new"' });
    const editor = createEditor();
    await editor.load();
    editor.content.value = '{"b":2}';

    const result = await editor.save();

    expect(result.ok).toBe(true);
    expect(ossCalls[1]).toEqual(['saveContent', 'cn-x', 'demo-bucket', 'config/app.json', '{"b":2}', 'etag-base']);
    expect(editor.baseContent.value).toBe('{"b":2}');
    expect(editor.baseEtag.value).toBe('etag-new');
    expect(editor.dirty.value).toBe(false);
    expect(editor.status.value).toBe('saved');
  });

  it('无修改保存被跳过，保存中不允许重复提交', async () => {
    getContentQueue.push({ content: 'same', etag: 'e1' });
    const editor = createEditor();
    await editor.load();

    const skipped = await editor.save();
    expect(skipped.skipped).toBe('clean');

    editor.content.value = '{"b":2}';
    editor.setStatus('saving');
    const busy = await editor.save();
    expect(busy.skipped).toBe('busy');
    expect(editor.status.value).toBe('saving');
  });

  it('JSON 校验失败时保存被拦截并返回错误定位', async () => {
    getContentQueue.push({ content: '{"a":1}', etag: 'e1' });
    const editor = createEditor();
    await editor.load();
    editor.content.value = '{"a":';

    const result = await editor.save();
    expect(result.ok).toBe(false);
    expect(result.skipped).toBe('invalid');
    expect(result.error.line).toBeGreaterThan(0);
    expect(saveContentQueue.length).toBe(0);
  });

  it('保存冲突：状态 conflict、基准不动、Dirty 保持、拉取云端快照', async () => {
    getContentQueue.push({ content: 'local-base', etag: 'etag-1' });
    saveContentQueue.push({ reject: true, code: 'CONFLICT', message: 'object changed' });
    const editor = createEditor();
    await editor.load();
    editor.content.value = '{"b":2}';
    // 冲突时 loadCloudSnapshot 会再次拉取云端最新内容
    getContentQueue.push({ content: 'cloud-latest', etag: '"etag-9"', lastModified: 'Wed, 16 Dec 2026 01:00:00 GMT' });

    const result = await editor.save();

    expect(result.ok).toBe(false);
    expect(result.error.kind).toBe('conflict');
    expect(editor.status.value).toBe('conflict');
    expect(editor.baseContent.value).toBe('local-base');
    expect(editor.dirty.value).toBe(true);
    // 冲突后自动拉取云端快照（不触碰编辑器内容）
    await vi.waitFor(() => {
      expect(editor.cloudSnapshot.value).not.toBeNull();
    });
    expect(editor.cloudSnapshot.value.etag).toBe('etag-9');
    expect(editor.content.value).toBe('{"b":2}');
  });

  it('保存失败（网络）：状态 save_failed、基准不动、错误可重试', async () => {
    getContentQueue.push({ content: 'base', etag: 'e1' });
    saveContentQueue.push({ reject: true, code: 'NETWORK', message: 'timeout' });
    const editor = createEditor();
    await editor.load();
    editor.content.value = '{"b":2}';

    const result = await editor.save();
    expect(result.ok).toBe(false);
    expect(editor.status.value).toBe('save_failed');
    expect(editor.dirty.value).toBe(true);
    expect(editor.baseContent.value).toBe('base');
    expect(editor.saveError.value.retryable).toBe(true);

    // 重试成功
    saveContentQueue.push({ etag: '"etag-2"' });
    const retry = await editor.save();
    expect(retry.ok).toBe(true);
    expect(editor.status.value).toBe('saved');
    expect(editor.baseEtag.value).toBe('etag-2');
  });
});

describe('useObjectEditor: 冲突处理', () => {
  async function makeConflict() {
    getContentQueue.push({ content: 'base', etag: 'etag-1' });
    saveContentQueue.push({ reject: true, code: 'CONFLICT', message: 'changed' });
    const editor = createEditor();
    await editor.load();
    editor.content.value = '{"b":2}';
    getContentQueue.push({ content: 'cloud-latest', etag: '"etag-9"' });
    await editor.save();
    await vi.waitFor(() => expect(editor.cloudSnapshot.value).not.toBeNull());
    // 快照内容来自第二次 getContent
    return editor;
  }

  it('resolveConflictByReload：以云端最新为基准，本地内容被云端覆盖（用户明确确认后）', async () => {
    const editor = await makeConflict();

    const result = await editor.resolveConflictByReload();

    expect(result.ok).toBe(true);
    expect(editor.content.value).toBe('cloud-latest');
    expect(editor.baseContent.value).toBe('cloud-latest');
    expect(editor.baseEtag.value).toBe('etag-9');
    expect(editor.dirty.value).toBe(false);
    expect(editor.status.value).toBe('ready');
  });

  it('resolveConflictKeepLocal：保留本地内容，Dirty 状态不变', async () => {
    const editor = await makeConflict();
    editor.resolveConflictKeepLocal();
    expect(editor.content.value).toBe('{"b":2}');
    expect(editor.dirty.value).toBe(true);
    expect(editor.status.value).toBe('dirty');
  });
});

describe('useObjectEditor: Save As', () => {
  it('保存副本成功：不修改当前对象基准与 Dirty', async () => {
    getContentQueue.push({ content: 'mine', etag: 'e1' });
    saveObjectAsQueue.push({ existed: false });
    const editor = createEditor();
    await editor.load();
    editor.content.value = 'mine-edited';

    const result = await editor.saveAs('backup/app-copy.json', false);

    expect(result.ok).toBe(true);
    expect(result.existed).toBe(false);
    expect(ossCalls[1][3]).toBe('backup/app-copy.json');
    expect(ossCalls[1][5]).toMatchObject({ contentType: 'application/json', overwrite: false });
    expect(editor.dirty.value).toBe(true);
    expect(editor.baseContent.value).toBe('mine');
    expect(editor.objectKey.value).toBe('config/app.json');
  });

  it('目标存在且未允许覆盖：返回 CONFLICT 不写入', async () => {
    getContentQueue.push({ content: 'x', etag: 'e1' });
    saveObjectAsQueue.push({ reject: true, code: 'CONFLICT', message: 'target exists' });
    const editor = createEditor();
    await editor.load();

    const result = await editor.saveAs('exists.json', false);
    expect(result.ok).toBe(false);
    expect(result.error.kind).toBe('conflict');
  });

  it('非法路径被拒绝且不发起请求', async () => {
    const editor = createEditor();
    await editor.load();
    for (const key of ['../escape', '/abs', 'a//b', 'a\\b', '']) {
      const result = await editor.saveAs(key, false);
      expect(result.ok).toBe(false);
    }
    expect(ossCalls.some((c) => c[0] === 'saveObjectAs')).toBe(false);
  });

  it('switchToObject：切换工作对象，Dirty 清除、基准推进', async () => {
    getContentQueue.push({ content: 'x', etag: 'e1' });
    const editor = createEditor();
    await editor.load();
    editor.content.value = '{"b":2}';

    editor.switchToObject('backup/app-copy.json', 'etag-77');
    expect(editor.objectKey.value).toBe('backup/app-copy.json');
    expect(editor.baseContent.value).toBe('{"b":2}');
    expect(editor.baseEtag.value).toBe('etag-77');
    expect(editor.dirty.value).toBe(false);
    expect(editor.status.value).toBe('ready');
  });
});

describe('useObjectEditor: 元数据', () => {
  it('加载元数据与 ACL，独立于编辑器内容', async () => {
    getContentQueue.push({ content: 'x', etag: 'e1' });
    const editor = createEditor();
    await editor.load();

    const result = await editor.loadMetadata();
    expect(result.ok).toBe(true);
    expect(editor.metadata.value.ETag).toBe('etag-1');
    expect(editor.metadata.value.Metadata.owner).toBe('alice');
    expect(editor.acl.value).toBe('default');
    expect(editor.metadataError.value).toBe('');
  });
});

describe('useObjectEditor: 格式化工具', () => {
  it('applyTool json-format 成功后更新内容且 Dirty=true', async () => {
    getContentQueue.push({ content: '{"a":1}', etag: 'e1' });
    const editor = createEditor();
    await editor.load();

    const result = editor.applyTool('json-format', 2);
    expect(result.ok).toBe(true);
    expect(editor.content.value).toBe('{\n  "a": 1\n}\n');
    expect(editor.dirty.value).toBe(true);
  });

  it('applyTool 失败不修改内容', async () => {
    getContentQueue.push({ content: '{"a":1}', etag: 'e1' });
    const editor = createEditor();
    await editor.load();

    const result = editor.applyTool('json-format', 2);
    expect(result.ok).toBe(true);
    // 破坏内容后再次格式化失败
    editor.content.value = 'not json {';
    const bad = editor.applyTool('json-format', 2);
    expect(bad.ok).toBe(false);
    expect(editor.content.value).toBe('not json {');
  });

  it('executeTool 支持通用转义往返', () => {
    const enc = createEditor().executeTool('base64-encode', 'hello 世界');
    const dec = createEditor().executeTool('base64-decode', enc.value);
    expect(dec.value).toBe('hello 世界');
  });
});