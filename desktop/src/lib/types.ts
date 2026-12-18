/** 与 Rust 核心（timetracker-bridge.exe）JSON 协议对应的类型定义。 */

export type Page = 'timer' | 'projects' | 'overview' | 'settings';
export type Theme = 'dark' | 'light';

export type SessionState =
  | 'idle'
  | 'running'
  | 'paused'
  | 'awaiting_interval'
  | 'awaiting_stop'
  | 'awaiting_resume'
  | 'suspended';

export type Mode = 'count_up' | 'count_down';
export type RecordStatus = 'confirmed' | 'unconfirmed';

export interface SessionStatus {
  state: SessionState;
  project_id: number | null;
  mode: Mode;
  seg_elapsed: number;
  total_elapsed: number;
  remaining: number;
  /** 确认弹窗截止的墙钟时间（秒）；0 表示无截止 */
  deadline: number;
}

export interface Project {
  id: number;
  name: string;
  note: string;
  color: string;
  created_at: number;
  deleted: boolean;
}

export interface TimeRecord {
  id: number;
  project_id: number;
  mode: Mode;
  start_time: number;
  end_time: number;
  duration: number;
  status: RecordStatus;
  source: string;
  created_at: number;
  confirmed_at: number | null;
}

export interface ProjectStats {
  project_id: number;
  today: number;
  week: number;
  month: number;
  total: number;
  unconfirmed_seconds: number;
  unconfirmed_count: number;
}

export interface Overview {
  today: number;
  week: number;
  month: number;
  total: number;
  unconfirmed_seconds: number;
  unconfirmed_count: number;
  projects: ProjectStats[];
}

export interface Settings {
  confirm_interval: number;
  confirm_timeout: number;
  suspend_gap: number;
  sound_enabled: boolean;
  sound_file: string;
  volume: number;
  auto_start: boolean;
  minimize_to_tray: boolean;
}

export type EventKind =
  | 'session_started'
  | 'tick'
  | 'paused'
  | 'resumed'
  | 'confirmation_required'
  | 'stop_confirmation_required'
  | 'resume_confirmation_required'
  | 'countdown_finished'
  | 'session_stopped'
  | 'record_changed'
  | 'recovered';

export interface TrackerEvent {
  kind: EventKind;
  project_id: number | null;
  seg_elapsed: number;
  total_elapsed: number;
  remaining: number;
  deadline: number;
  record_id: number | null;
  reason: string;
  pending_count: number;
}

export interface AppInfo {
  dbPath: string;
  dataDir: string;
  version: string;
  electron?: string;
  platform: string;
  isBrowser?: boolean;
}

export const IDLE_STATUS: SessionStatus = {
  state: 'idle',
  project_id: null,
  mode: 'count_up',
  seg_elapsed: 0,
  total_elapsed: 0,
  remaining: 0,
  deadline: 0,
};

export const DEFAULT_SETTINGS: Settings = {
  confirm_interval: 2400,
  confirm_timeout: 60,
  suspend_gap: 5,
  sound_enabled: true,
  sound_file: '',
  volume: 80,
  auto_start: false,
  minimize_to_tray: true,
};

/** 预览 / 自检截图时用的确认弹窗演示数据 */
export interface ConfirmPreview {
  kind: 'awaiting_interval' | 'awaiting_stop' | 'awaiting_resume';
  seg: number;
  total: number;
  remaining: number;
  timedOut: boolean;
}