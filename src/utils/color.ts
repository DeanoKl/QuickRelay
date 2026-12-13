/** Color conversions shared by the theme color picker. All hex strings are `#rrggbb`. */

export type Hsv = { h: number; s: number; v: number };
export type Rgb = { r: number; g: number; b: number };

const HEX_RE = /^#[0-9a-fA-F]{6}$/;
const HEX_DRAFT_RE = /^[0-9a-fA-F]{0,6}$/;

export function isHexColor(value: string): boolean {
  return HEX_RE.test(value);
}

/** Turns user input like `3b82f6`, `#3B82F6`, or `#abc` into `#rrggbb`, or null if unusable. */
export function normalizeHexDraft(raw: string): string | null {
  const body = raw.trim().replace(/^#/, "");
  if (HEX_DRAFT_RE.test(body) && body.length === 6) return `#${body.toLowerCase()}`;
  if (/^[0-9a-fA-F]{3}$/.test(body)) {
    const [r, g, b] = body.toLowerCase();
    return `#${r}${r}${g}${g}${b}${b}`;
  }
  return null;
}

export function hexToRgb(hex: string): Rgb {
  const clean = isHexColor(hex) ? hex.slice(1) : "000000";
  return {
    r: parseInt(clean.slice(0, 2), 16),
    g: parseInt(clean.slice(2, 4), 16),
    b: parseInt(clean.slice(4, 6), 16),
  };
}

export function rgbToHex({ r, g, b }: Rgb): string {
  const to = (n: number) =>
    Math.max(0, Math.min(255, Math.round(n))).toString(16).padStart(2, "0");
  return `#${to(r)}${to(g)}${to(b)}`;
}

export function hexToHsv(hex: string): Hsv {
  const { r, g, b } = hexToRgb(hex);
  const rn = r / 255;
  const gn = g / 255;
  const bn = b / 255;
  const max = Math.max(rn, gn, bn);
  const min = Math.min(rn, gn, bn);
  const d = max - min;

  let h = 0;
  if (d !== 0) {
    if (max === rn) h = ((gn - bn) / d) % 6;
    else if (max === gn) h = (bn - rn) / d + 2;
    else h = (rn - gn) / d + 4;
    h *= 60;
    if (h < 0) h += 360;
  }
  return { h, s: max === 0 ? 0 : d / max, v: max };
}

export function hsvToHex({ h, s, v }: Hsv): string {
  const hue = ((h % 360) + 360) % 360;
  const sat = Math.max(0, Math.min(1, s));
  const val = Math.max(0, Math.min(1, v));
  const f = (n: number) => {
    const k = (n + hue / 60) % 6;
    return val - val * sat * Math.max(0, Math.min(k, 4 - k, 1));
  };
  return rgbToHex({ r: f(5) * 255, g: f(3) * 255, b: f(1) * 255 });
}

/** WCAG relative luminance, used to pick readable ink on top of a color. */
export function relativeLuminance(hex: string): number {
  const channel = (c: number) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  const { r, g, b } = hexToRgb(hex);
  return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
}

export function contrastRatio(a: string, b: string): number {
  const la = relativeLuminance(a);
  const lb = relativeLuminance(b);
  const light = Math.max(la, lb);
  const dark = Math.min(la, lb);
  return (light + 0.05) / (dark + 0.05);
}
