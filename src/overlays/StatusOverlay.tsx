import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api } from "../api";
import type {
  AppearanceSettings,
  LoopbackPayload,
  OverlaySettings,
  StatusChangedPayload,
} from "../types";
import { applyAppearance } from "../utils/themeApply";

export function StatusOverlay() {
  const [status, setStatus] = useState<StatusChangedPayload>({
    enabled: true,
    active_preset_id: "",
    active_preset_name: "Loading...",
    current_channel: "Team",
    game_foreground: false,
    foreground_process: null,
    controllers_connected: 0,
  });
  const [locked, setLocked] = useState(true);
  const [opacity, setOpacity] = useState(0.9);
  const [feedback, setFeedback] = useState<string | null>(null);
  const [onAir, setOnAir] = useState(false);

  useEffect(() => {
    api.getSettings().then((s) => {
      applyAppearance(s.appearance);
      setLocked(s.overlays.locked);
      setOpacity(s.overlays.status.opacity);
      const active = s.presets.find((p) => p.id === s.active_preset_id);
      const effChannel =
        active && active.default_channel !== "Inherit"
          ? active.default_channel
          : s.current_channel;
      setStatus((prev) => ({
        ...prev,
        enabled: s.enabled,
        active_preset_id: s.active_preset_id,
        active_preset_name: active?.name ?? "None",
        current_channel: effChannel,
      }));
    });

    const unlistenAppearance = listen<AppearanceSettings>("quickrelay://appearance-updated", (e) => {
      applyAppearance(e.payload);
    });

    const unlistenOverlay = listen<OverlaySettings>("quickrelay://overlays-updated", (e) => {
      setLocked(e.payload.locked);
      setOpacity(e.payload.status.opacity);
    });
    const unlistenStatus = listen<StatusChangedPayload>("quickrelay://status-changed", (e) => {
      setStatus(e.payload);
    });
    const unlistenSend = listen<{ ok: boolean; message: string }>("quickrelay://send-result", (e) => {
      setFeedback(e.payload.message);
      setTimeout(() => setFeedback(null), 2200);
    });
    // Fires only while the loopback meter is enabled in Options.
    const unlistenLoopback = listen<LoopbackPayload>("quickrelay://loopback-level", (e) => {
      setOnAir(e.payload.playing);
    });

    return () => {
      void unlistenAppearance.then((f) => f());
      void unlistenOverlay.then((f) => f());
      void unlistenStatus.then((f) => f());
      void unlistenSend.then((f) => f());
      void unlistenLoopback.then((f) => f());
    };
  }, []);

  const handleMouseDown = (e: React.MouseEvent) => {
    if (!locked && e.button === 0) {
      void getCurrentWindow().startDragging();
    }
  };

  return (
    <div
      data-tauri-drag-region={!locked ? "" : undefined}
      onMouseDown={handleMouseDown}
      style={{
        height: "100vh",
        padding: "8px 12px",
        opacity,
        background: "var(--bg-canvas)",
        border: locked ? "1px solid var(--border-subtle)" : "2px dashed var(--accent-cyan)",
        borderRadius: "var(--radius-md)",
        color: "var(--text-primary)",
        display: "flex",
        flexDirection: "column",
        justifyContent: "space-between",
        gap: "2px",
        overflow: "hidden",
        lineHeight: 1.25,
        userSelect: "none",
        cursor: locked ? "default" : "move",
      }}
    >
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", fontSize: "11px", minHeight: 0 }}>
        <span style={{ fontWeight: 700, color: status.enabled ? "var(--accent-cyan)" : "var(--accent-red)", whiteSpace: "nowrap" }}>
          {status.enabled ? "QUICKRELAY ON" : "PAUSED"}
        </span>
        <span style={{ display: "flex", alignItems: "center", gap: "6px" }}>
          {onAir && (
            <span
              title="Sound is going out: your mic is likely open and transmitting game audio."
              style={{
                fontFamily: "var(--font-mono)",
                fontSize: "9px",
                letterSpacing: "0.08em",
                color: "var(--accent-red)",
                border: "1px solid var(--accent-red)",
                borderRadius: "3px",
                padding: "0 4px",
                animation: "qr-onair 1.4s ease-in-out infinite",
              }}
            >
              ON AIR
            </span>
          )}
          <span style={{ color: "var(--accent-amber)", fontFamily: "var(--font-mono)", whiteSpace: "nowrap" }}>
            {status.current_channel.toUpperCase()}
          </span>
        </span>
      </div>
      <div style={{ fontSize: "12px", fontWeight: 600, whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis", minHeight: 0 }}>
        {status.active_preset_name}
      </div>
      <div style={{ fontSize: "10px", color: "var(--text-secondary)", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis", minHeight: 0 }}>
        {feedback ?? (status.game_foreground ? "Game Active" : "Waiting for game")} · {status.controllers_connected} ctrl
      </div>
    </div>
  );
}
