/** 毛玻璃下拉选择器：点击展开浮层菜单（180ms pop-in），支持点击外部 / Esc 关闭。 */
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { IconCheck, IconChevronDown } from './Icons';

export interface SelectOption<T extends string | number> {
  value: T;
  label: string;
  color?: string;
  hint?: string;
}

export interface GlassSelectProps<T extends string | number> {
  value: T | null;
  options: Array<SelectOption<T>>;
  onChange: (value: T) => void;
  placeholder?: string;
  ariaLabel?: string;
  disabled?: boolean;
  className?: string;
  leading?: ReactNode;
}

export function GlassSelect<T extends string | number>({
  value,
  options,
  onChange,
  placeholder = '请选择',
  ariaLabel,
  disabled = false,
  className = '',
  leading,
}: GlassSelectProps<T>) {
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: PointerEvent) => {
      if (rootRef.current && !rootRef.current.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setOpen(false);
    };
    document.addEventListener('pointerdown', onDown);
    document.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('pointerdown', onDown);
      document.removeEventListener('keydown', onKey);
    };
  }, [open]);

  const current = options.find((o) => o.value === value) ?? null;

  return (
    <div ref={rootRef} className={`select ${open ? 'is-open' : ''} ${disabled ? 'is-disabled' : ''} ${className}`}>
      <button
        type="button"
        className="select__trigger"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-label={ariaLabel}
        disabled={disabled}
        onClick={() => setOpen((o) => !o)}
      >
        {leading}
        {current?.color && <span className="dot" style={{ background: current.color, boxShadow: `0 0 10px ${current.color}` }} />}
        <span className={`select__value ${current ? '' : 'is-placeholder'}`}>{current ? current.label : placeholder}</span>
        <IconChevronDown size={16} className="select__chevron" />
      </button>
      {open && (
        <div className="select__menu" role="listbox" aria-label={ariaLabel}>
          {options.length === 0 && <div className="select__empty">暂无可选项</div>}
          {options.map((o) => {
            const selected = o.value === value;
            return (
              <button
                key={String(o.value)}
                type="button"
                role="option"
                aria-selected={selected}
                className={`select__option ${selected ? 'is-selected' : ''}`}
                onClick={() => {
                  onChange(o.value);
                  setOpen(false);
                }}
              >
                {o.color && <span className="dot" style={{ background: o.color }} />}
                <span className="select__option-label">{o.label}</span>
                {o.hint && <span className="select__option-hint">{o.hint}</span>}
                {selected && <IconCheck size={15} className="select__check" />}
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}