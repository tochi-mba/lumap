//! Aiming guidance and live aiming judge for [`super::Patchwork`].
//!
//! Unlike a one-shot check, [`AimJudge`] stays live as the camera moves: it gives a first
//! answer after ~3.2 s plus the camera's delay (continuing up to 6.4 s in faint daylight),
//! freezes guidance with **"Hold it still"** while the camera moves, updates the dots/rings and
//! camera-perspective arrow after ~2 s of holding still once the delay is known, and leaves
//! steady wall overlays (dots, rings, arrow, words) out of the rhythm sum.

use super::follow::Series;
use super::place::{self, Found, Laid};
use super::{
    Answer, Doubt, Judge, Look, Patchwork, Sighting, Square, Turn, ACROSS, COLS, DOWN, FLOOR,
    MAX_DELAY, ROUND, ROWS, SPOTS, SQUARES,
};
use crate::framing::Side;
use lumap_core::geom::{Homography, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Gentle initial wall brightness (`60 %` of 255) so a phone in a dark room does not burn out.
pub const GENTLE_LEVEL: u8 = 153;
/// Full white wall brightness used only after one round finds nothing.
pub const BRIGHT_LEVEL: u8 = 255;
/// Seconds of rhythm needed for the fast initial answer (before adding camera delay).
pub const FIRST_WINDOW: f64 = ROUND / 2.0;
/// Seconds of holding still before dots update once the camera's delay is known.
pub const SETTLE_WINDOW: f64 = 2.0;

/// Signal accent RGBA (`#D7FF3F`, matching `theme::SIGNAL`).
pub const SIGNAL_RGBA: [u8; 4] = [215, 255, 63, 255];
/// Empty ring RGBA on unseen or dark squares.
pub const RING_RGBA: [u8; 4] = [255, 255, 255, 255];

/// Adjacent-frame median spot delta above which a frame counts as moving (spot noise is ~0.6).
const MOTION_DELTA: f32 = 1.8;
/// Seconds of recent motion samples kept to tell continuous panning from a projector swap.
const MOTION_WINDOW: f64 = 0.48;
/// How long **"Hold it still"** lingers after motion stops before settling starts.
const MOTION_LINGER: f64 = 0.45;
/// Minimum frames in a settled 2 s window.
const MIN_SETTLED_FRAMES: usize = 10;
/// Minimum seconds between successive re-judgements while aiming.
const REJUDGE_EVERY: f64 = 0.25;
/// Seconds, after the camera's delay, until a new drawing is in its pictures for certain.
const REDRAWN: f64 = 0.1;

/// Camera-perspective arrow drawn on the wall, camera preview, and phone page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AimArrow {
    /// No arrow.
    #[default]
    None,
    /// Turn the camera left.
    Left,
    /// Turn the camera right.
    Right,
    /// Tilt the camera up.
    Up,
    /// Tilt the camera down.
    Down,
    /// Move the camera back.
    Back,
}

/// High-level state of the aiming guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AimKind {
    /// Gathering the first frames; no answer yet.
    #[default]
    Searching,
    /// Camera is moving; wait until it holds still.
    Moving,
    /// Camera sees part of the projection; follow the arrow/instruction.
    Guided,
    /// Camera sees every square.
    GotIt,
    /// Camera does not see the patchwork at all.
    NoSignal,
    /// Pictures are too bright, restless, stuck, or sparse to tell.
    Unsure,
}

/// Complete aiming guide shared identically by wall render, in-app preview, and phone page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AimGuide {
    /// Current aiming phase.
    pub kind: AimKind,
    /// Short wall/preview words (`<= 4` words, except `NoSignal`'s large prompt).
    pub words: String,
    /// Plain-English explanation for the camera card and screen readers.
    pub detail: String,
    /// Camera-perspective direction arrow.
    pub arrow: AimArrow,
    /// Signal border on the wall and previews (`true` on `GotIt`).
    pub border_signal: bool,
    /// Per-square state (`Seen` = dot, `OutOfView`/`Dark` = empty ring).
    pub squares: Option<[Square; SQUARES]>,
    /// Fitted projection corners in camera picture (`0..=1` both ways).
    pub corners: Option<[Vec2; 4]>,
    /// Orientation of the projection in the camera picture.
    pub turn: Option<Turn>,
    /// Measured camera delay in seconds, once known.
    pub delay: Option<f64>,
    /// Weakest light that would have been found, in grey levels.
    pub floor: f64,
    /// Doubt reason when `kind == AimKind::Unsure`.
    pub doubt: Option<Doubt>,
}

impl Default for AimGuide {
    fn default() -> Self {
        Self::searching()
    }
}

impl AimGuide {
    /// Initial searching guide before the first answer lands.
    #[must_use]
    pub fn searching() -> Self {
        Self {
            kind: AimKind::Searching,
            words: String::new(),
            detail: "Looking for the squares in the camera's picture.".into(),
            arrow: AimArrow::None,
            border_signal: false,
            squares: None,
            corners: None,
            turn: None,
            delay: None,
            floor: f64::INFINITY,
            doubt: None,
        }
    }

    /// Guidance while the camera is moving.
    #[must_use]
    pub fn moving(previous: Option<&Self>) -> Self {
        Self {
            kind: AimKind::Moving,
            words: "Hold it still".into(),
            detail: "Hold the camera still so lumap can read the squares.".into(),
            arrow: AimArrow::None,
            border_signal: false,
            squares: previous.and_then(|g| g.squares),
            corners: previous.and_then(|g| g.corners),
            turn: previous.and_then(|g| g.turn),
            delay: previous.and_then(|g| g.delay),
            floor: previous.map_or(f64::INFINITY, |g| g.floor),
            doubt: None,
        }
    }

    /// Builds an [`AimGuide`] from a [`Sighting`] and optional raw orientation.
    #[must_use]
    pub fn from_sighting(sighting: &Sighting, raw_turn: Option<Turn>) -> Self {
        match sighting.answer {
            Answer::All => {
                let mirrored = sighting.turn.is_some_and(|t| t.mirrored);
                let detail = if mirrored {
                    "It sees a reflection: every square is in view, mirrored.".into()
                } else {
                    "Sees all of it.".into()
                };
                Self {
                    kind: AimKind::GotIt,
                    words: "Got it".into(),
                    detail,
                    arrow: AimArrow::None,
                    border_signal: true,
                    squares: sighting.squares,
                    corners: sighting.corners,
                    turn: sighting.turn,
                    delay: sighting.delay,
                    floor: sighting.floor,
                    doubt: None,
                }
            }
            Answer::No => Self {
                kind: AimKind::NoSignal,
                words: "Can you read this? Then turn the camera towards it.".into(),
                detail: "Does not see the projector yet.".into(),
                arrow: AimArrow::None,
                border_signal: false,
                squares: None,
                corners: None,
                turn: None,
                delay: sighting.delay,
                floor: sighting.floor,
                doubt: None,
            },
            Answer::Unsure(doubt) => Self {
                kind: AimKind::Unsure,
                words: "Cannot tell".into(),
                detail: doubt.advice().into(),
                arrow: AimArrow::None,
                border_signal: false,
                squares: None,
                corners: None,
                turn: None,
                delay: sighting.delay,
                floor: sighting.floor,
                doubt: Some(doubt),
            },
            Answer::Part => {
                let (arrow, words) = part_direction(sighting, raw_turn);
                let detail = sighting.advice().unwrap_or_else(|| words.clone());
                Self {
                    kind: AimKind::Guided,
                    words,
                    detail,
                    arrow,
                    border_signal: false,
                    squares: sighting.squares,
                    corners: sighting.corners,
                    turn: sighting.turn.or(raw_turn),
                    delay: sighting.delay,
                    floor: sighting.floor,
                    doubt: None,
                }
            }
        }
    }

    /// Converts settled guidance back into a [`Sighting`] when saving answers.
    #[must_use]
    pub fn to_sighting(&self) -> Option<Sighting> {
        let answer = match self.kind {
            AimKind::GotIt => Answer::All,
            AimKind::Guided => Answer::Part,
            AimKind::NoSignal => Answer::No,
            AimKind::Unsure => Answer::Unsure(self.doubt?),
            AimKind::Searching | AimKind::Moving => return None,
        };
        Some(Sighting {
            answer,
            delay: self.delay,
            squares: self.squares,
            off: arrow_to_sides(self.arrow),
            turn: self.turn,
            corners: self.corners,
            floor: self.floor,
        })
    }
}

fn arrow_to_sides(arrow: AimArrow) -> Vec<Side> {
    match arrow {
        AimArrow::Left => vec![Side::Left],
        AimArrow::Right => vec![Side::Right],
        AimArrow::Up => vec![Side::Top],
        AimArrow::Down => vec![Side::Bottom],
        AimArrow::Back => vec![Side::Left, Side::Right],
        AimArrow::None => Vec::new(),
    }
}

fn part_direction(sighting: &Sighting, raw_turn: Option<Turn>) -> (AimArrow, String) {
    let has = |side: Side| sighting.off.contains(&side);
    if (has(Side::Left) && has(Side::Right)) || (has(Side::Top) && has(Side::Bottom)) {
        return (AimArrow::Back, "Move it back".into());
    }
    let vec = out_of_view_camera_vector(
        sighting.squares.as_ref(),
        sighting.corners.as_ref(),
        sighting.turn.or(raw_turn),
    );
    if !sighting.off.is_empty() {
        let side = pick_primary_side(&sighting.off, vec);
        return side_instruction(side);
    }
    if let Some((cx, cy)) = vec {
        let side = if cx.abs() >= cy.abs() {
            if cx < 0.0 {
                Side::Left
            } else {
                Side::Right
            }
        } else if cy < 0.0 {
            Side::Top
        } else {
            Side::Bottom
        };
        return side_instruction(side);
    }
    let has_dark = sighting
        .squares
        .as_ref()
        .is_some_and(|sq| sq.contains(&Square::Dark));
    if has_dark {
        return (AimArrow::None, "Something in the light".into());
    }
    if sighting.turn.or(raw_turn).is_some_and(|t| t.mirrored) {
        return (AimArrow::None, "It sees a reflection".into());
    }
    (AimArrow::Back, "Move it back".into())
}

fn side_instruction(side: Side) -> (AimArrow, String) {
    match side {
        Side::Left => (AimArrow::Left, "Turn it left".into()),
        Side::Right => (AimArrow::Right, "Turn it right".into()),
        Side::Top => (AimArrow::Up, "Turn it up".into()),
        Side::Bottom => (AimArrow::Down, "Turn it down".into()),
    }
}

fn pick_primary_side(off: &[Side], cam_vec: Option<(f64, f64)>) -> Side {
    if off.len() == 1 {
        return off[0];
    }
    if let Some((cx, cy)) = cam_vec {
        let best = off.iter().copied().max_by(|a, b| {
            let score = |s: Side| match s {
                Side::Left => -cx,
                Side::Right => cx,
                Side::Top => -cy,
                Side::Bottom => cy,
            };
            score(*a).total_cmp(&score(*b))
        });
        if let Some(side) = best {
            return side;
        }
    }
    off[0]
}

/// Computes the camera-space vector pointing toward `OutOfView` squares, turned by how the
/// projection sits in the camera's picture.
fn out_of_view_camera_vector(
    squares: Option<&[Square; SQUARES]>,
    corners: Option<&[Vec2; 4]>,
    turn: Option<Turn>,
) -> Option<(f64, f64)> {
    let squares = squares?;
    let (mut px, mut py, mut n) = (0.0, 0.0, 0.0);
    for (i, sq) in squares.iter().enumerate() {
        if *sq == Square::OutOfView {
            px += (i % COLS) as f64 - (COLS as f64 - 1.0) / 2.0;
            py += (i / COLS) as f64 - (ROWS as f64 - 1.0) / 2.0;
            n += 1.0;
        }
    }
    if n == 0.0 {
        return None;
    }
    if let Some(c) = corners {
        let rx = ((c[1].x - c[0].x) + (c[2].x - c[3].x)) * 0.5;
        let ry = ((c[1].y - c[0].y) + (c[2].y - c[3].y)) * 0.5;
        let dx = ((c[3].x - c[0].x) + (c[2].x - c[1].x)) * 0.5;
        let dy = ((c[3].y - c[0].y) + (c[2].y - c[1].y)) * 0.5;
        let r_len = rx.hypot(ry).max(1e-9);
        let d_len = dx.hypot(dy).max(1e-9);
        return Some((
            (rx / r_len) * px + (dx / d_len) * py,
            (ry / r_len) * px + (dy / d_len) * py,
        ));
    }
    Some(turn_vector(px, py, turn.unwrap_or_default()))
}

fn turn_vector(px: f64, py: f64, turn: Turn) -> (f64, f64) {
    let mx = if turn.mirrored { -px } else { px };
    match turn.quarters % 4 {
        1 => (-py, mx),
        2 => (-mx, -py),
        3 => (py, -mx),
        _ => (mx, py),
    }
}

/// Live aiming judge supporting fast initial answers, motion freeze, and settled 2 s updates.
#[derive(Debug, Clone)]
pub struct AimJudge {
    judge: Judge,
    known_delay: Option<f64>,
    first_settled: bool,
    overlay_active: bool,
    motion_deltas: VecDeque<(f64, f32)>,
    moving_until: f64,
    still_since: Option<f64>,
    /// When what lumap itself draws over the squares last changed.
    redrawn_at: f64,
    /// Nothing may be drawn over the squares: see [`AimJudge::wants_bare_wall`].
    bare_wall: bool,
    last_judged_at: f64,
    last_guide: AimGuide,
    raw_turn: Option<Turn>,
}

impl AimJudge {
    /// Creates an aiming judge for `patchwork`.
    #[must_use]
    pub fn new(patchwork: Patchwork) -> Self {
        Self {
            judge: Judge::new(patchwork),
            known_delay: None,
            first_settled: false,
            overlay_active: false,
            motion_deltas: VecDeque::new(),
            moving_until: -1.0,
            still_since: None,
            redrawn_at: f64::NEG_INFINITY,
            bare_wall: false,
            last_judged_at: -1.0,
            last_guide: AimGuide::searching(),
            raw_turn: None,
        }
    }

    /// Tells the judge whether steady dots/rings/text are currently drawn on the wall so those
    /// spots are left out of the rhythm sum.
    pub fn set_overlay_active(&mut self, active: bool) {
        self.overlay_active = active;
    }

    /// Tells the judge that the dots, rings, words or border on the wall are others from `at`
    /// on. Drawing them lights and darkens the wall out of step with the rhythm, so a settled
    /// answer is worked out from pictures of one drawing only, never from before and after.
    pub fn redrawn(&mut self, at: f64) {
        self.redrawn_at = at;
    }

    /// True while nothing may be drawn over the squares: one that did not send its light back
    /// lies where the words go, and only a bare wall says whether it does now.
    #[must_use]
    pub fn wants_bare_wall(&self) -> bool {
        self.bare_wall
    }

    /// Adds a new camera picture (`width * height * 4` RGBA) at `at` seconds.
    pub fn push(&mut self, (width, height): (u32, u32), rgba: &[u8], at: f64) {
        let prev_at = self.judge.looks.back().map(|p| p.at);
        let prev_len = self.judge.looks.len();
        let prev = self.judge.looks.back().cloned();
        self.judge.push((width, height), rgba, at);
        if self.judge.looks.len() == prev_len && prev_at.is_some_and(|p| (p - at).abs() < 1e-9) {
            return;
        }
        let Some(curr) = self.judge.looks.back() else {
            return;
        };
        if let Some(prev) = prev {
            let skip = self.skip_mask();
            let p50 = median_spot_delta(&prev.spots, &curr.spots, &skip);
            self.motion_deltas.push_back((at, p50));
            while self
                .motion_deltas
                .front()
                .is_some_and(|(t, _)| at - *t > MOTION_WINDOW)
            {
                self.motion_deltas.pop_front();
            }
            let bursts = self
                .motion_deltas
                .iter()
                .filter(|(_, d)| *d > MOTION_DELTA)
                .count();
            if bursts >= 5 {
                self.moving_until = at + MOTION_LINGER;
                self.still_since = None;
            } else if at >= self.moving_until && p50 <= MOTION_DELTA {
                self.still_since.get_or_insert(at);
            }
        } else {
            self.still_since.get_or_insert(at);
        }
    }

    /// Takes over what `from`, a copy of this judge that worked out a [`AimJudge::verdict`]
    /// elsewhere, learned by it: the camera's delay, that a first answer was given, when it was
    /// last judged and what was said. The pictures added here meanwhile stay.
    pub fn learn(&mut self, from: Self) {
        self.known_delay = from.known_delay;
        self.first_settled = from.first_settled;
        self.last_judged_at = from.last_judged_at;
        self.last_guide = from.last_guide;
        self.raw_turn = from.raw_turn;
        self.bare_wall = from.bare_wall;
    }

    /// Returns the latest aiming guide once an answer is ready, or `Some(Moving)` while moving.
    pub fn verdict(&mut self) -> Option<AimGuide> {
        let now = self.judge.looks.back()?.at;
        if now < self.moving_until {
            let guide = AimGuide::moving(Some(&self.last_guide));
            self.last_guide = guide.clone();
            self.bare_wall = false;
            return Some(guide);
        }
        if now - self.last_judged_at < REJUDGE_EVERY && self.last_judged_at >= 0.0 {
            return (self.last_guide.kind != AimKind::Searching).then(|| self.last_guide.clone());
        }
        let skip = self.skip_mask();
        if self.known_delay.is_none() && !self.first_settled {
            return self.judge_initial(now, &skip);
        }
        self.judge_settled(now, &skip)
    }

    /// What stood still in the pictures judged so far.
    #[must_use]
    pub fn still(&self) -> super::Still {
        self.judge.still()
    }

    fn judge_initial(&mut self, now: f64, skip: &[bool]) -> Option<AimGuide> {
        if now < FIRST_WINDOW {
            return None;
        }
        self.last_judged_at = now;
        let late = now >= ROUND + MAX_DELAY;
        if !self.judge.evenly() {
            return late.then(|| self.finish_doubt(Doubt::FewPictures, f64::INFINITY));
        }
        if self.judge.stuck() {
            let doubt = if self.judge.burnt() {
                Doubt::TooBright
            } else {
                Doubt::Stuck
            };
            return late.then(|| self.finish_doubt(doubt, f64::INFINITY));
        }
        let series = Series::new_masked(&self.judge.looks, skip);
        let cap = if late {
            MAX_DELAY
        } else {
            (now - FIRST_WINDOW).min(MAX_DELAY)
        };
        let best = series.best_up_to(cap);
        let floor = best.floor();
        if best.both_ways() && now >= FIRST_WINDOW + best.delay {
            match place::lay(
                &best,
                &self.judge.patchwork,
                self.judge.aspect,
                self.last_guide.squares.as_ref(),
            ) {
                Found::Laid(laid) => {
                    self.known_delay = Some(best.delay);
                    self.first_settled = true;
                    return Some(self.store_laid(laid, best.delay, floor));
                }
                Found::Unclear if late => {
                    self.first_settled = true;
                    return Some(self.finish_doubt(Doubt::Unclear, floor));
                }
                _ => {}
            }
            if late && best.patches() >= 4 && best.strength() > FLOOR {
                self.first_settled = true;
                return Some(self.finish_doubt(Doubt::Unclear, floor));
            }
        }
        if !late {
            return None;
        }
        self.first_settled = true;
        if self.judge.burnt() {
            return Some(self.finish_doubt(Doubt::TooBright, floor));
        }
        if floor > FLOOR {
            return Some(self.finish_doubt(Doubt::Restless, floor));
        }
        Some(self.finish_no_signal(floor))
    }

    fn judge_settled(&mut self, now: f64, skip: &[bool]) -> Option<AimGuide> {
        let redrawn = self.redrawn_at + self.known_delay.unwrap_or(0.0) + REDRAWN;
        let still_start = self.still_since?.max(redrawn);
        let span = now - still_start;
        if span < SETTLE_WINDOW {
            return (self.last_guide.kind != AimKind::Searching).then(|| self.last_guide.clone());
        }
        // On a wall left bare for a square that was dark, only the newest pictures count: the
        // ones from before whatever stood there went would outweigh them for seconds.
        let from = if self.bare_wall {
            still_start.max(now - SETTLE_WINDOW)
        } else {
            still_start
        };
        let window: VecDeque<Look> = self
            .judge
            .looks
            .iter()
            .filter(|l| l.at >= from)
            .cloned()
            .collect();
        if window.len() < MIN_SETTLED_FRAMES {
            return (self.last_guide.kind != AimKind::Searching).then(|| self.last_guide.clone());
        }
        self.last_judged_at = now;
        if looks_stuck(&window) {
            let doubt = if looks_burnt(&window) {
                Doubt::TooBright
            } else {
                Doubt::Stuck
            };
            return Some(self.finish_doubt(doubt, f64::INFINITY));
        }
        let series = Series::new_masked(&window, skip);
        let best = match self.known_delay {
            Some(d) => series.best_around(d, 0.2),
            None => series.best_up_to((span - FIRST_WINDOW).clamp(0.0, MAX_DELAY)),
        };
        let floor = best.floor();
        let ready_for_no_delay = self.known_delay.is_some() || span >= FIRST_WINDOW + best.delay;
        if best.both_ways() && ready_for_no_delay {
            if let Found::Laid(laid) = place::lay(
                &best,
                &self.judge.patchwork,
                self.judge.aspect,
                self.last_guide.squares.as_ref(),
            ) {
                if self.known_delay.is_none() {
                    self.known_delay = Some(best.delay);
                }
                if self.overlay_active && self.went_dark(&laid.squares) {
                    // It may be the drawing beside it: the bare wall says, before anybody is told.
                    self.bare_wall = true;
                    return Some(self.last_guide.clone());
                }
                return Some(self.store_laid(laid, best.delay, floor));
            }
        }
        let wait_limit = match self.known_delay {
            Some(d) if floor <= FLOOR => (SETTLE_WINDOW + 0.6).max(d + 1.0),
            _ => ROUND + MAX_DELAY,
        };
        if span < wait_limit {
            return (self.last_guide.kind != AimKind::Searching).then(|| self.last_guide.clone());
        }
        if looks_burnt(&window) {
            return Some(self.finish_doubt(Doubt::TooBright, floor));
        }
        if floor > FLOOR {
            return (span >= ROUND)
                .then(|| self.finish_doubt(Doubt::Restless, floor))
                .or_else(|| {
                    (self.last_guide.kind != AimKind::Searching).then(|| self.last_guide.clone())
                });
        }
        Some(self.finish_no_signal(floor))
    }

    /// Whether a square that was seen last sends no light back in `squares`.
    fn went_dark(&self, squares: &[Square; SQUARES]) -> bool {
        let before = self.last_guide.squares.iter().flatten();
        let mut pairs = before.zip(squares);
        pairs.any(|(before, now)| (*before, *now) == (Square::Seen, Square::Dark))
    }

    fn store_laid(&mut self, laid: Laid, delay: f64, floor: f64) -> AimGuide {
        let answer = laid.answer();
        let raw_turn = laid.raw_turn;
        self.raw_turn = Some(raw_turn);
        let sighting = Sighting {
            answer,
            delay: Some(delay),
            squares: Some(laid.squares),
            off: laid.off,
            turn: laid.turn,
            corners: Some(laid.corners),
            floor,
        };
        let guide = AimGuide::from_sighting(&sighting, Some(raw_turn));
        let hid = place::covered(&laid.corners, &drawn_over(&guide));
        let unread = |(hid, square): (&bool, &Square)| *hid && *square != Square::Seen;
        self.bare_wall = hid.iter().zip(&laid.squares).any(unread);
        self.last_guide = guide.clone();
        guide
    }

    fn finish_doubt(&mut self, doubt: Doubt, floor: f64) -> AimGuide {
        let mut guide =
            AimGuide::from_sighting(&Sighting::only(Answer::Unsure(doubt), floor), None);
        guide.delay = self.known_delay;
        self.last_guide = guide.clone();
        self.bare_wall = false;
        guide
    }

    fn finish_no_signal(&mut self, floor: f64) -> AimGuide {
        let mut guide = AimGuide::from_sighting(&Sighting::only(Answer::No, floor), None);
        guide.delay = self.known_delay;
        self.last_guide = guide.clone();
        self.bare_wall = false;
        guide
    }

    /// Spots covered by steady wall overlays (dots, rings, arrow, words) so they are left out of
    /// the rhythm sum.
    fn skip_mask(&self) -> Vec<bool> {
        if self.overlay_active {
            drawn_over(&self.last_guide)
        } else {
            vec![false; SPOTS]
        }
    }
}

/// The spots of the picture that the dots, rings, arrow and words of `guide` fall on.
fn drawn_over(guide: &AimGuide) -> Vec<bool> {
    let mut skip = vec![false; SPOTS];
    let Some(corners) = guide.corners else {
        return skip;
    };
    let Ok(map) = Homography::unit_square_to(corners) else {
        return skip;
    };
    let has_squares = guide.squares.is_some();
    let has_banner = !guide.words.is_empty() || guide.arrow != AimArrow::None;
    for (spot, slot) in skip.iter_mut().enumerate().take(SPOTS) {
        let cam_p = Vec2::new(
            ((spot % ACROSS) as f64 + 0.5) / ACROSS as f64,
            ((spot / ACROSS) as f64 + 0.5) / DOWN as f64,
        );
        let Some(proj) = map.unmap(cam_p) else {
            continue;
        };
        if !(0.0..=1.0).contains(&proj.x) || !(0.0..=1.0).contains(&proj.y) {
            continue;
        }
        if has_banner && (0.24..=0.76).contains(&proj.x) && (0.38..=0.62).contains(&proj.y) {
            *slot = true;
            continue;
        }
        if has_squares {
            let col = (proj.x * COLS as f64).floor().clamp(0.0, (COLS - 1) as f64);
            let row = (proj.y * ROWS as f64).floor().clamp(0.0, (ROWS - 1) as f64);
            let cx = (col + 0.5) / COLS as f64;
            let cy = (row + 0.5) / ROWS as f64;
            let dx = (proj.x - cx) * COLS as f64;
            let dy = (proj.y - cy) * ROWS as f64;
            if dx.hypot(dy) <= 0.24 {
                *slot = true;
            }
        }
    }
    skip
}

fn median_spot_delta(a: &[f32], b: &[f32], skip: &[bool]) -> f32 {
    let (mut sum_a, mut sum_b, mut count) = (0.0f32, 0.0f32, 0.0f32);
    for (i, (&va, &vb)) in a.iter().zip(b).enumerate() {
        if skip.get(i).copied().unwrap_or(false) {
            continue;
        }
        sum_a += va;
        sum_b += vb;
        count += 1.0;
    }
    if count < 1.0 {
        return 0.0;
    }
    let (mean_a, mean_b) = (sum_a / count, sum_b / count);
    let mut deltas: Vec<f32> = a
        .iter()
        .zip(b)
        .enumerate()
        .filter(|(i, _)| !skip.get(*i).copied().unwrap_or(false))
        .map(|(_, (&va, &vb))| ((vb - mean_b) - (va - mean_a)).abs())
        .collect();
    deltas.sort_by(f32::total_cmp);
    deltas.get(deltas.len() / 2).copied().unwrap_or(0.0)
}

fn looks_stuck(looks: &VecDeque<Look>) -> bool {
    let first = looks.front().map(|l| &l.spots);
    looks.iter().all(|l| Some(&l.spots) == first)
}

fn looks_burnt(looks: &VecDeque<Look>) -> bool {
    let white = |l: &Look| l.spots.iter().filter(|v| **v >= 250.0).count();
    let all: usize = looks.iter().map(white).sum();
    all * 3 > looks.len().max(1) * SPOTS
}

#[cfg(test)]
#[path = "aim_tests.rs"]
mod tests;
