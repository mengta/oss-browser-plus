'use strict';

// Tauri E2E 启动器：统一委派 launch-tauri.js（spawn app.exe + WebView2 CDP）。
// 保留 angularShim，供 smoke-10 读取历史 Electron 数据的迁移断言使用。

const tauri = require('./launch-tauri.js');

// B4-09：smoke-10 存量迁移断言通过 angular.element(...).injector() 读取 settingsSvs。
// 注入最小兼容垫片，mailSender 走凭证白名单解密。
function angularShim() {
  function b64ToUtf8(b64) {
    return decodeURIComponent(escape(atob(b64)));
  }
  function readSecure(key) {
    try {
      const raw = localStorage.getItem(key);
      if (!raw) return null;
      const isV2 = raw.indexOf('enc:v2:') === 0;
      const isV2d = raw.indexOf('enc:v2d:') === 0;
      if (!isV2 && !isV2d) return raw;
      const prefix = isV2 ? 'enc:v2:' : 'enc:v2d:';
      const slot = localStorage.getItem('enc-dek') || '';
      let dekB64 = null;
      if (slot.indexOf('dek:p:') === 0) {
        const rel =
          window.ossBrowser && window.ossBrowser.credentials && window.ossBrowser.credentials.release
            ? window.ossBrowser.credentials.release(slot.slice(6))
            : null;
        dekB64 = rel && rel.ok ? rel.data : null;
      } else if (slot.indexOf('dek:d:') === 0) {
        dekB64 = slot.slice(6);
      }
      if (!dekB64) return null;
      const dec = window.ossBrowser.credentials.aesGcmDecrypt(dekB64, raw.slice(prefix.length));
      return dec && dec.ok ? b64ToUtf8(dec.data) : null;
    } catch (err) {
      return null;
    }
  }
  window.__angularShim = true;
  window.angular = {
    element: function () {
      return {
        injector: function () {
          return {
            get: function (name) {
              if (name === 'settingsSvs') {
                return {
                  mailSmtp: {
                    get: function () {
                      const text = readSecure('mailSender');
                      try {
                        return JSON.parse(text);
                      } catch (err) {
                        return {};
                      }
                    },
                  },
                };
              }
              return null;
            },
          };
        },
      };
    },
    module: function () {
      const api = {
        factory: function () {
          return api;
        },
        filter: function () {
          return api;
        },
        controller: function () {
          return api;
        },
        config: function () {
          return api;
        },
        run: function () {
          return api;
        },
      };
      return api;
    },
  };
}

async function launchApp(options = {}) {
  return tauri.launchTauriApp(options);
}

module.exports = { launchApp, ROOT: tauri.ROOT, angularShim };