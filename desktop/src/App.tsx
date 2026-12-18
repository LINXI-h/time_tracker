/**
 * 应用外壳：极光背景 → 侧边栏 + 主区域（自绘标题栏 + 可滚动页面）→ 全局指针光斑 → 弹窗 / Toast 浮层。
 * 页面切换：<div className="page" key={page}> 重新挂载触发淡入 + 轻微缩放（0.98→1，400ms）；
 * 每张卡片外层 .riser 按 --i 依次错峰 36ms 上移 12px 淡入。
 */
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { AuroraBackground } from './components/AuroraBackground';
import { ConfirmModal, type ConfirmInfo, type ConfirmKind } from './components/ConfirmModal';
import { CountdownModal } from './components/CountdownModal';
import { PointerLight } from './components/PointerLight';
import { Sidebar } from './components/Sidebar';
import { TitleBar } from './components/TitleBar';
import { ToastHost } from './components/Toast';
import { useChime } from './hooks/useChime';
import { useTracker, type Tracker } from './hooks/useTracker';
import { isAwaiting, projectMap, projectName } from './lib/format';
import { useNow, useReducedMotion } from './lib/motion';
import type { Page, Theme } from './lib/types';
import { OverviewPage } from './pages/OverviewPage';
import { ProjectsPage } from './pages/ProjectsPage';
import { SettingsPage } from './pages/SettingsPage';
import { TimerPage } from './pages/TimerPage';

const PAGE_TITLE: Record<Page, string> = {
  timer: '计时',
  projects: '项目',
  overview: '总统计',
  settings: '设置',
};

function normalizePage(raw: string): Page {
  return raw === 'projects' || raw === 'overview' || raw === 'settings' ? raw : 'timer';
}

function readTheme(): Theme {
  try {
    return localStorage.getItem('tt.theme') === 'light' ? 'light' : 'dark';
  } catch {
    return 'dark';
  }
}

function readSelected(): number | null {
  try {
    const raw = localStorage.getItem('tt.selProject');
    const n = raw ? Number(raw) : NaN;
    return Number.isFinite(n) ? n : null;
  } catch {
    return null;
  }
}

/** 确认弹窗宿主：只在“待确认”状态或截图预览时渲染；每 200ms 重算剩余秒数。 */
function ConfirmHost({ tracker, preview, onConfirm }: { tracker: Tracker; preview: string | null; onConfirm: (yes: boolean) => void }) {
  const now = useNow(200);
  const { status, settings, projectsAll } = tracker;
  const map = useMemo(() => projectMap(projectsAll), [projectsAll]);

  const remaining = useMemo(() => Math.max(0, status.deadline - Date.now() / 1000), [status.deadline, now]);

  if (preview === 'confirm') {
    return (
      <ConfirmModal
        info={{ kind: 'awaiting_interval', projectName: '论文写作', seg: 2400, total: 3900, remaining: 43, timeout: 60 }}
        onConfirm={() => {}}
      />
    );
  }
  if (!isAwaiting(status.state)) return null;
  const info: ConfirmInfo = {
    kind: status.state as ConfirmKind,
    projectName: projectName(map, status.project_id),
    seg: status.seg_elapsed,
    total: status.total_elapsed,
    remaining,
    timeout: settings.confirm_timeout,
  };
  return <ConfirmModal info={info} onConfirm={onConfirm} />;
}

export default function App() {
  const tracker = useTracker();
  const { api, status, projectsAll, settings, overview, ready, countdownNotice, pushToast } = tracker;
  const reduced = useReducedMotion();

  const [page, setPage] = useState<Page>('timer');
  const [theme, setThemeState] = useState<Theme>(() => readTheme());
  const [selectedId, setSelectedId] = useState<number | null>(() => readSelected());
  const [preview, setPreview] = useState<string | null>(null);
  const scrollRef = useRef<HTMLDivElement>(null);

  const projectById = useMemo(() => projectMap(projectsAll), [projectsAll]);

  // 主题：写入 data-theme + 通知主进程更新标题栏按钮颜色
  const applyTheme = useCallback(
    (mode: Theme, persist: boolean) => {
      setThemeState(mode);
      document.documentElement.dataset.theme = mode;
      if (persist) {
        try {
          localStorage.setItem('tt.theme', mode);
        } catch {
          /* 忽略 */
        }
      }
      void api.setThemeChrome(mode).catch(() => {});
    },
    [api],
  );

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    void api.setThemeChrome(theme).catch(() => {});
    // 仅首次挂载同步一次系统标题栏颜色
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // 系统“减少动画”设置 → 写到 <html data-reduced-motion>
  useEffect(() => {
    document.documentElement.dataset.reducedMotion = reduced ? 'true' : 'false';
  }, [reduced]);

  const navigate = useCallback((next: Page) => {
    setPage(next);
    if (scrollRef.current) scrollRef.current.scrollTop = 0;
  }, []);

  const selectProject = useCallback((id: number) => {
    setSelectedId(id);
    try {
      localStorage.setItem('tt.selProject', String(id));
    } catch {
      /* 忽略 */
    }
  }, []);

  const goTimerWith = useCallback(
    (id: number) => {
      selectProject(id);
      navigate('timer');
    },
    [navigate, selectProject],
  );

  // 主进程指令：托盘 / 截图脚本触发导航、预览与主题切换
  useEffect(() => {
    const offNav = api.onNavigate((p) => navigate(normalizePage(p)));
    const offPreview = api.onPreview((p) => setPreview(p));
    const offTheme = api.onThemePreview((m) => applyTheme(m === 'light' ? 'light' : 'dark', false));
    return () => {
      offNav();
      offPreview();
      offTheme();
    };
  }, [api, navigate, applyTheme]);

  // 确认弹窗待处理期间循环响铃；倒计时结束提醒出现时响一次
  const awaiting = isAwaiting(status.state);
  useChime(api, settings, awaiting && ready && preview == null, countdownNotice ? countdownNotice.id : 0);

  const handleConfirm = useCallback(
    async (yes: boolean) => {
      try {
        await tracker.api.invoke('confirm', yes ? '1' : '0');
        tracker.refreshSoon();
      } catch (e) {
        tracker.pushToast({ kind: 'error', title: '确认失败', message: e instanceof Error ? e.message : String(e) });
      }
    },
    [tracker],
  );

  const noticeProjectName = countdownNotice ? projectName(projectById, countdownNotice.projectId) : '';

  return (
    <div className="app">
      <AuroraBackground />
      <div className="app__shell">
        <Sidebar
          page={page}
          onNavigate={navigate}
          status={status}
          projectName={projectName(projectById, status.project_id)}
          pendingCount={overview.unconfirmed_count}
          ready={ready}
        />
        <main className="main">
          <TitleBar title={PAGE_TITLE[page]} />
          <div className="main__scroll" ref={scrollRef}>
            {tracker.fatal && (
              <div className="fatal-bar" role="alert">
                {tracker.fatal}
              </div>
            )}
            <div className="page" key={page}>
              {page === 'timer' && (
                <TimerPage tracker={tracker} selectedId={selectedId} onSelect={selectProject} onNavigate={navigate} pushToast={pushToast} />
              )}
              {page === 'projects' && <ProjectsPage tracker={tracker} onGoTimer={goTimerWith} onNavigate={navigate} pushToast={pushToast} />}
              {page === 'overview' && <OverviewPage tracker={tracker} onNavigate={navigate} pushToast={pushToast} />}
              {page === 'settings' && (
                <SettingsPage tracker={tracker} theme={theme} onTheme={(t) => applyTheme(t, true)} pushToast={pushToast} />
              )}
            </div>
          </div>
        </main>
      </div>

      <PointerLight />

      <ConfirmHost tracker={tracker} preview={preview} onConfirm={handleConfirm} />

      {preview === 'countdown' ? (
        <CountdownModal notice={{ id: -1, projectId: null, total: 1500 }} projectName="论文写作" onClose={() => setPreview(null)} />
      ) : (
        countdownNotice && <CountdownModal notice={countdownNotice} projectName={noticeProjectName} onClose={tracker.dismissCountdown} />
      )}

      <ToastHost toasts={tracker.toasts} onDismiss={tracker.dismissToast} />
    </div>
  );
}