import { describe, expect, it } from "vitest";
import { resolveChannel, slotIndex, validatePresetBundleJson } from "../utils/presetHelpers";
import { hexToRgba } from "../utils/themeApply";

describe("QuickRelay preset helpers", () => {
  it("computes deterministic 4x4 slot indices", () => {
    expect(slotIndex("Up", "Up")).toBe(0);
    expect(slotIndex("Up", "Right")).toBe(3);
    expect(slotIndex("Down", "Left")).toBe(6);
    expect(slotIndex("Right", "Right")).toBe(15);
  });

  it("resolves channel override precedence (message > preset > active)", () => {
    expect(resolveChannel("Inherit", "Inherit", "Public")).toBe("Public");
    expect(resolveChannel("Inherit", "Team", "Public")).toBe("Team");
    expect(resolveChannel("Party", "Team", "Public")).toBe("Party");
  });

  it("validates exported preset bundles", () => {
    expect(validatePresetBundleJson('{"schema_version":1,"presets":[{}]}')).toEqual({
      valid: true,
      count: 1,
    });
    expect(validatePresetBundleJson("{bad json").valid).toBe(false);
    expect(validatePresetBundleJson('{"schema_version":0,"presets":[]}').valid).toBe(false);
  });

  it("converts hex colors to rgba safely", () => {
    expect(hexToRgba("#3b82f6", 0.5)).toBe("rgba(59, 130, 246, 0.5)");
    expect(hexToRgba("invalid", 0.2)).toBe("rgba(34, 211, 238, 0.2)");
  });
});
