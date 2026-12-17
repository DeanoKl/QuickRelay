/**
 * Hand-drawn inline SVG in the app's stroke style: 24 viewBox, 1.8 stroke,
 * round caps and joins. Nav icons use the exact path data from the app's
 * App.tsx NAV_ITEMS.
 */

type IconProps = {
  className?: string;
  size?: number;
};

function stroke(size: number) {
  return {
    width: size,
    height: size,
    viewBox: "0 0 24 24",
    fill: "none",
    stroke: "currentColor",
    strokeWidth: 1.8,
    strokeLinecap: "round" as const,
    strokeLinejoin: "round" as const,
    "aria-hidden": true,
    focusable: false,
  };
}

export function NavIcon({ label, className, size = 16 }: IconProps & { label: string }) {
  const icons = NAV_ICON_PATHS as Record<string, string | undefined>;
  const d = icons[label];
  return (
    <svg {...stroke(size)} className={className}>
      <path d={d ?? "M5 12h14"} />
    </svg>
  );
}

export const NAV_ICON_PATHS = {
  "Quick Chats": "M4 5h16v10H9l-5 4V5z",
  "Buttons & Keys":
    "M6 9h12a3 3 0 0 1 3 3v1a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3v-1a3 3 0 0 1 3-3zM8 11v3M6.5 12.5h3M16 12h.01M18 13.5h.01",
  "Score Tracker": "M5 20V10M12 20V4M19 20v-7",
  "In-Game Overlays": "M3 5h18v12H3zM8 21h8M12 17v4",
  "Look & Feel":
    "M12 3a9 9 0 1 0 0 18c1 0 1.5-.8 1.5-1.5 0-.9-.7-1.2-.7-2 0-.8.7-1.5 1.5-1.5H17a4 4 0 0 0 4-4c0-5-4-9-9-9zM7.5 11h.01M10 7.5h.01M14.5 7.5h.01",
  Backups: "M4 7h16v13H4zM4 7l2-3h12l2 3M10 12h4",
  "Setup Guide": "M12 3l2.5 5 5.5.8-4 3.9.9 5.5L12 15.6 7.1 18.2l.9-5.5-4-3.9 5.5-.8z",
  "Activity Log": "M5 4h14v16H5zM8 8h8M8 12h8M8 16h5",
} as const;

export function IconArrowRight({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M5 12h14M13 6l6 6-6 6" />
    </svg>
  );
}

export function IconArrowDown({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M12 5v14M6 13l6 6 6-6" />
    </svg>
  );
}

/** Replay: a circular arrow, for "run that step again". */
export function IconReplay({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M4 12a8 8 0 1 0 2.6-5.9M4 4v4.5h4.5" />
    </svg>
  );
}

export function IconDownload({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M12 4v11M7.5 10.5L12 15l4.5-4.5M4.5 19.5h15" />
    </svg>
  );
}

export function IconCheck({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M4.5 12.5l4.5 4.5L19.5 6.5" />
    </svg>
  );
}

export function IconChevronDown({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M6 9l6 6 6-6" />
    </svg>
  );
}

export function IconCopy({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M9 9h10v11H9zM5 15V4h10" />
    </svg>
  );
}

export function IconTerminal({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M4 5h16v14H4zM7.5 9.5L10 12l-2.5 2.5M12.5 14.5H16" />
    </svg>
  );
}

export function IconGamepad({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M6 9h12a3 3 0 0 1 3 3v1a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3v-1a3 3 0 0 1 3-3zM8 11v3M6.5 12.5h3M16 12h.01M18 13.5h.01" />
    </svg>
  );
}

export function IconKeyboard({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M3 7h18v10H3zM7 11h.01M11 11h.01M15 11h.01M8 14h8" />
    </svg>
  );
}

export function IconLock({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3" />
    </svg>
  );
}

export function IconUnlock({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 6.9-1" />
    </svg>
  );
}

export function IconSend({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M4 12l16-7-6 15-2.5-6.5L4 12z" />
    </svg>
  );
}

export function IconMonitor({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M3 5h18v12H3zM8 21h8M12 17v4" />
    </svg>
  );
}

export function IconUsb({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M12 3v12M12 15l-3-3M12 15l3-3M12 9l-3-3M9 6v-1M12 4v2M15 12v-2M8 21h8v-2a4 4 0 0 0-8 0v2z" />
    </svg>
  );
}

export function IconShield({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M12 3l7 3v6c0 4.5-3 7.5-7 9-4-1.5-7-4.5-7-9V6l7-3zM9 12l2 2 4-4" />
    </svg>
  );
}

export function IconOffline({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M4 4l16 16M9 9a6 6 0 0 1 6 6M5.5 12a6.5 6.5 0 0 1 2-4.7M18.5 12a6.5 6.5 0 0 0-.6-2.7M12 18h.01" />
    </svg>
  );
}

export function IconCoins({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M12 3c4.4 0 8 1.8 8 4s-3.6 4-8 4-8-1.8-8-4 3.6-4 8-4zM4 7v10c0 2.2 3.6 4 8 4s8-1.8 8-4V7M4 12c0 2.2 3.6 4 8 4s8-1.8 8-4" />
    </svg>
  );
}

export function IconScale({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M12 4v16M6 20h12M5 8h14M5 8l-2.5 6a3 3 0 0 0 5 0L5 8zM19 8l-2.5 6a3 3 0 0 0 5 0L19 8z" />
    </svg>
  );
}

export function IconMenu({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M4 7h16M4 12h16M4 17h10" />
    </svg>
  );
}

export function IconClose({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M6 6l12 12M18 6L6 18" />
    </svg>
  );
}

export function IconScroll({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M12 3v10M8.5 9.5L12 13l3.5-3.5M12 21h.01" />
    </svg>
  );
}

export function IconMouse({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M7 9a5 5 0 0 1 10 0v6a5 5 0 0 1-10 0V9zM12 4v5" />
    </svg>
  );
}

export function IconInfo({ className, size = 16 }: IconProps) {
  return (
    <svg {...stroke(size)} className={className}>
      <path d="M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 11v5M12 7.5h.01" />
    </svg>
  );
}

/** The pointer itself: a small arrow like a Windows cursor, drawn to the icon grid. */
export function CursorArrow({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 16 24" className={className} aria-hidden="true" focusable="false">
      <path
        d="M1.5 1.5v18l4.6-4.3 3.1 7.2 3-1.3-3.1-7.1h6.3z"
        fill="currentColor"
        stroke="#081016"
        strokeWidth="1.2"
        strokeLinejoin="round"
      />
    </svg>
  );
}
