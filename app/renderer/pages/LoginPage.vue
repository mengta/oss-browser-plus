<template>
  <div class="login-page" data-testid="vue-login-page">
    <LoginBrandPanel />

    <section class="login-panel" data-testid="login-panel">
      <div class="login-card">
        <header class="login-card-head">
          <h2 class="login-card-title" data-testid="login-form-title">{{ t('login.form.title') }}</h2>
          <div class="login-provider" data-testid="login-provider">
            <span class="lp-label">{{ t('login.provider') }}</span>
            <span class="lp-value">
              <svg
                class="lp-aliyun"
                viewBox="0 0 1024 1024"
                width="14"
                height="14"
                role="img"
                :aria-label="t('login.provider.aliyun')"
                data-testid="login-provider-logo"
              >
                <path d="M512 64a448 448 0 1 1 0 896A448 448 0 0 1 512 64z" fill="#FF6A00" />
                <path
                  d="M324.8 602.624a26.752 26.752 0 0 1-21.312-25.92v-142.72a27.712 27.712 0 0 1 21.376-25.984l132.416-28.672 13.952-56.896H317.312a97.6 97.6 0 0 0-98.24 96.96v169.344c0.384 54.08 44.16 97.856 98.24 98.176h153.92l-13.888-56.512-132.544-27.776zM710.4 322.432c54.016 0.128 97.92 43.584 98.56 97.6v170.176a98.368 98.368 0 0 1-98.56 98.048H555.328l14.08-56.832 132.608-28.736a27.84 27.84 0 0 0 21.376-25.92v-142.72a26.88 26.88 0 0 0-21.376-25.984l-132.544-28.8-14.08-56.832zM570.368 497.92v13.952H457.28v-13.952h113.088z"
                  fill="#FFFFFF"
                />
              </svg>
              {{ t('login.provider.aliyun') }}
            </span>
          </div>
        </header>

        <LoginModeTabs v-model="loginMode" />

        <CredentialForm
          v-if="loginMode === 'ak'"
          ref="credentialForm"
          v-model="item"
          :endpoint-type="eptplType"
          :remember="remember"
          :keep-logged-in="keepLoggedIn"
          :secure="secure"
          @update:endpoint-type="eptplType = $event"
          @update:remember="remember = $event"
          @update:keep-logged-in="keepLoggedIn = $event"
          @update:secure="secure = $event"
          @input-change="dismissLoginError"
          @submit="onSubmit"
        >
          <template #footer>
            <div class="login-actions">
              <button
                type="button"
                class="login-submit"
                :disabled="loading"
                data-testid="login-submit"
                @click="onSubmit"
              >
                {{ loading ? t('logining') : t('auth.login') }}
              </button>
              <button
                type="button"
                class="login-btn"
                data-testid="login-histories"
                @click="historiesOpen = true"
              >
                {{ t('auth.akHistories') }}
                <span v-if="auth.histories.length" class="login-badge">{{ auth.histories.length }}</span>
              </button>
              <button
                type="button"
                class="login-btn login-btn-import"
                data-testid="login-import"
                @click="importOpen = true"
              >
                {{ t('auth.importConfig') }}
              </button>
            </div>
          </template>
        </CredentialForm>

        <AuthTokenForm
          v-else
          :model-value="authToken"
          :info="authTokenInfo"
          @update:model-value="onAuthTokenInput"
          @submit="onTokenSubmit"
        />
      </div>
    </section>

    <BaseModal
      v-if="historiesOpen"
      :visible="true"
      :title="t('auth.akHistories')"
      @close="historiesOpen = false"
    >
      <AkHistoriesPanel @use="onUseHistory" @close="historiesOpen = false" />
    </BaseModal>

    <BaseModal
      v-if="importOpen"
      :visible="true"
      :title="t('auth.importConfig')"
      @close="importOpen = false"
    >
      <ImportConfigPanel @import="onImportConfig" @close="importOpen = false" />
    </BaseModal>
  </div>
</template>

<script setup>
import { reactive, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { useRouter } from 'vue-router';

import LoginBrandPanel from '../components/business/auth/LoginBrandPanel.vue';
import LoginModeTabs from '../components/business/auth/LoginModeTabs.vue';
import CredentialForm from '../components/business/auth/CredentialForm.vue';
import AuthTokenForm from '../components/business/auth/AuthTokenForm.vue';
import AkHistoriesPanel from '../components/business/auth/AkHistoriesPanel.vue';
import ImportConfigPanel from '../components/business/auth/ImportConfigPanel.vue';
import BaseModal from '../components/base/BaseModal.vue';
import { useAuthStore } from '../stores/auth.js';
import { useToastStore } from '../stores/toast.js';
import { createAuthTokenWriter, decodeAuthToken } from '../services/auth-token.js';
import {
  KEY_REMEMBER,
  KEEP_ME_LOGGED_IN,
  PRIVATE_LINK,
  SHOW_REQUEST_PAY,
  SHOW_SECURE,
} from '../services/constants.js';

const { t } = useI18n();
const router = useRouter();
const auth = useAuthStore();
const toast = useToastStore();

// B1-18：登录页成为唯一入口后，启动即执行一次 load()，
// 以触发 auth-keep / auth-his 的惰性迁移（等价登录页初始化读取语义）。
auth.load();

const remembered = auth.getRemember() || {};
const item = reactive(Object.assign({}, remembered));
const eptplType = ref(remembered.eptplType || 'default');
delete item.eptplType;

const remember = ref(localStorage.getItem(KEY_REMEMBER) === 'YES');
// 等价原 flags.keepLoggedIn / flags.secure（$watch 实时持久化）
const keepLoggedIn = ref((localStorage.getItem(KEEP_ME_LOGGED_IN) || 'YES') === 'YES');
watch(keepLoggedIn, (v) => localStorage.setItem(KEEP_ME_LOGGED_IN, v ? 'YES' : 'NO'));
const secure = ref(localStorage.getItem(SHOW_SECURE) || 'YES');
const credentialForm = ref(null);
const loading = ref(false);

// 登录失败提示：长驻 60s，输入内容变化时立即消失
const LOGIN_ERROR_TTL = 60000;
const loginErrorToastId = ref(null);
function showLoginError(code, message, requestId) {
  if (loginErrorToastId.value != null) {
    toast.remove(loginErrorToastId.value);
  }
  const suffix = requestId ? ' [requestId: ' + requestId + ']' : '';
  loginErrorToastId.value = toast.push(code + ':' + message + suffix, 'danger', LOGIN_ERROR_TTL);
}
// 输入/登录方式变化时不再立即移除，而是将错误提示重置为 3s 后消失（全站统一）。
function dismissLoginError() {
  if (loginErrorToastId.value != null) {
    toast.shrinkErrors(3000);
  }
}

// AK 历史 / 一键导入弹窗（等价原 loginCtrl 的 showHistories / showImportConfig）
const historiesOpen = ref(false);
const importOpen = ref(false);

function onUseHistory(h) {
  if (h && h.cname) {
    eptplType.value = 'cname';
  }
  Object.assign(item, h);
  item.desc = (h && h.desc) || '';
  if (credentialForm.value) {
    credentialForm.value.applyExternal(item);
  }
  historiesOpen.value = false;
}

function onImportConfig(cfg) {
  const next = Object.assign({}, cfg);
  if (next.eptpl) {
    eptplType.value = 'customize';
    item.eptpl = next.eptpl;
    delete next.eptpl;
  }
  Object.assign(item, next);
  if (credentialForm.value) {
    credentialForm.value.applyExternal(item);
  }
  importOpen.value = false;
  onSubmit();
}

// 授权码登录态（原 Angular loginCtrl 的 item.authToken / authTokenInfo 语义）
// gtab 持久化等价原 $scope.$watch('gtab')：localStorage 'gtag'，'1'=AK登录 '2'=授权码
const loginMode = ref(localStorage.getItem('gtab') === '2' ? 'token' : 'ak');
watch(loginMode, (v) => localStorage.setItem('gtab', v === 'token' ? '2' : '1'));
const authToken = ref(auth.authToken || '');
const authTokenInfo = ref(authToken.value ? decodeAuthToken(authToken.value) : null);
const tokenWriter = createAuthTokenWriter();

// 任意表单/授权码输入变化即清除登录失败提示
watch(item, dismissLoginError, { deep: true });
watch(authToken, dismissLoginError);
watch(loginMode, dismissLoginError);

function onAuthTokenInput(value) {
  authToken.value = value || '';
  tokenWriter.schedule(authToken.value);
  authTokenInfo.value = decodeAuthToken(authToken.value);
}

async function onTokenSubmit() {
  if (!authTokenInfo.value || loading.value) {
    return;
  }
  dismissLoginError();
  loading.value = true;
  localStorage.removeItem(PRIVATE_LINK);
  toast.push(t('logining'), 'info', 1000);
  try {
    const tokenPayload = Object.assign({}, authTokenInfo.value);
    tokenPayload.requestpaystatus = localStorage.getItem(SHOW_REQUEST_PAY) || 'NO';
    await auth.login(tokenPayload);
    if (auth.listBucketsDenied) localStorage.setItem('oss-buckets-denied', '1');
    toast.push(t('login.successfully'), 'success', 1000);
    await router.replace('/');
    goToFilesPage();
  } catch (err) {
    const code = (err && err.code) || (auth.lastError && auth.lastError.code) || 'Error';
    const message = (err && err.message) || (auth.lastError && auth.lastError.message) || '';
    const requestId = (err && err.requestId) || '';
    showLoginError(code, message, requestId);
  } finally {
    loading.value = false;
  }
}

function normalizePayload() {
  const data = Object.assign({}, item);
  delete data.osspath_isdir;
  delete data.requestpaystatus;
  data.osspath = data.osspath || '';
  if (data.secret) {
    data.secret = String(data.secret).trim();
  }
  data.secure = localStorage.getItem(SHOW_SECURE) || 'YES';
  data.requestpaystatus = localStorage.getItem(SHOW_REQUEST_PAY) || 'NO';
  delete data.authToken;
  delete data.securityToken;
  if (String(data.id || '').indexOf('STS.') !== 0) {
    delete data.stoken;
  }
  return data;
}

// B1-18：登录成功后凭证已落盘，切回 Angular 文件页（#vue-app 随 state 切走而隐藏）。
function goToFilesPage() {
  if (typeof window === 'undefined' || !window.location) {
    return;
  }
  const ua = (window.navigator && window.navigator.userAgent) || '';
  if (ua.indexOf('jsdom') !== -1) {
    return;
  }
  window.location.hash = '#!/';
  window.location.reload();
}

async function onSubmit() {
  if (loading.value) {
    return;
  }
  dismissLoginError();
  // 等价原 form1.$valid 校验（必填/协议前缀/oss:// 前缀/区域必选）
  if (credentialForm.value && credentialForm.value.validate() === false) {
    return;
  }
  loading.value = true;
  localStorage.setItem(KEY_REMEMBER, remember.value ? 'YES' : 'NO');
  if (eptplType.value === 'privateLink') {
    localStorage.setItem(PRIVATE_LINK, item.privateLink || '');
  } else {
    localStorage.removeItem(PRIVATE_LINK);
  }

  const data = normalizePayload();
  toast.push(t('logining'), 'info', 1000);

  try {
    await auth.login(data, { remember: remember.value });
    if (auth.listBucketsDenied) localStorage.setItem('oss-buckets-denied', '1');
    // 等价原登录成功回调：非 {region} 模板端点时从 eptpl 提取 region 回写
    if (!data.region && String(data.eptpl || '').indexOf('{region}') === -1) {
      const matched = String(data.eptpl || '').match(/https?:\/\/(\S*)\.aliyuncs\.com/);
      if (matched) {
        data.region = matched[1].replace('-internal', '');
        auth.saveToAuthInfo({ region: data.region });
      }
    }
    toast.push(t('login.successfully'), 'success', 1000);
    await router.replace('/');
    goToFilesPage();
  } catch (err) {
    const code = (err && err.code) || (auth.lastError && auth.lastError.code) || 'Error';
    const message = (err && err.message) || (auth.lastError && auth.lastError.message) || '';
    const requestId = (err && err.requestId) || '';
    showLoginError(code, message, requestId);
  } finally {
    loading.value = false;
  }
}
</script>

<style scoped>
.login-page {
  display: flex;
  align-items: stretch;
  height: calc(100vh - var(--vsc-titlebar-h, 35px) - var(--vsc-statusbar-h, 22px));
  overflow: hidden;
  max-width: none;
  margin: 0;
  padding: 0;
}


/* 右侧表单区：卡片居中，填满剩余空间 */
.login-panel {
  flex: 1 1 auto;
  min-width: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 32px;
  overflow-y: auto;
  background: var(--vsc-bg-elevated);
}
.login-card {
  width: 100%;
  max-width: 470px;
  padding: 24px;
  background: var(--vsc-bg);
  border: 1px solid var(--vsc-border);
  border-radius: 2px;
  box-shadow: 0 10px 28px rgba(0, 0, 0, 0.22);
}
.login-card-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 16px;
}
.login-card-title {
  margin: 0;
  font-size: 16px;
  font-weight: 600;
  color: var(--vsc-fg);
}
.login-provider {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--vsc-fg-muted);
}
.lp-label {
  color: var(--vsc-fg-dim);
}
.lp-value {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 2px 8px;
  border: 1px solid var(--vsc-border);
  border-radius: 2px;
  background: var(--vsc-bg-elevated);
  color: var(--vsc-fg);
}
.lp-aliyun {
  width: 14px;
  height: 14px;
  display: inline-block;
  flex: 0 0 auto;
}


.login-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  padding-left: 0;
  margin-top: 2px;
}
.login-submit {
  flex: 1 1 100%;
  padding: 7px 24px;
  border: 1px solid var(--vsc-accent);
  background: var(--vsc-accent);
  color: var(--vsc-on-accent);
  border-radius: 2px;
  cursor: pointer;
}
.login-submit[disabled] {
  opacity: 0.6;
  cursor: not-allowed;
}
.login-btn {
  flex: 1 1 auto;
  margin-left: 0;
  padding: 6px 12px;
  border: 1px solid var(--vsc-border);
  background: var(--vsc-btn-bg);
  color: var(--vsc-btn-fg);
  border-radius: 2px;
  cursor: pointer;
}
.login-btn:hover {
  background: var(--vsc-btn-bg-hover);
}
.login-btn-import {
  border-color: var(--vsc-success);
  color: var(--vsc-success);
}
.login-badge {
  display: inline-block;
  min-width: 16px;
  padding: 1px 5px;
  margin-left: 4px;
  border-radius: 2px;
  background: var(--vsc-fg-dim);
  color: var(--vsc-on-accent);
  font-size: 11px;
  text-align: center;
}

/* 窄窗口：品牌区自身折叠（见 LoginBrandPanel），表单全宽 */
@media (max-width: 900px) {
  .login-page {
    flex-direction: column;
  }
  .login-panel {
    padding: 20px 16px;
  }
  .login-card {
    padding: 18px;
  }
}
</style>