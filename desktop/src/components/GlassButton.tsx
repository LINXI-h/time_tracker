/**
 * 玻璃按钮：hover 有指针光泽 + sheen 扫光 + 柔和外发光；按下 scale 0.97 并弹簧回弹。
 * variant: primary（渐变主按钮）/ secondary（玻璃描边）/ soft（淡色块）/ ghost（纯文字）/ danger（警示渐变）
 * size: sm / md / lg；不传 children 时自动成为方形图标按钮。
 */
import type { ButtonHTMLAttributes, PointerEvent, ReactNode } from 'react';

export interface GlassButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: 'primary' | 'secondary' | 'soft' | 'ghost' | 'danger';
  size?: 'sm' | 'md' | 'lg';
  icon?: ReactNode;
}

export function GlassButton({
  variant = 'secondary',
  size = 'md',
  icon,
  className = '',
  children,
  onPointerMove,
  ...rest
}: GlassButtonProps) {
  const handleMove = (e: PointerEvent<HTMLButtonElement>) => {
    const el = e.currentTarget;
    const rect = el.getBoundingClientRect();
    el.style.setProperty('--sx', `${e.clientX - rect.left}px`);
    el.style.setProperty('--sy', `${e.clientY - rect.top}px`);
    onPointerMove?.(e);
  };
  const iconOnly = children == null || children === false;
  return (
    <button
      type="button"
      className={`btn btn--${variant} btn--${size} ${iconOnly ? 'btn--icon' : ''} ${className}`}
      {...rest}
      onPointerMove={handleMove}
    >
      <span className="btn__sheen" aria-hidden="true" />
      <span className="btn__spot" aria-hidden="true" />
      {icon != null && <span className="btn__icon">{icon}</span>}
      {!iconOnly && <span className="btn__label">{children}</span>}
    </button>
  );
}