/**
 * 设置页：计时与确认 / 铃声与提醒 / 启动与窗口 / 外观（深色·浅色即时切换）。
 * 所有修改先写入本地草稿（dirty），点击“保存设置”才提交给 Rust 核心；外观主题单独即时生效。
 */
import { useEffect, useRef, useState } from 'react';
import { GlassButton } from '../components/GlassButton';
import { IconBell, IconCheck, IconDownload, IconRotate, IconVolume } from '../components/Icons';
import { NumberField } from '../components/NumberField';
import { PageHead } from '../components/PageHead';
import { Skeleton } from '../components/Skeleton';
import { Slider } from '../components/Slider';
import { Switch } from '../components/Switch';
import { TiltCard } from '../components/TiltCard';
import { playSynth } from '../hooks/useChime';
import type { ToastItem, Tracker } from '../hooks/useTracker';
import { clamp } from '../lib/motion';
import type { Settings, Theme } from '../lib/types';

export interface SettingsPageProps {
  tracker: Tracker;
  theme: Theme;
  onTheme: (theme: Theme) => void;
  pushToast: (t: Omit<ToastItem, 'id'>) => void;
}

interface Draft {
  intervalMin: number;
  timeoutSec: number;
  suspendGapSec: number;
  soundEnabled: boolean;
  soundFile: string;
  volume: number;
  autoStart: boolean;
  minimizeToTray: boolean;
}

function fromSettings(s: Settings): Draft {
  return {
    intervalMin: Math.max(1, Math.round(s.confirm_interval / 60)),
    timeoutSec: Math.max(1, Math.round(s.confirm_timeout)),
    suspendGapSec: Number(Math.max(0.5, s.suspend_gap).toFixed(1)),
    soundEnabled: s.sound_enabled,
    soundFile: s.sound_file || '',
    volume: clamp(Math.round(s.volume), 0, 100),
    autoStart: s.auto_start,
    minimizeToTray: s.minimize_to_tray,
  };
}

export function SettingsPage({ tracker, theme, onTheme, pushToast }: SettingsPageProps) {
  const { settings, info, api, ready } = tracker;
  const [draft, setDraft] = useState<Draft | null>(null);
  const [dirty, setDirty] = useState(false);
  const [busy, setBusy] = useState(false);
  const dirtyRef = useRef(false);

  useEffect(() => {
    if (!ready || dirtyRef.current) return;
    setDraft(fromSettings(settings));
  }, [ready, settings]);

  const update = (patch: Partial<Draft>) => {
    dirtyRef.current = true;
    setDirty(true);
    setDraft((d) => (d ? { ...d, ...patch } : d));
  };

  const discard = () => {
    dirtyRef.current = false;
    setDirty(false);
    setDraft(fromSettings(settings));
  };

  const save = async () => {
    if (!draft || busy) return;
    setBusy(true);
    try {
      const interval = Math.max(1, Math.round(draft.intervalMin * 60));
      const timeout = Math.max(1, Math.round(draft.timeoutSec));
      const gap = Math.max(0.5, Number(draft.suspendGapSec.toFixed(1)));
      const volume = clamp(Math.round(draft.volume), 0, 100);
      await api.invoke(
        'update_settings',
        interval,
        timeout,
        gap,
        draft.soundEnabled ? 1 : 0,
        draft.soundFile.trim(),
        volume,
        draft.autoStart ? 1 : 0,
        draft.minimizeToTray ? 1 : 0,
      );
      try {
        await api.setAutostart(draft.autoStart);
      } catch {
        /* 开机自启写入失败不影响其它设置 */
      }
      dirtyRef.current = false;
      setDirty(false);
      await tracker.refresh();
      pushToast({ kind: 'success', title: '设置已保存' });
    } catch (e) {
      pushToast({ kind: 'error', title: '保存设置失败', message: e instanceof Error ? e.message : String(e) });
    } finally {
      setBusy(false);
    }
  };

  const pickSound = async () => {
    try {
      const path = await api.pickAudio();
      if (path) update({ soundFile: path });
    } catch (e) {
      pushToast({ kind: 'error', title: '选择文件失败', message: e instanceof Error ? e.message : String(e) });
    }
  };

  const previewSound = async () => {
    if (!draft) return;
    const volume = clamp(draft.volume, 0, 100) / 100;
    if (volume <= 0) {
      pushToast({ kind: 'info', title: '当前音量为 0', message: '调高音量后再试听。' });
      return;
    }
    const file = draft.soundFile.trim();
    if (file) {
      const url = await api.readAudio(file).catch(() => null);
      if (url) {
        try {
          const audio = new Audio(url);
          audio.volume = volume;
          void audio.play().catch(() => {});
          return;
        } catch {
          /* 回退合成音 */
        }
      }
      pushToast({ kind: 'warn', title: '无法读取该音频文件', message: '请确认文件存在且为 WAV；本次使用内置提示音试听。' });
    }
    try {
      const ctx = new AudioContext();
      void ctx.resume();
      playSynth(ctx, volume);
      window.setTimeout(() => void ctx.close(), 1800);
    } catch {
      /* 无音频环境忽略 */
    }
  };

  if (!draft) {
    return (
      <div className="page-body">
        <PageHead title="设置" sub="计时确认、铃声、启动行为与外观。" />
        <TiltCard className="settings-card" interactive={false}>
          <div className="settings-skeleton">
            <Skeleton width="42%" height={18} />
            <Skeleton width="100%" height={44} radius={12} />
            <Skeleton width="100%" height={44} radius={12} />
            <Skeleton width="76%" height={44} radius={12} />
          </div>
        </TiltCard>
      </div>
    );
  }

  return (
    <div className="page-body">
      <PageHead title="设置" sub="修改后点击底部「保存设置」生效；外观主题即时切换并记住选择。" />

      <div className="settings-grid">
        {/* ---------- 计时与确认 ---------- */}
        <div className="riser" style={{ '--i': 0 } as React.CSSProperties}>
          <TiltCard className="settings-card" maxTilt={2}>
            <div className="card-head">
              <div>
                <h2 className="card-title">计时与确认</h2>
                <p className="card-sub">控制确认弹窗出现的节奏与超时处理。</p>
              </div>
              <span className="settings-card__icon">
                <IconBell size={19} />
              </span>
            </div>

            <div className="setting-row">
              <div className="setting-row__text">
                <b>确认间隔（正计时）</b>
                <small>每计满这个时长弹出一次确认；确认后开始下一段，下限 1 秒。</small>
              </div>
              <NumberField value={draft.intervalMin} onChange={(v) => update({ intervalMin: v })} min={1} max={720} suffix="分钟" width={176} ariaLabel="确认间隔（分钟）" />
            </div>

            <div className="setting-row">
              <div className="setting-row__text">
                <b>弹窗确认时限</b>
                <small>确认弹窗的倒计时长度；超时未确认将停止计时并把这段时间标为未确认。</small>
              </div>
              <NumberField value={draft.timeoutSec} onChange={(v) => update({ timeoutSec: v })} min={1} max={3600} suffix="秒" width={176} ariaLabel="弹窗确认时限（秒）" />
            </div>

            <div className="setting-row">
              <div className="setting-row__text">
                <b>休眠判定阈值</b>
                <small>系统挂起超过该时长视为一次休眠；唤醒后会请求确认是否计入休眠前的时间。</small>
              </div>
              <NumberField value={draft.suspendGapSec} onChange={(v) => update({ suspendGapSec: v })} min={0.5} max={600} step={0.5} suffix="秒" width={176} ariaLabel="休眠判定阈值（秒）" />
            </div>
          </TiltCard>
        </div>

        {/* ---------- 铃声与提醒 ---------- */}
        <div className="riser" style={{ '--i': 1 } as React.CSSProperties}>
          <TiltCard className="settings-card" maxTilt={2}>
            <div className="card-head">
              <div>
                <h2 className="card-title">铃声与提醒</h2>
                <p className="card-sub">确认弹窗待处理期间会循环响铃，直到你做出选择。</p>
              </div>
              <span className="settings-card__icon">
                <IconVolume size={19} />
              </span>
            </div>

            <div className="setting-row">
              <div className="setting-row__text">
                <b>提示音</b>
                <small>关闭后确认弹窗将静默等待。</small>
              </div>
              <Switch checked={draft.soundEnabled} onChange={(v) => update({ soundEnabled: v })} label="提示音" />
            </div>

            <div className={`setting-row setting-row--slider ${draft.soundEnabled ? '' : 'is-disabled'}`}>
              <div className="setting-row__text">
                <b>音量</b>
                <small>0 ~ 100，同时作用于自定义铃声与内置提示音。</small>
              </div>
              <div className="volume-control">
                <Slider value={draft.volume} min={0} max={100} step={1} onChange={(v) => update({ volume: v })} disabled={!draft.soundEnabled} ariaLabel="音量" />
                <span className="volume-control__num">{draft.volume}</span>
              </div>
            </div>

            <div className="setting-block">
              <div className="setting-row__text">
                <b>自定义铃声</b>
                <small>选择一个 WAV 文件；留空则使用内置的三连音提示。可先试听再保存。</small>
              </div>
              <div className="sound-picker">
                <input
                  className="text-input sound-picker__path"
                  placeholder="未指定 · 使用内置提示音"
                  aria-label="自定义铃声路径"
                  value={draft.soundFile}
                  onChange={(e) => update({ soundFile: e.target.value })}
                  spellCheck={false}
                />
                <GlassButton variant="secondary" size="sm" onClick={() => void pickSound()}>
                  选择文件
                </GlassButton>
                <GlassButton variant="soft" size="sm" icon={<IconVolume size={15} />} onClick={() => void previewSound()} disabled={!draft.soundEnabled}>
                  试听
                </GlassButton>
                {draft.soundFile && (
                  <GlassButton variant="ghost" size="sm" onClick={() => update({ soundFile: '' })}>
                    清除
                  </GlassButton>
                )}
              </div>
            </div>
          </TiltCard>
        </div>

        {/* ---------- 启动与窗口 ---------- */}
        <div className="riser" style={{ '--i': 2 } as React.CSSProperties}>
          <TiltCard className="settings-card" maxTilt={2}>
            <div className="card-head">
              <div>
                <h2 className="card-title">启动与窗口</h2>
                <p className="card-sub">后台驻留与开机启动行为。</p>
              </div>
              <span className="settings-card__icon">
                <IconRotate size={19} />
              </span>
            </div>

            <div className="setting-row">
              <div className="setting-row__text">
                <b>开机自启</b>
                <small>登录 Windows 后自动启动时间统计（写入当前用户的登录启动项）。</small>
              </div>
              <Switch checked={draft.autoStart} onChange={(v) => update({ autoStart: v })} label="开机自启" />
            </div>

            <div className="setting-row">
              <div className="setting-row__text">
                <b>关闭窗口时最小化到托盘</b>
                <small>开启后点击关闭按钮只是隐藏主窗口，计时与托盘继续运行；从托盘菜单「退出」才会真正退出。</small>
              </div>
              <Switch checked={draft.minimizeToTray} onChange={(v) => update({ minimizeToTray: v })} label="关闭窗口时最小化到托盘" />
            </div>

            <div className="setting-row setting-row--compact">
              <div className="setting-row__text">
                <b>立即隐藏到托盘</b>
                <small>保留后台计时，随时从任务栏托盘图标恢复窗口。</small>
              </div>
              <GlassButton variant="secondary" size="sm" icon={<IconDownload size={15} />} onClick={() => void api.hideToTray()}>
                隐藏到托盘
              </GlassButton>
            </div>
          </TiltCard>
        </div>

        {/* ---------- 外观 ---------- */}
        <div className="riser" style={{ '--i': 3 } as React.CSSProperties}>
          <TiltCard className="settings-card" maxTilt={2}>
            <div className="card-head">
              <div>
                <h2 className="card-title">外观</h2>
                <p className="card-sub">深色为主主题，可切换浅色；两种主题均使用毛玻璃 + 极光背景。</p>
              </div>
            </div>
            <div className="theme-grid">
              {(['dark', 'light'] as Theme[]).map((t) => (
                <button key={t} type="button" className={`theme-tile ${theme === t ? 'is-active' : ''}`} aria-pressed={theme === t} onClick={() => onTheme(t)}>
                  <span className={`theme-tile__preview theme-tile__preview--${t}`} aria-hidden="true">
                    <i className="theme-tile__blob theme-tile__blob--1" />
                    <i className="theme-tile__blob theme-tile__blob--2" />
                    <i className="theme-tile__card" />
                    <i className="theme-tile__side" />
                  </span>
                  <span className="theme-tile__text">
                    <b>{t === 'dark' ? '深色' : '浅色'}</b>
                    <small>{t === 'dark' ? '默认 · 极光夜色' : '明亮 · 柔光白'}</small>
                  </span>
                  {theme === t && (
                    <span className="theme-tile__check">
                      <IconCheck size={13} strokeWidth={2.6} />
                    </span>
                  )}
                </button>
              ))}
            </div>
          </TiltCard>
        </div>
      </div>

      {/* ---------- 底部保存栏 ---------- */}
      <div className="riser riser--sticky" style={{ '--i': 4 } as React.CSSProperties}>
        <TiltCard className="save-bar" maxTilt={0}>
          <div className="save-bar__info">
            <div className="save-bar__state">
              {dirty ? '有未保存的修改' : '所有修改均已保存'}
              <span className={`save-bar__dot ${dirty ? 'is-dirty' : ''}`} aria-hidden="true" />
            </div>
            {info && (
              <div className="save-bar__path" title={info.dbPath}>
                数据位置：{info.dbPath}
              </div>
            )}
          </div>
          <div className="save-bar__actions">
            <GlassButton variant="ghost" disabled={!dirty || busy} onClick={discard}>
              放弃修改
            </GlassButton>
            <GlassButton variant="primary" icon={<IconCheck size={17} />} disabled={!dirty || busy} onClick={() => void save()}>
              保存设置
            </GlassButton>
          </div>
        </TiltCard>
      </div>
    </div>
  );
}