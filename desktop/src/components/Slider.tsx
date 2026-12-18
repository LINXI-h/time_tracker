/**
 * 玻璃滑块：自定义指针拖动（setPointerCapture），填充条只改 scaleX；
 * 拖动时 .slider__ghost 以更慢的 left 过渡跟随，形成“拖尾残影”。
 */
import { useRef, useState, type CSSProperties, type KeyboardEvent, type PointerEvent } from 'react';
import { clamp } from '../lib/motion';

export interface SliderProps {
  value: number;
  min?: number;
  max?: number;
  step?: number;
  onChange: (value: number) => void;
  disabled?: boolean;
  ariaLabel?: string;
}

export function Slider({ value, min = 0, max = 100, step = 1, onChange, disabled = false, ariaLabel }: SliderProps) {
  const ref = useRef<HTMLDivElement>(null);
  const [dragging, setDragging] = useState(false);
  const pct = clamp((value - min) / (max - min || 1), 0, 1);

  const quantize = (raw: number) => {
    const q = Math.round((raw - min) / step) * step + min;
    return clamp(Number(q.toFixed(4)), min, max);
  };
  const fromClientX = (clientX: number) => {
    const rect = ref.current!.getBoundingClientRect();
    const t = clamp((clientX - rect.left) / (rect.width || 1), 0, 1);
    return quantize(min + t * (max - min));
  };

  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    if (disabled) return;
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    e.currentTarget.focus();
    setDragging(true);
    onChange(fromClientX(e.clientX));
  };
  const onPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    if (!dragging || disabled) return;
    onChange(fromClientX(e.clientX));
  };
  const endDrag = (e: PointerEvent<HTMLDivElement>) => {
    if (!dragging) return;
    setDragging(false);
    try {
      e.currentTarget.releasePointerCapture(e.pointerId);
    } catch {
      /* 已释放 */
    }
  };
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (disabled) return;
    let next = value;
    if (e.key === 'ArrowRight' || e.key === 'ArrowUp') next = value + step;
    else if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') next = value - step;
    else if (e.key === 'Home') next = min;
    else if (e.key === 'End') next = max;
    else return;
    e.preventDefault();
    onChange(clamp(Number(next.toFixed(4)), min, max));
  };

  return (
    <div
      ref={ref}
      className={`slider ${dragging ? 'is-drag' : ''} ${disabled ? 'is-disabled' : ''}`}
      style={{ '--p': pct } as CSSProperties}
      role="slider"
      tabIndex={disabled ? -1 : 0}
      aria-label={ariaLabel}
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuenow={value}
      aria-disabled={disabled}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={endDrag}
      onPointerCancel={endDrag}
      onKeyDown={onKeyDown}
    >
      <div className="slider__track">
        <div className="slider__fill" style={{ transform: `scaleX(${pct})` }} />
      </div>
      <div className="slider__ghost" aria-hidden="true" />
      <div className="slider__thumb" aria-hidden="true">
        <span className="slider__thumb-core" />
      </div>
    </div>
  );
}