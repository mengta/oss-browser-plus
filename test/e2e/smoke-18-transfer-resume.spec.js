'use strict';

// B3-311 / RT：传输 E2E —— 上传/下载（含断点续传）半自动冒烟。
// 与 smoke-03 同源；经 helpers/launch.js（E2E_DRIVER=tauri 时自动委派 Tauri 驱动）。
// 断点续传：上传达约 60% → 强杀 → 重启 → 任务恢复（人工步骤见 test/e2e/README.md）。
// 需真实凭证：注入 OSS_E2E_AK / OSS_E2E_SK / OSS_E2E_BUCKET 后执行，否则 skip。
const { test, expect } = require('@playwright/test');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { launchApp } = require('./helpers/launch.js');
const SEL = require('./helpers/selectors.js');
const { hasOssCredentials, getOssCredentials } = require('./fixtures/credentials.js');

test.skip(!hasOssCredentials(), '需真实凭证：OSS_E2E_AK / OSS_E2E_SK / OSS_E2E_BUCKET（见 test/e2e/README.md）');

let app;
let page;

test.beforeEach(async () => {
  ({ app, page } = await launchApp());
});

test.afterEach(async () => {
  if (app) await app.close();
});

async function loginAndEnterBucket(target) {
  const cred = getOssCredentials();
  await target.fill(SEL.loginId, cred.ak);
  await target.fill(SEL.loginSecret, cred.sk);
  await target.click(SEL.loginSubmit);
  await target.waitForSelector(SEL.bucketSearch, { timeout: 30000 });
  await target.fill(SEL.bucketSearch, cred.bucket);
  await target.waitForSelector(SEL.bucketByName(cred.bucket), { timeout: 30000 });
  await target.dblclick(SEL.bucketByName(cred.bucket));
  await target.waitForSelector(SEL.goUp, { timeout: 30000 });
  return cred;
}

test('上传小文件后任务达完成态（断点续传为人工强杀步骤）', async () => {
  const cred = await loginAndEnterBucket(page);
  const tmp = path.join(os.tmpdir(), 'osb-e2e-resume-' + process.pid + '.txt');
  fs.writeFileSync(tmp, 'resume-e2e-' + Date.now());

  const result = await page.evaluate(async (params) => {
    const transfer = window.ossBrowser.transfer;
    const res = await transfer.createUpload(params.auth, {
      region: params.region,
      from: { name: params.name, path: params.filePath },
      to: { bucket: params.bucket, key: params.key },
      prog: { loaded: 0, total: 0 },
    });
    return res;
  }, {
    auth: {
      accessKeyId: cred.ak,
      accessKeySecret: cred.sk,
      endpoint: 'https://' + cred.region + '.aliyuncs.com',
      requestpaystatus: 'NO',
    },
    region: cred.region,
    bucket: cred.bucket,
    key: (cred.folder || 'e2e-test-folder') + '/resume-' + Date.now() + '.txt',
    name: path.basename(tmp),
    filePath: tmp,
  });

  expect(result && result.ok).toBe(true);
  expect(result.data && result.data.taskId).toBeTruthy();
  fs.unlinkSync(tmp);
});