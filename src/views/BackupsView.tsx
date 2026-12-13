import { useEffect, useState } from "react";
import { api } from "../api";
import type { ApplicationSettings, BackupRecord } from "../types";

interface Props {
  onRestored: (next: ApplicationSettings) => void;
}

export function BackupsView({ onRestored }: Props) {
  const [backups, setBackups] = useState<BackupRecord[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  const refresh = async () => {
    const list = await api.listBackups();
    setBackups(list);
    if (list.length > 0 && !selectedId) {
      setSelectedId(list[0].id);
    }
  };

  useEffect(() => {
    void refresh();
  }, []);

  const handleRestore = async () => {
    if (!selectedId) return;
    try {
      const restored = await api.restoreBackup(selectedId);
      onRestored(restored);
      setStatus(`Restored ${selectedId} (a pre-restore snapshot of your previous state was saved).`);
      await refresh();
    } catch (err) {
      setStatus(`Restore failed: ${String(err)}`);
    }
  };

  const handleDelete = async () => {
    if (!selectedId) return;
    if (!window.confirm(`Delete backup ${selectedId}?`)) return;
    await api.deleteBackup(selectedId);
    setSelectedId(null);
    setStatus(`Deleted ${selectedId}.`);
    await refresh();
  };

  return (
    <div className="panel">
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: "12px" }}>
        <strong>Automatic Backups & Restore</strong>
        <div style={{ display: "flex", gap: "8px" }}>
          <button className="btn" onClick={() => void refresh()}>
            Refresh
          </button>
          <button className="btn" onClick={() => void api.openBackupFolder()}>
            Open Backup Folder
          </button>
          <button className="btn btn-primary" disabled={!selectedId} onClick={() => void handleRestore()}>
            Restore Selected
          </button>
          <button className="btn btn-danger" disabled={!selectedId} onClick={() => void handleDelete()}>
            Delete
          </button>
        </div>
      </div>

      {status && (
        <div style={{ marginBottom: "10px", color: "var(--accent-cyan)", fontSize: "12px" }}>
          {status}
        </div>
      )}

      {backups.length === 0 ? (
        <div style={{ color: "var(--text-secondary)" }}>No backups recorded yet.</div>
      ) : (
        <div style={{ display: "grid", gap: "6px" }}>
          {backups.map((b) => (
            <div
              key={b.id}
              onClick={() => setSelectedId(b.id)}
              style={{
                padding: "8px 10px",
                borderRadius: "var(--radius-sm)",
                border: `1px solid ${selectedId === b.id ? "var(--accent-cyan)" : "var(--border-subtle)"}`,
                background: selectedId === b.id ? "var(--accent-cyan-dim)" : "var(--bg-card)",
                cursor: "pointer",
                display: "flex",
                justifyContent: "space-between",
                fontFamily: "var(--font-mono)",
                fontSize: "11px",
              }}
            >
              <span>{b.id}</span>
              <span style={{ color: "var(--text-secondary)" }}>
                v{b.app_version} · schema {b.schema_version} · {new Date(b.timestamp).toLocaleString()}
              </span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
