<template>
  <ObjectOverlayDialog :title="t('objectEditor.saveConfirm.title')" @cancel="$emit('cancel')">
    <div class="save-confirm" data-testid="object-save-confirm">
      <p class="warn-line">{{ t('objectEditor.saveConfirm.warning') }}</p>
      <div class="kv">
        <span class="k">{{ t('objectEditor.saveConfirm.bucket') }}</span>
        <span class="v">{{ bucket }}</span>
      </div>
      <div class="kv">
        <span class="k">{{ t('objectEditor.saveConfirm.object') }}</span>
        <span class="v break">{{ keyValue }}</span>
      </div>
      <div class="kv">
        <span class="k">{{ t('objectEditor.saveConfirm.size') }}</span>
        <span class="v">{{ sizeText }}</span>
      </div>
      <p class="question">{{ t('objectEditor.saveConfirm.question') }}</p>
    </div>
    <template #footer>
      <button type="button" class="st-btn" data-testid="save-confirm-cancel" @click="$emit('cancel')">
        {{ t('cancel') }}
      </button>
      <button
        type="button"
        class="st-btn st-btn-primary"
        data-testid="save-confirm-ok"
        @click="$emit('confirm')"
      >
        {{ t('objectEditor.saveConfirm.ok') }}
      </button>
    </template>
  </ObjectOverlayDialog>
</template>

<script setup>
import { useI18n } from 'vue-i18n';
import ObjectOverlayDialog from './ObjectOverlayDialog.vue';

// 覆盖确认（需求 7.1）：明确体现覆盖行为
defineProps({
  bucket: { type: String, default: '' },
  keyValue: { type: String, default: '' },
  sizeText: { type: String, default: '' },
});
defineEmits(['cancel', 'confirm']);
const { t } = useI18n();
</script>

<style scoped>
.warn-line {
  margin: 0 0 10px;
  color: var(--vsc-warning, #cca700);
}
.kv {
  display: flex;
  gap: 8px;
  margin-bottom: 4px;
}
.k {
  color: var(--vsc-fg-muted);
  min-width: 72px;
}
.v {
  color: var(--vsc-fg);
}
.break {
  word-break: break-all;
}
.question {
  margin-top: 10px;
  font-weight: 600;
}
</style>