import { defineStore } from 'pinia';
import {
  AUTH_INFO_KEY,
  AUTH_HIS,
  AUTH_KEEP,
  AUTH_PROVIDER,
  KEY_AUTHTOKEN,
} from '../services/constants.js';
import { DEFAULT_PROVIDER, resolveProviderId } from '../services/providers.js';
import * as SecureStore from '../services/secure-store.js';

function getJson(key, defv) {
  const str = SecureStore.get(key, null, { legacyPlain: true });
  if (str) {
    try {
      return JSON.parse(str);
    } catch (err) {
      console.warn('[auth] failed to parse stored value:', key, err);
    }
  }
  return defv || {};
}

function getArray(key) {
  const value = getJson(key, []);
  return Array.isArray(value) ? value : [];
}

function saveJson(key, obj, defv) {
  let source = defv;
  if (obj !== undefined && obj !== null) {
    source = obj;
  } else if (defv === undefined) {
    source = {};
  }
  const payload = Array.isArray(source) ? source.slice() : Object.assign({}, source);
  if (!Array.isArray(payload)) {
    delete payload.httpOptions;
  }
  return SecureStore.set(key, JSON.stringify(payload));
}

function ossApi() {
  if (typeof window === 'undefined' || !window.ossBrowser) {
    return null;
  }
  return window.ossBrowser.oss || null;
}

// 旧数据读时兼容：缺少 provider 的凭证/历史按阿里云 OSS 处理（仅内存补全，不写回）。
function withProvider(entry) {
  if (!entry || typeof entry !== 'object') {
    return entry;
  }
  return Object.assign({}, entry, { provider: resolveProviderId(entry.provider) });
}

function providerOf(entry) {
  return resolveProviderId(entry && entry.provider);
}

function readProviderPref() {
  try {
    return resolveProviderId(localStorage.getItem(AUTH_PROVIDER) || DEFAULT_PROVIDER);
  } catch (err) {
    return DEFAULT_PROVIDER;
  }
}

function historyKey(entry) {
  return providerOf(entry) + '\0' + String((entry && entry.id) || '');
}

export const useAuthStore = defineStore('auth', {
  state: () => ({
    info: getJson(AUTH_INFO_KEY),
    histories: getArray(AUTH_HIS).map(withProvider),
    remembered: getJson(AUTH_KEEP),
    providerPref: readProviderPref(),
    authToken: SecureStore.get(KEY_AUTHTOKEN, '', { legacyPlain: true }),
    lastError: null,
    // 仅目录/对象权限账号：ListBuckets 被拒（AccessDenied）时仍允许登录
    listBucketsDenied: false,
  }),
  getters: {
    isLoggedIn: (state) => !!(state.info && state.info.id && state.info.secret),
  },
  actions: {
    load() {
      this.info = getJson(AUTH_INFO_KEY);
      this.histories = getArray(AUTH_HIS).map(withProvider);
      this.remembered = getJson(AUTH_KEEP);
      this.providerPref = readProviderPref();
      this.authToken = SecureStore.get(KEY_AUTHTOKEN, '', { legacyPlain: true });
      return this.info;
    },
    getProvider() {
      this.providerPref = readProviderPref();
      return this.providerPref;
    },
    setProvider(id) {
      const next = resolveProviderId(id);
      this.providerPref = next;
      try {
        localStorage.setItem(AUTH_PROVIDER, next);
      } catch (err) {
        // 存储不可用时仅内存生效
      }
      return next;
    },
    switchProvider(id) {
      return this.setProvider(id);
    },
    save(obj) {
      const next = withProvider(obj);
      this.info = next;
      saveJson(AUTH_INFO_KEY, this.info);
      return this.info;
    },
    saveToAuthInfo(opt) {
      const next = Object.assign({}, this.info || {});
      for (const key of Object.keys(opt || {})) {
        next[key] = opt[key];
      }
      this.info = next;
      saveJson(AUTH_INFO_KEY, next);
      return next;
    },
    remove() {
      this.info = {};
      SecureStore.remove(AUTH_INFO_KEY);
    },
    remember(obj) {
      this.remembered = withProvider(obj);
      saveJson(AUTH_KEEP, this.remembered);
      return this.remembered;
    },
    unremember() {
      this.remembered = {};
      SecureStore.remove(AUTH_KEEP);
    },
    getRemember() {
      this.remembered = getJson(AUTH_KEEP);
      return this.remembered;
    },
    listHistories() {
      this.histories = getArray(AUTH_HIS).map(withProvider);
      return this.histories;
    },
    cleanHistories() {
      this.histories = [];
      SecureStore.remove(AUTH_HIS);
    },
    addHistory(obj) {
      const arr = getArray(AUTH_HIS).map(withProvider);
      const entry = withProvider(obj);
      const key = historyKey(entry);
      for (let i = 0; i < arr.length; i++) {
        if (historyKey(arr[i]) === key) {
          arr.splice(i, 1);
          i--;
        }
      }
      arr.unshift(entry);
      this.histories = arr;
      saveJson(AUTH_HIS, arr, []);
      return arr;
    },
    // 兼容旧调用：removeHistory(id) 删除所有服务商下同 id 的条目；
    // 新调用：removeHistory(provider, id) 精确删除对应服务商条目。
    removeHistory(idOrProvider, maybeId) {
      const arr = getArray(AUTH_HIS).map(withProvider);
      const next = maybeId === undefined
        ? arr.filter((item) => String(item.id || '') !== String(idOrProvider || ''))
        : arr.filter((item) => historyKey(item) !== historyKey({ provider: idOrProvider, id: maybeId }));
      this.histories = next;
      saveJson(AUTH_HIS, next, []);
      return next;
    },
    setAuthToken(token) {
      this.authToken = token || '';
      if (this.authToken) {
        SecureStore.set(KEY_AUTHTOKEN, this.authToken);
      } else {
        SecureStore.remove(KEY_AUTHTOKEN);
      }
    },
    async login(credentials, options) {
      const opts = options || {};
      const payload = withProvider(credentials);
      const api = ossApi();
      this.listBucketsDenied = false;
      if (!api || typeof api.listAllBuckets !== 'function') {
        this.lastError = { code: 'UNAVAILABLE', message: 'oss bridge unavailable' };
        throw new Error('oss bridge unavailable');
      }
      let verified = null;
      try {
        verified = await api.listAllBuckets(payload);
      } catch (err) {
        const code = String((err && err.code) || '');
        // proxy 会把 {ok:false} 转为 reject；仅目录/对象权限账号仍允许登录
        if (!/^(AccessDenied|Forbidden)$/i.test(code)) {
          this.lastError = { code: code || 'Error', message: (err && err.message) || code };
          throw err;
        }
        this.listBucketsDenied = true;
      }
      if (verified && verified.ok === false) {
        const code = String(verified.code || '');
        // 仅目录/对象权限账号无法列举 Bucket：不阻断登录，由预设 ossPath 直接访问
        const denied = /^(AccessDenied|Forbidden)$/i.test(code);
        if (!denied) {
          this.lastError = { code: verified.code, message: verified.message };
          const err = new Error(verified.message || verified.code);
          err.code = verified.code;
          throw err;
        }
        this.listBucketsDenied = true;
      }
      this.lastError = null;
      this.save(payload);
      this.setProvider(payload.provider);
      if (opts.remember) {
        this.remember(payload);
        // 等价原 onSubmit：仅勾选"记住秘钥"时写入历史
        this.addHistory(payload);
      }
      return true;
    },
    logout() {
      this.remove();
      this.authToken = '';
      SecureStore.remove(KEY_AUTHTOKEN);
    },
    // 兼容旧调用 switchAccount(id)；新调用 switchAccount(provider, id)。
    switchAccount(providerOrId, maybeId) {
      const arr = getArray(AUTH_HIS).map(withProvider);
      const target = maybeId === undefined
        ? arr.find((item) => String(item.id || '') === String(providerOrId || ''))
        : arr.find((item) => historyKey(item) === historyKey({ provider: providerOrId, id: maybeId }));
      if (!target) {
        return null;
      }
      this.setProvider(target.provider);
      this.save(target);
      return target;
    },
  },
});