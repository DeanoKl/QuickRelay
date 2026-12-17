import { useEffect, useRef } from "react";

type GhostCursorProps = {
  /** Target in the app window's own pixels (the stage is 1280 x 800). */
  x: number;
  y: number;
  phase: "hidden" | "rest" | "press" | "typing";
  reduced?: boolean;
  /** The story engine writes position straight to this element on every tick. */
  rootRef?: (el: HTMLDivElement | null) => void;
};

/**
 * The pointer the walkthrough moves around. React decides where it is and what it
 * is doing; the travel and the press squish are CSS transitions and the click
 * ripple is a Web Animation, so no JS runs per frame.
 *
 * Coordinates are pixels inside the app window, which is a fixed 1280 x 800, so a
 * target lands on the same control at every viewport size. The pointer's hotspot is
 * its top-left corner, which is also how a real cursor behaves.
 */
export function GhostCursor({ x, y, phase, reduced = false, rootRef }: GhostCursorProps) {
  const rippleRef = useRef<HTMLSpanElement>(null);

  // One ripple per acknowledged click.
  useEffect(() => {
    const el = rippleRef.current;
    if (phase !== "press" || reduced || !el) return;
    el.getAnimations().forEach((a) => a.cancel());
    el.animate(
      [
        { opacity: 0.9, transform: "scale(0.2)" },
        { opacity: 0, transform: "scale(1)" },
      ],
      { duration: 460, easing: "cubic-bezier(0.16, 1, 0.3, 1)" }
    );
  }, [phase, reduced]);

  const pressed = phase === "press";
  const ms = reduced ? 0 : 1;

  return (
    <div
      className="ghost"
      ref={rootRef}
      aria-hidden="true"
      data-phase={phase}
      style={{
        left: `${x.toFixed(1)}px`,
        top: `${y.toFixed(1)}px`,
        opacity: phase === "hidden" ? 0 : 1,
        transform: `scale(${pressed ? 0.82 : 1})`,
        transition: `left ${640 * ms}ms cubic-bezier(0.16, 1, 0.3, 1), top ${640 * ms}ms cubic-bezier(0.16, 1, 0.3, 1), opacity ${
          220 * ms
        }ms linear, transform ${90 * ms}ms cubic-bezier(0.3, 0, 0.2, 1)`,
      }}
    >
      <span ref={rippleRef} className="ghost__ripple" />
      <svg viewBox="0 0 16 24" style={{ color: "var(--text-primary)" }} focusable="false">
        <path
          d="M1.5 1.5v18l4.6-4.3 3.1 7.2 3-1.3-3.1-7.1h6.3z"
          fill="currentColor"
          stroke="#05070a"
          strokeWidth="1.2"
          strokeLinejoin="round"
        />
      </svg>
    </div>
  );
}
