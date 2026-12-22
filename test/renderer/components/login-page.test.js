import { describe, it, expect, beforeEach } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import { createRouter, createWebHashHistory } from 'vue-router';
import LoginPage from '@renderer/pages/LoginPage.vue';
import { useAuthStore } from '@renderer/stores/auth.js';
import { createRendererI18n } from '@renderer/i18n/index.js';
import * as SecureStore from '@renderer/services/secure-store.js';

// 临时凭证（STS）勾选状态在「保存后再次使用」时的恢复语义：
// 记住秘钥回填 / AK 历史使用 / 一键导入 三条路径都必须恢复勾选。

function mountLogin(pinia) {
  const router = createRouter({
    history: createWebHashHistory(),
    routes: [
      { path: '/', component: { template: '<div/>' } },
      { path: '/files', component: { template: '<div/>' } },
    ],
  });
  return mount(LoginPage, {
    global: { plugins: [pinia, createRendererI18n('zh-CN'), router] },
  });
}

function tempChecked(wrapper) {
  return wrapper.find('[data-testid="login-temp-credential"] input[type="checkbox"]').element.checked;
}

beforeEach(() => {
  localStorage.clear();
  SecureStore.resetDekCache();
  globalThis.__testSafeStorage = true;
  delete globalThis.__testOssFail;
});

describe('LoginPage：临时凭证勾选恢复', () => {
  it('记住秘钥回填：stoken 有值时勾选保持（保存后再次进入登录页）', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const auth = useAuthStore();
    auth.remember({
      id: 'STS.example',
      secret: 'secret-1',
      stoken: 'token-1',
      region: 'oss-cn-hangzhou',
      provider: 'aliyun_oss',
    });

    const wrapper = mountLogin(pinia);
    await flushPromises();

    expect(tempChecked(wrapper)).toBe(true);
    expect(wrapper.find('[data-testid="login-stoken"]').element.value).toBe('token-1');
    wrapper.unmount();
  });

  it('记住秘钥回填：非临时凭证不误勾', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const auth = useAuthStore();
    auth.remember({
      id: 'LTAI.example',
      secret: 'secret-2',
      region: 'oss-cn-hangzhou',
      provider: 'aliyun_oss',
    });

    const wrapper = mountLogin(pinia);
    await flushPromises();

    expect(tempChecked(wrapper)).toBe(false);
    wrapper.unmount();
  });

  it('记住秘钥回填：服务商切换导致 stoken 清空时勾选为否', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const auth = useAuthStore();
    // 记住的是阿里云临时凭证
    auth.remember({
      id: 'STS.example',
      secret: 'secret-3',
      stoken: 'token-3',
      provider: 'aliyun_oss',
    });
    // 但当前服务商偏好是腾讯云 → stoken 应被清除，勾选不得误恢复
    localStorage.setItem('auth-provider', 'tencent_cos');

    const wrapper = mountLogin(pinia);
    await flushPromises();

    expect(tempChecked(wrapper)).toBe(false);
    // 腾讯云未勾选临时凭证时 STS 输入框隐藏，若显示则必须为空
    const stokenInput = wrapper.find('[data-testid="login-stoken"]');
    if (stokenInput.exists()) {
      expect(stokenInput.element.value).toBe('');
    }
    wrapper.unmount();
  });

  it('AK 历史使用：临时凭证条目回填后勾选恢复', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const auth = useAuthStore();
    auth.addHistory({
      id: 'STS.hist',
      secret: 'secret-4',
      stoken: 'token-4',
      region: 'oss-cn-hangzhou',
      provider: 'aliyun_oss',
    });

    const wrapper = mountLogin(pinia);
    await flushPromises();

    await wrapper.find('[data-testid="login-histories"]').trigger('click');
    await flushPromises();
    await wrapper.find('[data-testid="akh-use"]').trigger('click');
    await flushPromises();

    expect(tempChecked(wrapper)).toBe(true);
    expect(wrapper.find('[data-testid="login-stoken"]').element.value).toBe('token-4');
    wrapper.unmount();
  });
});