import { useEffect, useRef } from "react";

type NumberRollProps = {
  value: number;
  /** Always show a leading sign (the app renders "+3" / "-1"). */
  signed?: boolean;
  className?: string;
  /** Short, unique string so two rolls on one page never share a GSAP target. */
  id: string;
  reduced?: boolean;
};

/**
 * Odometer-style number. The incoming digits rise from below while the old
 * ones leave upward, like a scoreboard flap. Uses the Web Animations API, so it
 * needs no scroll machinery and no React state per frame. Screen readers get a
 * single stable text node.
 */
export function NumberRoll({ value, signed = true, className, id, reduced = false }: NumberRollProps) {
  const hostRef = useRef<HTMLSpanElement>(null);
  const shown = Math.abs(value);
  const sign = signed ? (value >= 0 ? "+" : "-") : "";

  useEffect(() => {
    const host = hostRef.current;
    if (!host || reduced) return;
    const rows = Array.from(host.querySelectorAll<HTMLElement>("[data-digits]"));
    rows.forEach((row, rowIndex) => {
      row.querySelectorAll<HTMLElement>("[data-digit]").forEach((digit, i) => {
        digit.animate([{ transform: "translateY(-100%)" }, { transform: "translateY(0)" }], {
          duration: 520 + i * 40,
          delay: rowIndex * 60,
          easing: "cubic-bezier(0.16, 1, 0.3, 1)",
          fill: "both",
        });
      });
    });
  }, [value, reduced]);

  const text = `${sign}${shown}`;

  return (
    <span ref={hostRef} className={className} data-roll={id}>
      <span className="sr-only">{text}</span>
      <span aria-hidden="true" style={{ display: "inline-flex" }}>
        <span>{sign}</span>
        <span style={{ display: "inline-flex", overflow: "hidden", lineHeight: 1 }}>
          <span data-digits="digits" style={{ display: "inline-flex" }}>
            {Array.from(String(shown)).map((d, i) => (
              <span
                key={`${d}-${i}-${String(value)}`}
                data-digit="digit"
                style={{ display: "inline-block", willChange: "transform" }}
              >
                {d}
              </span>
            ))}
          </span>
        </span>
      </span>
    </span>
  );
}
