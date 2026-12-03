'use strict';

// RT B0-021：E2E 驱动分派（默认 Electron，保持双轨；E2E_DRIVER=tauri 切 Tauri）
async function launchApp(options) {
  if (process.env.E2E_DRIVER === 'tauri') {
    return require('./launch-tauri.js').launchTauriApp(options);
  }
  return require('./launch.js').launchApp(options);
}

module.exports = { launchApp };