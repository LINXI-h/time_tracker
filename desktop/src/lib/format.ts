/** 展示层格式化工具。 */
import type { Mode, Project, SessionState } from './types';

export const pad2 = (n: number) => String(Math.floor(Math.abs(n))).padStart(2, '0');

/** 大时钟：HH:MM:SS（向下取整，避免读数提前跳秒） */
export function fmtClock(sec: number): string {
  const s = Math.max(0, Math.floor(sec + 1e-6));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const r = s % 60;
  return `${pad2(h)}:${pad2(m)}:${pad2(r)}`;
}

/** 统计卡片：紧凑中文时长，如 “2 小时 15 分” “36 秒” */
export function fmtStat(sec: number): string {
  const s = Math.max(0, Math.round(sec));
  if (s === 0) return '0 分';
  if (s < 60) return `${s} 秒`;
  if (s < 3600) return `${Math.floor(s / 60)} 分`;
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  return m > 0 ? `${h} 小时 ${m} 分` : `${h} 小时`;
}

/** 列表 / 提示：更完整的中文时长，如 “1 小时 25 分”“3 分 20 秒” */
export function fmtDur(sec: number): string {
  const s = Math.max(0, Math.round(sec));
  if (s === 0) return '0 分';
  if (s < 60) return `${s} 秒`;
  if (s < 3600) {
    const m = Math.floor(s / 60);
    const r = s % 60;
    return r > 0 ? `${m} 分 ${r} 秒` : `${m} 分`;
  }
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const r = s % 60;
  if (m > 0) return `${h} 小时 ${m} 分`;
  return r > 0 ? `${h} 小时 ${r} 秒` : `${h} 小时`;
}

/** “MM-DD HH:mm”，跨年时带年份 */
export function fmtTime(ts: number): string {
  if (!ts) return '—';
  const d = new Date(ts * 1000);
  const now = new Date();
  const ymd =
    d.getFullYear() === now.getFullYear()
      ? `${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`
      : `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`;
  return `${ymd} ${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
}

/** “YYYY-MM-DD HH:mm:ss” */
export function fmtDateTime(ts: number): string {
  if (!ts) return '—';
  const d = new Date(ts * 1000);
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())} ${pad2(d.getHours())}:${pad2(d.getMinutes())}:${pad2(d.getSeconds())}`;
}

export function fmtHM(ts: number): string {
  const d = new Date(ts * 1000);
  return `${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
}

export const MODE_LABEL: Record<Mode, string> = {
  count_up: '正计时',
  count_down: '倒计时',
};

export const SOURCE_LABEL: Record<string, string> = {
  interval: '周期确认',
  manual_stop: '手动停止',
  countdown_finish: '倒计时结束',
  stop_confirm: '倒计时中途停止',
  sleep: '休眠恢复',
  recovery: '异常退出恢复',
  timeout: '确认超时',
  declined: '未确认',
};

export function sourceLabel(source: string): string {
  return SOURCE_LABEL[source] ?? source;
}

export const STATE_LABEL: Record<SessionState, string> = {
  idle: '空闲',
  running: '计时中',
  paused: '已暂停',
  awaiting_interval: '待确认',
  awaiting_stop: '待确认',
  awaiting_resume: '待确认',
  suspended: '系统休眠中',
};

export function stateLabel(state: SessionState): string {
  return STATE_LABEL[state] ?? state;
}

export function isAwaiting(state: SessionState): boolean {
  return state === 'awaiting_interval' || state === 'awaiting_stop' || state === 'awaiting_resume';
}

export function isActive(state: SessionState): boolean {
  return state !== 'idle';
}

export function projectMap(projects: Project[]): Map<number, Project> {
  return new Map(projects.map((p) => [p.id, p]));
}

export function projectName(map: Map<number, Project>, id: number | null | undefined): string {
  if (id == null) return '未知项目';
  return map.get(id)?.name ?? `#${id}`;
}

export function projectColor(map: Map<number, Project>, id: number | null | undefined): string {
  if (id == null) return '#8b95ff';
  return map.get(id)?.color || '#8b95ff';
}

/** 把 #rrggbb 转成 rgba(r,g,b,a) 字符串，非法颜色回退到默认紫蓝 */
export function hexToRgba(hex: string, alpha: number): string {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  const v = m ? parseInt(m[1], 16) : 0x8b95ff;
  return `rgba(${(v >> 16) & 255}, ${(v >> 8) & 255}, ${v & 255}, ${alpha})`;
}

/** 把秒数拆成 时/分/秒 三个整数 */
export function splitHMS(sec: number): { h: number; m: number; s: number } {
  const t = Math.max(0, Math.floor(sec));
  return { h: Math.floor(t / 3600), m: Math.floor((t % 3600) / 60), s: t % 60 };
}