import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api } from "../api";
import type { OverlaySettings, SnapGuideLayout } from "../types";
import { normalizeOverlayPos } from "../utils/overlayPos";
import { nearestTarget } from "../utils/snapGuides";

interface SnapGuidesProps {
  initialX?: number;
  initialY?: number;
}

/**
 * In-overlay edit affordance.
 *
 * Only the important guide lines that happen to cross this small window (centre, thirds), plus the
 * position readout and a "snaps" hint. Nothing here is derived from the window's own position, so
 * the lines stay put while the overlay is dragged; the full picture is in `?overlay=guides`.
 */
export function SnapGuides({ initialX = 0, initialY = 0 }: SnapGuidesProps) {
  const [visible, setVisible] = useState(false);
  const [layout, setLayout] = useState<SnapGuideLayout | null>(null);
  const [pos, setPos] = useState({
    xPct: Math.round(initialX * 100),
    yPct: Math.round(initialY * 100),
    physX: 0,
    physY: 0,
  });
  const lastEmitRef = useRef(0);
  const layoutRef = useRef<SnapGuideLayout | null>(null);

  useEffect(() => {
    setPos((prev) => ({ ...prev, xPct: Math.round(initialX * 100), yPct: Math.round(initialY * 100) }));
  }, [initialX, initialY]);

  useEffect(() => {
    if (typeof document === "undefined" || !document.documentElement.classList.contains("is-overlay")) {
      return;
    }

    api
      .getSettings()
      .then((s) => setVisible(!s.overlays.locked && (s.overlays.show_snap_guides ?? true)))
      .catch(() => {});
    api
      .snapGuideLayout()
      .then((l) => {
        layoutRef.current = l;
        setLayout(l);
      })
      .catch(() => {});

    let unlistenOverlays: (() => void) | undefined;
    let unlistenGuides: (() => void) | undefined;
    let unlistenMoved: (() => void) | undefined;

    void listen<OverlaySettings>("quickrelay://overlays-updated", (e) => {
      setVisible(!e.payload.locked && (e.payload.show_snap_guides ?? true));
    }).then((fn) => {
      unlistenOverlays = fn;
    });
    void listen<SnapGuideLayout>("quickrelay://snap-guides", (e) => {
      layoutRef.current = e.payload;
      setLayout(e.payload);
    }).then((fn) => {
      unlistenGuides = fn;
    });

    void getCurrentWindow()
      .onMoved((e) => {
        const now = performance.now();
        if (now - lastEmitRef.current < 100) return;
        lastEmitRef.current = now;
        const dpr = window.devicePixelRatio || 1;
        const l = layoutRef.current;
        const monitorWidth = l?.monitor_width ?? (window.screen.width || 1920) * dpr;
        const monitorHeight = l?.monitor_height ?? (window.screen.height || 1080) * dpr;
        const originX = l?.monitor_x ?? 0;
        const originY = l?.monitor_y ?? 0;
        const norm = normalizeOverlayPos(e.payload.x - originX, e.payload.y - originY, monitorWidth, monitorHeight);
        setPos({ xPct: norm.xPct, yPct: norm.yPct, physX: e.payload.x, physY: e.payload.y });
      })
      .then((fn) => {
        unlistenMoved = fn;
      });

    return () => {
      unlistenOverlays?.();
      unlistenGuides?.();
      unlistenMoved?.();
    };
  }, []);

  if (!visible) return null;

  const dpr = window.devicePixelRatio || 1;
  const winX = window.screenX * dpr;
  const winY = window.screenY * dpr;
  const winW = window.innerWidth * dpr;
  const winH = window.innerHeight * dpr;

  // Static screen-space lines that cross this window: only "is it inside" depends on the position.
  const hints: Array<{ side: "x" | "y"; percent: number; kind: "center" | "third" }> = [];
  if (layout) {
    const t = layout.targets;
    const xGuides: Array<[number, "center" | "third"]> = [
      [t.center_x, "center"],
      [t.third_x, "third"],
      [t.two_thirds_x, "third"],
    ];
    const yGuides: Array<[number, "center" | "third"]> = [
      [t.center_y, "center"],
      [t.third_y, "third"],
      [t.two_thirds_y, "third"],
    ];
    for (const [x, kind] of xGuides) {
      const local = x - winX;
      if (local < 10 || local > winW - 10) continue;
      hints.push({ side: "x", percent: (local / Math.max(1, winW)) * 100, kind });
    }
    for (const [y, kind] of yGuides) {
      const local = y - winY;
      if (local < 10 || local > winH - 10) continue;
      hints.push({ side: "y", percent: (local / Math.max(1, winH)) * 100, kind });
    }
  }

  const snaps = (() => {
    if (!layout) return null;
    const t = layout.targets;
    const xLines = [t.left, t.center_x - winW / 2, t.center_x, t.quarter_x, t.third_x, t.two_thirds_x, t.three_quarters_x];
    const yLines = [t.top, t.center_y - winH / 2, t.center_y, t.quarter_y, t.third_y, t.two_thirds_y, t.three_quarters_y];
    return {
      x: nearestTarget(winX, xLines, t.distance) !== null,
      y: nearestTarget(winY, yLines, t.distance) !== null,
    };
  })();

  return (
    <div className="snap-guides" aria-hidden="true">
      {hints.map((h, i) =>
        h.side === "x" ? (
          <div key={`x${i}`} className={`snap-guides-hint snap-guides-hint-${h.kind}`} style={{ left: `${h.percent}%` }} />
        ) : (
          <div key={`y${i}`} className={`snap-guides-hint snap-guides-hint-${h.kind}`} style={{ top: `${h.percent}%` }} />
        )
      )}
      <span className="snap-guides-badge" data-snap={snaps?.x || snaps?.y ? "on" : "off"}>
        X {pos.xPct}% · Y {pos.yPct}%
        {(snaps?.x || snaps?.y) && <span className="snap-guides-badge-snap"> · snaps</span>}
      </span>
    </div>
  );
}
