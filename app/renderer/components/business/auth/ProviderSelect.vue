<template>
  <div ref="root" class="login-provider" data-testid="login-provider">
    <span class="lp-label">{{ t('login.provider') }}</span>
    <div class="lp-dropdown">
      <button
        type="button"
        class="lp-trigger"
        :aria-label="t('login.provider')"
        :aria-expanded="open ? 'true' : 'false'"
        aria-haspopup="listbox"
        data-testid="login-provider-trigger"
        @click="toggle"
        @keydown="onTriggerKeydown"
      >
        <img :src="selected.logoFile" class="lp-icon" alt="" />
        <span class="lp-text">{{ t(selected.nameKey) }}</span>
        <span class="lp-arrow"></span>
      </button>
      <!-- 隐藏原生 select：保留既有表单语义与测试契约（value/options/背景图标），视觉由自定义下拉承载。 -->
      <select
        class="lp-native"
        :value="modelValue"
        :style="{ backgroundImage: `url(${selected.logoFile})` }"
        :aria-label="t('login.provider')"
        data-testid="login-provider-select"
        tabindex="-1"
        aria-hidden="true"
        @change="onNativeChange"
      >
        <option v-for="item in providers" :key="item.id" :value="item.id">{{ t(item.nameKey) }}</option>
      </select>
      <ul v-if="open" class="lp-options" role="listbox" data-testid="login-provider-options">
        <li
          v-for="(item, index) in providers"
          :key="item.id"
          class="lp-option"
          :class="{ active: index === activeIndex, selected: item.id === modelValue }"
          role="option"
          :aria-selected="item.id === modelValue ? 'true' : 'false'"
          :data-value="item.id"
          data-testid="login-provider-option"
          @click="select(item.id)"
          @mousemove="activeIndex = index"
        >
          <img :src="item.logoFile" class="lp-option-icon" alt="" />
          <span class="lp-option-text">{{ t(item.nameKey) }}</span>
          <span v-if="item.id === modelValue" class="lp-check" aria-hidden="true"></span>
        </li>
      </ul>
    </div>
  </div>
</template>

<script setup>
// 服务商切换：自定义下拉，收起态与展开项均展示品牌图标 + 名称（原生 select 的 option 无法放图标）。
// 选择变更通过 v-model/change 交给登录页处理；支持键盘与点击外部关闭。
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue';
import { useI18n } from 'vue-i18n';

const props = defineProps({
  modelValue: { type: String, required: true },
  providers: { type: Array, required: true },
});
const emit = defineEmits(['update:modelValue', 'change']);
const { t } = useI18n();

const root = ref(null);
const open = ref(false);
const activeIndex = ref(0);
const selected = computed(
  () => props.providers.find((item) => item.id === props.modelValue) || props.providers[0]
);

function openList() {
  open.value = true;
  const index = props.providers.findIndex((item) => item.id === props.modelValue);
  activeIndex.value = index >= 0 ? index : 0;
}

function closeList() {
  open.value = false;
}

function toggle() {
  if (open.value) closeList();
  else openList();
}

function select(id) {
  closeList();
  if (id !== props.modelValue) {
    emit('update:modelValue', id);
    emit('change', id);
  }
}

function onNativeChange(event) {
  select(event.target.value);
}

function onTriggerKeydown(event) {
  const key = event.key;
  if (!open.value) {
    if (key === 'ArrowDown' || key === 'ArrowUp' || key === 'Enter' || key === ' ') {
      event.preventDefault();
      openList();
    }
    return;
  }
  if (key === 'Escape') {
    event.preventDefault();
    closeList();
    return;
  }
  if (key === 'ArrowDown' || key === 'ArrowUp') {
    event.preventDefault();
    const delta = key === 'ArrowDown' ? 1 : -1;
    activeIndex.value = (activeIndex.value + delta + props.providers.length) % props.providers.length;
    nextTick(() => {});
    return;
  }
  if (key === 'Enter' || key === ' ') {
    event.preventDefault();
    const item = props.providers[activeIndex.value];
    if (item) select(item.id);
  }
}

function onDocMousedown(event) {
  if (!open.value) return;
  if (root.value && !root.value.contains(event.target)) closeList();
}

onMounted(() => document.addEventListener('mousedown', onDocMousedown));
onBeforeUnmount(() => document.removeEventListener('mousedown', onDocMousedown));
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
.lp-dropdown {
  position: relative;
  display: inline-block;
}
.lp-trigger {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-width: 112px;
  height: 24px;
  padding: 0 22px 0 8px;
  border: 1px solid var(--vsc-border);
  border-radius: 2px;
  background: var(--vsc-bg-elevated);
  color: var(--vsc-fg);
  font-size: 12px;
  line-height: 1;
  cursor: pointer;
}
.lp-trigger:hover {
  background: var(--vsc-bg-hover);
}
.lp-trigger:focus-visible {
  outline: 1px solid var(--vsc-accent);
  outline-offset: 1px;
}
.lp-icon,
.lp-option-icon {
  display: block;
  width: 14px;
  height: 14px;
  flex: 0 0 auto;
}
.lp-text,
.lp-option-text {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}
.lp-arrow {
  position: absolute;
  top: 50%;
  right: 7px;
  width: 0;
  height: 0;
  margin-top: -2px;
  border-top: 5px solid var(--vsc-fg-muted);
  border-right: 4px solid transparent;
  border-left: 4px solid transparent;
}
/* 隐藏原生 select（保留 value/options/背景图语义，不参与视觉） */
.lp-native {
  position: absolute;
  left: 0;
  bottom: 0;
  width: 1px;
  height: 1px;
  margin: -1px;
  padding: 0;
  border: 0;
  opacity: 0;
  pointer-events: none;
  clip: rect(0 0 0 0);
  overflow: hidden;
  white-space: nowrap;
}
.lp-options {
  position: absolute;
  top: calc(100% + 4px);
  right: 0;
  z-index: 30;
  min-width: 100%;
  margin: 0;
  padding: 4px 0;
  list-style: none;
  border: 1px solid var(--vsc-border);
  border-radius: 2px;
  background: var(--vsc-bg-elevated);
  box-shadow: 0 8px 20px rgba(0, 0, 0, 0.35);
}
.lp-option {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 10px;
  color: var(--vsc-fg);
  font-size: 12px;
  white-space: nowrap;
  cursor: pointer;
}
.lp-option.active {
  background: var(--vsc-bg-hover);
}
.lp-option.selected {
  font-weight: 600;
}
.lp-option-text {
  flex: 1 1 auto;
}
.lp-check {
  width: 8px;
  height: 4px;
  margin-left: 8px;
  border-bottom: 2px solid var(--vsc-accent);
  border-left: 2px solid var(--vsc-accent);
  transform: rotate(-45deg);
}
</style>