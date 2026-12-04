<template>
  <div class="login-provider" data-testid="login-provider">
    <span class="lp-label">{{ t('login.provider') }}</span>
    <select
      class="lp-select"
      :style="{ backgroundImage: `url(${providerDef.logoFile})` }"
      :value="modelValue"
      :aria-label="t('login.provider')"
      data-testid="login-provider-select"
      @change="onChange"
    >
      <option v-for="item in providers" :key="item.id" :value="item.id">{{ t(item.nameKey) }}</option>
    </select>
  </div>
</template>

<script setup>
// 服务商切换下拉：仅负责展示图标 + 名称，选择变更通过 v-model/change 交给登录页处理。
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { getProvider } from '../../../services/providers.js';

const props = defineProps({
  modelValue: { type: String, required: true },
  providers: { type: Array, required: true },
});
const emit = defineEmits(['update:modelValue', 'change']);
const { t } = useI18n();
const providerDef = computed(() => getProvider(props.modelValue));

function onChange(event) {
  const next = event.target.value;
  emit('update:modelValue', next);
  emit('change', next);
}
</script>

<style scoped>
.login-provider {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--vsc-fg-muted);
}
.lp-label {
  color: var(--vsc-fg-dim);
}
.lp-select {
  min-width: 112px;
  padding: 2px 6px 2px 24px;
  background-color: var(--vsc-bg-elevated);
  background-repeat: no-repeat;
  background-position: 6px center;
  background-size: 14px 14px;
  color: var(--vsc-fg);
  cursor: pointer;
}
</style>