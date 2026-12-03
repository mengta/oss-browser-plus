'use strict';

// 冒烟第 8 项：Tauri 自定义品牌资源（半自动，不需凭证）。
// 校验 custom/index.js 品牌字段与 dist 构建产物中的图标/标题一致；产物缺失时 skip。

const { test, expect } = require('@playwright/test');
const fs = require('fs');
const path = require('path');

const ROOT = path.resolve(__dirname, '..', '..');
const DIST = path.join(ROOT, 'dist');

test('custom 品牌字段与 dist 产物一致', async () => {
  test.skip(!fs.existsSync(path.join(DIST, 'index.html')), '先执行 npm run build 生成 dist');

  const custom = require(path.join(ROOT, 'custom', 'index.js'));
  const html = fs.readFileSync(path.join(DIST, 'index.html'), 'utf8');

  expect(custom.title).toBe('OSS Browser Plus');
  expect(custom.appId).toBe('oss-browser-plus');
  expect(custom.appName['zh-CN']).toBe('OSS Browser Plus');
  expect(custom.appName['en-US']).toBe('OSS Browser Plus');
  expect(html).toContain('<title>OSS Browser Plus</title>');

  for (const icon of ['icon.png', 'icon.ico', 'icon.icns']) {
    expect(fs.existsSync(path.join(DIST, 'icons', icon))).toBe(true);
  }
});