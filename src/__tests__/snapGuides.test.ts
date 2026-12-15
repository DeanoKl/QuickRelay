import { describe, expect, it } from "vitest";
import type { SnapTargets } from "../types";
import { guideLines, nearestTarget } from "../utils/snapGuides";

const targets: SnapTargets = {
  left: 0,
  center_x: 960,
  right: 1920,
  third_x: 640,
  two_thirds_x: 1280,
  quarter_x: 480,
  three_quarters_x: 1440,
  golden_x0: 1190,
  golden_x1: 730,
  top: 0,
  center_y: 540,
  bottom: 1080,
  third_y: 360,
  two_thirds_y: 720,
  quarter_y: 270,
  three_quarters_y: 810,
  golden_y0: 670,
  golden_y1: 410,
  distance: 16,
};

describe("guideLines", () => {
  it("maps every snap target to a percentage of the monitor", () => {
    const lines = guideLines(targets, 0, 0, 1920, 1080);
    const xs = lines.filter((l) => l.axis === "x").map((l) => Math.round(l.percent));
    expect(xs).toEqual([0, 25, 33, 50, 67, 75, 62, 38, 100]);
    const center = lines.find((l) => l.axis === "x" && l.kind === "center");
    expect(center?.percent).toBeCloseTo(50, 5);
  });

  it("drops targets that fall outside this monitor", () => {
    // A second monitor starts at x=1920, so its own targets start at 0% again.
    const shifted = { ...targets, left: 1920, right: 4480, center_x: 3200, third_x: 2773 };
    const lines = guideLines(shifted, 1920, 0, 2560, 1440);
    expect(lines.filter((l) => l.axis === "x").every((l) => l.percent >= 0 && l.percent !== undefined)).toBe(true);
    expect(Math.round(lines.find((l) => l.axis === "x" && l.kind === "edge")!.percent)).toBe(0);
    // Targets left over from the primary monitor are filtered out, not drawn negative.
    const stale = guideLines({ ...targets, left: -500 }, 0, 0, 1920, 1080);
    expect(stale.some((l) => l.percent < 0)).toBe(false);
  });
});

describe("nearestTarget", () => {
  it("only reports lines inside the snap distance, nearest first", () => {
    expect(nearestTarget(958, [960, 1000], 16)).toBe(960);
    expect(nearestTarget(985, [960, 1000], 16)).toBe(1000);
    expect(nearestTarget(1000, [960, 1000], 16)).toBe(1000);
  });

  it("leaves the overlay alone when nothing is close enough", () => {
    expect(nearestTarget(400, [0, 480, 960], 16)).toBeNull();
  });
});
