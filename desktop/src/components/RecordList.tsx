/** 记录列表（计时页“最近记录”与项目页“最近记录”共用）。 */
import { fmtDur, fmtTime, sourceLabel } from '../lib/format';
import type { Project, TimeRecord } from '../lib/types';

export function RecordList({ records, projects, limit }: { records: TimeRecord[]; projects: Map<number, Project>; limit?: number }) {
  const rows = limit ? records.slice(0, limit) : records;
  if (rows.length === 0) {
    return <div className="empty-inline">还没有记录。完成一次计时并确认后，会显示在这里。</div>;
  }
  return (
    <div className="rec-list">
      <div className="rec-list__head">
        <span>项目</span>
        <span>开始时间</span>
        <span>时长</span>
        <span>状态</span>
        <span>来源</span>
      </div>
      {rows.map((r) => {
        const p = projects.get(r.project_id);
        const color = p?.color || '#8b95ff';
        return (
          <div className="rec-row" key={r.id}>
            <span className="rec-row__proj">
              <i className="dot" style={{ background: color, boxShadow: `0 0 10px ${color}` }} />
              <span className="rec-row__name">{p?.name ?? `#${r.project_id}`}</span>
            </span>
            <span className="rec-row__time">{fmtTime(r.start_time)}</span>
            <span className="rec-row__dur">{fmtDur(r.duration)}</span>
            <span>
              <span className={`pill ${r.status === 'confirmed' ? 'pill--ok' : 'pill--warn'}`}>{r.status === 'confirmed' ? '已确认' : '未确认'}</span>
            </span>
            <span className="rec-row__src">
              {r.mode === 'count_down' ? '倒计时 · ' : ''}
              {sourceLabel(r.source)}
            </span>
          </div>
        );
      })}
    </div>
  );
}