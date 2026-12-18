/**
 * 应用数据层：包装桥接协议，维护状态快照、事件流、Toast 与“倒计时结束”通知。
 *  - status 由主进程每 250ms 推送一次；statusAt 记录接收时刻，页面据此平滑插值；
 *  - 只读数据（项目 / 记录 / 统计 / 设置）在事件到来后防抖刷新（120ms），避免事件风暴。
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import { getApi } from '../lib/api';
import { fmtDur } from '../lib/format';
import {
  DEFAULT_SETTINGS,
  IDLE_STATUS,
  type AppInfo,
  type Overview,
  type Project,
  type SessionStatus,
  type Settings,
  type TimeRecord,
  type TrackerEvent,
} from '../lib/types';

export interface ToastItem {
  id: number;
  kind: 'info' | 'success' | 'warn' | 'error';
  title: string;
  message?: string;
  /** 自动消失时间（ms），默认 4200 */
  duration?: number;
}

export interface CountdownNotice {
  id: number;
  projectId: number | null;
  total: number;
}

const EMPTY_OVERVIEW: Overview = {
  today: 0,
  week: 0,
  month: 0,
  total: 0,
  unconfirmed_seconds: 0,
  unconfirmed_count: 0,
  projects: [],
};

export function useTracker() {
  const api = getApi();
  const [status, setStatus] = useState<SessionStatus>(IDLE_STATUS);
  const [statusAt, setStatusAt] = useState(() => performance.now());
  const [projects, setProjects] = useState<Project[]>([]);
  const [projectsAll, setProjectsAll] = useState<Project[]>([]);
  const [records, setRecords] = useState<TimeRecord[]>([]);
  const [overview, setOverview] = useState<Overview>(EMPTY_OVERVIEW);
  const [settings, setSettings] = useState<Settings>(DEFAULT_SETTINGS);
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [ready, setReady] = useState(false);
  const [fatal, setFatal] = useState<string | null>(null);
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const [countdownNotice, setCountdownNotice] = useState<CountdownNotice | null>(null);

  const aliveRef = useRef(true);
  const refreshTimer = useRef<number | null>(null);
  const toastSeq = useRef(1);
  const noticeSeq = useRef(1);

  const dismissToast = useCallback((id: number) => {
    setToasts((list) => list.filter((t) => t.id !== id));
  }, []);

  const pushToast = useCallback((t: Omit<ToastItem, 'id'>) => {
    const id = toastSeq.current++;
    setToasts((list) => [...list.slice(-3), { ...t, id }]);
  }, []);

  // 只读快照刷新（全部走桥接，Rust 核心是唯一事实来源）
  const refresh = useCallback(async () => {
    try {
      const [st, ps, all, rec, ov, se] = await Promise.all([
        api.invoke<SessionStatus>('status'),
        api.invoke<Project[]>('projects'),
        api.invoke<Project[]>('projects_all'),
        api.invoke<TimeRecord[]>('records', 'all', 'all'),
        api.invoke<Overview>('overview'),
        api.invoke<Settings>('settings'),
      ]);
      if (!aliveRef.current) return;
      setStatus(st);
      setStatusAt(performance.now());
      setProjects(ps);
      setProjectsAll(all);
      setRecords(rec);
      setOverview(ov);
      setSettings(se);
    } catch (e) {
      console.error('[tracker] refresh failed', e);
    }
  }, [api]);

  const refreshSoon = useCallback(() => {
    if (refreshTimer.current != null) return;
    refreshTimer.current = window.setTimeout(() => {
      refreshTimer.current = null;
      void refresh();
    }, 120);
  }, [refresh]);

  useEffect(() => {
    aliveRef.current = true;
    void refresh().finally(() => {
      if (aliveRef.current) setReady(true);
    });
    api.info().then((i) => aliveRef.current && setInfo(i)).catch(() => {});

    const offStatus = api.onStatus((s) => {
      setStatusAt(performance.now());
      setStatus(s);
    });

    const onEvent = (ev: TrackerEvent) => {
      switch (ev.kind) {
        case 'tick':
          return;
        case 'countdown_finished':
          noticeSeq.current += 1;
          setCountdownNotice({ id: noticeSeq.current, projectId: ev.project_id, total: ev.total_elapsed || ev.seg_elapsed });
          refreshSoon();
          return;
        case 'session_stopped':
          if (ev.reason === 'timeout') {
            pushToast({ kind: 'warn', title: '确认超时，已停止计时', message: '这段时间已标为未确认，可在「项目」页补确认。', duration: 6500 });
          } else if (ev.reason === 'declined') {
            pushToast({ kind: 'info', title: '已停止计时', message: '这段时间已标为未确认，可在「项目」页补确认。' });
          } else if (ev.reason === 'manual_stop') {
            pushToast({ kind: 'info', title: '已停止计时', message: '未确认的时间可在「项目」页补确认。' });
          }
          refreshSoon();
          return;
        case 'record_changed':
        case 'session_started':
        case 'paused':
        case 'resumed':
        case 'confirmation_required':
        case 'stop_confirmation_required':
        case 'resume_confirmation_required':
          refreshSoon();
          return;
        case 'recovered':
          pushToast({
            kind: 'warn',
            title: '上次没有正常退出',
            message: `已转为未确认记录（${fmtDur(ev.seg_elapsed)}），可在「项目」页补确认。`,
            duration: 8000,
          });
          refreshSoon();
          return;
        default:
          refreshSoon();
      }
    };

    const offEvent = api.onEvent(onEvent);
    const offFatal = api.onFatal((msg) => setFatal(msg));

    return () => {
      aliveRef.current = false;
      offStatus();
      offEvent();
      offFatal();
      if (refreshTimer.current != null) window.clearTimeout(refreshTimer.current);
    };
  }, [api, refresh, refreshSoon, pushToast]);

  const dismissCountdown = useCallback(() => setCountdownNotice(null), []);

  /** 通知主进程托盘相关偏好 */
  useEffect(() => {
    void api.setPrefs({ minimizeToTray: settings.minimize_to_tray }).catch(() => {});
  }, [api, settings.minimize_to_tray]);

  return {
    api,
    status,
    statusAt,
    projects,
    projectsAll,
    records,
    overview,
    settings,
    info,
    ready,
    fatal,
    toasts,
    pushToast,
    dismissToast,
    countdownNotice,
    dismissCountdown,
    refresh,
    refreshSoon,
    setSettings,
  };
}

export type Tracker = ReturnType<typeof useTracker>;