import { describe, expect, it } from "vitest";
import { formatClock } from "../utils/formatClock";

describe("formatClock", () => {
  it("formats seconds as M:SS and null as --:--", () => {
    expect(formatClock(0)).toBe("0:00");
    expect(formatClock(64)).toBe("1:04");
    expect(formatClock(300)).toBe("5:00");
    expect(formatClock(null)).toBe("--:--");
    expect(formatClock(-5)).toBe("--:--");
  });
});
