'use strict';
/**
 * 时间统计 TimeTracker —— Electron 主进程
 *
 * 职责：
 *  1. 启动 Rust 核心桥接进程（timetracker-bridge.exe），转发状态 / 事件；
 *  2. 窗口（Win11 隐藏标题栏 + 原生窗口按钮浮层）、托盘图标与角标、开机自启；
 *  3. 暴露 IPC：tt:invoke / 导出 CSV / 选铃声文件 / 主题联动标题栏；
 *  4. `--shot <目录> [--seed]`：自检截图（逐页 capturePage 后退出）。
 */

const { app, BrowserWindow, ipcMain, Tray, Menu, nativeImage, dialog, session } = require('electron');
const { spawn } = require('node:child_process');
const readline = require('node:readline');
const path = require('node:path');
const fs = require('node:fs');
const zlib = require('node:zlib');

// ---------------------------------------------------------------- 命令行参数
const argv = process.argv.slice(1);
const argValue = (flag) => {
  const i = argv.indexOf(flag);
  return i >= 0 ? argv[i + 1] : undefined;
};
const shotDir = argValue('--shot');
const dbArg = argValue('--db');
const seedDemo = argv.includes('--seed');
const devUrl = process.env.VITE_DEV_SERVER_URL;

const dbPath = dbArg || path.join(process.env.LOCALAPPDATA || app.getPath('userData'), 'TimeTracker', 'timetracker.db');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// ---------------------------------------------------------------- 全局状态
let win = null;
let tray = null;
let bridge = null;
let quitting = false;
let seq = 0;
const pending = new Map();
let lastStatus = { state: 'idle', project_id: null, mode: 'count_up', seg_elapsed: 0, total_elapsed: 0, remaining: 0, deadline: 0 };
let lastStateKey = '';
let pendingCount = 0;
let minimizeToTray = true;
let trayTheme = 'dark';
const POPUP_EVENTS = new Set(['confirmation_required', 'stop_confirmation_required', 'resume_confirmation_required', 'countdown_finished']);

// ---------------------------------------------------------------- 桥接进程
function resolveBridge() {
  const candidates = [
    process.env.TT_BRIDGE,
    path.join(__dirname, '..', '..', 'target', 'release', 'timetracker-bridge.exe'),
    path.join(__dirname, '..', '..', 'target', 'debug', 'timetracker-bridge.exe'),
    process.resourcesPath ? path.join(process.resourcesPath, 'timetracker-bridge.exe') : null,
  ].filter(Boolean);
  return candidates.find((p) => fs.existsSync(p));
}

function startBridge() {
  const exe = resolveBridge();
  if (!exe) {
    dialog.showErrorBox(
      '缺少计时核心',
      '未找到 timetracker-bridge.exe。\n请在 time_tracker 目录执行：\n  cargo build --release --bin timetracker-bridge'
    );
    app.quit();
    return false;
  }
  fs.mkdirSync(path.dirname(dbPath), { recursive: true });
  bridge = spawn(exe, ['--db', dbPath], { stdio: ['pipe', 'pipe', 'pipe'], windowsHide: true });

  const rl = readline.createInterface({ input: bridge.stdout });
  rl.on('line', onBridgeLine);
  bridge.stderr.on('data', (d) => console.error('[bridge]', String(d).trim()));
  bridge.on('exit', (code) => {
    for (const { reject } of pending.values()) reject(new Error('计时核心已退出'));
    pending.clear();
    if (!quitting && win && !win.isDestroyed()) win.webContents.send('tt:fatal', `计时核心已退出（代码 ${code}）`);
  });
  return true;
}

/** 调用桥接命令。参数用制表符拼成一行，返回解析后的 data。 */
function call(cmd, ...args) {
  return new Promise((resolve, reject) => {
    if (!bridge || !bridge.stdin.writable) {
      reject(new Error('计时核心未运行'));
      return;
    }
    const id = ++seq;
    pending.set(id, { resolve, reject });
    const line = [id, cmd, ...args.map((a) => String(a ?? '').replace(/[\t\r\n]/g, ' '))].join('\t');
    bridge.stdin.write(line + '\n');
  });
}

function onBridgeLine(line) {
  let msg;
  try {
    msg = JSON.parse(line);
  } catch {
    return;
  }
  if (msg.type === 'response') {
    const p = pending.get(msg.id);
    if (p) {
      pending.delete(msg.id);
      if (msg.ok) p.resolve(msg.data);
      else p.reject(new Error(msg.error || '操作失败'));
    }
    return;
  }
  if (msg.type === 'status') {
    lastStatus = msg.status;
    if (win && !win.isDestroyed()) win.webContents.send('tt:status', msg.status);
    const key = `${msg.status.state}:${msg.status.project_id ?? ''}`;
    if (key !== lastStateKey) {
      lastStateKey = key;
      refreshTray();
    }
    return;
  }
  if (msg.type === 'event') {
    const ev = msg.event;
    if (ev.kind !== 'tick' && win && !win.isDestroyed()) win.webContents.send('tt:event', ev);
    if (['record_changed', 'recovered', 'session_stopped'].includes(ev.kind)) {
      // 事件的 pending_count 并不总是带值，直接查一次未确认列表最稳。
      call('records', 'all', 'unconfirmed')
        .then((list) => {
          pendingCount = Array.isArray(list) ? list.length : 0;
          refreshTray();
        })
        .catch(() => {});
    } else if (ev.kind !== 'tick') {
      refreshTray();
    }
    if (POPUP_EVENTS.has(ev.kind)) showWindow(true);
    return;
  }
  if (msg.type === 'fatal') {
    dialog.showErrorBox('计时核心启动失败', String(msg.error || '未知错误'));
    app.quit();
  }
}

// ---------------------------------------------------------------- 托盘图标（运行时绘制 PNG，带未确认角标）
function crc32(buf) {
  let c;
  let crc = 0xffffffff;
  for (let n = 0; n < buf.length; n++) {
    c = (crc ^ buf[n]) & 0xff;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    crc = (crc >>> 8) ^ c;
  }
  return (crc ^ 0xffffffff) >>> 0;
}
function pngChunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const td = Buffer.concat([Buffer.from(type, 'ascii'), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(td), 0);
  return Buffer.concat([len, td, crc]);
}
function encodePng(w, h, rgba) {
  const stride = w * 4 + 1;
  const raw = Buffer.alloc(stride * h);
  for (let y = 0; y < h; y++) {
    raw[y * stride] = 0;
    rgba.copy(raw, y * stride + 1, y * w * 4, (y + 1) * w * 4);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0);
  ihdr.writeUInt32BE(h, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    pngChunk('IHDR', ihdr),
    pngChunk('IDAT', zlib.deflateSync(raw)),
    pngChunk('IEND', Buffer.alloc(0)),
  ]);
}

const DIGITS = {
  0: ['111', '101', '101', '101', '111'],
  1: ['010', '110', '010', '010', '111'],
  2: ['111', '001', '111', '100', '111'],
  3: ['111', '001', '111', '001', '111'],
  4: ['101', '101', '111', '001', '001'],
  5: ['111', '100', '111', '001', '111'],
  6: ['111', '100', '111', '101', '111'],
  7: ['111', '001', '001', '001', '001'],
  8: ['111', '101', '111', '101', '111'],
  9: ['111', '101', '111', '001', '111'],
};

/** 在 32×32 的设计空间里绘制托盘图标：圆角渐变底 + 时钟 + 红色数字角标。 */
function makeIconPng(count, size = 32) {
  const rgba = Buffer.alloc(size * size * 4);
  const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
  // 有符号距离：圆角矩形
  const sdRoundRect = (x, y, cx, cy, hw, hh, r) => {
    const qx = Math.abs(x - cx) - (hw - r);
    const qy = Math.abs(y - cy) - (hh - r);
    return Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) + Math.min(Math.max(qx, qy), 0) - r;
  };
  const sdSegment = (x, y, ax, ay, bx, by) => {
    const pax = x - ax, pay = y - ay, bax = bx - ax, bay = by - ay;
    const h = clamp((pax * bax + pay * bay) / (bax * bax + bay * bay), 0, 1);
    return Math.hypot(pax - bax * h, pay - bay * h);
  };
  const badge = count > 0;
  const label = count > 99 ? '99' : String(count);
  const k = 32 / size; // 像素 → 设计单位

  for (let py = 0; py < size; py++) {
    for (let px = 0; px < size; px++) {
      let r = 0, g = 0, b = 0, a = 0;
      // 2×2 超采样抗锯齿
      for (let sy = 0; sy < 2; sy++) {
        for (let sx = 0; sx < 2; sx++) {
          const x = (px + (sx + 0.5) / 2) * k;
          const y = (py + (sy + 0.5) / 2) * k;
          let cr = 0, cg = 0, cb = 0, ca = 0;
          // 1) 圆角方形底板
          const dBase = sdRoundRect(x, y, 16, 16, 14, 14, 8);
          const cBase = clamp(0.5 - dBase, 0, 1);
          if (cBase > 0) {
            const t = clamp((x + y) / 64, 0, 1);
            // #7c8cff → #5ad8ff
            cr = 124 + (90 - 124) * t + 22 * (1 - y / 32);
            cg = 140 + (216 - 140) * t + 22 * (1 - y / 32);
            cb = 255;
            ca = cBase;
          }
          // 2) 时钟
          const dRing = Math.abs(Math.hypot(x - 16, y - 16.5) - 8.2) - 1.15;
          const cRing = clamp(0.5 - dRing, 0, 1);
          const dHand = Math.min(sdSegment(x, y, 16, 16.5, 16, 11.6), sdSegment(x, y, 16, 16.5, 20, 16.5)) - 0.9;
          const cHand = clamp(0.5 - dHand, 0, 1);
          const cClock = Math.max(cRing, cHand);
          if (cClock > 0) {
            cr = cr + (255 - cr) * cClock;
            cg = cg + (255 - cg) * cClock;
            cb = cb + (255 - cb) * cClock;
            ca = Math.max(ca, cClock);
          }
          // 3) 未确认角标
          if (badge) {
            const dRim = Math.hypot(x - 23.5, y - 8.5) - 8.3;
            const cRim = clamp(0.5 - dRim, 0, 1);
            if (cRim > 0) {
              cr = cr + (255 - cr) * cRim;
              cg = cg + (255 - cg) * cRim;
              cb = cb + (255 - cb) * cRim;
              ca = Math.max(ca, cRim);
            }
            const dBadge = Math.hypot(x - 23.5, y - 8.5) - 7.2;
            const cBadge = clamp(0.5 - dBadge, 0, 1);
            if (cBadge > 0) {
              cr = cr + (255 - cr) * cBadge;
              cg = cg + (71 - cg) * cBadge;
              cb = cb + (87 - cb) * cBadge;
              ca = Math.max(ca, cBadge);
            }
            // 数字（3×5 点阵）
            const textW = label.length * 3 + (label.length - 1);
            const ox = 23.5 - textW / 2;
            const oy = 8.5 - 2.5;
            for (let i = 0; i < label.length; i++) {
              const rows = DIGITS[label[i]];
              for (let ry = 0; ry < 5; ry++) {
                for (let rx = 0; rx < 3; rx++) {
                  if (rows[ry][rx] !== '1') continue;
                  const cx = ox + i * 4 + rx + 0.5;
                  const cy = oy + ry + 0.5;
                  const d = Math.max(Math.abs(x - cx) - 0.5, Math.abs(y - cy) - 0.5);
                  const c = clamp(0.5 - d, 0, 1);
                  if (c > 0) {
                    cr = cr + (255 - cr) * c;
                    cg = cg + (255 - cg) * c;
                    cb = cb + (255 - cb) * c;
                  }
                }
              }
            }
          }
          r += cr * ca;
          g += cg * ca;
          b += cb * ca;
          a += ca;
        }
      }
      const i = (py * size + px) * 4;
      const alpha = Math.min(1, a / 4);
      if (alpha > 0.001) {
        rgba[i] = Math.round(clamp(r / a, 0, 255));
        rgba[i + 1] = Math.round(clamp(g / a, 0, 255));
        rgba[i + 2] = Math.round(clamp(b / a, 0, 255));
        rgba[i + 3] = Math.round(alpha * 255);
      }
    }
  }
  return encodePng(size, size, rgba);
}

function trayImage(count) {
  try {
    return nativeImage.createFromBuffer(makeIconPng(count, 32), { scaleFactor: 2 });
  } catch {
    return nativeImage.createEmpty();
  }
}

function refreshTray() {
  if (!tray) return;
  const st = lastStatus.state || 'idle';
  const active = st !== 'idle';
  tray.setImage(trayImage(pendingCount));
  tray.setToolTip(pendingCount > 0 ? `时间统计 · 待确认 ${pendingCount} 条` : '时间统计');
  const menu = Menu.buildFromTemplate([
    { label: '显示主窗口', click: () => showWindow() },
    { type: 'separator' },
    {
      label: st === 'running' ? '暂停计时' : '继续计时',
      enabled: st === 'running' || st === 'paused',
      click: () => call(st === 'running' ? 'pause' : 'resume').catch(() => {}),
    },
    { label: '停止计时', enabled: active, click: () => call('stop').catch(() => {}) },
    { type: 'separator' },
    {
      label: pendingCount > 0 ? `待确认 ${pendingCount} 条 — 去处理` : '暂无待确认',
      enabled: pendingCount > 0,
      click: () => {
        showWindow();
        if (win && !win.isDestroyed()) win.webContents.send('tt:navigate', 'projects');
      },
    },
    { type: 'separator' },
    { label: '退出', click: () => quitApp() },
  ]);
  tray.setContextMenu(menu);
}

function createTray() {
  if (tray) return;
  tray = new Tray(trayImage(pendingCount));
  tray.on('click', () => showWindow());
  refreshTray();
}

// ---------------------------------------------------------------- 窗口
function showWindow(focus = true) {
  if (!win || win.isDestroyed()) return;
  if (win.isMinimized()) win.restore();
  if (!win.isVisible()) win.show();
  if (focus) {
    win.focus();
    win.flashFrame(true);
    setTimeout(() => {
      if (win && !win.isDestroyed()) win.flashFrame(false);
    }, 2500);
  }
}

function createWindow() {
  win = new BrowserWindow({
    width: 1240,
    height: 820,
    minWidth: 1000,
    minHeight: 680,
    show: false,
    title: '时间统计',
    backgroundColor: '#070812',
    icon: nativeImage.createFromBuffer(makeIconPng(0, 64)),
    titleBarStyle: 'hidden',
    titleBarOverlay: { color: '#00000000', symbolColor: '#e8ecff', height: 40 },
    webPreferences: {
      preload: path.join(__dirname, 'preload.cjs'),
      contextIsolation: true,
      nodeIntegration: false,
      backgroundThrottling: false,
      autoplayPolicy: 'no-user-gesture-required',
    },
  });

  win.once('ready-to-show', () => {
    win.show();
    if (shotDir) runShot(shotDir).catch((e) => {
      console.error('[shot] failed', e);
      quitting = true;
      app.quit();
    });
  });

  win.on('close', (e) => {
    if (!quitting && !shotDir && minimizeToTray) {
      e.preventDefault();
      win.hide();
    }
  });
  win.on('closed', () => {
    win = null;
  });
  win.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));

  if (devUrl) win.loadURL(devUrl);
  else win.loadFile(path.join(__dirname, '..', 'dist', 'index.html'));
}

function quitApp() {
  if (quitting) return;
  quitting = true;
  call('shutdown').catch(() => {});
  setTimeout(() => app.quit(), 180);
}

// ---------------------------------------------------------------- 自检截图
async function capture(file) {
  const img = await win.webContents.capturePage();
  fs.writeFileSync(file, img.toPNG());
  console.log('[shot] saved', path.basename(file));
}

async function runShot(dir) {
  fs.mkdirSync(dir, { recursive: true });
  await sleep(1700);
  const pages = [
    ['timer', '01-timer'],
    ['projects', '02-projects'],
    ['overview', '03-overview'],
    ['settings', '04-settings'],
  ];
  for (const [page, name] of pages) {
    win.webContents.send('tt:navigate', page);
    await sleep(1300);
    await capture(path.join(dir, `${name}.png`));
  }
  win.webContents.send('tt:navigate', 'timer');
  await sleep(450);
  win.webContents.send('tt:preview', 'confirm');
  await sleep(900);
  await capture(path.join(dir, '05-confirm-modal.png'));
  win.webContents.send('tt:preview', 'countdown');
  await sleep(900);
  await capture(path.join(dir, '06-countdown-modal.png'));
  win.webContents.send('tt:preview', null);
  await sleep(200);
  win.webContents.send('tt:set-theme-preview', 'light');
  await sleep(1000);
  await capture(path.join(dir, '07-light-timer.png'));
  win.webContents.send('tt:navigate', 'overview');
  await sleep(1300);
  await capture(path.join(dir, '08-light-overview.png'));
  win.webContents.send('tt:set-theme-preview', 'dark');
  await sleep(200);
  quitting = true;
  app.quit();
}

// ---------------------------------------------------------------- CSV 导出
function csvEscape(s) {
  const str = String(s ?? '');
  return /[",\n]/.test(str) ? `"${str.replace(/"/g, '""')}"` : str;
}
function pad2(n) {
  return String(n).padStart(2, '0');
}
function fmtTimeFull(ts) {
  const d = new Date(ts * 1000);
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())} ${pad2(d.getHours())}:${pad2(d.getMinutes())}:${pad2(d.getSeconds())}`;
}
function stamp(ts) {
  const d = new Date(ts * 1000);
  return `${d.getFullYear()}${pad2(d.getMonth() + 1)}${pad2(d.getDate())}_${pad2(d.getHours())}${pad2(d.getMinutes())}${pad2(d.getSeconds())}`;
}
const SOURCE_TEXT = {
  interval: '周期确认',
  manual_stop: '手动停止',
  countdown_finish: '倒计时结束',
  stop_confirm: '倒计时中途停止',
  sleep: '休眠恢复',
  recovery: '异常退出恢复',
};

async function exportCsv() {
  const [records, projects] = await Promise.all([call('records', 'all', 'all'), call('projects_all')]);
  const names = new Map(projects.map((p) => [p.id, p.name]));
  const res = await dialog.showSaveDialog(win, {
    title: '导出 CSV',
    defaultPath: path.join(app.getPath('documents'), `timetracker_export_${stamp(Date.now() / 1000)}.csv`),
    filters: [{ name: 'CSV 表格', extensions: ['csv'] }],
  });
  if (res.canceled || !res.filePath) return { canceled: true };
  let out = '\uFEFF项目,模式,开始,结束,有效秒数,状态,来源\n';
  for (const r of records) {
    out += [
      csvEscape(names.get(r.project_id) || `#${r.project_id}`),
      r.mode === 'count_up' ? '正计时' : '倒计时',
      fmtTimeFull(r.start_time),
      fmtTimeFull(r.end_time),
      r.duration.toFixed(1),
      r.status === 'confirmed' ? '已确认' : '未确认',
      SOURCE_TEXT[r.source] || r.source,
    ].join(',') + '\n';
  }
  fs.writeFileSync(res.filePath, out, 'utf8');
  return { ok: true, path: res.filePath };
}

// ---------------------------------------------------------------- IPC
ipcMain.handle('tt:invoke', (_e, { cmd, args = [] }) => call(cmd, ...args));
ipcMain.handle('tt:info', () => ({
  dbPath,
  dataDir: path.dirname(dbPath),
  version: app.getVersion(),
  electron: process.versions.electron,
  platform: process.platform,
}));
ipcMain.handle('tt:export-csv', () => exportCsv());
ipcMain.handle('tt:pick-audio', async () => {
  const res = await dialog.showOpenDialog(win, {
    title: '选择铃声（WAV）',
    properties: ['openFile'],
    filters: [{ name: 'WAV 音频', extensions: ['wav'] }],
  });
  return res.canceled ? null : res.filePaths[0] || null;
});
ipcMain.handle('tt:read-audio', (_e, filePath) => {
  try {
    if (!filePath || !fs.existsSync(filePath)) return null;
    const buf = fs.readFileSync(filePath);
    if (buf.length > 24 * 1024 * 1024) return null;
    return `data:audio/wav;base64,${buf.toString('base64')}`;
  } catch {
    return null;
  }
});
ipcMain.handle('tt:set-autostart', (_e, enabled) => {
  try {
    app.setLoginItemSettings({
      openAtLogin: !!enabled,
      path: process.execPath,
      args: app.isPackaged ? [] : [path.join(__dirname, '..')],
    });
    return true;
  } catch {
    return false;
  }
});
ipcMain.handle('tt:set-theme', (_e, mode) => {
  trayTheme = mode;
  if (win && !win.isDestroyed()) {
    try {
      win.setTitleBarOverlay({
        color: '#00000000',
        symbolColor: mode === 'light' ? '#1b2140' : '#e8ecff',
        height: 40,
      });
    } catch {
      /* 非 Windows 平台忽略 */
    }
  }
  return true;
});
ipcMain.handle('tt:set-prefs', (_e, prefs) => {
  if (typeof prefs?.minimizeToTray === 'boolean') minimizeToTray = prefs.minimizeToTray;
  return true;
});
ipcMain.handle('tt:hide-to-tray', () => {
  if (win && !win.isDestroyed()) win.hide();
  return true;
});
ipcMain.handle('tt:quit', () => {
  quitApp();
  return true;
});

// ---------------------------------------------------------------- 生命周期
if (!app.requestSingleInstanceLock()) {
  app.quit();
} else {
  app.on('second-instance', () => showWindow());

  app.whenReady().then(async () => {
    if (!startBridge()) return;
    if (seedDemo) {
      try {
        await call('seed_demo');
        const list = await call('records', 'all', 'unconfirmed');
        pendingCount = Array.isArray(list) ? list.length : 0;
      } catch (e) {
        console.error('[seed]', e.message);
      }
    }
    if (!shotDir) createTray();
    createWindow();
  });

  app.on('before-quit', () => {
    quitting = true;
    try {
      if (bridge && bridge.stdin.writable) bridge.stdin.write(`${++seq}\tshutdown\n`);
    } catch {
      /* 忽略 */
    }
  });

  app.on('window-all-closed', () => {
    if (process.platform !== 'darwin' && (quitting || shotDir)) app.quit();
  });
}