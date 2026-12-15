import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api } from "../api";
import type {
  AppearanceSettings,
  ApplicationSettings,
  Direction,
  FsmPhasePayload,
  HoldProgressPayload,
  MenuType,
  OverlaySettings,
} from "../types";
import { DIRECTIONS } from "../utils/presetHelpers";
import { applyAppearance } from "../utils/themeApply";
import { DPadIcon } from "../components/DPadIcon";
import { SnapGuides } from "./SnapGuides";

export function PreviewOverlay() {
  const [settings, setSettings] = useState<ApplicationSettings | null>(null);
  const [phase, setPhase] = useState<FsmPhasePayload>("Idle");
  const [hold, setHold] = useState<number | null>(null);

  useEffect(() => {
    api.getSettings().then((s) => {
      applyAppearance(s.appearance);
      setSettings(s);
    });
    const unlistenAppearance = listen<AppearanceSettings>("quickrelay://appearance-updated", (e) => {
      applyAppearance(e.payload);
    });
    const unlistenOverlay = listen<OverlaySettings>("quickrelay://overlays-updated", (e) => {
      setSettings((prev) => (prev ? { ...prev, overlays: e.payload } : prev));
    });
    const unlistenPhase = listen<FsmPhasePayload>("quickrelay://fsm-state", (e) => {
      setPhase(e.payload);
    });
    const unlistenStatus = listen("quickrelay://status-changed", () => {
      api.getSettings().then(setSettings);
    });
    const unlistenHold = listen<HoldProgressPayload>("quickrelay://hold-progress", (e) => {
      setHold(e.payload.progress);
    });
    return () => {
      void unlistenAppearance.then((f) => f());
      void unlistenOverlay.then((f) => f());
      void unlistenPhase.then((f) => f());
      void unlistenStatus.then((f) => f());
      void unlistenHold.then((f) => f());
    };
  }, []);

  if (!settings) return null;
  const locked = settings.overlays.locked;

  let menu: MenuType = "Primary";
  let selectedDir: Direction | null = null;
  if (typeof phase === "object") {
    if ("PrimaryCategorySelected" in phase) {
      menu = "Primary";
      selectedDir = phase.PrimaryCategorySelected.first;
    } else if ("SecondaryArmed" in phase) {
      menu = "Secondary";
    } else if ("SecondaryCategorySelected" in phase) {
      menu = "Secondary";
      selectedDir = phase.SecondaryCategorySelected.first;
    }
  }

  if (phase === "Idle" && locked) {
    return null;
  }

  const preset = settings.presets.find((p) => p.id === settings.active_preset_id);
  const slots = preset ? (menu === "Primary" ? preset.primary_menu : preset.secondary_menu) : [];
  const choices = selectedDir
    ? slots.filter((m) => m.direction === selectedDir)
    : [];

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
        position: "relative",
        height: "100vh",
        padding: "10px 12px",
        opacity: settings.overlays.preview.opacity,
        background: "var(--bg-canvas)",
        border: locked ? "1px solid var(--accent-cyan)" : "2px dashed var(--accent-cyan)",
        borderRadius: "var(--radius-md)",
        color: "var(--text-primary)",
        userSelect: "none",
        cursor: locked ? "default" : "move",
      }}
    >
      <SnapGuides initialX={settings.overlays.preview.x} initialY={settings.overlays.preview.y} />
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", fontSize: "11px", marginBottom: "6px" }}>
        <span style={{ color: "var(--accent-cyan)", fontWeight: 700 }}>{menu.toUpperCase()} MENU</span>
        <span style={{ color: "var(--accent-amber)", display: "flex", alignItems: "center", gap: "5px" }}>
          {selectedDir ? (
            <>
              <DPadIcon direction={selectedDir} size={18} activeColor="var(--accent-amber)" />
              <span>{selectedDir}</span>
            </>
          ) : locked ? (
            "Press direction..."
          ) : (
            "Preview Overlay (Unlocked)"
          )}
        </span>
      </div>
      <div style={{ display: "grid", gap: "4px" }}>
        {selectedDir
          ? choices.map((c, idx) => (
              <div
                key={c.id}
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: "8px",
                  fontSize: "12px",
                  padding: "3px 6px",
                  background: "var(--bg-card)",
                  borderRadius: "var(--radius-sm)",
                  opacity: c.enabled && c.text.trim() ? 1 : 0.4,
                }}
              >
                <DPadIcon direction={DIRECTIONS[idx]} size={20} />
                <span>{c.text || "(empty)"}</span>
              </div>
            ))
          : DIRECTIONS.map((d) => (
              <div key={d} style={{ display: "flex", alignItems: "center", gap: "6px", fontSize: "11px", color: "var(--text-secondary)" }}>
                <DPadIcon direction={d} size={16} />
                <span>Ready</span>
              </div>
            ))}
      </div>
      {hold !== null && (
        <div style={{ marginTop: "6px" }} aria-label="Hold progress">
          <div
            style={{
              height: "4px",
              borderRadius: "2px",
              background: "var(--bg-card)",
              overflow: "hidden",
            }}
          >
            <div
              style={{
                width: `${Math.round(hold * 100)}%`,
                height: "100%",
                background: "var(--accent-cyan)",
                transition: "width 80ms linear",
              }}
            />
          </div>
          <span style={{ fontSize: "9px", color: "var(--text-secondary)" }}>Keep holding…</span>
        </div>
      )}
    </div>
  );
}
