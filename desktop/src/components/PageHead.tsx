import type { ReactNode } from 'react';

/** 页面标题区：大标题（600）+ 说明文字（60% 透明度）+ 右侧操作区。 */
export function PageHead({ title, sub, children }: { title: string; sub?: string; children?: ReactNode }) {
  return (
    <div className="page-head">
      <div className="page-head__text">
        <h1 className="page-head__title">{title}</h1>
        {sub && <p className="page-head__sub">{sub}</p>}
      </div>
      {children && <div className="page-head__extra">{children}</div>}
    </div>
  );
}