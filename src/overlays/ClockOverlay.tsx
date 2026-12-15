import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api } from "../api";
import type { AppearanceSettings, OverlaySettings, ScoreboardReading } from "../types";
import { applyAppearance } from "../utils/themeApply";
import { formatClock } from "../utils/formatClock";
import { SnapGuides } from "./SnapGuides";

export function ClockOverlay() {
  const [locked, setLocked] = useState(true);
  const [opacity, setOpacity] = useState(0.9);
  const [fontScale, setFontScale] = useState(1.0);
  const [coords, setCoords] = useState({ x: 0.42, y: 0.88 });
  const [reading, setReading] = useState<ScoreboardReading>({
    detected: false,
    score: null,
    opponent_score: null,
    clock_secs: null,
  });

  useEffect(() => {
    api.getSettings().then((s) => {
      applyAppearance(s.appearance);
      setLocked(s.overlays.locked);
      setOpacity(s.overlays.clock?.opacity ?? 0.9);
      setFontScale(s.overlays.clock?.font_scale ?? 1.0);
      setCoords({
        x: s.overlays.clock?.x ?? 0.42,
        y: s.overlays.clock?.y ?? 0.88,
      });
    });

    api
      .scoreboardStatus()
      .then((state) => {
        if (state.reading) {
          setReading(state.reading);
        }
      })
      .catch(() => {});

    const unlistenAppearance = listen<AppearanceSettings>("quickrelay://appearance-updated", (e) => {
      applyAppearance(e.payload);
    });
    const unlistenOverlay = listen<OverlaySettings>("quickrelay://overlays-updated", (e) => {
      setLocked(e.payload.locked);
      if (e.payload.clock) {
        setOpacity(e.payload.clock.opacity);
        setFontScale(e.payload.clock.font_scale);
      }
    });
    const unlistenScoreboard = listen<ScoreboardReading>("quickrelay://scoreboard-updated", (e) => {
      setReading(e.payload);
    });

    return () => {
      void unlistenAppearance.then((f) => f());
      void unlistenOverlay.then((f) => f());
      void unlistenScoreboard.then((f) => f());
    };
  }, []);

  const handleMouseDown = (e: React.MouseEvent) => {
    if (!locked && e.button === 0) {
      void getCurrentWindow().startDragging();
    }
  };

  const clockText = reading.detected ? formatClock(reading.clock_secs) : "--:--";
  const hasScores = reading.detected && reading.score !== null && reading.opponent_score !== null;

  return (
    <div
      data-tauri-drag-region={!locked ? "" : undefined}
      onMouseDown={handleMouseDown}
      style={{
        position: "relative",
        height: "100vh",
        padding: "8px 14px",
        opacity,
        background: "var(--bg-canvas)",
        border: locked ? "1px solid var(--border-subtle)" : "2px dashed var(--accent-cyan)",
        borderRadius: "var(--radius-md)",
        color: "var(--text-primary)",
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "center",
        gap: "4px",
        overflow: "hidden",
        userSelect: "none",
        cursor: locked ? "default" : "move",
        fontSize: `${Math.round(13 * fontScale)}px`,
      }}
    >
      <SnapGuides initialX={coords.x} initialY={coords.y} />
      <div
        style={{
          fontFamily: "var(--font-mono)",
          fontSize: `${Math.round(28 * fontScale)}px`,
          fontWeight: 700,
          lineHeight: 1.05,
          letterSpacing: "0.04em",
        }}
      >
        {clockText}
      </div>
      {hasScores ? (
        <div
          style={{
            display: "flex",
            alignItems: "center",
            gap: "8px",
            fontFamily: "var(--font-mono)",
            fontSize: `${Math.round(15 * fontScale)}px`,
            fontWeight: 700,
          }}
        >
          <span style={{ color: reading.score_color ?? "var(--accent-cyan)" }}>{reading.score}</span>
          <span style={{ color: "var(--text-muted)" }}>-</span>
          <span style={{ color: reading.opponent_score_color ?? "var(--accent-amber)" }}>{reading.opponent_score}</span>
        </div>
      ) : (
        <div
          style={{
            fontSize: `${Math.round(11 * fontScale)}px`,
            color: "var(--text-muted)",
            opacity: 0.72,
          }}
        >
          scoreboard off
        </div>
      )}
    </div>
  );
}
