import { AppDPad } from "./AppDPad";
import type { Direction } from "./slotTokens";

/**
 * In-Game Overlays, ported from `src/views/OverlaysView.tsx`: the layout-mode panel
 * with its three checkboxes and the lock button, then one panel per overlay
 * ("Overlay 1: Application Status" …) with the same four-column field grid.
 */
type Widget = { title: string; opacity: number; x: number; y: number; width: number; enabled: boolean };

const WIDGETS: Widget[] = [
  { title: "Overlay 1: Application Status", opacity: 0.9, x: 0.02, y: 0.03, width: 240, enabled: true },
  { title: "Overlay 2: Quick Chat Preview", opacity: 0.92, x: 0.02, y: 0.18, width: 260, enabled: true },
  { title: "Overlay 3: Game Session Counter", opacity: 0.9, x: 0.84, y: 0.86, width: 200, enabled: true },
  { title: "Overlay 4: Match Clock", opacity: 0.9, x: 0.42, y: 0.88, width: 300, enabled: true },
];

export function OverlaysView({ unlocked, selected, focus }: { unlocked: boolean; selected: Direction | null; focus?: string | null }) {
  return (
    <div>
      <section
        className="panel"
        style={{ display: "flex", flexWrap: "wrap", justifyContent: "space-between", alignItems: "center", gap: "12px" }}
      >
        <div>
          <strong>Overlay Layout Mode</strong>
          <div style={{ color: "var(--text-secondary)", fontSize: "12px" }}>
            Locked overlays are click-through during matches. Unlock to drag; they snap to screen
            edges, the screen centre, the thirds, the quarters, the golden-ratio lines and the other
            overlays' edges and centres.
          </div>
          <div style={{ display: "flex", flexWrap: "wrap", gap: "14px", marginTop: "8px" }}>
            <label style={{ display: "inline-flex", alignItems: "center", gap: "6px", fontSize: "12px" }}>
              <input type="checkbox" defaultChecked readOnly />
              Hide overlays when app is paused
            </label>
            <label style={{ display: "inline-flex", alignItems: "center", gap: "6px", fontSize: "12px" }}>
              <input type="checkbox" defaultChecked readOnly />
              Only show overlays while in-game
            </label>
            <label style={{ display: "inline-flex", alignItems: "center", gap: "6px", fontSize: "12px" }}>
              <input type="checkbox" defaultChecked readOnly />
              Show snap guides while unlocked
            </label>
          </div>
          <div style={{ color: "var(--text-muted)", fontSize: "11px", marginTop: "6px" }}>
            Overlays snap within 16 px of the screen centre, thirds, quarters, golden-ratio lines and
            each other's edges. While unlocked, a full-screen layer draws those lines where they
            really are, and each overlay shows its position; guides never show during play.
          </div>
          {unlocked && (
            <div style={{ marginTop: "6px", display: "flex", gap: "8px", alignItems: "center" }}>
              <button className="btn">Guide Window Report</button>
              <span style={{ color: "var(--text-muted)", fontSize: "11px" }}>
                Window rect vs. screen rect, in physical pixels.
              </span>
            </div>
          )}
        </div>
        <div style={{ display: "flex", gap: "8px" }}>
          <button className={`btn ${unlocked ? "" : "btn-primary"}`} data-focus={focus === "lock" ? "target" : undefined}>
            {unlocked ? "Lock Overlays" : "Unlock Overlays"}
          </button>
          <button className="btn">Reset Positions</button>
        </div>
      </section>

      {WIDGETS.map((w) => (
        <section className="panel" key={w.title} data-focus={focus === w.title ? "target" : undefined}>
          <div style={{ display: "flex", justifyContent: "space-between", marginBottom: "10px" }}>
            <strong>{w.title}</strong>
            <label style={{ display: "flex", alignItems: "center", gap: "6px" }}>
              <input type="checkbox" defaultChecked={w.enabled} readOnly />
              Enabled
            </label>
          </div>
          <div style={{ display: "grid", gridTemplateColumns: "repeat(4, 1fr)", gap: "10px" }}>
            <label style={{ display: "grid", gap: "4px" }}>
              Opacity ({Math.round(w.opacity * 100)}%)
              <input type="range" min={0.2} max={1} step={0.05} defaultValue={w.opacity} readOnly />
            </label>
            <label style={{ display: "grid", gap: "4px" }}>
              X ({Math.round(w.x * 100)}%)
              <input type="range" min={0} max={0.9} step={0.01} defaultValue={w.x} readOnly />
            </label>
            <label style={{ display: "grid", gap: "4px" }}>
              Y ({Math.round(w.y * 100)}%)
              <input type="range" min={0} max={0.9} step={0.01} defaultValue={w.y} readOnly />
            </label>
            <label style={{ display: "grid", gap: "4px" }}>
              Width (px)
              <input className="input" type="number" min={160} max={600} value={w.width} readOnly />
            </label>
          </div>
          {w.title.includes("Status") && (
            <div
              style={{
                display: "grid",
                gap: "12px",
                marginTop: "12px",
                paddingTop: "10px",
                borderTop: "1px solid var(--border-subtle)",
                fontSize: "12px",
              }}
            >
              <div style={{ display: "flex", flexWrap: "wrap", gap: "14px", alignItems: "center" }}>
                <label style={{ display: "inline-flex", alignItems: "center", gap: "6px" }}>
                  <input type="checkbox" defaultChecked readOnly />
                  Kickoff warning
                </label>
                <label style={{ display: "inline-flex", alignItems: "center", gap: "6px" }}>
                  Warn at (s)
                  <input className="input" type="number" min={2} max={300} style={{ width: "68px" }} value={30} readOnly />
                </label>
                <label style={{ display: "inline-flex", alignItems: "center", gap: "6px" }}>
                  Urgent at (s)
                  <input className="input" type="number" min={1} max={299} style={{ width: "68px" }} value={10} readOnly />
                </label>
              </div>
            </div>
          )}
        </section>
      ))}

      {/* The overlay windows themselves, drawn to their configured size and position over the
          layout, so the panel and the result are visible in one place. */}
      <section className="panel" style={{ position: "relative", padding: 0, overflow: "hidden" }}>
        <div className="qr-overlay-field" aria-hidden="true">
          <span className="qr-of-status">
            <span style={{ display: "flex", justifyContent: "space-between", alignItems: "center", fontSize: "11px" }}>
              <span style={{ fontWeight: 700, color: "var(--accent-cyan)", whiteSpace: "nowrap" }}>QUICKRELAY ON</span>
              <span style={{ color: "var(--accent-amber)", fontFamily: "var(--font-mono)", whiteSpace: "nowrap" }}>TEAM</span>
            </span>
            <span style={{ fontSize: "12px", fontWeight: 600 }}>Ranked</span>
            <span style={{ fontSize: "10px", color: "var(--text-secondary)" }}>Game Active · 1 ctrl</span>
          </span>
          <span className="qr-of-preview">
            <span style={{ display: "flex", justifyContent: "space-between", alignItems: "center", fontSize: "11px", marginBottom: "6px" }}>
              <span style={{ color: "var(--accent-cyan)", fontWeight: 700 }}>PRIMARY MENU</span>
              <span style={{ color: "var(--accent-amber)", display: "flex", alignItems: "center", gap: "5px" }}>
                {selected ? (
                  <>
                    <AppDPad direction={selected} size={18} activeColor="var(--accent-amber)" />
                    <span>{selected}</span>
                  </>
                ) : (
                  "Press direction..."
                )}
              </span>
            </span>
            <span style={{ display: "grid", gap: "4px" }}>
              {(["Up", "Down", "Left", "Right"] as Direction[]).map((d) => (
                <span key={d} style={{ display: "flex", alignItems: "center", gap: "6px", fontSize: "11px", color: "var(--text-secondary)" }}>
                  <AppDPad direction={d} size={16} />
                  <span>{selected ? "Great pass!" : "Ready"}</span>
                </span>
              ))}
            </span>
          </span>
          <span className="qr-of-counter">
            <span style={{ display: "flex", justifyContent: "space-between", fontSize: "11px" }}>
              <span style={{ color: "var(--text-secondary)" }}>SESSION SCORE</span>
              <span style={{ color: "var(--text-muted)", fontWeight: 600 }}>LOCKED</span>
            </span>
            <span style={{ fontSize: "20px", fontWeight: 700, fontFamily: "var(--font-mono)" }}>+3</span>
          </span>
          <span className="qr-of-clock">
            <span style={{ fontFamily: "var(--font-mono)", fontSize: "28px", fontWeight: 700, lineHeight: 1.05, letterSpacing: "0.04em" }}>
              1:12
            </span>
            <span style={{ display: "flex", alignItems: "center", gap: "8px", fontFamily: "var(--font-mono)", fontSize: "15px", fontWeight: 700 }}>
              <span style={{ color: "var(--accent-cyan)" }}>3</span>
              <span style={{ color: "var(--text-muted)" }}>-</span>
              <span style={{ color: "var(--accent-amber)" }}>2</span>
            </span>
          </span>
        </div>
      </section>
    </div>
  );
}
