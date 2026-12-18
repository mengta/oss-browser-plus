<template>
  <div class="metadata-panel" data-testid="object-metadata">
    <div class="meta-toolbar">
      <button type="button" class="st-btn" data-testid="metadata-refresh" :disabled="loading" @click="$emit('refresh')">
        {{ t('objectEditor.meta.refresh') }}
      </button>
      <span v-if="error" class="meta-error" data-testid="metadata-error">{{ error }}</span>
    </div>

    <table v-if="metadata" class="meta-table">
      <tbody>
        <tr v-for="row in rows" :key="row.label" data-testid="metadata-row">
          <td class="meta-label">{{ row.label }}</td>
          <td class="meta-value">
            <span class="value-text" :class="{ muted: !row.value }">{{ row.value || t('objectEditor.meta.notSupported') }}</span>
            <button
              v-if="row.value"
              type="button"
              class="copy-btn"
              :data-testid="'metadata-copy-' + row.testId"
              @click="copyValue(row.value)"
            >
              {{ t('objectEditor.meta.copy') }}
            </button>
          </td>
        </tr>
        <tr>
          <td class="meta-label">{{ t('objectEditor.meta.acl') }}</td>
          <td class="meta-value">
            <span v-if="aclError" class="muted">{{ t('objectEditor.meta.notSupported') }}</span>
            <span v-else-if="!aclValue" class="muted">{{ t('objectEditor.meta.loading') }}</span>
            <template v-else>
              <span class="value-text">{{ aclValue }}</span>
              <button type="button" class="copy-btn" data-testid="metadata-copy-acl" @click="copyValue(aclValue)">
                {{ t('objectEditor.meta.copy') }}
              </button>
            </template>
          </td>
        </tr>
        <tr>
          <td class="meta-label">{{ t('objectEditor.meta.userMetadata') }}</td>
          <td class="meta-value">
            <template v-if="userMetaEntries.length">
              <div v-for="entry in userMetaEntries" :key="entry.key" class="user-meta-row">
                <span class="value-text">{{ entry.key }} = {{ entry.value }}</span>
                <button
                  type="button"
                  class="copy-btn"
                  :data-testid="'metadata-copy-meta-' + entry.key"
                  @click="copyValue(entry.key + '=' + entry.value)"
                >
                  {{ t('objectEditor.meta.copy') }}
                </button>
              </div>
            </template>
            <span v-else class="muted">{{ t('objectEditor.meta.noUserMeta') }}</span>
          </td>
        </tr>
      </tbody>
    </table>
    <div v-else-if="loading" class="meta-loading">{{ t('loading') }}</div>
    <div v-else-if="!error" class="meta-empty muted">{{ t('objectEditor.meta.noData') }}</div>
  </div>
</template>

<script setup>
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { sizeFormat } from '../../../services/file-size.js';

// 元数据面板（需求第六章）：只读展示 + 复制；不支持的字段显示「不支持」，不伪造默认值；
// 查询失败独立显示错误，不影响编辑器内容。
const props = defineProps({
  metadata: { type: Object, default: null },
  acl: { type: String, default: '' },
  aclError: { type: String, default: '' },
  error: { type: String, default: '' },
  loading: { type: Boolean, default: false },
  bucket: { type: String, default: '' },
  region: { type: String, default: '' },
  objectKey: { type: String, default: '' },
});
const emit = defineEmits(['refresh']);
const { t } = useI18n();

function formatTime(value) {
  if (!value) return '';
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return String(value);
  return date.toLocaleString();
}

const sizeText = computed(() => {
  const length = props.metadata && props.metadata.ContentLength;
  if (length == null) return '';
  return sizeFormat(Number(length)) + ' (' + length + ' B)';
});

const rows = computed(() => {
  const meta = props.metadata || {};
  return [
    { label: t('objectEditor.meta.key'), value: props.objectKey, testId: 'key' },
    { label: t('objectEditor.meta.bucket'), value: props.bucket || meta.bucket || '', testId: 'bucket' },
    { label: t('objectEditor.meta.region'), value: props.region, testId: 'region' },
    { label: t('objectEditor.meta.size'), value: sizeText.value, testId: 'size' },
    { label: t('objectEditor.meta.contentType'), value: meta.ContentType || '', testId: 'contentType' },
    { label: t('objectEditor.meta.etag'), value: meta.ETag || '', testId: 'etag' },
    { label: t('objectEditor.meta.lastModified'), value: formatTime(meta.LastModified), testId: 'lastModified' },
    { label: t('objectEditor.meta.storageClass'), value: meta.StorageClass || '', testId: 'storageClass' },
    { label: t('objectEditor.meta.cacheControl'), value: meta.CacheControl || '', testId: 'cacheControl' },
    { label: t('objectEditor.meta.contentDisposition'), value: meta.ContentDisposition || '', testId: 'contentDisposition' },
    { label: t('objectEditor.meta.contentEncoding'), value: meta.ContentEncoding || '', testId: 'contentEncoding' },
    { label: t('objectEditor.meta.expires'), value: meta.Expires || '', testId: 'expires' },
  ];
});

const userMetaEntries = computed(() => {
  const metadata = (props.metadata && props.metadata.Metadata) || {};
  return Object.keys(metadata)
    .sort()
    .map((key) => ({ key, value: String(metadata[key]) }));
});

const aclValue = computed(() => props.acl || '');

function copyValue(value) {
  if (typeof window === 'undefined' || !window.ossBrowser || !window.ossBrowser.system) return;
  window.ossBrowser.system
    .clipboardWriteText(String(value || ''))
    .then((res) => {
      if (res && res.ok) {
        emit('copied');
      }
    })
    .catch(() => {});
}
</script>

<style scoped>
.metadata-panel {
  padding: 8px;
  font-size: 12px;
  overflow: auto;
}
.meta-toolbar {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 8px;
}
.meta-error {
  color: var(--vsc-danger);
}
.meta-table {
  width: 100%;
  border-collapse: collapse;
}
.meta-table td {
  border-bottom: 1px solid var(--vsc-border-weak);
  padding: 6px 8px;
  vertical-align: top;
}
.meta-label {
  color: var(--vsc-fg-muted);
  width: 150px;
  white-space: nowrap;
}
.meta-value {
  word-break: break-all;
}
.value-text {
  color: var(--vsc-fg);
}
.muted {
  color: var(--vsc-fg-muted);
}
.copy-btn {
  margin-left: 8px;
  padding: 1px 8px;
  font-size: 11px;
  border: 1px solid var(--vsc-border);
  border-radius: 2px;
  background: var(--vsc-bg-elevated);
  color: var(--vsc-fg);
  cursor: pointer;
}
.user-meta-row {
  margin-bottom: 4px;
  display: flex;
  align-items: center;
  gap: 8px;
}
.meta-loading,
.meta-empty {
  padding: 16px;
}
</style>