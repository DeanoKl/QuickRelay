import { useCallback, useEffect, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import { playChime, primeChimeAudio } from "./audio/chimes";
import type { ApplicationSettings, ChimeKind, OverlaySettings, StatusChangedPayload } from "./types";
import { applyAppearance } from "./utils/themeApply";
import { QuickRelayLogo } from "./components/QuickRelayLogo";
import { EditChatsView } from "./views/EditChatsView";
import { ControlsView } from "./views/ControlsView";
import { SessionCounterView } from "./views/SessionCounterView";
import { OverlaysView } from "./views/OverlaysView";
import { OptionsView } from "./views/OptionsView";
import { BackupsView } from "./views/BackupsView";
import { WizardView } from "./views/WizardView";
import { LogsView } from "./views/LogsView";

/** How long the window may sit untouched before the wallpaper video is suspended. */
const IDLE_SUSPEND_MS = 60_000;

type TabId =
  | "chats"
  | "controls"
  | "counter"
  | "overlays"
  | "options"
  | "backups"
  | "wizard"
  | "logs";

const NAV_ITEMS: Array<{ id: TabId; label: string; icon: string }> = [
  { id: "chats", label: "Quick Chats", icon: "M4 5h16v10H9l-5 4V5z" },
  { id: "controls", label: "Buttons & Keys", icon: "M6 9h12a3 3 0 0 1 3 3v1a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3v-1a3 3 0 0 1 3-3zM8 11v3M6.5 12.5h3M16 12h.01M18 13.5h.01" },
  { id: "counter", label: "Score Tracker", icon: "M5 20V10M12 20V4M19 20v-7" },
  { id: "overlays", label: "In-Game Overlays", icon: "M3 5h18v12H3zM8 21h8M12 17v4" },
  { id: "options", label: "Look & Feel", icon: "M12 3a9 9 0 1 0 0 18c1 0 1.5-.8 1.5-1.5 0-.9-.7-1.2-.7-2 0-.8.7-1.5 1.5-1.5H17a4 4 0 0 0 4-4c0-5-4-9-9-9zM7.5 11h.01M10 7.5h.01M14.5 7.5h.01" },
  { id: "backups", label: "Backups", icon: "M4 7h16v13H4zM4 7l2-3h12l2 3M10 12h4" },
  { id: "wizard", label: "Setup Guide", icon: "M12 3l2.5 5 5.5.8-4 3.9.9 5.5L12 15.6 7.1 18.2l.9-5.5-4-3.9 5.5-.8z" },
  { id: "logs", label: "Activity Log", icon: "M5 4h14v16H5zM8 8h8M8 12h8M8 16h5" },
];

export function App() {
  const [settings, setSettings] = useState<ApplicationSettings | null>(null);
  const [tab, setTab] = useState<TabId>("chats");
  const [saveNote, setSaveNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .getSettings()
      .then((loaded) => {
        persistedRef.current = loaded;
        setSettings(loaded);
        if (!loaded.wizard_completed) {
          setTab("wizard");
        }
      })
      .catch((err) => setError(String(err)));
  }, []);

  useEffect(() => {
    if (!settings) return;
    applyAppearance(settings.appearance);
  }, [settings?.appearance, settings?.theme]);

  const settingsRef = useRef<ApplicationSettings | null>(null);
  settingsRef.current = settings;
  const saveTimer = useRef<number | null>(null);
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const bgMediaUrlForEffect = settings?.appearance?.bg_media_path ?? "";
  // The still frame shown while the wallpaper video is suspended, so the window keeps its look.
  const [posterUrl, setPosterUrl] = useState("");

  // The main window closes to the tray rather than quitting, so the wallpaper video would otherwise
  // keep decoding in the background and compete with the game for the GPU. Freeze it after
  // `IDLE_SUSPEND_MS` with no mouse or keyboard activity, hidden, or in-game. The video element is
  // hidden while suspended and resumes from where it stopped on the next interaction.
  const [wallpaperPaused, setWallpaperPaused] = useState(false);
  const [inGame, setInGame] = useState(false);
  useEffect(() => {
    if (document.hidden || inGame) {
      setWallpaperPaused(true);
      return;
    }
    setWallpaperPaused(false);
    let timer = window.setTimeout(() => setWallpaperPaused(true), IDLE_SUSPEND_MS);
    const wake = () => {
      setWallpaperPaused(false);
      window.clearTimeout(timer);
      timer = window.setTimeout(() => setWallpaperPaused(true), IDLE_SUSPEND_MS);
    };
    window.addEventListener("mousemove", wake);
    window.addEventListener("keydown", wake);
    return () => {
      window.clearTimeout(timer);
      window.removeEventListener("mousemove", wake);
      window.removeEventListener("keydown", wake);
    };
  }, [inGame]);

  useEffect(() => {
    const v = videoRef.current;
    if (!v) return;
    if (wallpaperPaused) v.pause();
    else void v.play().catch(() => {});
  }, [wallpaperPaused, bgMediaUrlForEffect]);
  useEffect(() => {
    // Stop decoding the wallpaper video while the window is hidden/minimized (saves GPU for games).
    const onVis = () => {
      const v = videoRef.current;
      if (!v) return;
      if (document.hidden) v.pause();
      else void v.play().catch(() => {});
    };
    document.addEventListener("visibilitychange", onVis);
    return () => document.removeEventListener("visibilitychange", onVis);
  }, []);

  useEffect(() => {
    const unlistenChime = listen<ChimeKind>("quickrelay://chime", (e) => {
      if (settingsRef.current) {
        playChime(e.payload, settingsRef.current.sounds);
      }
    });
    const unlistenNav = listen<TabId>("quickrelay://navigate", (e) => {
      setTab(e.payload);
    });
    const unlistenStatus = listen<StatusChangedPayload>("quickrelay://status-changed", (e) => {
      setInGame(e.payload.game_foreground);
      setSettings((prev) =>
        prev
          ? {
              ...prev,
              enabled: e.payload.enabled,
              active_preset_id: e.payload.active_preset_id,
              current_channel: e.payload.current_channel as ApplicationSettings["current_channel"],
            }
          : prev
      );
      if (persistedRef.current) {
        persistedRef.current = {
          ...persistedRef.current,
          enabled: e.payload.enabled,
          active_preset_id: e.payload.active_preset_id,
          current_channel: e.payload.current_channel as ApplicationSettings["current_channel"],
        };
      }
    });
    const unlistenOverlays = listen<OverlaySettings>("quickrelay://overlays-updated", (e) => {
      setSettings((prev) => (prev ? { ...prev, overlays: e.payload } : prev));
      if (persistedRef.current) {
        persistedRef.current = { ...persistedRef.current, overlays: e.payload };
      }
    });
    return () => {
      void unlistenChime.then((f) => f());
      void unlistenNav.then((f) => f());
      void unlistenStatus.then((f) => f());
      void unlistenOverlays.then((f) => f());
    };
  }, []);

  useEffect(() => {
    primeChimeAudio();
  }, []);

  // What the backend currently has saved. While `next` differs, the UI shows edits that are not
  // written yet; the first edit of such a burst also tells the input thread to hold off, so a
  // controller press cannot be handled with half-saved settings.
  const persistedRef = useRef<ApplicationSettings | null>(null);

  // Update the UI instantly, but write to disk at most once per 450ms so sliders and
  // typing don't spam disk writes, backups, and overlay window updates.
  const handleUpdate = useCallback(async (next: ApplicationSettings) => {
      const saved = persistedRef.current;
    if (saved) {
      // Appearance-only edits do not affect input handling, so they skip the hold.
      const inputFields = (s: ApplicationSettings) =>
        JSON.stringify([s.enabled, s.bindings, s.presets, s.game_profiles, s.keyboard_trigger_scope]);
      if (inputFields(saved) !== inputFields(next)) {
        void api.beginSettingsSave().catch(() => {});
      }
    }
    setSettings(next);
    if (saveTimer.current !== null) window.clearTimeout(saveTimer.current);
    saveTimer.current = window.setTimeout(() => {
      saveTimer.current = null;
      api
        .saveSettings(next)
        .then(() => {
          persistedRef.current = next;
          setSaveNote("Saved");
          setTimeout(() => setSaveNote(null), 1200);
        })
        .catch((err) => setError(String(err)));
    }, 450);
  }, []);

  if (error && !settings) {
    return (
      <main style={{ padding: "24px" }}>
        <h2>QuickRelay</h2>
        <p style={{ color: "var(--accent-red)" }}>Failed to load settings: {error}</p>
      </main>
    );
  }

  if (!settings) {
    return <main style={{ padding: "24px" }}>Loading QuickRelay...</main>;
  }

  const activePreset = settings.presets.find((p) => p.id === settings.active_preset_id);
  const effectiveChannel =
    activePreset && activePreset.default_channel !== "Inherit"
      ? activePreset.default_channel
      : settings.current_channel;

  const bgMediaPath = settings.appearance?.bg_media_path;
  const bgMediaType = settings.appearance?.bg_media_type;
  const bgAssetUrl = bgMediaPath ? convertFileSrc(bgMediaPath) : "";

  return (
    <div className="app-shell">
      {bgMediaType === "video" && bgAssetUrl ? (
        <>
          {/* Keeps the window's look while the video is suspended: the captured first frame, as a still. */}
          {posterUrl && wallpaperPaused && (
            <div
              className="app-bg-layer"
              aria-hidden="true"
              style={{ backgroundImage: `url("${posterUrl}")` }}
            />
          )}
          <video
            key={bgAssetUrl}
            ref={videoRef}
            className="app-bg-video"
            src={bgAssetUrl}
            autoPlay
            loop
            muted
            playsInline
            aria-hidden="true"
            data-suspended={wallpaperPaused || undefined}
            // A `poster` pointing at the video itself does not work in WebView2, so the first frame
            // is captured once here and reused whenever the video is suspended.
            onLoadedData={(e) => {
              const video = e.currentTarget;
              if (posterUrl || !video.videoWidth) return;
              const canvas = document.createElement("canvas");
              canvas.width = Math.min(640, video.videoWidth);
              canvas.height = Math.round(canvas.width * (video.videoHeight / video.videoWidth));
              canvas.getContext("2d")?.drawImage(video, 0, 0, canvas.width, canvas.height);
              try {
                setPosterUrl(canvas.toDataURL("image/jpeg", 0.6));
              } catch {
                setPosterUrl("");
              }
            }}
          />
        </>
      ) : (
        <div
          className="app-bg-layer"
          aria-hidden="true"
          style={
            bgMediaType === "image" && bgAssetUrl
              ? { backgroundImage: `url("${bgAssetUrl}")` }
              : undefined
          }
        />
      )}
      <aside className="sidebar">
        <div className="sidebar-brand" style={{ display: "flex", alignItems: "center", gap: "10px" }}>
          <QuickRelayLogo size={30} />
          <div>
            <h1>QuickRelay</h1>
            <span style={{ fontSize: "11px", color: "var(--text-secondary)" }}>
              Local Quick-Chat Utility
            </span>
          </div>
        </div>

        {NAV_ITEMS.map((item, idx) => (
          <div key={item.id}>
            {(idx === 3 || idx === 5) && <div className="nav-divider" />}
            <button
              className={`nav-btn ${tab === item.id ? "active" : ""}`}
              onClick={() => setTab(item.id)}
            >
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <path d={item.icon} />
              </svg>
              {item.label}
            </button>
          </div>
        ))}
      </aside>

      <div className="main-area">
        <header className="topbar">
          <div style={{ display: "flex", alignItems: "center", gap: "10px" }}>
            <span className={`badge ${settings.enabled ? "badge-ok" : "badge-warn"}`}>
              {settings.enabled ? "ACTIVE" : "PAUSED"}
            </span>
            <span className="badge badge-muted">{effectiveChannel}</span>
            <button
              type="button"
              className={`badge ${(settings.active_menu ?? "Primary") === "Secondary" ? "badge-ok" : "badge-muted"}`}
              style={{ border: "none", cursor: "pointer" }}
              title="Click to switch between Primary and Secondary quick-chat menus"
              onClick={() =>
                void handleUpdate({
                  ...settings,
                  active_menu:
                    (settings.active_menu ?? "Primary") === "Primary" ? "Secondary" : "Primary",
                })
              }
            >
              {(settings.active_menu ?? "Primary").toUpperCase()} MENU
            </button>
            <span style={{ color: "var(--text-secondary)", fontSize: "12px" }}>
              {activePreset?.name ?? "No Preset"}
            </span>
          </div>

          <div style={{ display: "flex", alignItems: "center", gap: "10px" }}>
            {saveNote && (
              <span style={{ fontSize: "11px", color: "var(--accent-cyan)" }}>{saveNote}</span>
            )}
            <button
              className={`btn ${settings.enabled ? "" : "btn-primary"}`}
              onClick={() => void handleUpdate({ ...settings, enabled: !settings.enabled })}
            >
              {settings.enabled ? "Pause App" : "Enable App"}
            </button>
          </div>
        </header>

        <div className="content-scroll">
          {tab === "chats" && <EditChatsView settings={settings} onUpdate={handleUpdate} />}
          {tab === "controls" && <ControlsView settings={settings} onUpdate={handleUpdate} />}
          {tab === "counter" && (
            <SessionCounterView settings={settings} onUpdate={handleUpdate} />
          )}
          {tab === "overlays" && <OverlaysView settings={settings} onUpdate={handleUpdate} />}
          {tab === "options" && <OptionsView settings={settings} onUpdate={handleUpdate} />}
          {tab === "backups" && <BackupsView onRestored={setSettings} />}
          {tab === "wizard" && (
            <WizardView
              settings={settings}
              onUpdate={handleUpdate}
              onFinish={() => setTab("chats")}
            />
          )}
          {tab === "logs" && <LogsView />}
        </div>
      </div>
    </div>
  );
}
