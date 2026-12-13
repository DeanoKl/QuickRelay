import { useEffect, useId, useMemo, useRef, useState } from "react";
import {
  contrastRatio,
  hexToHsv,
  hsvToHex,
  isHexColor,
  normalizeHexDraft,
  type Hsv,
} from "../utils/color";

interface ThemeColorPickerProps {
  label: string;
  value: string;
  fallback: string;
  swatches: Array<{ name: string; hex: string }>;
  onChange: (hex: string) => void;
  onReset?: () => void;
}

/**
 * Drag helper. Reports 0..1 coordinates relative to the element and keeps
 * tracking while the pointer is held, even outside the element.
 */
function useDrag(onMove: (x: number, y: number) => void) {
  const ref = useRef<HTMLDivElement | null>(null);
  const onMoveRef = useRef(onMove);
  onMoveRef.current = onMove;

  const report = (el: HTMLElement, clientX: number, clientY: number) => {
    const r = el.getBoundingClientRect();
    const clamp = (n: number) => Math.min(1, Math.max(0, n));
    onMoveRef.current(
      clamp((clientX - r.left) / r.width),
      clamp((clientY - r.top) / r.height)
    );
  };

  const onPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    const el = e.currentTarget;
    el.setPointerCapture(e.pointerId);
    report(el, e.clientX, e.clientY);
  };

  const onPointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!e.currentTarget.hasPointerCapture(e.pointerId)) return;
    report(e.currentTarget, e.clientX, e.clientY);
  };

  const onPointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
  };

  return { ref, onPointerDown, onPointerMove, onPointerUp };
}

export function ThemeColorPicker({
  label,
  value,
  fallback,
  swatches,
  onChange,
  onReset,
}: ThemeColorPickerProps) {
  const activeHex = isHexColor(value) ? value.toLowerCase() : fallback.toLowerCase();
  const isCustom = isHexColor(value);

  const [open, setOpen] = useState(false);
  const [hsv, setHsv] = useState<Hsv>(() => hexToHsv(activeHex));
  const [hexDraft, setHexDraft] = useState(activeHex.slice(1));
  const [hexInvalid, setHexInvalid] = useState(false);

  const rootRef = useRef<HTMLDivElement | null>(null);
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const popRef = useRef<HTMLDivElement | null>(null);
  const panelId = useId();

  // Follow value changes from outside. Keep the hue while the color is a grey,
  // otherwise the hue slider jumps to 0 whenever saturation reaches zero.
  useEffect(() => {
    setHsv((prev) => {
      const next = hexToHsv(activeHex);
      if (next.s === 0 && prev.s === 0) return { ...next, h: prev.h };
      return next;
    });
    setHexDraft(activeHex.slice(1));
    setHexInvalid(false);
  }, [activeHex]);

  // Close on outside click or Escape, and hand focus back to the trigger.
  useEffect(() => {
    if (!open) return;
    const onPointerDown = (e: PointerEvent) => {
      if (rootRef.current && !rootRef.current.contains(e.target as Node)) setOpen(false);
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.stopPropagation();
      setOpen(false);
      triggerRef.current?.focus();
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [open]);

  const commit = (next: Hsv) => {
    setHsv(next);
    onChange(hsvToHex(next));
  };

  const sv = useDrag((x, y) => commit({ ...hsv, s: x, v: 1 - y }));
  const hue = useDrag((x) => commit({ ...hsv, h: Math.min(359.9, x * 360) }));

  const pureHue = hsvToHex({ h: hsv.h, s: 1, v: 1 });
  const thumbInk = contrastRatio(pureHue, "#ffffff") > 3 ? "#ffffff" : "#0b0f14";

  const swatchList = useMemo(
    () => swatches.map((sw) => ({ ...sw, hex: sw.hex.toLowerCase() })),
    [swatches]
  );

  const applyHexDraft = (raw: string) => {
    setHexDraft(raw);
    const normalized = normalizeHexDraft(raw);
    setHexInvalid(normalized === null);
    if (normalized) onChange(normalized);
  };

  return (
    <div className="cp-root" ref={rootRef}>
      <button
        ref={triggerRef}
        type="button"
        className={`cp-trigger ${open ? "is-open" : ""}`}
        aria-expanded={open}
        aria-controls={open ? panelId : undefined}
        onClick={() => setOpen((o) => !o)}
      >
        <span className="cp-dot" style={{ background: activeHex }} aria-hidden="true" />
        <span className="cp-label">{label}</span>
        <span className="cp-hex">{activeHex.toUpperCase()}</span>
        {!isCustom && <span className="cp-default-tag">Theme default</span>}
      </button>

      {onReset && isCustom && (
        <button
          type="button"
          className="cp-reset"
          title={`Reset ${label} to the theme default`}
          aria-label={`Reset ${label} to the theme default`}
          onClick={onReset}
        >
          ↺
        </button>
      )}

      {open && (
        <div className="cp-pop" id={panelId} ref={popRef} role="dialog" aria-label={`${label} color`}>
          <div className="cp-preview" style={{ background: activeHex }}>
            <span className="cp-preview-hex" style={{ color: contrastRatio(activeHex, "#ffffff") > 3 ? "#ffffff" : "#0b0f14" }}>
              {activeHex.toUpperCase()}
            </span>
          </div>

          <div
            ref={sv.ref}
            className="cp-sv"
            style={{ backgroundColor: pureHue }}
            onPointerDown={sv.onPointerDown}
            onPointerMove={sv.onPointerMove}
            onPointerUp={sv.onPointerUp}
            onPointerCancel={sv.onPointerUp}
            role="slider"
            tabIndex={0}
            aria-label="Saturation and brightness"
            aria-valuetext={`Saturation ${Math.round(hsv.s * 100)}%, brightness ${Math.round(hsv.v * 100)}%`}
            onKeyDown={(e) => {
              const step = e.shiftKey ? 0.1 : 0.02;
              const moves: Record<string, [number, number]> = {
                ArrowLeft: [-step, 0],
                ArrowRight: [step, 0],
                ArrowUp: [0, step],
                ArrowDown: [0, -step],
              };
              const move = moves[e.key];
              if (!move) return;
              e.preventDefault();
              commit({
                ...hsv,
                s: Math.min(1, Math.max(0, hsv.s + move[0])),
                v: Math.min(1, Math.max(0, hsv.v + move[1])),
              });
            }}
          >
            <span
              className="cp-thumb"
              style={{
                left: `${hsv.s * 100}%`,
                top: `${(1 - hsv.v) * 100}%`,
                background: activeHex,
                borderColor: thumbInk,
              }}
            />
          </div>

          <div
            ref={hue.ref}
            className="cp-hue"
            onPointerDown={hue.onPointerDown}
            onPointerMove={hue.onPointerMove}
            onPointerUp={hue.onPointerUp}
            onPointerCancel={hue.onPointerUp}
            role="slider"
            tabIndex={0}
            aria-label="Hue"
            aria-valuemin={0}
            aria-valuemax={360}
            aria-valuenow={Math.round(hsv.h)}
            onKeyDown={(e) => {
              if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
              e.preventDefault();
              const delta = (e.key === "ArrowLeft" ? -1 : 1) * (e.shiftKey ? 15 : 3);
              commit({ ...hsv, h: (hsv.h + delta + 360) % 360 });
            }}
          >
            <span
              className="cp-hue-thumb"
              style={{ left: `${(hsv.h / 360) * 100}%`, background: pureHue }}
            />
          </div>

          <div className="cp-swatches" role="group" aria-label={`${label} presets`}>
            {swatchList.map((sw) => (
              <button
                key={sw.hex}
                type="button"
                title={sw.name}
                aria-label={sw.name}
                aria-pressed={activeHex === sw.hex}
                className={`cp-swatch ${activeHex === sw.hex ? "is-active" : ""}`}
                style={{ background: sw.hex }}
                onClick={() => onChange(sw.hex)}
              />
            ))}
          </div>

          <div className="cp-footer">
            <label className="cp-hex-field">
              <span aria-hidden="true">#</span>
              <input
                className={`cp-hex-input ${hexInvalid ? "is-invalid" : ""}`}
                value={hexDraft}
                spellCheck={false}
                autoComplete="off"
                maxLength={7}
                aria-label={`${label} hex value`}
                aria-invalid={hexInvalid}
                onChange={(e) => applyHexDraft(e.target.value)}
                onBlur={() => {
                  if (hexInvalid) {
                    setHexDraft(activeHex.slice(1));
                    setHexInvalid(false);
                  }
                }}
              />
            </label>
            {onReset && (
              <button type="button" className="cp-reset-text" onClick={onReset} disabled={!isCustom}>
                Reset to default
              </button>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
