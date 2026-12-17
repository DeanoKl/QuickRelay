import type { AppTab, AppWindowState } from "./AppWindow";
import type { Slot } from "./ChatsView";
import type { Binding } from "./ControlsView";
import type { Direction } from "./slotTokens";
import type { OverlayDeck } from "./Overlays";
import type { SessionMatch } from "./ScoreView";

/**
 * The story model uses short view names; the app's own tab ids are the ones in
 * `src/App.tsx`. This is the only place the two vocabularies meet.
 */
export function windowState(story: {
  state: { tab: string; enabled: boolean; channel: string };
  scoreSent: boolean;
}): AppWindowState {
  return {
    tab: (story.state.tab as AppTab) ?? "chats",
    enabled: story.state.enabled,
    channel: story.state.channel,
    menu: "Primary",
    presetName: "Ranked",
    saveNote: null,
    progress: 0,

  };
}

export const DIRECTIONS: readonly Direction[] = ["Up", "Down", "Left", "Right"] as const;

/** The app's "Empty slot..." placeholder shows for untouched slots; the story fills a few. */
export const SLOT_TEXT: Record<Direction, string[]> = {
  Up: ["Nice shot!", "Incoming!", "Defending...", "Take the shot!"],
  Down: ["Wow!", "Nice block!", "Alright.", "On your left."],
  Left: ["Centering!", "All yours.", "Great pass!", "Need boost!"],
  Right: ["Rotating back", "Nice bump!", "Faking.", "Close one!"],
};

export function slotsFor(
  editing: [Direction, number] | null,
  typed: string | null,
  channel: "Inherit" | "Public" | "Team" | "Party",
): Record<Direction, Slot[]> {
  const out = {} as Record<Direction, Slot[]>;
  for (const dir of DIRECTIONS) {
    out[dir] = SLOT_TEXT[dir].map((text, i) => {
      const isEdited = editing !== null && editing[0] === dir && editing[1] === i;
      return {
        text: isEdited ? (typed ?? "") : text,
        channel: (i % 2 === 0 ? channel : "Inherit") as Slot["channel"],
        enabled: true,
      };
    });
  }
  return out;
}

export function bindingsFor(
  listen: "idle" | "listening" | "captured",
  key: string,
  mode: Binding["pressMode"],
): Binding[] {
  const base: Binding[] = [
    { action: "DirectionUp", device: "XInput", pressMode: "Single", inputCode: "DPadUp", repeats: true },
    { action: "DirectionDown", device: "XInput", pressMode: "Single", inputCode: "DPadDown", repeats: true },
    { action: "DirectionLeft", device: "XInput", pressMode: "Single", inputCode: "DPadLeft", repeats: true },
    { action: "DirectionRight", device: "XInput", pressMode: "Single", inputCode: "DPadRight", repeats: true },
    { action: "SecondaryMenu", device: "XInput", pressMode: mode, inputCode: "" },
    { action: "ToggleApp", device: "Keyboard", pressMode: "Single", inputCode: "F13" },
  ];
  // The story's row is SecondaryMenu: that is the one being bound.
  return base.map((b) =>
    b.action === "SecondaryMenu"
      ? {
          ...b,
          pressMode: mode,
          listening: listen === "listening",
          inputCode: listen === "captured" ? key : "",
        }
      : b,
  );
}

const SESSION: SessionMatch[] = [
  { time: "9:41:12 PM", delta: 1, scoreAfter: 1, preset: "Ranked" },
  { time: "9:48:03 PM", delta: -1, scoreAfter: 0, preset: "Ranked" },
  { time: "9:55:47 PM", delta: 1, scoreAfter: 1, preset: "Ranked" },
  { time: "10:03:29 PM", delta: 1, scoreAfter: 2, preset: "Ranked" },
  { time: "10:11:58 PM", delta: 1, scoreAfter: 3, preset: "Ranked" },
];

export function sessionMatches(score: number, sent: boolean): SessionMatch[] {
  // The history ends where the counter is now, so the two never disagree.
  const trimmed = SESSION.slice(0, Math.max(0, Math.min(SESSION.length, score + 2)));
  const list = sent ? [...trimmed, { time: "10:20:05 PM", delta: 1, scoreAfter: score, preset: "Ranked" }] : trimmed;
  return list.map((m, i) => (i === list.length - 1 ? { ...m, scoreAfter: sent ? score : m.scoreAfter } : m));
}

export function overlayDeck(
  story: {
    overlayOpen: boolean;
    overlayDir: Direction | null;
    overlaySelected: number;
    overlayLocked: boolean;
    score: number;
    matchSent: boolean;
  },
  locked = true,
): OverlayDeck {
  return {
    locked,
    status: {
      connected: true,
      channel: "Team",
      preset: "Ranked",
      feedback: story.matchSent ? "Sent to Team" : null,
      inGame: true,
    },
    preview: {
      open: story.overlayOpen,
      direction: story.overlayDir,
      rows: ["Great pass!", "All yours.", "Nice shot!", "What a save!"],
      selected: story.overlaySelected,
      hold: story.overlayDir && story.overlaySelected > 0 ? 0.62 : null,
    },
    counter: { score: story.score, armed: false },
    clock: { detected: true, clockSecs: 72, score: 3, opponent: 2 },
  };
}
