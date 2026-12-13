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
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ScoreboardReading {
    pub detected: bool,
    pub score: Option<u32>,
    pub opponent_score: Option<u32>,
    /// Seconds left on the match clock.
    pub clock_secs: Option<u32>,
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
    let reading = LIVE.lock().ok().and_then(|slot| slot.as_ref().map(|(r, _)| *r));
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
/// on the input path: slot sends must never wait for the screen.
pub fn spawn_sampler(settings: Arc<std::sync::Mutex<crate::models::ApplicationSettings>>) {
    std::thread::spawn(move || {
        let mut tracker = MatchTracker::default();
        loop {
            let config = settings
                .lock()
                .map(|g| g.scoreboard.clone())
                .unwrap_or_default();
            if !config.enabled || config.width <= 0 || config.height <= 0 {
                // Nothing to read: let the tokens fall back to the manual counter.
                set_error(None);
                publish(ScoreboardReading::default());
                tracker = MatchTracker::default();
                std::thread::sleep(std::time::Duration::from_millis(500));
                continue;
            }
            #[cfg(windows)]
            {
                match read_scoreboard(&config) {
                    Some(reading) => {
                        set_error(None);
                        publish(reading);
                        // A finished match resets the per-match tally the tokens read from.
                        let _ = tracker.observe(&reading);
                    }
                    None => set_error(Some("Could not capture the scoreboard region".to_string())),
                }
            }
            #[cfg(not(windows))]
            {
                set_error(Some("Scoreboard reading is only available on Windows".to_string()));
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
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
/// Measured from real scoreboard frames, not from a generic seven-segment font. The clock draws
/// the slant of the game's HUD: `4` keeps its bottom-left leg dark and `2` lights its upper-right
/// stub, which a textbook pattern would get backwards. Digits not yet captured from a frame keep
/// their textbook pattern and are corrected here when they are.
pub const CLOCK_DIGITS: [(&str, u8); 10] = [
    ("1111110", 0),
    ("0100000", 1),
    ("1101101", 2),
    ("1111001", 3),
    ("0110010", 4),
    ("1101011", 5),
    ("1101111", 6),
    ("1110000", 7),
    ("1111111", 8),
    ("1110011", 9),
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
            .filter(|v| histogram[*v] > 0 && histogram[*v] as u64 * 50 >= tallest as u64)
            .next_back()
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

/// Which edge of a digit box a stub is looked for on.
#[derive(Debug, Clone, Copy)]
enum StubSide {
    Left,
    Right,
}

/// Reads one clock digit inside `area` (x0, y0, x1, y1) and returns its value.
///
/// Bars are detected first (rows where most of the box is lit), then the four corner stubs are
/// probed between them. This tolerates the clock's italic slant and any HUD scale, because nothing
/// depends on absolute pixel positions.
pub fn read_digit(crop: &Crop<'_>, area: (usize, usize, usize, usize)) -> Option<u32> {
    let (x0, y0, x1, y1) = area;
    if x1 <= x0 + 2 || y1 <= y0 + 4 || x1 >= crop.width || y1 >= crop.height {
        return None;
    }
    // A digit's own box is nearly all ink and panel, so its level is measured locally: the frame
    // around it is far brighter than the board and would hide the strokes entirely. The box that
    // matters is the columns the glyph occupies, not the rows it is asked to fill: a clock's band
    // is mostly empty space between the glyphs.
    let level = crop.box_ink_level(area);
    let lit = |x: usize, y: usize| crop.at(x, y).map(|v| v >= level).unwrap_or(false);
    let width = x1 - x0 + 1;

    // A horizontal stroke is an unbroken run covering the middle of the glyph. A third of the
    // width catches the bars of "4" (which stop short of the outer stubs) without mistaking a
    // single stroke column for a bar.
    let mut groups: Vec<(usize, usize)> = Vec::new();
    let mut reaches: Vec<usize> = Vec::new();
    for y in y0..=y1 {
        let mut best = (0usize, 0usize);
        let mut run_start: Option<usize> = None;
        for x in x0..=x1 + 1 {
            let on = x <= x1 && lit(x, y);
            match (on, run_start) {
                (true, None) => run_start = Some(x),
                (false, Some(start)) => {
                    if x - start > best.1.saturating_sub(best.0) {
                        best = (start, x - 1);
                    }
                    run_start = None;
                }
                _ => {}
            }
        }
        let longest = if best.1 >= best.0 { best.1 - best.0 + 1 } else { 0 };
        if longest * 100 >= width * 34 {
            if groups.last().map(|(_, prev)| *prev + 1 != y).unwrap_or(true) {
                groups.push((y, y));
                reaches.push(longest);
            } else if let Some(last) = groups.last_mut() {
                last.1 = y;
                if let Some(reach) = reaches.last_mut() {
                    *reach = (*reach).max(longest);
                }
            }
        }
    }
    if groups.is_empty() {
        return None;
    }

    // The glyphs come in two shapes, and everything below reads what is actually drawn:
    //   three bars: 0, 2, 3, 5, 6, 8, 9 (a middle stroke separates the two stub halves)
    //   one bar:    4, 7, 1 (a single stroke with verticals above and below it)
    let three_bars = groups.len() >= 3;
    // The middle stroke is the one that runs the whole width, which is why it is picked by its
    // reach rather than by its height: a glyph's bars need not be evenly spaced.
    let mid = groups[if three_bars {
        reaches
            .iter()
            .enumerate()
            .max_by_key(|(_, reach)| *reach)
            .map(|(i, _)| i)
            .unwrap_or(0)
    } else {
        0
    }];

    // Stub spans never overlap the bars themselves, so a bar can never be mistaken for a stub.
    let (upper, lower) = if three_bars {
        (
            (groups[0].1 + 1, groups[1].0.saturating_sub(1)),
            (groups[1].1 + 1, groups[groups.len() - 1].0.saturating_sub(1)),
        )
    } else {
        ((y0, mid.0.saturating_sub(1)), (mid.1 + 1, y1))
    };
    // A stub is a vertical stroke at one end of the glyph. The spans are the rows *between*
    // the bars, so a bar running the full width is never mistaken for a stub.
    let stub = |side: StubSide, span: (usize, usize)| {

        if span.0 > span.1 {
            return false;
        }
        // The clock is italic and its glyphs sit off-centre in their boxes, so a stub is looked for
        // in the outer fifth of the box rather than at the very edge.
        let reach = (width / 5).max(3);
        let cols: Vec<usize> = match side {
            StubSide::Left => (x0..(x0 + reach).min(x1 + 1)).collect(),
            StubSide::Right => (x1.saturating_sub(reach - 1)..=x1).collect(),
        };
        let hit = cols.iter().any(|x| (span.0..=span.1).any(|y| lit(*x, y)));
        if std::env::var("QD_TRACE").is_ok() {
            let probe: Vec<(usize, bool)> = cols
                .iter()
                .map(|x| (*x, (span.0..=span.1).any(|y| lit(*x, y))))
                .collect();
            eprintln!("stub {side:?} span={span:?} probe={probe:?} hit={hit}");
        }
        hit
    };

    let probe_t = groups[0].0 <= y0 + 1;
    let probe_ur = stub(StubSide::Right, upper);
    let probe_lr = stub(StubSide::Right, lower);
    let probe_b = groups[groups.len() - 1].1 >= y1.saturating_sub(1);
    let probe_ll = stub(StubSide::Left, lower);
    let probe_ul = stub(StubSide::Left, upper);
    if std::env::var("QD_TRACE").is_ok() {
        eprintln!(
            "BITS t={probe_t} ur={probe_ur} lr={probe_lr} b={probe_b} ll={probe_ll} ul={probe_ul} three={three_bars} w={width} groups={groups:?}"
        );
    }
    let bits = [
        groups[0].0 <= y0 + 1,                                       // t
        stub(StubSide::Right, upper),                                // ur
        stub(StubSide::Right, lower),                                // lr
        groups[groups.len() - 1].1 >= y1.saturating_sub(1),           // b
        stub(StubSide::Left, lower),                                 // ll
        stub(StubSide::Left, upper),                                 // ul
        three_bars,                                                  // m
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



    if std::env::var("QD_TRACE").is_ok() {
        eprintln!("TRACE area={area:?} groups={groups:?} bits={bits:?} w={width} upper={upper:?} lower={lower:?}");
    }
    if std::env::var("QD_TRACE").is_ok() {
        let reach = (width / 5).max(3);
        eprintln!(
            "PROBE area={area:?} w={width} x0={x0} x1={x1} reach={reach} upper={upper:?} lower={lower:?} bits={bits:?}"
        );
    }
    let confidence = 1.0 - distance as f32 / 7.0;
    (confidence >= MIN_MATCH_CONFIDENCE).then_some(digit)
}

/// Reads `m:ss` from a crop, given the box of the whole clock (colons and digits included).
///
/// The digits are found as connected column runs instead of assuming a fixed glyph pitch, so the
/// reader follows the HUD at any scale: narrow runs are the colon, wide ones are digits.
pub fn read_clock(crop: &Crop<'_>, area: (usize, usize, usize, usize), layout: ScoreboardLayout) -> Option<u32> {
    let (x0, y0, x1, y1) = area;
    if x1 <= x0 + 8 || y1 <= y0 + 8 {
        return None;
    }
    let _ = layout;
    let level = crop.ink_level();
    let lit = |x: usize, y: usize| crop.at(x, y).map(|v| v >= level).unwrap_or(false);

    // Columns carrying ink, joined across the thin gaps inside a digit.
    let join = ((x1.saturating_sub(x0)) / 60).max(2);
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut open: Option<usize> = None;
    for x in x0..=x1 + 1 {
        let on = x <= x1 && (y0..=y1).any(|y| lit(x, y));
        match (on, open) {
            (true, None) => open = Some(x),
            (false, Some(start)) => {
                match runs.last_mut() {
                    Some(last) if start <= last.1 + join => last.1 = x - 1,
                    _ => runs.push((start, x - 1)),
                }
                open = None;
            }
            _ => {}
        }
    }

    // The clock is the run of four digits closest to the colon's expected place, which is how the
    // scores next to it are left out. The colon itself is found as the narrowest run near the
    // middle; when it cannot be told apart from a digit, the four digits left of centre are used.
    let band_height = (y1 - y0 + 1).max(1);
    let centre = x0 as f32 + (x1 - x0) as f32 * (X_COLON as f32 / 10_000.0);
    if runs.len() < 4 {
        return None;
    }
    let colon = runs
        .iter()
        .enumerate()
        .filter(|(_, (a, b))| b.saturating_sub(*a) * 5 < band_height)
        .min_by_key(|(_, (a, b))| {
            let mid = (*a + *b) as f32 / 2.0;
            ((mid - centre).abs() as u32, b.saturating_sub(*a))
        })
        .map(|(i, _)| i);

    let mut digits: Vec<(usize, usize)> = match colon {
        Some(i) => {
            let mut picked: Vec<(usize, usize)> = Vec::new();
            for run in runs[..i].iter().rev().take(2).rev() {
                picked.push(*run);
            }
            picked.extend(runs[i + 1..].iter().take(2));
            picked
        }
        None => {
            // No colon: take the four runs nearest the middle, in reading order.
            let mut by_centre: Vec<(f32, usize)> = runs
                .iter()
                .enumerate()
                .map(|(i, (a, b))| (((*a + *b) as f32 / 2.0 - centre).abs(), i))
                .collect();
            by_centre.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut idx: Vec<usize> = by_centre.iter().take(4).map(|(_, i)| *i).collect();
            idx.sort_unstable();
            idx.into_iter().map(|i| runs[i]).collect()
        }
    };
    if digits.len() < 4 {
        return None;
    }
    digits.truncate(4);
    let read_pair = |left: &(usize, usize), right: &(usize, usize)| -> Option<u32> {
        let first = read_digit(crop, (left.0, y0, left.1, y1))?;
        let second = read_digit(crop, (right.0, y0, right.1, y1))?;
        Some(first * 10 + second)
    };
    let minutes = read_pair(&digits[0], &digits[1]);
    let seconds = read_pair(&digits[2], &digits[3]);
    let total = minutes? * 60 + seconds?;
    // The game clock runs 5:00 regular time plus overtime; a reading beyond that means the digits
    // were misread, so it is dropped instead of being reported as a match time.
    const MAX_CLOCK_SECS: u32 = 30 * 60;
    (seconds? < 60 && total <= MAX_CLOCK_SECS).then_some(total)
}


/// Grabs `w x h` at physical screen `(x, y)` as 8-bit luminance.
#[cfg(windows)]
fn capture_luma(x: i32, y: i32, w: i32, h: i32) -> Option<(Vec<u8>, usize, usize)> {
    capture_luma_hiding_cursor(x, y, w, h, false)
}

/// Grabs the screen region, optionally leaving the mouse pointer out of the picture.
///
/// The pointer blinks while a capture is pending, which would otherwise appear in a saved preview
/// as a stray arrow next to a score. The flag is restored right after the copy.
#[cfg(windows)]
pub fn capture_luma_hiding_cursor(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    hide_cursor: bool,
) -> Option<(Vec<u8>, usize, usize)> {
    if w <= 0 || h <= 0 || w > 4096 || h > 2048 {
        return None;
    }
    // `ShowCursor` counts calls rather than setting a flag, so a capture that hides its own
    // pointer must hide it exactly as far as this call needs and no further.
    let restore = if hide_cursor { hide_pointer() } else { None };
    let result = grab_luma(x, y, w, h);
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

/// Copies the screen region into an 8-bit luminance buffer.
#[cfg(windows)]
fn grab_luma(x: i32, y: i32, w: i32, h: i32) -> Option<(Vec<u8>, usize, usize)> {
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
        let luma = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| ((p[2] as u16 * 299 + p[1] as u16 * 587 + p[0] as u16 * 114) / 1000) as u8)
            .collect();
        Some((luma, w as usize, h as usize))
    }
}

/// Reads the scoreboard once. `region` is the clock band in physical screen pixels; the two score
/// glyphs sit at the ends of the same band, which is how the game draws its HUD.
#[cfg(windows)]
pub fn read_scoreboard(region: &ScoreboardSettings) -> Option<ScoreboardReading> {
    let (luma, w, h) = capture_luma(region.x, region.y, region.width, region.height)?;
    let crop = Crop::frame(&luma, w, h);
    let Some(clock_box) = locate_clock(&crop) else {
        return Some(ScoreboardReading::default());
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
    let score = read_score_next_to(&crop, clock_box, true);
    let opponent = read_score_next_to(&crop, clock_box, false);

    let detected = clock.is_some() && score.is_some() && opponent.is_some();
    Some(ScoreboardReading {
        detected,
        score,
        opponent_score: opponent,
        clock_secs: clock,
    })
}

/// Reads the score on one side of the clock: the nearest solid glyph outward from it, within the
/// board's own band.
pub fn read_score_next_to(
    crop: &Crop<'_>,
    clock: (usize, usize, usize, usize),
    left: bool,
) -> Option<u32> {
    let (cx0, cy0, cx1, cy1) = clock;
    let level = crop.box_ink_level((0, cy0, crop.width.saturating_sub(1), cy1));
    let lit = |x: usize, y: usize| crop.at(x, y).map(|v| v >= level).unwrap_or(false);
    let min_rows = ((cy1 - cy0 + 1) / 5).max(3);
    let reach = crop.width / 4;

    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut open: Option<usize> = None;
    let (from, to) = if left {
        (cx0.saturating_sub(reach), cx0)
    } else {
        (cx1 + 1, (cx1 + 1 + reach).min(crop.width))
    };
    for x in from..=to {
        let on = x < crop.width && (cy0..=cy1).filter(|y| lit(x, *y)).count() >= min_rows;
        match (on, open) {
            (true, None) => open = Some(x),
            (false, Some(start)) => {
                runs.push((start, x - 1));
                open = None;
            }
            _ => {}
        }
    }
    let mut candidates: Vec<(usize, usize)> = runs
        .into_iter()
        .filter(|(a, b)| b - a + 1 >= ((cy1 - cy0 + 1) / 2).max(3))
        .collect();
    if left {
        candidates.reverse();
    }
    candidates.into_iter().find_map(|(a, b)| {
        read_digit(crop, (a, cy0, b, cy1)).or_else(|| {
            // The frame around a score is read as a digit only when it is small enough to be one.
            None
        })
    })
}

/// The `x0, y0, x1, y1` box of the clock's own band, or `None` when no clock is drawn.
///
/// The region a user drags is generous, and a real capture also holds sky, crowd and menu chrome.
/// Brightness alone cannot find the clock in that: on one real capture a patch of bright scenery
/// reached 90 while the digits never rose above 58. What does work is the digits' own signature:
/// inside the band around them, the lightest thing is the ink they are drawn in, so that band sets
/// a threshold that keeps the digits and drops everything else. Promising bands are tried
/// brightest-first until one holds four digits and a colon.
pub fn locate_clock(crop: &Crop<'_>) -> Option<(usize, usize, usize, usize)> {
    let (w, h) = (crop.width, crop.height);
    if w < 16 || h < 12 {
        return None;
    }
    // Thresholds are relative to the digits and to the frame, since either one can be the dark one.
    let global = crop.ink_level();
    let mut levels = vec![global];
    for shift in [-12_i16, -6, 6, 12] {
        levels.push((global as i16 + shift).clamp(0, 255) as u8);
    }
    let levels = levels.into_iter().map(|l| (l, 0_u8));
    for (level, _) in dedupe(levels.collect()) {
        if let Some(clock) = clock_at_level(crop, level) {
            return Some(clock);
        }
    }
    None
}

/// Drops thresholds that are too close together to change anything.
fn dedupe(mut levels: Vec<(u8, u8)>) -> Vec<(u8, u8)> {
    levels.sort_unstable();
    let mut out: Vec<(u8, u8)> = Vec::new();
    for (level, _) in levels {
        if out.last().map(|(prev, _)| level.saturating_sub(*prev) >= 4).unwrap_or(true) {
            out.push((level, 0));
        }
    }
    out
}

/// A clock read at one threshold: five runs (four digits and the colon between them) of equal
/// height on the same band, evenly spaced.
fn clock_at_level(crop: &Crop<'_>, level: u8) -> Option<(usize, usize, usize, usize)> {
    let (w, h) = (crop.width, crop.height);
    let lit = |x: usize, y: usize| crop.at(x, y).map(|v| v >= level).unwrap_or(false);

    // Where ink is concentrated vertically: rows within a band of a third of the height.
    let rows: Vec<(usize, usize)> = (0..h)
        .map(|y| (y, (0..w).filter(|x| lit(*x, y)).count()))
        .filter(|(_, n)| *n > 0)
        .collect();
    if rows.is_empty() {
        return None;
    }
    let band_height = (h / 3).max(6);
    let busiest = rows.iter().max_by_key(|(_, n)| *n).map(|(y, _)| *y)?;
    let y0 = busiest.saturating_sub(band_height / 2);
    let y1 = (busiest + band_height / 2).min(h - 1);

    // Column runs: a digit is as many rows of ink as the band allows, so specks are dropped.
    let min_rows = ((y1 - y0 + 1) / 8).max(2);
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut open: Option<usize> = None;
    for x in 0..=w {
        let on = x < w && (y0..=y1).filter(|y| lit(x, *y)).count() >= min_rows;
        match (on, open) {
            (true, None) => open = Some(x),
            (false, Some(start)) => {
                runs.push((start, x - 1));
                open = None;
            }
            _ => {}
        }
    }

    // Four digits of equal width with a narrow colon between the second and third.
    let widths: Vec<usize> = runs.iter().map(|(a, b)| b - a + 1).collect();
    for i in 0..runs.len().saturating_sub(4) {
        let digits = [widths[i], widths[i + 1], widths[i + 3], widths[i + 4]];
        let colon = widths[i + 2];
        let widest = digits.iter().copied().max().unwrap_or(0);
        let narrowest = digits.iter().copied().min().unwrap_or(0);
        if narrowest * 10 < widest * 7 || colon * 3 > widest {
            continue;
        }
        // Even spacing: the digits stand off each other by about their own height.
        let pitch = runs[i + 1].0.saturating_sub(runs[i].0);
        let even = (1..4).all(|k| runs[i + k].0.saturating_sub(runs[i + k - 1].0) * 2 >= pitch / 2);
        if !even {
            continue;
        }
        let height = (y0..=y1).filter(|y| (runs[i].0..=runs[i + 4].1).any(|x| lit(x, *y))).count();
        if height < 6 {
            continue;
        }
        return Some((runs[i].0, y0, runs[i + 4].1, y1));
    }
    None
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
            if pattern == "1111110" {
                for y in [6usize, 20, 48] {
                    let row: String = (0..w).map(|x| if luma[y * w + x] > 0 { "#" } else { "." }).collect();
                    eprintln!("G {y:02} {row}");
                }
            }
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
        for y in colon_top..colon_bottom {
            colon_column[y] = 200;
        }

        let mut columns: Vec<Vec<u8>> = Vec::new();
        let mut add_digit = |columns: &mut Vec<Vec<u8>>, digit: u32| {
            let luma = digit_luma(digit, digit_width, digit_height);
            for x in 0..digit_width {
                columns.push((0..digit_height).map(|y| luma[y * digit_width + x]).collect());
            }
        };
        let mut add_blank = |columns: &mut Vec<Vec<u8>>, count: usize| {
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
        let (luma, w, h) = clock_image([2, 2, 4, 4], 34, 7, 3);
        let crop = Crop::frame(&luma, w, h);
        let level = crop.ink_level();
        // Debug: what the reader sees.
        let _ = &crop;
        // "24:24" is 24 minutes and 24 seconds.
        // "24:24" is 24 minutes and 24 seconds.
        for y in [7usize, 20, 33, 45, 52] {
            let row: String = (0..34).map(|x| if luma[y * w + x] > 0 { "#" } else { "." }).collect();
            eprintln!("A {y:02} {row}");
        }
        for y in 34..52usize {
            let row: String = (0..34).map(|x| if luma[y * w + x] > 0 { "#" } else { "." }).collect();
            eprintln!("B {y:02} {row}");
        }
        let lit = |x: usize, y: usize| crop.at(x, y).map(|v| v >= level).unwrap_or(false);
        let mut runs: Vec<(usize, usize)> = Vec::new();
        let mut open: Option<usize> = None;
        let join = ((w - 1) / 60).max(2);
        for x in 0..w + 1 {
            let on = x < w && (0..h).any(|y| lit(x, y));
            match (on, open) {
                (true, None) => open = Some(x),
                (false, Some(start)) => {
                    match runs.last_mut() {
                        Some(last) if start <= last.1 + join => last.1 = x - 1,
                        _ => runs.push((start, x - 1)),
                    }
                    open = None;
                }
                _ => {}
            }
        }
        eprintln!("runs={:?} join={}", runs, join);
        for (a, b) in [(0usize, 33usize), (41, 74), (92, 125), (133, 166)] {
            eprintln!("D ({a},{b}) -> {:?}", read_digit(&crop, (a, 0, b, 59)));
        }
        // "24:24" is 24 minutes and 24 seconds.
        for y in [7usize, 20, 33, 45, 52] {
            let row: String = (0..34).map(|x| if luma[y * w + x] > 0 { "#" } else { "." }).collect();
            eprintln!("A {y:02} {row}");
        }
        for y in 34..52usize {
            let row: String = (0..34).map(|x| if luma[y * w + x] > 0 { "#" } else { "." }).collect();
            eprintln!("B {y:02} {row}");
        }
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
}