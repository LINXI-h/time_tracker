/** 进度条：填充只改 scaleX（GPU），表面有一道循环流光扫过。 */
import { clamp } from '../lib/motion';

export interface ProgressBarProps {
  /** 0~1 */
  value: number;
  tone?: 'accent' | 'cyan' | 'warn' | 'danger' | 'pink';
  /** 自定义填充渐变（例如按项目颜色着色），覆盖 tone 的默认渐变 */
  fill?: string;
  height?: number;
  shimmer?: boolean;
  className?: string;
}

export function ProgressBar({ value, tone = 'accent', fill, height = 8, shimmer = true, className = '' }: ProgressBarProps) {
  const pct = clamp(value, 0, 1);
  return (
    <div
      className={`progress progress--${tone} ${className}`}
      style={{ height }}
      role="progressbar"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(pct * 100)}
    >
      <div className="progress__fill" style={{ transform: `scaleX(${pct})`, background: fill }} />
      {shimmer && pct > 0.015 && <div className="progress__sheen" aria-hidden="true" />}
    </div>
  );
}