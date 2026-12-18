import { usePointerLight } from '../hooks/usePointerLight';

/** 全局指针光斑（600px 柔光，带 lerp 阻尼拖尾与静止消散）。 */
export function PointerLight() {
  const ref = usePointerLight<HTMLDivElement>();
  return <div ref={ref} className="pointer-light" aria-hidden="true" />;
}