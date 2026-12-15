import { describe, expect, it } from "vitest";
import { normalizeOverlayPos } from "../utils/overlayPos";

describe("normalizeOverlayPos", () => {
  it("normalises and clamps physical coordinates to 0.0..0.96", () => {
    const mid = normalizeOverlayPos(806, 950, 1920, 1080);
    expect(mid.xPct).toBe(42);
    expect(mid.yPct).toBe(88);

    const neg = normalizeOverlayPos(-50, -10, 1920, 1080);
    expect(neg.x).toBe(0);
    expect(neg.y).toBe(0);

    const max = normalizeOverlayPos(2500, 1400, 1920, 1080);
    expect(max.x).toBe(0.96);
    expect(max.y).toBe(0.96);
    expect(max.xPct).toBe(96);
  });
});
