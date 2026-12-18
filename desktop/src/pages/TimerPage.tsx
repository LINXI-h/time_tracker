/**
 * 计时页：环形进度 + 滚动大时钟 + 项目 / 模式 / 间隔（或倒计时时长）配置 + 开始 / 暂停 / 停止。
 * 读数平滑：status 每 250ms 推送一次，期间用 performance.now() 插值（上限 1.5s，防止假读数）。
 */
import { useEffect, useMemo, useState } from 'react';
import { GlassButton } from '../components/GlassButton';
import { GlassSelect } from '../components/GlassSelect';
import { IconArrowRight, IconPause, IconPlay, IconPlus, IconStop } from '../components/Icons';
import { NumberField } from '../components/NumberField';
import { PageHead } from '../components/PageHead';
import { RecordList } from '../components/RecordList';
import { RingProgress } from '../components/RingProgress';
import { RollingText } from '../components/RollingText';
import { Segmented } from '../components/Segmented';
import { TiltCard } from '../components/TiltCard';
import type { ToastItem, Tracker } from '../hooks/useTracker';
import { fmtClock, fmtDur, isActive, isAwaiting, projectMap, projectName } from '../lib/format';
import { clamp, useNow } from '../lib/motion';
import type { Mode, Page } from '../lib/types';

export interface TimerPageProps {
  tracker: Tracker;
  selectedId: number | null;
  onSelect: (id: number) => void;
  onNavigate: (page: Page) => void;
  pushToast: (t: Omit<ToastItem, 'id'>) => void;
}

interface SessionMeta {
  interval: number | null;
  duration: number | null;
}

function readSessionMeta(): SessionMeta | null {
  try {
    const raw = localStorage.getItem('tt.session');
    return raw ? (JSON.parse(raw) as SessionMeta) : null;
  } catch {
    return null;
  }
}

export function TimerPage({ tracker, selectedId, onSelect, onNavigate, pushToast }: TimerPageProps) {
  const { status, statusAt, projects, projectsAll, records, settings, api, ready } = tracker;
  const now = useNow(200);

  const [mode, setMode] = useState<Mode>('count_up');
  const [intervalMin, setIntervalMin] = useState(() => Math.max(1, Math.round(settings.confirm_interval / 60)));
  const [cdH, setCdH] = useState(0);
  const [cdM, setCdM] = useState(25);
  const [cdS, setCdS] = useState(0);
  const [busy, setBusy] = useState(false);
  const [meta, setMeta] = useState<SessionMeta | null>(() => readSessionMeta());

  const state = status.state;
  const active = isActive(state);
  const awaiting = isAwaiting(state);
  const running = state === 'running';
  const projectById = useMemo(() => projectMap(projectsAll), [projectsAll]);

  // 默认选中第一个项目
  useEffect(() => {
    if (!ready) return;
    if (selectedId != null && projects.some((p) => p.id === selectedId)) return;
    if (projects.length > 0) onSelect(projects[0].id);
  }, [ready, projects, selectedId, onSelect]);

  // 空闲时，确认间隔跟随设置里的默认值（例如在设置页改过之后回到计时页）
  useEffect(() => {
    if (!active && settings.confirm_interval > 0) {
      setIntervalMin(Math.max(1, Math.round(settings.confirm_interval / 60)));
    }
  }, [settings.confirm_interval, active]);

  // 会话结束清理本地元数据
  useEffect(() => {
    if (state === 'idle') {
      localStorage.removeItem('tt.session');
      setMeta(null);
    }
  }, [state]);

  const activeProjectId = active ? status.project_id : (projects.find((p) => p.id === selectedId)?.id ?? projects[0]?.id ?? null);
  const activeMode: Mode = active ? status.mode : mode;
  const selectedProject = projects.find((p) => p.id === activeProjectId) ?? null;

  // ---- 平滑读数 ----
  const delta = running ? clamp((now - statusAt) / 1000, 0, 1.5) : 0;
  const seg = status.seg_elapsed + delta;
  const total = status.total_elapsed + delta;
  const remaining = activeMode === 'count_down' ? Math.max(0, status.remaining - delta) : 0;

  const effectiveInterval = meta?.interval ?? settings.confirm_interval;
  const cdTotal = cdH * 3600 + cdM * 60 + cdS;
  const effectiveDuration = meta?.duration ?? (activeMode === 'count_down' ? status.remaining + status.seg_elapsed : 0);

  const progress =
    activeMode === 'count_up'
      ? clamp(seg / Math.max(1, effectiveInterval), 0, 1)
      : clamp(seg / Math.max(1, effectiveDuration || seg + remaining), 0, 1);

  // 确认弹窗剩余秒数（墙钟 deadline）
  const confirmRemaining = awaiting ? Math.max(0, status.deadline - Date.now() / 1000) : 0;

  // ---- 大时钟文案 ----
  let clockText: string;
  if (state === 'idle') {
    clockText = fmtClock(mode === 'count_up' ? 0 : cdTotal);
  } else if (activeMode === 'count_down') {
    const shown = awaiting ? status.remaining : remaining;
    clockText = fmtClock(Math.ceil(Math.max(0, shown) - 1e-6));
  } else {
    clockText = fmtClock(total);
  }

  const tone: 'accent' | 'cyan' | 'warn' | 'pink' = awaiting
    ? 'pink'
    : state === 'paused' || state === 'suspended'
      ? 'warn'
      : activeMode === 'count_down'
        ? 'cyan'
        : 'accent';

  const statusText =
    state === 'idle'
      ? '准备就绪 · 选择项目后开始'
      : state === 'running'
        ? `正在计时 · ${projectName(projectById, activeProjectId)}`
        : state === 'paused'
          ? '已暂停 · 点击继续恢复计时'
          : state === 'suspended'
            ? '系统休眠中 · 唤醒后会请求确认'
            : `待确认 · 请在上方弹窗中做出选择（剩余 ${Math.ceil(confirmRemaining)} 秒）`;

  const run = async (fn: () => Promise<unknown>, errTitle: string) => {
    if (busy) return;
    setBusy(true);
    try {
      await fn();
      tracker.refreshSoon();
    } catch (e) {
      pushToast({ kind: 'error', title: errTitle, message: e instanceof Error ? e.message : String(e) });
    } finally {
      setBusy(false);
    }
  };

  const start = () => {
    if (activeProjectId == null) return;
    if (mode === 'count_down') {
      if (cdTotal <= 0) {
        pushToast({ kind: 'warn', title: '请设置倒计时时长', message: '倒计时必须大于 0 秒。' });
        return;
      }
      const nextMeta = { interval: null, duration: cdTotal };
      localStorage.setItem('tt.session', JSON.stringify(nextMeta));
      setMeta(nextMeta);
      void run(() => api.invoke('start_countdown', activeProjectId, cdTotal), '无法开始倒计时');
    } else {
      const iv = Math.max(1, Math.round(intervalMin));
      const nextMeta = { interval: iv * 60, duration: null };
      localStorage.setItem('tt.session', JSON.stringify(nextMeta));
      setMeta(nextMeta);
      void run(() => api.invoke('start_countup', activeProjectId, iv * 60), '无法开始计时');
    }
  };

  const pause = () => run(() => api.invoke('pause'), '暂停失败');
  const resume = () => run(() => api.invoke('resume'), '继续失败');
  const stop = () => run(() => api.invoke('stop'), '停止失败');

  const projectOptions = projects.map((p) => ({ value: p.id, label: p.name, color: p.color, hint: p.note || undefined }));
  const quickCountdown: Array<[string, number]> = [
    ['15 分', 15],
    ['25 分', 25],
    ['45 分', 45],
    ['1 小时', 60],
  ];

  return (
    <div className="page-body">
      <PageHead title="计时" sub="确认过的时间才计入统计；同一时刻只计一个项目。">
        {active && (
          <span className={`pill ${awaiting ? 'pill--pink' : state === 'paused' ? 'pill--warn' : 'pill--ok'}`}>
            <i className="pill__dot" />
            {statusText}
          </span>
        )}
      </PageHead>

      <div className="timer-grid">
        {/* ---------- 左：环形主视觉 ---------- */}
        <div className="riser" style={{ '--i': 0 } as React.CSSProperties}>
          <TiltCard className="timer-hero" maxTilt={3}>
            <div className="timer-hero__top">
              <span className={`timer-hero__chip timer-hero__chip--${tone}`}>
                <i className="pill__dot" />
                {activeMode === 'count_up' ? '正计时' : '倒计时'}
              </span>
              <span className="timer-hero__top-right">{selectedProject ? projectName(projectById, activeProjectId) : '未选择项目'}</span>
            </div>
            <RingProgress value={active ? progress : mode === 'count_up' ? 0 : 1} tone={tone} size={286} pulse={awaiting} dim={!active}>
              <div className="timer-clock">
                <RollingText text={clockText} className="timer-clock__digits" />
              </div>
              <div className="timer-clock__label">
                {activeMode === 'count_up' ? '累计有效时长' : state === 'idle' ? '倒计时时长' : '剩余时间'}
              </div>
            </RingProgress>
            <div className="timer-hero__foot">
              {activeMode === 'count_up' ? (
                <>
                  <span>
                    本段 <b>{fmtClock(seg)}</b> / 间隔 <b>{fmtClock(effectiveInterval)}</b>
                  </span>
                  <span>
                    已确认段累计 <b>{fmtClock(Math.max(0, total - seg))}</b>
                  </span>
                </>
              ) : (
                <>
                  <span>
                    本段已计 <b>{fmtClock(seg)}</b> / 总时长 <b>{fmtClock(effectiveDuration || cdTotal)}</b>
                  </span>
                  <span>
                    倒计时结束将自动计入统计
                  </span>
                </>
              )}
            </div>
          </TiltCard>
        </div>

        {/* ---------- 右：配置 / 控制 ---------- */}
        <div className="riser" style={{ '--i': 1 } as React.CSSProperties}>
          <TiltCard className="timer-panel" maxTilt={3}>
            <div className="field">
              <div className="field__label">
                <span>当前项目</span>
                <button type="button" className="link-btn" onClick={() => onNavigate('projects')}>
                  管理项目 <IconArrowRight size={13} />
                </button>
              </div>
              {projects.length === 0 ? (
                <div className="empty-inline empty-inline--action">
                  <span>还没有项目，先创建一个才能开始计时。</span>
                  <GlassButton variant="soft" size="sm" icon={<IconPlus size={15} />} onClick={() => onNavigate('projects')}>
                    去新建项目
                  </GlassButton>
                </div>
              ) : (
                <GlassSelect
                  value={activeProjectId}
                  options={projectOptions}
                  onChange={onSelect}
                  disabled={active}
                  ariaLabel="当前项目"
                  leading={
                    selectedProject ? (
                      <span className="select__avatar" style={{ background: `linear-gradient(135deg, ${selectedProject.color}, rgba(255,255,255,0.12))` }}>
                        {selectedProject.name.slice(0, 1)}
                      </span>
                    ) : undefined
                  }
                />
              )}
            </div>

            <div className="field">
              <div className="field__label">
                <span>计时模式</span>
              </div>
              <Segmented<Mode>
                ariaLabel="计时模式"
                value={activeMode}
                onChange={(v) => !active && setMode(v)}
                options={[
                  { value: 'count_up', label: '正计时' },
                  { value: 'count_down', label: '倒计时' },
                ]}
              />
              {active && <p className="field__hint">计时进行中，模式与时长已锁定。</p>}
            </div>

            {!active && activeMode === 'count_up' && (
              <div className="field field--row">
                <div className="field__label field__label--stack">
                  <span>确认间隔</span>
                  <small>每计满这个时长会弹出确认，由你决定是否继续</small>
                </div>
                <NumberField value={intervalMin} onChange={setIntervalMin} min={1} max={720} suffix="分钟" width={168} ariaLabel="确认间隔（分钟）" />
              </div>
            )}

            {!active && activeMode === 'count_down' && (
              <div className="field">
                <div className="field__label">
                  <span>倒计时时长</span>
                  <div className="chips">
                    {quickCountdown.map(([label, mins]) => (
                      <button
                        key={label}
                        type="button"
                        className={`chip ${cdTotal === mins * 60 ? 'is-active' : ''}`}
                        onClick={() => {
                          setCdH(Math.floor(mins / 60));
                          setCdM(mins % 60);
                          setCdS(0);
                        }}
                      >
                        {label}
                      </button>
                    ))}
                  </div>
                </div>
                <div className="hms-inputs">
                  <NumberField value={cdH} onChange={setCdH} min={0} max={23} suffix="时" ariaLabel="小时" />
                  <NumberField value={cdM} onChange={setCdM} min={0} max={59} suffix="分" ariaLabel="分钟" />
                  <NumberField value={cdS} onChange={setCdS} min={0} max={59} suffix="秒" ariaLabel="秒" />
                </div>
                {cdTotal <= 0 && <p className="field__hint field__hint--warn">倒计时必须大于 0 秒。</p>}
              </div>
            )}

            {active && (
              <div className="session-facts">
                <div className="session-facts__item">
                  <span>本次累计</span>
                  <b>{fmtDur(total)}</b>
                </div>
                <div className="session-facts__item">
                  <span>当前段</span>
                  <b>{fmtDur(seg)}</b>
                </div>
                <div className="session-facts__item">
                  <span>{activeMode === 'count_up' ? '确认间隔' : '倒计时时长'}</span>
                  <b>{fmtDur(activeMode === 'count_up' ? effectiveInterval : effectiveDuration || 0)}</b>
                </div>
              </div>
            )}

            <div className="timer-actions">
              {state === 'idle' && (
                <GlassButton variant="primary" size="lg" icon={<IconPlay size={19} />} disabled={!ready || busy || projects.length === 0} onClick={start} className="timer-actions__main">
                  开始计时
                </GlassButton>
              )}
              {state === 'running' && (
                <>
                  <GlassButton variant="secondary" size="lg" icon={<IconPause size={19} />} disabled={busy} onClick={pause} className="timer-actions__main">
                    暂停
                  </GlassButton>
                  <GlassButton variant="danger" size="lg" icon={<IconStop size={18} />} disabled={busy} onClick={stop}>
                    停止
                  </GlassButton>
                </>
              )}
              {state === 'paused' && (
                <>
                  <GlassButton variant="primary" size="lg" icon={<IconPlay size={19} />} disabled={busy} onClick={resume} className="timer-actions__main">
                    继续
                  </GlassButton>
                  <GlassButton variant="danger" size="lg" icon={<IconStop size={18} />} disabled={busy} onClick={stop}>
                    停止
                  </GlassButton>
                </>
              )}
              {awaiting && (
                <div className="timer-actions__waiting">
                  <span className="timer-actions__pulse" aria-hidden="true" />
                  请在上方弹窗中选择「继续」或「停止」…
                </div>
              )}
              {state === 'suspended' && <div className="timer-actions__waiting">系统即将休眠，计时已暂停，唤醒后会请求确认。</div>}
            </div>

            {state === 'idle' && (
              <p className="timer-panel__note">
                {activeMode === 'count_up'
                  ? '开始后每满一个确认间隔会弹出确认；超时未确认将自动停止并标为未确认。'
                  : '倒计时归零后自动计入统计，并弹出结束提醒。'}
              </p>
            )}
          </TiltCard>
        </div>

        {/* ---------- 下：最近记录 ---------- */}
        <div className="riser timer-recent-wrap" style={{ '--i': 2 } as React.CSSProperties}>
          <TiltCard className="timer-recent" maxTilt={2}>
            <div className="card-head">
              <div>
                <h2 className="card-title">最近记录</h2>
                <p className="card-sub">最新完成的 4 条记录</p>
              </div>
              <GlassButton variant="ghost" size="sm" icon={<IconArrowRight size={15} />} onClick={() => onNavigate('projects')}>
                查看全部
              </GlassButton>
            </div>
            <RecordList records={records} projects={projectById} limit={4} />
          </TiltCard>
        </div>
      </div>
    </div>
  );
}