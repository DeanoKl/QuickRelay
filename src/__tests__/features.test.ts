import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { effectiveChimeGain, CHIME_NOTES } from "../shared/chimes";
import { summarizeHistory } from "../views/SessionCounterView";
import { SLOT_TOKEN_HELP } from "../views/EditChatsView";
import type { SessionEntry, SessionHistory } from "../types";

function entry(delta: number, scoreAfter = 0): SessionEntry {
  return {
    id: `${delta}-${scoreAfter}`,
    timestamp: new Date(0).toISOString(),
    delta,
    score_after: scoreAfter,
    preset_name: "P",
    game_profile: "G",
  };
}

function history(...deltas: number[]): SessionHistory {
  return { schema_version: 1, matches: deltas.map((d) => entry(d)) };
}

describe("session history summary", () => {
  it("returns zeroes for an empty history", () => {
    expect(summarizeHistory(null)).toMatchObject({
      played: 0,
      wins: 0,
      losses: 0,
      net: 0,
      best: 0,
      current: 0,
      currentSign: null,
    });
    expect(summarizeHistory(history())).toMatchObject({ played: 0, best: 0 });
  });

  it("counts wins, losses and net score", () => {
    const s = summarizeHistory(history(1, 1, -2, 3));
    expect(s.played).toBe(4);
    expect(s.wins).toBe(3);
    expect(s.losses).toBe(1);
    expect(s.net).toBe(3);
  });

  it("finds the longest and the current win streak", () => {
    const s = summarizeHistory(history(1, 1, 1, -1, 1, 1));
    expect(s.best).toBe(3);
    expect(s.current).toBe(2);
    expect(s.currentSign).toBe("W");
  });

  it("reports a current losing streak", () => {
    const s = summarizeHistory(history(1, -1, -1, -1));
    expect(s.current).toBe(3);
    expect(s.currentSign).toBe("L");
    expect(s.best).toBe(1);
  });

  it("treats a zero adjustment as ending the streak", () => {
    const s = summarizeHistory(history(1, 1, 0));
    expect(s.current).toBe(0);
    expect(s.currentSign).toBe(null);
    expect(s.best).toBe(2);
  });
});

describe("slot token palette", () => {
  it("offers exactly the tokens the backend expands", () => {
    // Read the Rust source so the palette cannot drift from `SLOT_TOKENS` in input_fsm.rs.
    const rust = readFileSync(
      new URL("../../src-tauri/src/input_fsm.rs", import.meta.url),
      "utf8"
    );
    const match = rust.match(/pub const SLOT_TOKENS: \[&str; \d+\] = \[(.*?)\];/s);
    expect(match, "SLOT_TOKENS not found in input_fsm.rs").toBeTruthy();
    const rustTokens = [...(match as RegExpMatchArray)[1].matchAll(/"([^"]+)"/g)].map((m) => m[1]);

    const uiTokens = SLOT_TOKEN_HELP.map((t) => t.token);
    expect(uiTokens).toEqual(rustTokens);
    expect(new Set(uiTokens).size).toBe(uiTokens.length);
  });

  it("shows a realistic sample for every token", () => {
    for (const t of SLOT_TOKEN_HELP) {
      expect(t.label.length).toBeGreaterThan(0);
      expect(t.sample.length).toBeGreaterThan(0);
    }
  });
});

describe("chime gain", () => {
  it("clamps the product of master and per-event volume", () => {
    expect(effectiveChimeGain(2, 2)).toBe(1);
    expect(effectiveChimeGain(-1, 0.5)).toBe(0);
    expect(effectiveChimeGain(0.5, 0.5)).toBeCloseTo(0.25);
  });

  it("defines every chime kind", () => {
    expect(Object.keys(CHIME_NOTES).sort()).toEqual(
      [
        "AppDisabled",
        "AppEnabled",
        "ChannelParty",
        "ChannelPublic",
        "ChannelTeam",
        "PresetSwitch",
        "SecondaryMenu",
      ].sort()
    );
    for (const notes of Object.values(CHIME_NOTES)) {
      expect(notes.length).toBeGreaterThan(0);
      for (const n of notes) {
        expect(n.freq).toBeGreaterThan(0);
        expect(n.dur).toBeGreaterThan(0);
      }
    }
  });
});
