/**
 * 项目页：
 *  1. 新建项目（名称 / 备注 / 8 色色板）
 *  2. 待确认记录（计入统计 / 丢弃，支持全部处理）
 *  3. 项目列表（今日 / 本周 / 累计 / 待确认 + 去计时 / 重命名 / 删除）
 *  4. 最近记录
 */
import { useCallback, useMemo, useState } from 'react';
import { GlassButton } from '../components/GlassButton';
import { IconCheck, IconPencil, IconPlay, IconPlus, IconTrash, IconX } from '../components/Icons';
import { Modal } from '../components/Modal';
import { PageHead } from '../components/PageHead';
import { RecordList } from '../components/RecordList';
import { Switch } from '../components/Switch';
import { TiltCard } from '../components/TiltCard';
import type { ToastItem, Tracker } from '../hooks/useTracker';
import { fmtDur, fmtTime, hexToRgba, projectMap, sourceLabel } from '../lib/format';
import type { Page, Project } from '../lib/types';

export interface ProjectsPageProps {
  tracker: Tracker;
  onGoTimer: (projectId: number) => void;
  onNavigate: (page: Page) => void;
  pushToast: (t: Omit<ToastItem, 'id'>) => void;
}

const PALETTE = ['#7c8cff', '#5ad8ff', '#9b7bff', '#ff6ea9', '#4ade9c', '#ffc46b', '#ff8a5c', '#38bdf8'];

export function ProjectsPage({ tracker, onGoTimer, pushToast }: ProjectsPageProps) {
  const { projects, projectsAll, records, overview, api, ready } = tracker;

  const [addName, setAddName] = useState('');
  const [addNote, setAddNote] = useState('');
  const [addColor, setAddColor] = useState(PALETTE[0]);
  const [adding, setAdding] = useState(false);

  const [renaming, setRenaming] = useState<{ id: number; name: string } | null>(null);
  const [deleting, setDeleting] = useState<Project | null>(null);
  const [keepRecords, setKeepRecords] = useState(false); // 默认彻底删除：删除后不再计入统计
  const [busy, setBusy] = useState(false);

  const map = useMemo(() => projectMap(projectsAll), [projectsAll]);
  const statsByProject = useMemo(() => new Map(overview.projects.map((s) => [s.project_id, s])), [overview]);
  const unconfirmed = useMemo(() => records.filter((r) => r.status === 'unconfirmed'), [records]);
  // 已删除项目（仅归档保留历史记录，不计入任何统计）：从 records 汇总，不能依赖 overview（已排除已删除项目）
  const deletedWithRecords = useMemo(
    () =>
      projectsAll
        .filter((p) => p.deleted)
        .map((p) => {
          const list = records.filter((r) => r.project_id === p.id);
          return { project: p, count: list.length, total: list.reduce((sum, r) => sum + r.duration, 0) };
        })
        .filter((x) => x.count > 0),
    [projectsAll, records],
  );
  const errMsg = (e: unknown) => (e instanceof Error ? e.message : String(e));

  const addProject = async () => {
    const name = addName.trim();
    if (!name) {
      pushToast({ kind: 'warn', title: '请输入项目名称' });
      return;
    }
    setAdding(true);
    try {
      await api.invoke('add_project', name, addNote.trim(), addColor);
      setAddName('');
      setAddNote('');
      setAddColor(PALETTE[(PALETTE.indexOf(addColor) + 1) % PALETTE.length]);
      await tracker.refresh();
      pushToast({ kind: 'success', title: `已创建项目「${name}」` });
    } catch (e) {
      pushToast({ kind: 'error', title: '创建项目失败', message: errMsg(e) });
    } finally {
      setAdding(false);
    }
  };

  const saveRename = async () => {
    if (!renaming) return;
    const name = renaming.name.trim();
    if (!name) return;
    setBusy(true);
    try {
      await api.invoke('rename_project', renaming.id, name);
      setRenaming(null);
      await tracker.refresh();
      pushToast({ kind: 'success', title: '项目已重命名', message: name });
    } catch (e) {
      pushToast({ kind: 'error', title: '重命名失败', message: errMsg(e) });
    } finally {
      setBusy(false);
    }
  };

  const confirmDelete = async () => {
    if (!deleting) return;
    setBusy(true);
    try {
      await api.invoke('delete_project', deleting.id, keepRecords ? '1' : '0');
      pushToast({ kind: 'success', title: `已删除项目「${deleting.name}」`, message: keepRecords ? '历史记录仅归档保留，已不计入总统计。' : '历史记录已一并删除，总统计已同步更新。' });
      setDeleting(null);
      await tracker.refresh();
    } catch (e) {
      pushToast({ kind: 'error', title: '删除项目失败', message: errMsg(e) });
    } finally {
      setBusy(false);
    }
  };

  const purgeArchived = useCallback(
    async (id: number, name: string) => {
      try {
        await api.invoke('delete_project', id, '0'); // keep=0：连同归档记录彻底删除
        await tracker.refresh();
        pushToast({ kind: 'success', title: `已彻底清除「${name}」的归档记录` });
      } catch (e) {
        pushToast({ kind: 'error', title: '清除归档失败', message: e instanceof Error ? e.message : String(e) });
      }
    },
    [api, tracker, pushToast],
  );

  const confirmOne = useCallback(
    async (id: number, yes: boolean) => {
      try {
        await api.invoke(yes ? 'confirm_record' : 'discard_record', id);
        await tracker.refresh();
      } catch (e) {
        pushToast({ kind: 'error', title: yes ? '计入失败' : '丢弃失败', message: errMsg(e) });
      }
    },
    [api, tracker, pushToast],
  );

  const confirmAll = async (yes: boolean) => {
    if (unconfirmed.length === 0 || busy) return;
    setBusy(true);
    try {
      for (const r of unconfirmed) {
        await api.invoke(yes ? 'confirm_record' : 'discard_record', r.id);
      }
      await tracker.refresh();
      pushToast({ kind: 'success', title: yes ? `已将 ${unconfirmed.length} 条记录计入统计` : `已丢弃 ${unconfirmed.length} 条未确认记录` });
    } catch (e) {
      pushToast({ kind: 'error', title: '批量处理失败', message: errMsg(e) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="page-body">
      <PageHead title="项目" sub="新建项目、补确认未确认的时间，以及管理已有项目。" />

      {/* ---------- 新建项目 ---------- */}
      <div className="riser" style={{ '--i': 0 } as React.CSSProperties}>
        <TiltCard className="add-project" maxTilt={2}>
          <div className="add-form">
            <input
              className="text-input add-form__name"
              placeholder="项目名称，例如：论文写作"
              aria-label="项目名称"
              maxLength={40}
              value={addName}
              onChange={(e) => setAddName(e.target.value)}
              onKeyDown={(e) => e.key === 'Enter' && void addProject()}
            />
            <input
              className="text-input add-form__note"
              placeholder="备注（可选），例如：第三章 · 实验与结果"
              aria-label="项目备注"
              maxLength={80}
              value={addNote}
              onChange={(e) => setAddNote(e.target.value)}
              onKeyDown={(e) => e.key === 'Enter' && void addProject()}
            />
            <div className="palette" role="radiogroup" aria-label="项目颜色">
              {PALETTE.map((c) => (
                <button
                  key={c}
                  type="button"
                  role="radio"
                  aria-checked={addColor === c}
                  aria-label={`颜色 ${c}`}
                  className={`palette__swatch ${addColor === c ? 'is-active' : ''}`}
                  style={{ background: c, boxShadow: addColor === c ? `0 0 0 3px ${hexToRgba(c, 0.22)}, 0 6px 16px ${hexToRgba(c, 0.45)}` : undefined }}
                  onClick={() => setAddColor(c)}
                >
                  {addColor === c && <IconCheck size={14} strokeWidth={2.6} />}
                </button>
              ))}
            </div>
            <GlassButton variant="primary" icon={<IconPlus size={17} />} disabled={adding || !addName.trim()} onClick={() => void addProject()}>
              添加项目
            </GlassButton>
          </div>
        </TiltCard>
      </div>

      {/* ---------- 待确认记录 ---------- */}
      <div className="riser" style={{ '--i': 1 } as React.CSSProperties}>
        <TiltCard className={`unconfirmed-card ${unconfirmed.length > 0 ? 'has-items' : ''}`} maxTilt={2}>
          <div className="card-head">
            <div>
              <h2 className="card-title">
                待确认记录
                {unconfirmed.length > 0 && <span className="pill pill--warn card-title__pill">{unconfirmed.length} 条</span>}
              </h2>
              <p className="card-sub">确认超时、手动停止或异常退出留下的计时段，由你决定是否计入统计。</p>
            </div>
            {unconfirmed.length > 0 && (
              <div className="card-head__actions">
                <GlassButton variant="soft" size="sm" icon={<IconCheck size={15} />} disabled={busy} onClick={() => void confirmAll(true)}>
                  全部计入
                </GlassButton>
                <GlassButton variant="ghost" size="sm" icon={<IconX size={14} />} disabled={busy} onClick={() => void confirmAll(false)}>
                  全部丢弃
                </GlassButton>
              </div>
            )}
          </div>
          {unconfirmed.length === 0 ? (
            <div className="empty-inline">
              <IconCheck size={16} /> 没有待确认的记录，一切都很干净。
            </div>
          ) : (
            <div className="unconf-list">
              {unconfirmed.map((r) => {
                const p = map.get(r.project_id);
                const color = p?.color || '#8b95ff';
                return (
                  <div className="unconf-row" key={r.id}>
                    <span className="unconf-row__main">
                      <i className="dot" style={{ background: color, boxShadow: `0 0 10px ${color}` }} />
                      <span className="unconf-row__name">{p?.name ?? `#${r.project_id}`}</span>
                      <span className="unconf-row__meta">
                        {fmtTime(r.start_time)} 开始 · {fmtDur(r.duration)} · {sourceLabel(r.source)}
                      </span>
                    </span>
                    <span className="unconf-row__actions">
                      <GlassButton variant="soft" size="sm" icon={<IconCheck size={15} />} onClick={() => void confirmOne(r.id, true)}>
                        计入
                      </GlassButton>
                      <GlassButton variant="ghost" size="sm" icon={<IconX size={13} />} onClick={() => void confirmOne(r.id, false)}>
                        丢弃
                      </GlassButton>
                    </span>
                  </div>
                );
              })}
            </div>
          )}
        </TiltCard>
      </div>

      {/* ---------- 项目列表 ---------- */}
      <div className="riser" style={{ '--i': 2 } as React.CSSProperties}>
        <TiltCard className="projects-card" maxTilt={2}>
          <div className="card-head">
            <div>
              <h2 className="card-title">项目列表</h2>
              <p className="card-sub">共 {projects.length} 个项目 · 按颜色区分，在计时页可快速切换。</p>
            </div>
          </div>
          {projects.length === 0 ? (
            <div className="empty-inline">还没有项目。在上方输入名称即可创建第一个项目。</div>
          ) : (
            <div className="proj-list">
              <div className="proj-row proj-row--head">
                <span>项目</span>
                <span>今日</span>
                <span>本周</span>
                <span>累计</span>
                <span>待确认</span>
                <span className="proj-row__actions-head">操作</span>
              </div>
              {projects.map((p) => {
                const st = statsByProject.get(p.id);
                return (
                  <div className="proj-row" key={p.id}>
                    <span className="proj-row__name-cell">
                      <i className="proj-row__swatch" style={{ background: `linear-gradient(135deg, ${p.color}, ${hexToRgba(p.color, 0.45)})`, boxShadow: `0 4px 14px ${hexToRgba(p.color, 0.4)}` }} />
                      <span className="proj-row__text">
                        <b>{p.name}</b>
                        {p.note && <small>{p.note}</small>}
                      </span>
                    </span>
                    <span className="proj-row__num">{fmtDur(st?.today ?? 0)}</span>
                    <span className="proj-row__num">{fmtDur(st?.week ?? 0)}</span>
                    <span className="proj-row__num proj-row__num--strong">{fmtDur(st?.total ?? 0)}</span>
                    <span>
                      {(st?.unconfirmed_count ?? 0) > 0 ? <span className="pill pill--warn">{st?.unconfirmed_count} 条</span> : <span className="proj-row__muted">—</span>}
                    </span>
                    <span className="proj-row__actions">
                      <GlassButton variant="soft" size="sm" icon={<IconPlay size={14} />} onClick={() => onGoTimer(p.id)}>
                        去计时
                      </GlassButton>
                      <GlassButton variant="ghost" size="sm" icon={<IconPencil size={15} />} aria-label={`重命名 ${p.name}`} title="重命名" onClick={() => setRenaming({ id: p.id, name: p.name })} />
                      <GlassButton variant="ghost" size="sm" className="btn--danger-ghost" icon={<IconTrash size={15} />} aria-label={`删除 ${p.name}`} title="删除" onClick={() => { setKeepRecords(false); setDeleting(p); }} />
                    </span>
                  </div>
                );
              })}
            </div>
          )}
          {deletedWithRecords.length > 0 && (
            <div className="deleted-list">
              <div className="deleted-list__title">已删除并归档的项目（仅保留记录，不计入总统计）</div>
              {deletedWithRecords.map(({ project: p, count, total }) => (
                <div className="deleted-row" key={p.id}>
                  <i className="dot" style={{ background: p.color }} />
                  <span className="deleted-row__name">{p.name}</span>
                  <span className="deleted-row__meta">
                    已归档 {fmtDur(total)} · {count} 条记录
                  </span>
                  <GlassButton
                    variant="ghost"
                    size="sm"
                    className="btn--danger-ghost deleted-row__purge"
                    icon={<IconTrash size={14} />}
                    aria-label={`彻底清除 ${p.name} 的归档记录`}
                    title="彻底清除归档记录"
                    onClick={() => void purgeArchived(p.id, p.name)}
                  >
                    彻底清除
                  </GlassButton>
                </div>
              ))}
            </div>
          )}
        </TiltCard>
      </div>

      {/* ---------- 最近记录 ---------- */}
      <div className="riser" style={{ '--i': 3 } as React.CSSProperties}>
        <TiltCard className="records-card" maxTilt={2}>
          <div className="card-head">
            <div>
              <h2 className="card-title">最近记录</h2>
              <p className="card-sub">共 {records.length} 条记录（新 → 旧）</p>
            </div>
          </div>
          <RecordList records={records} projects={map} limit={14} />
        </TiltCard>
      </div>

      {/* ---------- 重命名弹窗 ---------- */}
      {renaming && (
        <Modal className="dialog" labelledBy="rename-title" onBackdrop={() => !busy && setRenaming(null)}>
          <h2 id="rename-title" className="dialog__title">
            重命名项目
          </h2>
          <p className="dialog__sub">仅修改显示名称，历史记录与统计数据保持不变。</p>
          <input
            className="text-input dialog__input"
            autoFocus
            maxLength={40}
            value={renaming.name}
            aria-label="新的项目名称"
            onChange={(e) => setRenaming({ ...renaming, name: e.target.value })}
            onKeyDown={(e) => {
              if (e.key === 'Enter') void saveRename();
              if (e.key === 'Escape') setRenaming(null);
            }}
          />
          <div className="dialog__actions">
            <GlassButton variant="primary" disabled={busy || !renaming.name.trim()} onClick={() => void saveRename()}>
              保存
            </GlassButton>
            <GlassButton variant="ghost" disabled={busy} onClick={() => setRenaming(null)}>
              取消
            </GlassButton>
          </div>
        </Modal>
      )}

      {/* ---------- 删除弹窗 ---------- */}
      {deleting && (
        <Modal className="dialog" labelledBy="delete-title" onBackdrop={() => !busy && setDeleting(null)}>
          <h2 id="delete-title" className="dialog__title">
            删除项目「{deleting.name}」？
          </h2>
          <p className="dialog__sub">删除后该项目立即从计时页、项目列表和总统计中移除，它的时间不再计入今日 / 本周 / 本月 / 累计。</p>
          <label className="dialog__switch">
            <span>
              <b>保留历史记录（仅归档）</b>
              <small>关闭（默认）：连同历史记录一并彻底删除，不可恢复；开启：历史记录仅作归档保留在项目页底部，同样不计入任何统计。</small>
            </span>
            <Switch checked={keepRecords} onChange={setKeepRecords} label="保留历史记录（仅归档）" />
          </label>
          <div className="dialog__actions">
            <GlassButton variant="danger" disabled={busy} icon={<IconTrash size={16} />} onClick={() => void confirmDelete()}>
              删除项目
            </GlassButton>
            <GlassButton variant="ghost" disabled={busy} onClick={() => setDeleting(null)}>
              取消
            </GlassButton>
          </div>
        </Modal>
      )}
    </div>
  );
}