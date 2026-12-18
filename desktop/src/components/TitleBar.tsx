/**
 * 自绘标题栏：Win11 隐藏标题栏（titleBarStyle: 'hidden'）后用整条区域作为拖拽区，
 * 右侧留给系统窗口按钮浮层（titleBarOverlay，高 40px），所以内容区右侧留出约 150px。
 */
export function TitleBar({ title }: { title: string }) {
  return (
    <header className="titlebar">
      <div className="titlebar__crumbs">
        <span className="titlebar__brand">时间统计</span>
        <span className="titlebar__sep">/</span>
        <span className="titlebar__page" key={title}>
          {title}
        </span>
      </div>
    </header>
  );
}