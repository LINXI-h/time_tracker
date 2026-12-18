/**
 * 浏览器内存 mock：在 `npm run dev`（非 Electron 环境）下提供一份可交互的假后端，
 * 方便只调界面样式；正式运行始终走 Electron 主进程 + Rust 核心。
 */
import type { TtApi } from './api';
import {
  DEFAULT_SETTINGS,
  type AppInfo,
  type Mode,
  type Overview,
  type Page,
  type Project,
  type ProjectStats,
  type RecordStatus,
  type SessionState,
  type SessionStatus,
  type Settings,
  type Theme,
  type TimeRecord,
  type TrackerEvent,
} from './types';

export function createMockApi(): TtApi {
  const DAY = 86400;
  const nowSec = () => Date.now() / 1000;

  const projects: Project[] = [
    { id: 1, name: '论文写作', note: '第三章 · 实验与结果', color: '#7c8cff', created_at: nowSec() - DAY * 30, deleted: false },
    { id: 2, name: '英语学习', note: '精读 + 听力训练', color: '#5ad8ff', created_at: nowSec() - DAY * 20, deleted: false },
    { id: 3, name: '健身训练', note: '力量训练 · 三分化', color: '#ff6ea9', created_at: nowSec() - DAY * 10, deleted: false },
  ];
  let nextProjectId = 4;
  let nextRecordId = 1;
  const records: TimeRecord[] = [];
  let settings: Settings = { ...DEFAULT_SETTINGS };

  const pushRecord = (pid: number, mode: Mode, start: number, end: number, duration: number, status: RecordStatus, source: string) => {
    const r: TimeRecord = {
      id: nextRecordId++,
      project_id: pid,
      mode,
      start_time: start,
      end_time: end,
      duration,
      status,
      source,
      created_at: nowSec(),
      confirmed_at: status === 'confirmed' ? nowSec() : null,
    };
    records.unshift(r);
    return r;
  };

  const base = nowSec();
  const seed: Array<[number, Mode, number, number, RecordStatus, string]> = [
    [1, 'count_up', 5400, 1500, 'confirmed', 'interval'],
    [1, 'count_up', 3000, 1500, 'confirmed', 'interval'],
    [1, 'count_up', 600, 900, 'confirmed', 'interval'],
    [2, 'count_up', 4200, 1200, 'confirmed', 'interval'],
    [2, 'count_down', 1800, 1200, 'confirmed', 'countdown_finish'],
    [1, 'count_up', 90000, 1800, 'confirmed', 'interval'],
    [1, 'count_up', 176400, 2400, 'confirmed', 'manual_stop'],
    [1, 'count_up', 691200, 3600, 'confirmed', 'interval'],
    [2, 'count_up', 259200, 1800, 'confirmed', 'interval'],
    [3, 'count_up', 172800, 2400, 'confirmed', 'interval'],
    [3, 'count_up', 1036800, 1800, 'confirmed', 'manual_stop'],
  ];
  for (const [pid, mode, ago, dur, status, source] of seed) {
    const end = base - ago;
    pushRecord(pid, mode, end - dur, end, dur, status, source);
  }
  pushRecord(1, 'count_up', base - 600, base - 300, 300, 'unconfirmed', 'interval');
  pushRecord(2, 'count_up', base - 5820, base - 5400, 420, 'unconfirmed', 'interval');

  // ---- 会话状态机（简化版） ----
  let state: SessionState = 'idle';
  let pid: number | null = null;
  let mode: Mode = 'count_up';
  let segBase = 0;
  let totalBase = 0;
  let segStart = 0;
  let interval = settings.confirm_interval;
  let cdDuration = 0;
  let deadline = 0;

  const statusListeners = new Set<(s: SessionStatus) => void>();
  const eventListeners = new Set<(e: TrackerEvent) => void>();

  const emit = (kind: TrackerEvent['kind'], extra: Partial<TrackerEvent> = {}) => {
    const ev: TrackerEvent = {
      kind,
      project_id: pid,
      seg_elapsed: 0,
      total_elapsed: 0,
      remaining: 0,
      deadline: 0,
      record_id: null,
      reason: '',
      pending_count: records.filter((r) => r.status === 'unconfirmed').length,
      ...extra,
    };
    eventListeners.forEach((cb) => cb(ev));
  };

  const segNow = () => (state === 'running' ? segBase + (nowSec() - segStart) : segBase);
  const totalNow = () => (state === 'running' ? totalBase + (nowSec() - segStart) : totalBase);

  const currentStatus = (): SessionStatus => {
    const seg = segNow();
    const total = totalNow();
    let remaining = 0;
    if (mode === 'count_down' && (state === 'running' || state === 'paused')) remaining = Math.max(0, cdDuration - seg);
    if (state === 'awaiting_interval') remaining = Math.max(0, seg - segBase);
    return { state, project_id: pid, mode, seg_elapsed: seg, total_elapsed: total, remaining, deadline };
  };

  const finishSegment = (status: RecordStatus, source: string) => {
    const seg = segNow();
    const start = nowSec() - seg;
    const r = pushRecord(pid!, mode, start, nowSec(), seg, status, source);
    totalBase = 0;
    segBase = 0;
    emit('record_changed', { record_id: r.id });
    return r;
  };

  const stopAll = (reason: string) => {
    state = 'idle';
    pid = null;
    deadline = 0;
    emit('session_stopped', { reason });
  };

  const tick = () => {
    if (state === 'running') {
      const seg = segNow();
      if (mode === 'count_up' && seg >= interval) {
        segBase = seg;
        state = 'awaiting_interval';
        deadline = nowSec() + settings.confirm_timeout;
        emit('confirmation_required', { seg_elapsed: seg, deadline });
      } else if (mode === 'count_down' && seg >= cdDuration) {
        segBase = cdDuration;
        const r = finishSegment('confirmed', 'countdown_finish');
        state = 'idle';
        emit('countdown_finished', { record_id: r.id, total_elapsed: cdDuration });
        stopAll('countdown_finish');
      }
    } else if (state === 'awaiting_interval' && nowSec() > deadline) {
      finishSegment('unconfirmed', 'interval');
      stopAll('timeout');
    }
    statusListeners.forEach((cb) => cb(currentStatus()));
  };
  window.setInterval(tick, 250);

  const overview = (): Overview => {
    const now = new Date();
    const dayStart = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime() / 1000;
    const weekStart = dayStart - ((now.getDay() + 6) % 7) * DAY;
    const monthStart = new Date(now.getFullYear(), now.getMonth(), 1).getTime() / 1000;
    const agg = (list: TimeRecord[]) => {
      let today = 0, week = 0, month = 0, total = 0, un = 0, unc = 0;
      for (const r of list) {
        if (r.status === 'unconfirmed') {
          un += r.duration;
          unc += 1;
          continue;
        }
        total += r.duration;
        if (r.start_time >= monthStart) month += r.duration;
        if (r.start_time >= weekStart) week += r.duration;
        if (r.start_time >= dayStart) today += r.duration;
      }
      return { today, week, month, total, unconfirmed_seconds: un, unconfirmed_count: unc };
    };
    // 与 Rust 核心一致：总统计只包含未删除项目，已删除项目归档的记录不计入
    const active = projects.filter((p) => !p.deleted);
    const activeIds = new Set(active.map((p) => p.id));
    const activeRecords = records.filter((r) => activeIds.has(r.project_id));
    const all = agg(activeRecords);
    const ps: ProjectStats[] = active.map((p) => ({ project_id: p.id, ...agg(records.filter((r) => r.project_id === p.id)) }));
    return { ...all, projects: ps };
  };

  const invoke = async (cmd: string, ...args: Array<string | number>): Promise<unknown> => {
    const [a0, a1, a2] = args;
    switch (cmd) {
      case 'status':
        return currentStatus();
      case 'projects':
        return projects.filter((p) => !p.deleted);
      case 'projects_all':
        return projects;
      case 'records': {
        let list = records.slice();
        if (a0 !== 'all' && a0 !== '' && a0 != null) list = list.filter((r) => r.project_id === Number(a0));
        if (a1 === 'confirmed' || a1 === 'unconfirmed') list = list.filter((r) => r.status === a1);
        return list;
      }
      case 'add_project': {
        const p: Project = { id: nextProjectId++, name: String(a0), note: String(a1 ?? ''), color: String(a2 || '#7c8cff'), created_at: nowSec(), deleted: false };
        projects.push(p);
        emit('record_changed');
        return p;
      }
      case 'rename_project': {
        const p = projects.find((x) => x.id === Number(a0));
        if (p) p.name = String(a1);
        emit('record_changed');
        return null;
      }
      case 'delete_project': {
        const id = Number(a0);
        const keep = a1 === '1' || a1 === 1; // 1 = 仅归档已确认记录；0 = 彻底删除
        const p = projects.find((x) => x.id === id);
        if (p) p.deleted = true;
        for (let i = records.length - 1; i >= 0; i--) {
          const r = records[i];
          if (r.project_id !== id) continue;
          if (!keep || r.status === 'unconfirmed') records.splice(i, 1);
        }
        emit('record_changed');
        return null;
      }
      case 'start_countup':
        pid = Number(a0);
        mode = 'count_up';
        interval = Number(a1) > 0 ? Number(a1) : settings.confirm_interval;
        state = 'running';
        segBase = 0;
        totalBase = 0;
        segStart = nowSec();
        deadline = 0;
        emit('session_started');
        return null;
      case 'start_countdown':
        pid = Number(a0);
        mode = 'count_down';
        cdDuration = Number(a1);
        state = 'running';
        segBase = 0;
        totalBase = 0;
        segStart = nowSec();
        deadline = 0;
        emit('session_started');
        return null;
      case 'pause':
        if (state === 'running') {
          segBase = segNow();
          totalBase = totalNow();
          state = 'paused';
          emit('paused');
        }
        return null;
      case 'resume':
        if (state === 'paused') {
          state = 'running';
          segStart = nowSec();
          emit('resumed');
        }
        return null;
      case 'stop': {
        if (state === 'idle') return null;
        if (state === 'paused' || state === 'running') {
          finishSegment('unconfirmed', 'manual_stop');
        }
        stopAll('manual_stop');
        return null;
      }
      case 'confirm': {
        const yes = a0 === '1' || a0 === 'true';
        if (state === 'awaiting_interval') {
          if (yes) {
            totalBase += segBase;
            segBase = 0;
            segStart = nowSec();
            deadline = 0;
            state = 'running';
            emit('resumed');
          } else {
            stopAll('declined');
          }
        }
        return null;
      }
      case 'confirm_record': {
        const r = records.find((x) => x.id === Number(a0));
        if (r) {
          r.status = 'confirmed';
          r.confirmed_at = nowSec();
        }
        emit('record_changed');
        return null;
      }
      case 'discard_record': {
        const i = records.findIndex((x) => x.id === Number(a0));
        if (i >= 0) records.splice(i, 1);
        emit('record_changed');
        return null;
      }
      case 'overview':
        return overview();
      case 'settings':
        return settings;
      case 'update_settings':
        settings = {
          confirm_interval: Number(a0),
          confirm_timeout: Number(a1),
          suspend_gap: Number(a2),
          sound_enabled: args[3] === '1' || args[3] === 'true',
          sound_file: String(args[4] ?? ''),
          volume: Number(args[5]),
          auto_start: args[6] === '1' || args[6] === 'true',
          minimize_to_tray: args[7] === '1' || args[7] === 'true',
        };
        return null;
      case 'seed_demo':
      case 'shutdown':
        return null;
      default:
        throw new Error(`mock 未实现命令：${cmd}`);
    }
  };

  const api: TtApi = {
    isElectron: false,
    invoke: invoke as TtApi['invoke'],
    info: async (): Promise<AppInfo> => ({ dbPath: '（浏览器预览 · 内存数据）', dataDir: '', version: '0.2.0-preview', platform: 'web', isBrowser: true }),
    exportCsv: async () => ({ canceled: true }),
    pickAudio: async () => null,
    readAudio: async () => null,
    setAutostart: async () => true,
    setThemeChrome: async () => true,
    setPrefs: async () => true,
    hideToTray: async () => true,
    quit: async () => true,
    onStatus: (cb) => {
      statusListeners.add(cb);
      return () => statusListeners.delete(cb);
    },
    onEvent: (cb) => {
      eventListeners.add(cb);
      return () => eventListeners.delete(cb);
    },
    onNavigate: (_cb: (p: Page) => void) => () => {},
    onPreview: (_cb: (p: string | null) => void) => () => {},
    onThemePreview: (_cb: (m: Theme) => void) => () => {},
    onFatal: (_cb: (m: string) => void) => () => {},
  };
  return api;
}