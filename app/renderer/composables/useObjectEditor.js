// 云端对象开发者工具：工作台逻辑层（加载/基准/Dirty/保存/冲突/Save As/元数据）。
// 设计约束（需求第二、七、十一章）：
//  - 基准（baseContent/baseEtag）= 最后一次确认的云端内容，与编辑器内容、保存状态严格分离；
//  - Dirty 只以「当前内容 vs 基准内容」比较为准，不依赖按钮点击或 undo 栈；
//  - 保存失败/冲突绝不更新基准、绝不清除 Dirty；
//  - 条件写：渲染层记录打开时的云端 ETag，保存时作为 expectedEtag 交由 Rust 侧 If-Match 原子校验。
import { computed, ref } from 'vue';
import { ossClient } from '../services/oss-client.js';
import {
  classifySaveError,
  cmLanguageOf,
  contentTypeForKey,
  editorModeOf,
  isDirty,
  sizePolicy,
  validateObjectKey,
  canTransitionStatus,
} from '../services/object-editor.js';
import * as formatters from '../services/object-formatters.js';
import { useFilesStore } from '../stores/files.js';

function stripQuotes(etag) {
  return String(etag || '').replace(/"/g, '');
}

export function useObjectEditor(objectInfo, bucketInfo) {
  const region = computed(() => (bucketInfo && bucketInfo.region) || '');
  const bucket = computed(() => (bucketInfo && bucketInfo.bucket) || '');
  const objectKey = ref(String((objectInfo && objectInfo.path) || ''));
  const objectName = computed(() => String(objectKey.value).split('/').pop() || objectKey.value);

  // ---------- 状态 ----------
  const status = ref('loading'); // loading|ready|load_failed|dirty|saving|saved|save_failed|conflict
  const content = ref('');
  const baseContent = ref('');
  const baseEtag = ref('');
  const baseMeta = ref(null); // {etag,lastModified,contentType,size,utf8Valid}
  const cloudSnapshot = ref(null); // 冲突时拉取的云端最新内容 {content,etag,...}
  const loadError = ref('');
  const saveError = ref(null);
  const metadata = ref(null);
  const metadataError = ref('');
  const metadataLoading = ref(false);
  const acl = ref('');
  const aclError = ref('');

  function setStatus(next) {
    if (!canTransitionStatus(status.value, next)) {
      return false;
    }
    status.value = next;
    return true;
  }

  // ---------- 派生 ----------
  const mode = computed(() =>
    editorModeOf(objectName.value, (baseMeta.value && baseMeta.value.contentType) || (objectInfo && objectInfo.type)));
  const language = computed(() => cmLanguageOf(mode.value));
  const size = computed(() => {
    if (baseMeta.value && baseMeta.value.size != null) return Number(baseMeta.value.size);
    return Number((objectInfo && objectInfo.size) || content.value.length);
  });
  const sizeWarn = computed(() => sizePolicy(size.value));
  const utf8Valid = computed(() => !baseMeta.value || baseMeta.value.utf8Valid !== false);
  const editable = computed(
    () =>
      sizeWarn.value.editable &&
      utf8Valid.value &&
      ['loading', 'ready', 'dirty', 'saved', 'save_failed'].indexOf(status.value) !== -1
  );
  const dirty = computed(() => isDirty(content.value, baseContent.value));
  const charCount = computed(() => content.value.length);
  const lineCount = computed(() =>
    content.value === '' ? 1 : String(content.value).split('\n').length);

  // ---------- 加载 ----------
  async function load() {
    status.value = 'loading';
    loadError.value = '';
    try {
      const data = await ossClient.getContent(region.value, bucket.value, objectKey.value);
      const body = data || {};
      const text = typeof body === 'string' ? body : String(body.content ?? '');
      baseContent.value = text;
      content.value = text;
      baseEtag.value = stripQuotes(body.etag || '');
      baseMeta.value = {
        etag: baseEtag.value,
        lastModified: body.lastModified || '',
        contentType: body.contentType || '',
        size: body.size != null ? Number(body.size) : null,
        utf8Valid: body.utf8Valid !== false,
      };
      setStatus('ready');
      return { ok: true };
    } catch (err) {
      loadError.value = (err && err.message) || String(err || 'load failed');
      setStatus('load_failed');
      return { ok: false, error: err };
    }
  }

  // 冲突时单独拉取云端最新内容（不触碰编辑器与基准）
  async function loadCloudSnapshot() {
    try {
      const data = await ossClient.getContent(region.value, bucket.value, objectKey.value);
      const body = data || {};
      const text = typeof body === 'string' ? body : String(body.content ?? '');
      cloudSnapshot.value = {
        content: text,
        etag: stripQuotes(body.etag || ''),
        lastModified: body.lastModified || '',
      };
      return cloudSnapshot.value;
    } catch (err) {
      cloudSnapshot.value = null;
      return null;
    }
  }

  // ---------- 格式化 / 转义工具 ----------
  // 返回 {ok, value?, warnings?, error?}；失败时绝不修改编辑器内容。
  function executeTool(kind, text, indent = 2) {
    switch (kind) {
      case 'json-format':
        return formatters.jsonFormat(text, indent);
      case 'json-minify':
        return formatters.jsonMinify(text);
      case 'json-validate':
        return formatters.jsonValidate(text);
      case 'xml-format':
        return formatters.xmlFormat(text, indent);
      case 'xml-minify':
        return formatters.xmlMinify(text);
      case 'xml-validate':
        return formatters.xmlValidate(text);
      case 'yaml-format':
        return formatters.yamlFormat(text, indent);
      case 'yaml-validate':
        return formatters.yamlValidate(text);
      case 'yaml-to-json':
        return formatters.yamlToJson(text);
      case 'json-to-yaml':
        return formatters.jsonToYaml(text, indent);
      case 'json-escape':
        return formatters.jsonEscape(text);
      case 'json-unescape':
        return formatters.jsonUnescape(text);
      case 'xml-escape':
        return formatters.xmlEscape(text);
      case 'xml-unescape':
        return formatters.xmlUnescape(text);
      case 'html-escape':
        return formatters.htmlEscape(text);
      case 'html-unescape':
        return formatters.htmlUnescape(text);
      case 'url-encode':
        return formatters.urlEncode(text);
      case 'url-decode':
        return formatters.urlDecode(text);
      case 'base64-encode':
        return formatters.base64Encode(text);
      case 'base64-decode':
        return formatters.base64Decode(text);
      case 'unicode-escape':
        return formatters.unicodeEscape(text);
      case 'unicode-unescape':
        return formatters.unicodeUnescape(text);
      default:
        return { ok: false, error: { message: 'unknown tool: ' + kind, code: 'INVALID_ARG' } };
    }
  }

  // 对编辑器全文执行工具（选区替换由组件层经 view.dispatch 完成）
  function applyTool(kind, indent) {
    const result = executeTool(kind, content.value, indent);
    if (result.ok && typeof result.value === 'string') {
      content.value = result.value;
    }
    return result;
  }

  // ---------- 校验 ----------
  function validateContent() {
    let kind = null;
    if (mode.value === 'json' || mode.value === 'json5') {
      kind = 'json-validate';
    } else if (mode.value === 'xml') {
      kind = 'xml-validate';
    } else if (mode.value === 'yaml') {
      kind = 'yaml-validate';
    }
    if (!kind) {
      return { ok: true, skipped: true };
    }
    return executeTool(kind, content.value);
  }

  // ---------- 保存 ----------
  // opts: { skipDirtyCheck?:boolean }
  async function save(opts = {}) {
    if (status.value === 'saving') {
      return { ok: false, skipped: 'busy' };
    }
    if (!opts.skipDirtyCheck && !dirty.value) {
      return { ok: false, skipped: 'clean' };
    }
    const validation = validateContent();
    if (!validation.ok) {
      return { ok: false, skipped: 'invalid', error: validation.error };
    }
    if (!setStatus('saving')) {
      return { ok: false, skipped: 'busy' };
    }
    try {
      const data = await ossClient.saveContent(
        region.value,
        bucket.value,
        objectKey.value,
        content.value,
        true,
        baseEtag.value
      );
      // 保存成功：基准推进为当前内容与新 ETag（数据与 UI 状态同步推进）
      baseContent.value = content.value;
      baseEtag.value = stripQuotes((data && data.etag) || baseEtag.value);
      if (baseMeta.value) {
        baseMeta.value = { ...baseMeta.value, etag: baseEtag.value, size: content.value.length };
      }
      saveError.value = null;
      cloudSnapshot.value = null;
      setStatus('saved');
      refreshFileList();
      return { ok: true };
    } catch (err) {
      const cls = classifySaveError(err);
      saveError.value = {
        kind: cls.kind,
        retryable: cls.retryable !== false,
        code: (err && err.code) || '',
        message: (err && err.message) || String(err || 'save failed'),
        requestId: (err && err.requestId) || '',
      };
      if (cls.kind === 'conflict') {
        setStatus('conflict');
        loadCloudSnapshot();
      } else {
        setStatus('save_failed');
      }
      return { ok: false, error: saveError.value };
    }
  }

  // 冲突处理：放弃本地、以云端最新为准（仅在用户明确确认后调用）
  async function resolveConflictByReload() {
    const snapshot = cloudSnapshot.value || (await loadCloudSnapshot());
    if (!snapshot) {
      return { ok: false };
    }
    baseContent.value = snapshot.content;
    content.value = snapshot.content;
    baseEtag.value = snapshot.etag;
    if (baseMeta.value) {
      baseMeta.value = { ...baseMeta.value, etag: snapshot.etag };
    }
    cloudSnapshot.value = null;
    saveError.value = null;
    setStatus('ready');
    return { ok: true };
  }

  // 冲突处理：保留本地，回到编辑态（Dirty 保持）
  function resolveConflictKeepLocal() {
    cloudSnapshot.value = null;
    saveError.value = null;
    if (!setStatus('dirty')) {
      status.value = 'dirty';
    }
    return { ok: true };
  }

  // ---------- Save As ----------
  async function saveAs(key, overwrite) {
    const validation = validateObjectKey(key);
    if (!validation.ok) {
      return { ok: false, error: { message: validation.message, code: 'INVALID_ARG' } };
    }
    if (status.value === 'saving') {
      return { ok: false, skipped: 'busy' };
    }
    try {
      const data = await ossClient.saveObjectAs(
        region.value,
        bucket.value,
        validation.value,
        content.value,
        { contentType: contentTypeForKey(validation.value), overwrite: !!overwrite }
      );
      return {
        ok: true,
        key: validation.value,
        existed: !!(data && data.existed),
        etag: stripQuotes((data && data.etag) || ''),
      };
    } catch (err) {
      const cls = classifySaveError(err);
      return {
        ok: false,
        error: {
          kind: cls.kind,
          code: (err && err.code) || '',
          message: (err && err.message) || String(err || 'save as failed'),
          requestId: (err && err.requestId) || '',
        },
      };
    }
  }

  // Save As 后切换工作对象（用户明确选择时才调用）
  function switchToObject(key, etag) {
    objectKey.value = String(key || objectKey.value);
    baseContent.value = content.value;
    baseEtag.value = String(etag || '');
    if (baseMeta.value) {
      baseMeta.value = { ...baseMeta.value, etag: baseEtag.value };
    }
    saveError.value = null;
    cloudSnapshot.value = null;
    status.value = 'ready';
    return true;
  }

  // ---------- 元数据 ----------
  async function loadMetadata() {
    metadataLoading.value = true;
    metadataError.value = '';
    aclError.value = '';
    try {
      const data = await ossClient.getMeta(region.value, bucket.value, objectKey.value);
      metadata.value = data || null;
    } catch (err) {
      metadata.value = null;
      metadataError.value = (err && err.message) || String(err || 'metadata load failed');
    }
    try {
      const value = await ossClient.getACL(region.value, bucket.value, objectKey.value);
      acl.value = String((value && value.acl) || value || '');
    } catch (err) {
      acl.value = '';
      aclError.value = (err && err.message) || String(err || 'ACL load failed');
    }
    metadataLoading.value = false;
    return { ok: !metadataError.value };
  }

  // ---------- 文件列表刷新 ----------
  function refreshFileList() {
    try {
      const store = useFilesStore();
      if (store.bucket === bucket.value) {
        store.loadObjects(true);
      }
    } catch (err) {
      /* 文件列表刷新失败不影响保存结果 */
    }
  }

  return {
    // 状态
    status,
    content,
    baseContent,
    baseEtag,
    baseMeta,
    cloudSnapshot,
    loadError,
    saveError,
    metadata,
    metadataError,
    metadataLoading,
    acl,
    aclError,
    objectKey,
    objectName,
    region,
    bucket,
    // 派生
    mode,
    language,
    size,
    sizeWarn,
    utf8Valid,
    editable,
    dirty,
    charCount,
    lineCount,
    // 方法
    setStatus,
    load,
    loadCloudSnapshot,
    applyTool,
    executeTool,
    validateContent,
    save,
    resolveConflictByReload,
    resolveConflictKeepLocal,
    saveAs,
    switchToObject,
    loadMetadata,
  };
}

export default useObjectEditor;