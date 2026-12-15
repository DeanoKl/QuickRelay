import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api } from "../api";
import type { OverlaySettings } from "../types";
import { normalizeOverlayPos } from "../utils/overlayPos";

interface SnapGuidesProps {
  initialX?: number;
  initialY?: number;
}

/**
 * Alignment grid, 16px screen-edge snap margins, 50% crosshair, and live normalised X/Y badge.
 * Renders only inside a real overlay window while overlays are unlocked and `show_snap_guides` is on.
 */
export function SnapGuides({ initialX = 0, initialY = 0 }: SnapGuidesProps) {
  const [visible, setVisible] = useState(false);
  const [pos, setPos] = useState({
    xPct: Math.round(initialX * 100),
    yPct: Math.round(initialY * 100),
  });
  const lastEmitRef = useRef(0);

  useEffect(() => {
    setPos({
      xPct: Math.round(initialX * 100),
      yPct: Math.round(initialY * 100),
    });
  }, [initialX, initialY]);

  useEffect(() => {
    if (typeof document === "undefined" || !document.documentElement.classList.contains("is-overlay")) {
      return;
    }

    let unlistenOverlays: (() => void) | undefined;
    let unlistenMoved: (() => void) | undefined;

    api
      .getSettings()
      .then((s) => {
        setVisible(!s.overlays.locked && (s.overlays.show_snap_guides ?? true));
      })
      .catch(() => {});

    void listen<OverlaySettings>("quickrelay://overlays-updated", (e) => {
      setVisible(!e.payload.locked && (e.payload.show_snap_guides ?? true));
    }).then((fn) => {
      unlistenOverlays = fn;
    });

    const win = getCurrentWindow();
    void win
      .onMoved((e) => {
        const now = performance.now();
        if (now - lastEmitRef.current < 100) return;
        lastEmitRef.current = now;
        const dpr = window.devicePixelRatio || 1;
        const monW = (window.screen.width || 1920) * dpr;
        const monH = (window.screen.height || 1080) * dpr;
        const norm = normalizeOverlayPos(e.payload.x, e.payload.y, monW, monH);
        setPos({ xPct: norm.xPct, yPct: norm.yPct });
      })
      .then((fn) => {
        unlistenMoved = fn;
      });

    return () => {
      unlistenOverlays?.();
      unlistenMoved?.();
    };
  }, []);

  if (!visible) return null;

  return (
    <div className="snap-guides" aria-hidden="true">
      <div className="snap-guides-grid" />
      <div className="snap-guides-inset" />
      <div className="snap-guides-crosshair-h" />
      <div className="snap-guides-crosshair-v" />
      <span className="snap-guides-badge">
        X {pos.xPct}% · Y {pos.yPct}%
      </span>
    </div>
  );
}
