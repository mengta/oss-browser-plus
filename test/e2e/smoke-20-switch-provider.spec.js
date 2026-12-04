'use strict';

// 列表页（已登录）：顶部导航不展示“切换服务商”入口。
// 需真实凭证：注入 OSS_E2E_AK / OSS_E2E_SK / OSS_E2E_BUCKET 后执行，否则 skip。
const { test, expect } = require('@playwright/test');
const { launchApp } = require('./helpers/launch.js');
const SEL = require('./helpers/selectors.js');
const { hasOssCredentials, getOssCredentials } = require('./fixtures/credentials.js');

test.skip(!hasOssCredentials(), '需真实凭证：OSS_E2E_AK / OSS_E2E_SK / OSS_E2E_BUCKET');

let app;
let page;

test.beforeEach(async () => {
  ({ app, page } = await launchApp());
});

test.afterEach(async () => {
  if (app) await app.close();
});

test('列表页不展示切换服务商入口', async () => {
  const cred = getOssCredentials();
  await page.waitForSelector(SEL.loginId, { timeout: 30000 });
  await page.fill(SEL.loginId, cred.ak);
  await page.fill(SEL.loginSecret, cred.sk);
  await page.click(SEL.loginSubmit);
  await page.waitForSelector(SEL.bucketSearch, { timeout: 30000 });

  await expect(page.locator(SEL.topbarProvider)).toContainText('阿里云');
  await expect(page.locator(SEL.topbarSwitchProvider)).toHaveCount(0);
});