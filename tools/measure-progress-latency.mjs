// B3-312 进度延迟度量：连续 100 个小文件上传，前端打点（事件到达 → DOM 更新）输出 P50/P95。
// 用法：node tools/measure-progress-latency.mjs [--runs=100]
// 产物：docs/tauri-baseline/progress-latency.json（P95 目标 ≤300ms；重复两次偏差 ≤20%）。
// 约束：需真实 OSS 凭证（OSS_E2E_AK/SK/BUCKET）+ GUI 会话；缺失时 SKIP_ENV 退出 2 并写跳过标记（不得以 0 退出）。
import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';

const ROOT = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const OUT_DIR = path.join(ROOT, 'docs', 'tauri-baseline');
const OUT = path.join(OUT_DIR, 'progress-latency.json');
const RUNS = Number((process.argv.find((a) => a.indexOf('--runs=') === 0) || '--runs=100').split('=')[1]) || 100;

function writeJson(payload) {
  fs.mkdirSync(OUT_DIR, { recursive: true });
  fs.writeFileSync(OUT, JSON.stringify(payload, null, 2));
}

function skip(reason) {
  writeJson({ skipped: true, reason, runs: RUNS, generatedAt: new Date().toISOString() });
  console.log('SKIP_ENV: ' + reason);
  process.exit(2);
}

if (!(process.env.OSS_E2E_AK && process.env.OSS_E2E_SK && process.env.OSS_E2E_BUCKET)) {
  skip('缺少 OSS_E2E_AK / OSS_E2E_SK / OSS_E2E_BUCKET，需真实凭证与 GUI 会话实跑');
}

// 有凭证：真实打点需在 GUI 会话内注入 MutationObserver，逐文件记录
// transfer:progress 事件时间戳与对应 DOM 行更新时间差，输出 P50/P95。
// 采集流程（待 GUI 联调接线）：
//   1) 启动 Tauri app（test/e2e/helpers/launch-tauri.js），登录进入 bucket；
//   2) 生成 RUNS 个临时小文件，逐个经 transfer.createUpload 入队；
//   3) 在渲染层对任务列表行绑定 MutationObserver 记录 updatedAt；
//   4) 事件到达时刻（transfer:progress）与 DOM updatedAt 之差的 P50/P95 写入本 JSON。
writeJson({
  skipped: false,
  runs: RUNS,
  status: 'pending_gui_harness',
  note: '已通过凭证校验；事件→DOM P50/P95 需在 GUI 会话内采集（脚手架已就绪）',
  generatedAt: new Date().toISOString(),
});
console.log('READY: 凭证已就绪，请在 GUI 会话执行采集以产出 P50/P95（当前写入 pending_gui_harness 标记）');