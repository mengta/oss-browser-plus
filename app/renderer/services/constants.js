import { providerRegions } from './providers.js';

export const AUTH_INFO_KEY = 'auth-info';
export const AUTH_HIS = 'auth-his';
export const AUTH_KEEP = 'auth-keep';
export const AUTH_PROVIDER = 'auth-provider';
export const KEY_REMEMBER = 'auth-remember';
export const KEY_AUTHTOKEN = 'key-authtoken';
export const MAIL_SENDER = 'mailSender';
export const PRIVATE_LINK = 'private-link';
export const KEEP_ME_LOGGED_IN = 'keep-me-logged-in';
export const SHOW_HIS = 'show-his';
export const SHOW_REQUEST_PAY = 'show-request-pay';
export const SHOW_SECURE = 'show-secure';

export const REG = {
  EMAIL: /^[a-zA-Z0-9_.-]+@[a-zA-Z0-9-]+(\.[a-zA-Z0-9-]+)*\.[a-zA-Z0-9]{2,6}$/,
};

export const bucketACL = [
  { acl: 'private', label: '私有' },
  { acl: 'public-read', label: '公共读' },
  { acl: 'public-read-write', label: '公共读写' },
];

export function getStorageClasses(flag) {
  const base = [
    { value: 'Standard', name: '标准类型' },
    { value: 'IA', name: '低频访问类型' },
  ];
  if (flag === 3) {
    return base.concat([{ value: 'Archive', name: '归档类型' }]);
  }
  if (flag === 2) {
    return base;
  }
  return [{ value: 'Standard', name: '标准类型' }];
}

// 区域数据统一由 providers.js 的 OSS 注册表提供，保持既有导出名/结构不变。
export const regions = providerRegions('aliyun_oss');