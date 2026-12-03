'use strict';

// RT B0-021：Tauri E2E 前置检查（dist/bridge.js + dist/index.html）
const fs = require('fs');
const path = require('path');

module.exports = function globalSetupTauri() {
  const root = path.resolve(__dirname, '..', '..', '..');
  const required = [path.join(root, 'dist', 'bridge.js'), path.join(root, 'dist', 'index.html')];
  const missing = required.filter((file) => !fs.existsSync(file));
  if (missing.length > 0) {
    throw new Error(
      '[e2e-tauri] 构建产物缺失：' +
        missing.map((file) => path.relative(root, file)).join(', ') +
        '——请先执行 `npm run build -- --tauri`'
    );
  }
};