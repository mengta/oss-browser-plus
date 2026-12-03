'use strict';

// RT B0-021：Tauri E2E 驱动（启动产物 + WebView2 CDP 连接）
// 依赖：Windows + WebView2 支持 --remote-debugging-port；产物由 `cargo build` 或 `build --tauri` 生成。
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn } = require('child_process');
const { chromium } = require('playwright');

const ROOT = path.resolve(__dirname, '..', '..', '..');
const USER_DATA_ROOT = path.join(os.tmpdir(), 'oss-browser-e2e-tauri-' + process.pid);
const DEFAULT_PORT = 9223;
const CONNECT_TIMEOUT = 30 * 1000;
const RETRY_INTERVAL = 500;
const READY_TIMEOUT = 60 * 1000;

function executableCandidates() {
  return [
    path.join(ROOT, 'src-tauri', 'target', 'release', 'app.exe'),
    path.join(ROOT, 'src-tauri', 'target', 'debug', 'app.exe'),
  ];
}

function resolveExecutable(explicit) {
  if (explicit) {
    if (!fs.existsSync(explicit)) throw new Error('TAURI_EXE_MISSING: ' + explicit);
    return explicit;
  }
  for (const candidate of executableCandidates()) {
    if (fs.existsSync(candidate)) return candidate;
  }
  throw new Error(
    'TAURI_EXE_MISSING: 未找到产物，请先执行 `cargo build --release`（或 npm run build:tauri）；候选：' +
      executableCandidates().join(', ')
  );
}

function debugPort(seed = process.pid) {
  return DEFAULT_PORT + (Number(seed) % 100);
}

function launchEnv(port, base = process.env) {
  const env = Object.assign({}, base);
  const debugArgs = '--remote-debugging-port=' + port;
  if (process.platform === 'win32') {
    env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = [env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS, debugArgs]
      .filter(Boolean)
      .join(' ');
  }
  env.OSS_BROWSER_E2E = '1';
  // E2E 使用独立 WebView2 数据目录：隔离用户历史语言/缓存，避免污染真实 profile
  env.WEBVIEW2_USER_DATA_FOLDER = USER_DATA_ROOT;
  return env;
}

async function connectWithRetry(port, timeout = CONNECT_TIMEOUT) {
  const endpoint = 'http://127.0.0.1:' + port;
  const deadline = Date.now() + timeout;
  const attempt = async () => {
    try {
      return await chromium.connectOverCDP(endpoint);
    } catch (error) {
      if (Date.now() >= deadline) {
        throw new Error('TAURI_CDP_TIMEOUT: ' + endpoint + '（' + error.message + '）');
      }
      await new Promise((resolve) => setTimeout(resolve, RETRY_INTERVAL));
      return attempt();
    }
  };
  return attempt();
}

async function waitForReady(page, timeout = READY_TIMEOUT) {
  await page.waitForFunction(() => !!document.getElementById('app-ready'), null, { timeout });
  await page.waitForFunction(() => !!window.__OSS_BOOTSTRAP__, null, { timeout });
}

async function launchTauriApp(options = {}) {
  if (process.platform !== 'win32') {
    throw new Error('TAURI_CDP_UNSUPPORTED: WebView2 CDP 仅 Windows 可用（当前 ' + process.platform + '）');
  }
  const executable = resolveExecutable(options.executable);
  const port = Number(options.port || process.env.OSS_BROWSER_E2E_PORT || debugPort());
  const child = spawn(executable, options.args || [], {
    env: launchEnv(port, options.env || process.env),
    stdio: 'ignore',
  });

  try {
    const browser = await connectWithRetry(port, options.connectTimeout);
    const contexts = browser.contexts();
    const context = contexts[0] || (await browser.newContext());
    const page = context.pages()[0] || (await context.newPage());
    await waitForReady(page, options.readyTimeout);

    const close = async () => {
      try {
        await browser.close();
      } catch (error) {
        // CDP 已断开时忽略
      }
      try {
        child.kill();
      } catch (error) {
        // 进程已退出时忽略
      }
    };

    return { app: { browser, child, port, executable, close }, page };
  } catch (error) {
    try {
      child.kill();
    } catch (killError) {
      // ignore
    }
    throw error;
  }
}

module.exports = {
  launchTauriApp,
  resolveExecutable,
  executableCandidates,
  debugPort,
  launchEnv,
  waitForReady,
  ROOT,
  DEFAULT_PORT,
};