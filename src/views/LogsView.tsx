import { useEffect, useState } from "react";
import { api } from "../api";
import type { LogEntry } from "../types";

export function LogsView() {
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [copied, setCopied] = useState(false);

  const refresh = () => {
    api.getLogs().then(setLogs).catch(() => {});
  };

  useEffect(() => {
    refresh();
  }, []);

  const copyAll = async () => {
    const text = logs.map((l) => `[${l.timestamp}] ${l.message}`).join("\n");
    await navigator.clipboard.writeText(text);
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  };

  return (
    <div className="panel">
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: "10px" }}>
        <strong>Technical Logs (Private chat messages are never logged)</strong>
        <div style={{ display: "flex", gap: "8px" }}>
          <button className="btn" onClick={refresh}>
            Refresh
          </button>
          <button className="btn" onClick={() => void copyAll()}>
            {copied ? "Copied" : "Copy Logs"}
          </button>
          <button
            className="btn btn-danger"
            onClick={() => api.clearLogs().then(() => setLogs([]))}
          >
            Clear
          </button>
        </div>
      </div>

      <div
        style={{
          background: "var(--bg-canvas)",
          border: "1px solid var(--border-subtle)",
          borderRadius: "var(--radius-sm)",
          padding: "10px",
          fontFamily: "var(--font-mono)",
          fontSize: "11px",
          maxHeight: "420px",
          overflowY: "auto",
        }}
      >
        {logs.length === 0 ? (
          <span style={{ color: "var(--text-muted)" }}>No technical log entries.</span>
        ) : (
          logs.map((l, i) => (
            <div key={i} style={{ marginBottom: "4px" }}>
              <span style={{ color: "var(--text-muted)" }}>[{l.timestamp}] </span>
              <span>{l.message}</span>
            </div>
          ))
        )}
      </div>
    </div>
  );
}
