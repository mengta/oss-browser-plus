<template>
  <ObjectOverlayDialog :title="t('objectEditor.conflict.title')" @cancel="$emit('cancel')">
    <div class="conflict" data-testid="object-conflict">
      <p class="warn-line">{{ t('objectEditor.conflict.message') }}</p>
      <p v-if="snapshotTime" class="meta-line">{{ snapshotTime }}</p>
      <ul class="actions">
        <li>
          <button type="button" class="st-btn" data-testid="conflict-diff" @click="$emit('viewDiff')">
            {{ t('objectEditor.conflict.diff') }}
          </button>
        </li>
        <li>
          <button type="button" class="st-btn" data-testid="conflict-saveas" @click="$emit('saveAs')">
            {{ t('objectEditor.conflict.keepLocalAndSaveAs') }}
          </button>
        </li>
        <li>
          <button type="button" class="st-btn st-btn-danger" data-testid="conflict-reload" @click="$emit('reload')">
            {{ t('objectEditor.conflict.reload') }}
          </button>
        </li>
      </ul>
      <p class="hint">{{ t('objectEditor.conflict.localKept') }}</p>
    </div>
    <template #footer>
      <button type="button" class="st-btn" data-testid="conflict-cancel" @click="$emit('cancel')">
        {{ t('objectEditor.conflict.cancel') }}
      </button>
    </template>
  </ObjectOverlayDialog>
</template>

<script setup>
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import ObjectOverlayDialog from './ObjectOverlayDialog.vue';

// 冲突处理（需求 7.2）：本地内容绝不因冲突处理丢失；
// 「重新加载云端版本」会丢弃本地修改，红字标注。
const props = defineProps({
  snapshotLastModified: { type: String, default: '' },
});
defineEmits(['cancel', 'viewDiff', 'saveAs', 'reload']);
const { t } = useI18n();
const snapshotTime = computed(() =>
  props.snapshotLastModified ? t('objectEditor.conflict.cloudTime') + ' ' + props.snapshotLastModified : ''
);
</script>

<style scoped>
.warn-line {
  margin: 0 0 10px;
  color: var(--vsc-danger);
}
.meta-line {
  margin: 0 0 8px;
  color: var(--vsc-fg-muted);
}
.actions {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.hint {
  margin-top: 10px;
  color: var(--vsc-fg-muted);
}
.st-btn-danger {
  color: var(--vsc-danger);
  border-color: var(--vsc-danger);
}
</style>