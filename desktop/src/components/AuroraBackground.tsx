/** 极光背景：3~4 个缓慢漂移的色团 + 细噪点纹理 + 暗角，作为毛玻璃的“透光来源”。纯装饰，不接收指针事件。 */
export function AuroraBackground() {
  return (
    <div className="aurora" aria-hidden="true">
      <div className="aurora__blob aurora__blob--a" />
      <div className="aurora__blob aurora__blob--b" />
      <div className="aurora__blob aurora__blob--c" />
      <div className="aurora__blob aurora__blob--d" />
      <div className="aurora__noise" />
      <div className="aurora__vignette" />
    </div>
  );
}