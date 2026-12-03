<template>
  <div class="toast-host" data-testid="toast-host">
    <div
      v-for="item in toast.items"
      :key="item.id"
      class="toast-item"
      data-testid="toast-item"
      :class="'toast-' + item.type"

    >
      <span class="toast-kind" :data-testid="'toast-' + item.type" />
      <span class="toast-text">{{ item.message }}</span>
      <button
        type="button"
        class="toast-close"
        data-testid="toast-close"
        aria-hidden="true"
        @click.stop="toast.remove(item.id)"
      ></button>
    </div>
  </div>
</template>

<script setup>
// 等价 Angular toast-list 指令：右上角列表、按 type 着色、store 内 ttl 到期自动移除。
// 页面任意按钮被点击时，将当前错误类提示的剩余倒计时重置为 5s 后消失。
import { onBeforeUnmount, onMounted } from 'vue';
import { useToastStore } from '../../stores/toast.js';

const toast = useToastStore();

function isPageButton(target) {
  if (!target || typeof target.closest !== 'function') {
    return false;
  }
  return Boolean(
    target.closest('button, [role="button"], .btn, input[type="button"], input[type="submit"]')
  );
}

function isInputTarget(target) {
  if (!target || typeof target.tagName !== 'string') {
    return false;
  }
  return ['INPUT', 'TEXTAREA', 'SELECT'].indexOf(target.tagName) !== -1;
}

function onClick(event) {
  if (isPageButton(event.target)) {
    toast.shrinkErrors(3000);
  }
}

function onInput(event) {
  if (isInputTarget(event.target)) {
    toast.shrinkErrors(3000);
  }
}

onMounted(() => {
  if (typeof document !== 'undefined') {
    document.addEventListener('click', onClick, true);
    document.addEventListener('input', onInput, true);
    document.addEventListener('change', onInput, true);
  }
});

onBeforeUnmount(() => {
  if (typeof document !== 'undefined') {
    document.removeEventListener('click', onClick, true);
    document.removeEventListener('input', onInput, true);
    document.removeEventListener('change', onInput, true);
  }
});
</script>

<style scoped>
.toast-host {
  position: fixed;
  top: 60px;
  right: 16px;
  z-index: 1300;
  display: flex;
  flex-direction: column;
  gap: 6px;
  pointer-events: none;
}
.toast-kind {
  display: none;
}
.toast-item {
  max-width: 360px;
  padding: 8px 8px 8px 12px;
  border-radius: 2px;
  font-size: 13px;
  color: var(--vsc-on-accent);
  box-shadow: 0 4px 12px rgba(0, 0, 0, 0.2);
  word-break: break-all;
  pointer-events: auto;
  cursor: text;
  user-select: text;
  display: flex;
  align-items: flex-start;
  gap: 8px;
}
.toast-text {
  flex: 1 1 auto;
}
.toast-close {
  flex: 0 0 auto;
  background: transparent;
  border: 0;
  color: inherit;
  opacity: 0.85;
  cursor: pointer;
  line-height: 1;
  padding: 0 2px;
}
.toast-close::before {
  content: '\00d7';
  font-size: 16px;
}
.toast-close:hover {
  opacity: 1;
}
.toast-success {
  background: var(--vsc-success-solid);
}
.toast-info {
  background: var(--vsc-accent);
}
.toast-warning,
.toast-warn {
  background: var(--vsc-warning-solid);
}
.toast-danger,
.toast-error {
  background: var(--vsc-danger-solid);
}
</style>