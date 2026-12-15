import { useState } from "react";
import { api } from "../api";
import { ThemeColorPicker } from "../components/ThemeColorPicker";
import type { ApplicationSettings, KickoffWarningSettings, OverlayWidgetConfig } from "../types";

interface Props {
  settings: ApplicationSettings;
  onUpdate: (next: ApplicationSettings) => Promise<void>;
}

type WidgetKey = "status" | "preview" | "counter" | "clock";

const DEFAULT_CLOCK_WIDGET: OverlayWidgetConfig = {
  enabled: false,
  x: 0.42,
  y: 0.88,
  width: 300,
  height: 96,
  opacity: 0.9,
  font_scale: 1.0,
};

export function OverlaysView({ settings, onUpdate }: Props) {
  const [guideReport, setGuideReport] = useState<string | null>(null);

  /** Prints where the guide window really is, so a stretched layer can be diagnosed from numbers. */
  const showGuideReport = async () => {
    try {
      const lines = await api.snapGuideWindowReport();
      setGuideReport(lines ? lines.join("\n") : "The guide window is not open.");
    } catch (e) {
      setGuideReport(`Could not read the guide window: ${String(e)}`);
    }
  };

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
    key: WidgetKey,
    patch: Partial<OverlayWidgetConfig>
  ) => {
    const currentWidget = settings.overlays[key] ?? DEFAULT_CLOCK_WIDGET;
    const nextOverlays = {
      ...settings.overlays,
      [key]: { ...currentWidget, ...patch },
    };
    void api.previewOverlaySettings(nextOverlays);
    await onUpdate({
      ...settings,
      overlays: nextOverlays,
    });
  };

  const widgets: Array<{ key: WidgetKey; title: string }> = [
    { key: "status", title: "Overlay 1: Application Status" },
    { key: "preview", title: "Overlay 2: Quick Chat Preview" },
    { key: "counter", title: "Overlay 3: Game Session Counter" },
    { key: "clock", title: "Overlay 4: Match Clock" },
  ];

  const kickoff: KickoffWarningSettings = {
    enabled: settings.kickoff_warning?.enabled ?? true,
    warn_secs: settings.kickoff_warning?.warn_secs ?? 30,
    urgent_secs: settings.kickoff_warning?.urgent_secs ?? 10,
    vignette_enabled: settings.kickoff_warning?.vignette_enabled ?? true,
    vignette_duration_ms: settings.kickoff_warning?.vignette_duration_ms ?? 3500,
    vignette_beat_hz: settings.kickoff_warning?.vignette_beat_hz ?? 1.0,
    vignette_intensity: settings.kickoff_warning?.vignette_intensity ?? 1.0,
    vignette_thickness: settings.kickoff_warning?.vignette_thickness ?? 1.0,
    vignette_start_color: settings.kickoff_warning?.vignette_start_color ?? "#facc15",
    vignette_mid_color: settings.kickoff_warning?.vignette_mid_color ?? "#f97316",
    vignette_end_color: settings.kickoff_warning?.vignette_end_color ?? "#ef4444",
    vignette_play_chime: settings.kickoff_warning?.vignette_play_chime ?? true,
  };

  const updateKickoff = (patch: Partial<KickoffWarningSettings>) =>
    void onUpdate({
      ...settings,
      kickoff_warning: { ...kickoff, ...patch },
    });

  const vignetteSwatches = [
    { name: "Yellow", hex: "#facc15" },
    { name: "Orange", hex: "#f97316" },
    { name: "Red", hex: "#ef4444" },
    { name: "Cyan", hex: "#22d3ee" },
    { name: "Magenta", hex: "#ec4899" },
  ];

  return (
    <div>
      <section className="panel" style={{ display: "flex", flexWrap: "wrap", justifyContent: "space-between", alignItems: "center", gap: "12px" }}>
        <div>
          <strong>Overlay Layout Mode</strong>
          <div style={{ color: "var(--text-secondary)", fontSize: "12px" }}>
            Locked overlays are click-through during matches. Unlock to drag; they snap to screen
            edges, the screen centre, the thirds, the quarters, the golden-ratio lines and the other
            overlays' edges and centres.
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
            <label style={{ display: "inline-flex", alignItems: "center", gap: "6px", fontSize: "12px" }}>
              <input
                type="checkbox"
                checked={settings.overlays.show_snap_guides ?? true}
                onChange={(e) =>
                  void onUpdate({
                    ...settings,
                    overlays: { ...settings.overlays, show_snap_guides: e.target.checked },
                  })
                }
              />
              Show snap guides while unlocked
            </label>
          </div>
          <div style={{ color: "var(--text-muted)", fontSize: "11px", marginTop: "6px" }}>
            Overlays snap within 16 px of the screen centre, thirds, quarters, golden-ratio lines and
            each other's edges. While unlocked, a full-screen layer draws those lines where they
            really are, and each overlay shows its position; guides never show during play.
          </div>
          {!settings.overlays.locked && (
            <div style={{ marginTop: "6px", display: "flex", gap: "8px", alignItems: "center" }}>
              <button className="btn" onClick={() => void showGuideReport()}>
                Guide Window Report
              </button>
              <span style={{ color: "var(--text-muted)", fontSize: "11px" }}>
                Window rect vs. screen rect, in physical pixels.
              </span>
            </div>
          )}
          {guideReport && (
            <pre
              style={{
                marginTop: "8px",
                padding: "8px",
                background: "var(--bg-card)",
                border: "1px solid var(--border-subtle)",
                borderRadius: "var(--radius-md)",
                fontSize: "11px",
                lineHeight: 1.5,
                fontFamily: "var(--font-mono)",
                whiteSpace: "pre-wrap",
                color: "var(--text-secondary)",
              }}
            >
              {guideReport}
            </pre>
          )}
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
        const w = settings.overlays[key] ?? DEFAULT_CLOCK_WIDGET;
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
            {key === "status" && (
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
                    <input
                      type="checkbox"
                      checked={kickoff.enabled}
                      onChange={(e) => updateKickoff({ enabled: e.target.checked })}
                    />
                    Kickoff warning
                  </label>
                  <label style={{ display: "inline-flex", alignItems: "center", gap: "6px" }}>
                    Warn at (s)
                    <input
                      className="input"
                      type="number"
                      min={2}
                      max={300}
                      style={{ width: "68px" }}
                      value={kickoff.warn_secs}
                      onChange={(e) =>
                        updateKickoff({ warn_secs: Number(e.target.value) || 30 })
                      }
                    />
                  </label>
                  <label style={{ display: "inline-flex", alignItems: "center", gap: "6px" }}>
                    Urgent at (s)
                    <input
                      className="input"
                      type="number"
                      min={1}
                      max={299}
                      style={{ width: "68px" }}
                      value={kickoff.urgent_secs}
                      onChange={(e) =>
                        updateKickoff({ urgent_secs: Number(e.target.value) || 10 })
                      }
                    />
                  </label>
                  <button
                    className="btn btn-primary"
                    style={{ marginLeft: "auto" }}
                    onClick={() => void api.testKickoffVignette()}
                  >
                    Test Kickoff Vignette
                  </button>
                </div>

                <div style={{ display: "flex", flexWrap: "wrap", gap: "14px", alignItems: "center" }}>
                  <label style={{ display: "inline-flex", alignItems: "center", gap: "6px" }}>
                    <input
                      type="checkbox"
                      checked={kickoff.vignette_enabled ?? true}
                      onChange={(e) => updateKickoff({ vignette_enabled: e.target.checked })}
                    />
                    Monitor-border vignette when tabbed out
                  </label>
                  <label style={{ display: "inline-flex", alignItems: "center", gap: "6px" }}>
                    <input
                      type="checkbox"
                      checked={kickoff.vignette_play_chime ?? true}
                      onChange={(e) => updateKickoff({ vignette_play_chime: e.target.checked })}
                    />
                    Play chime on tabbed-out kickoff
                  </label>
                  <button
                    className="btn"
                    style={{ marginLeft: "auto" }}
                    onClick={() =>
                      updateKickoff({
                        vignette_duration_ms: 3500,
                        vignette_beat_hz: 1.0,
                        vignette_intensity: 1.0,
                        vignette_thickness: 1.0,
                        vignette_start_color: "#facc15",
                        vignette_mid_color: "#f97316",
                        vignette_end_color: "#ef4444",
                      })
                    }
                  >
                    Reset Vignette Defaults
                  </button>
                </div>

                <div style={{ display: "grid", gridTemplateColumns: "repeat(4, 1fr)", gap: "10px" }}>
                  <label style={{ display: "grid", gap: "4px" }}>
                    Duration ({((kickoff.vignette_duration_ms ?? 3500) / 1000).toFixed(1)}s)
                    <input
                      type="range"
                      min={1500}
                      max={10000}
                      step={250}
                      value={kickoff.vignette_duration_ms ?? 3500}
                      onChange={(e) =>
                        updateKickoff({ vignette_duration_ms: Number(e.target.value) })
                      }
                    />
                  </label>
                  <label style={{ display: "grid", gap: "4px" }}>
                    Beat Speed ({(kickoff.vignette_beat_hz ?? 1.0).toFixed(1)} Hz)
                    <input
                      type="range"
                      min={0.5}
                      max={4.0}
                      step={0.25}
                      value={kickoff.vignette_beat_hz ?? 1.0}
                      onChange={(e) =>
                        updateKickoff({ vignette_beat_hz: Number(e.target.value) })
                      }
                    />
                  </label>
                  <label style={{ display: "grid", gap: "4px" }}>
                    Intensity ({Math.round((kickoff.vignette_intensity ?? 1.0) * 100)}%)
                    <input
                      type="range"
                      min={0.25}
                      max={2.0}
                      step={0.05}
                      value={kickoff.vignette_intensity ?? 1.0}
                      onChange={(e) =>
                        updateKickoff({ vignette_intensity: Number(e.target.value) })
                      }
                    />
                  </label>
                  <label style={{ display: "grid", gap: "4px" }}>
                    Border &amp; Glow ({Math.round((kickoff.vignette_thickness ?? 1.0) * 100)}%)
                    <input
                      type="range"
                      min={0.5}
                      max={2.5}
                      step={0.1}
                      value={kickoff.vignette_thickness ?? 1.0}
                      onChange={(e) =>
                        updateKickoff({ vignette_thickness: Number(e.target.value) })
                      }
                    />
                  </label>
                </div>

                <div style={{ display: "grid", gridTemplateColumns: "repeat(3, 1fr)", gap: "10px" }}>
                  <ThemeColorPicker
                    label="Start Color"
                    value={kickoff.vignette_start_color ?? "#facc15"}
                    fallback="#facc15"
                    swatches={vignetteSwatches}
                    onChange={(hex) => updateKickoff({ vignette_start_color: hex })}
                    onReset={() => updateKickoff({ vignette_start_color: "#facc15" })}
                  />
                  <ThemeColorPicker
                    label="Mid Color"
                    value={kickoff.vignette_mid_color ?? "#f97316"}
                    fallback="#f97316"
                    swatches={vignetteSwatches}
                    onChange={(hex) => updateKickoff({ vignette_mid_color: hex })}
                    onReset={() => updateKickoff({ vignette_mid_color: "#f97316" })}
                  />
                  <ThemeColorPicker
                    label="Urgent End Color"
                    value={kickoff.vignette_end_color ?? "#ef4444"}
                    fallback="#ef4444"
                    swatches={vignetteSwatches}
                    onChange={(hex) => updateKickoff({ vignette_end_color: hex })}
                    onReset={() => updateKickoff({ vignette_end_color: "#ef4444" })}
                  />
                </div>
              </div>
            )}
          </section>
        );
      })}
    </div>
  );
}
