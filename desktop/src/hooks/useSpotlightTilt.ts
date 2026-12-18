/**
 * 卡片“聚光灯 + 3D 倾斜”Hook。
 *
 * 用法：const ref = useSpotlightTilt<HTMLDivElement>({ maxTilt: 5 });
 *       <div ref={ref} className="glass tilt">…</div>
 *
 * 写入的 CSS 变量（供样式层使用）：
 *   --mx / --my  指针在卡片内的像素坐标（卡片内 radial-gradient 光晕的圆心）
 *   --nx / --ny  归一化坐标（-0.5 ~ 0.5），用于计算倾斜方向
 *   --rx / --ry  rotateX / rotateY 角度（最大 ±maxTilt 度，指针越靠边越大）
 *   --glare      玻璃反光强度 0~1（指针离卡片中心越远反光越强，且与倾斜方向联动）
 *   --gx         反光带横向偏移百分比
 *
 * 性能：pointermove 只记录坐标并在下一帧 rAF 里统一写 CSS 变量；
 * 离开时把 --rx/--ry 归零并切换 --tilt-dur=520ms 让卡片以弹簧缓动回正。
 */
import { useEffect, useRef } from 'react';
import { prefersReducedMotion } from '../lib/motion';

export interface SpotlightTiltOptions {
  /** 最大倾斜角度（度），默认 5 */
  maxTilt?: number;
  /** 透视距离（px），默认 1000 */
  perspective?: number;
  /** 为 true 时禁用（例如非交互的纯展示卡片） */
  disabled?: boolean;
}

export function useSpotlightTilt<T extends HTMLElement = HTMLDivElement>(options: SpotlightTiltOptions = {}) {
  const { maxTilt = 5, perspective = 1000, disabled = false } = options;
  const ref = useRef<T>(null);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    el.style.setProperty('--tilt-perspective', `${perspective}px`);
    if (disabled || prefersReducedMotion()) return;

    let raf = 0;
    let hovering = false;
    let mx = 0;
    let my = 0;
    let nx = 0;
    let ny = 0;

    const apply = () => {
      raf = 0;
      el.style.setProperty('--mx', `${mx.toFixed(1)}px`);
      el.style.setProperty('--my', `${my.toFixed(1)}px`);
      el.style.setProperty('--nx', nx.toFixed(3));
      el.style.setProperty('--ny', ny.toFixed(3));
      // 指针在右 → 卡片右侧向后仰（rotateY 为正）；指针在下 → 卡片下方向后仰（rotateX 为负）
      el.style.setProperty('--rx', `${(-ny * 2 * maxTilt).toFixed(2)}deg`);
      el.style.setProperty('--ry', `${(nx * 2 * maxTilt).toFixed(2)}deg`);
      // 高光位置与倾斜方向联动：指针越靠近边缘，反光越强，反光带向反方向偏移
      const dist = Math.min(1, Math.hypot(nx, ny) * 1.8);
      el.style.setProperty('--glare', (0.25 + dist * 0.75).toFixed(3));
      el.style.setProperty('--gx', `${(-nx * 60).toFixed(1)}%`);
    };
    const schedule = () => {
      if (!raf) raf = requestAnimationFrame(apply);
    };

    const locate = (e: PointerEvent) => {
      const rect = el.getBoundingClientRect();
      mx = e.clientX - rect.left;
      my = e.clientY - rect.top;
      const w = rect.width || 1;
      const h = rect.height || 1;
      nx = Math.max(-0.5, Math.min(0.5, mx / w - 0.5));
      ny = Math.max(-0.5, Math.min(0.5, my / h - 0.5));
    };

    const onEnter = (e: PointerEvent) => {
      if (e.pointerType === 'touch') return;
      hovering = true;
      locate(e);
      // 指针进入后不沿用上次离开时的位置，避免光晕从旧位置“飞过来”
      el.style.setProperty('--mx', `${mx.toFixed(1)}px`);
      el.style.setProperty('--my', `${my.toFixed(1)}px`);
      el.dataset.hover = '1';
      el.style.setProperty('--tilt-dur', '140ms');
      el.style.setProperty('--tilt-ease', 'var(--ease)');
      schedule();
    };
    const onMove = (e: PointerEvent) => {
      if (!hovering) return;
      locate(e);
      schedule();
    };
    const onLeave = () => {
      hovering = false;
      delete el.dataset.hover;
      // 回正使用弹簧缓动（stiffness 260 / damping 24 采样出的 linear()）
      el.style.setProperty('--tilt-dur', '560ms');
      el.style.setProperty('--tilt-ease', 'var(--ease-spring)');
      el.style.setProperty('--rx', '0deg');
      el.style.setProperty('--ry', '0deg');
      el.style.setProperty('--glare', '0');
    };

    el.addEventListener('pointerenter', onEnter);
    el.addEventListener('pointermove', onMove, { passive: true });
    el.addEventListener('pointerleave', onLeave);
    el.addEventListener('pointercancel', onLeave);
    return () => {
      if (raf) cancelAnimationFrame(raf);
      el.removeEventListener('pointerenter', onEnter);
      el.removeEventListener('pointermove', onMove);
      el.removeEventListener('pointerleave', onLeave);
      el.removeEventListener('pointercancel', onLeave);
    };
  }, [maxTilt, perspective, disabled]);

  return ref;
}