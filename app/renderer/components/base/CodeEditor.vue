<template>
  <div ref="host" class="code-editor" :class="{ 'wrap-off': !lineWrapping }" data-testid="code-editor"></div>
</template>

<script setup>
import { onMounted, onUnmounted, ref, watch } from 'vue';
import { EditorView, keymap, lineNumbers, highlightActiveLine, highlightActiveLineGutter } from '@codemirror/view';
import { EditorState, StateEffect } from '@codemirror/state';
import { json } from '@codemirror/lang-json';
import { javascript } from '@codemirror/lang-javascript';
import { xml } from '@codemirror/lang-xml';
import { yaml } from '@codemirror/lang-yaml';
import { css } from '@codemirror/lang-css';
import { html } from '@codemirror/lang-html';
import { sql } from '@codemirror/lang-sql';
import { markdown } from '@codemirror/lang-markdown';
import { search, searchKeymap, openSearchPanel } from '@codemirror/search';
import { defaultKeymap, history, historyKeymap, indentWithTab } from '@codemirror/commands';
import { vscodeEditorTheme } from '../../services/editor-theme.js';

// CodeMirror 6 封装（等价 ui-codemirror + onLoad）：
// 统一 API 为 v-model / readonly / language / onReady（D-15 / R-V3-04）。
// 对象编辑工作台扩展：多语言高亮、搜索替换面板（Ctrl+F / Ctrl+H）、自动换行开关。
const props = defineProps({
  modelValue: { type: String, default: '' },
  readonly: { type: Boolean, default: false },
  language: { type: String, default: '' },
  lineWrapping: { type: Boolean, default: false },
});

const emit = defineEmits(['update:modelValue', 'ready']);

const host = ref(null);
let view = null;

function languageExtensions(name) {
  switch (name) {
    case 'json':
      return [json()];
    case 'javascript':
      return [javascript()];
    case 'xml':
      return [xml()];
    case 'yaml':
      return [yaml()];
    case 'css':
      return [css()];
    case 'html':
      return [html()];
    case 'sql':
      return [sql()];
    case 'markdown':
      return [markdown()];
    default:
      return [];
  }
}

function buildExtensions() {
  const exts = [
    keymap.of([
      ...defaultKeymap,
      ...historyKeymap,
      ...searchKeymap,
      { key: 'Mod-h', run: openSearchPanel },
      indentWithTab,
    ]),
    history(),
    search(),
    lineNumbers(),
    highlightActiveLine(),
    highlightActiveLineGutter(),

    vscodeEditorTheme,
    EditorView.updateListener.of((update) => {
      if (update.docChanged) {
        emit('update:modelValue', update.state.doc.toString());
      }
    }),
  ];
  exts.push(...languageExtensions(props.language));
  exts.push(EditorState.readOnly.of(props.readonly));
  exts.push(EditorView.editable.of(!props.readonly));
  if (props.lineWrapping) {
    exts.push(EditorView.lineWrapping);
  }
  return exts;
}

onMounted(() => {
  view = new EditorView({
    state: EditorState.create({
      doc: props.modelValue,
      extensions: buildExtensions(),
    }),
    parent: host.value,
  });
  emit('ready', view);
});

onUnmounted(() => {
  if (view) {
    view.destroy();
    view = null;
  }
});

watch(
  () => props.modelValue,
  (next) => {
    if (!view) {
      return;
    }
    const current = view.state.doc.toString();
    if (next === current) {
      return;
    }
    view.dispatch({
      changes: { from: 0, to: current.length, insert: next == null ? '' : next },
    });
  }
);

watch(
  () => props.readonly,
  () => {
    if (!view) {
      return;
    }
    view.dispatch({
      effects: [StateEffect.reconfigure.of(buildExtensions())],
    });
  }
);

watch(
  () => props.language,
  () => {
    if (!view) {
      return;
    }
    view.dispatch({
      effects: [StateEffect.reconfigure.of(buildExtensions())],
    });
  }
);

watch(
  () => props.lineWrapping,
  () => {
    if (!view) {
      return;
    }
    view.dispatch({
      effects: [StateEffect.reconfigure.of(buildExtensions())],
    });
  }
);

defineExpose({
  getView: () => view,
});
</script>

<style scoped>
.code-editor {
  max-height: 60vh;
  overflow: auto;
  border: 1px solid var(--vsc-border);
  border-radius: 2px;
  text-align: left;
}
.code-editor.wrap-off :deep(.cm-content) {
  white-space: pre;
}
.code-editor :deep(.cm-editor) {
  font-size: 12px;
}
.code-editor :deep(.cm-editor.cm-focused) {
  outline: none;
}
</style>