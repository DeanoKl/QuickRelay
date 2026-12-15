import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { SLOT_TOKEN_HELP } from "../views/EditChatsView";

describe("SLOT_TOKENS sync between Rust and TypeScript", () => {
  it("lists the exact same tokens in input_fsm.rs and EditChatsView.tsx", () => {
    const rustSrc = readFileSync(
      resolve(__dirname, "../../src-tauri/src/input_fsm.rs"),
      "utf8"
    );
    const match = rustSrc.match(/pub const SLOT_TOKENS:\s*\[&str;\s*\d+\]\s*=\s*\[([\s\S]*?)\];/);
    expect(match).not.toBeNull();
    const rustTokens = Array.from(match![1].matchAll(/"([^"]+)"/g), (m) => m[1]);
    const tsTokens = SLOT_TOKEN_HELP.map((t) => t.token);
    expect(tsTokens).toEqual(rustTokens);
  });
});
