/** 渲染进程访问后端的统一入口：Electron 下走 preload 暴露的 window.tt，浏览器预览走内存 mock。 */
import type { AppInfo, Page, SessionStatus, Theme, TrackerEvent } from './types';
import { createMockApi } from './mock';

export interface TtApi {
  isElectron: boolean;
  invoke<T = unknown>(cmd: string, ...args: Array<string | number>): Promise<T>;
  info(): Promise<AppInfo>;
  exportCsv(): Promise<{ ok?: boolean; canceled?: boolean; path?: string; error?: string }>;
  pickAudio(): Promise<string | null>;
  readAudio(path: string): Promise<string | null>;
  setAutostart(enabled: boolean): Promise<boolean>;
  setThemeChrome(mode: Theme): Promise<boolean>;
  setPrefs(prefs: { minimizeToTray?: boolean }): Promise<boolean>;
  hideToTray(): Promise<boolean>;
  quit(): Promise<boolean>;
  onStatus(cb: (s: SessionStatus) => void): () => void;
  onEvent(cb: (e: TrackerEvent) => void): () => void;
  onNavigate(cb: (page: Page) => void): () => void;
  onPreview(cb: (p: string | null) => void): () => void;
  onThemePreview(cb: (mode: Theme) => void): () => void;
  onFatal(cb: (msg: string) => void): () => void;
}

declare global {
  interface Window {
    tt?: TtApi;
  }
}

let cached: TtApi | null = null;

export function getApi(): TtApi {
  if (cached) return cached;
  cached = window.tt ?? createMockApi();
  return cached;
}

export function isElectron(): boolean {
  return !!window.tt?.isElectron;
}