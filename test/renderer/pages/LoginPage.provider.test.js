import { describe, it, expect, beforeEach } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import { createRouter, createMemoryHistory } from 'vue-router';
import LoginPage from '@renderer/pages/LoginPage.vue';
import { createRendererI18n } from '@renderer/i18n/index.js';

function makeRouter() {
  return createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/login', component: { template: '<div />' } },
      { path: '/', component: { template: '<div />' } },
    ],
  });
}

function mountPage(router) {
  const pinia = createPinia();
  setActivePinia(pinia);
  return mount(LoginPage, {
    global: {
      plugins: [pinia, router, createRendererI18n('zh-CN')],
    },
  });
}

beforeEach(() => {
  localStorage.clear();
  delete globalThis.__testOssFail;
});

describe('LoginPage multi provider', () => {
  it('defaults to aliyun and shows oss credential labels', async () => {
    const wrapper = mountPage(makeRouter());
    await flushPromises();
    expect(wrapper.find('[data-testid="login-provider-select"]').element.value).toBe(
      'aliyun_oss'
    );
    const providerSelect = wrapper.find('[data-testid="login-provider-select"]');
    expect(
      providerSelect.element.options[providerSelect.element.selectedIndex].textContent
    ).toContain('阿里云');
    expect(wrapper.text()).toContain('AccessKeyId');
    expect(wrapper.text()).toContain('AccessKeySecret');
  });

  it('switches to tencent cos with SecretId/SecretKey and overseas regions', async () => {
    const wrapper = mountPage(makeRouter());
    await flushPromises();
    await wrapper.find('[data-testid="login-provider-select"]').setValue('tencent_cos');
    await flushPromises();

    expect(localStorage.getItem('auth-provider')).toBe('tencent_cos');

    expect(wrapper.text()).toContain('SecretId');
    expect(wrapper.text()).toContain('SecretKey');

    const regionOptions = wrapper.findAll('[data-testid="login-region"] option');
    const values = regionOptions.map((option) => option.element.value);
    expect(values).toContain('ap-guangzhou');
    expect(values).toContain('ap-singapore');
  });

  it('switches to aws s3 and shows session token and accelerate capability', async () => {
    const wrapper = mountPage(makeRouter());
    await flushPromises();
    await wrapper.find('[data-testid="login-provider-select"]').setValue('aws_s3');
    await flushPromises();

    expect(localStorage.getItem('auth-provider')).toBe('aws_s3');

    expect(wrapper.text()).toContain('Access Key ID');
    expect(wrapper.find('[data-testid="login-temp-credential"]').exists()).toBe(true);
    expect(wrapper.find('[data-testid="login-accelerate"]').exists()).toBe(true);
    expect(wrapper.find('[data-testid="login-requestpay"]').exists()).toBe(true);

    const values = wrapper
      .findAll('[data-testid="login-region"] option')
      .map((option) => option.element.value);
    expect(values).toContain('us-east-1');
    expect(values).toContain('eu-west-1');
  });

  it('hides unsupported capabilities on cos', async () => {
    const wrapper = mountPage(makeRouter());
    await flushPromises();
    await wrapper.find('[data-testid="login-provider-select"]').setValue('tencent_cos');
    await flushPromises();

    expect(wrapper.find('[data-testid="login-requestpay"]').exists()).toBe(false);
    expect(wrapper.find('[data-testid="login-accelerate"]').exists()).toBe(false);
    expect(wrapper.find('[data-testid="login-cname"]').exists()).toBe(false);
    const endpointModes = wrapper
      .findAll('[data-testid="login-endpoint-type"] option')
      .map((option) => option.element.value);
    expect(endpointModes).toEqual(['default', 'customize']);
  });
});