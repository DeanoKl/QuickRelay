import type { SnapTargets } from "../types";

/** One guide line drawn by the snap-guide layer. */
export interface GuideLine {
  /** Percentage of the monitor width or height, 0..100. */
  percent: number;
  kind: "edge" | "quarter" | "third" | "center" | "golden";
  axis: "x" | "y";
}

const percent = (value: number, origin: number, extent: number) => {
  const span = Math.max(1, extent);
  return Math.min(100, Math.max(0, ((value - origin) / span) * 100));
};

/**
 * Turns the backend's snap targets into guide lines.
 *
 * Only the lines the engine actually snaps to are returned, so the guides can never promise a
 * placement that dragging would not honour. Off-screen targets (negative percentages) are dropped.
 */
export function guideLines(targets: SnapTargets, monitorX: number, monitorY: number, monW: number, monH: number): GuideLine[] {
  const xs: Array<[number, GuideLine["kind"]]> = [
    [targets.left, "edge"],
    [targets.quarter_x, "quarter"],
    [targets.third_x, "third"],
    [targets.center_x, "center"],
    [targets.two_thirds_x, "third"],
    [targets.three_quarters_x, "quarter"],
    [targets.golden_x0, "golden"],
    [targets.golden_x1, "golden"],
    [targets.right, "edge"],
  ];
  const ys: Array<[number, GuideLine["kind"]]> = [
    [targets.top, "edge"],
    [targets.quarter_y, "quarter"],
    [targets.third_y, "third"],
    [targets.center_y, "center"],
    [targets.two_thirds_y, "third"],
    [targets.three_quarters_y, "quarter"],
    [targets.golden_y0, "golden"],
    [targets.golden_y1, "golden"],
    [targets.bottom, "edge"],
  ];
  const out: GuideLine[] = [];
  for (const [value, kind] of xs) {
    const p = percent(value, monitorX, monW);
    if (p >= 0 && p <= 100) out.push({ percent: p, kind, axis: "x" });
  }
  for (const [value, kind] of ys) {
    const p = percent(value, monitorY, monH);
    if (p >= 0 && p <= 100) out.push({ percent: p, kind, axis: "y" });
  }
  return out;
}

/**
 * The snap target the overlay would land on for `position`, mirroring the backend's `snap_axis`:
 * only lines within the snap distance count, ties go to the nearer line.
 *
 * Used for the live hint in the guide badge, not for the actual positioning: the backend has the
 * final say when the drag ends.
 */
export function nearestTarget(position: number, targets: number[], distance: number): number | null {
  let best: number | null = null;
  let bestDelta = Infinity;
  for (const t of targets) {
    const delta = Math.abs(t - position);
    if (delta <= distance && delta < bestDelta) {
      best = t;
      bestDelta = delta;
    }
  }
  return best;
}
