import type { AppearanceSettings } from "../types";

export interface ThemePresetMeta {
  id: string;
  label: string;
  bg: string;
  panel: string;
  defaultAccent: string;
}

export const THEME_PRESETS: ThemePresetMeta[] = [
  { id: "tactical-dark", label: "Tactical Dark", bg: "#0e1116", panel: "#161b22", defaultAccent: "#22d3ee" },
  { id: "obsidian-neon", label: "Obsidian Neon", bg: "#07080d", panel: "#0f111a", defaultAccent: "#a855f7" },
  { id: "rocket-pitch", label: "Rocket Pitch", bg: "#0b1220", panel: "#111b2e", defaultAccent: "#3b82f6" },
  { id: "midnight-emerald", label: "Midnight Emerald", bg: "#091310", panel: "#0f1d18", defaultAccent: "#10b981" },
  { id: "warm-graphite", label: "Warm Graphite", bg: "#141210", panel: "#1d1a17", defaultAccent: "#f97316" },
  { id: "cyber-crimson", label: "Cyber Crimson", bg: "#120b0e", panel: "#1b1116", defaultAccent: "#f43f5e" },
  { id: "arctic-frost", label: "Arctic Frost", bg: "#edf2f7", panel: "#f8fafc", defaultAccent: "#0284c7" },
  { id: "clean-light", label: "Clean Light", bg: "#f6f8fa", panel: "#ffffff", defaultAccent: "#0891b2" },
];

export const ACCENT_SWATCHES = [
  { name: "Cyan", hex: "#22d3ee" },
  { name: "RL Blue", hex: "#3b82f6" },
  { name: "RL Orange", hex: "#f97316" },
  { name: "Emerald", hex: "#10b981" },
  { name: "Violet", hex: "#a855f7" },
  { name: "Rose", hex: "#f43f5e" },
  { name: "Amber", hex: "#f59e0b" },
];

export function hexToRgba(hex: string, alpha: number): string {
  const clean = hex.replace("#", "").trim();
  if (!/^[0-9a-fA-F]{6}$/.test(clean)) {
    return `rgba(34, 211, 238, ${alpha})`;
  }
  const r = parseInt(clean.slice(0, 2), 16);
  const g = parseInt(clean.slice(2, 4), 16);
  const b = parseInt(clean.slice(4, 6), 16);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

export function computeContrastInk(hex: string): string {
  const clean = hex.replace("#", "").trim();
  if (!/^[0-9a-fA-F]{6}$/.test(clean)) return "#091016";
  const r = parseInt(clean.slice(0, 2), 16) / 255;
  const g = parseInt(clean.slice(2, 4), 16) / 255;
  const b = parseInt(clean.slice(4, 6), 16) / 255;
  const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return lum > 0.55 ? "#091016" : "#f8fafc";
}

export function applyAppearance(appearance?: AppearanceSettings): void {
  if (typeof document === "undefined" || !appearance) return;
  const root = document.documentElement;
  root.setAttribute("data-theme", appearance.preset || "tactical-dark");
  root.setAttribute("data-surface", appearance.surface_style || "elevated");

  const accent = /^#[0-9a-fA-F]{6}$/.test(appearance.accent_color)
    ? appearance.accent_color
    : "#22d3ee";
  root.style.setProperty("--accent-cyan", accent);
  root.style.setProperty("--accent-cyan-dim", hexToRgba(accent, 0.14));
  root.style.setProperty("--accent-ink", computeContrastInk(accent));

  const isHex = (v?: string): v is string => Boolean(v && /^#[0-9a-fA-F]{6}$/.test(v));

  if (isHex(appearance.custom_bg_color)) {
    root.style.setProperty("--bg-canvas", appearance.custom_bg_color);
  } else {
    root.style.removeProperty("--bg-canvas");
  }

  if (isHex(appearance.custom_panel_color)) {
    root.style.setProperty("--bg-panel", appearance.custom_panel_color);
  } else {
    root.style.removeProperty("--bg-panel");
  }

  if (isHex(appearance.custom_text_color)) {
    root.style.setProperty("--text-primary", appearance.custom_text_color);
  } else {
    root.style.removeProperty("--text-primary");
  }

  const panelOpacity = appearance.panel_opacity ?? 1;
  if (panelOpacity < 0.99) {
    const basePanel = isHex(appearance.custom_panel_color)
      ? appearance.custom_panel_color
      : getComputedStyle(root).getPropertyValue("--bg-panel").trim() || "#161b22";
    root.style.setProperty("--bg-panel-alpha", hexToRgba(basePanel, panelOpacity));
  } else {
    root.style.removeProperty("--bg-panel-alpha");
  }

  if (appearance.bg_media_type === "image" && appearance.bg_media_path) {
    root.style.removeProperty("--custom-bg-image");
    root.style.setProperty("--custom-bg-opacity", String(appearance.bg_image_opacity ?? 0.25));
    root.style.setProperty("--custom-bg-blur", `${appearance.bg_image_blur ?? 0}px`);
  } else if (appearance.bg_image_url) {
    root.style.setProperty("--custom-bg-image", `url("${appearance.bg_image_url}")`);
    root.style.setProperty("--custom-bg-opacity", String(appearance.bg_image_opacity ?? 0.25));
    root.style.setProperty("--custom-bg-blur", `${appearance.bg_image_blur ?? 0}px`);
  } else {
    root.style.removeProperty("--custom-bg-image");
    root.style.setProperty("--custom-bg-opacity", String(appearance.bg_image_opacity ?? 0.25));
    root.style.setProperty("--custom-bg-blur", `${appearance.bg_image_blur ?? 0}px`);
  }

  const [sm, md] =
    appearance.corner_style === "sharp"
      ? ["2px", "3px"]
      : appearance.corner_style === "rounded"
      ? ["8px", "12px"]
      : ["4px", "6px"];
  root.style.setProperty("--radius-sm", sm);
  root.style.setProperty("--radius-md", md);

  const fontSize = Math.min(16, Math.max(11, appearance.font_size || 13));
  document.body.style.fontSize = `${fontSize}px`;
}
