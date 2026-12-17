import type { Direction } from "../types";

type DPadProps = {
  direction: Direction;
  /** Active direction; omit for an unscoped pad. Use `null` inside the replica. */
  active?: Direction | null;
  className?: string;
  label?: string;
  /** When present the pad is announced (overlay); otherwise decorative (rows). */
  title?: string;
  /** Which fill an unfocused arm uses: the chrome pad's slate, or the app's cyan. */
  tone?: "slate" | "app";
};

const DIM_FILL = "rgba(148, 163, 184, 0.22)";
const DIM_STROKE = "rgba(148, 163, 184, 0.45)";
const APP_DIM_FILL = "rgba(154, 165, 181, 0.2)";
const APP_DIM_STROKE = "rgba(154, 165, 181, 0.4)";

/**
 * PlayStation-style 4-way D-Pad with tapered pentagon buttons. Path data is
 * copied from the app's `src/components/DPadIcon.tsx`; the active direction
 * uses the signal colour so the pad reads in greyscale too.
 */
export function DPad({ direction, active = null, className, title, tone = "slate" }: DPadProps) {
  const lit = tone === "app" ? "var(--app-accent)" : "var(--amber)";
  const dimFill = tone === "app" ? APP_DIM_FILL : DIM_FILL;
  const dimStroke = tone === "app" ? APP_DIM_STROKE : DIM_STROKE;
  const fillFor = (dir: Direction) => (dir === active ? lit : dimFill);
  const strokeFor = (dir: Direction) => (dir === active ? lit : dimStroke);
  const props = title
    ? { role: "img" as const, "aria-label": title }
    : { "aria-hidden": true as const, focusable: false };

  return (
    <svg
      viewBox="0 0 32 32"
      fill="none"
      className={className ? `dp ${className}` : "dp"}
      data-dir={direction}
      {...props}
    >
      <path
        d="M12.5 3.5C12.5 2.95 12.95 2.5 13.5 2.5H18.5C19.05 2.5 19.5 2.95 19.5 3.5V10.2L16 13.5L12.5 10.2V3.5Z"
        fill={fillFor("Up")}
        stroke={strokeFor("Up")}
        strokeWidth="1.2"
        strokeLinejoin="round"
      />
      <path
        d="M12.5 28.5C12.5 29.05 12.95 29.5 13.5 29.5H18.5C19.05 29.5 19.5 29.05 19.5 28.5V21.8L16 18.5L12.5 21.8V28.5Z"
        fill={fillFor("Down")}
        stroke={strokeFor("Down")}
        strokeWidth="1.2"
        strokeLinejoin="round"
      />
      <path
        d="M3.5 12.5C2.95 12.5 2.5 12.95 2.5 13.5V18.5C2.5 19.05 2.95 19.5 3.5 19.5H10.2L13.5 16L10.2 12.5H3.5Z"
        fill={fillFor("Left")}
        stroke={strokeFor("Left")}
        strokeWidth="1.2"
        strokeLinejoin="round"
      />
      <path
        d="M28.5 12.5C29.05 12.5 29.5 12.95 29.5 13.5V18.5C29.5 19.05 29.05 19.5 28.5 19.5H21.8L18.5 16L21.8 12.5H28.5Z"
        fill={fillFor("Right")}
        stroke={strokeFor("Right")}
        strokeWidth="1.2"
        strokeLinejoin="round"
      />
      <circle cx="16" cy="16" r="2.2" fill="rgba(15, 23, 42, 0.7)" stroke={DIM_STROKE} strokeWidth="0.9" />
    </svg>
  );
}
