<template>
  <!-- 工作台内嵌覆盖层：不压 ui.stack（MAX_DEPTH=2 限制），仅覆盖工作台内容区 -->
  <div class="overlay-mask" data-testid="object-overlay">
    <div class="overlay-panel" role="dialog" :aria-label="title">
      <header class="overlay-header">
        <h4 class="overlay-title">{{ title }}</h4>
        <button v-if="closable" type="button" class="overlay-close" data-testid="overlay-close" @click="$emit('cancel')">
          ×
        </button>
      </header>
      <div class="overlay-body">
        <slot />
      </div>
      <footer v-if="$slots.footer" class="overlay-footer">
        <slot name="footer" />
      </footer>
    </div>
  </div>
</template>

<script setup>
// 对象编辑工作台覆盖层基座：保存确认 / 冲突处理 / Save As / 错误详情共用。
defineProps({
  title: { type: String, default: '' },
  closable: { type: Boolean, default: true },
});
defineEmits(['cancel']);
</script>

<style scoped>
.overlay-mask {
  position: absolute;
  inset: 0;
  background: rgba(0, 0, 0, 0.35);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 20;
}
.overlay-panel {
  background: var(--vsc-bg-elevated);
  border: 1px solid var(--vsc-border);
  border-radius: 2px;
  min-width: 380px;
  max-width: 560px;
  max-height: 80%;
  display: flex;
  flex-direction: column;
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.25);
}
.overlay-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 10px 14px;
  border-bottom: 1px solid var(--vsc-border-weak);
}
.overlay-title {
  margin: 0;
  font-size: 13px;
}
.overlay-close {
  background: none;
  border: none;
  font-size: 16px;
  cursor: pointer;
  color: var(--vsc-fg-muted);
}
.overlay-body {
  padding: 14px;
  overflow: auto;
  font-size: 12px;
}
.overlay-footer {
  padding: 10px 14px;
  border-top: 1px solid var(--vsc-border-weak);
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
</style>