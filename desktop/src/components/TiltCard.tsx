/**
 * 玻璃卡片 + 聚光灯 + 3D 倾斜（复用组件）。
 *
 * 结构：
 *   .glass.tilt            卡片本体（毛玻璃 + 渐变描边 + 3D 倾斜 transform）
 *   .tilt-card__spot       跟随指针的 radial-gradient 光晕（圆心 --mx/--my）
 *   .tilt-card__ring       跟随指针的流光描边（从鼠标位置向外扩散，仅描边区域可见）
 *   .tilt-card__glare      随倾斜方向联动的玻璃反光带（强度 --glare、偏移 --gx）
 *   .tilt-card__content    实际内容
 *
 * 动效参数：指针进入后倾斜跟手 140ms；离开后 560ms 弹簧回正；光晕 / 描边 300ms 淡出。
 */
import type { HTMLAttributes } from 'react';
import { useSpotlightTilt } from '../hooks/useSpotlightTilt';

export interface TiltCardProps extends HTMLAttributes<HTMLDivElement> {
  /** 是否启用 3D 倾斜（默认 true）；关闭后保留静态玻璃外观 */
  interactive?: boolean;
  /** 最大倾斜角度（度），默认 5 */
  maxTilt?: number;
}

export function TiltCard({ className = '', children, interactive = true, maxTilt = 5, ...rest }: TiltCardProps) {
  const ref = useSpotlightTilt<HTMLDivElement>({ maxTilt, disabled: !interactive });
  return (
    <div ref={ref} className={`glass tilt tilt-card ${className}`} {...rest}>
      <div className="tilt-card__spot" aria-hidden="true" />
      <div className="tilt-card__ring" aria-hidden="true" />
      <div className="tilt-card__glare" aria-hidden="true" />
      <div className="tilt-card__content">{children}</div>
    </div>
  );
}