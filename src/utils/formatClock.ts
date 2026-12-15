/** Formats remaining match seconds as `M:SS`, or `--:--` when no clock is available. */
export function formatClock(secs: number | null): string {
  if (secs === null || !Number.isFinite(secs) || secs < 0) {
    return "--:--";
  }
  const whole = Math.floor(secs);
  const mins = Math.floor(whole / 60);
  const rem = whole % 60;
  return `${mins}:${rem.toString().padStart(2, "0")}`;
}
