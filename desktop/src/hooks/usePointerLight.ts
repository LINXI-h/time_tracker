/**
 * 全局指针光斑 Hook。
 *
 * 实现要点：
 *  - 600px 径向渐变柔光，mix-blend-mode: screen（浅色主题为 soft-light）；
 *  - requestAnimationFrame 每帧以 lerp 0.08 向指针位置靠近 → 轻微拖尾，移动优雅；
 *  - 只写 transform / opacity，全程 GPU 合成，不触发布局；
 *  - 指针静止约 1.1s 后 opacity 缓慢归零（消散），再次移动则立刻恢复；
 *  - 系统开启“减少动画”时不渲染光斑。
 */
import { useEffect, useRef } from 'react';
import { POINTER_LIGHT, prefersReducedMotion } from '../lib/motion';

export function usePointerLight<T extends HTMLElement = HTMLDivElement>() {
  const ref = useRef<T>(null);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    if (prefersReducedMotion()) {
      el.style.display = 'none';
      return;
    }

    const size = POINTER_LIGHT.size;
    let targetX = window.innerWidth * 0.62;
    let targetY = window.innerHeight * 0.32;
    let x = targetX;
    let y = targetY;
    let opacity = 0;
    let lastMove = performance.now() - 5000;
    let raf = 0;

    const onMove = (e: PointerEvent) => {
      if (e.pointerType === 'touch') return;
      targetX = e.clientX;
      targetY = e.clientY;
      lastMove = performance.now();
    };
    const onLeave = () => {
      lastMove = performance.now() - POINTER_LIGHT.idleDelay;
    };

    const tick = (now: number) => {
      const idle = now - lastMove;
      // 阻尼 0.08：每帧移动剩余距离的 8%，时间常数约 200ms
      const damp = idle > POINTER_LIGHT.idleDelay ? 0.04 : POINTER_LIGHT.lerp;
      x += (targetX - x) * damp;
      y += (targetY - y) * damp;
      const targetOpacity = idle > POINTER_LIGHT.idleDelay ? 0 : 1;
      // 消散比出现慢得多（约 1s 淡出），形成“慢慢熄灭”的感觉
      opacity += (targetOpacity - opacity) * (targetOpacity === 0 ? 0.022 : 0.14);
      el.style.transform = `translate3d(${(x - size / 2).toFixed(1)}px, ${(y - size / 2).toFixed(1)}px, 0)`;
      el.style.opacity = opacity.toFixed(3);
      raf = requestAnimationFrame(tick);
    };

    window.addEventListener('pointermove', onMove, { passive: true });
    window.addEventListener('pointerdown', onMove, { passive: true });
    document.documentElement.addEventListener('pointerleave', onLeave);
    raf = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerdown', onMove);
      document.documentElement.removeEventListener('pointerleave', onLeave);
    };
  }, []);

  return ref;
}