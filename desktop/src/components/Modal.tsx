/** 模态框外壳：背景遮罩带 blur，卡片以 spring 缓动从下方 10px 处弹出。 */
import type { ReactNode } from 'react';

export interface ModalProps {
  children: ReactNode;
  className?: string;
  labelledBy?: string;
  /** 点击遮罩时触发（可选） */
  onBackdrop?: () => void;
}

export function Modal({ children, className = '', labelledBy, onBackdrop }: ModalProps) {
  return (
    <div
      className="modal-backdrop"
      onPointerDown={(e) => {
        if (e.target === e.currentTarget) onBackdrop?.();
      }}
    >
      <div className={`modal glass ${className}`} role="dialog" aria-modal="true" aria-labelledby={labelledBy}>
        {children}
      </div>
    </div>
  );
}