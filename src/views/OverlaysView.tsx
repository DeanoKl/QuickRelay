import { api } from "../api";
import type { ApplicationSettings, OverlayWidgetConfig } from "../types";

interface Props {
  settings: ApplicationSettings;
  onUpdate: (next: ApplicationSettings) => Promise<void>;
}

export function OverlaysView({ settings, onUpdate }: Props) {
  const toggleLock = async () => {
    const nextLocked = !settings.overlays.locked;
    await api.setOverlaysLocked(nextLocked);
    const fresh = await api.getSettings();
    await onUpdate({
      ...fresh,
      overlays: { ...fresh.overlays, locked: nextLocked },
    });
  };

  const resetPositions = async () => {
    const fresh = await api.resetOverlayPositions();
    await onUpdate({ ...settings, overlays: fresh });
  };

  const updateWidget = async (
    key: "status" | "preview" | "counter",
    patch: Partial<OverlayWidgetConfig>
  ) => {
    const nextOverlays = {
      ...settings.overlays,
      [key]: { ...settings.overlays[key], ...patch },
    };
    void api.previewOverlaySettings(nextOverlays);
    await onUpdate({
      ...settings,
      overlays: nextOverlays,
    });
  };

  const widgets: Array<{ key: "status" | "preview" | "counter"; title: string }> = [
    { key: "status", title: "Overlay 1: Application Status" },
    { key: "preview", title: "Overlay 2: Quick Chat Preview" },
    { key: "counter", title: "Overlay 3: Game Session Counter" },
  ];

  return (
    <div>
      <section className="panel" style={{ display: "flex", flexWrap: "wrap", justifyContent: "space-between", alignItems: "center", gap: "12px" }}>
        <div>
          <strong>Overlay Layout Mode</strong>
          <div style={{ color: "var(--text-secondary)", fontSize: "12px" }}>
            Locked overlays are click-through during matches. Unlock to drag and snap to edges or other overlays.
          </div>
          <div style={{ display: "flex", flexWrap: "wrap", gap: "14px", marginTop: "8px" }}>
            <label style={{ display: "inline-flex", alignItems: "center", gap: "6px", fontSize: "12px" }}>
              <input
                type="checkbox"
                checked={settings.overlays.hide_when_paused ?? true}
                onChange={(e) =>
                  void onUpdate({
                    ...settings,
                    overlays: { ...settings.overlays, hide_when_paused: e.target.checked },
                  })
                }
              />
              Hide overlays when app is paused
            </label>
            <label style={{ display: "inline-flex", alignItems: "center", gap: "6px", fontSize: "12px" }}>
              <input
                type="checkbox"
                checked={Boolean(settings.overlays.only_show_in_game)}
                onChange={(e) =>
                  void onUpdate({
                    ...settings,
                    overlays: { ...settings.overlays, only_show_in_game: e.target.checked },
                  })
                }
              />
              Only show overlays while in-game
            </label>
          </div>
        </div>
        <div style={{ display: "flex", gap: "8px" }}>
          <button
            className={`btn ${settings.overlays.locked ? "btn-primary" : ""}`}
            onClick={() => void toggleLock()}
          >
            {settings.overlays.locked ? "Unlock Overlays" : "Lock Overlays"}
          </button>
          <button className="btn" onClick={() => void resetPositions()}>
            Reset Positions
          </button>
        </div>
      </section>

      {widgets.map(({ key, title }) => {
        const w = settings.overlays[key];
        return (
          <section key={key} className="panel">
            <div style={{ display: "flex", justifyContent: "space-between", marginBottom: "10px" }}>
              <strong>{title}</strong>
              <label style={{ display: "flex", alignItems: "center", gap: "6px" }}>
                <input
                  type="checkbox"
                  checked={w.enabled}
                  onChange={(e) => void updateWidget(key, { enabled: e.target.checked })}
                />
                Enabled
              </label>
            </div>
            <div style={{ display: "grid", gridTemplateColumns: "repeat(4, 1fr)", gap: "10px" }}>
              <label style={{ display: "grid", gap: "4px" }}>
                Opacity ({Math.round(w.opacity * 100)}%)
                <input
                  type="range"
                  min={0.2}
                  max={1}
                  step={0.05}
                  value={w.opacity}
                  onChange={(e) => void updateWidget(key, { opacity: Number(e.target.value) })}
                />
              </label>
              <label style={{ display: "grid", gap: "4px" }}>
                X ({Math.round(w.x * 100)}%)
                <input
                  type="range"
                  min={0}
                  max={0.9}
                  step={0.01}
                  value={w.x}
                  onChange={(e) => void updateWidget(key, { x: Number(e.target.value) })}
                />
              </label>
              <label style={{ display: "grid", gap: "4px" }}>
                Y ({Math.round(w.y * 100)}%)
                <input
                  type="range"
                  min={0}
                  max={0.9}
                  step={0.01}
                  value={w.y}
                  onChange={(e) => void updateWidget(key, { y: Number(e.target.value) })}
                />
              </label>
              <label style={{ display: "grid", gap: "4px" }}>
                Width (px)
                <input
                  className="input"
                  type="number"
                  min={160}
                  max={600}
                  value={w.width}
                  onChange={(e) => void updateWidget(key, { width: Number(e.target.value) || 240 })}
                />
              </label>
            </div>
          </section>
        );
      })}
    </div>
  );
}
