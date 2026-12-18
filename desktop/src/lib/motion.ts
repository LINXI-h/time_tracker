/**
 * 动效参数集中管理。
 *
 *  - 统一缓动：cubic-bezier(0.22, 1, 0.36, 1)，起步快、收尾极缓，是“高级感”的关键；
 *  - 时长：按压 90ms / 悬停 180ms / 入场 240ms / 移出淡出 300ms / 页面切换 400ms；
 *  - 弹簧：stiffness 260、damping 24、mass 1（阻尼比 ≈ 0.74，约 4% 过冲，回弹不过火）。
 *    浏览器没有原生弹簧缓动，这里对弹簧 ODE 采样后生成 CSS `linear(...)` 缓动函数。
 */
import { useEffect, useState } from 'react';

export const EASE = 'cubic-bezier(0.22, 1, 0.36, 1)';

export const SPRING = { stiffness: 260, damping: 24, mass: 1 } as const;

export const DURATION = {
  press: 90,
  hover: 180,
  enter: 240,
  leave: 300,
  page: 400,
  spring: 560,
} as const;

export const TILT = {
  /** 最大倾斜角度（度） */
  maxDeg: 5,
  /** 透视距离（px） */
  perspective: 1000,
} as const;

export const POINTER_LIGHT = {
  /** 光斑直径（px） */
  size: 600,
  /** 阻尼系数：每帧向目标靠近 8%，形成轻微拖尾 */
  lerp: 0.08,
  /** 静止多久后开始消散（ms） */
  idleDelay: 1100,
} as const;

export const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
export const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));

/**
 * 对弹簧 ODE（x'' = (k(1-x) - c·x') / m）做数值积分，输出 CSS linear() 缓动。
 * 参数含义：stiffness 越大越“硬”、到位越快；damping 越大回弹越少；duration 为采样总时长（秒）。
 */
export function springLinear(opts?: Partial<typeof SPRING> & { duration?: number; samples?: number }): string {
  const stiffness = opts?.stiffness ?? SPRING.stiffness;
  const damping = opts?.damping ?? SPRING.damping;
  const mass = opts?.mass ?? SPRING.mass;
  const duration = opts?.duration ?? 0.56;
  const samples = opts?.samples ?? 44;
  const dt = duration / samples;
  const sub = 4; // 子步积分，保证数值稳定
  const h = dt / sub;
  let x = 0;
  let v = 0;
  const xs: number[] = [0];
  for (let i = 1; i <= samples; i++) {
    for (let s = 0; s < sub; s++) {
      const a = (stiffness * (1 - x) - damping * v) / mass;
      v += a * h;
      x += v * h;
    }
    xs.push(x);
  }
  const end = xs[xs.length - 1] || 1;
  const pts = xs.map((val) => clamp(val / end, -0.2, 1.25).toFixed(3));
  pts[pts.length - 1] = '1';
  return `linear(${pts.join(', ')})`;
}

/** 启动时把生成的弹簧缓动写入 CSS 变量 --ease-spring */
export function installSpringEasing(root: HTMLElement = document.documentElement): void {
  root.style.setProperty('--ease-spring', springLinear());
}

export function prefersReducedMotion(): boolean {
  return typeof window !== 'undefined' && !!window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/** 响应系统“减少动画”设置；开启后所有动效降级为简单淡入淡出 */
export function useReducedMotion(): boolean {
  const [reduced, setReduced] = useState<boolean>(() => prefersReducedMotion());
  useEffect(() => {
    const mq = window.matchMedia('(prefers-reduced-motion: reduce)');
    const onChange = () => setReduced(mq.matches);
    mq.addEventListener('change', onChange);
    return () => mq.removeEventListener('change', onChange);
  }, []);
  return reduced;
}

/** 以固定间隔重绘当前 performance.now()，用于 Running 状态的平滑读数 */
export function useNow(intervalMs = 200): number {
  const [now, setNow] = useState(() => performance.now());
  useEffect(() => {
    const t = window.setInterval(() => setNow(performance.now()), intervalMs);
    return () => window.clearInterval(t);
  }, [intervalMs]);
  return now;
}