import { defineStore } from 'pinia';

let seq = 0;
const timers = new Map();
// 错误类统一 30s；其余默认 3s。
const ERROR_TTL = 30000;
const DEFAULT_TTL = 3000;

function clearTimer(id) {
  const handle = timers.get(id);
  if (handle) {
    clearTimeout(handle);
    timers.delete(id);
  }
}

function decodeEntities(text) {
  return String(text)
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/&#39;/g, "'")
    .replace(/&amp;/g, '&');
}

// 错误文案清洗：去替换符、把原始 OSS XML 错误折叠为 Code: Message、解码实体、压缩空白。
export function sanitizeErrorText(input) {
  let text = String(input == null ? '' : input).replace(/�/g, '');
  if (/<\?xml|<Error>/i.test(text)) {
    const code = /<Code>([\s\S]*?)<\/Code>/i.exec(text);
    const message = /<Message>([\s\S]*?)<\/Message>/i.exec(text);
    if (code || message) {
      text = [code ? code[1] : '', message ? message[1] : ''].filter(Boolean).join(': ');
    } else {
      text = text.replace(/<[^>]+>/g, ' ');
    }
  }
  return decodeEntities(text).replace(/\s+/g, ' ').trim();
}

function clipboardWrite(text) {
  if (typeof window === 'undefined' || !window.ossBrowser || !window.ossBrowser.system) {
    return Promise.resolve({ ok: false, code: 'UNAVAILABLE', message: 'clipboard unavailable' });
  }
  return window.ossBrowser.system.clipboardWriteText(String(text || ''));
}

export const useToastStore = defineStore('toast', {
  state: () => ({
    items: [],
  }),
  getters: {
    count: (state) => state.items.length,
  },
  actions: {
    push(message, type, ttl) {
      const kind = type || 'danger';
      const rawText = String(message == null ? '' : message);
      const text = kind === 'danger' || kind === 'error' ? sanitizeErrorText(rawText) : rawText;
      const key = kind + '|' + text;
      if (this.items.some((item) => item.key === key)) {
        return null;
      }
      // 错误类统一 30s（忽略调用方传入的短 ttl）；非错误类用显式值或默认 3s。
      let effectiveTtl = DEFAULT_TTL;
      if (kind === 'danger' || kind === 'error') {
        effectiveTtl = ERROR_TTL;
      } else if (typeof ttl === 'number') {
        effectiveTtl = ttl;
      }
      const item = {
        id: ++seq,
        key,
        message: text,
        type: kind,
        ttl: effectiveTtl,
        createdAt: Date.now(),
      };
      this.items.push(item);
      if (item.ttl > 0) {
        timers.set(
          item.id,
          setTimeout(() => this.remove(item.id), item.ttl)
        );
      }
      return item.id;
    },
    schedule(id, ttl) {
      clearTimer(id);
      if (ttl > 0) {
        timers.set(
          id,
          setTimeout(() => this.remove(id), ttl)
        );
      }
    },
    // 页面按钮被点击后：错误类提示的剩余倒计时重置为 ttl（默认 5s）后消失。
    shrinkErrors(ttl) {
      const next = typeof ttl === 'number' ? ttl : 3000;
      for (const item of this.items) {
        if ((item.type === 'danger' || item.type === 'error') && item.ttl > 0) {
          item.ttl = next;
          this.schedule(item.id, next);
        }
      }
    },
    remove(id) {
      clearTimer(id);
      this.items = this.items.filter((item) => item.id !== id);
    },
    clear() {
      for (const id of Array.from(timers.keys())) {
        clearTimer(id);
      }
      this.items = [];
    },
    copy(item) {
      const text = item && typeof item === 'object' ? item.message : item;
      return clipboardWrite(text);
    },
  },
});