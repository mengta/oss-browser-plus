#!/usr/bin/env node
// B5-506：版本三处一致校验（package.json.version == tauri.conf.json.version == Cargo [workspace.package].version）。
import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';

const ROOT = path.dirname(path.dirname(fileURLToPath(import.meta.url)));

function cargoWorkspaceVersion() {
  const text = fs.readFileSync(path.join(ROOT, 'src-tauri', 'Cargo.toml'), 'utf8');
  const section = text.split('[workspace.package]')[1] || '';
  const match = /version\s*=\s*"([^"]+)"/.exec(section);
  return match ? match[1] : null;
}

const pkg = JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8')).version;
const tauri = JSON.parse(fs.readFileSync(path.join(ROOT, 'src-tauri', 'tauri.conf.json'), 'utf8'))
  .version;
const workspace = cargoWorkspaceVersion();

console.log(JSON.stringify({ pkg, tauri, cargoWorkspace: workspace }));
if (!pkg || pkg !== tauri || pkg !== workspace) {
  console.error('VERSION_MISMATCH');
  process.exit(1);
}
console.log('PASS: version sync OK');