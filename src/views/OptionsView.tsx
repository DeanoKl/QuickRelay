import { useEffect, useState } from "react";
import { api } from "../api";
import { playChime } from "../audio/chimes";
import { ThemeColorPicker } from "../components/ThemeColorPicker";
import type {
  AppearanceSettings,
  ApplicationSettings,
  ChimeKind,
  ScoreboardState,
  SoundSettings,
} from "../types";

import { ACCENT_SWATCHES, THEME_PRESETS } from "../utils/themeApply";

interface Props {
  settings: ApplicationSettings;
  onUpdate: (next: ApplicationSettings) => Promise<void>;
}

const CHIME_ROWS: Array<{ key: keyof Omit<SoundSettings, "master_volume">; label: string; kind: ChimeKind }> = [
  { key: "secondary_menu", label: "Secondary Menu Activation", kind: "SecondaryMenu" },
  { key: "app_enabled", label: "Application Enabled", kind: "AppEnabled" },
  { key: "app_disabled", label: "Application Disabled", kind: "AppDisabled" },
  { key: "public_channel", label: "Public Chat Mode", kind: "ChannelPublic" },
  { key: "team_channel", label: "Team Chat Mode", kind: "ChannelTeam" },
  { key: "party_channel", label: "Party Chat Mode", kind: "ChannelParty" },
  { key: "preset_switch", label: "Preset Switching", kind: "PresetSwitch" },
];

const formatClock = (secs: number) => `${Math.floor(secs / 60)}:${String(secs % 60).padStart(2, "0")}`;

/** Reads the in-game scoreboard from screen pixels so {score} / {time} fill themselves in. */
function ScoreboardPanel({ settings, onUpdate }: Props) {
  const [live, setLive] = useState<ScoreboardState | null>(null);
  const [probe, setProbe] = useState<string | null>(null);
  const [picking, setPicking] = useState(false);
  const region = settings.scoreboard;
  const hasRegion = region.width > 0 && region.height > 0;

  useEffect(() => {
    if (!region.enabled) return;
    let alive = true;
    const poll = async () => {
      try {
        const next = await api.scoreboardStatus();
        if (alive) setLive(next);
      } catch {
        /* the reader reports failures through `last_error` */
      }
    };
    void poll();
    const timer = window.setInterval(poll, 1000);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, [region.enabled]);

  const selectRegion = async () => {
    setPicking(true);
    setProbe(null);
    try {
      // The selector closes the options window's focus, so save the region it reports back.
      const next = await api.pickScoreboardRegion();
      await onUpdate({ ...settings, scoreboard: next });
      setProbe(null);
    } catch (e) {
      setProbe(String(e).includes("cancelled") ? null : String(e));
    } finally {
      setPicking(false);
    }
  };

  const readOnce = async () => {
    try {
      const reading = await api.testScoreboard();
      if (!reading.detected) {
        setProbe("Nothing readable in that region — select it again, slightly wider.");
      } else {
        const clock = reading.clock_secs === null ? "--:--" : formatClock(reading.clock_secs);
        setProbe(`Read ${reading.score ?? "?"} : ${reading.opponent_score ?? "?"} with ${clock} left.`);
      }
    } catch (e) {
      setProbe(String(e));
    }
  };

  return (
    <section className="panel">
      <h3 style={{ marginTop: 0 }}>Scoreboard reading</h3>
      <p style={{ color: "var(--text-secondary)", fontSize: "11px", margin: "0 0 12px" }}>
        QuickRelay can look at the scoreboard on screen and read the score and match clock, so
        <code>{"{score}"}</code>, <code>{"{clock}"}</code>, <code>{"{time}"}</code>,{" "}
        <code>{"{opponent_score}"}</code>, <code>{"{score_diff}"}</code>, and{" "}
        <code>{"{result}"}</code> fill themselves
        in. It only ever reads those pixels — never the game itself.
      </p>

      <label style={{ display: "flex", alignItems: "center", gap: "6px" }}>
        <input
          type="checkbox"
          checked={region.enabled}
          disabled={!hasRegion}
          onChange={(e) => {
            const enabled = e.target.checked;
            void onUpdate({ ...settings, scoreboard: { ...region, enabled } });
          }}
        />
        Read the scoreboard while I play
      </label>

      <div style={{ display: "flex", alignItems: "center", gap: "12px", marginTop: "12px" }}>
        <button className="btn" onClick={() => void selectRegion()} disabled={picking}>
          {picking ? "Close this window to select…" : hasRegion ? "Select region again" : "Select region"}
        </button>
        <span style={{ fontSize: "11px", color: "var(--text-secondary)" }}>
          {picking
            ? "QuickRelay is hidden behind the selector. Drag a box, then come back here."
            : hasRegion
              ? `Reading ${region.width} × ${region.height} at ${region.x}, ${region.y}`
              : "No region selected yet"}
        </span>
      </div>

      {hasRegion && (
        <div style={{ display: "flex", gap: "8px", alignItems: "center", marginTop: "10px" }}>
          <button className="btn" onClick={() => void readOnce()}>
            Test this region
          </button>
          <button
            className="btn"
            onClick={() => {
              const path = window.prompt("Save the preview to:", "scoreboard-preview.png");
              if (!path) return;
              void api
                .saveScoreboardPreview(path)
                .then(() => setProbe(`Preview written to ${path}`))
                .catch((e) => setProbe(String(e)));
            }}
          >
            Save what it sees as PNG
          </button>
        </div>
      )}

      {probe && <p style={{ fontSize: "12px", margin: "10px 0 0" }}>{probe}</p>}
      {live?.last_error && (
        <p style={{ color: "var(--danger, #e57373)", fontSize: "12px", margin: "6px 0 0" }}>
          {live.last_error}
        </p>
      )}
      {live?.reading?.detected && (
        <p style={{ fontSize: "12px", margin: "6px 0 0", color: "var(--text-secondary)" }}>
          Live:{" "}
          <strong style={{ color: live.reading.score_color ?? "var(--accent-cyan)" }}>
            {live.reading.score}
          </strong>{" "}
          :{" "}
          <strong style={{ color: live.reading.opponent_score_color ?? "var(--accent-amber)" }}>
            {live.reading.opponent_score}
          </strong>
          {live.reading.clock_secs !== null && ` with ${formatClock(live.reading.clock_secs)} left`}
        </p>
      )}
    </section>
  );
}

export function OptionsView({ settings, onUpdate }: Props) {
  const updateSound = async (
    key: keyof Omit<SoundSettings, "master_volume">,
    patch: { enabled?: boolean; volume?: number; custom_path?: string }
  ) => {
    const nextSounds: SoundSettings = {
      ...settings.sounds,
      [key]: { ...settings.sounds[key], ...patch },
    };
    await onUpdate({ ...settings, sounds: nextSounds });
  };

  return (
    <div>
      <section className="panel">
        <strong style={{ display: "block", marginBottom: "10px" }}>Button & Menu Timing</strong>
        <div style={{ display: "grid", gridTemplateColumns: "repeat(4, 1fr)", gap: "10px" }}>
          <label style={{ display: "grid", gap: "4px" }}>
            Menu Timeout (ms)
            <input
              className="input"
              type="number"
              min={200}
              max={5000}
              value={settings.first_press_timeout_ms}
              onChange={(e) =>
                void onUpdate({
                  ...settings,
                  first_press_timeout_ms: Number(e.target.value) || 1500,
                })
              }
            />
          </label>
          <label style={{ display: "grid", gap: "4px" }}>
            Button Debounce (ms)
            <input
              className="input"
              type="number"
              min={0}
              max={200}
              value={settings.debounce_ms}
              onChange={(e) =>
                void onUpdate({ ...settings, debounce_ms: Number(e.target.value) || 0 })
              }
            />
          </label>
          <label style={{ display: "grid", gap: "4px" }}>
            Double/Triple Tap Speed (ms)
            <input
              className="input"
              type="number"
              min={100}
              max={800}
              value={settings.multi_press_window_ms}
              onChange={(e) =>
                void onUpdate({
                  ...settings,
                  multi_press_window_ms: Number(e.target.value) || 280,
                })
              }
            />
          </label>
          <label style={{ display: "grid", gap: "4px" }}>
            Hold Duration (ms)
            <input
              className="input"
              type="number"
              min={150}
              max={1500}
              value={settings.hold_threshold_ms}
              onChange={(e) =>
                void onUpdate({
                  ...settings,
                  hold_threshold_ms: Number(e.target.value) || 350,
                })
              }
            />
          </label>
        </div>
      </section>

      <section className="panel">
        <strong style={{ display: "block", marginBottom: "10px" }}>Appearance & Theme Studio</strong>

        <div style={{ marginBottom: "12px" }}>
          <div style={{ fontSize: "12px", color: "var(--text-secondary)", marginBottom: "6px" }}>
            Theme Preset
          </div>
          <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(150px, 1fr))", gap: "8px" }}>
            {THEME_PRESETS.map((tp) => {
              const active = settings.appearance?.preset === tp.id;
              return (
                <button
                  key={tp.id}
                  type="button"
                  onClick={() => {
                    const nextAppearance: AppearanceSettings = {
                      ...(settings.appearance ?? {
                        preset: "tactical-dark",
                        accent_color: "#22d3ee",
                        corner_style: "balanced",
                        font_size: 13,
                      }),
                      preset: tp.id,
                      accent_color: tp.defaultAccent,
                    };
                    void onUpdate({
                      ...settings,
                      theme:
                        tp.id === "clean-light" || tp.id === "arctic-frost"
                          ? "Light"
                          : "Dark",
                      appearance: nextAppearance,
                    });
                  }}
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: "8px",
                    padding: "8px 10px",
                    borderRadius: "var(--radius-sm)",
                    border: `1px solid ${active ? "var(--accent-cyan)" : "var(--border-subtle)"}`,
                    background: active ? "var(--accent-cyan-dim)" : "var(--bg-card)",
                    color: "var(--text-primary)",
                    cursor: "pointer",
                    fontSize: "12px",
                    fontFamily: "inherit",
                  }}
                >
                  <span
                    style={{
                      width: "16px",
                      height: "16px",
                      borderRadius: "3px",
                      background: tp.bg,
                      border: `2px solid ${tp.defaultAccent}`,
                      flexShrink: 0,
                    }}
                  />
                  <span>{tp.label}</span>
                </button>
              );
            })}
          </div>
        </div>

        <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(210px, 1fr))", gap: "10px", marginBottom: "12px", alignItems: "center" }}>
          <ThemeColorPicker
            label="Accent"
            value={settings.appearance?.accent_color ?? "#22d3ee"}
            fallback="#22d3ee"
            swatches={ACCENT_SWATCHES}
            onChange={(hex) =>
              void onUpdate({
                ...settings,
                appearance: { ...settings.appearance, accent_color: hex },
              })
            }
          />

          <ThemeColorPicker
            label="Canvas BG"
            value={settings.appearance?.custom_bg_color ?? ""}
            fallback="#0e1116"
            swatches={[
              { name: "Slate", hex: "#0e1116" },
              { name: "Obsidian", hex: "#07080d" },
              { name: "Pitch", hex: "#0b1220" },
              { name: "Graphite", hex: "#141210" },
              { name: "Light", hex: "#f6f8fa" },
            ]}
            onChange={(hex) =>
              void onUpdate({
                ...settings,
                appearance: { ...settings.appearance, custom_bg_color: hex },
              })
            }
            onReset={() =>
              void onUpdate({
                ...settings,
                appearance: { ...settings.appearance, custom_bg_color: "" },
              })
            }
          />

          <ThemeColorPicker
            label="Panel"
            value={settings.appearance?.custom_panel_color ?? ""}
            fallback="#161b22"
            swatches={[
              { name: "Slate Panel", hex: "#161b22" },
              { name: "Deep Navy", hex: "#111b2e" },
              { name: "Charcoal", hex: "#1d1a17" },
              { name: "Crimson", hex: "#1b1116" },
              { name: "White", hex: "#ffffff" },
            ]}
            onChange={(hex) =>
              void onUpdate({
                ...settings,
                appearance: { ...settings.appearance, custom_panel_color: hex },
              })
            }
            onReset={() =>
              void onUpdate({
                ...settings,
                appearance: { ...settings.appearance, custom_panel_color: "" },
              })
            }
          />

          <ThemeColorPicker
            label="Text"
            value={settings.appearance?.custom_text_color ?? ""}
            fallback="#f0f4f8"
            swatches={[
              { name: "Ice White", hex: "#f0f4f8" },
              { name: "Warm Cream", hex: "#faf6f0" },
              { name: "Cyan Tint", hex: "#cffafe" },
              { name: "Ink Dark", hex: "#111827" },
            ]}
            onChange={(hex) =>
              void onUpdate({
                ...settings,
                appearance: { ...settings.appearance, custom_text_color: hex },
              })
            }
            onReset={() =>
              void onUpdate({
                ...settings,
                appearance: { ...settings.appearance, custom_text_color: "" },
              })
            }
          />
        </div>

        <div style={{ display: "flex", flexWrap: "wrap", gap: "18px", alignItems: "center", marginBottom: "12px" }}>
          <label style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            Corners
            <select
              className="select"
              value={settings.appearance?.corner_style ?? "balanced"}
              onChange={(e) =>
                void onUpdate({
                  ...settings,
                  appearance: { ...settings.appearance, corner_style: e.target.value },
                })
              }
            >
              <option value="sharp">Sharp</option>
              <option value="balanced">Balanced</option>
              <option value="rounded">Rounded</option>
            </select>
          </label>

          <label style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            Surface
            <select
              className="select"
              value={settings.appearance?.surface_style ?? "elevated"}
              onChange={(e) =>
                void onUpdate({
                  ...settings,
                  appearance: { ...settings.appearance, surface_style: e.target.value },
                })
              }
            >
              <option value="flat">Flat</option>
              <option value="elevated">Elevated</option>
              <option value="glass">Glass</option>
            </select>
          </label>

          <label style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            Text Size
            <select
              className="select"
              value={settings.appearance?.font_size ?? 13}
              onChange={(e) =>
                void onUpdate({
                  ...settings,
                  appearance: { ...settings.appearance, font_size: Number(e.target.value) },
                })
              }
            >
              <option value={12}>Compact (12px)</option>
              <option value={13}>Standard (13px)</option>
              <option value={15}>Large (15px)</option>
            </select>
          </label>
        </div>

        <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(175px, 1fr))", gap: "10px", marginBottom: "12px", alignItems: "center", paddingTop: "8px", borderTop: "1px solid var(--border-subtle)" }}>
          <div style={{ display: "flex", gap: "6px", alignItems: "center" }}>
            <label className="btn">
              Background Image / MP4
              <input
                type="file"
                accept="image/*,video/mp4,video/webm"
                style={{ display: "none" }}
                onChange={async (e) => {
                  const file = e.target.files?.[0];
                  if (!file) return;
                  const isVideo =
                    file.type.startsWith("video/") || /\.(mp4|webm)$/i.test(file.name);
                  const buf = await file.arrayBuffer();
                  const savedPath = await api.saveBackgroundMedia(
                    file.name,
                    new Uint8Array(buf)
                  );
                  await onUpdate({
                    ...settings,
                    appearance: {
                      ...settings.appearance,
                      bg_image_url: "",
                      bg_media_path: savedPath,
                      bg_media_type: isVideo ? "video" : "image",
                      panel_opacity:
                        (settings.appearance?.panel_opacity ?? 1) >= 0.99
                          ? 0.86
                          : settings.appearance?.panel_opacity,
                    },
                  });
                  e.target.value = "";
                }}
              />
            </label>
            {(settings.appearance?.bg_media_path || settings.appearance?.bg_image_url) && (
              <button
                type="button"
                className="btn btn-danger"
                onClick={() =>
                  void onUpdate({
                    ...settings,
                    appearance: {
                      ...settings.appearance,
                      bg_image_url: "",
                      bg_media_path: "",
                      bg_media_type: "",
                      panel_opacity: 1.0,
                    },
                  })
                }
              >
                Clear
              </button>
            )}
          </div>

          <label style={{ display: "grid", gap: "2px", fontSize: "12px" }}>
            Background Opacity ({Math.round((settings.appearance?.bg_image_opacity ?? 0.25) * 100)}%)
            <input
              type="range"
              min={0.05}
              max={0.95}
              step={0.05}
              value={settings.appearance?.bg_image_opacity ?? 0.25}
              onChange={(e) =>
                void onUpdate({
                  ...settings,
                  appearance: { ...settings.appearance, bg_image_opacity: Number(e.target.value) },
                })
              }
            />
          </label>

          <label style={{ display: "grid", gap: "2px", fontSize: "12px" }}>
            Background Blur ({settings.appearance?.bg_image_blur ?? 0}px)
            <input
              type="range"
              min={0}
              max={16}
              step={1}
              value={settings.appearance?.bg_image_blur ?? 0}
              onChange={(e) =>
                void onUpdate({
                  ...settings,
                  appearance: { ...settings.appearance, bg_image_blur: Number(e.target.value) },
                })
              }
            />
          </label>

          <label style={{ display: "grid", gap: "2px", fontSize: "12px" }}>
            Panel Opacity ({Math.round((settings.appearance?.panel_opacity ?? 1) * 100)}%)
            <input
              type="range"
              min={0.5}
              max={1}
              step={0.02}
              value={settings.appearance?.panel_opacity ?? 1}
              onChange={(e) =>
                void onUpdate({
                  ...settings,
                  appearance: { ...settings.appearance, panel_opacity: Number(e.target.value) },
                })
              }
            />
          </label>
        </div>

        <div style={{ display: "flex", flexWrap: "wrap", gap: "18px", alignItems: "center" }}>
          <label style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            <input
              type="checkbox"
              checked={settings.launch_on_startup}
              onChange={(e) =>
                void onUpdate({ ...settings, launch_on_startup: e.target.checked })
              }
            />
            Start with Windows
          </label>
          <label style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            <input
              type="checkbox"
              checked={settings.launch_minimized}
              onChange={(e) =>
                void onUpdate({ ...settings, launch_minimized: e.target.checked })
              }
            />
            Launch minimized to tray
          </label>
          <label style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            <input
              type="checkbox"
              checked={settings.loopback_meter.enabled}
              onChange={(e) => {
                const enabled = e.target.checked;
                void api.setLoopbackMeter(enabled, settings.loopback_meter.threshold);
                void onUpdate({
                  ...settings,
                  loopback_meter: { ...settings.loopback_meter, enabled },
                });
              }}
            />
            Show an "ON AIR" warning when sound is going out
          </label>
        </div>
        <p style={{ color: "var(--text-secondary)", fontSize: "11px", margin: "8px 0 0" }}>
          For push-to-talk players: if the default output device is also your microphone input,
          teammates can hear your game sound. The overlay then pulses ON AIR while anything is audible.
        </p>
        <label style={{ display: "grid", gap: "4px", maxWidth: "320px", marginTop: "14px" }}>
          Panic key (hide window, pause, hide overlays)
          <input
            className="input"
            placeholder="None — try F12"
            maxLength={24}
            value={settings.panic_key}
            onChange={(e) => void onUpdate({ ...settings, panic_key: e.target.value.trim() })}
          />
          <span style={{ fontSize: "11px", color: "var(--text-secondary)" }}>
            A single key such as <code>F12</code> or <code>Pause</code>. While QuickRelay holds it, the
            key is kept away from the game. Leave empty to turn this off.
          </span>
        </label>
      </section>

      <ScoreboardPanel settings={settings} onUpdate={onUpdate} />

      <section className="panel">
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: "12px" }}>
          <strong>Sound Effects</strong>
          <label style={{ display: "flex", alignItems: "center", gap: "8px" }}>
            Master Volume ({Math.round(settings.sounds.master_volume * 100)}%)
            <input
              type="range"
              min={0}
              max={1}
              step={0.05}
              value={settings.sounds.master_volume}
              onChange={(e) =>
                void onUpdate({
                  ...settings,
                  sounds: { ...settings.sounds, master_volume: Number(e.target.value) },
                })
              }
            />
          </label>
        </div>

        <div style={{ display: "grid", gap: "10px" }}>
          {CHIME_ROWS.map(({ key, label, kind }) => {
            const cfg = settings.sounds[key];
            const customName = cfg.custom_path
              ? cfg.custom_path.split(/[/\\]/).pop()
              : null;
            return (
              <div
                key={key}
                style={{
                  display: "grid",
                  gridTemplateColumns: "185px auto 1fr auto auto auto",
                  gap: "10px",
                  alignItems: "center",
                }}
              >
                <span title={customName ? `Custom: ${customName}` : "Built-in chime"}>
                  {label}
                  {customName && (
                    <span style={{ display: "block", fontSize: "10px", color: "var(--accent-cyan)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                      {customName}
                    </span>
                  )}
                </span>
                <input
                  type="checkbox"
                  checked={cfg.enabled}
                  onChange={(e) => void updateSound(key, { enabled: e.target.checked })}
                />
                <input
                  type="range"
                  min={0}
                  max={1}
                  step={0.05}
                  value={cfg.volume}
                  onChange={(e) => void updateSound(key, { volume: Number(e.target.value) })}
                />
                <label className="btn" style={{ padding: "5px 9px" }}>
                  Custom
                  <input
                    type="file"
                    accept="audio/*,.mp3,.wav,.ogg"
                    style={{ display: "none" }}
                    onChange={async (e) => {
                      const file = e.target.files?.[0];
                      if (!file) return;
                      const buf = await file.arrayBuffer();
                      const savedPath = await api.saveSoundEffect(
                        file.name,
                        new Uint8Array(buf)
                      );
                      await updateSound(key, { custom_path: savedPath, enabled: true });
                      e.target.value = "";
                    }}
                  />
                </label>
                {cfg.custom_path ? (
                  <button
                    type="button"
                    className="btn"
                    style={{ padding: "5px 9px" }}
                    onClick={() => void updateSound(key, { custom_path: "" })}
                  >
                    Reset
                  </button>
                ) : (
                  <span />
                )}
                <button
                  className="btn"
                  onClick={() => playChime(kind, settings.sounds, true)}
                >
                  Test
                </button>
              </div>
            );
          })}
        </div>
      </section>
    </div>
  );
}

