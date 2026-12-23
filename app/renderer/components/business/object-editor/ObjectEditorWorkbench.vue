<template>
  <BaseModal
    :visible="true"
    :title="workbenchTitle"
    :mask-closable="false"
    :esc-closable="false"
    class="workbench-modal"
    @close="onRequestClose"
  >
    <div class="workbench" data-testid="object-editor-workbench">
      <!-- 顶部信息条 -->
      <div class="info-bar" data-testid="workbench-info">
        <span class="info-path break">oss://{{ editor.bucket.value }}/{{ editor.objectKey.value }}</span>
        <span class="info-item">{{ t('objectEditor.header.type') }}: {{ modeLabel }}</span>
        <span class="info-item" :class="{ 'not-utf8': !editor.utf8Valid.value }">
          {{ t('objectEditor.header.encoding') }}: {{ editor.utf8Valid.value ? 'UTF-8' : t('objectEditor.header.notUtf8') }}
        </span>
        <span class="info-item">{{ sizeText }}</span>
        <span v-if="baseMeta && baseMeta.lastModified" class="info-item">{{ formatTime(baseMeta.lastModified) }}</span>
        <span v-if="sizeWarn.level === 'warn'" class="warn-item" data-testid="workbench-large-warn">
          {{ t('objectEditor.header.largeFile') }}
        </span>
        <span v-if="!editor.utf8Valid.value" class="danger-item" data-testid="workbench-utf8-warn">
          {{ t('objectEditor.header.notUtf8Hint') }}
        </span>
      </div>

      <!-- 工具栏 -->
      <div class="toolbar" data-testid="workbench-toolbar">
        <template v-if="editor.editable.value">
          <div class="dropdown">
            <button
              type="button"
              class="st-btn"
              data-testid="tool-format"
              :disabled="!primaryFormat"
              @click="runPrimaryFormat"
            >
              {{ t('objectEditor.toolbar.format') }}
            </button>
          </div>
          <button
            v-if="primaryFormat"
            type="button"
            class="st-btn"
            data-testid="tool-minify"
            @click="runTool(minifyKind)"
          >
            {{ t('objectEditor.toolbar.minify') }}
          </button>
          <div class="dropdown">
            <button type="button" class="st-btn" data-testid="tool-escape" @click="escapeMenuOpen = !escapeMenuOpen">
              {{ t('objectEditor.toolbar.escape') }} ▾
            </button>
            <ul v-if="escapeMenuOpen" class="dropdown-menu" data-testid="escape-menu">
              <li v-for="item in escapeItems" :key="item.kind">
                <button type="button" class="menu-item" :data-testid="'tool-' + item.kind" @click="runEscape(item.kind)">
                  {{ t(item.i18n) }}
                </button>
              </li>
            </ul>
          </div>
          <button type="button" class="st-btn" data-testid="tool-undo" @click="runUndo">
            {{ t('objectEditor.toolbar.undo') }}
          </button>
          <button type="button" class="st-btn" data-testid="tool-redo" @click="runRedo">
            {{ t('objectEditor.toolbar.redo') }}
          </button>
          <button type="button" class="st-btn" data-testid="tool-search" @click="openSearch">
            {{ t('objectEditor.toolbar.search') }}
          </button>
          <button
            type="button"
            class="st-btn"
            :class="{ active: lineWrapping }"
            data-testid="tool-wrap"
            @click="lineWrapping = !lineWrapping"
          >
            {{ t('objectEditor.toolbar.wrap') }}
          </button>
        </template>
        <span class="spacer" />
        <button
          type="button"
          class="st-btn"
          data-testid="workbench-saveas"
          :disabled="statusBusy"
          @click="openSaveAs"
        >
          {{ t('objectEditor.toolbar.saveAs') }}
        </button>
        <button
          type="button"
          class="st-btn st-btn-primary"
          data-testid="workbench-save"
          :disabled="statusBusy || !editor.utf8Valid.value"
          @click="requestSave"
        >
          {{ statusBusy ? t('objectEditor.toolbar.saving') : t('objectEditor.toolbar.save') }}
        </button>
      </div>

      <!-- Tab 切换 -->
      <div class="tabs" data-testid="workbench-tabs">
        <button
          type="button"
          class="tab"
          :class="{ active: activeTab === 'edit' }"
          data-testid="tab-edit"
          @click="activeTab = 'edit'"
        >
          {{ t('objectEditor.tabs.edit') }}
        </button>
        <button
          type="button"
          class="tab"
          :class="{ active: activeTab === 'diff' }"
          data-testid="tab-diff"
          @click="activeTab = 'diff'"
        >
          {{ t('objectEditor.tabs.diff') }}
        </button>
        <button
          type="button"
          class="tab"
          :class="{ active: activeTab === 'metadata' }"
          data-testid="tab-metadata"
          @click="openMetadata"
        >
          {{ t('objectEditor.tabs.metadata') }}
        </button>
      </div>

      <!-- 内容区 -->
      <div class="content-area">
        <div v-if="editor.status.value === 'loading'" class="loading">{{ t('loading') }}</div>
        <div v-else-if="editor.status.value === 'load_failed'" class="load-error" data-testid="workbench-load-error">
          <div>{{ t('objectEditor.status.loadFailed') }}</div>
          <code class="break">{{ editor.loadError.value }}</code>
          <button type="button" class="st-btn" data-testid="workbench-reload" @click="editor.load()">
            {{ t('objectEditor.errorOverlay.retry') }}
          </button>
        </div>
        <template v-else>
          <div v-show="activeTab === 'edit'" class="editor-host">
            <CodeEditor
              ref="codeEditorRef"
              v-model="editor.content.value"
              :readonly="!editor.editable.value"
              :language="editor.language.value"
              :line-wrapping="lineWrapping"
              class="editor-fill"
              @ready="onEditorReady"
            />
            <div v-if="syntaxError" class="syntax-error" data-testid="syntax-error">
              {{ t('objectEditor.validate.invalid') }} {{ syntaxError.message }}
              <template v-if="syntaxError.line">
                ({{ syntaxError.line }}:{{ syntaxError.col }})
              </template>
            </div>
          </div>
          <div v-show="activeTab === 'diff'" class="diff-host">
            <div class="diff-status" :data-testid="'diff-status-' + diffState">
              {{ t('objectEditor.diff.' + diffState) }}
            </div>
            <DiffEditor
              :original="diffOriginal"
              :model-value="editor.content.value"
              :readonly="true"
              :language="editor.language.value"
              class="diff-fill"
            />
          </div>
          <ObjectMetadataPanel
            v-show="activeTab === 'metadata'"
            :metadata="editor.metadata.value"
            :acl="editor.acl.value"
            :acl-error="editor.aclError.value"
            :error="editor.metadataError.value"
            :loading="editor.metadataLoading.value"
            :bucket="editor.bucket.value"
            :region="editor.region.value"
            :object-key="editor.objectKey.value"
            @refresh="editor.loadMetadata()"
            @copied="toast.push(t('objectEditor.meta.copied'), 'success', 2000)"
          />
        </template>

        <!-- 内嵌覆盖层 -->
        <ObjectSaveDialog
          v-if="activeOverlay === 'saveConfirm'"
          :bucket="editor.bucket.value"
          :key-value="editor.objectKey.value"
          :size-text="sizeText"
          @cancel="activeOverlay = null"
          @confirm="confirmSave"
        />
        <ObjectConflictDialog
          v-else-if="activeOverlay === 'conflict'"
          :snapshot-last-modified="conflictTimeText"
          @cancel="resolveConflictKeepLocal"
          @view-diff="viewConflictDiff"
          @save-as="openSaveAs"
          @reload="confirmReload"
        />
        <ObjectSaveAsDialog
          v-else-if="activeOverlay === 'saveAs'"
          :default-key="saveAsDefaultKey"
          :error-message="saveAsError"
          @cancel="closeSaveAs"
          @confirm="onSaveAs"
        />
        <ObjectOverlayDialog
          v-else-if="activeOverlay === 'validate'"
          :title="t('objectEditor.validate.title')"
          @cancel="activeOverlay = null"
        >
          <div data-testid="validate-overlay">
            <p class="error-line">{{ t('objectEditor.validate.invalid') }}</p>
            <code class="break">{{ validateErrorText }}</code>
            <p class="question">{{ t('objectEditor.validate.question') }}</p>
          </div>
          <template #footer>
            <button type="button" class="st-btn" data-testid="validate-back" @click="activeOverlay = null">
              {{ t('objectEditor.validate.back') }}
            </button>
            <button type="button" class="st-btn st-btn-primary" data-testid="validate-force" @click="proceedSaveConfirm">
              {{ t('objectEditor.validate.forceSave') }}
            </button>
          </template>
        </ObjectOverlayDialog>
        <ObjectOverlayDialog
          v-else-if="activeOverlay === 'saveError'"
          :title="t('objectEditor.errorOverlay.title')"
          @cancel="activeOverlay = null"
        >
          <div data-testid="save-error-overlay">
            <p class="error-line">{{ editor.saveError.value && editor.saveError.value.message }}</p>
            <p v-if="editor.saveError.value && editor.saveError.value.requestId" class="muted">
              requestId: {{ editor.saveError.value.requestId }}
            </p>
            <p class="muted">{{ t('objectEditor.errorOverlay.kept') }}</p>
          </div>
          <template #footer>
            <button type="button" class="st-btn" data-testid="save-error-copy" @click="copyErrorDetail">
              {{ t('objectEditor.errorOverlay.copy') }}
            </button>
            <button
              v-if="editor.saveError.value && editor.saveError.value.retryable"
              type="button"
              class="st-btn st-btn-primary"
              data-testid="save-error-retry"
              @click="retrySave"
            >
              {{ t('objectEditor.errorOverlay.retry') }}
            </button>
            <button type="button" class="st-btn" data-testid="save-error-back" @click="activeOverlay = null">
              {{ t('objectEditor.errorOverlay.back') }}
            </button>
          </template>
        </ObjectOverlayDialog>
        <ObjectOverlayDialog
          v-else-if="activeOverlay === 'closeConfirm'"
          :title="t('objectEditor.closeConfirm.title')"
          @cancel="activeOverlay = null"
        >
          <div data-testid="close-confirm">
            <p>{{ t('objectEditor.closeConfirm.message') }}</p>
          </div>
          <template #footer>
            <button type="button" class="st-btn" data-testid="close-keep" @click="activeOverlay = null">
              {{ t('objectEditor.closeConfirm.keepEditing') }}
            </button>
            <button type="button" class="st-btn st-btn-danger" data-testid="close-discard" @click="discardAndClose">
              {{ t('objectEditor.closeConfirm.discard') }}
            </button>
          </template>
        </ObjectOverlayDialog>
      </div>

      <!-- 状态栏 -->
      <div class="status-bar" data-testid="workbench-status">
        <span>{{ editor.lineCount.value }} {{ t('objectEditor.status.lines') }}</span>
        <span :class="'syntax-' + syntaxState">{{ t('objectEditor.status.syntax') }}: {{ t('objectEditor.syntax.' + syntaxState) }}</span>
        <span :data-testid="'dirty-state-' + (editor.dirty.value ? 'yes' : 'no')">
          {{ editor.dirty.value ? t('objectEditor.status.dirty') : t('objectEditor.status.clean') }}
        </span>
        <span>{{ editor.charCount.value }} {{ t('objectEditor.status.chars') }}</span>
        <span class="spacer" />
        <span :data-testid="'editor-status-' + editor.status.value">{{ statusLabel }}</span>
      </div>
    </div>
  </BaseModal>
</template>

<script setup>
import { computed, onUnmounted, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { undo, redo } from '@codemirror/commands';
import { openSearchPanel } from '@codemirror/search';
import BaseModal from '../../base/BaseModal.vue';
import CodeEditor from '../../base/CodeEditor.vue';
import DiffEditor from '../../base/DiffEditor.vue';
import ObjectMetadataPanel from './ObjectMetadataPanel.vue';
import ObjectSaveDialog from './ObjectSaveDialog.vue';
import ObjectConflictDialog from './ObjectConflictDialog.vue';
import ObjectSaveAsDialog from './ObjectSaveAsDialog.vue';
import ObjectOverlayDialog from './ObjectOverlayDialog.vue';
import { useObjectEditor } from '../../../composables/useObjectEditor.js';
import { sizeFormat } from '../../../services/file-size.js';
import { primaryFormatAction } from '../../../services/object-editor.js';
import { useToastStore } from '../../../stores/toast.js';

// 云端对象开发者工具工作台（需求 3.2 / 5 / 6 / 7 / 11）：
// 逻辑全部在 useObjectEditor composable；本组件只做编排与展示。
// 覆盖层一律内嵌（ui.stack MAX_DEPTH=2 限制），不压全局弹窗栈。
const props = defineProps({
  objectInfo: { type: Object, required: true },
  bucketInfo: { type: Object, required: true },
  fileType: { type: Object, default: () => ({}) },
});
const emit = defineEmits(['close']);
const { t } = useI18n();
const toast = useToastStore();

const editor = useObjectEditor(props.objectInfo, props.bucketInfo);

// 模板直接引用的 composable 状态
const baseMeta = editor.baseMeta;
const sizeWarn = editor.sizeWarn;

const activeTab = ref('edit');
const lineWrapping = ref(false);
const escapeMenuOpen = ref(false);
const activeOverlay = ref(null);
const saveAsError = ref('');
const validateErrorText = ref('');
const codeEditorRef = ref(null);
let editorView = null;

editor.load();

// ---------- 派生 ----------
const workbenchTitle = computed(
  () => 'oss://' + editor.bucket.value + '/' + editor.objectKey.value
);
const modeLabel = computed(() => editor.mode.value.toUpperCase());
const sizeText = computed(() => sizeFormat(editor.size.value));
const statusBusy = computed(
  () => ['saving'].indexOf(editor.status.value) !== -1 || !editor.editable.value
);
const statusLabel = computed(() => {
  const map = {
    loading: 'objectEditor.status.loading',
    ready: 'objectEditor.status.ready',
    dirty: 'objectEditor.status.dirty',
    saving: 'objectEditor.status.saving',
    saved: 'objectEditor.status.saved',
    save_failed: 'objectEditor.status.saveFailed',
    conflict: 'objectEditor.status.conflict',
    load_failed: 'objectEditor.status.loadFailed',
    closed: 'objectEditor.status.ready',
  };
  return t(map[editor.status.value] || 'objectEditor.status.ready');
});
const primaryFormat = computed(() => primaryFormatAction(editor.mode.value));
const minifyKind = computed(() => {
  switch (editor.mode.value) {
    case 'json':
    case 'json5':
      return 'json-minify';
    case 'xml':
      return 'xml-minify';
    default:
      return 'json-minify';
  }
});
const escapeItems = [
  { kind: 'json-escape', i18n: 'objectEditor.escapeGroup.jsonEscape' },
  { kind: 'json-unescape', i18n: 'objectEditor.escapeGroup.jsonUnescape' },
  { kind: 'xml-escape', i18n: 'objectEditor.escapeGroup.xmlEscape' },
  { kind: 'xml-unescape', i18n: 'objectEditor.escapeGroup.xmlUnescape' },
  { kind: 'html-escape', i18n: 'objectEditor.escapeGroup.htmlEscape' },
  { kind: 'html-unescape', i18n: 'objectEditor.escapeGroup.htmlUnescape' },
  { kind: 'url-encode', i18n: 'objectEditor.escapeGroup.urlEncode' },
  { kind: 'url-decode', i18n: 'objectEditor.escapeGroup.urlDecode' },
  { kind: 'base64-encode', i18n: 'objectEditor.escapeGroup.base64Encode' },
  { kind: 'base64-decode', i18n: 'objectEditor.escapeGroup.base64Decode' },
  { kind: 'unicode-escape', i18n: 'objectEditor.escapeGroup.unicodeEscape' },
  { kind: 'unicode-unescape', i18n: 'objectEditor.escapeGroup.unicodeUnescape' },
];

// Diff 基准：冲突且有云端快照时展示「云端最新 vs 本地」，否则展示「基准 vs 当前」
const diffOriginal = computed(() => {
  if (
    editor.status.value === 'conflict' &&
    editor.cloudSnapshot.value &&
    editor.cloudSnapshot.value.content != null
  ) {
    return editor.cloudSnapshot.value.content;
  }
  return editor.baseContent.value;
});
const diffState = computed(() => {
  const s = editor.status.value;
  if (s === 'conflict') return 'conflict';
  if (s === 'saved') return 'saved';
  return editor.dirty.value ? 'dirty' : 'clean';
});
const conflictTimeText = computed(() => {
  const snapshot = editor.cloudSnapshot.value;
  if (!snapshot || !snapshot.lastModified) return '';
  return snapshot.lastModified;
});
const saveAsDefaultKey = computed(() => {
  const key = String(editor.objectKey.value);
  const dot = key.lastIndexOf('.');
  const slash = key.lastIndexOf('/');
  if (dot > slash + 1) {
    return key.slice(0, dot) + '-copy' + key.slice(dot);
  }
  return key + '-copy';
});

// ---------- 语法状态（防抖校验，避免大文档逐键解析） ----------
const syntaxState = ref('unknown'); // ok | error | unknown
const syntaxError = ref(null);
let validateTimer = null;

watch(
  () => editor.content.value,
  (next) => {
    if (validateTimer) clearTimeout(validateTimer);
    if (['json', 'json5', 'xml', 'yaml'].indexOf(editor.mode.value) === -1) {
      syntaxState.value = 'unknown';
      syntaxError.value = null;
      return;
    }
    validateTimer = setTimeout(() => {
      const kind =
        editor.mode.value === 'xml'
          ? 'xml-validate'
          : editor.mode.value === 'yaml'
            ? 'yaml-validate'
            : 'json-validate';
      const result = editor.executeTool(kind, next);
      if (result.ok) {
        syntaxState.value = 'ok';
        syntaxError.value = null;
      } else {
        syntaxState.value = 'error';
        syntaxError.value = result.error;
      }
    }, 500);
  },
  { immediate: true }
);

// ---------- 编辑器实例 ----------
function onEditorReady(view) {
  editorView = view;
}
function runUndo() {
  if (editorView) undo(editorView);
}
function runRedo() {
  if (editorView) redo(editorView);
}
function openSearch() {
  activeTab.value = 'edit';
  if (editorView) openSearchPanel(editorView);
}

// ---------- 工具执行 ----------
function showToolResult(result) {
  if (result.ok) {
    toast.push(t('objectEditor.format.applied'), 'success', 2000);
    return true;
  }
  const detail = result.error && result.error.line
    ? result.error.message + ' (' + result.error.line + ':' + result.error.col + ')'
    : (result.error && result.error.message) || 'format failed';
  toast.push(t('objectEditor.format.failed') + ': ' + detail, 'danger');
  return false;
}

function runPrimaryFormat() {
  if (!primaryFormat.value) return;
  const result = editor.applyTool(primaryFormat.value.kind, formatIndent.value);
  showToolResult(result);
}

function runTool(kind) {
  const result = editor.applyTool(kind, formatIndent.value);
  showToolResult(result);
}

// 转义：有选区时只作用于选中文本（经 view.dispatch 保留 undo），否则作用于全文
function runEscape(kind) {
  escapeMenuOpen.value = false;
  const view = editorView;
  const selection = view && view.state.selection.main;
  if (selection && !selection.empty) {
    const selected = view.state.doc.sliceString(selection.from, selection.to);
    const result = editor.executeTool(kind, selected);
    if (!result.ok || typeof result.value !== 'string') {
      showToolResult(result, kind);
      return;
    }
    view.dispatch({
      changes: { from: selection.from, to: selection.to, insert: result.value },
    });
    toast.push(t('objectEditor.format.applied'), 'success', 2000);
    return;
  }
  const result = editor.applyTool(kind);
  showToolResult(result, kind);
}

// 缩进设置（需求 4.1）：2 / 4 / Tab，跟随应用设置缺省 2
const formatIndent = ref(2);

// ---------- 保存流程（需求 7.1） ----------
function requestSave() {
  if (activeOverlay.value) return;
  if (editor.status.value === 'saving') return;
  if (!editor.dirty.value) {
    toast.push(t('objectEditor.toast.noChanges'), 'info', 2000);
    return;
  }
  if (!editor.utf8Valid.value) {
    toast.push(t('objectEditor.header.notUtf8Hint'), 'danger');
    return;
  }
  const validation = editor.validateContent();
  if (!validation.ok) {
    validateErrorText.value =
      validation.error.message +
      (validation.error.line ? ' (' + validation.error.line + ':' + validation.error.col + ')' : '');
    activeOverlay.value = 'validate';
    return;
  }
  activeOverlay.value = 'saveConfirm';
}

function proceedSaveConfirm() {
  validateErrorText.value = '';
  activeOverlay.value = 'saveConfirm';
}

async function confirmSave() {
  activeOverlay.value = null;
  const result = await editor.save();
  if (result.ok) {
    toast.push(t('objectEditor.toast.saved'), 'success', 2000);
    return;
  }
  if (result.skipped === 'invalid') {
    validateErrorText.value =
      result.error.message +
      (result.error.line ? ' (' + result.error.line + ':' + result.error.col + ')' : '');
    activeOverlay.value = 'validate';
    return;
  }
  if (result.skipped) return;
  if (result.error && result.error.kind === 'conflict') {
    activeOverlay.value = 'conflict';
    return;
  }
  if (result.error) {
    activeOverlay.value = 'saveError';
  }
}

async function retrySave() {
  activeOverlay.value = null;
  const result = await editor.save();
  if (result.ok) {
    toast.push(t('objectEditor.toast.saved'), 'success', 2000);
  } else if (result.error && result.error.kind === 'conflict') {
    activeOverlay.value = 'conflict';
  } else if (result.error) {
    activeOverlay.value = 'saveError';
  }
}

function copyErrorDetail() {
  const err = editor.saveError.value || {};
  const text = [
    err.code,
    err.message,
    err.requestId ? 'requestId: ' + err.requestId : '',
  ]
    .filter(Boolean)
    .join('\n');
  if (typeof window === 'undefined' || !window.ossBrowser || !window.ossBrowser.system) return;
  window.ossBrowser.system.clipboardWriteText(text);
  toast.push(t('objectEditor.meta.copied'), 'success', 2000);
}

// ---------- 冲突处理（需求 7.2） ----------
function resolveConflictKeepLocal() {
  editor.resolveConflictKeepLocal();
  activeOverlay.value = null;
}
async function confirmReload() {
  // 丢弃本地修改前必须确认（二次确认覆盖层）
  const ok = window.confirm
    ? window.confirm(t('objectEditor.conflict.reloadConfirm'))
    : true;
  if (!ok) return;
  const result = await editor.resolveConflictByReload();
  if (result.ok) {
    activeOverlay.value = null;
    toast.push(t('objectEditor.toast.reloaded'), 'info', 2000);
  }
}
function viewConflictDiff() {
  activeOverlay.value = null;
  activeTab.value = 'diff';
}

// ---------- Save As（需求 7.4） ----------
function openSaveAs() {
  saveAsError.value = '';
  activeOverlay.value = 'saveAs';
}
function closeSaveAs() {
  activeOverlay.value = null;
  saveAsError.value = '';
}
async function onSaveAs(key) {
  // 目标对象存在时需要覆盖确认（二次确认）
  const first = await editor.saveAs(key, false);
  if (first.ok) {
    finishSaveAs(key, first);
    return;
  }
  if (first.error && first.error.kind === 'conflict') {
    const overwrite = window.confirm
      ? window.confirm(t('objectEditor.saveAs.overwriteQuestion', { key }))
      : false;
    if (!overwrite) return;
    const second = await editor.saveAs(key, true);
    if (second.ok) {
      finishSaveAs(key, second);
    } else {
      saveAsError.value = (second.error && second.error.message) || 'save as failed';
    }
    return;
  }
  saveAsError.value = (first.error && first.error.message) || 'save as failed';
}
function finishSaveAs(key, result) {
  activeOverlay.value = null;
  saveAsError.value = '';
  const switchTo = window.confirm
    ? window.confirm(t('objectEditor.saveAs.switchQuestion', { key }))
    : false;
  if (switchTo) {
    editor.switchToObject(key, result.etag);
  }
  toast.push(t('objectEditor.toast.savedAs', { key }), 'success', 2000);
}

// ---------- 元数据 ----------
function openMetadata() {
  activeTab.value = 'metadata';
  if (!editor.metadata.value && !editor.metadataLoading.value) {
    editor.loadMetadata();
  }
}

// ---------- 关闭保护（需求 11：dirty → closed 必须确认） ----------
function onRequestClose() {
  if (editor.dirty.value && activeOverlay.value !== 'closeConfirm') {
    activeOverlay.value = 'closeConfirm';
    return;
  }
  emit('close');
}
function discardAndClose() {
  activeOverlay.value = null;
  emit('close');
}

// ---------- 快捷键（需求 3.2；不覆盖应用全局快捷键） ----------
function onKeydown(event) {
  const mod = event.ctrlKey || event.metaKey;
  if (!mod) return;
  const key = event.key.toLowerCase();
  if (key === 's' && !event.shiftKey) {
    event.preventDefault();
    requestSave();
  } else if (key === 'f' && event.shiftKey) {
    event.preventDefault();
    if (primaryFormat.value) runPrimaryFormat();
  } else if (key === 'm' && event.shiftKey) {
    event.preventDefault();
    activeTab.value = activeTab.value === 'diff' ? 'edit' : 'diff';
  } else if (key === 's' && event.shiftKey) {
    event.preventDefault();
    openSaveAs();
  }
}
document.addEventListener('keydown', onKeydown, true);
onUnmounted(() => {
  document.removeEventListener('keydown', onKeydown, true);
  if (validateTimer) clearTimeout(validateTimer);
});

function formatTime(value) {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return String(value);
  return date.toLocaleString();
}
</script>

<style scoped>
.workbench {
  display: flex;
  flex-direction: column;
  gap: 8px;
  min-width: 760px;
  max-width: 92vw;
}
.workbench :deep(.base-modal-body) {
  padding: 10px;
}
.info-bar {
  display: flex;
  align-items: center;
  gap: 14px;
  font-size: 12px;
  color: var(--vsc-fg-muted);
  flex-wrap: wrap;
}
.info-path {
  color: var(--vsc-success);
  max-width: 40%;
}
.info-item {
  white-space: nowrap;
}
.warn-item {
  color: var(--vsc-warning, #cca700);
}
.danger-item,
.not-utf8 {
  color: var(--vsc-danger);
}
.toolbar {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}
.toolbar .spacer,
.status-bar .spacer {
  flex: 1;
}
.st-btn {
  padding: 3px 10px;
  border: 1px solid var(--vsc-border);
  border-radius: 2px;
  background: var(--vsc-bg-elevated);
  color: var(--vsc-fg);
  cursor: pointer;
  font-size: 12px;
}
.st-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
.st-btn.active {
  border-color: var(--vsc-accent);
  color: var(--vsc-accent);
}
.st-btn-primary {
  background: var(--vsc-accent);
  border-color: var(--vsc-accent-hover);
  color: var(--vsc-on-accent);
}
.st-btn-danger {
  color: var(--vsc-danger);
  border-color: var(--vsc-danger);
}
.dropdown {
  position: relative;
  display: inline-block;
}
.dropdown-menu {
  position: absolute;
  top: 100%;
  left: 0;
  z-index: 30;
  margin: 2px 0 0;
  padding: 4px 0;
  list-style: none;
  background: var(--vsc-bg-elevated);
  border: 1px solid var(--vsc-border);
  border-radius: 2px;
  min-width: 160px;
  max-height: 320px;
  overflow: auto;
}
.menu-item {
  display: block;
  width: 100%;
  padding: 5px 12px;
  text-align: left;
  background: none;
  border: none;
  color: var(--vsc-fg);
  cursor: pointer;
  font-size: 12px;
  white-space: nowrap;
}
.menu-item:hover {
  background: var(--vsc-list-hover, rgba(128, 128, 128, 0.15));
}
.tabs {
  display: flex;
  gap: 2px;
  border-bottom: 1px solid var(--vsc-border-weak);
}
.tab {
  padding: 5px 14px;
  background: none;
  border: none;
  border-bottom: 2px solid transparent;
  color: var(--vsc-fg-muted);
  cursor: pointer;
  font-size: 12px;
}
.tab.active {
  color: var(--vsc-fg);
  border-bottom-color: var(--vsc-accent);
}
.content-area {
  position: relative;
  min-height: 320px;
}
.editor-host,
.diff-host {
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.editor-fill {
  max-height: 46vh;
  min-height: 320px;
}
.editor-fill :deep(.cm-editor) {
  min-height: 320px;
  max-height: 46vh;
}
.diff-fill {
  height: 46vh;
}
.diff-fill :deep(.cm-mergeView),
.diff-fill :deep(.cm-merge-view),
.diff-fill :deep(.cm-editor) {
  height: 44vh;
}
.diff-status {
  font-size: 12px;
  color: var(--vsc-fg-muted);
  padding: 2px 0;
}
.syntax-error {
  background: var(--vsc-danger-bg);
  color: var(--vsc-danger);
  padding: 4px 8px;
  border-radius: 2px;
  font-size: 12px;
}
.loading {
  padding: 40px;
  text-align: center;
  color: var(--vsc-fg-muted);
}
.load-error {
  padding: 20px;
  text-align: center;
  color: var(--vsc-danger);
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
}
.status-bar {
  display: flex;
  align-items: center;
  gap: 14px;
  font-size: 11px;
  color: var(--vsc-fg-muted);
  border-top: 1px solid var(--vsc-border-weak);
  padding-top: 6px;
}
.syntax-ok {
  color: var(--vsc-success);
}
.syntax-error-label,
[class*='syntax-error'] {
  color: var(--vsc-danger);
}
.error-line {
  margin: 0 0 8px;
  color: var(--vsc-danger);
}
.question {
  margin-top: 10px;
}
.muted {
  color: var(--vsc-fg-muted);
}
.break {
  word-break: break-all;
}
</style>