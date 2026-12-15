import { describe, it, expect, beforeEach } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import { createRouter, createMemoryHistory } from 'vue-router';
import LoginPage from '@renderer/pages/LoginPage.vue';
import ProviderSelect from '@renderer/components/business/auth/ProviderSelect.vue';
import { createRendererI18n } from '@renderer/i18n/index.js';
import { listProviders } from '@renderer/services/providers.js';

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
    // 字段统一后，阿里云也显示临时凭证开关（三家均支持 STS）
    expect(wrapper.find('[data-testid="login-temp-credential"]').exists()).toBe(true);
  });

  it('switches to tencent cos with unified credential labels and overseas regions', async () => {
    const wrapper = mountPage(makeRouter());
    await flushPromises();
    await wrapper.find('[data-testid="login-provider-select"]').setValue('tencent_cos');
    await flushPromises();

    expect(localStorage.getItem('auth-provider')).toBe('tencent_cos');

    // 字段文案三家统一：AccessKeyId / AccessKeySecret / STS Token
    expect(wrapper.text()).toContain('AccessKeyId');
    expect(wrapper.text()).toContain('AccessKeySecret');
    expect(wrapper.find('[data-testid="login-temp-credential"]').exists()).toBe(true);

    // 勾选临时凭证后显示统一文案的 STS Token 输入框
    expect(wrapper.find('[data-testid="login-stoken"]').exists()).toBe(false);
    await wrapper.find('[data-testid="login-temp-credential"] input').setValue(true);
    await flushPromises();
    expect(wrapper.find('[data-testid="login-stoken"]').exists()).toBe(true);
    expect(wrapper.find('[data-testid="login-stoken"]').attributes('placeholder')).toBe('STS Token');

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

    expect(wrapper.text()).toContain('AccessKeyId');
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
// 服务商下拉：收起态与展开项都必须显示品牌图标（原生 select 的 option 无法渲染图标）。
describe('ProviderSelect 下拉展开项品牌图标', () => {
  function mountSelect(modelValue = 'aliyun_oss') {
    return mount(ProviderSelect, {
      props: { modelValue, providers: listProviders() },
      global: { plugins: [createRendererI18n('zh-CN')] },
    });
  }

  it('收起态展示当前服务商图标与名称，并保留原生 select 语义', () => {
    const wrapper = mountSelect();
    const trigger = wrapper.find('[data-testid="login-provider-trigger"]');
    expect(trigger.text()).toContain('阿里云');
    expect(trigger.find('img').attributes('src')).toContain('icons/aliyun.svg');

    const native = wrapper.find('[data-testid="login-provider-select"]');
    expect(native.element.value).toBe('aliyun_oss');
    expect(native.element.options[native.element.selectedIndex].textContent).toContain('阿里云');
    expect(native.attributes('style')).toContain('icons/aliyun.svg');
  });

  it('展开后三个选项均带品牌图标', async () => {
    const wrapper = mountSelect();
    expect(wrapper.find('[data-testid="login-provider-options"]').exists()).toBe(false);

    await wrapper.find('[data-testid="login-provider-trigger"]').trigger('click');
    const options = wrapper.findAll('[data-testid="login-provider-option"]');
    expect(options.length).toBe(3);
    const srcs = options.map((option) => option.find('img').attributes('src')).join(' ');
    expect(srcs).toContain('icons/aliyun.svg');
    expect(srcs).toContain('icons/tencentCloud.svg');
    expect(srcs).toContain('icons/amazon.svg');
  });

  it('点击选项触发 v-model 与 change 并关闭列表', async () => {
    const wrapper = mountSelect();
    await wrapper.find('[data-testid="login-provider-trigger"]').trigger('click');
    await wrapper
      .find('[data-testid="login-provider-option"][data-value="tencent_cos"]')
      .trigger('click');
    await flushPromises();

    expect(wrapper.emitted('update:modelValue')[0]).toEqual(['tencent_cos']);
    expect(wrapper.emitted('change')[0]).toEqual(['tencent_cos']);
    expect(wrapper.find('[data-testid="login-provider-options"]').exists()).toBe(false);
  });
});