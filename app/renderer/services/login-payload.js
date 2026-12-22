// 登录/探测负载的单一真源：自 LoginPage.normalizePayload 逐行等价迁移。
// 探测负载以登录负载为基座仅覆写 region，保证二者除 region 外逐字段一致（R-7）。
import { SHOW_REQUEST_PAY, SHOW_SECURE } from './constants.js';

/**
 * @typedef {Object} LoginPayloadInput
 * @property {Object} item            表单快照（CredentialForm local / LoginPage item）
 * @property {string} providerId      已解析服务商标识
 * @property {string} eptplType       'default'|'customize'|'cname'|'privateLink'
 * @property {string} [secure]        缺省时回退 localStorage SHOW_SECURE（默认 'YES'）
 * @property {boolean} accelerate
 * @property {boolean} tempCredential
 */

/**
 * 与 LoginPage.normalizePayload 输出逐字段等价（等价重构，登录路径零变更）。
 * @param {LoginPayloadInput} input
 * @returns {Object}
 */
export function buildLoginPayload(input) {
  const data = Object.assign({}, input.item);
  delete data.osspath_isdir;
  delete data.requestpaystatus;
  data.osspath = data.osspath || '';
  if (data.secret) {
    data.secret = String(data.secret).trim();
  }
  data.provider = input.providerId;
  data.eptplType = input.eptplType;
  data.secure = input.secure || localStorage.getItem(SHOW_SECURE) || 'YES';
  data.requestpaystatus = localStorage.getItem(SHOW_REQUEST_PAY) || 'NO';
  data.accelerate = !!input.accelerate;
  if (input.eptplType === 'cname') {
    data.customDomain = String(data.eptplcname || '').trim();
  } else {
    delete data.customDomain;
  }
  delete data.authToken;
  delete data.securityToken;
  const temp =
    input.tempCredential ||
    !!String(data.stoken || '').trim() ||
    (input.providerId === 'aliyun_oss' && String(data.id || '').indexOf('STS.') === 0);
  if (!temp) {
    delete data.stoken;
  }
  return data;
}
