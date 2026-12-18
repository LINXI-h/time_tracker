/**
 * Toast：从顶部“落下”（spring 缓动 + 轻微回弹），毛玻璃背景，底部有一条倒计时细线（scaleX 动画）。
 * 自动消失时间为 duration（默认 4200ms），悬停时暂停？——为简单起见不做暂停，只做淡出离场。
 */
import { useEffect, useRef, useState } from 'react';
import type { ToastItem } from '../hooks/useTracker';
import { IconAlert, IconCheck, IconInfo, IconX } from './Icons';

const ICONS = {
  success: IconCheck,
  info: IconInfo,
  warn: IconAlert,
  error: IconAlert,
} as const;

function ToastCard({ toast, onDismiss }: { toast: ToastItem; onDismiss: (id: number) => void }) {
  const [leaving, setLeaving] = useState(false);
  const dismissedRef = useRef(false);

  const dismiss = () => {
    if (dismissedRef.current) return;
    dismissedRef.current = true;
    setLeaving(true);
    window.setTimeout(() => onDismiss(toast.id), 240);
  };

  useEffect(() => {
    const ms = toast.duration ?? 4200;
    const t = window.setTimeout(dismiss, ms);
    return () => window.clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [toast.id]);

  const Icon = ICONS[toast.kind];
  return (
    <div className={`toast glass toast--${toast.kind} ${leaving ? 'is-leaving' : ''}`} role="status">
      <span className="toast__icon">
        <Icon size={17} strokeWidth={2} />
      </span>
      <div className="toast__body">
        <div className="toast__title">{toast.title}</div>
        {toast.message && <div className="toast__msg">{toast.message}</div>}
      </div>
      <button type="button" className="toast__close" aria-label="关闭通知" onClick={dismiss}>
        <IconX size={13} />
      </button>
      <span className="toast__timer" style={{ animationDuration: `${toast.duration ?? 4200}ms` }} aria-hidden="true" />
    </div>
  );
}

export function ToastHost({ toasts, onDismiss }: { toasts: ToastItem[]; onDismiss: (id: number) => void }) {
  return (
    <div className="toast-host" aria-live="polite">
      {toasts.map((t) => (
        <ToastCard key={t.id} toast={t} onDismiss={onDismiss} />
      ))}
    </div>
  );
}