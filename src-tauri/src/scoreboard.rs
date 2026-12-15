//! Reads the in-game scoreboard from the screen.
//!
//! The score and the match clock are only ever read from pixels: `BitBlt` of the configured screen
//! region, then template matching against the scoreboard's own font. Nothing here touches the
//! game's process, memory or files, and the capture is skipped while the game is not focused.
//!
//! The capture side is Windows-only; the tracker and the matcher are plain Rust so `cargo test`
//! can verify the decisions without a screen.

use crate::models::ScoreboardSettings;
use std::sync::Arc;

/// What the scoreboard shows right now.
///
/// Reserved future stage (`SCOREBOARD_STAGE_NOTE`): once OCR supports player nameplates,
/// `ScoreboardReading` will gain `pub player: Option<String>` to power a `{player}` slot token.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ScoreboardReading {
    pub detected: bool,
    pub score: Option<u32>,
    pub opponent_score: Option<u32>,
    /// Seconds left on the match clock.
    pub clock_secs: Option<u32>,
    /// Sampled `#RRGGBB` team panel color for the left (`score`) side.
    #[serde(default)]
    pub score_color: Option<String>,
    /// Sampled `#RRGGBB` team panel color for the right (`opponent_score`) side.
    #[serde(default)]
    pub opponent_score_color: Option<String>,
}

/// Last good reading, shared with the template expansion and the Options page.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct ScoreboardState {
    pub reading: Option<ScoreboardReading>,
    pub last_error: Option<String>,
}

/// The most recent reading that still looked like a scoreboard, shared with `{score}` / `{clock}`.
///
/// A stale reading is dropped rather than reused, so "GG {score}" never repeats a number from a
/// match that already ended.
static LIVE: std::sync::Mutex<Option<(ScoreboardReading, std::time::Instant)>> =
    std::sync::Mutex::new(None);

/// How long a reading stays usable for tokens. Matches the settings default.
pub const DEFAULT_STALE_AFTER_MS: u64 = 5_000;

/// Recorded reading, kept behind a helper so tests can clear it.
pub fn clear_live() {
    if let Ok(mut slot) = LIVE.lock() {
        *slot = None;
    }
}

/// Records a reading for the template expansion to pick up.
pub fn publish(reading: ScoreboardReading) {
    if let Ok(mut slot) = LIVE.lock() {
        *slot = Some((reading, std::time::Instant::now()));
    }
}

/// The reading tokens may use, or `None` when the scoreboard is not being read or went quiet.
pub fn live_reading() -> Option<ScoreboardReading> {
    let stale = std::time::Duration::from_millis(DEFAULT_STALE_AFTER_MS);
    let slot = LIVE.lock().ok().and_then(|slot| slot.as_ref().cloned());
    match slot {
        Some((reading, at)) if reading.detected && at.elapsed() < stale => Some(reading),
        _ => None,
    }
}

/// What the Options page shows: the last reading plus how the last capture went.
pub fn status() -> ScoreboardState {
    let reading = LIVE.lock().ok().and_then(|slot| slot.as_ref().map(|(r, _)| r.clone()));
    let last_error = ERRORS.lock().ok().and_then(|e| e.clone());
    ScoreboardState { reading, last_error }
}

static ERRORS: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn set_error(message: Option<String>) {
    if let Ok(mut slot) = ERRORS.lock() {
        *slot = message;
    }
}

/// Samples the scoreboard until the app exits, following the settings on every tick.
///
/// The capture costs a few milliseconds, so it runs on its own thread at a relaxed rate instead of
/// on the input path: slot sends must never wait for the screen. Emits
/// `quickrelay://scoreboard-updated` with the latest `ScoreboardReading` whenever the reading
/// changes (deduplicated, at most ~4 Hz).
pub fn spawn_sampler(
    app: tauri::AppHandle,
    settings: Arc<std::sync::Mutex<crate::models::ApplicationSettings>>,
) {
    use tauri::Emitter;
    std::thread::spawn(move || {
        let mut tracker = MatchTracker::default();
        let mut last_emitted: Option<ScoreboardReading> = None;
        let mut emit_if_changed = |reading: &ScoreboardReading| {
            if last_emitted.as_ref() != Some(reading) {
                last_emitted = Some(reading.clone());
                let _ = app.emit("quickrelay://scoreboard-updated", reading);
            }
        };
        loop {
            let (config, process_names, kickoff_enabled) = settings
                .lock()
                .map(|g| {
                    let procs = g
                        .game_profiles
                        .iter()
                        .find(|p| p.id == g.active_game_profile_id)
                        .or_else(|| g.game_profiles.first())
                        .map(|p| p.process_names.clone())
                        .unwrap_or_default();
                    (g.scoreboard.clone(), procs, g.kickoff_warning.enabled)
                })
                .unwrap_or_else(|_| (ScoreboardSettings::default(), Vec::new(), true));
            if !config.enabled || config.width <= 0 || config.height <= 0 {
                // Nothing to read: let the tokens fall back to the manual counter.
                set_error(None);
                let blank = ScoreboardReading::default();
                publish(blank.clone());
                emit_if_changed(&blank);
                tracker = MatchTracker::default();
                std::thread::sleep(std::time::Duration::from_millis(500));
                continue;
            }
            #[cfg(windows)]
            {
                let mut wgc_slot: Option<crate::wgc_capture::WgcSession> = None;
                let mut alert_tracker = KickoffAlertTracker::default();
                let mut vignette_until: Option<std::time::Instant> = None;
                // Re-read settings inside the inner Windows loop below.
                let _ = (&config, &process_names, kickoff_enabled);
                loop {
                    let (cfg, procs, kw_cfg, sounds_cfg) = settings
                        .lock()
                        .map(|g| {
                            let procs = g
                                .game_profiles
                                .iter()
                                .find(|p| p.id == g.active_game_profile_id)
                                .or_else(|| g.game_profiles.first())
                                .map(|p| p.process_names.clone())
                                .unwrap_or_default();
                            (
                                g.scoreboard.clone(),
                                procs,
                                g.kickoff_warning.clone(),
                                g.sounds.clone(),
                            )
                        })
                        .unwrap_or_else(|_| {
                            (
                                ScoreboardSettings::default(),
                                Vec::new(),
                                crate::models::KickoffWarningSettings::default(),
                                crate::models::SoundSettings::default(),
                            )
                        });
                    if !cfg.enabled || cfg.width <= 0 || cfg.height <= 0 {
                        drop(wgc_slot.take());
                        if vignette_until.take().is_some() {
                            crate::overlay_win32::clear_kickoff_vignette(&app);
                        }
                        break;
                    }

                    let game_info = crate::sender_win32::find_game_window(&procs);
                    let fg_hwnd = crate::sender_win32::foreground_window_handle();
                    let game_focused = game_info
                        .map(|info| info.hwnd == fg_hwnd)
                        .unwrap_or(false);

                    let captured = if game_focused {
                        wgc_slot = None;
                        read_scoreboard(&cfg)
                    } else if let Some(info) = game_info {
                        if wgc_slot.as_ref().map(|s| s.hwnd()) != Some(info.hwnd) {
                            wgc_slot = crate::wgc_capture::WgcSession::new(info.hwnd);
                        }
                        let wgc_reading = wgc_slot.as_mut().and_then(|session| {
                            let rel_x = cfg.x - info.rect.0;
                            let rel_y = cfg.y - info.rect.1;
                            let (luma, bgra, w, h) =
                                session.capture_frame(rel_x, rel_y, cfg.width, cfg.height)?;
                            Some(read_scoreboard_from_frame(&luma, Some(&bgra), w, h))
                        });
                        wgc_reading.or_else(|| read_scoreboard(&cfg))
                    } else {
                        wgc_slot = None;
                        None
                    };

                    match captured {
                        Some(reading) => {
                            set_error(None);
                            publish(reading.clone());
                            emit_if_changed(&reading);
                            let _ = tracker.observe(&reading);
                            if kw_cfg.enabled
                                && kw_cfg.vignette_enabled
                                && alert_tracker.observe(&reading, game_focused)
                            {
                                if let Some(info) = game_info {
                                    crate::overlay_win32::trigger_kickoff_vignette(
                                        &app,
                                        info.monitor_rect,
                                        &kw_cfg,
                                    );
                                    if kw_cfg.vignette_play_chime {
                                        crate::audio::play_native_chime(
                                            crate::models::ChimeKind::AppEnabled,
                                            &sounds_cfg,
                                        );
                                    }
                                    vignette_until = Some(
                                        std::time::Instant::now()
                                            + std::time::Duration::from_millis(
                                                kw_cfg.vignette_duration_ms + 120,
                                            ),
                                    );
                                }
                            }
                        }
                        None => set_error(Some("Could not capture the scoreboard region".to_string())),
                    }

                    if let Some(until) = vignette_until {
                        if game_focused || std::time::Instant::now() >= until {
                            vignette_until = None;
                            crate::overlay_win32::clear_kickoff_vignette(&app);
                        }
                    }

                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
                continue;
            }
            #[cfg(not(windows))]
            {
                let _ = &mut emit_if_changed;
                set_error(Some("Scoreboard reading is only available on Windows".to_string()));
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
        }
    });
}

/// Goals each side reached in a finished match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchSummary {
    pub blue: u32,
    pub orange: u32,
}

#[derive(Debug, Clone, Copy, Default)]
struct TrackedMatch {
    blue_peak: u32,
    orange_peak: u32,
    /// The clock fell below a minute at some point, so this looked like a real match.
    late_seen: bool,
}

/// Feeds a stream of readings into match start/end decisions.
///
/// A single frame is never trusted: a value only counts once it has been seen
/// [`MatchTracker::CONFIRMATIONS`] times in a row, so one misread digit cannot invent goals.
#[derive(Debug, Default)]
pub struct MatchTracker {
    current: Option<TrackedMatch>,
    pending: Option<(u32, u32, u32)>,
    same_run: u8,
    /// Clock we expect next, used to tell a ticking timer from a new match.
    predicted_clock: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchEvent {
    /// A new match was recognized (kickoff countdown or the first confirmed frame).
    Started,
    /// Same match, the score may have moved.
    Updated,
    /// A previous match finished; the summary holds what each side peaked at.
    Ended(MatchSummary),
}


/// Detects when a match/kickoff starts while the user is tabbed out of the game.
#[derive(Debug, Default)]
pub struct KickoffAlertTracker {
    was_detected: bool,
    absent_ticks: u32,
    last_clock: Option<u32>,
}

impl KickoffAlertTracker {
    /// Minimum consecutive non-detected ticks (~0.5s at 4 Hz) before a re-appearing scoreboard
    /// counts as a fresh kickoff (e.g. after menu or skipped goal replay).
    const MIN_ABSENT_TICKS: u32 = 2;

    pub fn observe(&mut self, reading: &ScoreboardReading, game_focused: bool) -> bool {
        if game_focused {
            self.was_detected = reading.detected;
            self.absent_ticks = 0;
            if reading.detected {
                self.last_clock = reading.clock_secs;
            }
            return false;
        }
        if !reading.detected {
            self.was_detected = false;
            self.absent_ticks = self.absent_ticks.saturating_add(1);
            return false;
        }
        let clock_jumped_up = match (self.last_clock, reading.clock_secs) {
            (Some(prev), Some(curr)) => curr > prev + 2,
            (None, Some(_)) => true,
            _ => false,
        };
        let appeared_after_gap = !self.was_detected && self.absent_ticks >= Self::MIN_ABSENT_TICKS;
        self.was_detected = true;
        self.absent_ticks = 0;
        self.last_clock = reading.clock_secs;
        appeared_after_gap || clock_jumped_up
    }
}

/// A match clock never shows more than this: 5 minutes plus overtime headroom.
pub const MAX_PLAUSIBLE_CLOCK: u32 = 900;

impl MatchTracker {
    const MAX_PLAUSIBLE_SCORE: u32 = 25;
    const CONFIRMATIONS: u8 = 3;

    pub fn observe(&mut self, reading: &ScoreboardReading) -> Option<MatchEvent> {
        let (blue, orange, clock) = match (reading.score, reading.opponent_score, reading.clock_secs) {
            (Some(b), Some(o), Some(c))
                if reading.detected
                    && b <= Self::MAX_PLAUSIBLE_SCORE
                    && o <= Self::MAX_PLAUSIBLE_SCORE
                    && c <= MAX_PLAUSIBLE_CLOCK =>
            {
                (b, o, c)
            }
            _ => {
                self.pending = None;
                self.same_run = 0;
                return None;
            }
        };

        if self.pending == Some((blue, orange, clock)) {
            self.same_run = self.same_run.saturating_add(1);
        } else {
            self.pending = Some((blue, orange, clock));
            self.same_run = 1;
        }
        if self.same_run < Self::CONFIRMATIONS {
            return None;
        }

        let restarted = match (self.current, self.predicted_clock) {
            (None, _) => true,
            (Some(_), Some(predicted)) => clock > predicted,
            (Some(_), None) => false,
        };

        if restarted {
            let ended = self.finish_current();
            self.current = Some(TrackedMatch {
                blue_peak: blue,
                orange_peak: orange,
                late_seen: clock <= 60,
            });
            self.predicted_clock = Some(clock);
            return Some(ended.map_or(MatchEvent::Started, MatchEvent::Ended));
        }

        let played = self.current.get_or_insert_default();
        played.blue_peak = played.blue_peak.max(blue);
        played.orange_peak = played.orange_peak.max(orange);
        played.late_seen |= clock <= 60;
        self.predicted_clock = Some(clock);
        Some(MatchEvent::Updated)
    }

    /// Called when the game goes to the background. A draw in a match that never looked finished
    /// (a lobby preview, a quick alt-tab) is not recorded.
    pub fn leave_game(&mut self) -> Option<MatchSummary> {
        self.pending = None;
        self.same_run = 0;
        self.predicted_clock = None;
        self.finish_current()
    }

    fn finish_current(&mut self) -> Option<MatchSummary> {
        let m = self.current.take()?;
        let summary = MatchSummary {
            blue: m.blue_peak,
            orange: m.orange_peak,
        };
        if summary.blue != summary.orange || m.late_seen {
            Some(summary)
        } else {
            None
        }
    }

    pub fn in_match(&self) -> bool {
        self.current.is_some()
    }
}

// ---------------------------------------------------------------------------
// Digit recognition
// ---------------------------------------------------------------------------

/// How far below the bright plateau a pixel stops counting as background. Anti-aliased stroke edges
/// and JPEG-ish screen noise stay under this; the strokes themselves do not.
pub const INK_GAP: u8 = 12;

/// Width over height of `0:00` on the game's HUD, used to tell the clock apart from the scores.
pub const CLOCK_ASPECT: f32 = 2.8;

/// The clock's colon, as a fraction of a capture (ten-thousandths), measured on real frames.
///
/// A hint rather than a layout: it only picks which of several equally clock-like runs is the
/// clock. The digits are always located by what is drawn.
pub const X_COLON: usize = 4760;

/// How closely a clock digit has to match a segment pattern to be believed.
pub const MIN_MATCH_CONFIDENCE: f32 = 0.86;

/// `t, ur, lr, b, ll, ul, m` — the probe order used by [`read_digit`] and by the tests.
pub const SEGMENTS: [&str; 7] = [
    "top",
    "upper-right",
    "lower-right",
    "bottom",
    "lower-left",
    "upper-left",
    "middle",
];

/// Canonical segment patterns, in the order `t, ur, lr, b, ll, ul, m`.
///
/// The HUD draws plain seven-segment digits as thin strokes: `0` is its six outer segments and
/// `4` lights the middle bar, just like the textbook patterns. The strokes are hollow-looking
/// because each segment is a line, not a filled block.
pub const CLOCK_DIGITS: [(&str, u8); 10] = [
    ("1111110", 0),
    ("0110000", 1),
    ("1101101", 2),
    ("1111001", 3),
    ("0110011", 4),
    ("1011011", 5),
    ("1011111", 6),
    ("1110000", 7),
    ("1111111", 8),
    ("1111011", 9),
];

/// Layout of the clock area, in pixels, measured from a reference frame.
#[derive(Debug, Clone, Copy)]
pub struct ScoreboardLayout {
    /// Distance between the left edges of consecutive clock digits.
    pub pitch: u32,
    /// Glyph height, used to place the bar rows.
    pub digit_height: u32,
}

impl Default for ScoreboardLayout {
    fn default() -> Self {
        Self {
            pitch: 31,
            digit_height: 27,
        }
    }
}

/// A luminance crop plus its dimensions.
#[derive(Debug, Clone, Copy)]
pub struct Crop<'a> {
    pub luma: &'a [u8],
    /// Width of one row in `luma`, which is the crop's own width until it is a window onto a parent.
    pub span: usize,
    /// Top-left of this crop inside `luma`, always `(0, 0)` for a whole frame.
    pub origin: (usize, usize),
    pub width: usize,
    pub height: usize,
}

impl<'a> Crop<'a> {
    /// A crop covering a whole frame of `luma`, top row first.
    pub fn frame(luma: &'a [u8], width: usize, height: usize) -> Self {
        Crop {
            luma,
            span: width,
            origin: (0, 0),
            width,
            height,
        }
    }

    fn at(&self, x: usize, y: usize) -> Option<u8> {
        if x < self.width && y < self.height {
            Some(self.luma[(self.origin.1 + y) * self.span + self.origin.0 + x])
        } else {
            None
        }
    }

    /// Luminance a pixel must exceed to count as a glyph stroke, derived from the pixels themselves.
    ///
    /// A fixed threshold is wrong everywhere. Two captures from this app prove it: one had a
    /// translucent panel at ~42 under strokes at ~58, the other a sky behind strokes at ~62. What
    /// both share is that strokes are the few brightest pixels of the strip they sit in, so the
    /// level is placed a small, fixed step below that bright plateau. A step rather than the midpoint
    /// matters: a huge panel behind the digits would otherwise pull the midpoint up into the rarely
    /// reached antialiasing, and the strokes would vanish along with it.
    pub fn ink_level(&self) -> u8 {
        if self.luma.is_empty() {
            return 12;
        }
        // Where the pixels pile up. The most common level is the background; the next common one
        // that stands clear of it is what the digits are drawn on, whether that is a translucent
        // panel or the scenery behind a see-through HUD. A patch of bright scenery elsewhere in the
        // capture can be brighter than either, which is why the maximum is not consulted: on a real
        // capture the sky reached 90 while the digits never rose above 55.
        let mut histogram = [0u32; 256];
        let stride = (self.luma.len() / 16_384).max(1);
        for v in self.luma.iter().step_by(stride) {
            histogram[*v as usize] += 1;
        }
        let background = (0..256)
            .max_by_key(|v| (histogram[*v], std::cmp::Reverse(*v)))
            .unwrap_or(0) as u8;
        let background_count = histogram[background as usize].max(1);
        // The ink is a small part of the crop, so the second plateau is most of the time not
        // needed, but it has to be the lightest *populated* level rather than a percentage of the
        // background: a digit drawn on a plain field is only a few hundred pixels.
        let tallest = histogram.iter().copied().max().unwrap_or(1).max(1);
        let plateau = (background as usize..256)
            .rfind(|v| histogram[*v] > 0 && histogram[*v] as u64 * 50 >= tallest as u64)
            .map(|v| v as u8);
        match plateau {
            Some(ink) => ink.saturating_sub(2).max(background.saturating_add(2)),
            // A flat crop: nothing is drawn here, so keep the background's own noise out.
            None => {
                let _ = background_count;
                background.saturating_add(8).max(10)
            }
        }
    }

    /// [`Crop::ink_level`] measured inside one box of the crop, for reading a digit next to
    /// brighter scenery.
    pub fn box_ink_level(&self, area: (usize, usize, usize, usize)) -> u8 {
        let (x0, y0, x1, y1) = area;
        let x1 = x1.min(self.width.saturating_sub(1));
        let y1 = y1.min(self.height.saturating_sub(1));
        let mut sample: Vec<u8> = Vec::new();
        for y in y0..=y1 {
            for x in x0..=x1 {
                if let Some(v) = self.at(x, y) {
                    sample.push(v);
                }
            }
        }
        Crop::frame(&sample, x1.saturating_sub(x0) + 1, y1.saturating_sub(y0) + 1).ink_level()
    }

    /// The pixels of a box inside this crop, as a crop of their own with its own origin.
    ///
    /// Borrowed rather than copied, so `at()` resolves coordinates relative to the box.
    pub fn window(&self, x0: usize, y0: usize, x1: usize, y1: usize) -> Crop<'a> {
        let x1 = x1.min(self.width.saturating_sub(1));
        let y1 = y1.min(self.height.saturating_sub(1));
        Crop {
            luma: self.luma,
            width: x1.saturating_sub(x0) + 1,
            height: y1.saturating_sub(y0) + 1,
            origin: (self.origin.0 + x0, self.origin.1 + y0),
            // The row width belongs to the frame, not to the window: a box inside a box still has
            // to be measured along the parent's own rows.
            span: self.span,
        }
    }

    /// Box of everything visible inside `window`, or `None` when that part is blank.
    pub fn content_box_in(
        &self,
        window: (usize, usize, usize, usize),
    ) -> Option<(usize, usize, usize, usize)> {
        let (x0, y0, x1, y1) = window;
        let level = self.ink_level();
        let mut area_: Option<(usize, usize, usize, usize)> = None;
        for y in y0..=y1.min(self.height.saturating_sub(1)) {
            for x in x0..=x1.min(self.width.saturating_sub(1)) {
                if self.at(x, y).map(|v| v > level).unwrap_or(false) {
                    area_ = Some(match area_ {
                        None => (x, y, x, y),
                        Some((a, b, c, d)) => (a.min(x), b.min(y), c.max(x), d.max(y)),
                    });
                }
            }
        }
        area_
    }
}

/// One connected group of ink pixels in a binary mask.
#[derive(Clone, Debug)]
struct Blob {
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
    area: usize,
    /// Pixel indices into the mask this blob came from.
    pixels: Vec<usize>,
}

impl Blob {
    fn width(&self) -> usize {
        self.x1 - self.x0 + 1
    }
    fn height(&self) -> usize {
        self.y1 - self.y0 + 1
    }
    fn center_y(&self) -> f32 {
        (self.y0 + self.y1) as f32 / 2.0
    }
    fn fill(&self) -> f32 {
        self.area as f32 / (self.width() * self.height()) as f32
    }
}

/// Connected 8-neighbour components of `mask`, row-major.
fn find_blobs(mask: &[bool], width: usize, height: usize, min_area: usize) -> Vec<Blob> {
    if width == 0 || height == 0 || mask.len() != width * height {
        return Vec::new();
    }
    let mut seen = vec![false; mask.len()];
    let mut out = Vec::new();
    for start in 0..mask.len() {
        if !mask[start] || seen[start] {
            continue;
        }
        seen[start] = true;
        let mut stack = vec![start];
        let mut pixels = Vec::new();
        let (mut x0, mut y0, mut x1, mut y1) = (width, height, 0usize, 0usize);
        while let Some(index) = stack.pop() {
            let x = index % width;
            let y = index / width;
            pixels.push(index);
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                        continue;
                    }
                    let next = ny as usize * width + nx as usize;
                    if mask[next] && !seen[next] {
                        seen[next] = true;
                        stack.push(next);
                    }
                }
            }
        }
        if pixels.len() >= min_area {
            out.push(Blob {
                x0,
                y0,
                x1,
                y1,
                area: pixels.len(),
                pixels,
            });
        }
    }
    out
}

/// Joins vertically separated pieces of one glyph when their columns overlap.
///
/// A digit with a missing middle stroke (`0`, `7`, `1`) can split into an upper and a lower piece
/// in a strict binary mask. They share the same columns, while neighbouring digits and the colon
/// never do, so merging by column overlap rebuilds whole glyphs without joining adjacent digits.
fn merge_by_column_overlap(mut blobs: Vec<Blob>) -> Vec<Blob> {
    blobs.sort_by_key(|b| (b.x0, b.x1));
    let mut out: Vec<Blob> = Vec::new();
    for b in blobs {
        if let Some(host) = out.iter_mut().find(|m| b.x0 <= m.x1 && m.x0 <= b.x1) {
            host.x0 = host.x0.min(b.x0);
            host.y0 = host.y0.min(b.y0);
            host.x1 = host.x1.max(b.x1);
            host.y1 = host.y1.max(b.y1);
            host.area += b.area;
            host.pixels.extend(b.pixels);
        } else {
            out.push(b);
        }
    }
    out
}

/// Otsu's threshold for a set of luma samples, or `None` for a flat/blank area.
fn otsu_level(samples: &[u8]) -> Option<u8> {
    if samples.is_empty() {
        return None;
    }
    let min = *samples.iter().min()?;
    let max = *samples.iter().max()?;
    if max.saturating_sub(min) < 24 {
        return None;
    }
    let mut hist = [0u32; 256];
    for v in samples {
        hist[*v as usize] += 1;
    }
    let total = samples.len() as f64;
    let mut sum_all = 0f64;
    for (level, count) in hist.iter().enumerate() {
        sum_all += level as f64 * *count as f64;
    }
    let mut weight_bg = 0f64;
    let mut sum_bg = 0f64;
    let mut best = -1f64;
    let mut best_mid = min as f64;
    for (t, &count) in hist.iter().enumerate().take(255) {
        weight_bg += count as f64;
        if weight_bg == 0.0 {
            continue;
        }
        let weight_fg = total - weight_bg;
        if weight_fg == 0.0 {
            break;
        }
        sum_bg += t as f64 * count as f64;
        let mean_bg = sum_bg / weight_bg;
        let mean_fg = (sum_all - sum_bg) / weight_fg;
        let between = weight_bg * weight_fg * (mean_bg - mean_fg) * (mean_bg - mean_fg);
        if between > best {
            best = between;
            best_mid = (mean_bg + mean_fg) * 0.5;
        }
    }
    Some(best_mid.round() as u8)
}

/// Returns `true` when the background (median pixel) is brighter than the Otsu threshold `level`.
fn is_dark_on_light(samples: &[u8], level: u8) -> bool {
    if samples.is_empty() {
        return false;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    sorted[sorted.len() / 2] > level
}

fn ink_blobs_in_area_with(
    crop: &Crop<'_>,
    area: (usize, usize, usize, usize),
    allow_dark_on_light: bool,
) -> Vec<Blob> {
    if crop.width == 0 || crop.height == 0 {
        return Vec::new();
    }
    let Some((x0, y0, x1, y1)) = clamp_area(crop, area) else {
        return Vec::new();
    };
    let width = x1 - x0 + 1;
    let height = y1 - y0 + 1;
    let mut samples = Vec::with_capacity(width * height);
    for y in y0..=y1 {
        for x in x0..=x1 {
            samples.push(crop.at(x, y).unwrap_or(0));
        }
    }
    let Some(level) = otsu_level(&samples) else {
        return Vec::new();
    };
    let dark_on_light = allow_dark_on_light && is_dark_on_light(&samples, level);
    let mut mask = vec![false; width * height];
    for (i, v) in samples.into_iter().enumerate() {
        if if dark_on_light { v < level } else { v > level } {
            mask[i] = true;
        }
    }
    find_blobs(&mask, width, height, 1)
}

fn ink_blobs_in_area(crop: &Crop<'_>, area: (usize, usize, usize, usize)) -> Vec<Blob> {
    ink_blobs_in_area_with(crop, area, false)
}

fn clamp_area(
    crop: &Crop<'_>,
    area: (usize, usize, usize, usize),
) -> Option<(usize, usize, usize, usize)> {
    let (x0, y0, x1, y1) = area;
    if x0 >= crop.width || y0 >= crop.height {
        return None;
    }
    let x1 = x1.min(crop.width - 1);
    let y1 = y1.min(crop.height - 1);
    (x1 >= x0 && y1 >= y0).then_some((x0, y0, x1, y1))
}

/// Reads one seven-segment digit inside `area`, in any HUD scale.
///
/// Each segment is probed as a band of the glyph's own tight bounding box: horizontal bars across
/// the centre, vertical strokes along the left and right edges. This works on the game's thin
/// single-stroke font (where `0` is six strokes around an empty middle) and on filled bars alike,
/// because only the topology of the segments is compared.
pub fn read_digit(crop: &Crop<'_>, area: (usize, usize, usize, usize)) -> Option<u32> {
    read_digit_with_polarity(crop, area, false)
}

fn read_digit_with_polarity(
    crop: &Crop<'_>,
    area: (usize, usize, usize, usize),
    allow_dark_on_light: bool,
) -> Option<u32> {
    let (x0, y0, x1, y1) = area;
    if x1 <= x0 || y1 <= y0 + 4 || x1 >= crop.width || y1 >= crop.height {
        return None;
    }
    let blobs = ink_blobs_in_area_with(crop, area, allow_dark_on_light);
    if blobs.is_empty() {
        return None;
    }
    // A digit can be split into pieces: `0` and `7` have a gap where a missing middle segment
    // would join their upper and lower halves. Keep every substantial piece of the glyph, but drop
    // tiny stray specks, then take their combined bounding box.
    let largest = blobs.iter().map(|b| b.area).max()?;
    let glyph_parts: Vec<Blob> = blobs
        .into_iter()
        .filter(|b| b.area * 4 >= largest)
        .collect();
    let gx0 = glyph_parts.iter().map(|b| b.x0).min()?;
    let gy0 = glyph_parts.iter().map(|b| b.y0).min()?;
    let gx1 = glyph_parts.iter().map(|b| b.x1).max()?;
    let gy1 = glyph_parts.iter().map(|b| b.y1).max()?;
    let gw = gx1 - gx0 + 1;
    let gh = gy1 - gy0 + 1;
    if gw == 0 || gh < 7 {
        return None;
    }
    let area_width = x1 - x0 + 1;
    let mut mask = vec![false; gw * gh];
    for part in &glyph_parts {
        for &index in &part.pixels {
            let lx = index % area_width;
            let ly = index / area_width;
            if lx >= gx0 && lx <= gx1 && ly >= gy0 && ly <= gy1 {
                mask[(ly - gy0) * gw + (lx - gx0)] = true;
            }
        }
    }
    let lit = |x: usize, y: usize| mask[y * gw + x];

    let hstroke_with = |lo: f32, hi: f32, min_percent: usize| -> bool {
        let y_start = ((gh - 1) as f32 * lo).floor() as usize;
        let y_end = (((gh - 1) as f32 * hi).ceil() as usize).min(gh - 1);
        let x_start = (gw as f32 * 0.20).floor() as usize;
        let x_end = (((gw - 1) as f32 * 0.80).ceil() as usize).min(gw - 1);
        if y_start > y_end || x_start > x_end {
            return false;
        }
        let total = x_end - x_start + 1;
        let covered = (x_start..=x_end)
            .filter(|&x| (y_start..=y_end).any(|y| lit(x, y)))
            .count();
        covered * 100 >= total * min_percent
    };
    let hstroke = |lo: f32, hi: f32| hstroke_with(lo, hi, 50);
    let vstroke = |left_side: bool, lo: f32, hi: f32| -> bool {
        let y_start = ((gh - 1) as f32 * lo).floor() as usize;
        let y_end = (((gh - 1) as f32 * hi).ceil() as usize).min(gh - 1);
        let (x_start, x_end) = if left_side {
            (0, ((gw - 1) as f32 * 0.30).floor() as usize)
        } else {
            (((gw - 1) as f32 * 0.70).ceil() as usize, gw - 1)
        };
        if y_start > y_end || x_start > x_end {
            return false;
        }
        let total = y_end - y_start + 1;
        let covered = (y_start..=y_end)
            .filter(|&y| (x_start..=x_end).any(|x| lit(x, y)))
            .count();
        covered * 2 >= total
    };

    let top = hstroke(0.0, 0.16);
    let bottom = hstroke(0.84, 1.0);
    let middle = hstroke(0.36, 0.64);
    let upper_right = vstroke(false, 0.20, 0.40);
    let lower_right = vstroke(false, 0.60, 0.80);
    let lower_left = vstroke(true, 0.60, 0.80);
    let upper_left = vstroke(true, 0.20, 0.40);

    // A bare vertical stroke is `1`; all other digits are at least half as wide as they are tall.
    if gw * 100 < gh * 30 {
        return (upper_right && lower_right).then_some(1);
    }

    // The HUD's `1` has a diagonal flag reaching left from the top of its right-hand stem. That
    // flag can register in the upper-left/top probes, so recognise it before matching all seven
    // segments: a full right stem plus an upper-left/top flag, with no middle, bottom or lower-left
    // strokes, and not a top bar that spans the glyph like `7`'s.
    // The HUD's `1` is a right-hand stem with a diagonal top-left flag. `7` has a full top bar and
    // a stem that angles down-left; detect that diagonal explicitly so it is not mistaken for `1`.
    let mut diagonal_seven = true;
    let mut saw_stem = false;
    for y in (gh * 20 / 100)..=(gh * 95 / 100) {
        let mut found = None;
        let x_start = (gw * 55 / 100).min(gw - 1);
        for x in x_start..gw {
            if lit(x, y) {
                found = Some(x);
                break;
            }
        }
        if let Some(x) = found {
            saw_stem = true;
            // The stem of a `7` drifts left as it descends; a `1`'s stem stays vertical.
            let left_limit = x_start + (gw - x_start) * 3 / 4;
            if x > left_limit {
                diagonal_seven = false;
                break;
            }
        }
    }
    if !diagonal_seven && saw_stem && upper_right && !bottom && !middle && !lower_left {
        return Some(7);
    }
    if upper_right && lower_right && !middle && !bottom && !lower_left {
        let top_bar = hstroke_with(0.0, 0.16, 50);
        if top_bar || upper_left {
            return Some(1);
        }
    }

    let bits = [
        top,
        upper_right,
        lower_right,
        bottom,
        lower_left,
        upper_left,
        middle,
    ];

    let mut best: Option<(u32, u32)> = None;
    for (pattern, digit) in CLOCK_DIGITS.iter() {
        let distance = pattern
            .bytes()
            .zip(bits)
            .filter(|(a, b)| (*a == b'1') != *b)
            .count() as u32;
        if best.map(|(_, d)| distance < d).unwrap_or(true) {
            best = Some((*digit as u32, distance));
        }
    }
    let (digit, distance) = best?;
    let confidence = 1.0 - distance as f32 / 7.0;
    (confidence >= MIN_MATCH_CONFIDENCE).then_some(digit)
}

/// Reads the match clock from a crop, given the box of the whole clock (colon and digits included).
///
/// The HUD shows `M:SS` under ten minutes and `MM:SS` beyond, so both three- and four-digit clocks
/// are accepted. Digits are found as the large connected strokes inside the box; the colon dots
/// are much smaller and are left out.
pub fn read_clock(crop: &Crop<'_>, area: (usize, usize, usize, usize), layout: ScoreboardLayout) -> Option<u32> {
    let (x0, y0, x1, y1) = area;
    if x1 <= x0 + 8 || y1 <= y0 + 8 {
        return None;
    }
    let _ = layout;
    let blobs = merge_by_column_overlap(ink_blobs_in_area(crop, area));
    if blobs.len() < 3 {
        return None;
    }
    let max_height = blobs.iter().map(Blob::height).max()?;
    // Clock digits share the full cap height; a colon (even its two dots merged) is much shorter.
    let min_height = (max_height * 65 / 100).max(7);
    let mut digits: Vec<Blob> = blobs
        .into_iter()
        .filter(|b| b.height() >= min_height && b.height() >= 7)
        .collect();
    digits.sort_by_key(|b| (b.x0, b.x1));
    if digits.len() != 3 && digits.len() != 4 {
        return None;
    }
    let mut values = Vec::with_capacity(digits.len());
    for b in &digits {
        let box_ = (x0 + b.x0, y0 + b.y0, x0 + b.x1, y0 + b.y1);
        values.push(read_digit(crop, box_)?);
    }
    let (minutes, seconds) = match values.as_slice() {
        [d0, d1, d2] => (*d0, *d1 * 10 + *d2),
        [d0, d1, d2, d3] => (*d0 * 10 + *d1, *d2 * 10 + *d3),
        _ => return None,
    };
    if seconds >= 60 {
        return None;
    }
    let total = minutes * 60 + seconds;
    // The game clock runs 5:00 regular time plus overtime; a reading beyond that means the digits
    // were misread, so it is dropped instead of being reported as a match time.
    const MAX_CLOCK_SECS: u32 = 30 * 60;
    (total <= MAX_CLOCK_SECS).then_some(total)
}


#[cfg(windows)]
pub fn capture_luma_hiding_cursor(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    hide_cursor: bool,
) -> Option<(Vec<u8>, usize, usize)> {
    let (luma, _, w, h) = capture_frame_hiding_cursor(x, y, w, h, hide_cursor)?;
    Some((luma, w, h))
}

/// Grabs the screen region as `(luma, bgra, width, height)`, optionally hiding the mouse pointer.
#[cfg(windows)]
fn capture_frame_hiding_cursor(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    hide_cursor: bool,
) -> Option<(Vec<u8>, Vec<u8>, usize, usize)> {
    if w <= 0 || h <= 0 || w > 4096 || h > 2048 {
        return None;
    }
    let restore = if hide_cursor { hide_pointer() } else { None };
    let result = grab_frame(x, y, w, h);
    if let Some(steps) = restore {
        show_pointer(steps);
    }
    result
}

/// Hides the mouse pointer, returning how many steps to undo. `None` when it was already hidden.
#[cfg(windows)]
fn hide_pointer() -> Option<i32> {
    use windows::Win32::UI::WindowsAndMessaging::ShowCursor;
    let before = unsafe { ShowCursor(false) };
    // A display count below zero means the pointer is no longer drawn.
    if before < 0 {
        // It was already hidden by someone else: put our own call back so we leave it untouched.
        unsafe { ShowCursor(true) };
        None
    } else {
        Some(before + 1)
    }
}

/// Draws the pointer again, undoing exactly what [`hide_pointer`] added.
#[cfg(windows)]
fn show_pointer(steps: i32) {
    use windows::Win32::UI::WindowsAndMessaging::ShowCursor;
    for _ in 0..steps {
        unsafe { ShowCursor(true) };
    }
}

/// Copies the screen region into `(luma, bgra, width, height)`.
#[cfg(windows)]
fn grab_frame(x: i32, y: i32, w: i32, h: i32) -> Option<(Vec<u8>, Vec<u8>, usize, usize)> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT,
        DIB_RGB_COLORS, HGDIOBJ, SRCCOPY,
    };
    unsafe {
        let screen = GetDC(HWND::default());
        if screen.is_invalid() {
            return None;
        }
        let mem = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, HGDIOBJ(bitmap.0));
        let copied = BitBlt(mem, 0, 0, w, h, screen, x, y, SRCCOPY | CAPTUREBLT).is_ok();

        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                // A positive height asks for bottom-up rows, which is what the saved previews
                // showed. Keeping rows top-down puts row 0 at the top of the region, the same way
                // the screen is read.
                biHeight: -h, // top-down rows, matching the screen's own top-left origin
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let lines = if copied {
            GetDIBits(
                mem,
                bitmap,
                0,
                h as u32,
                Some(pixels.as_mut_ptr() as *mut _),
                &mut info,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };

        SelectObject(mem, old);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        let _ = DeleteDC(mem);
        ReleaseDC(HWND::default(), screen);

        if lines == 0 {
            return None;
        }
        Some((bgra_to_luma(&pixels), pixels, w as usize, h as usize))
    }
}

/// Converts 32-bit BGRA pixels to 8-bit luminance with the Rec. 601 weights.
///
/// The sum is widened to `u32`: a white pixel gives 255 000, which overflows `u16`. In a release
/// build the wrap made white read as about 58, so bright scoreboard text came out dim.
#[cfg(any(windows, test))]
fn bgra_to_luma(bgra: &[u8]) -> Vec<u8> {
    bgra.as_chunks::<4>()
        .0
        .iter()
        .map(|p| ((p[2] as u32 * 299 + p[1] as u32 * 587 + p[0] as u32 * 114) / 1000) as u8)
        .collect()
}

/// Recognizes clock and scores from a luminance buffer (and optional BGRA pixels for team colors).
pub fn read_scoreboard_from_frame(
    luma: &[u8],
    bgra: Option<&[u8]>,
    w: usize,
    h: usize,
) -> ScoreboardReading {
    let crop = Crop::frame(luma, w, h);
    let Some(clock_box) = locate_clock(&crop) else {
        return ScoreboardReading::default();
    };
    let (cx0, cy0, cx1, cy1) = clock_box;

    // The clock is read on its own box, so its threshold comes from the digits themselves.
    let clock_crop = crop.window(cx0, cy0, cx1, cy1);
    let clock = read_clock(
        &clock_crop,
        (0, 0, cx1 - cx0, cy1 - cy0),
        ScoreboardLayout::default(),
    );

    // The scores sit in the frames either side of the clock, on the same band. They are found as
    // the glyphs between the clock and the edge of the board, nearest the clock first.
    let left_hit = read_score_box_next_to(&crop, clock_box, true);
    let right_hit = read_score_box_next_to(&crop, clock_box, false);
    let score = left_hit.map(|(v, _)| v);
    let opponent = right_hit.map(|(v, _)| v);
    let score_color = bgra.and_then(|px| left_hit.and_then(|(_, b)| sample_panel_color(px, luma, w, h, b)));
    let opponent_score_color =
        bgra.and_then(|px| right_hit.and_then(|(_, b)| sample_panel_color(px, luma, w, h, b)));

    let detected = clock.is_some() && score.is_some() && opponent.is_some();
    ScoreboardReading {
        detected,
        score,
        opponent_score: opponent,
        clock_secs: clock,
        score_color,
        opponent_score_color,
    }
}

/// Recognizes clock and scores from an 8-bit luminance buffer.
pub fn read_scoreboard_from_luma(luma: &[u8], w: usize, h: usize) -> ScoreboardReading {
    read_scoreboard_from_frame(luma, None, w, h)
}

/// Samples the median background RGB around a score digit box as `#RRGGBB`, excluding the digit strokes.
fn sample_panel_color(
    bgra: &[u8],
    luma: &[u8],
    w: usize,
    h: usize,
    box_: (usize, usize, usize, usize),
) -> Option<String> {
    if w == 0 || h == 0 || bgra.len() < w * h * 4 || luma.len() < w * h {
        return None;
    }
    let pad = 6usize;
    let x0 = box_.0.saturating_sub(pad);
    let y0 = box_.1.saturating_sub(pad);
    let x1 = (box_.2 + pad).min(w - 1);
    let y1 = (box_.3 + pad).min(h - 1);

    let mut samples = Vec::with_capacity((x1 - x0 + 1) * (y1 - y0 + 1));
    for y in y0..=y1 {
        for x in x0..=x1 {
            samples.push(luma[y * w + x]);
        }
    }
    let level = otsu_level(&samples);
    let dark_on_light = level.map(|lvl| is_dark_on_light(&samples, lvl)).unwrap_or(false);

    let (mut rs, mut gs, mut bs) = (Vec::new(), Vec::new(), Vec::new());
    for y in y0..=y1 {
        for x in x0..=x1 {
            let idx = y * w + x;
            let v = luma[idx];
            if let Some(lvl) = level {
                let is_fg = if dark_on_light { v < lvl } else { v > lvl };
                if is_fg {
                    continue;
                }
            }
            let p = idx * 4;
            bs.push(bgra[p]);
            gs.push(bgra[p + 1]);
            rs.push(bgra[p + 2]);
        }
    }
    if rs.is_empty() {
        return None;
    }
    rs.sort_unstable();
    gs.sort_unstable();
    bs.sort_unstable();
    let mid = rs.len() / 2;
    Some(format!("#{:02x}{:02x}{:02x}", rs[mid], gs[mid], bs[mid]))
}

/// Reads the scoreboard once. `region` is the clock band in physical screen pixels; the two score
/// glyphs sit at the ends of the same band, which is how the game draws its HUD.
#[cfg(windows)]
pub fn read_scoreboard(region: &ScoreboardSettings) -> Option<ScoreboardReading> {
    let (luma, bgra, w, h) =
        capture_frame_hiding_cursor(region.x, region.y, region.width, region.height, false)?;
    Some(read_scoreboard_from_frame(&luma, Some(&bgra), w, h))
}

/// Smooths a frame with a box mean of radius `r`, using a summed-area table.
fn box_mean(src: &[f32], width: usize, height: usize, r: usize) -> Vec<f32> {
    let stride = width + 1;
    let mut sat = vec![0f64; stride * (height + 1)];
    for y in 0..height {
        for x in 0..width {
            sat[(y + 1) * stride + x + 1] = src[y * width + x] as f64
                + sat[y * stride + x + 1]
                + sat[(y + 1) * stride + x]
                - sat[y * stride + x];
        }
    }
    let mut out = vec![0f32; width * height];
    for y in 0..height {
        for x in 0..width {
            let x0 = x.saturating_sub(r);
            let y0 = y.saturating_sub(r);
            let x1 = (x + r + 1).min(width);
            let y1 = (y + r + 1).min(height);
            let sum = sat[y1 * stride + x1] - sat[y0 * stride + x1] - sat[y1 * stride + x0]
                + sat[y0 * stride + x0];
            out[y * width + x] = (sum / ((x1 - x0) * (y1 - y0)) as f64) as f32;
        }
    }
    out
}

/// Binary mask of bright strokes in a frame, independent of how bright the scene behind them is.
///
/// A box average removes grain and flat panel colour, leaving only what stands out from its own
/// surroundings. Strokes are the top fraction of that local contrast, so white HUD lines survive
/// on both the dark centre and the coloured score panels while the panels themselves drop out.
fn local_stroke_mask(crop: &Crop<'_>) -> Vec<bool> {
    local_stroke_mask_with(crop, false)
}

fn local_stroke_mask_with(crop: &Crop<'_>, bidirectional: bool) -> Vec<bool> {
    let (w, h) = (crop.width, crop.height);
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let mut raw = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            raw[y * w + x] = crop.at(x, y).unwrap_or(0) as f32;
        }
    }
    let smooth = box_mean(&raw, w, h, 1);
    let radius = (w.min(h) / 8).clamp(4, 24);
    let local = box_mean(&smooth, w, h, radius);
    let mut lift = vec![0f32; w * h];
    for i in 0..w * h {
        let diff = smooth[i] - local[i];
        lift[i] = if bidirectional { diff.abs() } else { diff.max(0.0) };
    }
    let mut sorted = lift.clone();
    sorted.sort_unstable_by(f32::total_cmp);
    let peak = sorted[sorted.len() * 995 / 1000];
    if peak < 8.0 {
        return vec![false; w * h];
    }
    let threshold = (peak * 0.32).max(10.0);
    lift.into_iter().map(|v| v >= threshold).collect()
}

pub fn read_score_next_to(
    crop: &Crop<'_>,
    clock: (usize, usize, usize, usize),
    left: bool,
) -> Option<u32> {
    read_score_box_next_to(crop, clock, left).map(|(v, _)| v)
}

/// Reads the score and its tight bounding box on one side of the clock.
/// Supports both light-on-dark and dark-on-light team panels (e.g. black digits on yellow).
fn read_score_box_next_to(
    crop: &Crop<'_>,
    clock: (usize, usize, usize, usize),
    left: bool,
) -> Option<(u32, (usize, usize, usize, usize))> {
    let (cx0, cy0, cx1, cy1) = clock;
    let clock_height = (cy1 - cy0 + 1) as f32;
    let clock_center_y = (cy0 + cy1) as f32 / 2.0;
    let mask = local_stroke_mask_with(crop, true);
    let blobs = find_blobs(&mask, crop.width, crop.height, 8);
    let mut candidates: Vec<Blob> = blobs
        .into_iter()
        .filter(|b| {
            let bw = b.width();
            let bh = b.height();
            if bh < 8 || bw < 2 {
                return false;
            }
            let aspect = bw as f32 / bh as f32;
            if !(0.03..=1.8).contains(&aspect) || b.fill() < 0.04 {
                return false;
            }
            let on_side = if left {
                b.x1 < cx0
            } else {
                b.x0 > cx1
            };
            // Score digits are about one and a half clock heights tall; panel borders are much
            // taller than that and must not be mistaken for a narrow `1`.
            let score_sized = bh as f32 >= clock_height * 0.7
                && bh as f32 <= clock_height * 2.0
                && bw as f32 <= clock_height * 2.5;
            on_side
                && score_sized
                && (b.center_y() - clock_center_y).abs() <= clock_height
        })
        .collect();
    candidates.sort_by(|a, b| {
        let da = if left { cx0 - a.x1 } else { a.x0 - cx1 };
        let db = if left { cx0 - b.x1 } else { b.x0 - cx1 };
        da.cmp(&db)
    });
    candidates.into_iter().find_map(|b| {
        let box_ = (b.x0, b.y0, b.x1, b.y1);
        read_digit_with_polarity(crop, box_, true).map(|v| (v, box_))
    })
}

/// The `x0, y0, x1, y1` box of the clock, or `None` when no clock is drawn.
///
/// The region a user drags is generous, and a real capture also holds sky, crowd, coloured score
/// panels and menu chrome. The clock is recognised by its glyphs: three (`M:SS`) or four
/// (`MM:SS`) similarly sized digits on one row, with a small colon between the minute and second
/// digits. Score glyphs are larger and flanked by panel edges, so they cannot form that group.
pub fn locate_clock(crop: &Crop<'_>) -> Option<(usize, usize, usize, usize)> {
    let (w, h) = (crop.width, crop.height);
    if w < 16 || h < 12 {
        return None;
    }
    let mask = local_stroke_mask(crop);
    let all = find_blobs(&mask, w, h, 5);
    if all.is_empty() {
        return None;
    }
    let digit_shaped = |b: &Blob| -> bool {
        let bw = b.width();
        let bh = b.height();
        if bh < 7 || bw < 2 {
            return false;
        }
        let aspect = bw as f32 / bh as f32;
        (0.03..=1.9).contains(&aspect) && b.fill() >= 0.04
    };
    let mut digits: Vec<&Blob> = all.iter().filter(|b| digit_shaped(b)).collect();
    digits.sort_by_key(|b| (b.x0, b.x1));
    if digits.len() < 3 {
        return None;
    }

    let evaluate = |picked: &[usize]| -> Option<((usize, usize, usize, usize), usize)> {
        let ds: Vec<&Blob> = picked.iter().map(|&i| digits[i]).collect();
        if ds.len() != 3 && ds.len() != 4 {
            return None;
        }
        let min_h = ds.iter().map(|b| b.height()).min()?;
        let max_h = ds.iter().map(|b| b.height()).max()?;
        if max_h * 100 > min_h * 125 {
            return None;
        }
        // A clock sits inside the captured strip; full-height panel rims and frame edges are not
        // clock glyphs, even when their spacing happens to look regular.
        if max_h * 100 > h * 70 {
            return None;
        }
        let min_cy = ds.iter().map(|b| b.center_y()).fold(f32::MAX, f32::min);
        let max_cy = ds.iter().map(|b| b.center_y()).fold(f32::MIN, f32::max);
        if max_cy - min_cy > max_h as f32 * 0.5 {
            return None;
        }
        for pair in ds.windows(2) {
            if pair[1].x0 <= pair[0].x1 {
                return None;
            }
        }
        let left_count = if ds.len() == 3 { 1 } else { 2 };
        let gap_left = ds[left_count - 1].x1;
        let gap_right = ds[left_count].x0;
        if gap_right <= gap_left + 1 {
            return None;
        }
        // The colon sits in the gap: one or two small marks vertically inside the digit row.
        let min_y = ds.iter().map(|b| b.y0).min()?;
        let max_y = ds.iter().map(|b| b.y1).max()?;
        let has_colon = all.iter().any(|b| {
            let small = b.width() * 100 <= max_h * 45 && b.height() * 100 <= max_h * 45;
            let in_gap = b.x0 >= gap_left.saturating_sub(1) && b.x1 <= gap_right + 1;
            let in_row = b.center_y() >= min_y as f32 && b.center_y() <= max_y as f32;
            small && in_gap && in_row && b.area >= 4
        });
        if !has_colon {
            return None;
        }
        let x0 = ds.iter().map(|b| b.x0).min()?;
        let x1 = ds.iter().map(|b| b.x1).max()?;
        let group_width = x1 - x0 + 1;
        if group_width * 10 < max_h * 18 || group_width * 10 > max_h * 80 {
            return None;
        }
        let ink: usize = ds.iter().map(|b| b.area).sum();
        Some(((x0, min_y, x1, max_y), ink))
    };

    let mut best: Option<((usize, usize, usize, usize), usize)> = None;
    let n = digits.len();
    for a in 0..n {
        for b in (a + 1)..n {
            for c in (b + 1)..n {
                if let Some(found) = evaluate(&[a, b, c]) {
                    if best.map(|(_, score)| found.1 > score).unwrap_or(true) {
                        best = Some(found);
                    }
                }
                for d in (c + 1)..n {
                    if let Some(found) = evaluate(&[a, b, c, d]) {
                        if best.map(|(_, score)| found.1 > score).unwrap_or(true) {
                            best = Some(found);
                        }
                    }
                }
            }
        }
    }
    best.map(|(box_, _)| box_)
}

/// Writes the configured region to a PNG so the user can check what the app sees.
#[cfg(windows)]
pub fn save_region_png(region: &ScoreboardSettings, path: &std::path::Path) -> Result<(), String> {
    let (luma, w, h) =
        capture_luma_hiding_cursor(region.x, region.y, region.width, region.height, true)
            .ok_or_else(|| "Could not capture the screen region".to_string())?;
    // The game's scoreboard sits on transparency, which captures as pure black. Showing dark
    // pixels as light grey makes it obvious that "no score read" means "nothing there".
    let grey: Vec<u8> = luma.into_iter().map(|v| if v < 8 { 0x2a } else { v }).collect();
    let png = encode_png(&grey, w as u32, h as u32);
    std::fs::write(path, png).map_err(|e| format!("Could not save the preview: {e}"))
}

/// Minimal PNG writer (8-bit greyscale, no filtering, zlib "stored" blocks) so a preview needs no
/// extra dependency.
///
/// Greyscale rather than RGBA: the preview shows brightness only, so a fourth of the bytes says the
/// same thing, which also keeps every block far below the 65 535 a stored block can hold.
fn encode_png(grey: &[u8], w: u32, h: u32) -> Vec<u8> {
    let stride = w as usize;
    let mut raw = Vec::with_capacity(h as usize * (stride + 1));
    for y in 0..h as usize {
        raw.push(0); // filter: none
        raw.extend_from_slice(&grey[y * stride..(y + 1) * stride]);
    }

    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (i, chunk) in blocks.iter().enumerate() {
        let len = chunk.len() as u16;
        // The header's low bit marks the last block; without it decoders stop early and report
        // "incomplete or truncated stream".
        let final_block = if i + 1 == blocks.len() { 1 } else { 0 };
        z.push(final_block);
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(chunk);
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let mut chunk = |kind: &[u8; 4], data: &[u8]| {
        png.extend_from_slice(&(data.len() as u32).to_be_bytes());
        png.extend_from_slice(kind);
        png.extend_from_slice(data);
        png.extend_from_slice(&crc32(kind, data).to_be_bytes());
    };
    // Width, height, 8 bits per pixel, greyscale, no interlacing.
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 0, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    png
}

/// The zlib checksum: a running a + b sum, base 65521, of the uncompressed bytes.
fn adler32(data: &[u8]) -> u32 {
    let mut a = 1u32;
    let mut b = 0u32;
    for byte in data {
        a = (a + *byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

/// PNG's chunk checksum.
fn crc32(kind: &[u8; 4], data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for byte in kind.iter().chain(data.iter()) {
        crc ^= *byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                0xedb8_8320 ^ (crc >> 1)
            } else {
                crc >> 1
            };
        }
    }
    crc ^ 0xffff_ffff
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bright_pixels_keep_their_luminance() {
        // BGRA order. White must stay 255; orange (R 255, G 128) must keep its green-weighted
        // brightness, 0.299*255 + 0.587*128 = 151.
        let luma = bgra_to_luma(&[255, 255, 255, 0, 0, 128, 255, 0, 0, 0, 0, 0]);
        assert_eq!(luma, vec![255, 151, 0]);
    }

    /// Pixels for one clock digit, drawn from the font's own segment names.
    ///
    /// The digit is stored as seven segment bits in `SEGMENTS` order, and the proportions are those
    /// of a seven-segment glyph: bars across the whole width, verticals down the outer edges
    /// between them.
    /// Draws one digit from its segment pattern, in the proportions a seven-segment display uses:
    /// a top, middle and bottom bar across the width, and verticals down the outer edges between
    /// them. The middle bar is a third of the way down, not halfway: the clock's `4` and `7` keep
    /// their single stroke there, and the matcher compares each bar's reach.
    fn glyph_crop(segments: &str, width: usize, height: usize) -> Vec<u8> {
        let mut luma = vec![0u8; width * height];
        // Bars and verticals, laid out like a seven-segment display: three bars across the width,
        // the outer ones bounding the verticals that run between them.
        let top = (height as f32 * 0.1).round() as usize;
        let mid = (height as f32 * 0.45).round() as usize;
        let bottom = (height as f32 * 0.8).round() as usize;
        // The verticals hug the box, the way the game's own font does, so a stub probe near the
        // edge finds them.
        let left = 1;
        let right = width.saturating_sub(3);
        let mut put = |x: usize, y: usize| {
            if x < width && y < height {
                luma[y * width + x] = 200;
            }
        };
        for (i, name) in SEGMENTS.iter().enumerate() {
            if segments.as_bytes()[i] != b'1' {
                continue;
            }
            match *name {
                "top" => (0..width).for_each(|x| put(x, top)),
                "middle" => (0..width).for_each(|x| put(x, mid)),
                "bottom" => (0..width).for_each(|x| put(x, bottom)),
                "upper-left" => (top + 1..mid).for_each(|y| (left..left + 2).for_each(|x| put(x, y))),
                "lower-left" => (mid + 1..bottom).for_each(|y| (left..left + 2).for_each(|x| put(x, y))),
                "upper-right" => (top + 1..mid).for_each(|y| (right..right + 2).for_each(|x| put(x, y))),
                "lower-right" => (mid + 1..bottom).for_each(|y| (right..right + 2).for_each(|x| put(x, y))),
                _ => unreachable!(),
            }
        }
        luma
    }

    /// The font's ten digits: the very table the reader matches against, so a test cannot drift
    /// from the glyphs the app actually recognises.
    fn glyphs() -> [(&'static str, u32); 10] {
        CLOCK_DIGITS.map(|(pattern, digit)| (pattern, digit as u32))
    }

    /// Pixels for one clock digit, by its value.
    fn digit_luma(digit: u32, width: usize, height: usize) -> Vec<u8> {
        let (pattern, _) = glyphs()
            .into_iter()
            .find(|(_, d)| *d == digit)
            .expect("a digit of the font");
        glyph_crop(pattern, width, height)
    }


    #[test]
    fn every_canonical_digit_reads_back() {
        for (pattern, digit) in CLOCK_DIGITS {
            let (w, h) = (34, 60);
            let luma = glyph_crop(pattern, w, h);
            let crop = Crop::frame(&luma, w, h);
            assert_eq!(
                read_digit(&crop, (0, 0, w - 1, h - 1)),
                Some(digit as u32),
                "pattern {pattern} should read as {digit}"
            );
        }
    }

    #[test]
    fn a_blank_crop_reads_nothing() {
        let luma = vec![20u8; 40 * 60];
        let crop = Crop::frame(&luma, 40, 60);
        assert_eq!(read_digit(&crop, (0, 0, 39, 59)), None);
    }

    /// Lays two digits and a colon onto one band, the way the HUD draws them.
    ///
    /// `gap` columns stand between digits, `colon` columns are the colon's width.
    fn clock_image(digits: [u32; 4], digit_width: usize, gap: usize, colon: usize) -> (Vec<u8>, usize, usize) {
        let digit_height = 60;
        let blank = vec![0u8; digit_height];
        let (colon_top, colon_bottom) = (
            (digit_height as f32 * 0.44) as usize,
            (digit_height as f32 * 0.56) as usize,
        );
        let mut colon_column = blank.clone();
        for pixel in colon_column
            .iter_mut()
            .take(colon_bottom)
            .skip(colon_top)
        {
            *pixel = 200;
        }

        let mut columns: Vec<Vec<u8>> = Vec::new();
        let add_digit = |columns: &mut Vec<Vec<u8>>, digit: u32| {
            let luma = digit_luma(digit, digit_width, digit_height);
            for x in 0..digit_width {
                columns.push((0..digit_height).map(|y| luma[y * digit_width + x]).collect());
            }
        };
        let add_blank = |columns: &mut Vec<Vec<u8>>, count: usize| {
            for _ in 0..count {
                columns.push(blank.clone());
            }
        };

        add_digit(&mut columns, digits[0]);
        add_blank(&mut columns, gap);
        add_digit(&mut columns, digits[1]);
        add_blank(&mut columns, gap);
        for _ in 0..colon {
            columns.push(colon_column.clone());
        }
        add_blank(&mut columns, gap);
        add_digit(&mut columns, digits[2]);
        add_blank(&mut columns, gap);
        add_digit(&mut columns, digits[3]);

        let width = columns.len();
        let mut luma = vec![0u8; width * digit_height];
        for (x, column) in columns.iter().enumerate() {
            for (y, v) in column.iter().enumerate() {
                luma[y * width + x] = *v;
            }
        }
        (luma, width, digit_height)
    }

    #[test]
    fn a_clock_reads_as_minutes_and_seconds() {
        let (luma, w, h) = clock_image([2, 4, 2, 4], 34, 7, 3);
        let crop = Crop::frame(&luma, w, h);
        // "24:24" is 24 minutes and 24 seconds.
        assert_eq!(
            read_clock(&crop, (0, 0, w - 1, h - 1), ScoreboardLayout::default()),
            Some(24 * 60 + 24)
        );
    }

    #[test]
    fn the_clock_is_found_in_a_busy_capture() {
        // A capture like the game's: bright scenery at the top, the board across the middle with
        // scores in the frames either side, and noise everywhere.
        let (clock_luma, clock_w, clock_h) = clock_image([0, 2, 2, 1], 34, 7, 3);
        let (w, h) = (537, 143);
        let mut luma = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..w {
                // Background: dark with a gradient, plus a bright patch on the right.
                let bump = if x > 450 { 30 } else { 0 };
                luma[y * w + x] = (8 + (y * 2) % 30 + bump).min(90) as u8;
            }
        }
        let band_top = 29;
        let band_left = 215;
        for y in 0..clock_h {
            for x in 0..clock_w {
                let v = clock_luma[y * clock_w + x];
                if v > 0 {
                    luma[(band_top + y) * w + band_left + x] = v;
                }
            }
        }
        let crop = Crop::frame(&luma, w, h);
        let clock = locate_clock(&crop).expect("clock located");
        let (cx0, cy0, cx1, cy1) = clock;
        assert!(cx0 >= band_left && cx1 <= band_left + clock_w, "clock box {clock:?} within the band");
        let clock_crop = crop.window(cx0, cy0, cx1, cy1);
        assert_eq!(
            read_clock(&clock_crop, (0, 0, cx1 - cx0, cy1 - cy0), ScoreboardLayout::default()),
            Some(2 * 60 + 21)
        );
    }

    #[test]
    fn a_flagged_one_clock_and_score_are_read() {
        let (w, h) = (404, 94);
        let mut luma = vec![8u8; w * h];
        for y in 0..h {
            for x in 0..w {
                luma[y * w + x] = 6 + ((x * 5 + y * 11) % 15) as u8;
            }
        }
        // Coloured score panels are brighter than the dark HUD, with tall bright borders.
        for y in 4..84 {
            for x in 34..122 {
                luma[y * w + x] = 155;
            }
            for x in 286..374 {
                luma[y * w + x] = 145;
            }
        }
        for y in 0..84 {
            for x in 104..109 {
                luma[y * w + x] = 245;
            }
            for x in 301..307 {
                luma[y * w + x] = 245;
            }
        }
        // Keep a dark gutter between each panel border and the score glyphs: the game's panel rims
        // are bright lines that the glyphs never touch.
        for y in 4..84 {
            for x in 109..122 {
                luma[y * w + x] = 42;
            }
            for x in 34..48 {
                luma[y * w + x] = 42;
            }
            for x in 295..307 {
                luma[y * w + x] = 42;
            }
            // Leave the right panel bright: score glyphs sit directly on the coloured panels.
        }
        let paste = |luma: &mut [u8], pattern: &str, gw: usize, gh: usize, x0: usize, y0: usize, ink: u8| {
            let glyph = glyph_crop(pattern, gw, gh);
            for y in 0..gh {
                for x in 0..gw {
                    if glyph[y * gw + x] > 0 {
                        for (dy, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                            if x + dx < gw && y + dy < gh {
                                luma[(y0 + y + dy) * w + x0 + x + dx] = ink;
                            }
                        }
                    }
                }
            }
        };
        let digit = |d: u32| glyphs().into_iter().find(|(_, v)| *v == d).unwrap().0;
        // A HUD-style `1`: a thin right-hand stem with a diagonal top-left flag, not a bare bar.
        let paste_one = |luma: &mut [u8], x0: usize, y0: usize, gw: usize, gh: usize, ink: u8| {
            let stem_x = x0 + gw * 3 / 4;
            let flag = gh / 3;
            for y in 0..gh {
                for dx in 0..2usize {
                    for (dy, sx) in [(0, 0), (1, 0)] {
                        if y + dy < gh && stem_x + dx + sx < w {
                            luma[(y0 + y + dy) * w + stem_x + dx + sx] = ink;
                        }
                    }
                }
                if y > 0 && y <= flag {
                    let fx = stem_x.saturating_sub(y);
                    for (dy, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                        if y + dy < gh && fx + dx < w {
                            luma[(y0 + y + dy) * w + fx + dx] = ink;
                        }
                    }
                }
            }
        };
        // Scores are larger than the clock. Left is 1, right is 0.
        paste_one(&mut luma, 58, 22, 24, 42, 250);
        paste(&mut luma, digit(0), 42, 42, 327, 23, 250);
        // Clock 0:18: a 0, a colon, a 1 with its diagonal flag, then an 8.
        paste(&mut luma, digit(0), 34, 28, 157, 26, 250);
        paste_one(&mut luma, 202, 26, 20, 28, 250);
        paste(&mut luma, digit(8), 34, 28, 223, 26, 250);
        for y in 31..35 {
            for x in 196..201 {
                luma[y * w + x] = 250;
            }
        }
        for y in 43..47 {
            for x in 196..201 {
                luma[y * w + x] = 250;
            }
        }
        let crop = Crop::frame(&luma, w, h);
        let clock_box = locate_clock(&crop).expect("clock located");
        let (cx0, cy0, cx1, cy1) = clock_box;
        let clock_crop = crop.window(cx0, cy0, cx1, cy1);
        assert_eq!(
            read_clock(
                &clock_crop,
                (0, 0, cx1 - cx0, cy1 - cy0),
                ScoreboardLayout::default()
            ),
            Some(18)
        );
        assert_eq!(read_score_next_to(&crop, clock_box, true), Some(1));
        assert_eq!(read_score_next_to(&crop, clock_box, false), Some(0));
    }

    #[test]
    fn a_three_digit_clock_and_panel_scores_are_read() {
        let (w, h) = (549, 103);
        let mut luma = vec![12u8; w * h];
        for y in 0..h {
            for x in 0..w {
                luma[y * w + x] = 8 + ((x * 7 + y * 13) % 17) as u8;
            }
        }
        for y in 10..86 {
            for x in 104..190 {
                luma[y * w + x] = 150;
            }
            for x in 379..466 {
                luma[y * w + x] = 140;
            }
        }
        // Bright panel borders, taller than the score glyphs, like the real capture.
        for y in 0..86 {
            for x in 183..188 {
                luma[y * w + x] = 245;
            }
            for x in 381..386 {
                luma[y * w + x] = 245;
            }
        }
        let paste = |luma: &mut [u8], pattern: &str, gw: usize, gh: usize, x0: usize, y0: usize, ink: u8| {
            let glyph = glyph_crop(pattern, gw, gh);
            for y in 0..gh {
                for x in 0..gw {
                    if glyph[y * gw + x] > 0 {
                        // The game draws ~2 px strokes; one pixel vanishes against a bright panel.
                        for (dy, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                            if x + dx < gw && y + dy < gh {
                                luma[(y0 + y + dy) * w + x0 + x + dx] = ink;
                            }
                        }
                    }
                }
            }
        };
        let zero = glyphs().into_iter().find(|(_, d)| *d == 0).unwrap().0;
        let four = glyphs().into_iter().find(|(_, d)| *d == 4).unwrap().0;
        // Scores are larger than the clock and sit inside the coloured panels.
        paste(&mut luma, zero, 42, 58, 125, 20, 250);
        paste(&mut luma, zero, 42, 58, 405, 20, 250);
        // Clock 0:40: one minute digit, a colon of two dots, then two second digits.
        paste(&mut luma, zero, 34, 38, 224, 26, 250);
        paste(&mut luma, four, 34, 38, 273, 26, 250);
        paste(&mut luma, zero, 34, 38, 312, 26, 250);
        for y in 35..39 {
            for x in 264..267 {
                luma[y * w + x] = 250;
            }
        }
        for y in 47..51 {
            for x in 264..267 {
                luma[y * w + x] = 250;
            }
        }
        let crop = Crop::frame(&luma, w, h);
        let clock_box = locate_clock(&crop).expect("clock located");
        let (cx0, cy0, cx1, cy1) = clock_box;
        let clock_crop = crop.window(cx0, cy0, cx1, cy1);
        assert_eq!(
            read_clock(
                &clock_crop,
                (0, 0, cx1 - cx0, cy1 - cy0),
                ScoreboardLayout::default()
            ),
            Some(40)
        );
        assert_eq!(read_score_next_to(&crop, clock_box, true), Some(0));
        assert_eq!(read_score_next_to(&crop, clock_box, false), Some(0));
    }

    #[test]
    fn a_png_preview_decodes() {
        // Three pixels in a row, so the rows are known exactly.
        let png = encode_png(&[10, 20, 30], 3, 1);
        // Signature, then IHDR, IDAT and IEND with the sizes a decoder insists on.
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 13, 10, 26, 10]);
        let type_at = |kind: &[u8; 4]| {
            png.windows(4)
                .position(|w| w == kind)
                .expect("chunk type present")
        };
        assert_eq!(type_at(b"IHDR"), 12);
        assert!(png.windows(4).any(|w| w == b"IEND"));
        // Each chunk is a four byte length, its type, then that many bytes of data.
        let idat = type_at(b"IDAT");
        let len = u32::from_be_bytes(png[idat - 4..idat].try_into().unwrap()) as usize;
        let stored = &png[idat + 4..idat + 4 + len];
        // zlib: a two byte header, the deflate stream, then the checksum.
        assert_eq!(&stored[..2], &[0x78, 0x01]);
        let stream = &stored[2..];
        assert_eq!(stream[0] & 1, 1, "last block is flagged final");
        // Stored blocks: a header byte, the length and its complement, then that many bytes.
        let mut raw: Vec<u8> = Vec::new();
        let mut at = 0;
        loop {
            let header = stream[at];
            assert_eq!(header & 0b110, 0, "stored, not deflated");
            let len = u16::from_le_bytes([stream[at + 1], stream[at + 2]]) as usize;
            let nlen = u16::from_le_bytes([stream[at + 3], stream[at + 4]]);
            assert_eq!(nlen, !(len as u16), "the length and its complement agree");
            raw.extend_from_slice(&stream[at + 5..at + 5 + len]);
            at += 5 + len;
            if header & 1 == 1 {
                break;
            }
        }
        assert_eq!(at, stream.len() - 4, "the blocks cover the stream");
        // One row of three grey pixels: its filter byte, then the pixels.
        assert_eq!(raw, vec![0u8, 10, 20, 30]);
        assert_eq!(
            u32::from_be_bytes(stream[stream.len() - 4..].try_into().unwrap()),
            adler32(&raw),
            "checksum covers the filtered rows"
        );
    }

    #[test]
    fn kickoff_alert_triggers_only_when_unfocused_after_gap_or_reset() {
        let mut tracker = KickoffAlertTracker::default();
        let blank = ScoreboardReading::default();
        let live = ScoreboardReading {
            detected: true,
            score: Some(0),
            opponent_score: Some(0),
            clock_secs: Some(300),
            ..Default::default()
        };
        // Never triggers while game is focused.
        assert!(!tracker.observe(&live, true));
        // Tabbed out for 2 absent ticks (replay / menu) then scoreboard reappears -> triggers!
        for _ in 0..2 {
            assert!(!tracker.observe(&blank, false));
        }
        assert!(tracker.observe(&live, false));
        // Subsequent steady ticks do not re-trigger.
        assert!(!tracker.observe(&live, false));
        // Second kickoff after another 2-tick goal/replay gap -> triggers again!
        for _ in 0..2 {
            assert!(!tracker.observe(&blank, false));
        }
        assert!(tracker.observe(&live, false));
    }

    #[test]
    fn dark_score_on_bright_yellow_panel_and_colors_are_read() {
        // Synthetic 420x80 scoreboard: blue left panel (#3366f5) with white `0`,
        // dark center (#181a20) with white `1:04`, yellow right panel (#e8eb24) with black `2`.
        let (w, h) = (560usize, 90usize);
        let mut bgra = vec![0u8; w * h * 4];
        let paint_rect = |buf: &mut [u8], x0: usize, y0: usize, x1: usize, y1: usize, rgb: [u8; 3]| {
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = (y * w + x) * 4;
                    buf[i] = rgb[2];
                    buf[i + 1] = rgb[1];
                    buf[i + 2] = rgb[0];
                    buf[i + 3] = 255;
                }
            }
        };
        paint_rect(&mut bgra, 0, 0, 180, h, [0x33, 0x66, 0xf5]);
        paint_rect(&mut bgra, 180, 0, 380, h, [0x18, 0x1a, 0x20]);
        paint_rect(&mut bgra, 380, 0, w, h, [0xe8, 0xeb, 0x24]);
        paint_rect(&mut bgra, 264, 35, 267, 39, [255, 255, 255]);
        paint_rect(&mut bgra, 264, 47, 267, 51, [255, 255, 255]);

        let draw_glyph = |buf: &mut [u8], pattern: &str, ox: usize, oy: usize, gw: usize, gh: usize, rgb: [u8; 3]| {
            let g = glyph_crop(pattern, gw, gh);
            for y in 0..gh {
                for x in 0..gw {
                    if g[y * gw + x] > 0 {
                        for (dy, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                            if x + dx < gw && y + dy < gh {
                                let i = ((oy + y + dy) * w + (ox + x + dx)) * 4;
                                buf[i] = rgb[2];
                                buf[i + 1] = rgb[1];
                                buf[i + 2] = rgb[0];
                                buf[i + 3] = 255;
                            }
                        }
                    }
                }
            }
        };

        // Left score `0` (white on blue)
        draw_glyph(&mut bgra, CLOCK_DIGITS[0].0, 90, 16, 42, 58, [255, 255, 255]);
        // Center clock `2:04` (white on dark)
        draw_glyph(&mut bgra, CLOCK_DIGITS[2].0, 224, 26, 34, 38, [255, 255, 255]);
        draw_glyph(&mut bgra, CLOCK_DIGITS[0].0, 273, 26, 34, 38, [255, 255, 255]);
        draw_glyph(&mut bgra, CLOCK_DIGITS[4].0, 312, 26, 34, 38, [255, 255, 255]);
        // Right score `2` (dark black on bright yellow)
        draw_glyph(&mut bgra, CLOCK_DIGITS[2].0, 430, 16, 42, 58, [18, 18, 18]);

        let luma = bgra_to_luma(&bgra);
        let reading = read_scoreboard_from_frame(&luma, Some(&bgra), w, h);
        assert_eq!(reading.clock_secs, Some(124));
        assert_eq!(reading.score, Some(0));
        assert_eq!(reading.opponent_score, Some(2));
        assert!(reading.detected);
        assert_eq!(reading.score_color.as_deref(), Some("#3366f5"));
        assert_eq!(reading.opponent_score_color.as_deref(), Some("#e8eb24"));
    }
}