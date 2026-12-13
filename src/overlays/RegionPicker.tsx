import { useEffect, useRef, useState } from "react";
import { api } from "../api";

/**
 * Full-screen region selector, in the style of a screenshot tool.
 *
 * The window only ever covers the gaps around the box. The shaded area is four divs that are
 * re-laid out on every pointer move, so the pixels inside the box always belong to the screen
 * underneath — nothing here is ever painted into the region being captured.
 */

type Box = { x: number; y: number; w: number; h: number };

const MIN_SIZE = 8;

export function RegionPicker() {
  const [box, setBox] = useState<Box | null>(null);
  const [hover, setHover] = useState<{ x: number; y: number } | null>(null);
  const start = useRef<{ x: number; y: number } | null>(null);
  const done = useRef(false);

  const finish = (result: Box | null) => {
    if (done.current) return;
    done.current = true;
    void api.finishScoreboardRegion(
      result ? [Math.round(result.x), Math.round(result.y), Math.round(result.w), Math.round(result.h)] : null
    );
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") finish(null);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const onPointerDown = (e: React.PointerEvent) => {
    if (e.button !== 0) return;
    start.current = { x: e.clientX, y: e.clientY };
    setBox({ x: e.clientX, y: e.clientY, w: 0, h: 0 });
  };

  const onPointerMove = (e: React.PointerEvent) => {
    setHover({ x: e.clientX, y: e.clientY });
    const from = start.current;
    if (!from) return;
    setBox({
      x: Math.min(from.x, e.clientX),
      y: Math.min(from.y, e.clientY),
      w: Math.abs(e.clientX - from.x),
      h: Math.abs(e.clientY - from.y),
    });
  };

  const onPointerUp = () => {
    if (!start.current) return;
    start.current = null;
    const picked = box;
    if (!picked || picked.w < MIN_SIZE || picked.h < MIN_SIZE) {
      // A click rather than a drag: keep waiting.
      setBox(null);
      return;
    }
    // Hold the selection on screen so the preview capture happens over a clean background.
    window.setTimeout(() => finish(picked), 120);
  };

  const gaps = box
    ? [
        { left: 0, top: 0, width: "100%", height: box.y },
        { left: 0, top: box.y + box.h, width: "100%", height: `calc(100% - ${box.y + box.h}px)` },
        { left: 0, top: box.y, width: box.x, height: box.h },
        { left: box.x + box.w, top: box.y, width: `calc(100% - ${box.x + box.w}px)`, height: box.h },
      ]
    : [{ left: 0, top: 0, width: "100%", height: "100%" }];

  return (
    <div
      className="region-picker"
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onContextMenu={(e) => {
        e.preventDefault();
        finish(null);
      }}
    >
      {gaps.map((g, i) => (
        <div key={i} className="region-picker__shade" style={{ position: "absolute", ...g }} />
      ))}

      {box && box.w >= 1 && box.h >= 1 && (
        <div
          className="region-picker__box"
          style={{ position: "absolute", left: box.x, top: box.y, width: box.w, height: box.h }}
        >
          <span className="region-picker__size" style={{ left: 0, top: box.h + 6 }}>
            {Math.round(box.w)} × {Math.round(box.h)}
          </span>
        </div>
      )}

      <div className="region-picker__hint">
        Drag a box around the scoreboard — blue score, clock and orange score
        <span className="region-picker__sub">Esc or right click cancels</span>
      </div>

      {hover && (
        <div
          className="region-picker__crosshair"
          style={{ transform: `translate(${hover.x}px, ${hover.y}px)` }}
        >
          <div className="region-picker__crosshair-h" />
          <div className="region-picker__crosshair-v" />
        </div>
      )}
    </div>
  );
}
