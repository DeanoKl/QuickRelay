import { useCallback, useEffect, useRef, useState } from "react";
import type { Binding, Direction, GuiState } from "../types";

export type { GuiState };

/**
 * Animation script for the GUI replica, one "scene" per walkthrough step.
 *
 * Scenes are pure functions of time (ms). They only write to plain JS values:
 * GUI state through a throttled setter, the slot text through a direct DOM
 * write, the pointer through CSS properties. Nothing here causes a React
 * render per frame. Scroll scrubbing sets the playhead, so every scene is
 * perfectly reversible when the reader scrolls back up.
 */

export type Phase = "hidden" | "rest" | "press" | "typing";

type Story = {
  state: GuiState;
  slotText: string | null;
  slotState: "idle" | "focus" | "typed" | "saved";
  tokenActive: boolean;
  channelTeam: boolean;
  bindListen: "idle" | "listening" | "captured";
  bindKey: string;
  mode: Binding["mode"];
  targetX: number;
  targetY: number;
  /** Pixels inside the app window (1280 x 800). */
  cursor: { x: number; y: number; phase: Phase };
  /** The text currently in the slot being edited, for the 1:1 replica. */
  typedText: string | null;
  game: "none" | "placing" | "ready";
  overlayLocked: boolean;
  guides: boolean;
  score: number;
  scoreSent: boolean;
  matchSent: boolean;
  /** In-match overlay: closed until the first press, a direction after the second. */
  overlayOpen: boolean;
  overlayDir: Direction | null;
  overlaySelected: number;
};

const TYPED_TEXT = "Enemy rotating in";

const IDLE: Story = {
  state: { tab: "chats", view: "chats", enabled: true, channel: "Team" },
  slotText: null,
  slotState: "idle",
  tokenActive: false,
  channelTeam: false,
  bindListen: "idle",
  bindKey: "",
  mode: "Double",
  targetX: 0,
  targetY: 0,
  cursor: { x: 640, y: 400, phase: "hidden" },
  typedText: null,
  game: "none",
  overlayLocked: true,
  guides: false,
  score: 3,
  scoreSent: false,
  matchSent: false,
  overlayOpen: false,
  overlayDir: null,
  overlaySelected: -1,
};

const clamp01 = (v: number) => Math.max(0, Math.min(1, v));
const lerp = (a: number, b: number, p: number) => a + (b - a) * p;
/** Whole seconds elapsed inside the scene (0-based), clamped to `end`. */
const secs = (t: number, end: number) => Math.min(end, Math.floor(t / 1000));
const easeInOut = (p: number) => (p < 0.5 ? 2 * p * p : 1 - Math.pow(-2 * p + 2, 2) / 2);

/** Step 1 — the grid at rest, the cursor drifting across the slot being shown. */
function dashboard(t: number): Story {
  const p = clamp01(t / 2600);
  return {
    ...IDLE,
    cursor: { x: lerp(880, 900, p), y: lerp(500, 520, p), phase: t > 250 ? "rest" : "hidden" },
  };
}

/** Step 2 — click the slot, type "Enemy rotating in", tap {clock}, switch the channel to Team. */
function addMessage(t: number): Story {
  const s = secs(t, 6);
  const arrive = easeInOut(clamp01(t / 1200));
  const typingFrom = 1700;
  const typeIndex = Math.max(0, Math.min(TYPED_TEXT.length, Math.floor((t - typingFrom) / 85)));
  const typed = TYPED_TEXT.slice(0, typeIndex);
  const tokenIn = s >= 4;
  const team = s >= 5;

  let phase: Phase = "rest";
  if (t < 250) phase = "hidden";
  else if (t >= 1200 && t < 1600) phase = "press";
  else if (t >= typingFrom && t < typingFrom + TYPED_TEXT.length * 85) phase = "typing";

  // Token bar chip: {clock} is the 3rd of 9 chips; the channel select is on the edited row.
  const tokenX = 774;
  const oldChannelX = 1150;

  let x = lerp(1050, 1063, arrive);
  let y = lerp(610, 635, arrive);
  if (tokenIn) {
    x = tokenX;
    y = 228;
  }
  if (team) {
    x = oldChannelX;
    y = 635;
  }

  let slotState: Story["slotState"] = "idle";
  if (t >= 1600) slotState = "focus";
  if (t >= typingFrom + TYPED_TEXT.length * 85) slotState = "typed";
  if (tokenIn) slotState = "saved";
  // The caret only blinks while the field is being typed into.
  if (phase === "typing") slotState = "focus";

  return {
    ...IDLE,
    state: { ...IDLE.state, channel: team ? "Team" : "Inherit" },
    slotText: t >= 1600 ? `${typed}${tokenIn ? ", {clock} left, {score_diff}" : ""}` : null,
    // The 1:1 replica renders the real input, so it needs the same text the DOM
    // slot would have received.
    typedText: t >= 1600 ? `${typed}${tokenIn ? ", {clock} left, {score_diff}" : ""}` : null,
    slotState,
    tokenActive: tokenIn,
    channelTeam: team,
    cursor: { x, y, phase },
    targetX: tokenX,
    targetY: 228,
  };
}

/** Step 3 — Buttons & Keys; Listen pulses, captures Button 4, the mode goes Single → Double. */
function bindButton(t: number): Story {
  const s = secs(t, 6);
  const listening = s === 1 || s === 2;
  const captured = s >= 3;
  return {
    ...IDLE,
    state: { tab: "controls", view: "controls", enabled: true, channel: "Team" },
    bindListen: listening ? "listening" : captured ? "captured" : "idle",
    bindKey: captured ? "Button 4" : "",
    mode: s >= 5 ? "Double" : "Single",
    targetX: 864,
    targetY: 589,
    cursor: { x: 864, y: lerp(760, 589, easeInOut(clamp01((t - 400) / 1400))), phase: t < 300 ? "hidden" : "rest" },
  };
}

/** Step 4 — the overlay over the match is unlocked, dragged, guided, then snapped and locked. */
function placeOverlay(t: number): Story {
  const s = secs(t, 8);
  const drag = easeInOut(clamp01((t - 2600) / 2200));
  const locked = s >= 5;
  return {
    ...IDLE,
    state: { tab: "overlays", view: "game", enabled: true, channel: "Team" },
    game: "placing",
    guides: s >= 2 && s < 5,
    overlayLocked: locked,
    cursor: {
      x: lerp(1140, 1180, drag),
      y: lerp(200, 150, drag),
      phase: t < 300 ? "hidden" : t >= 4800 && t < 5200 ? "press" : "rest",
    },
  };
}

/** Step 5 — typed "+1" in-game moves the session counter 3 → 4 and adds a history row. */
function trackScore(t: number): Story {
  const s = secs(t, 5);
  const sent = s >= 2;
  return {
    ...IDLE,
    state: { tab: "counter", view: "score", enabled: true, channel: "Team" },
    score: sent ? 4 : 3,
    scoreSent: sent,
    cursor: { x: 700, y: 330, phase: t < 300 || !sent ? "hidden" : "press" },
  };
}

/**
 * Step 6 — in the match: Up opens the preview (HEADER "Press direction…"),
 * Up again selects the row and sends, so the chat receives the message.
 */
function inMatch(t: number): Story {
  const s = secs(t, 6);
  const open = s >= 1;
  const chosen = s >= 2;
  return {
    ...IDLE,
    state: { tab: "chats", view: "game", enabled: true, channel: "Team" },
    game: open ? "ready" : "none",
    overlayLocked: true,
    overlayOpen: open,
    overlayDir: chosen ? "Up" : null,
    overlaySelected: chosen ? 0 : -1,
    matchSent: chosen,
    cursor: { x: 210, y: 190, phase: t > 400 ? "press" : "hidden" },
  };
}

const SCENES: ReadonlyArray<(t: number) => Story> = [
  dashboard,
  addMessage,
  bindButton,
  placeOverlay,
  trackScore,
  inMatch,
];

/** Scene lengths in ms. Scroll is mapped 1:1 onto these. */
export const SCENE_MS = [2600, 6400, 6400, 8400, 5200, 6200] as const;
/** Extra playhead used by the end card so the final copy is readable before the pin releases. */
export const LAST_CARD_MS = 1200;

export function sceneAt(index: number, t: number): Story {
  const scene = SCENES[index] ?? dashboard;
  return scene(Math.max(0, t));
}

function sameState(a: GuiState, b: GuiState) {
  return a.tab === b.tab && a.view === b.view && a.enabled === b.enabled;
}

/**
 * The slot text is written straight into the DOM (never through React) so a
 * keystroke costs one text mutation. Tokens keep the replica's accent colour
 * by being split into the same spans the static slots render.
 */
function slotNodes(text: string): Node[] {
  const parts = text.split(/(\{\w+\})/g);
  return parts
    .filter(Boolean)
    .map((part) => {
      if (!/^\{\w+\}$/.test(part)) return document.createTextNode(part);
      const span = document.createElement("span");
      span.className = "token-inline";
      span.textContent = part;
      return span;
    });
}

/**
 * The story controller. `tick(t)` is called with scene-local time from scroll
 * and, while the stage is on screen, from one requestAnimationFrame loop so the
 * typed text, the "Listening…" pulse and the pending overlay drag stay alive
 * when the reader stops scrolling on a step.
 *
 * `mode`:
 *   "live"   scroll-driven playhead plus a rAF loop (the pinned stage)
 *   "frames" no loop; the caller sets the playhead (stacked layout, several at once)
 *   "still"  one finished frame per step, for stills and reduced motion
 */
export function useGuiStory(
  index: number,
  mode: "live" | "frames" | "still",
  reduced: boolean
) {
  const [state, setState] = useState<GuiState>(IDLE.state);
  const [story, setStory] = useState<Story>(IDLE);

  const indexRef = useRef(index);
  const stateRef = useRef<GuiState>(IDLE.state);
  const timeRef = useRef(0);
  const lastSceneRef = useRef(-1);
  const visibleRef = useRef(true);
  const slotRef = useRef<HTMLElement | null>(null);
  const ghostRef = useRef<HTMLElement | null>(null);
  const lastSlotRef = useRef<string>("");

  const apply = useCallback((next: Story) => {
    if (!sameState(stateRef.current, next.state)) {
      stateRef.current = next.state;
      setState(next.state);
    }
    setStory(next);

    const slot = slotRef.current;
    if (slot && next.slotText !== null && next.slotText !== lastSlotRef.current) {
      lastSlotRef.current = next.slotText;
      const caret = slot.querySelector(".caret");
      slot.replaceChildren(...slotNodes(next.slotText), ...(caret ? [caret] : []));
    }
    const input = slot?.parentElement;
    if (input && input.dataset.state !== next.slotState) input.dataset.state = next.slotState;
    // The caret lives in its own span so text mutations never fight it.
    const caretEl = input?.querySelector<HTMLElement>(".caret") ?? null;
    const caretOn = next.slotState === "focus" || next.slotState === "typed";
    if (caretEl && caretEl.hidden === caretOn) caretEl.hidden = !caretOn;

    const ghost = ghostRef.current;
    if (ghost) {
      ghost.style.left = `${next.cursor.x.toFixed(1)}px`;
      ghost.style.top = `${next.cursor.y.toFixed(1)}px`;
      if (ghost.dataset.phase !== next.cursor.phase) ghost.dataset.phase = next.cursor.phase;
    }
  }, []);

  const tick = useCallback(
    (t: number) => {
      timeRef.current = t;
      apply(sceneAt(indexRef.current, t));
    },
    [apply]
  );

  // Step change: reset the playhead and lay down the first frame of the scene.
  // A still takes the scene's finished state, where every action has happened.
  useEffect(() => {
    indexRef.current = index;
    lastSceneRef.current = -1;
    timeRef.current = 0;
    const settled = reduced || mode === "still";
    apply(sceneAt(index, settled ? 99999 : 0));
  }, [index, reduced, mode, apply]);

  // The clock.
  useEffect(() => {
    if (reduced || mode !== "live") return;
    let raf = 0;
    let last = performance.now();
    const loop = (now: number) => {
      const dt = Math.min(64, now - last);
      last = now;
      if (indexRef.current !== lastSceneRef.current) {
        lastSceneRef.current = indexRef.current;
        timeRef.current = 0;
      }
      if (visibleRef.current) {
        timeRef.current += dt;
        apply(sceneAt(indexRef.current, timeRef.current));
      }
      raf = requestAnimationFrame(loop);
    };
    raf = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(raf);
  }, [reduced, mode, apply]);

  const setVisible = useCallback((v: boolean) => {
    visibleRef.current = v;
  }, []);

  return {
    state,
    story,
    tick,
    setVisible,
    stateRef,
    setSlotEl: (el: HTMLElement | null) => {
      slotRef.current = el;
    },
    setGhostEl: (el: HTMLElement | null) => {
      ghostRef.current = el;
    },
  };
}
