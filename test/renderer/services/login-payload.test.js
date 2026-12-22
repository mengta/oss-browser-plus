import { describe, expect, it } from 'vitest';

import { buildLoginPayload } from '../../../app/renderer/services/login-payload.js';

describe('buildLoginPayload（与原 LoginPage.normalizePayload 逐字段等价）', () => {
  it('基础字段：osspath 兜底、secret trim、provider/eptplType 写入', () => {
    const out = buildLoginPayload({
      item: { id: 'AK', secret: '  sk  ', osspath: 'oss://bucket/dir', osspath_isdir: true },
      providerId: 'aliyun_oss',
      eptplType: 'default',
      accelerate: false,
      tempCredential: false,
    });
    expect(out.osspath).toBe('oss://bucket/dir');
    expect(out.osspath_isdir).toBeUndefined();
    expect(out.secret).toBe('sk');
    expect(out.provider).toBe('aliyun_oss');
    expect(out.eptplType).toBe('default');
  });

  it('osspath 缺省兜底为空串', () => {
    const out = buildLoginPayload({
      item: {},
      providerId: 'aliyun_oss',
      eptplType: 'default',
      accelerate: false,
      tempCredential: false,
    });
    expect(out.osspath).toBe('');
  });

  it('secure 缺省回退 localStorage（默认 YES）', () => {
    localStorage.removeItem('show-secure');
    const out = buildLoginPayload({
      item: {},
      providerId: 'aliyun_oss',
      eptplType: 'default',
      accelerate: false,
      tempCredential: false,
    });
    expect(out.secure).toBe('YES');
  });

  it('cname 类型将 eptplcname trim 写入 customDomain；其余删除 customDomain', () => {
    const cname = buildLoginPayload({
      item: { eptplcname: ' https://cdn.example.com ' },
      providerId: 'aliyun_oss',
      eptplType: 'cname',
      accelerate: false,
      tempCredential: false,
    });
    expect(cname.customDomain).toBe('https://cdn.example.com');

    const notCname = buildLoginPayload({
      item: { customDomain: 'stale.example.com' },
      providerId: 'aliyun_oss',
      eptplType: 'default',
      accelerate: false,
      tempCredential: false,
    });
    expect(notCname.customDomain).toBeUndefined();
  });

  it('临时凭证三路判定：显式开关 / stoken 非空 / aliyun_oss 且 STS. 前缀', () => {
    const byFlag = buildLoginPayload({
      item: { stoken: 'tok' },
      providerId: 'tencent_cos',
      eptplType: 'default',
      accelerate: false,
      tempCredential: true,
    });
    expect(byFlag.stoken).toBe('tok');

    const byStoken = buildLoginPayload({
      item: { stoken: ' tok ' },
      providerId: 'tencent_cos',
      eptplType: 'default',
      accelerate: false,
      tempCredential: false,
    });
    expect(byStoken.stoken).toBe(' tok '); // 长期路径未 trim stoken（等价原实现）

    const byStsPrefix = buildLoginPayload({
      item: { id: 'STS.xxxx', stoken: 'tok' },
      providerId: 'aliyun_oss',
      eptplType: 'default',
      accelerate: false,
      tempCredential: false,
    });
    expect(byStsPrefix.stoken).toBe('tok');
  });

  it('非临时态（stoken 为空）删除 stoken；恒删除 authToken/securityToken', () => {
    const out = buildLoginPayload({
      item: {
        stoken: '',
        authToken: 'auth',
        securityToken: 'sec',
      },
      providerId: 'tencent_cos',
      eptplType: 'default',
      accelerate: false,
      tempCredential: false,
    });
    expect(out.stoken).toBeUndefined();
    expect(out.authToken).toBeUndefined();
    expect(out.securityToken).toBeUndefined();
  });

  it('accelerate 布尔化；requestpaystatus 读 localStorage（缺省 NO）', () => {
    localStorage.setItem('show-request-pay', 'YES');
    const out = buildLoginPayload({
      item: {},
      providerId: 'aws_s3',
      eptplType: 'default',
      accelerate: 1,
      tempCredential: false,
    });
    expect(out.accelerate).toBe(true);
    expect(out.requestpaystatus).toBe('YES');
    localStorage.removeItem('show-request-pay');

    localStorage.removeItem('show-request-pay');
    const fallback = buildLoginPayload({
      item: {},
      providerId: 'aws_s3',
      eptplType: 'default',
      accelerate: 0,
      tempCredential: false,
    });
    expect(fallback.accelerate).toBe(false);
    expect(fallback.requestpaystatus).toBe('NO');
  });
});
