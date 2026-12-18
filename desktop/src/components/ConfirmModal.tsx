/**
 * 确认弹窗（由核心状态驱动，不可关闭，必须二选一）：
 *  - awaiting_interval：到达确认间隔，继续计时 / 停止计时
 *  - awaiting_stop：倒计时中途停止，计入统计 / 不计入
 *  - awaiting_resume：系统休眠后恢复，计入并继续 / 不计入
 * 底部进度条显示“剩余确认时间”，不足 1/3 时转红并轻微脉冲。
 */
import { clamp } from '../lib/motion';
import { fmtDur } from '../lib/format';
import { IconBell, IconCheck, IconHourglass, IconRotate } from './Icons';
import { GlassButton } from './GlassButton';
import { Modal } from './Modal';
import { ProgressBar } from './ProgressBar';

export type ConfirmKind = 'awaiting_interval' | 'awaiting_stop' | 'awaiting_resume';

export interface ConfirmInfo {
  kind: ConfirmKind;
  projectName: string;
  seg: number;
  total: number;
  remaining: number;
  timeout: number;
}

interface KindMeta {
  title: string;
  icon: React.ReactNode;
  accept: string;
  decline: string;
  question: (seg: number) => string;
  hint: string;
}

const META: Record<ConfirmKind, KindMeta> = {
  awaiting_interval: {
    title: '已到确认时间',
    icon: <IconBell size={24} />,
    accept: '继续计时',
    decline: '停止计时',
    question: (seg) => `本段已计时 ${fmtDur(seg)}，是否继续计时？`,
    hint: '确认后会立即开始下一段计时；超时未确认将停止计时，这段时间标为未确认。',
  },
  awaiting_stop: {
    title: '倒计时中途停止',
    icon: <IconHourglass size={24} />,
    accept: '计入统计',
    decline: '不计入',
    question: (seg) => `已计时 ${fmtDur(seg)}，是否计入统计？`,
    hint: '计入：这段时间记为已确认；不计入：这段时间作废，不进入统计。',
  },
  awaiting_resume: {
    title: '系统休眠后恢复',
    icon: <IconRotate size={24} />,
    accept: '计入并继续',
    decline: '不计入',
    question: (seg) => `休眠前已计时 ${fmtDur(seg)}（休眠期间不累计），是否计入并继续？`,
    hint: '计入：休眠前的时间记为已确认，并继续当前计时；不计入：丢弃休眠前的这段时间。',
  },
};

export function ConfirmModal({ info, onConfirm }: { info: ConfirmInfo; onConfirm: (yes: boolean) => void }) {
  const meta = META[info.kind];
  const frac = info.timeout > 0 ? clamp(info.remaining / info.timeout, 0, 1) : 0;
  const urgent = frac < 0.34;
  const expired = info.remaining <= 0;

  return (
    <Modal className={`confirm-modal ${urgent ? 'is-urgent' : ''}`} labelledBy="confirm-title">
      <div className="confirm__glow" aria-hidden="true" />
      <div className="confirm__head">
        <span className="confirm__badge" aria-hidden="true">
          {meta.icon}
          <i className="confirm__pulse" />
        </span>
        <div className="confirm__heading">
          <h2 id="confirm-title" className="confirm__title">
            {meta.title}
          </h2>
          <p className="confirm__sub">项目 · {info.projectName}</p>
        </div>
      </div>

      <p className="confirm__question">{meta.question(info.seg)}</p>

      <div className="confirm__timer">
        <div className="confirm__timer-row">
          <span>剩余确认时间</span>
          <strong>{expired ? '已超时，正在处理…' : `${Math.ceil(info.remaining)} 秒`}</strong>
        </div>
        <ProgressBar value={frac} tone={urgent ? 'danger' : 'warn'} height={6} />
      </div>

      <p className="confirm__hint">{meta.hint}</p>

      <div className="confirm__actions">
        <GlassButton variant="primary" size="lg" icon={<IconCheck size={18} />} disabled={expired} onClick={() => onConfirm(true)}>
          {meta.accept}
        </GlassButton>
        <GlassButton variant="ghost" size="lg" disabled={expired} onClick={() => onConfirm(false)}>
          {meta.decline}
        </GlassButton>
      </div>
    </Modal>
  );
}