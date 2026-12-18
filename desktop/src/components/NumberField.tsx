/** 数字步进输入框：毛玻璃内嵌输入 + 加减按钮；失焦 / 回车时按 [min,max] 归一化。 */
import { useEffect, useState } from 'react';
import { clamp } from '../lib/motion';

export interface NumberFieldProps {
  value: number;
  onChange: (value: number) => void;
  min?: number;
  max?: number;
  step?: number;
  suffix?: string;
  width?: number;
  ariaLabel?: string;
  disabled?: boolean;
}

export function NumberField({
  value,
  onChange,
  min = 0,
  max = 99999,
  step = 1,
  suffix,
  width,
  ariaLabel,
  disabled = false,
}: NumberFieldProps) {
  const [text, setText] = useState(() => String(value));

  // 外部值变化（例如切换项目 / 重置草稿）时同步显示文本
  useEffect(() => {
    setText((prev) => (Number.parseFloat(prev) === value ? prev : String(value)));
  }, [value]);

  const commit = (raw: string) => {
    const n = Number.parseFloat(raw);
    if (Number.isFinite(n)) {
      const c = clamp(n, min, max);
      onChange(c);
      setText(String(c));
    } else {
      setText(String(value));
    }
  };

  const nudge = (dir: number) => {
    if (disabled) return;
    const n = clamp(Number((value + dir * step).toFixed(4)), min, max);
    onChange(n);
    setText(String(n));
  };

  return (
    <div className={`numfield ${disabled ? 'is-disabled' : ''}`} style={width ? { width } : undefined}>
      <button type="button" className="numfield__btn" aria-label="减少" disabled={disabled || value <= min} onClick={() => nudge(-1)}>
        −
      </button>
      <input
        className="numfield__input"
        inputMode="decimal"
        aria-label={ariaLabel}
        disabled={disabled}
        value={text}
        onChange={(e) => {
          const v = e.target.value.replace(/[^\d.]/g, '');
          setText(v);
          const n = Number.parseFloat(v);
          if (Number.isFinite(n) && n >= min && n <= max) onChange(n);
        }}
        onBlur={(e) => commit(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter') commit((e.target as HTMLInputElement).value);
          if (e.key === 'ArrowUp') {
            e.preventDefault();
            nudge(1);
          }
          if (e.key === 'ArrowDown') {
            e.preventDefault();
            nudge(-1);
          }
        }}
      />
      {suffix && <span className="numfield__suffix">{suffix}</span>}
      <button type="button" className="numfield__btn" aria-label="增加" disabled={disabled || value >= max} onClick={() => nudge(1)}>
        +
      </button>
    </div>
  );
}