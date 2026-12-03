// RT PREP-02：空闲内存采样（Electron 进程组 Working Set，默认 5 分钟）
// 用法：node tools/measure-idle-mem.mjs [--minutes=<n>] [--interval=<sec>] [--json]
//   启动应用 → 等 #app-ready → 每 interval 秒采样一次进程组内存，输出峰值/中位。
import { _electron as electron } from 'playwright';
import { execFileSync } from 'child_process';
import path from 'path';

const ROOT = path.resolve('.');
const args = process.argv.slice(2);
const pickNum = (name, def) => {
  const hit = args.find((a) => a.startsWith(`--${name}=`));
  const value = hit ? Number(hit.slice(name.length + 3)) : NaN;
  return Number.isFinite(value) && value > 0 ? value : def;
};
const MINUTES = pickNum('minutes', 5);
const INTERVAL_SEC = pickNum('interval', 30);
const SAMPLES = Math.floor((MINUTES * 60) / INTERVAL_SEC) + 1;

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

function groupWorkingSetMB(rootPid) {
  if (process.platform === 'win32') {
    const script =
      'Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,WorkingSetSize | ConvertTo-Json -Compress';
    const raw = execFileSync('powershell', ['-NoProfile', '-NonInteractive', '-Command', script], {
      encoding: 'utf8',
      maxBuffer: 32 * 1024 * 1024,
      windowsHide: true,
    });
    const list = JSON.parse(raw || '[]');
    const children = new Map();
    for (const item of list) {
      const parent = item.ParentProcessId;
      if (!children.has(parent)) children.set(parent, []);
      children.get(parent).push(item);
    }
    let total = 0;
    const queue = [rootPid];
    const seen = new Set();
    while (queue.length > 0) {
      const pid = queue.shift();
      if (seen.has(pid)) continue;
      seen.add(pid);
      for (const item of children.get(pid) || []) {
        total += Number(item.WorkingSetSize) || 0;
        queue.push(item.ProcessId);
      }
    }
    return total > 0 ? Math.round(total / 1024 / 1024) : null;
  }
  const raw = execFileSync('ps', ['-o', 'pid=,ppid=,rss=', '-ax'], { encoding: 'utf8' });
  const rows = raw
    .split('\n')
    .map((line) => line.trim().split(/\s+/))
    .filter((parts) => parts.length === 3)
    .map((parts) => ({ pid: Number(parts[0]), ppid: Number(parts[1]), rss: Number(parts[2]) }));
  const children = new Map();
  for (const row of rows) {
    if (!children.has(row.ppid)) children.set(row.ppid, []);
    children.get(row.ppid).push(row);
  }
  let total = 0;
  const queue = [rootPid];
  const seen = new Set();
  while (queue.length > 0) {
    const pid = queue.shift();
    if (seen.has(pid)) continue;
    seen.add(pid);
    for (const item of children.get(pid) || []) {
      total += item.rss;
      queue.push(item.pid);
    }
  }
  return total > 0 ? Math.round(total / 1024) : null;
}

async function main() {
  const env = Object.assign({}, process.env);
  delete env.ELECTRON_RUN_AS_NODE;
  const app = await electron.launch({ args: ['.'], cwd: ROOT, env });
  try {
    const page = await app.firstWindow();
    await page.waitForSelector('#app-ready', { state: 'attached', timeout: 30000 });
    const rootPid = app.process().pid;
    const startedAt = Date.now();
    const samples = [];
    for (let i = 0; i < SAMPLES; i += 1) {
      if (i > 0) await sleep(INTERVAL_SEC * 1000);
      let reportedMB = null;
      try {
        const info = await app.evaluate(async () => process.getProcessMemoryInfo());
        reportedMB = info && info.private ? Math.round(info.private / 1024) : null;
      } catch {
        reportedMB = null;
      }
      samples.push({ t: Math.round((Date.now() - startedAt) / 1000), reportedMB, groupMB: groupWorkingSetMB(rootPid) });
    }
    const groupValues = samples.map((s) => s.groupMB).filter((v) => typeof v === 'number');
    const sorted = groupValues.slice().sort((a, b) => a - b);
    const result = {
      platform: process.platform,
      minutes: MINUTES,
      intervalSec: INTERVAL_SEC,
      samplesCount: samples.length,
      samples,
      peakGroupMB: sorted.length ? sorted[sorted.length - 1] : null,
      medianGroupMB: sorted.length ? sorted[Math.floor(sorted.length / 2)] : null,
      thresholdMB: 150,
      pass: sorted.length ? sorted[Math.floor(sorted.length / 2)] <= 150 : false,
    };
    process.stdout.write(JSON.stringify(result, null, 2) + '\n');
    await app.close();
  } catch (err) {
    await app.close().catch(() => {});
    throw err;
  }
}

main().catch((err) => {
  console.error(err);
  process.exitCode = 1;
});