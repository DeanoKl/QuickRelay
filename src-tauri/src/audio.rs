//! In-game audio feedback and the "mic is open" loopback meter.
//!
//! While the game owns the screen the QuickRelay window is hidden or invisible, so window-rendered
//! chimes go unheard. This module renders the same built-in chimes to a small in-memory WAV and plays
//! them through `PlaySound` on a short-lived thread. The loopback meter compares the default output
//! device's render stream against its capture stream; when it carries real audio, the user's open mic
//! is almost certainly sending game sound to their teammates.

use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use tauri::{AppHandle, Emitter};

use crate::models::{ChimeKind, SoundSettings};

pub const CHIME_FADE_IN_S: f32 = 0.012;
pub const CHIME_NOTE_GAIN: f32 = 0.22;
pub const CHIME_HARMONIC_GAIN: f32 = 0.22;
pub const CHIME_RELEASE_S: f32 = 0.02;

/// (frequency Hz, start offset in seconds, duration in seconds). Must match `src/shared/chimes.ts`.
pub fn chime_notes(kind: ChimeKind) -> &'static [(f32, f32, f32)] {
    match kind {
        ChimeKind::SecondaryMenu => &[(587.33, 0.0, 0.11), (880.0, 0.055, 0.14)],
        ChimeKind::AppEnabled => &[(523.25, 0.0, 0.1), (659.25, 0.055, 0.11), (783.99, 0.11, 0.16)],
        ChimeKind::AppDisabled => &[(523.25, 0.0, 0.1), (392.0, 0.06, 0.15)],
        ChimeKind::ChannelPublic => &[(659.25, 0.0, 0.13)],
        ChimeKind::ChannelTeam => &[(783.99, 0.0, 0.13)],
        ChimeKind::ChannelParty => &[(880.0, 0.0, 0.13)],
        ChimeKind::PresetSwitch => &[(523.25, 0.0, 0.09), (783.99, 0.05, 0.15)],
    }
}

/// Master times per-event volume, clamped to 0..=1. Mirrors `effectiveChimeGain` in TypeScript.
pub fn effective_gain(master: f32, channel: f32) -> f32 {
    let product = master * channel;
    if product.is_nan() {
        0.0
    } else {
        product.clamp(0.0, 1.0)
    }
}

/// Renders the built-in chime to 16-bit mono PCM at `sample_rate`.
///
/// Each note is a sine at `freq` plus a triangle at `2 * freq` (gain [`CHIME_HARMONIC_GAIN`]). The mix
/// fades in over [`CHIME_FADE_IN_S`] to [`CHIME_NOTE_GAIN`] times `gain`, then decays to silence by the
/// end of the note, matching the WebAudio envelope.
pub fn render_chime(kind: ChimeKind, gain: f32, sample_rate: u32) -> Vec<i16> {
    let notes = chime_notes(kind);
    let end_s = notes
        .iter()
        .map(|(_, delay, dur)| delay + dur)
        .fold(0.0f32, f32::max)
        + CHIME_RELEASE_S;
    let total = (end_s * sample_rate as f32).ceil() as usize;
    let mut mix = vec![0.0f32; total];

    for &(freq, delay, dur) in notes {
        let start = (delay * sample_rate as f32) as usize;
        let len = (dur * sample_rate as f32) as usize;
        for i in 0..len {
            let t = i as f32 / sample_rate as f32;
            let phase = 2.0 * PI * freq * t;
            let sine = phase.sin();
            // Triangle wave from the sine phase: (2 / PI) * asin(sin(x)).
            let triangle = (2.0 / PI) * sine.sin().asin();
            let tone = sine + CHIME_HARMONIC_GAIN * triangle;

            let envelope = if t < CHIME_FADE_IN_S {
                t / CHIME_FADE_IN_S
            } else {
                let k = (t - CHIME_FADE_IN_S) / (dur - CHIME_FADE_IN_S).max(f32::EPSILON);
                (1.0 - k).max(0.0).powf(3.0)
            };
            if let Some(slot) = mix.get_mut(start + i) {
                *slot += tone * envelope * CHIME_NOTE_GAIN * gain;
            }
        }
    }

    mix.iter()
        .map(|s| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)
        .collect()
}

/// Wraps 16-bit mono PCM in a minimal RIFF/WAVE container (44-byte header, no extra chunks).
pub fn wav_bytes(samples: &[i16], sample_rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// Plays a rendered chime on a detached thread so the input loop is never blocked by audio.
pub fn play_chime_async(kind: ChimeKind, gain: f32) {
    if gain <= 0.001 {
        return;
    }
    std::thread::spawn(move || {
        #[cfg(windows)]
        {
            use windows::core::PCWSTR;
            use windows::Win32::Media::Audio::{PlaySoundW, SND_MEMORY, SND_NODEFAULT, SND_SYSTEM};

            let wav = wav_bytes(&render_chime(kind, gain, 48_000), 48_000);
            unsafe {
                let _ = PlaySoundW(
                    PCWSTR(wav.as_ptr() as *const u16),
                    None,
                    SND_MEMORY | SND_NODEFAULT | SND_SYSTEM,
                );
            }
        }
        #[cfg(not(windows))]
        {
            let _ = kind;
        }
    });
}

/// Plays whatever is configured for `kind`. Custom sound files are served by the window's WebAudio
/// path (already decoded and cached there), so only enabled built-in chimes are mixed here.
fn play_for_event(kind: ChimeKind, settings: &SoundSettings, allow_custom: bool) {
    let cfg = match kind {
        ChimeKind::SecondaryMenu => &settings.secondary_menu,
        ChimeKind::AppEnabled => &settings.app_enabled,
        ChimeKind::AppDisabled => &settings.app_disabled,
        ChimeKind::ChannelPublic => &settings.public_channel,
        ChimeKind::ChannelTeam => &settings.team_channel,
        ChimeKind::ChannelParty => &settings.party_channel,
        ChimeKind::PresetSwitch => &settings.preset_switch,
    };
    if !cfg.enabled {
        return;
    }
    if !allow_custom && !cfg.custom_path.is_empty() {
        return;
    }
    play_chime_async(kind, effective_gain(settings.master_volume, cfg.volume));
}

/// Native chime for backend actions (controller triggers and the tray menu), which may run while the
/// main window is hidden behind the game.
pub fn play_native_chime(kind: ChimeKind, settings: &SoundSettings) {
    play_for_event(kind, settings, false);
}

// ---------------------------------------------------------------------------------------------
// Loopback level meter ("open mic" detection for push-to-talk users)
// ---------------------------------------------------------------------------------------------

/// Below this peak the render stream is treated as silent (roughly -50 dBFS).
pub const DEFAULT_SILENCE_THRESHOLD: f32 = 0.003;
const LOOPBACK_POLL_MS: u64 = 40;
const LOOPBACK_WINDOW_MS: u64 = 250;
const LOOPBACK_DECAY: f32 = 0.97;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct LoopbackPayload {
    pub playing: bool,
    pub level: f32,
}

/// Decides whether the loopback signal should be reported as "playing". Stays active for a short
/// window after the last loud poll, so gaps between sounds do not make the indicator flicker.
pub struct LoopbackGate {
    window_polls: u32,
    remaining: u32,
    level: f32,
}

impl LoopbackGate {
    pub fn new(window_ms: u64) -> Self {
        Self {
            window_polls: (window_ms / LOOPBACK_POLL_MS).max(1) as u32,
            remaining: 0,
            level: 0.0,
        }
    }

    /// Feeds one poll's peak amplitude; returns whether playback is considered active.
    pub fn update(&mut self, peak: f32, threshold: f32) -> bool {
        if peak >= threshold {
            self.remaining = self.window_polls;
        } else {
            self.remaining = self.remaining.saturating_sub(1);
        }
        self.level = self.level * LOOPBACK_DECAY + peak.max(0.0);
        if self.remaining == 0 {
            self.level = 0.0;
        }
        self.remaining > 0
    }

    pub fn level(&self) -> f32 {
        self.level.min(1.0)
    }
}

pub struct LoopbackState {
    pub enabled: Arc<AtomicBool>,
    pub threshold: Arc<Mutex<f32>>,
    pub last: Mutex<Option<bool>>,
}

impl Default for LoopbackState {
    fn default() -> Self {
        Self {
            enabled: Arc::new(AtomicBool::new(false)),
            threshold: Arc::new(Mutex::new(DEFAULT_SILENCE_THRESHOLD)),
            last: Mutex::new(None),
        }
    }
}

pub fn set_loopback_enabled(state: &LoopbackState, enabled: bool) {
    state.enabled.store(enabled, Ordering::Relaxed);
    if let Ok(mut last) = state.last.lock() {
        *last = None;
    }
}

pub fn set_loopback_threshold(state: &LoopbackState, threshold: f32) {
    if let Ok(mut t) = state.threshold.lock() {
        *t = threshold.clamp(0.0001, 0.5);
    }
}

#[cfg(windows)]
mod capture {
    use windows::Win32::Media::Audio::{
        eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator,
        AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    /// Initializes a loopback capture client on the default render device. The shared-mode mix format
    /// of the endpoint is always 32-bit float.
    pub fn init_capture() -> Option<IAudioCaptureClient> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None).ok()?;
            let format = client.GetMixFormat().ok()?;
            let result = client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK,
                1_000_000, // 100 ms, in 100 ns units
                0,
                format,
                None,
            );
            let _ = format;
            result.ok()?;
            let capture: IAudioCaptureClient = client.GetService().ok()?;
            client.Start().ok()?;
            Some(capture)
        }
    }

    fn peak_of_float_frames(data: &[u8], channels: usize) -> f32 {
        let mut peak = 0.0f32;
        for frame in data.chunks_exact(channels * 4) {
            for ch in 0..channels {
                let off = ch * 4;
                let v = f32::from_le_bytes([frame[off], frame[off + 1], frame[off + 2], frame[off + 3]]);
                peak = peak.max(v.abs());
            }
        }
        peak
    }

    /// Drains every available packet and returns the loudest sample, assumed to be stereo float.
    pub fn drain_peak(capture: &IAudioCaptureClient) -> f32 {
        let mut peak = 0.0f32;
        unsafe {
            loop {
                let mut buffer: *mut u8 = std::ptr::null_mut();
                let mut frames = 0u32;
                let mut flags = 0u32;
                if capture
                    .GetBuffer(&mut buffer, &mut frames, &mut flags, None, None)
                    .is_err()
                    || frames == 0
                {
                    if frames > 0 {
                        let _ = capture.ReleaseBuffer(frames);
                    }
                    break;
                }
                if flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) == 0 && !buffer.is_null() {
                    let bytes = std::slice::from_raw_parts(buffer, frames as usize * 2 * 4);
                    peak = peak.max(peak_of_float_frames(bytes, 2));
                }
                let _ = capture.ReleaseBuffer(frames);
            }
        }
        peak
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn peak_reads_loudest_interleaved_sample() {
            let mut data = Vec::new();
            for (l, r) in [(0.1f32, -0.2f32), (0.7, 0.05), (0.0, -0.9)] {
                data.extend_from_slice(&l.to_le_bytes());
                data.extend_from_slice(&r.to_le_bytes());
            }
            assert!((peak_of_float_frames(&data, 2) - 0.9).abs() < 1e-6);
            assert_eq!(peak_of_float_frames(&[], 2), 0.0);
        }
    }
}

/// Polls the default output device's loopback stream and emits `quickrelay://loopback-level`
/// whenever the playing state flips. Runs for the lifetime of the app.
fn spawn_loopback_monitor(app: AppHandle, state: Arc<LoopbackState>) {
    std::thread::spawn(move || {
        let mut gate = LoopbackGate::new(LOOPBACK_WINDOW_MS);
        #[cfg(windows)]
        let mut capture: Option<windows::Win32::Media::Audio::IAudioCaptureClient> = None;

        loop {
            if !state.enabled.load(Ordering::Relaxed) {
                #[cfg(windows)]
                {
                    capture = None;
                }
                if let Ok(mut last) = state.last.lock() {
                    *last = None;
                }
                std::thread::sleep(Duration::from_millis(250));
                continue;
            }

            #[cfg(windows)]
            {
                if capture.is_none() {
                    capture = capture::init_capture();
                }
                let peak = capture.as_ref().map(capture::drain_peak).unwrap_or(0.0);
                let threshold = state
                    .threshold
                    .lock()
                    .map(|t| *t)
                    .unwrap_or(DEFAULT_SILENCE_THRESHOLD);
                let playing = gate.update(peak, threshold);
                let changed = state
                    .last
                    .lock()
                    .map(|mut last| {
                        let changed = *last != Some(playing);
                        *last = Some(playing);
                        changed
                    })
                    .unwrap_or(false);
                if changed {
                    let _ = app.emit(
                        "quickrelay://loopback-level",
                        LoopbackPayload {
                            playing,
                            level: gate.level(),
                        },
                    );
                }
            }

            std::thread::sleep(Duration::from_millis(LOOPBACK_POLL_MS));
        }
    });
}

/// Starts the monitor thread exactly once.
pub fn ensure_loopback_monitor(app: &AppHandle, state: Arc<LoopbackState>) {
    static STARTED: OnceLock<()> = OnceLock::new();
    STARTED.get_or_init(|| spawn_loopback_monitor(app.clone(), state));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_is_length_of_longest_note_and_bounded() {
        let samples = render_chime(ChimeKind::AppEnabled, 0.8, 48_000);
        let expected = ((0.11 + 0.16) + CHIME_RELEASE_S) * 48_000.0;
        assert!((samples.len() as f32 - expected).abs() <= 2.0);
        assert!(samples.iter().any(|s| s.abs() > 1000), "chime should be audible");
    }

    #[test]
    fn zero_gain_renders_silence() {
        let samples = render_chime(ChimeKind::SecondaryMenu, 0.0, 48_000);
        assert!(samples.iter().all(|s| *s == 0));
    }

    #[test]
    fn effective_gain_is_clamped() {
        assert_eq!(effective_gain(2.0, 2.0), 1.0);
        assert_eq!(effective_gain(-1.0, 0.5), 0.0);
        assert!((effective_gain(0.5, 0.5) - 0.25).abs() < f32::EPSILON);
    }

    #[test]
    fn wav_header_describes_mono_pcm() {
        let wav = wav_bytes(&[0, 1, -1], 48_000);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 48_000);
        assert_eq!(u16::from_le_bytes(wav[22..24].try_into().unwrap()), 1, "mono");
        assert_eq!(u32::from_le_bytes(wav[40..44].try_into().unwrap()), 6);
        assert_eq!(wav.len(), 44 + 6);
    }

    /// Parses `{ freq: 587.33, delay: 0, dur: 0.11 }` entries out of `src/shared/chimes.ts`.
    fn parse_ts_notes(source: &str, kind: &str) -> Vec<(f32, f32, f32)> {
        let start = source.find(&format!("  {kind}: [")).expect("chime kind in TS");
        let block = &source[start..];
        let end = block.find(']').expect("closing bracket");
        let block = &block[..end];
        let num = |s: &str, key: &str| -> f32 {
            let at = s.find(&format!("{key}:")).expect("field") + key.len() + 1;
            let rest = &s[at..];
            let stop = rest.find([',', '}']).unwrap_or(rest.len());
            rest[..stop].trim().parse().expect("number")
        };
        block
            .split("{")
            .skip(1)
            .map(|entry| (num(entry, "freq"), num(entry, "delay"), num(entry, "dur")))
            .collect()
    }

    #[test]
    fn rust_chime_table_matches_typescript() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/shared/chimes.ts");
        let Ok(source) = std::fs::read_to_string(path) else {
            panic!("could not read {path}; the two chime tables must stay in sync");
        };
        let kinds = [
            (ChimeKind::SecondaryMenu, "SecondaryMenu"),
            (ChimeKind::AppEnabled, "AppEnabled"),
            (ChimeKind::AppDisabled, "AppDisabled"),
            (ChimeKind::ChannelPublic, "ChannelPublic"),
            (ChimeKind::ChannelTeam, "ChannelTeam"),
            (ChimeKind::ChannelParty, "ChannelParty"),
            (ChimeKind::PresetSwitch, "PresetSwitch"),
        ];
        for (kind, name) in kinds {
            let rust = chime_notes(kind);
            let ts = parse_ts_notes(&source, name);
            assert_eq!(rust.len(), ts.len(), "{name} note count differs");
            for (r, t) in rust.iter().zip(ts.iter()) {
                assert!((r.0 - t.0).abs() < 0.01, "{name} freq {r:?} vs {t:?}");
                assert!((r.1 - t.1).abs() < 0.001, "{name} delay {r:?} vs {t:?}");
                assert!((r.2 - t.2).abs() < 0.001, "{name} dur {r:?} vs {t:?}");
            }
        }
    }

    #[test]
    fn gate_holds_until_window_expires() {
        let mut gate = LoopbackGate::new(200); // 5 polls
        assert!(!gate.update(0.0, 0.01));
        assert!(gate.update(0.5, 0.01));
        for _ in 0..4 {
            assert!(gate.update(0.0, 0.01));
        }
        assert!(!gate.update(0.0, 0.01));
    }
}
