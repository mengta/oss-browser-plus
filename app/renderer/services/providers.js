// 服务商注册表：UI/能力/区域/Endpoint 的单一真源。
// OSS 的定义与升级前逐字段保持一致；COS/S3 通过 enabled 开关做分阶段开放与回滚。

export const DEFAULT_PROVIDER = 'aliyun_oss';
export const PROVIDER_IDS = ['aliyun_oss', 'tencent_cos', 'aws_s3'];

const OSS_STORAGE = [
  { value: 'Standard', name: '标准类型' },
  { value: 'IA', name: '低频访问类型' },
  { value: 'Archive', name: '归档类型' },
];

const COS_STORAGE = [
  { value: 'STANDARD', name: '标准存储' },
  { value: 'STANDARD_IA', name: '低频存储' },
  { value: 'ARCHIVE', name: '归档存储' },
];

const S3_STORAGE = [
  { value: 'STANDARD', name: 'Standard' },
  { value: 'STANDARD_IA', name: 'Standard-IA' },
  { value: 'GLACIER', name: 'Glacier' },
];

function ossRegion(id, label) {
  return { id, label, labelKey: 'region.' + id, storageClasses: OSS_STORAGE };
}

function region(id, label, storageClasses) {
  return { id, label, labelKey: 'region.' + id, storageClasses };
}

const OSS_REGIONS = [
  ['oss-cn-hangzhou', '华东1(杭州)'],
  ['oss-cn-shanghai', '华东2(上海)'],
  ['oss-cn-nanjing', '华东5(南京本地地域)'],
  ['oss-cn-fuzhou', '华东6(福州本地地域)'],
  ['oss-cn-qingdao', '华北1(青岛)'],
  ['oss-cn-beijing', '华北2(北京)'],
  ['oss-cn-zhangjiakou', '华北3(张家口)'],
  ['oss-cn-huhehaote', '华北5(呼和浩特)'],
  ['oss-cn-wulanchabu', '华北6(乌兰察布)'],
  ['oss-cn-shenzhen', '华南1(深圳)'],
  ['oss-cn-heyuan', '华南2(河源)'],
  ['oss-cn-guangzhou', '华南3(广州)'],
  ['oss-cn-chengdu', '西南1(成都)'],
  ['oss-cn-hongkong', '中国(香港)'],
  ['oss-us-west-1', '美国西部1(硅谷)'],
  ['oss-us-east-1', '美国东部1(弗吉尼亚)'],
  ['oss-ap-northeast-1', '日本(东京)'],
  ['oss-ap-northeast-2', '韩国(首尔)'],
  ['oss-ap-southeast-1', '亚太东南1(新加坡)'],
  ['oss-ap-southeast-2', '亚太东南2(悉尼)'],
  ['oss-ap-southeast-3', '亚太东南3(吉隆坡)'],
  ['oss-ap-southeast-5', '亚太东南5(雅加达)'],
  ['oss-ap-southeast-6', '菲律宾(马尼拉)'],
  ['oss-ap-southeast-7', '泰国(曼谷)'],
  ['oss-ap-south-1', '印度(孟买)'],
  ['oss-eu-central-1', '德国(法兰克福)'],
  ['oss-eu-west-1', '英国(伦敦)'],
  ['oss-me-east-1', '阿联酋(迪拜)'],
].map(([id, label]) => ossRegion(id, label));

const COS_REGIONS = [
  ['ap-beijing', '北京'],
  ['ap-shanghai', '上海'],
  ['ap-guangzhou', '广州'],
  ['ap-chengdu', '成都'],
  ['ap-chongqing', '重庆'],
  ['ap-nanjing', '南京'],
  ['ap-hongkong', '中国香港'],
  ['ap-shanghai-fsi', '上海金融'],
  ['ap-shenzhen-fsi', '深圳金融'],
  ['ap-beijing-fsi', '北京金融'],
  ['ap-singapore', '新加坡'],
  ['ap-mumbai', '孟买'],
  ['ap-seoul', '首尔'],
  ['ap-bangkok', '曼谷'],
  ['ap-tokyo', '东京'],
  ['ap-jakarta', '雅加达'],
  ['ap-silicon-valley', '硅谷'],
  ['ap-toronto', '多伦多'],
  ['na-ashburn', '弗吉尼亚'],
  ['na-siliconvalley', '硅谷(美东)'],
  ['eu-frankfurt', '法兰克福'],
  ['eu-moscow', '莫斯科'],
  ['sa-saopaulo', '圣保罗'],
].map(([id, label]) => region(id, label, COS_STORAGE));

const S3_REGIONS = [
  ['us-east-1', 'US East (N. Virginia)'],
  ['us-east-2', 'US East (Ohio)'],
  ['us-west-1', 'US West (N. California)'],
  ['us-west-2', 'US West (Oregon)'],
  ['ca-central-1', 'Canada (Central)'],
  ['sa-east-1', 'South America (São Paulo)'],
  ['eu-west-1', 'Europe (Ireland)'],
  ['eu-west-2', 'Europe (London)'],
  ['eu-west-3', 'Europe (Paris)'],
  ['eu-central-1', 'Europe (Frankfurt)'],
  ['eu-north-1', 'Europe (Stockholm)'],
  ['eu-south-1', 'Europe (Milan)'],
  ['ap-south-1', 'Asia Pacific (Mumbai)'],
  ['ap-northeast-1', 'Asia Pacific (Tokyo)'],
  ['ap-northeast-2', 'Asia Pacific (Seoul)'],
  ['ap-northeast-3', 'Asia Pacific (Osaka)'],
  ['ap-southeast-1', 'Asia Pacific (Singapore)'],
  ['ap-southeast-2', 'Asia Pacific (Sydney)'],
  ['ap-east-1', 'Asia Pacific (Hong Kong)'],
  ['af-south-1', 'Africa (Cape Town)'],
  ['me-south-1', 'Middle East (Bahrain)'],
].map(([id, label]) => region(id, label, S3_STORAGE));

const ALIYUN = {
  id: 'aliyun_oss',
  nameKey: 'login.provider.aliyun',
  logo: 'aliyun',
  logoFile: 'icons/aliyun.svg',
  credentialFields: {
    id: 'AccessKeyId',
    secret: 'AccessKeySecret',
    stoken: 'STS Token',
  },
  regions: OSS_REGIONS,
  regionPolicy: 'legacy',
  defaultRegion: 'oss-cn-hangzhou',
  endpointTemplates: {
    secure: 'https://{region}.aliyuncs.com',
    insecure: 'http://{region}.aliyuncs.com',
  },
  endpointModes: ['default', 'customize', 'cname', 'privateLink'],
  capabilities: {
    sts: true,
    requestPayer: true,
    transferAccelerate: true,
    customDomain: true,
    objectAcl: true,
    bucketAcl: true,
    restore: true,
    symlink: true,
    imageProcess: true,
    privateLink: true,
  },
  bucketNaming: {},
  storageClassMap: { Standard: 'STANDARD', IA: 'IA', Archive: 'ARCHIVE' },
  enabled: true,
};

const TENCENT = {
  id: 'tencent_cos',
  nameKey: 'login.provider.tencent',
  logo: 'tencent',
  logoFile: 'icons/tencentCloud.svg',
  credentialFields: {
    id: 'SecretId',
    secret: 'SecretKey',
    stoken: 'Token',
  },
  regions: COS_REGIONS,
  regionPolicy: 'required',
  defaultRegion: 'ap-guangzhou',
  endpointTemplates: {
    secure: 'https://cos.{region}.myqcloud.com',
    insecure: 'http://cos.{region}.myqcloud.com',
  },
  endpointModes: ['default', 'customize'],
  capabilities: {
    sts: true,
    requestPayer: false,
    transferAccelerate: false,
    customDomain: false,
    objectAcl: true,
    bucketAcl: true,
    restore: true,
    symlink: false,
    imageProcess: false,
    privateLink: false,
  },
  bucketNaming: {
    requireAppId: true,
    hintKey: 'provider.cos.bucketHint',
  },
  storageClassMap: {
    STANDARD: 'STANDARD',
    STANDARD_IA: 'IA',
    MAZ_STANDARD: 'STANDARD',
    MAZ_STANDARD_IA: 'IA',
    ARCHIVE: 'ARCHIVE',
    DEEP_ARCHIVE: 'ARCHIVE',
  },
  enabled: true,
};

const AWS = {
  id: 'aws_s3',
  nameKey: 'login.provider.aws',
  logo: 'aws',
  logoFile: 'icons/amazon.svg',
  credentialFields: {
    id: 'Access Key ID',
    secret: 'Secret Access Key',
    stoken: 'Session Token',
  },
  regions: S3_REGIONS,
  regionPolicy: 'required',
  defaultRegion: 'us-east-1',
  endpointTemplates: {
    secure: 'https://s3.{region}.amazonaws.com',
    insecure: 'http://s3.{region}.amazonaws.com',
    accelerate: 'https://s3-accelerate.amazonaws.com',
  },
  endpointModes: ['default', 'customize', 'cname'],
  capabilities: {
    sts: true,
    requestPayer: true,
    transferAccelerate: true,
    customDomain: true,
    objectAcl: true,
    bucketAcl: true,
    restore: true,
    symlink: false,
    imageProcess: false,
    privateLink: false,
  },
  bucketNaming: {
    globalUnique: true,
    hintKey: 'provider.s3.bucketHint',
  },
  storageClassMap: {
    STANDARD: 'STANDARD',
    STANDARD_IA: 'IA',
    ONEZONE_IA: 'IA',
    INTELLIGENT_TIERING: 'STANDARD',
    GLACIER: 'ARCHIVE',
    GLACIER_IR: 'ARCHIVE',
    DEEP_ARCHIVE: 'ARCHIVE',
  },
  enabled: true,
};

const PROVIDERS = {
  aliyun_oss: ALIYUN,
  tencent_cos: TENCENT,
  aws_s3: AWS,
};

const ALIASES = {
  aliyun: 'aliyun_oss',
  aliyunoss: 'aliyun_oss',
  aliyun_oss: 'aliyun_oss',
  oss: 'aliyun_oss',
  阿里云: 'aliyun_oss',
  阿里云oss: 'aliyun_oss',
  cos: 'tencent_cos',
  tencent: 'tencent_cos',
  tencentcos: 'tencent_cos',
  tencent_cos: 'tencent_cos',
  腾讯云: 'tencent_cos',
  腾讯云cos: 'tencent_cos',
  aws: 'aws_s3',
  s3: 'aws_s3',
  amazons3: 'aws_s3',
  aws_s3: 'aws_s3',
  亚马逊: 'aws_s3',
  amazons3服务: 'aws_s3',
};

export function resolveProviderId(value) {
  if (value === null || value === undefined) {
    return DEFAULT_PROVIDER;
  }
  const raw = String(value).trim().toLowerCase();
  if (!raw) {
    return DEFAULT_PROVIDER;
  }
  const normalized = raw.replace(/[\s_-]/g, '');
  if (PROVIDERS[raw]) {
    return raw;
  }
  const alias = ALIASES[raw] || ALIASES[normalized];
  return alias || DEFAULT_PROVIDER;
}

export function getProvider(id) {
  const key = resolveProviderId(id);
  return PROVIDERS[key] || PROVIDERS[DEFAULT_PROVIDER];
}

export function listProviders(options) {
  const includeDisabled = !!(options && options.includeDisabled);
  return PROVIDER_IDS.map((id) => PROVIDERS[id]).filter((p) => includeDisabled || p.enabled);
}

export function providerCapabilities(id) {
  return getProvider(id).capabilities;
}

export function providerRegions(id) {
  return getProvider(id).regions;
}

export function providerCredentialFields(id) {
  return getProvider(id).credentialFields;
}

export function providerEndpointTemplate(id, secure) {
  const templates = getProvider(id).endpointTemplates;
  return secure === false ? templates.insecure : templates.secure;
}

export function providerAccelerateTemplate(id) {
  return getProvider(id).endpointTemplates.accelerate || '';
}

export function isProviderEnabled(id) {
  return getProvider(id).enabled !== false;
}

export function isRegionValid(id, region) {
  const target = String(region || '').trim();
  if (!target) {
    return false;
  }
  return providerRegions(id).some((item) => item.id === target);
}

export function unifyStorageClass(id, value) {
  const map = getProvider(id).storageClassMap || {};
  return map[String(value || '')] || '';
}

export default {
  DEFAULT_PROVIDER,
  PROVIDER_IDS,
  resolveProviderId,
  getProvider,
  listProviders,
  providerCapabilities,
  providerRegions,
  providerCredentialFields,
  providerEndpointTemplate,
  providerAccelerateTemplate,
  isProviderEnabled,
  isRegionValid,
  unifyStorageClass,
};