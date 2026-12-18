/**
 * 环形进度（计时页核心视觉）：SVG 圆环 + 渐变描边 + 柔光层，进度变化通过 stroke-dashoffset 过渡。
 * 子元素（大时钟）绝对居中叠放在圆环内。
 */
import type { CSSProperties, ReactNode } from 'react';
import { clamp } from '../lib/motion';

export interface RingProgressProps {
  /** 0~1 */
  value: number;
  tone?: 'accent' | 'cyan' | 'pink' | 'warn' | 'danger';
  size?: number;
  stroke?: number;
  pulse?: boolean;
  dim?: boolean;
  children?: ReactNode;
}

const VIEW = 280;
const RADIUS = 122;
const CIRC = 2 * Math.PI * RADIUS;

export function RingProgress({ value, tone = 'accent', size = 276, stroke = 12, pulse = false, dim = false, children }: RingProgressProps) {
  const pct = clamp(value, 0, 1);
  const offset = CIRC * (1 - pct);
  const style = { width: size, height: size, '--ring-tone': `var(--tone-${tone})` } as CSSProperties;
  return (
    <div className={`ring ring--${tone} ${pulse ? 'ring--pulse' : ''} ${dim ? 'ring--dim' : ''}`} style={style}>
      <svg className="ring__svg" viewBox={`0 0 ${VIEW} ${VIEW}`} aria-hidden="true">
        <defs>
          <linearGradient id={`ring-grad-${tone}`} x1="0%" y1="0%" x2="100%" y2="100%">
            <stop offset="0%" stopColor="var(--ring-from)" />
            <stop offset="55%" stopColor="var(--ring-mid)" />
            <stop offset="100%" stopColor="var(--ring-to)" />
          </linearGradient>
        </defs>
        {/* 最外层极细刻度环 */}
        <circle cx="140" cy="140" r="135" fill="none" stroke="currentColor" strokeOpacity="0.08" strokeWidth="1" />
        {/* 轨道 */}
        <circle cx="140" cy="140" r={RADIUS} fill="none" stroke="var(--ring-track)" strokeWidth={stroke} />
        {/* 柔光层：比主环更粗、模糊、低透明度 */}
        <circle
          className="ring__glow"
          cx="140"
          cy="140"
          r={RADIUS}
          fill="none"
          stroke={`url(#ring-grad-${tone})`}
          strokeWidth={stroke + 12}
          strokeLinecap="round"
          strokeDasharray={CIRC}
          strokeDashoffset={offset}
          transform="rotate(-90 140 140)"
        />
        {/* 主进度环 */}
        <circle
          className="ring__bar"
          cx="140"
          cy="140"
          r={RADIUS}
          fill="none"
          stroke={`url(#ring-grad-${tone})`}
          strokeWidth={stroke}
          strokeLinecap="round"
          strokeDasharray={CIRC}
          strokeDashoffset={offset}
          transform="rotate(-90 140 140)"
        />
        {/* 内圈装饰细线 */}
        <circle cx="140" cy="140" r="104" fill="none" stroke="currentColor" strokeOpacity="0.10" strokeWidth="1" strokeDasharray="2 7" />
      </svg>
      <div className="ring__center">{children}</div>
    </div>
  );
}