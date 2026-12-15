import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../api";
import type { KickoffAlertPayload } from "../types";
import {
  computeVignetteFrame,
  type VignetteFrame,
  type VignetteStyleOptions,
} from "../utils/vignette";

export function VignetteOverlay() {
  const [frame, setFrame] = useState<VignetteFrame | null>(null);
  const startRef = useRef<number | null>(null);
  const optsRef = useRef<VignetteStyleOptions>({});
  const rafRef = useRef<number | null>(null);

  useEffect(() => {
    const stopAnim = () => {
      if (rafRef.current !== null) {
        window.cancelAnimationFrame(rafRef.current);
        rafRef.current = null;
      }
      startRef.current = null;
      setFrame(null);
    };

    const tick = (now: number) => {
      if (startRef.current === null) return;
      const elapsed = now - startRef.current;
      const dur = optsRef.current.durationMs ?? 3500;
      if (elapsed >= dur) {
        stopAnim();
        return;
      }
      setFrame(computeVignetteFrame(elapsed, optsRef.current));
      rafRef.current = window.requestAnimationFrame(tick);
    };

    const applyPayload = (p: KickoffAlertPayload) => {
      if (!p.active || p.remaining_ms <= 0) {
        stopAnim();
        return;
      }
      stopAnim();
      const durationMs = p.duration_ms || 3500;
      const alreadyElapsed = Math.max(0, durationMs - p.remaining_ms);
      optsRef.current = {
        durationMs,
        beatHz: p.beat_hz,
        intensity: p.intensity,
        thickness: p.thickness,
        startColor: p.start_color,
        midColor: p.mid_color,
        endColor: p.end_color,
      };
      startRef.current = performance.now() - alreadyElapsed;
      rafRef.current = window.requestAnimationFrame(tick);
    };

    api
      .getKickoffAlert()
      .then((initial) => {
        if (initial.active) {
          applyPayload(initial);
        }
      })
      .catch(() => {});

    const unlisten = listen<KickoffAlertPayload>("quickrelay://kickoff-alert", (e) => {
      applyPayload(e.payload);
    });

    return () => {
      stopAnim();
      void unlisten.then((f) => f());
    };
  }, []);

  if (!frame) return null;

  return (
    <div
      aria-hidden="true"
      style={{
        position: "fixed",
        inset: 0,
        pointerEvents: "none",
        border: `${frame.borderPx}px solid ${frame.color}`,
        boxShadow: `inset 0 0 ${frame.spreadPx}px ${frame.color}`,
        opacity: frame.alpha,
        boxSizing: "border-box",
      }}
    />
  );
}
