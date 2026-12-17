/** Shared, product-shaped types for the site and its GUI replica. */

export type Direction = "Up" | "Down" | "Left" | "Right";

export type Channel = "Inherit" | "Public" | "Team" | "Party";

/** Visual state of the replica shell; driven by the walkthrough step controller. */
export type GuiState = {
  /** Which sidebar item is lit. */
  tab: string;
  /** Which panel is mounted, or the game view. */
  view: "chats" | "controls" | "score" | "overlays" | "game";
  enabled: boolean;
  paused?: boolean;
  /** The active chat channel, shown in the top bar badge. */
  channel: Channel;
};

export type ChatSlot = {
  text: string;
  channel: Channel;
  enabled: boolean;
};

export type ChatCategory = {
  first: Direction;
  slots: [ChatSlot, ChatSlot, ChatSlot, ChatSlot];
};

export type Binding = {
  id: string;
  action: string;
  key: string;
  mode: "Single" | "Double" | "Triple" | "Hold";
  device: "Gamepad" | "Keyboard";
  repeats?: boolean;
};

export type HistoryRow = {
  when: string;
  preset: string;
  result: "W" | "L";
  delta: 1 | -1;
};

export type Theme = {
  name: string;
  canvas: string;
  panel: string;
  accent: string;
  ink: string;
  /** Light themes need dark text on buttons. */
  onAccent: string;
};
