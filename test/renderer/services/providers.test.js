import { describe, it, expect } from 'vitest';
import {
  DEFAULT_PROVIDER,
  PROVIDER_IDS,
  getProvider,
  listProviders,
  providerCapabilities,
  providerCredentialFields,
  providerEndpointTemplate,
  providerRegions,
  resolveProviderId,
  isProviderEnabled,
  isRegionValid,
  unifyStorageClass,
} from '@renderer/services/providers.js';
import { regions as ossRegions } from '@renderer/services/constants.js';
import { REGIONS as dataRegions } from '@renderer/services/const-data.js';

describe('providers registry', () => {
  it(' exposes three providers with default aliyun', () => {
    expect(DEFAULT_PROVIDER).toBe('aliyun_oss');
    expect(PROVIDER_IDS).toEqual(['aliyun_oss', 'tencent_cos', 'aws_s3']);
    expect(listProviders().map((p) => p.id)).toEqual(PROVIDER_IDS);
    expect(isProviderEnabled('tencent_cos')).toBe(true);
    expect(isProviderEnabled('aws_s3')).toBe(true);
  });

  it('resolves aliases and falls back to aliyun', () => {
    expect(resolveProviderId('cos')).toBe('tencent_cos');
    expect(resolveProviderId('腾讯云')).toBe('tencent_cos');
    expect(resolveProviderId('s3')).toBe('aws_s3');
    expect(resolveProviderId('aws')).toBe('aws_s3');
    expect(resolveProviderId('unknown')).toBe('aliyun_oss');
    expect(getProvider(null).id).toBe('aliyun_oss');
  });

  it('covers overseas regions for cos and s3', () => {
    expect(providerRegions('tencent_cos').some((r) => r.id === 'ap-singapore')).toBe(true);
    expect(providerRegions('aws_s3').some((r) => r.id === 'eu-west-1')).toBe(true);
    expect(providerRegions('aws_s3').some((r) => r.id === 'us-east-1')).toBe(true);
    expect(isRegionValid('tencent_cos', 'ap-guangzhou')).toBe(true);
    expect(isRegionValid('tencent_cos', 'us-east-1')).toBe(false);
  });

  it('exposes credential labels and endpoint templates', () => {
    expect(providerCredentialFields('aliyun_oss').id).toBe('AccessKeyId');
    expect(providerCredentialFields('tencent_cos').id).toBe('SecretId');
    expect(providerCredentialFields('aws_s3').id).toBe('Access Key ID');
    expect(providerEndpointTemplate('aliyun_oss', true)).toBe('https://{region}.aliyuncs.com');
    expect(providerEndpointTemplate('tencent_cos', true)).toBe(
      'https://cos.{region}.myqcloud.com'
    );
    expect(providerEndpointTemplate('aws_s3', true)).toBe(
      'https://s3.{region}.amazonaws.com'
    );
  });

  it('keeps capability matrix aligned with backend', () => {
    const oss = providerCapabilities('aliyun_oss');
    expect(oss.symlink && oss.imageProcess && oss.privateLink).toBe(true);
    const cos = providerCapabilities('tencent_cos');
    expect(cos.sts).toBe(true);
    expect(cos.requestPayer || cos.transferAccelerate || cos.customDomain || cos.symlink).toBe(
      false
    );
    const s3 = providerCapabilities('aws_s3');
    expect(s3.sts && s3.requestPayer && s3.transferAccelerate && s3.customDomain).toBe(true);
    expect(s3.symlink).toBe(false);
  });

  it('unifies storage classes across providers', () => {
    expect(unifyStorageClass('tencent_cos', 'ARCHIVE')).toBe('ARCHIVE');
    expect(unifyStorageClass('aws_s3', 'GLACIER')).toBe('ARCHIVE');
    expect(unifyStorageClass('aws_s3', 'STANDARD_IA')).toBe('IA');
    expect(unifyStorageClass('aliyun_oss', 'Archive')).toBe('ARCHIVE');
  });

  it('constants forward the oss region registry unchanged', () => {
    expect(ossRegions.map((r) => r.id)).toEqual(providerRegions('aliyun_oss').map((r) => r.id));
    expect(dataRegions.map((r) => r.id)).toEqual(ossRegions.map((r) => r.id));
  });
});