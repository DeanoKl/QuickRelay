import type { ChannelOverride, ChatChannel, Direction, MenuType, Preset } from "../types";

export const DIRECTIONS: Direction[] = ["Up", "Down", "Left", "Right"];

export function slotIndex(first: Direction, second: Direction): number {
  return DIRECTIONS.indexOf(first) * 4 + DIRECTIONS.indexOf(second);
}

export function resolveChannel(
  messageOverride: ChannelOverride,
  presetDefault: ChannelOverride,
  activeChannel: ChatChannel
): ChatChannel {
  const presetResolved: ChatChannel =
    presetDefault === "Inherit" ? activeChannel : presetDefault;
  return messageOverride === "Inherit" ? presetResolved : messageOverride;
}

export function getMenuSlots(preset: Preset, menu: MenuType) {
  return menu === "Primary" ? preset.primary_menu : preset.secondary_menu;
}

export function validatePresetBundleJson(raw: string): { valid: boolean; count: number; error?: string } {
  try {
    const parsed = JSON.parse(raw) as { schema_version?: number; presets?: unknown[] };
    if (typeof parsed.schema_version !== "number" || parsed.schema_version < 1) {
      return { valid: false, count: 0, error: "Missing or invalid schema_version." };
    }
    if (!Array.isArray(parsed.presets)) {
      return { valid: false, count: 0, error: "Expected a presets array." };
    }
    return { valid: true, count: parsed.presets.length };
  } catch (err) {
    return { valid: false, count: 0, error: err instanceof Error ? err.message : "Invalid JSON" };
  }
}
