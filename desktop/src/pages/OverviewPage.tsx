/**
 * 总统计页：今日 / 本周 / 本月 / 累计 / 未确认 五张数据卡（数字滚动动画）
 * + 各项目时间分布（进度条流光 + 占比）+ 导出 CSV。
 */
import { useMemo, useState } from 'react';
import { GlassButton } from '../components/GlassButton';
import { IconDownload, IconFolder } from '../components/Icons';
import { PageHead } from '../components/PageHead';
import { ProgressBar } from '../components/ProgressBar';
import { RollingText } from '../components/RollingText';
import { TiltCard } from '../components/TiltCard';
import type { ToastItem, Tracker } from '../hooks/useTracker';
import { fmtDur, fmtStat, hexToRgba, projectMap } from '../lib/format';
import type { Page } from '../lib/types';

export interface OverviewPageProps {
  tracker: Tracker;
  onNavigate: (page: Page) => void;
  pushToast: (t: Omit<ToastItem, 'id'>) => void;
}

const STAT_TONES = ['accent', 'cyan', 'violet', 'pink', 'warn'] as const;

export function OverviewPage({ tracker, onNavigate, pushToast }: OverviewPageProps) {
  const { overview, projects, projectsAll, api } = tracker;
  const [exporting, setExporting] = useState(false);
  const map = useMemo(() => projectMap(projectsAll), [projectsAll]);

  const cards: Array<{ key: string; label: string; value: string; sub: string; tone: (typeof STAT_TONES)[number] }> = [
    { key: 'today', label: '今日', value: fmtStat(overview.today), sub: '今天 0 点至今（已确认）', tone: 'accent' },
    { key: 'week', label: '本周', value: fmtStat(overview.week), sub: '本周一 0 点至今', tone: 'cyan' },
    { key: 'month', label: '本月', value: fmtStat(overview.month), sub: '本月 1 日至今', tone: 'violet' },
    { key: 'total', label: '累计', value: fmtStat(overview.total), sub: '全部已确认时间', tone: 'pink' },
    { key: 'unconfirmed', label: '未确认', value: fmtStat(overview.unconfirmed_seconds), sub: `${overview.unconfirmed_count} 条待处理 · 不计入统计`, tone: 'warn' },
  ];

  const rows = useMemo(() => {
    return overview.projects
      .map((s) => ({ stats: s, project: map.get(s.project_id) ?? null }))
      .filter((r) => r.stats.total > 0 || r.stats.unconfirmed_seconds > 0)
      .sort((a, b) => b.stats.total - a.stats.total);
  }, [overview.projects, map]);

  const exportCsv = async () => {
    if (exporting) return;
    setExporting(true);
    try {
      const res = await api.exportCsv();
      if (res?.ok && res.path) {
        pushToast({ kind: 'success', title: '已导出 CSV', message: res.path, duration: 6000 });
      } else if (res && res.error) {
        pushToast({ kind: 'error', title: '导出失败', message: res.error });
      }
    } catch (e) {
      pushToast({ kind: 'error', title: '导出失败', message: e instanceof Error ? e.message : String(e) });
    } finally {
      setExporting(false);
    }
  };

  return (
    <div className="page-body">
      <PageHead title="总统计" sub="只统计已确认的时间；未确认的计时段单独列出，可在「项目」页补确认。">
        <GlassButton variant="secondary" icon={<IconDownload size={17} />} disabled={exporting} onClick={() => void exportCsv()}>
          导出 CSV
        </GlassButton>
      </PageHead>

      {/* ---------- 五张数据卡 ---------- */}
      <div className="stat-grid">
        {cards.map((c, i) => (
          <div className="riser" key={c.key} style={{ '--i': i } as React.CSSProperties}>
            <TiltCard className={`stat-card stat-card--${c.tone}`} maxTilt={5}>
              <div className="stat-card__label">{c.label}</div>
              <div className="stat-card__value">
                <RollingText text={c.value} className="stat-card__rolling" />
              </div>
              <div className="stat-card__sub">{c.sub}</div>
              <span className="stat-card__orb" aria-hidden="true" />
            </TiltCard>
          </div>
        ))}
      </div>

      {/* ---------- 各项目分布 ---------- */}
      <div className="riser" style={{ '--i': 5 } as React.CSSProperties}>
        <TiltCard className="dist-card" maxTilt={2}>
          <div className="card-head">
            <div>
              <h2 className="card-title">各项目时间分布</h2>
              <p className="card-sub">按累计已确认时间从高到低 · 共 {fmtDur(overview.total)}</p>
            </div>
            {overview.unconfirmed_count > 0 && (
              <span className="pill pill--warn">
                <i className="pill__dot" />
                {overview.unconfirmed_count} 条未确认 · {fmtDur(overview.unconfirmed_seconds)}
              </span>
            )}
          </div>

          {rows.length === 0 ? (
            <div className="empty-inline empty-inline--stack">
              <IconFolder size={22} />
              <span>还没有已确认的计时数据。</span>
              <GlassButton variant="soft" size="sm" onClick={() => onNavigate('timer')}>
                去开始第一次计时
              </GlassButton>
            </div>
          ) : (
            <div className="dist-list">
              {rows.map(({ stats, project }) => {
                const color = project?.color || '#8b95ff';
                const pct = overview.total > 0 ? stats.total / overview.total : 0;
                return (
                  <div className="dist-row" key={stats.project_id}>
                    <div className="dist-row__head">
                      <span className="dist-row__name">
                        <i className="dot" style={{ background: color, boxShadow: `0 0 10px ${color}` }} />
                        <b>{project?.name ?? `#${stats.project_id}`}</b>
                        {project?.deleted && <span className="pill pill--muted">已删除</span>}
                        {project?.note && <small>{project.note}</small>}
                      </span>
                      <span className="dist-row__nums">
                        {stats.unconfirmed_count > 0 && <span className="pill pill--warn">{stats.unconfirmed_count} 条待确认</span>}
                        <span className="dist-row__total">{fmtDur(stats.total)}</span>
                        <span className="dist-row__pct" style={{ color }}>
                          {(pct * 100).toFixed(1)}%
                        </span>
                      </span>
                    </div>
                    <div className="dist-row__bar">
                      <ProgressBar
                        value={pct}
                        height={8}
                        tone="accent"
                        fill={`linear-gradient(90deg, ${color}, ${hexToRgba(color, 0.42)})`}
                      />
                    </div>
                    <div className="dist-row__sub">
                      <span>今日 {fmtDur(stats.today)}</span>
                      <span>本周 {fmtDur(stats.week)}</span>
                      <span>本月 {fmtDur(stats.month)}</span>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </TiltCard>
      </div>
    </div>
  );
}