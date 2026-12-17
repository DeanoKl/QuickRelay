import { SLOT_TOKEN_HELP } from "./slotTokens";
import { AppDPad } from "./AppDPad";
import type { Direction } from "./slotTokens";
import "./app-replica.css";

/**
 * Quick Chats, ported from `src/views/EditChatsView.tsx`: same panel order, same
 * "1st Press (Up)" headings, the same row grid (`30px minmax(0,1fr) 82px auto auto`),
 * the same inputs and selects, the same token strip. Editable-looking, but inert:
 * the story supplies the slot text so the visitor can watch a message being typed.
 */

export type Slot = {
  text: string;
  channel: "Inherit" | "Public" | "Team" | "Party";
  enabled?: boolean;
};

type Props = {
  presets: string[];
  activePreset: string;
  menu: "Primary" | "Secondary";
  slots: Record<Direction, Slot[]>;
  /** `[first, second]` of the slot being edited, or null. */
  editing: [Direction, number] | null;
  channel: string;
  tokenHint: string;
};

const DIRECTIONS: readonly Direction[] = ["Up", "Down", "Left", "Right"] as const;

export function ChatsView({ presets, activePreset, menu, slots, editing, channel, tokenHint }: Props) {
  return (
    <div style={{ display: "grid", gridTemplateColumns: "210px minmax(0, 1fr)", gap: "16px" }}>
      <aside className="panel no-print" style={{ marginBottom: 0, minWidth: 0, overflow: "hidden" }}>
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: "10px" }}>
          <strong style={{ fontSize: "13px" }}>Presets ({presets.length})</strong>
        </div>

        <div style={{ display: "flex", gap: "6px", marginBottom: "10px" }}>
          <input className="input" placeholder="New preset name..." style={{ flex: 1, minWidth: 0 }} readOnly />
          <button className="btn btn-primary">Add</button>
        </div>

        <div style={{ display: "grid", gap: "6px", gridTemplateColumns: "minmax(0, 1fr)", marginBottom: "12px" }}>
          {presets.map((p) => {
            const isSelected = p === activePreset;
            const isActive = p === activePreset;
            return (
              <div
                key={p}
                title={p}
                style={{
                  padding: "8px",
                  borderRadius: "var(--radius-sm)",
                  border: `1px solid ${isSelected ? "var(--accent-cyan)" : "var(--border-subtle)"}`,
                  background: isSelected ? "var(--accent-cyan-dim)" : "var(--bg-card)",
                  cursor: "pointer",
                  display: "flex",
                  justifyContent: "space-between",
                  alignItems: "center",
                  gap: "6px",
                  minWidth: 0,
                  overflow: "hidden",
                  opacity: 1,
                }}
              >
                <span style={{ flex: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                  {p}
                </span>
                {isActive && (
                  <span className="badge badge-ok" style={{ flexShrink: 0 }}>
                    ACTIVE
                  </span>
                )}
              </div>
            );
          })}
        </div>

        <div style={{ display: "grid", gap: "6px", gridTemplateColumns: "minmax(0, 1fr)" }}>
          <button className="btn" disabled>Set Active</button>
          <button className="btn">Duplicate</button>
          <button className="btn btn-danger">Delete</button>
          <hr style={{ border: "none", borderTop: "1px solid var(--border-subtle)", width: "100%" }} />
          <button className="btn">Export Selected</button>
          <button className="btn">Export All</button>
          <label className="btn" style={{ textAlign: "center" }}>
            Import JSON
          </label>
          <button className="btn">Print Reference Sheet</button>
          <button className="btn" title="Copy this preset as JSON that someone else can paste back in">
            Copy as Share Code
          </button>
        </div>
      </aside>

      <section style={{ minWidth: 0 }}>
        <div className="panel" style={{ display: "flex", flexWrap: "wrap", gap: "12px", alignItems: "center" }}>
          <input
            className="input"
            value={activePreset}
            readOnly
            style={{ fontWeight: 600, minWidth: "200px" }}
          />
          <label style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            <input type="checkbox" defaultChecked readOnly />
            Enabled
          </label>
          <label style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            Preset Channel:
            <select className="select" defaultValue="Inherit">
              <option value="Inherit">Inherit ({channel})</option>
              <option value="Public">Public</option>
              <option value="Team">Team</option>
              <option value="Party">Party</option>
            </select>
          </label>

          <div className="no-print" style={{ marginLeft: "auto", display: "flex", gap: "6px", alignItems: "center", flexWrap: "wrap" }}>
            <button type="button" className={`btn ${menu === "Primary" ? "btn-primary" : ""}`}>
              Primary Menu (16){menu === "Primary" ? " ✓" : ""}
            </button>
            <button type="button" className={`btn ${menu === "Secondary" ? "btn-primary" : ""}`}>
              Secondary Menu (16){menu === "Secondary" ? " ✓" : ""}
            </button>
            <button type="button" className={`btn ${menu === "Primary" ? "" : "btn-primary"}`} disabled={menu === "Primary"}>
              {menu === "Primary" ? "Active: Primary" : "Select Primary Menu"}
            </button>
          </div>
        </div>

        <div className="panel no-print" style={{ marginBottom: "12px", padding: "10px 12px" }} aria-label="Available message tokens">
          <div style={{ display: "flex", alignItems: "center", gap: "8px", flexWrap: "wrap" }}>
            <span style={{ fontSize: "12px", fontWeight: 600, color: "var(--text-secondary)" }}>
              Insert into a message:
            </span>
            {SLOT_TOKEN_HELP.map((t) => (
              <button
                key={t.token}
                className="btn"
                style={{ padding: "2px 8px", fontFamily: "var(--font-mono)", fontSize: "11px" }}
                title={`${t.label}. Example: ${t.sample}`}
              >
                {t.token}
              </button>
            ))}
            <span style={{ fontSize: "11px", color: "var(--text-secondary)" }}>{tokenHint}</span>
          </div>
        </div>

        <div className="chat-grid-2col">
          {DIRECTIONS.map((dir) => (
            <div key={dir} className="panel" style={{ marginBottom: 0 }}>
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: "8px",
                  fontWeight: 600,
                  marginBottom: "10px",
                  color: "var(--accent-cyan)",
                }}
              >
                <AppDPad direction={dir} size={24} />
                <span>1st Press ({dir})</span>
              </div>
              <div style={{ display: "grid", gap: "8px" }}>
                {slots[dir].map((msg, idx) => {
                  const isEditing = editing !== null && editing[0] === dir && editing[1] === idx;
                  const second = DIRECTIONS[idx];
                  return (
                    <div
                      key={second}
                      data-focus={isEditing ? "target" : undefined}
                      style={{
                        display: "grid",
                        gridTemplateColumns: "30px minmax(0, 1fr) 82px auto auto",
                        gap: "6px",
                        alignItems: "center",
                        opacity: msg.enabled === false ? 0.45 : 1,
                      }}
                    >
                      <span title={`2nd Press: ${second}`} style={{ display: "flex", alignItems: "center", justifyContent: "center" }}>
                        <AppDPad direction={second} size={22} />
                      </span>
                      <input
                        className="input"
                        style={{ minWidth: 0 }}
                        value={msg.text}
                        readOnly
                        placeholder={isEditing ? "Try: GG {score}, {time}" : "Empty slot..."}
                        title="Tip: {time}, {score}, {channel} and {preset} are filled in when the message is sent"
                      />
                      <select className="select" defaultValue={msg.channel} title="Effective channel">
                        <option value="Inherit">Inherit</option>
                        <option value="Public">Public</option>
                        <option value="Team">Team</option>
                        <option value="Party">Party</option>
                      </select>
                      <input type="checkbox" defaultChecked={msg.enabled !== false} readOnly title="Enable slot" />
                      <button className="btn no-print" title="Clear slot" style={{ padding: "4px 8px" }}>
                        ×
                      </button>
                    </div>
                  );
                })}
              </div>
            </div>
          ))}
        </div>
      </section>
    </div>
  );
}
