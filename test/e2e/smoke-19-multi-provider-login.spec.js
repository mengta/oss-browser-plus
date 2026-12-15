'use strict';

// 多服务商登录页：默认阿里云、切换腾讯云 COS / Amazon S3 后字段、区域、端点模式与能力入口变化。
// 无凭证依赖，可在本机/CI 直接运行。
const { test, expect } = require('@playwright/test');
const { launchApp } = require('./helpers/launch.js');
const SEL = require('./helpers/selectors.js');

let app;
let page;

test.beforeEach(async () => {
  ({ app, page } = await launchApp());
});

test.afterEach(async () => {
  if (app) await app.close();
});

async function waitLogin() {
  await page.waitForSelector(SEL.loginProviderSelect, { timeout: 30000 });
  await expect(page.locator(SEL.loginCredentialForm)).toBeVisible();
}

async function selectedProviderLabel() {
  return page
    .locator(SEL.loginProviderSelect)
    .evaluate((el) => (el.options[el.selectedIndex] || {}).textContent || '');
}

async function selectProvider(id) {
  await page.locator(SEL.loginProviderTrigger).click();
  await page.locator(SEL.loginProviderOption + `[data-value="${id}"]`).click();
}

test('默认阿里云：Provider 选择器与 AK 字段保持不变', async () => {
  await waitLogin();
  await expect(page.locator(SEL.loginProviderSelect)).toHaveValue('aliyun_oss');
  expect(await selectedProviderLabel()).toContain('阿里云');
  await expect(page.locator(SEL.loginProviderSelect)).toHaveAttribute(
    'style',
    /icons\/aliyun\.svg/
  );
  await expect(page.locator(SEL.loginId).locator('xpath=ancestor::div[1]')).toContainText(
    'AccessKeyId'
  );
  await expect(page.locator(SEL.loginSecret).locator('xpath=ancestor::div[1]')).toContainText(
    'AccessKeySecret'
  );
  await expect(page.locator(SEL.loginRegion)).toHaveCount(0);
  await expect(page.locator(SEL.loginTabToken)).toHaveCount(1);
});

test('下拉展开项展示三家品牌图标', async () => {
  await waitLogin();
  await page.locator(SEL.loginProviderTrigger).click();
  const options = page.locator(SEL.loginProviderOption);
  await expect(options).toHaveCount(3);
  const srcs = (
    await options.locator('img').evaluateAll((imgs) => imgs.map((img) => img.getAttribute('src')))
  ).join(' ');
  expect(srcs).toContain('icons/aliyun.svg');
  expect(srcs).toContain('icons/tencentCloud.svg');
  expect(srcs).toContain('icons/amazon.svg');
});

test('切换腾讯云 COS：字段、区域（含海外）、端点模式与能力入口按能力变化', async () => {
  await waitLogin();
  await selectProvider('tencent_cos');
  expect(await selectedProviderLabel()).toContain('腾讯云');
  // 字段文案三家统一：AccessKeyId / AccessKeySecret（不再显示 SecretId/SecretKey）
  await expect(page.locator(SEL.loginId).locator('xpath=ancestor::div[1]')).toContainText(
    'AccessKeyId'
  );
  await expect(page.locator(SEL.loginSecret).locator('xpath=ancestor::div[1]')).toContainText(
    'AccessKeySecret'
  );
  await expect(page.locator(SEL.loginTempCredential)).toBeVisible();
  await expect(page.locator(SEL.loginRegion)).toBeVisible();

  const regionValues = await page
    .locator(SEL.loginRegion + ' option')
    .evaluateAll((options) => options.map((option) => option.value));
  expect(regionValues).toContain('ap-guangzhou');
  expect(regionValues).toContain('ap-singapore');

  const modes = await page
    .locator(SEL.loginEndpointType + ' option')
    .evaluateAll((options) => options.map((option) => option.value));
  expect(modes).toEqual(['default', 'customize']);

  await expect(page.locator(SEL.loginRequestPay)).toHaveCount(0);
  await expect(page.locator(SEL.loginAccelerate)).toHaveCount(0);
  await expect(page.locator(SEL.loginTabToken)).toHaveCount(0);
  expect(await page.evaluate(() => localStorage.getItem('auth-provider'))).toBe('tencent_cos');
});

test('切换 Amazon S3：统一字段、临时凭证、加速与海外区域可用', async () => {
  await waitLogin();
  await selectProvider('aws_s3');
  expect(await selectedProviderLabel()).toContain('Amazon S3');
  await expect(page.locator(SEL.loginId).locator('xpath=ancestor::div[1]')).toContainText(
    'AccessKeyId'
  );
  await expect(page.locator(SEL.loginTempCredential)).toBeVisible();
  await expect(page.locator(SEL.loginAccelerate)).toBeVisible();
  await expect(page.locator(SEL.loginRequestPay)).toBeVisible();

  const regionValues = await page
    .locator(SEL.loginRegion + ' option')
    .evaluateAll((options) => options.map((option) => option.value));
  expect(regionValues).toContain('us-east-1');
  expect(regionValues).toContain('eu-west-1');
  expect(await page.evaluate(() => localStorage.getItem('auth-provider'))).toBe('aws_s3');
});

test('返回登录页沿用上次服务商偏好', async () => {
  await waitLogin();
  await selectProvider('aws_s3');
  await page.reload();
  await waitLogin();
  await expect(page.locator(SEL.loginProviderSelect)).toHaveValue('aws_s3');
});