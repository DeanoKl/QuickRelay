export type KickoffPhase = "none" | "warn" | "urgent" | "expired";

export interface KickoffThresholds {
  warn: number;
  urgent: number;
}

export const DEFAULT_KICKOFF_THRESHOLDS: KickoffThresholds = {
  warn: 30,
  urgent: 10,
};

/**
 * Classifies the remaining match clock into a visual warning phase without triggering a new OCR pass.
 */
export function kickoffPhase(
  clockSecs: number | null,
  thresholds: KickoffThresholds = DEFAULT_KICKOFF_THRESHOLDS
): KickoffPhase {
  if (clockSecs === null || !Number.isFinite(clockSecs)) {
    return "none";
  }
  if (clockSecs <= 0) {
    return "expired";
  }
  if (clockSecs <= thresholds.urgent) {
    return "urgent";
  }
  if (clockSecs <= thresholds.warn) {
    return "warn";
  }
  return "none";
}
