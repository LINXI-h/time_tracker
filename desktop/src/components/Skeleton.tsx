/** 骨架屏：渐变扫光占位（仅用 background-position / transform 动画）。 */
import type { CSSProperties } from 'react';

export function Skeleton({ width = '100%', height = 14, radius = 8, className = '' }: { width?: number | string; height?: number | string; radius?: number; className?: string }) {
  const style: CSSProperties = { width, height, borderRadius: radius };
  return <span className={`skeleton ${className}`} style={style} aria-hidden="true" />;
}