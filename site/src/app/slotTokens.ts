/** Copied verbatim from `src/views/EditChatsView.tsx` (`SLOT_TOKEN_HELP`), which mirrors
 *  `SLOT_TOKENS` in `src-tauri/src/input_fsm.rs`. Keep in step with the app. */
export type Direction = "Up" | "Down" | "Left" | "Right";

export const SLOT_TOKEN_HELP: Array<{ token: string; label: string; sample: string }> = [
  { token: "{time}", label: "Match clock, or the wall clock", sample: "4:24" },
  { token: "{score}", label: "Your goals this match", sample: "2" },
  { token: "{clock}", label: "Match clock only", sample: "4:24" },
  { token: "{channel}", label: "Channel being sent to", sample: "Team" },
  { token: "{preset}", label: "Active preset name", sample: "Ranked" },
  { token: "{match}", label: "Both scores", sample: "2-1" },
  { token: "{opponent_score}", label: "Opponent goals this match", sample: "1" },
  { token: "{score_diff}", label: "Your goals minus theirs", sample: "+2" },
  { token: "{result}", label: "won / lost / drawn, or leading / trailing / tied while the clock runs", sample: "won" },
];
