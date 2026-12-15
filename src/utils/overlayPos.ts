/**
 * Converts a physical window coordinate to a clamped normalised monitor ratio (0.0..0.96),
 * matching the Rust backend's `update_overlay_position_from_physical` bounds.
 */
export function normalizeOverlayPos(
  physX: number,
  physY: number,
  monitorWidth: number,
  monitorHeight: number
): { x: number; y: number; xPct: number; yPct: number } {
  const w = Math.max(1, monitorWidth);
  const h = Math.max(1, monitorHeight);
  const clamp = (n: number) => Math.min(0.96, Math.max(0, n));
  const x = clamp(physX / w);
  const y = clamp(physY / h);
  return {
    x,
    y,
    xPct: Math.round(x * 100),
    yPct: Math.round(y * 100),
  };
}
