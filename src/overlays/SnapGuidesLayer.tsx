import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../api";
import type { AppearanceSettings, OverlaySettings, SnapGuideLayout } from "../types";
import { applyAppearance } from "../utils/themeApply";
import { guideLines } from "../utils/snapGuides";

/** Which line kinds get their own colour, and what each one is for. */
const LEGEND: Array<{ kind: "center" | "third" | "quarter" | "golden" | "edge"; label: string }> = [
  { kind: "center", label: "centre" },
  { kind: "third", label: "thirds" },
  { kind: "quarter", label: "quarters" },
  { kind: "golden", label: "golden" },
  { kind: "edge", label: "edges" },
];

/**
 * Full-screen edit-mode guide layer.
 *
 * The backend opens this window (`snap-guides`, `?overlay=guides`) spanning the whole monitor union
 * while overlays are unlocked. Every line comes from the monitor rect alone and is therefore static:
 * dragging a window moves only that window's outline, never a guide line.
 */
export function SnapGuidesLayer() {
  const [layout, setLayout] = useState<SnapGuideLayout | null>(null);
  const [visible, setVisible] = useState(false);

  useEffect(() => {
    api
      .getSettings()
      .then((s) => {
        applyAppearance(s.appearance);
        setVisible(!s.overlays.locked && (s.overlays.show_snap_guides ?? true));
      })
      .catch(() => {});
    api
      .snapGuideLayout()
      .then((l) => setLayout(l))
      .catch(() => {});

    const unlistenAppearance = listen<AppearanceSettings>("quickrelay://appearance-updated", (e) => {
      applyAppearance(e.payload);
    });
    const unlistenOverlays = listen<OverlaySettings>("quickrelay://overlays-updated", (e) => {
      setVisible(!e.payload.locked && (e.payload.show_snap_guides ?? true));
    });
    const unlistenGuides = listen<SnapGuideLayout>("quickrelay://snap-guides", (e) => {
      setLayout(e.payload);
    });

    return () => {
      void unlistenAppearance.then((f) => f());
      void unlistenOverlays.then((f) => f());
      void unlistenGuides.then((f) => f());
    };
  }, []);

  if (!visible || !layout) return null;

  const lines = guideLines(
    layout.targets,
    layout.monitor_x,
    layout.monitor_y,
    layout.monitor_width,
    layout.monitor_height
  );
  const vertical = lines.filter((l) => l.axis === "x");
  const horizontal = lines.filter((l) => l.axis === "y");
  const insetX = `${(layout.targets.distance / Math.max(1, layout.monitor_width)) * 100}%`;
  const insetY = `${(layout.targets.distance / Math.max(1, layout.monitor_height)) * 100}%`;

  return (
    <div className="snap-layer" aria-hidden="true">
      <div className="snap-layer-grid" />
      <div className="snap-layer-inset" style={{ left: insetX, right: insetX, top: insetY, bottom: insetY }} />
      {vertical.map((l, i) => (
        <div key={`v${i}`} className={`snap-line snap-line-x snap-line-${l.kind}`} style={{ left: `${l.percent}%` }} />
      ))}
      {horizontal.map((l, i) => (
        <div key={`h${i}`} className={`snap-line snap-line-y snap-line-${l.kind}`} style={{ top: `${l.percent}%` }} />
      ))}
      {/* One faint outline per overlay. It follows the dragged window because the saved position is
          updated while dragging; the guide lines themselves never move. */}
      {layout.overlay_boxes.map((box) => (
        <div
          key={box.label}
          className="snap-layer-box"
          style={{
            left: `${((box.x - layout.monitor_x) / Math.max(1, layout.monitor_width)) * 100}%`,
            top: `${((box.y - layout.monitor_y) / Math.max(1, layout.monitor_height)) * 100}%`,
            width: `${(box.width / Math.max(1, layout.monitor_width)) * 100}%`,
            height: `${(box.height / Math.max(1, layout.monitor_height)) * 100}%`,
          }}
        >
          <span className="snap-layer-box-label">{box.name}</span>
        </div>
      ))}
      <span className="snap-layer-legend">
        {LEGEND.map((item) => (
          <span key={item.kind} className="snap-layer-legend-item">
            <span className={`snap-line-swatch snap-line-${item.kind}`} />
            {item.label}
          </span>
        ))}
      </span>
    </div>
  );
}
