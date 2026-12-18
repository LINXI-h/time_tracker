/**
 * 线条图标集合。每个图形都带 pathLength=1，配合 CSS `.icon--draw` 可做路径描边绘制动画；
 * 描边粗细 / 端点 / 拐角统一，视觉上和 Win11 的 Segoe Fluent Icons 保持同一气质。
 */
import type { CSSProperties, ReactNode } from 'react';

export interface IconProps {
  size?: number;
  className?: string;
  strokeWidth?: number;
  style?: CSSProperties;
}

function Svg({ size = 20, className = '', strokeWidth = 1.7, style, children }: IconProps & { children: ReactNode }) {
  return (
    <svg
      className={`icon ${className}`}
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={strokeWidth}
      strokeLinecap="round"
      strokeLinejoin="round"
      style={style}
      aria-hidden="true"
      focusable="false"
    >
      {children}
    </svg>
  );
}

export const IconTimer = (p: IconProps) => (
  <Svg {...p}>
    <circle cx="12" cy="12.5" r="8.5" pathLength={1} />
    <path d="M12 8v4.6l3.1 2" pathLength={1} />
  </Svg>
);

export const IconFolder = (p: IconProps) => (
  <Svg {...p}>
    <path d="M3.5 7.5a2 2 0 0 1 2-2h4l2 2.2h7a2 2 0 0 1 2 2v7.8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z" pathLength={1} />
  </Svg>
);

export const IconChart = (p: IconProps) => (
  <Svg {...p}>
    <path d="M4.5 19.5h15" pathLength={1} />
    <path d="M7.5 19.5v-6" pathLength={1} />
    <path d="M12 19.5V6.5" pathLength={1} />
    <path d="M16.5 19.5v-9" pathLength={1} />
  </Svg>
);

export const IconSettings = (p: IconProps) => (
  <Svg {...p}>
    <path d="M4.5 7.5h6M14.5 7.5h5M4.5 16.5h3M11.5 16.5h8" pathLength={1} />
    <circle cx="12.5" cy="7.5" r="2" pathLength={1} />
    <circle cx="9.5" cy="16.5" r="2" pathLength={1} />
  </Svg>
);

export const IconPlay = (p: IconProps) => (
  <Svg {...p}>
    <path d="M8 5.6v12.8a.6.6 0 0 0 .92.5l10-6.4a.6.6 0 0 0 0-1l-10-6.4A.6.6 0 0 0 8 5.6z" pathLength={1} />
  </Svg>
);

export const IconPause = (p: IconProps) => (
  <Svg {...p}>
    <path d="M9 5.5v13M15 5.5v13" pathLength={1} />
  </Svg>
);

export const IconStop = (p: IconProps) => (
  <Svg {...p}>
    <rect x="6.5" y="6.5" width="11" height="11" rx="2.4" pathLength={1} />
  </Svg>
);

export const IconPlus = (p: IconProps) => (
  <Svg {...p}>
    <path d="M12 5.5v13M5.5 12h13" pathLength={1} />
  </Svg>
);

export const IconCheck = (p: IconProps) => (
  <Svg {...p}>
    <path d="M5 12.6l4.4 4.4L19 7.2" pathLength={1} />
  </Svg>
);

export const IconX = (p: IconProps) => (
  <Svg {...p}>
    <path d="M6.5 6.5l11 11M17.5 6.5l-11 11" pathLength={1} />
  </Svg>
);

export const IconTrash = (p: IconProps) => (
  <Svg {...p}>
    <path d="M5 7.5h14M9.5 7.5V5.8a1 1 0 0 1 1-1h3a1 1 0 0 1 1 1v1.7M7 7.5l.8 11a1.6 1.6 0 0 0 1.6 1.5h5.2a1.6 1.6 0 0 0 1.6-1.5l.8-11M10.4 11v5.4M13.6 11v5.4" pathLength={1} />
  </Svg>
);

export const IconPencil = (p: IconProps) => (
  <Svg {...p}>
    <path d="M4.8 19.2l.9-4 10.6-10.6a1.8 1.8 0 0 1 2.6 0l.5.5a1.8 1.8 0 0 1 0 2.6L8.8 18.3z" pathLength={1} />
    <path d="M14.8 6.2l3 3" pathLength={1} />
  </Svg>
);

export const IconDownload = (p: IconProps) => (
  <Svg {...p}>
    <path d="M12 4.5v10.5M7.8 11l4.2 4.2L16.2 11M5 19.5h14" pathLength={1} />
  </Svg>
);

export const IconBell = (p: IconProps) => (
  <Svg {...p}>
    <path d="M6.5 16.5v-5a5.5 5.5 0 0 1 11 0v5l1.4 1.8H5.1z" pathLength={1} />
    <path d="M10.2 20.3a1.9 1.9 0 0 0 3.6 0" pathLength={1} />
  </Svg>
);

export const IconVolume = (p: IconProps) => (
  <Svg {...p}>
    <path d="M4.5 9.8h3l4-3.3v11l-4-3.3h-3z" pathLength={1} />
    <path d="M14.8 9.2a4 4 0 0 1 0 5.6M17.4 6.8a7.4 7.4 0 0 1 0 10.4" pathLength={1} />
  </Svg>
);

export const IconSun = (p: IconProps) => (
  <Svg {...p}>
    <circle cx="12" cy="12" r="4" pathLength={1} />
    <path d="M12 3.2v2M12 18.8v2M3.2 12h2M18.8 12h2M5.8 5.8l1.4 1.4M16.8 16.8l1.4 1.4M18.2 5.8l-1.4 1.4M7.2 16.8l-1.4 1.4" pathLength={1} />
  </Svg>
);

export const IconMoon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M19.5 14.2A7.8 7.8 0 0 1 9.8 4.5a7.9 7.9 0 1 0 9.7 9.7z" pathLength={1} />
  </Svg>
);

export const IconChevronDown = (p: IconProps) => (
  <Svg {...p}>
    <path d="M6.5 9.2l5.5 5.4 5.5-5.4" pathLength={1} />
  </Svg>
);

export const IconRotate = (p: IconProps) => (
  <Svg {...p}>
    <path d="M5.2 12a6.8 6.8 0 1 1 2 4.8" pathLength={1} />
    <path d="M4.8 15.6l2.4-3.6 3.4 2.2" pathLength={1} />
  </Svg>
);

export const IconAlert = (p: IconProps) => (
  <Svg {...p}>
    <path d="M12 4.2l8.6 14.6a1 1 0 0 1-.86 1.5H4.26a1 1 0 0 1-.86-1.5z" pathLength={1} />
    <path d="M12 9.6v4.4" pathLength={1} />
    <circle cx="12" cy="16.9" r="0.6" fill="currentColor" stroke="none" />
  </Svg>
);

export const IconInfo = (p: IconProps) => (
  <Svg {...p}>
    <circle cx="12" cy="12" r="8.5" pathLength={1} />
    <path d="M12 11v5.2" pathLength={1} />
    <circle cx="12" cy="8" r="0.7" fill="currentColor" stroke="none" />
  </Svg>
);

export const IconSpark = (p: IconProps) => (
  <Svg {...p}>
    <path d="M12 3.5l1.9 5.6 5.6 1.9-5.6 1.9L12 18.5l-1.9-5.6L4.5 11l5.6-1.9z" pathLength={1} />
  </Svg>
);

export const IconHourglass = (p: IconProps) => (
  <Svg {...p}>
    <path d="M7 4.5h10M7 19.5h10M8 4.5v2.8c0 2 4 3.4 4 4.7 0 1.3-4 2.7-4 4.7v2.8M16 4.5v2.8c0 2-4 3.4-4 4.7 0 1.3 4 2.7 4 4.7v2.8" pathLength={1} />
  </Svg>
);

export const IconArrowRight = (p: IconProps) => (
  <Svg {...p}>
    <path d="M5 12h13.5M13 6.5l5.5 5.5-5.5 5.5" pathLength={1} />
  </Svg>
);

/** 品牌 Logo：渐变圆角方块 + 白色秒针圆环（非描边图标，用于侧边栏顶部） */
export function LogoMark({ size = 34 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 40 40" aria-hidden="true">
      <defs>
        <linearGradient id="tt-logo-bg" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#8b8cff" />
          <stop offset="55%" stopColor="#6aa8ff" />
          <stop offset="100%" stopColor="#48dcf2" />
        </linearGradient>
        <linearGradient id="tt-logo-shine" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="rgba(255,255,255,0.55)" />
          <stop offset="45%" stopColor="rgba(255,255,255,0)" />
        </linearGradient>
      </defs>
      <rect x="1" y="1" width="38" height="38" rx="12" fill="url(#tt-logo-bg)" />
      <rect x="1" y="1" width="38" height="38" rx="12" fill="url(#tt-logo-shine)" />
      <circle cx="20" cy="21" r="10" fill="none" stroke="rgba(255,255,255,0.95)" strokeWidth="2.4" />
      <path d="M20 15.2V21l4 2.6" fill="none" stroke="rgba(255,255,255,0.95)" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round" />
      <circle cx="20" cy="21" r="1.4" fill="#fff" />
    </svg>
  );
}