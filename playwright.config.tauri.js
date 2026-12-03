'use strict';

// RT B0-021：Tauri E2E 配置（workers=1：单实例 + 静态端口不争用；驱动由 E2E_DRIVER 切换）
process.env.E2E_DRIVER = 'tauri';

const { defineConfig } = require('@playwright/test');

module.exports = defineConfig({
  testDir: './test/e2e',
  fullyParallel: false,
  workers: 1,
  retries: 0,
  timeout: 120 * 1000,
  reporter: 'list',
  use: {
    trace: 'on-first-retry',
  },
  globalSetup: './test/e2e/helpers/global-setup-tauri.js',
});