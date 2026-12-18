/**
 * 毛玻璃侧边栏：品牌区 + 导航 + 选中指示器 + 当前状态卡片。
 *
 * 选中指示器：一个绝对定位的发光胶囊，translateY 使用 --ease-spring（stiffness 260 / damping 24，560ms）
 * 从旧选项“滑”到新选项；下方另有一层模糊光晕同步移动（柔光跟随）。
 */
import { useLayoutEffect, useRef, useState } from 'react';
import { fmtDur, stateLabel } from '../lib/format';
import type { Page, SessionStatus } from '../lib/types';
import { IconChart, IconFolder, IconSettings, IconTimer, LogoMark, type IconProps } from './Icons';

export interface SidebarProps {
  page: Page;
  onNavigate: (page: Page) => void;
  status: SessionStatus;
  projectName: string;
  pendingCount: number;
  ready: boolean;
}

interface NavItem {
  page: Page;
  label: string;
  icon: (p: IconProps) => React.ReactElement;
}

const NAV_ITEMS: NavItem[] = [
  { page: 'timer', label: '计时', icon: IconTimer },
  { page: 'projects', label: '项目', icon: IconFolder },
  { page: 'overview', label: '总统计', icon: IconChart },
  { page: 'settings', label: '设置', icon: IconSettings },
];

function stateTone(state: SessionStatus['state']): string {
  switch (state) {
    case 'running':
      return 'run';
    case 'paused':
      return 'pause';
    case 'suspended':
      return 'mute';
    case 'idle':
      return 'idle';
    default:
      return 'await';
  }
}

export function Sidebar({ page, onNavigate, status, projectName, pendingCount, ready }: SidebarProps) {
  const navRef = useRef<HTMLElement>(null);
  const itemRefs = useRef<Array<HTMLButtonElement | null>>([]);
  const activeIndex = Math.max(0, NAV_ITEMS.findIndex((n) => n.page === page));
  const [indicator, setIndicator] = useState({ y: 0, h: 48, measured: false });

  useLayoutEffect(() => {
    const measure = () => {
      const el = itemRefs.current[activeIndex];
      if (el) setIndicator({ y: el.offsetTop, h: el.offsetHeight, measured: true });
    };
    measure();
    const ro = new ResizeObserver(measure);
    if (navRef.current) ro.observe(navRef.current);
    return () => ro.disconnect();
  }, [activeIndex, ready]);

  const tone = stateTone(status.state);
  const active = status.state !== 'idle';

  return (
    <aside className="sidebar">
      <div className="brand">
        <LogoMark size={36} />
        <div className="brand__text">
          <div className="brand__name">时间统计</div>
          <div className="brand__sub">TimeTracker</div>
        </div>
      </div>

      <nav className="nav" ref={navRef} aria-label="主导航">
        <span
          className="nav__indicator"
          aria-hidden="true"
          style={{
            transform: `translate3d(0, ${indicator.y}px, 0)`,
            height: indicator.h,
            opacity: indicator.measured ? 1 : 0,
          }}
        >
          <span className="nav__indicator-glow" />
          <span className="nav__indicator-bar" />
        </span>
        {NAV_ITEMS.map((item, i) => {
          const Icon = item.icon;
          const isActive = item.page === page;
          return (
            <button
              key={item.page}
              ref={(el) => {
                itemRefs.current[i] = el;
              }}
              type="button"
              className={`nav__item ${isActive ? 'is-active' : ''}`}
              aria-current={isActive ? 'page' : undefined}
              onClick={() => onNavigate(item.page)}
            >
              {/* key 随 page 变化 → 每次切页图标重新播放描边绘制动画 */}
              <Icon key={`${page}-${item.page}`} size={19} className="nav__icon icon--draw" />
              <span className="nav__label">{item.label}</span>
              {item.page === 'projects' && pendingCount > 0 && <span className="nav__badge">{pendingCount}</span>}
            </button>
          );
        })}
      </nav>

      <div className="sidebar__spacer" />

      <section className={`status-card status-card--${tone}`} aria-label="当前状态">
        <div className="status-card__row">
          <span className="status-dot" aria-hidden="true" />
          <span className="status-card__state">{stateLabel(status.state)}</span>
          {active && status.mode === 'count_down' && <span className="status-card__mode">倒计时</span>}
        </div>
        <div className="status-card__project">{active ? projectName : '当前没有进行中的计时'}</div>
        {active && (
          <div className="status-card__meta">
            <span>本段 {fmtDur(status.seg_elapsed)}</span>
            <span className="status-card__meta-sep">·</span>
            <span>累计 {fmtDur(status.total_elapsed)}</span>
          </div>
        )}
        {pendingCount > 0 && (
          <button type="button" className="status-card__pending" onClick={() => onNavigate('projects')}>
            <span className="status-card__pending-dot" />
            待确认 {pendingCount} 条 · 去处理
          </button>
        )}
      </section>

      <p className="sidebar__note">
        同一时刻只计一个项目。
        <br />
        只有确认过的时间才计入统计。
      </p>
    </aside>
  );
}