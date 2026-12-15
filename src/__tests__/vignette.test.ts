import { describe, expect, it } from "vitest";
import { computeVignetteFrame } from "../utils/vignette";

describe("computeVignetteFrame", () => {
  it("transitions yellow -> orange -> red and grows more prominent toward kickoff", () => {
    const start = computeVignetteFrame(0, 3000);
    const mid = computeVignetteFrame(1500, 3000);
    const end = computeVignetteFrame(2950, 3000);

    expect(start.color).toBe("rgb(250, 204, 21)");
    expect(mid.color).toBe("rgb(249, 115, 22)");
    expect(end.color.startsWith("rgb(239,")).toBe(true);
    expect(end.spreadPx).toBeGreaterThan(start.spreadPx);
    expect(end.borderPx).toBeGreaterThanOrEqual(start.borderPx);
  });

  it("pulses brighter at the start of each 1-second beat than at the end", () => {
    const beatStart = computeVignetteFrame(1000, 3500);
    const beatEnd = computeVignetteFrame(1900, 3500);
    expect(beatStart.alpha).toBeGreaterThan(beatEnd.alpha);
    expect(beatStart.spreadPx).toBeGreaterThan(beatEnd.spreadPx);
  });

  it("respects custom colors, thickness, and intensity", () => {
    const custom = computeVignetteFrame(0, {
      durationMs: 4000,
      startColor: "#22d3ee",
      midColor: "#a855f7",
      endColor: "#ec4899",
      thickness: 2.0,
      intensity: 1.5,
    });
    expect(custom.color).toBe("rgb(34, 211, 238)");
    expect(custom.spreadPx).toBeGreaterThan(70);
    expect(custom.alpha).toBeGreaterThan(0.7);
  });
});
