import { AppDPad } from "./AppDPad";
import { formatClock } from "./formatClock";
import type { Direction } from "./slotTokens";
import "./app-replica.css";

/**
 * The four overlay windows, ported 1:1 from the app's own overlay components:
 * `StatusOverlay.tsx`, `PreviewOverlay.tsx`, `CounterOverlay.tsx`, `ClockOverlay.tsx`.
 *
 * Every size, padding, border, font and colour below is copied from those files, so
 * these are the app's windows and not an impression of them. In the app each one is
 * its own always-on-top window; here they are positioned over a real Rocket League
 * capture, which is exactly what they look like while you play.
 */

export type OverlayDeck = {
  status: {
    connected: boolean;
    channel: string;
    preset: string;
    feedback: string | null;
    inGame: boolean;
  };
  preview: {
    open: boolean;
    direction: Direction | null;
    rows: string[];
    selected: number;
    hold: number | null;
  };
  counter: { score: number; armed: boolean };
  clock: { detected: boolean; clockSecs: number | null; score: number | null; opponent: number | null };
  locked: boolean;
};

export function StatusOverlay({ deck }: { deck: OverlayDeck }) {
  const s = deck.status;
  return (
    <div
      className="qr-overlay qr-overlay--status"
      style={{
        padding: "8px 12px",
        opacity: 0.9,
        background: "var(--bg-canvas)",
        border: deck.locked ? "1px solid var(--border-subtle)" : "2px dashed var(--accent-cyan)",
        borderRadius: "var(--radius-md)",
        color: "var(--text-primary)",
        display: "flex",
        flexDirection: "column",
        justifyContent: "space-between",
        gap: "2px",
        overflow: "hidden",
        lineHeight: 1.25,
      }}
    >
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", fontSize: "11px", minHeight: 0 }}>
        <span style={{ fontWeight: 700, color: s.connected ? "var(--accent-cyan)" : "var(--accent-red)", whiteSpace: "nowrap" }}>
          {s.connected ? "QUICKRELAY ON" : "PAUSED"}
        </span>
        <span style={{ display: "flex", alignItems: "center", gap: "6px" }}>
          <span style={{ color: "var(--accent-amber)", fontFamily: "var(--font-mono)", whiteSpace: "nowrap" }}>
            {s.channel.toUpperCase()}
          </span>
        </span>
      </div>
      <div style={{ fontSize: "12px", fontWeight: 600, whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis", minHeight: 0 }}>
        {s.preset}
      </div>
      <div style={{ fontSize: "10px", color: "var(--text-secondary)", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis", minHeight: 0 }}>
        {s.feedback ?? (s.inGame ? "Game Active" : "Waiting for game")} · 1 ctrl
      </div>
    </div>
  );
}

export function PreviewOverlay({ deck }: { deck: OverlayDeck }) {
  const p = deck.preview;
  const open = p.open || !deck.locked;
  if (!open) return null;
  return (
    <div
      className="qr-overlay qr-overlay--preview"
      style={{
        padding: "10px 12px",
        opacity: 0.92,
        background: "var(--bg-canvas)",
        border: deck.locked ? "1px solid var(--accent-cyan)" : "2px dashed var(--accent-cyan)",
        borderRadius: "var(--radius-md)",
        color: "var(--text-primary)",
      }}
    >
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", fontSize: "11px", marginBottom: "6px" }}>
        <span style={{ color: "var(--accent-cyan)", fontWeight: 700 }}>PRIMARY MENU</span>
        <span style={{ color: "var(--accent-amber)", display: "flex", alignItems: "center", gap: "5px" }}>
          {p.direction ? (
            <>
              <AppDPad direction={p.direction} size={18} activeColor="var(--accent-amber)" />
              <span>{p.direction}</span>
            </>
          ) : deck.locked ? (
            "Press direction..."
          ) : (
            "Preview Overlay (Unlocked)"
          )}
        </span>
      </div>
      <div style={{ display: "grid", gap: "4px" }}>
        {p.direction
          ? p.rows.map((text, idx) => (
              <div
                key={idx}
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: "8px",
                  fontSize: "12px",
                  padding: "3px 6px",
                  background: "var(--bg-card)",
                  borderRadius: "var(--radius-sm)",
                  opacity: idx === p.selected ? 1 : 0.4,
                }}
              >
                <AppDPad direction={(["Up", "Down", "Left", "Right"] as Direction[])[idx]} size={20} />
                <span>{text || "(empty)"}</span>
              </div>
            ))
          : (["Up", "Down", "Left", "Right"] as Direction[]).map((d) => (
              <div key={d} style={{ display: "flex", alignItems: "center", gap: "6px", fontSize: "11px", color: "var(--text-secondary)" }}>
                <AppDPad direction={d} size={16} />
                <span>Ready</span>
              </div>
            ))}
      </div>
      {p.hold !== null && (
        <div style={{ marginTop: "6px" }} aria-label="Hold progress">
          <div style={{ height: "4px", borderRadius: "2px", background: "var(--bg-card)", overflow: "hidden" }}>
            <div style={{ width: `${Math.round(p.hold * 100)}%`, height: "100%", background: "var(--accent-cyan)" }} />
          </div>
          <span style={{ fontSize: "9px", color: "var(--text-secondary)" }}>Keep holding…</span>
        </div>
      )}
    </div>
  );
}

export function CounterOverlay({ deck }: { deck: OverlayDeck }) {
  const c = deck.counter;
  return (
    <div
      className="qr-overlay qr-overlay--counter"
      style={{
        padding: "8px 12px",
        opacity: 0.9,
        background: "var(--bg-canvas)",
        border: deck.locked
          ? `1px solid ${c.armed ? "var(--accent-amber)" : "var(--border-subtle)"}`
          : "2px dashed var(--accent-cyan)",
        borderRadius: "var(--radius-md)",
        color: "var(--text-primary)",
        display: "flex",
        flexDirection: "column",
        justifyContent: "center",
      }}
    >
      <div style={{ display: "flex", justifyContent: "space-between", fontSize: "11px" }}>
        <span style={{ color: "#9aa5b5" }}>SESSION SCORE</span>
        <span style={{ color: c.armed ? "#f59e0b" : "#6b7687", fontWeight: 600 }}>{c.armed ? "ARMED" : "LOCKED"}</span>
      </div>
      <div style={{ fontSize: "20px", fontWeight: 700, fontFamily: "var(--font-mono)" }}>
        {c.score >= 0 ? `+${c.score}` : c.score}
      </div>
    </div>
  );
}

export function ClockOverlay({ deck }: { deck: OverlayDeck }) {
  const r = deck.clock;
  const clockText = r.detected ? formatClock(r.clockSecs) : "--:--";
  const hasScores = r.detected && r.score !== null && r.opponent !== null;
  return (
    <div
      className="qr-overlay qr-overlay--clock"
      style={{
        padding: "8px 14px",
        opacity: 0.9,
        background: "var(--bg-canvas)",
        border: deck.locked ? "1px solid var(--border-subtle)" : "2px dashed var(--accent-cyan)",
        borderRadius: "var(--radius-md)",
        color: "var(--text-primary)",
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "center",
        gap: "4px",
        overflow: "hidden",
        fontSize: "13px",
      }}
    >
      <div
        style={{
          fontFamily: "var(--font-mono)",
          fontSize: "28px",
          fontWeight: 700,
          lineHeight: 1.05,
          letterSpacing: "0.04em",
        }}
      >
        {clockText}
      </div>
      {hasScores ? (
        <div style={{ display: "flex", alignItems: "center", gap: "8px", fontFamily: "var(--font-mono)", fontSize: "15px", fontWeight: 700 }}>
          <span style={{ color: "var(--accent-cyan)" }}>{r.score}</span>
          <span style={{ color: "var(--text-muted)" }}>-</span>
          <span style={{ color: "var(--accent-amber)" }}>{r.opponent}</span>
        </div>
      ) : (
        <div style={{ fontSize: "11px", color: "var(--text-muted)", opacity: 0.72 }}>scoreboard off</div>
      )}
    </div>
  );
}
