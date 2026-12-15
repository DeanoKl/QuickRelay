import { describe, expect, it } from "vitest";
import { kickoffPhase } from "../utils/kickoff";

describe("kickoffPhase", () => {
  const thresholds = { warn: 30, urgent: 10 };

  it("handles null, expired, urgent, warn, and normal clock values", () => {
    expect(kickoffPhase(null, thresholds)).toBe("none");
    expect(kickoffPhase(31, thresholds)).toBe("none");
    expect(kickoffPhase(30, thresholds)).toBe("warn");
    expect(kickoffPhase(11, thresholds)).toBe("warn");
    expect(kickoffPhase(10, thresholds)).toBe("urgent");
    expect(kickoffPhase(1, thresholds)).toBe("urgent");
    expect(kickoffPhase(0, thresholds)).toBe("expired");
    expect(kickoffPhase(-2, thresholds)).toBe("expired");
  });
});
