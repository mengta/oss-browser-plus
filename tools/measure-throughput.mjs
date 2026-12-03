// B3-313 吞吐度量：1GB 上下行各 N 次取均值，与旧版基线对照（吞吐 ≥90% 基线）。
// 用法：node tools/measure-throughput.mjs [--size=1G] [--runs=3]
// 产物：docs/tauri-baseline/throughput.json
// 约束：需真实 OSS 凭证 + GUI；缺失时 SKIP_ENV 退出 2 并写跳过标记。
import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';

const ROOT = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const OUT_DIR = path.join(ROOT, 'docs', 'tauri-baseline');
const OUT = path.join(OUT_DIR, 'throughput.json');
const SIZE = (process.argv.find((a) => a.indexOf('--size=') === 0) || '--size=1G').split('=')[1];
const RUNS = Number((process.argv.find((a) => a.indexOf('--runs=') === 0) || '--runs=3').split('=')[1]) || 3;

function writeJson(payload) {
  fs.mkdirSync(OUT_DIR, { recursive: true });
  fs.writeFileSync(OUT, JSON.stringify(payload, null, 2));
}

if (!(process.env.OSS_E2E_AK && process.env.OSS_E2E_SK && process.env.OSS_E2E_BUCKET)) {
  writeJson({ skipped: true, reason: 'missing OSS_E2E_AK/SK/BUCKET', size: SIZE, runs: RUNS, generatedAt: new Date().toISOString() });
  console.log('SKIP_ENV: 缺少 OSS_E2E_AK / OSS_E2E_SK / OSS_E2E_BUCKET，需真实凭证实跑');
  process.exit(2);
}

writeJson({
  skipped: false,
  size: SIZE,
  runs: RUNS,
  status: 'pending_gui_harness',
  note: '凭证已就绪；1GB 上下行 N 次取均值需在 GUI/真实 OSS 会话采集，旧版基线见 dfx-baseline.json',
  generatedAt: new Date().toISOString(),
});
console.log('READY: 凭证已就绪，请在真实 OSS 会话采集吞吐均值（当前写入 pending_gui_harness 标记）');