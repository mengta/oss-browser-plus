'use strict';

// COS / S3 真实凭证冒烟：登录（含地区）→ 列桶 → 进入指定桶。
// 无凭证时单个用例自动 skip：
//   COS：COS_E2E_AK / COS_E2E_SK / COS_E2E_BUCKET [/ COS_E2E_REGION]
//   S3 ：S3_E2E_AK / S3_E2E_SK / S3_E2E_BUCKET [/ S3_E2E_REGION]
const { test, expect } = require('@playwright/test');
const { launchApp } = require('./helpers/launch.js');
const SEL = require('./helpers/selectors.js');
const {
  hasCosCredentials,
  hasS3Credentials,
  getCosCredentials,
  getS3Credentials,
} = require('./fixtures/credentials.js');

let app;
let page;

test.beforeEach(async () => {
  ({ app, page } = await launchApp());
});

test.afterEach(async () => {
  if (app) await app.close();
});

async function selectProvider(providerId) {
  await page.locator(SEL.loginProviderTrigger).click();
  await page.locator(SEL.loginProviderOption + `[data-value="${providerId}"]`).click();
}

async function loginWithProvider(providerId, cred) {
  await page.waitForSelector(SEL.loginProviderSelect, { timeout: 30000 });
  await selectProvider(providerId);
  await page.fill(SEL.loginId, cred.ak);
  await page.fill(SEL.loginSecret, cred.sk);
  await page.locator(SEL.loginRegion).selectOption(cred.region);
  await page.click(SEL.loginSubmit);
  await page.waitForSelector(SEL.bucketSearch, { timeout: 30000 });
  await page.fill(SEL.bucketSearch, cred.bucket);
  await page.waitForSelector(SEL.bucketByName(cred.bucket), { timeout: 30000 });
  await page.dblclick(SEL.bucketByName(cred.bucket));
  await page.waitForSelector(SEL.goUp, { timeout: 30000 });
}

test('腾讯云 COS：登录、列桶并进入桶', async () => {
  test.skip(!hasCosCredentials(), '需 COS_E2E_AK / COS_E2E_SK / COS_E2E_BUCKET');
  const cred = getCosCredentials();
  await loginWithProvider('tencent_cos', cred);
  await expect(page.locator(SEL.topbarProvider)).toContainText('腾讯云');
});

test('Amazon S3：登录、列桶并进入桶', async () => {
  test.skip(!hasS3Credentials(), '需 S3_E2E_AK / S3_E2E_SK / S3_E2E_BUCKET');
  const cred = getS3Credentials();
  await loginWithProvider('aws_s3', cred);
  await expect(page.locator(SEL.topbarProvider)).toContainText('Amazon S3');
});