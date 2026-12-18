// 桥接协议冒烟测试：node scripts/bridge-smoke.mjs
import { spawn } from 'node:child_process';
import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import readline from 'node:readline';

const exe = path.resolve(process.env.TT_BRIDGE || path.join(import.meta.dirname, '..', '..', 'target', 'release', 'timetracker-bridge.exe'));
const db = path.join(mkdtempSync(path.join(tmpdir(), 'tt-bridge-')), 'demo.db');
const proc = spawn(exe, ['--db', db], { stdio: ['pipe', 'pipe', 'inherit'] });

let seq = 0;
const pending = new Map();
const events = [];
const rl = readline.createInterface({ input: proc.stdout });
rl.on('line', (line) => {
  let msg;
  try { msg = JSON.parse(line); } catch { return; }
  if (msg.type === 'response') {
    const p = pending.get(msg.id);
    if (p) { pending.delete(msg.id); msg.ok ? p.resolve(msg.data) : p.reject(new Error(msg.error)); }
  } else if (msg.type === 'event') {
    events.push(msg.event);
    if (events.length <= 4) console.log('EVENT', msg.event.kind, msg.event.reason || '', 'pending=' + msg.event.pending_count);
  } else if (msg.type === 'fatal') {
    console.error('FATAL', msg.error);
    process.exit(1);
  }
});

function call(cmd, ...args) {
  const id = ++seq;
  return new Promise((resolve, reject) => {
    pending.set(id, { resolve, reject });
    proc.stdin.write([id, cmd, ...args.map((a) => String(a).replace(/[\t\r\n]/g, ' '))].join('\t') + '\n');
  });
}
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

try {
  const info = await call('info');
  console.log('info:', JSON.stringify(info));
  let projects = await call('projects');
  let pid;
  if (projects.length === 0) {
    const p = await call('add_project', '桥接测试项目', '来自 smoke test', '#7c8cff');
    pid = p.id;
    console.log('added project', p.id, p.name);
  } else pid = projects[0].id;
  console.log('settings:', JSON.stringify(await call('settings')));
  console.log('overview:', JSON.stringify(await call('overview')).slice(0, 200));
  console.log('records:', (await call('records', 'all', 'all')).length);
  await call('start_countup', pid, 2);
  await sleep(2600);
  const st = await call('status');
  console.log('status after 2.6s:', st.state, 'seg=' + st.seg_elapsed, 'deadline=' + st.deadline);
  await call('confirm', 1);
  await sleep(300);
  console.log('after confirm:', (await call('status')).state);
  await call('stop');
  await sleep(300);
  const after = await call('status');
  console.log('after stop:', after.state);
  console.log('events kinds:', [...new Set(events.map((e) => e.kind))].join(','));
  await call('shutdown');
  await sleep(300);
  console.log('SMOKE OK');
} catch (e) {
  console.error('SMOKE FAIL', e.message);
  process.exitCode = 1;
} finally {
  proc.kill();
}