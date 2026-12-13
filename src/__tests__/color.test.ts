import { describe, expect, it } from "vitest";
import {
  contrastRatio,
  hexToHsv,
  hexToRgb,
  hsvToHex,
  isHexColor,
  normalizeHexDraft,
  rgbToHex,
} from "../utils/color";

describe("color helpers", () => {
  it("round-trips hex through HSV without drift", () => {
    for (const hex of ["#22d3ee", "#0e1116", "#ffffff", "#000000", "#f97316", "#a855f7"]) {
      expect(hsvToHex(hexToHsv(hex))).toBe(hex);
    }
  });

  it("keeps hue stable for greys", () => {
    expect(hexToHsv("#808080").s).toBe(0);
    expect(hsvToHex({ h: 200, s: 0, v: 0.5 })).toBe("#808080");
  });

  it("normalizes hex drafts", () => {
    expect(normalizeHexDraft("3B82F6")).toBe("#3b82f6");
    expect(normalizeHexDraft("#abc")).toBe("#aabbcc");
    expect(normalizeHexDraft("  #FFF ")).toBe("#ffffff");
    expect(normalizeHexDraft("12345")).toBeNull();
    expect(normalizeHexDraft("zzzzzz")).toBeNull();
  });

  it("validates full hex colors only", () => {
    expect(isHexColor("#123abc")).toBe(true);
    expect(isHexColor("#123ab")).toBe(false);
    expect(isHexColor("123abc")).toBe(false);
  });

  it("converts rgb and hex symmetrically", () => {
    expect(hexToRgb("#3b82f6")).toEqual({ r: 59, g: 130, b: 246 });
    expect(rgbToHex({ r: 59, g: 130, b: 246 })).toBe("#3b82f6");
    expect(rgbToHex({ r: 300, g: -5, b: 0 })).toBe("#ff0000");
  });

  it("computes WCAG contrast for ink selection", () => {
    expect(contrastRatio("#ffffff", "#000000")).toBeCloseTo(21, 1);
    expect(contrastRatio("#22d3ee", "#ffffff")).toBeLessThan(3);
    expect(contrastRatio("#0e1116", "#ffffff")).toBeGreaterThan(15);
  });
});
