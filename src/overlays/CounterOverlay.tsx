import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api } from "../api";
import type { AppearanceSettings, CounterChangedPayload, OverlaySettings } from "../types";
import { applyAppearance } from "../utils/themeApply";
import { SnapGuides } from "./SnapGuides";

export function CounterOverlay() {
  const [counter, setCounter] = useState<CounterChangedPayload>({
    score: 0,
    armed: false,
    pending_sign: null,
    pending_digits: "",
  });
  const [locked, setLocked] = useState(true);
  const [opacity, setOpacity] = useState(0.9);

  useEffect(() => {
    api.getSettings().then((s) => {
      applyAppearance(s.appearance);
      setLocked(s.overlays.locked);
      setOpacity(s.overlays.counter.opacity);
      setCounter({
        score: s.session_counter.score,
        armed: s.session_counter.armed,
        pending_sign: null,
        pending_digits: "",
      });
    });

    const unlistenAppearance = listen<AppearanceSettings>("quickrelay://appearance-updated", (e) => {
      applyAppearance(e.payload);
    });

    const unlistenOverlay = listen<OverlaySettings>("quickrelay://overlays-updated", (e) => {
      setLocked(e.payload.locked);
      setOpacity(e.payload.counter.opacity);
    });
    const unlisten = listen<CounterChangedPayload>("quickrelay://counter-changed", (e) => {
      setCounter(e.payload);
    });
    return () => {
      void unlistenAppearance.then((f) => f());
      void unlistenOverlay.then((f) => f());
      void unlisten.then((f) => f());
    };
  }, []);

  const signLabel = counter.pending_sign === -1 ? "-" : "+";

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
        padding: "8px 12px",
        opacity,
        background: "var(--bg-canvas)",
        border: locked
          ? `1px solid ${counter.armed ? "var(--accent-amber)" : "var(--border-subtle)"}`
          : "2px dashed var(--accent-cyan)",
        borderRadius: "var(--radius-md)",
        color: "var(--text-primary)",
        display: "flex",
        flexDirection: "column",
        justifyContent: "center",
        userSelect: "none",
        cursor: locked ? "default" : "move",
      }}
    >
      <SnapGuides />
      <div style={{ display: "flex", justifyContent: "space-between", fontSize: "11px" }}>
        <span style={{ color: "#9aa5b5" }}>SESSION SCORE</span>
        <span style={{ color: counter.armed ? "#f59e0b" : "#6b7687", fontWeight: 600 }}>
          {counter.armed ? "ARMED" : "LOCKED"}
        </span>
      </div>
      <div style={{ fontSize: "20px", fontWeight: 700, fontFamily: "var(--font-mono)" }}>
        {counter.score >= 0 ? `+${counter.score}` : counter.score}
        {counter.armed && (
          <span style={{ fontSize: "13px", color: "#f59e0b", marginLeft: "10px" }}>
            [{signLabel}
            {counter.pending_digits || "_"}]
          </span>
        )}
      </div>
    </div>
  );
}
