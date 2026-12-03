// B3-313 长稳：默认 8h / 200 任务（可 --hours=1 缩短版）。1h 版内存增长 ≤30% 且任务状态一致。
// 用法：node tools/soak-transfer.mjs [--hours=1] [--tasks=200]
// 产物：docs/tauri-baseline/soak.json
// 约束：需真实 OSS 凭证 + GUI；缺失时 SKIP_ENV 退出 2 并写跳过标记。
import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';

const ROOT = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const OUT_DIR = path.join(ROOT, 'docs', 'tauri-baseline');
const OUT = path.join(OUT_DIR, 'soak.json');
const HOURS = Number((process.argv.find((a) => a.indexOf('--hours=') === 0) || '--hours=8').split('=')[1]) || 8;
const TASKS = Number((process.argv.find((a) => a.indexOf('--tasks=') === 0) || '--tasks=200').split('=')[1]) || 200;

function writeJson(payload) {
  fs.mkdirSync(OUT_DIR, { recursive: true });
  fs.writeFileSync(OUT, JSON.stringify(payload, null, 2));
}

if (!(process.env.OSS_E2E_AK && process.env.OSS_E2E_SK && process.env.OSS_E2E_BUCKET)) {
  writeJson({ skipped: true, reason: 'missing OSS_E2E_AK/SK/BUCKET', hours: HOURS, tasks: TASKS, generatedAt: new Date().toISOString() });
  console.log('SKIP_ENV: 缺少 OSS_E2E_AK / OSS_E2E_SK / OSS_E2E_BUCKET，需真实凭证实跑');
  process.exit(2);
}

writeJson({
  skipped: false,
  hours: HOURS,
  tasks: TASKS,
  status: 'pending_gui_harness',
  note: '凭证已就绪；长稳内存增长与任务一致性需在 GUI/真实 OSS 会话按小时采样',
  generatedAt: new Date().toISOString(),
});
console.log('READY: 凭证已就绪，请在真实 OSS 会话执行长稳采样（当前写入 pending_gui_harness 标记）');