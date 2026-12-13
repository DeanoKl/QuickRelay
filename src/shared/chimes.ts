import { convertFileSrc } from "@tauri-apps/api/core";
import type { ChimeKind, SoundSettings } from "../types";

export interface ChimeNote {
  freq: number;
  delay: number;
  dur: number;
}

/**
 * Built-in chime definitions. The Rust mixer (`src-tauri/src/audio.rs`) renders the same notes through
 * the Core Audio mix format, so re-running `npm test` against `audio.rs` keeps the two copies aligned.
 */
export const CHIME_NOTES: Record<ChimeKind, ChimeNote[]> = {
  SecondaryMenu: [
    { freq: 587.33, delay: 0, dur: 0.11 },
    { freq: 880.0, delay: 0.055, dur: 0.14 },
  ],
  AppEnabled: [
    { freq: 523.25, delay: 0, dur: 0.1 },
    { freq: 659.25, delay: 0.055, dur: 0.11 },
    { freq: 783.99, delay: 0.11, dur: 0.16 },
  ],
  AppDisabled: [
    { freq: 523.25, delay: 0, dur: 0.1 },
    { freq: 392.0, delay: 0.06, dur: 0.15 },
  ],
  ChannelPublic: [{ freq: 659.25, delay: 0, dur: 0.13 }],
  ChannelTeam: [{ freq: 783.99, delay: 0, dur: 0.13 }],
  ChannelParty: [{ freq: 880.0, delay: 0, dur: 0.13 }],
  PresetSwitch: [
    { freq: 523.25, delay: 0, dur: 0.09 },
    { freq: 783.99, delay: 0.05, dur: 0.15 },
  ],
};

/** Requested peak amplitude of one note, before the user's volume settings. */
export const CHIME_NOTE_GAIN = 0.22;
export const CHIME_HARMONIC_GAIN = 0.22;
export const CHIME_FADE_IN_S = 0.012;

function getChannelConfig(kind: ChimeKind, sounds: SoundSettings) {
  switch (kind) {
    case "SecondaryMenu":
      return sounds.secondary_menu;
    case "AppEnabled":
      return sounds.app_enabled;
    case "AppDisabled":
      return sounds.app_disabled;
    case "ChannelPublic":
      return sounds.public_channel;
    case "ChannelTeam":
      return sounds.team_channel;
    case "ChannelParty":
      return sounds.party_channel;
    case "PresetSwitch":
      return sounds.preset_switch;
  }
}

/** Master times per-event gain, clamped to a playable range. Mirrors `audio::effective_gain` in Rust. */
export function effectiveChimeGain(master: number, channel: number): number {
  return Math.max(0, Math.min(1, master * channel));
}

function getCtx(): AudioContext | null {
  if (typeof window === "undefined") return null;
  if (!audioCtx) {
    const Ctor =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    if (Ctor) {
      audioCtx = new Ctor();
    }
  }
  return audioCtx;
}

let audioCtx: AudioContext | null = null;

/** Resumes the shared AudioContext once after any user gesture so WebAudio output is permitted. */
let chimeUnlockBound = false;
export function primeChimeAudio(): void {
  if (chimeUnlockBound || typeof window === "undefined") return;
  chimeUnlockBound = true;
  const unlock = () => {
    const ctx = getCtx();
    if (ctx && ctx.state === "suspended") {
      void ctx.resume();
    }
  };
  window.addEventListener("pointerdown", unlock, { once: true, capture: true });
  window.addEventListener("keydown", unlock, { once: true, capture: true });
}

export function playChime(kind: ChimeKind, sounds: SoundSettings, force = false): void {
  const cfg = getChannelConfig(kind, sounds);
  if (!cfg) return;
  if (!force && !cfg.enabled) return;

  const gainLevel = effectiveChimeGain(sounds.master_volume, cfg.volume);
  if (gainLevel <= 0.001) return;

  if (cfg.custom_path) {
    try {
      const audio = new Audio(convertFileSrc(cfg.custom_path));
      audio.volume = gainLevel;
      void audio.play().catch(() => {});
      return;
    } catch {
      // Fall back to built-in synth if custom file fails.
    }
  }

  const ctx = getCtx();
  if (!ctx) return;
  if (ctx.state === "suspended") {
    void ctx.resume();
  }

  const notes = CHIME_NOTES[kind];
  const now = ctx.currentTime;

  notes.forEach(({ freq, delay, dur }) => {
    const start = now + delay;

    // Warm fundamental sine + gentle octave harmonic overtone
    const osc1 = ctx.createOscillator();
    const osc2 = ctx.createOscillator();
    const gain = ctx.createGain();
    const harmonicGain = ctx.createGain();

    osc1.type = "sine";
    osc1.frequency.setValueAtTime(freq, start);

    osc2.type = "triangle";
    osc2.frequency.setValueAtTime(freq * 2, start);
    harmonicGain.gain.setValueAtTime(CHIME_HARMONIC_GAIN, start);

    gain.gain.setValueAtTime(0.0001, start);
    gain.gain.linearRampToValueAtTime(gainLevel * CHIME_NOTE_GAIN, start + CHIME_FADE_IN_S);
    gain.gain.exponentialRampToValueAtTime(0.0001, start + dur);

    osc1.connect(gain);
    osc2.connect(harmonicGain);
    harmonicGain.connect(gain);
    gain.connect(ctx.destination);

    osc1.start(start);
    osc2.start(start);
    osc1.stop(start + dur + 0.02);
    osc2.stop(start + dur + 0.02);
  });
}
