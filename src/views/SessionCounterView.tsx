import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { save } from "@tauri-apps/plugin-dialog";
import { api } from "../api";
import type { ApplicationSettings, SessionHistory } from "../types";

interface Props {
  settings: ApplicationSettings;
  onUpdate: (next: ApplicationSettings) => Promise<void>;
}

/** Pure stats so they can be unit tested without the backend. */
export function summarizeHistory(history: SessionHistory | null) {
  const matches = history?.matches ?? [];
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
  return { played: matches.length, wins, losses, net, best, current, currentSign };
}

export function SessionCounterView({ settings, onUpdate }: Props) {
  const [history, setHistory] = useState<SessionHistory | null>(null);
  const [exportNote, setExportNote] = useState<string | null>(null);

  const loadHistory = useCallback(() => {
    api.getSessionHistory().then(setHistory).catch(() => {});
  }, []);

  useEffect(() => {
    loadHistory();
    const unlisten = listen("quickrelay://history-changed", loadHistory);
    return () => {
      void unlisten.then((f) => f());
    };
  }, [loadHistory]);

  const handleReset = async () => {
    await api.resetSessionScore();
    loadHistory();
    await onUpdate({
      ...settings,
      session_counter: { score: 0, armed: false },
    });
  };

  const handleExportCsv = async () => {
    try {
      const stamp = new Date().toISOString().slice(0, 10);
      const path = await save({
        title: "Export session results",
        defaultPath: `quickrelay-session-${stamp}.csv`,
        filters: [{ name: "CSV", extensions: ["csv"] }],
      });
      if (!path) return;
      await api.exportSessionCsvToFile(path);
      setExportNote(`Saved ${path}`);
    } catch (err) {
      setExportNote(`Export failed: ${String(err)}`);
    }
  };

  const stats = summarizeHistory(history);
  const recent = (history?.matches ?? []).slice(-8).reverse();

  const stat = (label: string, value: string, tone?: "ok" | "warn") => (
    <div style={{ display: "grid", gap: "2px" }}>
      <span style={{ fontSize: "11px", color: "var(--text-secondary)" }}>{label}</span>
      <span
        style={{
          fontFamily: "var(--font-mono)",
          fontSize: "18px",
          fontWeight: 700,
          color:
            tone === "ok" ? "var(--accent-cyan)" : tone === "warn" ? "var(--accent-amber)" : undefined,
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
            {settings.session_counter.score >= 0
              ? `+${settings.session_counter.score}`
              : settings.session_counter.score}
          </div>
          <button className="btn btn-danger" onClick={() => void handleReset()}>
            Reset Score to 0
          </button>
        </div>

        <label style={{ display: "flex", alignItems: "center", gap: "8px" }}>
          <input
            type="checkbox"
            checked={settings.overlays.counter.enabled}
            onChange={(e) =>
              void onUpdate({
                ...settings,
                overlays: {
                  ...settings.overlays,
                  counter: { ...settings.overlays.counter, enabled: e.target.checked },
                },
              })
            }
          />
          Show Session Counter Overlay
        </label>
      </div>

      <section className="panel">
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: "12px" }}>
          <strong>Session History</strong>
          <button className="btn" onClick={() => void handleExportCsv()} disabled={stats.played === 0}>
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
          {stat("Matches", String(stats.played))}
          {stat("Wins", String(stats.wins), "ok")}
          {stat("Losses", String(stats.losses), "warn")}
          {stat("Net", stats.net > 0 ? `+${stats.net}` : String(stats.net))}
          {stat("Best streak", stats.best > 0 ? `${stats.best}W` : "-")}
          {stat(
            "Current streak",
            stats.currentSign ? `${stats.current}${stats.currentSign}` : "-"
          )}
        </div>

        {recent.length === 0 ? (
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
              {recent.map((m) => (
                <tr key={m.id} style={{ borderTop: "1px solid var(--border-subtle)" }}>
                  <td style={{ padding: "4px 8px 4px 0", fontFamily: "var(--font-mono)" }}>
                    {new Date(m.timestamp).toLocaleTimeString()}
                  </td>
                  <td
                    style={{
                      padding: "4px 8px",
                      color: m.delta > 0 ? "var(--accent-cyan)" : "var(--accent-amber)",
                      fontFamily: "var(--font-mono)",
                    }}
                  >
                    {m.delta > 0 ? `+${m.delta} W` : m.delta < 0 ? `${m.delta} L` : "0 tie"}
                  </td>
                  <td style={{ padding: "4px 8px", fontFamily: "var(--font-mono)" }}>{m.score_after}</td>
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
                    {m.preset_name}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
        {exportNote && (
          <p style={{ fontSize: "11px", color: "var(--accent-cyan)", marginBottom: 0 }}>{exportNote}</p>
        )}
      </section>
    </div>
  );
}
