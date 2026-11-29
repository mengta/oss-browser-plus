'use strict';

// 预设 ossPath 为具体文件：checkFileExists 的 head 响应必须归一化为可跨 IPC 的纯对象。
// 主进程走 aliyun-sdk（getClient），其 head 回调是驼峰平铺字段（ContentLength/LastModified/...）；
// ali-oss 风格则是 res.headers（IncomingMessage，含函数/循环引用，直接跨 IPC 会克隆失败）。
// 两种结构都要能解析出 content-length / last-modified / content-type。
import test from 'ava';
import { createRequire } from 'module';
import { stubLocalStorage } from '../../../helpers/env-stubs.js';

const require = createRequire(import.meta.url);

const LAST_MODIFIED = 'Thu, 01 Jan 2026 00:00:00 GMT';

async function withFakeHead(headData, fn) {
  stubLocalStorage({});
  const accountCtx = require('../../../../node/lib/account-context.js');
  const context = require('../../../../node/capabilities/services/oss/context.js');
  const { checkFileExists } = require('../../../../node/capabilities/services/oss/client.js');

  const origAuth = accountCtx.currentAuth;
  const origCurrent = accountCtx.current;
  const origOss = context.ALY.OSS;

  accountCtx.currentAuth = () => ({
    id: 'AK',
    secret: 'SK',
    region: 'oss-cn-hangzhou',
    eptpl: 'http://{region}.aliyuncs.com',
  });
  accountCtx.current = () => ({ connectTimeout: 30000 });
  context.ALY.OSS = function fakeOss() {
    this.headObject = function headObject(opt, cb) {
      cb(null, headData);
    };
  };

  try {
    await fn(checkFileExists);
  } finally {
    accountCtx.currentAuth = origAuth;
    accountCtx.current = origCurrent;
    context.ALY.OSS = origOss;
  }
}

test('checkFileExists：aliyun-sdk 驼峰平铺结构归一化为标准 headers', async (t) => {
  await withFakeHead(
    {
      ContentLength: '12',
      ContentType: 'text/plain',
      ETag: '"abc123"',
      LastModified: LAST_MODIFIED,
      Metadata: { foo: 'bar' },
      RequestId: 'req-1',
      StorageClass: 'Standard',
    },
    async (checkFileExists) => {
      const data = await checkFileExists('oss-cn-hangzhou', 'bucket-a', 'only/a.txt');
      t.is(data.status, 200);
      t.is(data.headers['content-length'], '12');
      t.is(data.headers['content-type'], 'text/plain');
      t.is(data.headers['last-modified'], LAST_MODIFIED);
      t.is(data.headers.etag, '"abc123"');
      t.is(data.headers['x-oss-storage-class'], 'Standard');
      t.is(data.meta.foo, 'bar');
      t.notThrows(() => structuredClone(data));
    }
  );
});

test('checkFileExists：ali-oss 风格 res.headers 去除不可克隆属性', async (t) => {
  await withFakeHead(
    {
      status: 200,
      meta: { foo: 'bar' },
      res: {
        headers: {
          'content-length': '12',
          'content-type': 'text/plain',
          'last-modified': LAST_MODIFIED,
          'x-oss-storage-class': 'Standard',
        },
        responseOnEnd: function responseOnEnd() {},
        socket: { destroy: function destroy() {} },
      },
    },
    async (checkFileExists) => {
      const data = await checkFileExists('oss-cn-hangzhou', 'bucket-a', 'only/a.txt');
      t.is(data.status, 200);
      t.is(data.res.headers['content-type'], 'text/plain');
      t.is(data.res.responseOnEnd, undefined);
      t.is(data.res.socket, undefined);
      t.notThrows(() => structuredClone(data));
    }
  );
});