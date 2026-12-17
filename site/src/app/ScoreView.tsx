/**
 * Score Tracker, ported from `src/views/SessionCounterView.tsx`: same panel, same
 * "Game Session Counter" heading and explanation, the same big monospace score plate,
 * the same six stats and the same session-history table.
 */
export type SessionMatch = { time: string; delta: number; scoreAfter: number; preset: string };

type Props = { score: number; matches: SessionMatch[] };

export function ScoreView({ score, matches, sent = false }: Props & { sent?: boolean }) {
  const wins = matches.filter((m) => m.delta > 0).length;
  const losses = matches.filter((m) => m.delta < 0).length;
  const net = matches.reduce((sum, m) => sum + m.delta, 0);
  let best = 0;
  let run = 0;
  for (const m of matches) {
    run = m.delta > 0 ? run + 1 : 0;
    best = Math.max(best, run);
  }
  let current = 0;
  let currentSign: "W" | "L" | null = null;
  for (let i = matches.length - 1; i >= 0; i--) {
    const sign = matches[i].delta > 0 ? "W" : matches[i].delta < 0 ? "L" : null;
    if (!sign) break;
    if (currentSign === null) currentSign = sign;
    if (sign !== currentSign) break;
    current++;
  }

  const stat = (label: string, value: string, tone?: "ok" | "warn") => (
    <div style={{ display: "grid", gap: "2px" }}>
      <span style={{ fontSize: "11px", color: "var(--text-secondary)" }}>{label}</span>
      <span
        style={{
          fontFamily: "var(--font-mono)",
          fontSize: "18px",
          fontWeight: 700,
          color: tone === "ok" ? "var(--accent-cyan)" : tone === "warn" ? "var(--accent-amber)" : undefined,
        }}
      >
        {value}
      </span>
    </div>
  );

  return (
    <div>
      <div className="panel">
        <h2 style={{ marginTop: 0, fontSize: "15px" }}>Game Session Counter</h2>
        <p style={{ color: "var(--text-secondary)", marginTop: 0 }}>
          Tracks your net win/loss score during a session. Press your Unlock shortcut in-game, type{" "}
          <code>+</code> or <code>-</code> followed by a number, and press <code>Enter</code> (or{" "}
          <code>Esc</code> to cancel).
        </p>

        <div style={{ display: "flex", alignItems: "center", gap: "18px", margin: "16px 0" }}>
          <div
            data-focus={sent ? "target" : undefined}
            style={{
              padding: "14px 24px",
              background: "var(--bg-card)",
              border: "1px solid var(--border-subtle)",
              borderRadius: "var(--radius-md)",
              fontFamily: "var(--font-mono)",
              fontSize: "26px",
              fontWeight: 700,
            }}
          >
            {score >= 0 ? `+${score}` : score}
          </div>
          <button className="btn btn-danger">Reset Score to 0</button>
        </div>

        <label style={{ display: "flex", alignItems: "center", gap: "8px" }}>
          <input type="checkbox" defaultChecked readOnly />
          Show Session Counter Overlay
        </label>
      </div>

      <section className="panel">
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: "12px" }}>
          <strong>Session History</strong>
          <button className="btn" disabled={matches.length === 0}>
            Export CSV
          </button>
        </div>

        <div
          style={{
            display: "grid",
            gridTemplateColumns: "repeat(auto-fit, minmax(96px, 1fr))",
            gap: "12px",
            marginBottom: "14px",
          }}
        >
          {stat("Matches", String(matches.length))}
          {stat("Wins", String(wins), "ok")}
          {stat("Losses", String(losses), "warn")}
          {stat("Net", net > 0 ? `+${net}` : String(net))}
          {stat("Best streak", best > 0 ? `${best}W` : "-")}
          {stat("Current streak", currentSign ? `${current}${currentSign}` : "-")}
        </div>

        {matches.length === 0 ? (
          <p style={{ color: "var(--text-secondary)", margin: 0 }}>
            No matches recorded yet. Each committed <code>+</code>/<code>-</code> adjustment in-game
            appears here. Reset clears the list; export first if you want to keep it.
          </p>
        ) : (
          <table style={{ width: "100%", borderCollapse: "collapse", fontSize: "12px" }}>
            <thead>
              <tr style={{ textAlign: "left", color: "var(--text-secondary)" }}>
                <th style={{ padding: "4px 8px 4px 0", fontWeight: 500 }}>When</th>
                <th style={{ padding: "4px 8px", fontWeight: 500 }}>Result</th>
                <th style={{ padding: "4px 8px", fontWeight: 500 }}>Score</th>
                <th style={{ padding: "4px 8px", fontWeight: 500 }}>Preset</th>
              </tr>
            </thead>
            <tbody>
              {[...matches].reverse().map((m, i) => (
                <tr key={`${m.time}-${i}`} style={{ borderTop: "1px solid var(--border-subtle)" }}>
                  <td style={{ padding: "4px 8px 4px 0", fontFamily: "var(--font-mono)" }}>{m.time}</td>
                  <td
                    style={{
                      padding: "4px 8px",
                      color: m.delta > 0 ? "var(--accent-cyan)" : "var(--accent-amber)",
                      fontFamily: "var(--font-mono)",
                    }}
                  >
                    {m.delta > 0 ? `+${m.delta} W` : m.delta < 0 ? `${m.delta} L` : "0 tie"}
                  </td>
                  <td style={{ padding: "4px 8px", fontFamily: "var(--font-mono)" }}>{m.scoreAfter}</td>
                  <td
                    style={{
                      padding: "4px 8px",
                      color: "var(--text-secondary)",
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                      maxWidth: "180px",
                    }}
                  >
                    {m.preset}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </section>
    </div>
  );
}
