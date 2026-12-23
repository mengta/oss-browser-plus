<template>
  <ObjectOverlayDialog :title="t('objectEditor.saveAs.title')" @cancel="$emit('cancel')">
    <div class="save-as" data-testid="object-save-as">
      <label class="row">
        <span class="label">{{ t('objectEditor.saveAs.keyLabel') }}</span>
        <input
          v-model="keyInput"
          type="text"
          class="st-input"
          data-testid="save-as-key"
          :placeholder="t('objectEditor.saveAs.keyPlaceholder')"
          @keydown.enter="onConfirm"
        />
      </label>
      <p v-if="validationMessage" class="error-line" data-testid="save-as-invalid">{{ validationMessage }}</p>
      <p class="hint">{{ t('objectEditor.saveAs.hint') }}</p>
    </div>
    <template #footer>
      <button type="button" class="st-btn" data-testid="save-as-cancel" @click="$emit('cancel')">
        {{ t('cancel') }}
      </button>
      <button
        type="button"
        class="st-btn st-btn-primary"
        data-testid="save-as-confirm"
        :disabled="!keyInput.trim()"
        @click="onConfirm"
      >
        {{ t('objectEditor.saveAs.confirm') }}
      </button>
    </template>
  </ObjectOverlayDialog>
</template>

<script setup>
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import ObjectOverlayDialog from './ObjectOverlayDialog.vue';
import { validateObjectKey } from '../../../services/object-editor.js';

// Save As（需求 7.4）：路径校验在前端先行，目标存在覆盖确认在保存时二次弹窗
const props = defineProps({
  defaultKey: { type: String, default: '' },
  errorMessage: { type: String, default: '' },
});
const emit = defineEmits(['cancel', 'confirm']);
const { t } = useI18n();
const keyInput = ref(props.defaultKey);

const validationMessage = computed(() => {
  if (props.errorMessage) {
    return props.errorMessage;
  }
  const value = keyInput.value.trim();
  if (!value) return '';
  const result = validateObjectKey(value);
  return result.ok ? '' : result.message;
});

function onConfirm() {
  if (validationMessage.value) return;
  emit('confirm', keyInput.value.trim());
}
</script>

<style scoped>
.row {
  display: flex;
  align-items: center;
  gap: 8px;
}
.label {
  color: var(--vsc-fg-muted);
  white-space: nowrap;
}
.st-input {
  flex: 1;
  padding: 4px 8px;
  border: 1px solid var(--vsc-border);
  border-radius: 2px;
  background: var(--vsc-bg);
  color: var(--vsc-fg);
  font-size: 12px;
}
.error-line {
  margin: 8px 0 0;
  color: var(--vsc-danger);
}
.hint {
  margin: 10px 0 0;
  color: var(--vsc-fg-muted);
}
</style>