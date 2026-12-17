/**
 * Every visible string on the page lives here, typed. Components read from it;
 * they never hard-code copy. Product claims below are all backed by the app's
 * README / source in the repository root.
 */

import type {
  Binding,
  ChatCategory,
  Direction,
  HistoryRow,
  Theme,
} from "../types";

export const SITE = {
  name: "QuickRelay",
  title: "QuickRelay: quick chat from your controller, in Rocket League",
  description:
    "QuickRelay is a free Windows app that sends Rocket League quick chat from your controller or keyboard. 32 messages per preset, click-through overlays, and optional scoreboard reading. No admin rights, open source.",
  github: "https://github.com/DeanoKl/QuickRelay",
  releases: "https://github.com/DeanoKl/QuickRelay/releases/latest",
  license: "Apache 2.0",
  cli: {
    clone: "git clone https://github.com/DeanoKl/QuickRelay",
    install: "npm install",
    dev: "npm run tauri dev",
    build: "npm run tauri build",
  },
  disclaimer:
    "Independent open-source project. Not affiliated with Psyonix, Epic Games, or Rocket League.",
  fixture: "QuickRelay interface reproduced from the app; simulated interactions.",
  installer: "https://github.com/DeanoKl/QuickRelay/releases/latest/download/QuickRelay-Setup.exe",
  portable: "https://github.com/DeanoKl/QuickRelay/releases/latest/download/QuickRelay-Portable.zip",
  tagline: "Quick chat for Rocket League, sent from the controller you are already holding.",
  columns: [
    {
      title: "The app",
      links: [
        { label: "What it is", href: "#what" },
        { label: "Walkthrough", href: "#walkthrough" },
        { label: "Features", href: "#features" },
        { label: "How it works", href: "#how" },
        { label: "Install", href: "#download" },
      ],
    },
    {
      title: "Elsewhere",
      links: [
        { label: "GitHub", href: "https://github.com/DeanoKl/QuickRelay" },
        { label: "Releases", href: "https://github.com/DeanoKl/QuickRelay/releases/latest" },
        { label: "Apache 2.0 licence", href: "https://github.com/DeanoKl/QuickRelay/blob/main/LICENSE" },
      ],
    },
  ],
  legal: [
    "Independent open-source project. Not affiliated with Psyonix, Epic Games, or Rocket League.",
    "QuickRelay sends standard Windows keyboard events and checks the foreground window. You are responsible for following the rules and terms of service of the games you play.",
    "Provided as is, without warranty of any kind, under the Apache License 2.0.",
  ],
} as const;

export const NAV_LINKS: ReadonlyArray<{ href: string; label: string }> = [
  { href: "#what", label: "What it is" },
  { href: "#walkthrough", label: "Walkthrough" },
  { href: "#features", label: "Features" },
  { href: "#how", label: "How it works" },
  { href: "#download", label: "Install" },
];

export const HERO = {
  install: { label: "Installer", version: "x64" },
  titleLines: ["Quick chat at", "controller speed."],
  lede: "Two D-Pad presses send any of 32 messages per preset. QuickRelay runs in the tray and types them into Rocket League while you keep both thumbs on the sticks.",
  primary: { label: "Download the installer", href: SITE.installer },
  secondary: { label: "See the walkthrough", href: "#walkthrough" },
  meta: [
    "Windows 10 and 11, x64",
    "Free, Apache 2.0",
    "No admin rights",
  ],
  replay: "Replay",
} as const;

export const WHAT = {
  statement:
    "Rocket League's quick chat lives behind two menus and a thumb off the stick. QuickRelay turns it into a second press on the D-Pad you are already holding.",
  body: [
    "Press a direction and a small overlay opens with that category's four messages. Press again and the message is typed into the game chat and sent. The default playstyle is two presses: the first opens, the second sends.",
    "QuickRelay only acts while a game you name is the foreground window. It uses standard Windows keyboard events through SendInput; it never reads or writes game memory, changes game files or injects anything into the game.",
  ],
  pipelineTitle: "The relay, precisely",
  pipeline: [
    { label: "Trigger", value: "XInput pad, WinMM joystick fallback, or keyboard, F13 to F24 included." },
    { label: "Odd press", value: "Opens the category in the preview overlay." },
    { label: "Even press", value: "Types the slot: game's chat key, message, Enter." },
    { label: "Tokens", value: "filled in at send time: {clock}, {score}, {channel}, {result} and four more." },
    { label: "Precondition", value: "The target .exe is the foreground window." },
  ],
  sourceLink: "Read the source",
} as const;

export type WalkthroughStep = {
  id: string;
  tab: string;
  time: string;
  nav: string;
  title: string;
  body: readonly string[];
  points: readonly string[];
};

export const WALKTHROUGH = {
  heading: "See it work",
  lede: "One real session, start to finish: set up the grid, bind a button, place the overlay, then watch a message land in chat.",
  hint: "Scroll to continue, or pick a step",
  steps: [
    {
      id: "dashboard",
      tab: "chats",
      time: "0:00",
      nav: "Quick Chats",
      title: "The grid",
      body: [
        "Each preset holds two 4 by 4 grids: a Primary and a Secondary menu, 32 messages in all. Every direction holds four slots, so Down then Right is a whole message.",
      ],
      points: ["32 slots per preset", "Inherit, Public, Team or Party per slot", "Empty slots can be disabled"],
    },
    {
      id: "add",
      tab: "chats",
      time: "0:31",
      nav: "Quick Chats",
      title: "Add a message",
      body: [
        "Type into any slot and insert live tokens. A message that reads {clock} left, {score_diff} becomes “3:58 left, +1” at the moment you send it.",
      ],
      points: ["Tokens expand at send time", "Fallback when the clock is unreadable", "Per-slot channel override"],
    },
    {
      id: "bind",
      tab: "controls",
      time: "1:04",
      nav: "Buttons & Keys",
      title: "Bind a button",
      body: [
        "Press Listen and press your button: the pad is caught through XInput or the WinMM fallback, or any key including F13 to F24 from a rebound pad.",
      ],
      points: ["Single, Double, Triple or Hold", "One-trigger directions repeat", "Keyboard keys only fire in the game by default"],
    },
    {
      id: "overlay",
      tab: "overlays",
      time: "1:41",
      nav: "In-Game Overlays",
      title: "Place the overlay",
      body: [
        "Four overlays: status, quick chat preview, session score counter and match clock. Unlocked, they show snap guides and stick within 16 px of the screen centre, thirds, quarters and golden lines. Locked, they are click-through.",
      ],
      points: ["Click-through when locked", "Guides never show in play", "Hold bar for Hold bindings"],
    },
    {
      id: "score",
      tab: "counter",
      time: "2:12",
      nav: "Score Tracker",
      title: "Track the score",
      body: [
        "Type +1 in-game and the session counter moves. Every adjustment is saved to history with wins, losses, net score and your best and current streaks, ready for CSV.",
      ],
      points: ["Streaks across matches", "CSV export", "Optional OCR score and clock"],
    },
    {
      id: "match",
      tab: "chats",
      time: "2:40",
      nav: "Quick Chats",
      title: "In the match",
      body: [
        "Two presses and the message goes out, no menu to open in-game. QuickRelay presses your channel's chat key, types the text and presses Enter.",
      ],
      points: ["Public, Team or Party chat key", "Hold hint on the overlay", "Nothing typed outside the game"],
    },
  ] satisfies readonly WalkthroughStep[],
  end: {
    title: "Set up before kickoff.",
    lede: "The installer is about a minute away. Everything stays on your PC, and the source is public.",
    primary: "Download the installer",
    secondary: "Browse all releases",
    hint: "Windows 10 / 11 x64, no admin required",
  },
} as const;

/** Game chat transcript for the match step. */
export const MATCH_SENT = {
  text: "Enemy rotating in, 3:58 left, +1",
  toast: "Sent to Team",
  key: "T",
} as const;

export const FEATURES_HEADING = {
  title: "What is in the box",
  lede: "Twenty features. The left column is the configuration, the right is what happens during a match.",
};

export type FeatureId =
  | "tokens"
  | "modes"
  | "overlays"
  | "themes"
  | "ocr"
  | "desktop";

export type Feature = {
  id: FeatureId;
  name: string;
  spec: string;
  desc: string;
};

export const FEATURES: readonly Feature[] = [
  {
    id: "tokens",
    name: "Slot tokens",
    spec: "9 tokens",
    desc: "Insert live values anywhere in a message. They expand when it sends, and fall back instead of leaving a blank.",
  },
  {
    id: "modes",
    name: "Press modes",
    spec: "Single · Double · Triple · Hold",
    desc: "Pick how much press a direction needs. A direction with one trigger opens and sends on repeated presses; add a second and that switches off.",
  },
  {
    id: "overlays",
    name: "Click-through overlays",
    spec: "4 overlays · 16 px snap",
    desc: "Status, preview, score and clock. Lock them to play through them, unlock to drag with centre, thirds, quarters and golden lines.",
  },
  {
    id: "themes",
    name: "Themes and sounds",
    spec: "8 presets · custom",
    desc: "Eight built-in themes, custom Accent, Canvas, Panel and Text colours, wallpaper images or video, and a chime per event.",
  },
  {
    id: "ocr",
    name: "Scoreboard reader",
    spec: "pixels, not memory",
    desc: "Drag a box around the blue score, clock and orange score. QuickRelay reads the digits off the screen, so {score} and {clock} are live.",
  },
  {
    id: "desktop",
    name: "Built for Windows",
    spec: "10 / 11 x64",
    desc: "Starts in the tray, survives a second launch, pauses on a panic key, and keeps every preset in a data folder beside the exe.",
  },
];

export const FEATURE_DEMO_LABELS = [
  "Slot tokens",
  "Press modes",
  "Click-through overlays",
  "Themes",
  "Scoreboard reader",
  "Built for Windows",
] as const;

export const TOKEN_DEMO = {
  tokens: [
    "time",
    "score",
    "clock",
    "channel",
    "preset",
    "match",
    "opponent_score",
    "score_diff",
    "result",
  ] as const,
  base: "Enemy rotating in, ",
  middle: " left, ",
  plug: {
    name: "Ranked",
    channel: "Team",
    score: 3,
    opponent: 2,
    scoreDiff: 1,
    clock: "1:12",
  },
  finalSample: "Enemy rotating in, 1:12 left, +1",
  bodySample: "Good game.",
  liveNote: "Live from the scoreboard",
  fallbackNote: "Clock unreadable, falls back",
};

export const MODE_DEMO = {
  modes: ["Single", "Double", "Triple", "Hold"] as const,
  readout: {
    Single: "One press sends",
    Double: "Two presses in quick succession",
    Triple: "Three presses in quick succession",
    Hold: "Hold past the threshold",
  },
} as const;

export const THEMES: readonly Theme[] = [
  { name: "Tactical Dark", canvas: "#0e1116", panel: "#161b22", accent: "#22d3ee", ink: "#f0f4f8", onAccent: "#081016" },
  { name: "Obsidian Neon", canvas: "#07080d", panel: "#0f111a", accent: "#22d3ee", ink: "#f4f7ff", onAccent: "#081016" },
  { name: "Rocket Pitch", canvas: "#0b1220", panel: "#111b2e", accent: "#38bdf8", ink: "#eff6ff", onAccent: "#081016" },
  { name: "Midnight Emerald", canvas: "#091310", panel: "#0f1d18", accent: "#34d399", ink: "#ecfdf5", onAccent: "#081016" },
  { name: "Warm Graphite", canvas: "#141210", panel: "#1d1a17", accent: "#f59e0b", ink: "#faf6f0", onAccent: "#081016" },
  { name: "Cyber Crimson", canvas: "#120b0e", panel: "#1b1116", accent: "#f43f5e", ink: "#fff1f5", onAccent: "#081016" },
  { name: "Arctic Frost", canvas: "#edf2f7", panel: "#f8fafc", accent: "#0891b2", ink: "#0f172a", onAccent: "#ffffff" },
  { name: "Clean Light", canvas: "#f6f8fa", panel: "#ffffff", accent: "#0891b2", ink: "#111827", onAccent: "#ffffff" },
];

export const OCR_DEMO = {
  label: "Team Blue",
  clockLabel: "Clock",
  message: "{score_diff} ahead, ",
  plugins: ["{score_diff}", "{clock}", "{match}"],
  note: "Test region · Save as PNG",
};

export const DESKTOP_DEMO = {
  rows: [
    { label: "quickrelay.exe", note: "portable, no install", off: false },
    { label: "QuickRelay_x64-setup.exe", note: "NSIS, current user", off: false },
    { label: "portable.flag", note: "data folder beside the exe", off: false },
    { label: "admin rights", note: "not requested", off: true },
  ],
  tryKey: "Try the panic key",
  panic: "F12 · window hidden, overlays off",
};

export const HOW = {
  heading: "How a message goes out",
  lede: "The same sequence every time, whether the trigger is a pad or a keyboard.",
  steps: [
    {
      title: "Press a direction",
      body: "The trigger you bound, not the game's own D-Pad menu. The preview overlay opens with the four messages in that category.",
      pads: ["Up"] as readonly Direction[],
    },
    {
      title: "Pick the message",
      body: "Press the slot's direction. Inherit follows the active channel; Public, Team and Party override it for that one slot.",
      pads: ["Up", "Down"] as readonly Direction[],
    },
    {
      title: "The game chats",
      body: "QuickRelay presses your chat key, types the expanded message and presses Enter. Only because the game is the foreground window.",
      pads: ["Up", "Down", "Right"] as readonly Direction[],
    },
  ],
  stripTitle: "Team chat, in-game",
  chatLine: "Centering!",
  chatNote: "Up, Right · from the Up pad",
} as const;

export const INSTALL = {
  heading: "Download QuickRelay",
  lede: "A Windows 10 or 11 x64 build. The installer installs for the current user and asks for no administrator rights.",
  primary: { label: "Download installer (.exe)", href: SITE.installer },
  secondary: { label: "Download portable ZIP", href: SITE.portable },
  facts: [
    { text: "Windows 10 / 11 x64, install or portable" },
    { text: "Free and open source, Apache 2.0" },
    { text: "Presets, history and backups stay on your PC" },
    { text: "No admin rights, no account" },
  ],
  buildHeading: "Build it from source",
  buildNote: "Needs Rust stable with the MSVC toolchain, Node.js 20+, and WebView2 (preinstalled on Windows 11).",
  portableTitle: "Portable mode",
  portableBody:
    "Extract the portable ZIP and run QuickRelay.exe. It includes portable.flag, so presets, settings and backups stay in a data folder beside the app.",
};

export const FINAL_CTA = {
  title: "Keep your thumbs on the sticks.",
  lede: "Choose the installer for a standard Windows install, or the portable ZIP to extract and run without an installer.",
  primary: { label: "Download the installer", href: SITE.installer },
  secondary: { label: "Browse all releases", href: SITE.releases },
  manifest: [
    { key: "platform", value: "Windows 10 / 11, x64" },
    { key: "price", value: "Free" },
    { key: "license", value: SITE.license },
    { key: "admin", value: "Not required" },
  ],
} as const;

/* ---- The GUI replica's data --------------------------------------------------------- */

export const GUI = {
  presetName: "Ranked",
  presets: [
    { name: "Ranked", count: 32 },
    { name: "Casual", count: 32 },
    { name: "Scrims", count: 24 },
    { name: "Practice", count: 16 },
  ],
  subtitle: "Local Quick-Chat Utility",
  channel: "Team",
  menu: "Primary",
  nav: [
    { id: "chats", label: "Quick Chats", icon: "M4 5h16v10H9l-5 4V5z" },
    {
      id: "controls",
      label: "Buttons & Keys",
      icon: "M6 9h12a3 3 0 0 1 3 3v1a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3v-1a3 3 0 0 1 3-3zM8 11v3M6.5 12.5h3M16 12h.01M18 13.5h.01",
    },
    { id: "counter", label: "Score Tracker", icon: "M5 20V10M12 20V4M19 20v-7" },
    { id: "overlays", label: "In-Game Overlays", icon: "M3 5h18v12H3zM8 21h8M12 17v4" },
    {
      id: "options",
      label: "Look & Feel",
      icon: "M12 3a9 9 0 1 0 0 18c1 0 1.5-.8 1.5-1.5 0-.9-.7-1.2-.7-2 0-.8.7-1.5 1.5-1.5H17a4 4 0 0 0 4-4c0-5-4-9-9-9zM7.5 11h.01M10 7.5h.01M14.5 7.5h.01",
    },
    { id: "backups", label: "Backups", icon: "M4 7h16v13H4zM4 7l2-3h12l2 3M10 12h4" },
    { id: "wizard", label: "Setup Guide", icon: "M12 3l2.5 5 5.5.8-4 3.9.9 5.5L12 15.6 7.1 18.2l.9-5.5-4-3.9 5.5-.8z" },
    { id: "logs", label: "Activity Log", icon: "M5 4h14v16H5zM8 8h8M8 12h8M8 16h5" },
  ],
  categories: [
    {
      first: "Up",
      slots: [
        { text: "Great pass!", channel: "Team", enabled: true },
        { text: "All yours.", channel: "Inherit", enabled: true },
        { text: "Nice shot!", channel: "Team", enabled: true },
        { text: "What a save!", channel: "Public", enabled: true },
      ],
    },
    {
      first: "Down",
      slots: [
        { text: "{clock} left, {score_diff}", channel: "Team", enabled: true },
        { text: "I got it!", channel: "Team", enabled: true },
        { text: "Need boost!", channel: "Inherit", enabled: true },
        { text: "Centering!", channel: "Team", enabled: true },
      ],
    },
    {
      first: "Left",
      slots: [
        { text: "Defending.", channel: "Team", enabled: true },
        { text: "Take the shot!", channel: "Inherit", enabled: true },
        { text: "On your left.", channel: "Team", enabled: true },
        { text: "I'm back.", channel: "Team", enabled: false },
      ],
    },
    {
      first: "Right",
      slots: [
        { text: "Rotating back", channel: "Inherit", enabled: true },
        { text: "Incoming!", channel: "Team", enabled: true },
        { text: "Need boost!", channel: "Inherit", enabled: true },
        { text: "Nice bump!", channel: "Public", enabled: true },
      ],
    },
  ] satisfies readonly ChatCategory[],
  /** Slot (category 1 = Right, row 1 = Up) the walkthrough edits. */
  editSlot: { category: 3, row: 0 },
  tokenBar: ["{time}", "{score}", "{clock}", "{channel}", "{preset}", "{match}", "{opponent_score}", "{score_diff}", "{result}"],
  bindings: [
    { id: "b1", action: "Direction Up", key: "Button 1", mode: "Single", device: "Gamepad" },
    { id: "b2", action: "Direction Down", key: "Button 2", mode: "Single", device: "Gamepad" },
    { id: "b3", action: "Direction Left", key: "Button 3", mode: "Single", device: "Gamepad" },
    { id: "b4", action: "Direction Right", key: "", mode: "Double", device: "Gamepad" },
    { id: "b5", action: "Secondary Menu", key: "Button 8", mode: "Hold", device: "Gamepad" },
    { id: "b6", action: "Toggle App", key: "F13", mode: "Double", device: "Keyboard" },
    { id: "b7", action: "Cycle Chat Channel", key: "F14", mode: "Single", device: "Keyboard" },
  ] satisfies readonly Binding[],
  controller: "Xbox Wireless Controller (XInput)",
  chatKeys: [
    { label: "Public", key: "T" },
    { label: "Team", key: "Y" },
    { label: "Party", key: "U" },
  ],
  process: "RocketLeague.exe",
  chatOpenDelay: "40 ms",
  editsBindingRow: 3,
  score: {
    value: 3,
    label: "Game Session Counter",
    captionBefore: "Typed in-game: +1 then Enter",
    captionAfter: "Committed from the in-game counter",
    streakLabel: "Current streak",
    bestLabel: "Best streak",
    history: [
      { when: "0:11", preset: "Ranked", result: "W", delta: 1 },
      { when: "0:34", preset: "Ranked", result: "W", delta: 1 },
      { when: "0:58", preset: "Ranked", result: "L", delta: -1 },
    ] as readonly HistoryRow[],
    newRow: { when: "3:58", preset: "Ranked", result: "W", delta: 1 } as HistoryRow,
    streakPips: ["W", "W", "L"] as ReadonlyArray<"W" | "L">,
    currentStreak: "2W",
    bestStreak: "3W",
  },
  overlays: {
    title: "Overlay Layout Mode",
    lead: "Locked overlays click through during matches. Unlock to drag: they snap to the screen edges, centre, thirds, quarters, golden-ratio lines and each other.",
    note: "Overlays snap within 16 px. While unlocked, a full-screen layer draws those lines where they really are; guides never show during play.",
    lockButton: "Unlock Overlays",
    resetButton: "Reset Positions",
    toggles: [
      { label: "Hide overlays when app is paused", checked: true },
      { label: "Only show overlays while in-game", checked: false },
      { label: "Show snap guides while unlocked", checked: true },
    ],
    cards: [
      { title: "Overlay 1: Application Status", enabled: true, opacity: "90%" },
      { title: "Overlay 2: Quick Chat Preview", enabled: true, opacity: "95%" },
      { title: "Overlay 3: Game Session Counter", enabled: true, opacity: "90%" },
      { title: "Overlay 4: Match Clock", enabled: false, opacity: "90%" },
    ],
  },
  overlay: {
    menuTitle: "PRIMARY MENU",
    rows: ["Great pass!", "All yours.", "Nice shot!", "What a save!"],
    selectedRow: 1,
    direction: "Up" as Direction,
    readyLabel: "Ready",
    holdLabel: "Keep holding…",
  },
  status: { name: "QuickRelay", state: "ACTIVE", preset: "Ranked", channel: "Team" },
  scoreStrip: { blue: 3, orange: 2, clock: "1:12" },
  sendKeys: { chatKey: "Y", message: MATCH_SENT.text, enter: "Enter" },
  savedNote: "Saved",
} as const;
