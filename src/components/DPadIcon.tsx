import type { Direction } from "../types";

interface DPadIconProps {
  direction: Direction;
  size?: number;
  activeColor?: string;
}

/**
 * PlayStation-style 4-way D-Pad icon highlighting the active direction
 * (Up, Down, Left, or Right) with a crisp directional arrow.
 */
export function DPadIcon({
  direction,
  size = 24,
  activeColor = "var(--accent-cyan, #22d3ee)",
}: DPadIconProps) {
  const dimFill = "rgba(148, 163, 184, 0.22)";
  const dimStroke = "rgba(148, 163, 184, 0.45)";

  const fillFor = (dir: Direction) => (dir === direction ? activeColor : dimFill);
  const strokeFor = (dir: Direction) => (dir === direction ? activeColor : dimStroke);

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 32 32"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      aria-label={`D-Pad ${direction}`}
      style={{ flexShrink: 0, display: "inline-block", verticalAlign: "middle" }}
    >
      <title>D-Pad {direction}</title>
      {/* Up button (PlayStation tapered pentagon) */}
      <path
        d="M12.5 3.5C12.5 2.95 12.95 2.5 13.5 2.5H18.5C19.05 2.5 19.5 2.95 19.5 3.5V10.2L16 13.5L12.5 10.2V3.5Z"
        fill={fillFor("Up")}
        stroke={strokeFor("Up")}
        strokeWidth="1.2"
        strokeLinejoin="round"
      />
      {/* Down button */}
      <path
        d="M12.5 28.5C12.5 29.05 12.95 29.5 13.5 29.5H18.5C19.05 29.5 19.5 29.05 19.5 28.5V21.8L16 18.5L12.5 21.8V28.5Z"
        fill={fillFor("Down")}
        stroke={strokeFor("Down")}
        strokeWidth="1.2"
        strokeLinejoin="round"
      />
      {/* Left button */}
      <path
        d="M3.5 12.5C2.95 12.5 2.5 12.95 2.5 13.5V18.5C2.5 19.05 2.95 19.5 3.5 19.5H10.2L13.5 16L10.2 12.5H3.5Z"
        fill={fillFor("Left")}
        stroke={strokeFor("Left")}
        strokeWidth="1.2"
        strokeLinejoin="round"
      />
      {/* Right button */}
      <path
        d="M28.5 12.5C29.05 12.5 29.5 12.95 29.5 13.5V18.5C29.5 19.05 29.05 19.5 28.5 19.5H21.8L18.5 16L21.8 12.5H28.5Z"
        fill={fillFor("Right")}
        stroke={strokeFor("Right")}
        strokeWidth="1.2"
        strokeLinejoin="round"
      />
      {/* Center PlayStation recessed ring */}
      <circle cx="16" cy="16" r="2.2" fill="rgba(15, 23, 42, 0.7)" stroke={dimStroke} strokeWidth="0.9" />
    </svg>
  );
}
