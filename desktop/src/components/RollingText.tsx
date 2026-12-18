/**
 * 滚动数字：每一位数字是一条 0~9 的竖向滚轮，数值变化时滚轮以弹簧缓动（620ms）滚到新位置。
 * 非数字字符（: . 空格 中文字）原样静态显示。
 */
import { memo } from 'react';

const Digit = memo(function Digit({ digit }: { digit: number }) {
  return (
    <span className="rolling__col" aria-hidden="true">
      <span className="rolling__strip" style={{ transform: `translateY(${-digit}em)` }}>
        {[0, 1, 2, 3, 4, 5, 6, 7, 8, 9].map((n) => (
          <span key={n} className="rolling__d">
            {n}
          </span>
        ))}
      </span>
    </span>
  );
});

export interface RollingTextProps {
  text: string;
  className?: string;
}

export function RollingText({ text, className = '' }: RollingTextProps) {
  const chars = Array.from(text);
  return (
    <span className={`rolling ${className}`}>
      <span className="sr-only">{text}</span>
      <span className="rolling__visual" aria-hidden="true">
        {chars.map((ch, i) => {
          if (/[0-9]/.test(ch)) return <Digit key={i} digit={Number(ch)} />;
          if (ch === ':' || ch === '.' || ch === ' ') {
            return (
              <span key={i} className="rolling__sep">
                {ch === ' ' ? '\u00A0' : ch}
              </span>
            );
          }
          if (ch === '-' || ch === '+') {
            return (
              <span key={i} className="rolling__sep">
                {ch}
              </span>
            );
          }
          return (
            <span key={i} className="rolling__txt">
              {ch}
            </span>
          );
        })}
      </span>
    </span>
  );
}