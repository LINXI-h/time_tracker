/** 倒计时结束通知：对勾描边动画 + 文案，点击遮罩或按钮关闭，45s 后自动关闭。 */
import { useEffect } from 'react';
import type { CountdownNotice } from '../hooks/useTracker';
import { fmtDur } from '../lib/format';
import { GlassButton } from './GlassButton';
import { IconCheck } from './Icons';
import { Modal } from './Modal';

export interface CountdownModalProps {
  notice: CountdownNotice;
  projectName: string;
  onClose: () => void;
}

export function CountdownModal({ notice, projectName, onClose }: CountdownModalProps) {
  useEffect(() => {
    const t = window.setTimeout(onClose, 45000);
    return () => window.clearTimeout(t);
  }, [notice.id, onClose]);

  return (
    <Modal className="countdown-modal" labelledBy="countdown-title" onBackdrop={onClose}>
      <div className="confirm__glow confirm__glow--ok" aria-hidden="true" />
      <div className="confirm__head">
        <span className="confirm__badge confirm__badge--ok" aria-hidden="true">
          <IconCheck size={26} strokeWidth={2} className="icon--draw" />
        </span>
        <div className="confirm__heading">
          <h2 id="countdown-title" className="confirm__title">
            倒计时结束
          </h2>
          <p className="confirm__sub">项目 · {projectName}</p>
        </div>
      </div>
      <p className="confirm__question">
        「{projectName}」倒计时结束，已计 {fmtDur(notice.total)}，已自动计入统计。
      </p>
      <div className="confirm__actions">
        <GlassButton variant="primary" size="lg" onClick={onClose}>
          知道了
        </GlassButton>
      </div>
    </Modal>
  );
}