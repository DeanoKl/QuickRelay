export interface VignetteFrame {
  color: string;
  alpha: number;
  spreadPx: number;
  borderPx: number;
}

export interface VignetteStyleOptions {
  durationMs?: number;
  beatHz?: number;
  intensity?: number;
  thickness?: number;
  startColor?: string;
  midColor?: string;
  endColor?: string;
}

const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
const clamp01 = (v: number) => Math.max(0, Math.min(1, v));

function parseHexRgb(hex: string | undefined, fallback: [number, number, number]): [number, number, number] {
  if (!hex) return fallback;
  const clean = hex.trim().replace(/^#/, "");
  if (!/^[0-9a-fA-F]{6}$/.test(clean)) return fallback;
  return [
    parseInt(clean.slice(0, 2), 16),
    parseInt(clean.slice(2, 4), 16),
    parseInt(clean.slice(4, 6), 16),
  ];
}

/**
 * Computes the color progression, beat pulse, and inset vignette prominence
 * for a tabbed-out kickoff alert at `elapsedMs` of `durationMs`.
 */
export function computeVignetteFrame(
  elapsedMs: number,
  options: VignetteStyleOptions | number = {}
): VignetteFrame {
  const opts: VignetteStyleOptions =
    typeof options === "number" ? { durationMs: options } : options;

  const safeDur = Math.max(1, opts.durationMs ?? 3500);
  const beatHz = Math.max(0.25, opts.beatHz ?? 1.0);
  const intensity = Math.max(0.2, opts.intensity ?? 1.0);
  const thickness = Math.max(0.4, opts.thickness ?? 1.0);

  const [sr, sg, sb] = parseHexRgb(opts.startColor, [250, 204, 21]);
  const [mr, mg, mb] = parseHexRgb(opts.midColor, [249, 115, 22]);
  const [er, eg, eb] = parseHexRgb(opts.endColor, [239, 68, 68]);

  const progress = clamp01(elapsedMs / safeDur);

  let r: number;
  let g: number;
  let b: number;
  if (progress < 0.5) {
    const t = progress * 2;
    r = Math.round(lerp(sr, mr, t));
    g = Math.round(lerp(sg, mg, t));
    b = Math.round(lerp(sb, mb, t));
  } else {
    const t = (progress - 0.5) * 2;
    r = Math.round(lerp(mr, er, t));
    g = Math.round(lerp(mg, eg, t));
    b = Math.round(lerp(mb, eb, t));
  }

  const periodMs = 1000 / beatHz;
  const beatPhase = (elapsedMs % periodMs) / periodMs;
  const beat = Math.pow(1 - beatPhase, 1.8);

  const baseAlpha = lerp(0.28, 0.58, progress) * intensity;
  const alpha = clamp01(baseAlpha + beat * lerp(0.22, 0.38, progress) * intensity);
  const spreadPx = Math.round(
    (lerp(28, 86, progress) + beat * lerp(14, 34, progress)) * thickness
  );
  const borderPx = Math.round((lerp(2, 6, progress) + beat * 2) * thickness);

  return {
    color: `rgb(${r}, ${g}, ${b})`,
    alpha,
    spreadPx,
    borderPx,
  };
}
