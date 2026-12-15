//! The glow on the real wall that shows the place a press would change, while its control is
//! pointed at: an edge of the room in the library, or any other place in a picture.
//!
//! It is asked for anew every frame and goes by itself the moment nobody asks, so it cannot be
//! left behind: not by the pointer leaving the window, the panel closing, the app losing the
//! focus or show mode starting. It comes and goes over a fraction of a second, so running the
//! pointer down a list never flashes the wall.

use super::Editor;
use lumap_core::geom::Vec2;
use std::time::{Duration, Instant};

/// How long the glow takes to come, and to go.
const COMES: f32 = 0.35;
const GOES: f32 = 0.2;
/// The longest step one frame may make, so a frame that took long does not make it jump.
const STEP: Duration = Duration::from_millis(60);
/// How often a glow that stands still is looked at again, so it goes even when the window it
/// was asked for in says nothing more.
const LOOK_AGAIN: Duration = Duration::from_millis(250);

/// One place glowing.
#[derive(Debug, Clone, PartialEq)]
struct Spot {
    projector: String,
    quad: [Vec2; 4],
    /// 0 to 1.
    level: f32,
}

/// Where the wall glows for the edge pointed at.
#[derive(Debug, Default)]
pub struct EdgeGlow {
    /// What was pointed at since the frame began.
    asked: Option<(String, [Vec2; 4])>,
    spots: Vec<Spot>,
    moved_at: Option<Instant>,
    /// The person asked to see it over the ambient scene.
    over_ambient: bool,
    /// Whether a list asked about the ambient scene since the frame began.
    list_open: bool,
}

/// Whether the wall may glow for the edge pointed at, and if not, why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlowRule {
    /// It may.
    Free,
    /// The ambient scene is on the wall: only once the person asks for it.
    AskFirst,
    /// A show or a game is on, or the wall is needed for a scan or a check.
    Busy,
}

impl Editor {
    /// Starts a frame: what was pointed at before no longer counts.
    pub fn begin_edge_glow(&mut self) {
        self.edge_glow.asked = None;
        self.edge_glow.list_open = false;
    }

    /// Makes `quad` (shares of the picture of `projector`) glow on the wall, for this frame.
    pub fn glow_at(&mut self, projector: &str, quad: [Vec2; 4]) {
        self.edge_glow.asked = Some((projector.to_string(), quad));
    }

    /// Whether the glow was asked for over the ambient scene. Reading it keeps the answer for
    /// as long as a list that shows it is open; after that it must be asked for again.
    pub fn edge_glow_over_ambient(&mut self) -> bool {
        self.edge_glow.list_open = true;
        self.edge_glow.over_ambient
    }

    /// Asks for the glow over the ambient scene, or no longer.
    pub fn set_edge_glow_over_ambient(&mut self, on: bool) {
        self.edge_glow.over_ambient = on;
    }

    /// Whether the wall may glow now.
    #[must_use]
    pub fn edge_glow_rule(&self) -> GlowRule {
        let checking = matches!(
            self.game.beacon_view,
            Some(crate::scan::beacon::BeaconView::Running(_))
        );
        // Being edited, a list stepped by hand is no show: only one that plays by itself is.
        let show = if self.show_mode {
            self.show_has_the_room()
        } else {
            self.show_running() || self.cues.is_fading()
        };
        if self.project.blackout
            || show
            || self.wall_is_needed()
            || self.wall_is_borrowed()
            || checking
            || self.sync_flash.is_some()
            || self.stage.wall_held
            || self.project.game.enabled
            || self.builtin_game_active()
        {
            GlowRule::Busy
        } else if self.show_mode || self.ambient.mix() > 0.0 {
            GlowRule::AskFirst
        } else {
            GlowRule::Free
        }
    }

    /// Ends the panels' part of a frame: moves the glow towards what was pointed at. `busy` is
    /// what only the app knows, a scan or a check under way. Returns how soon the next frame
    /// must come while anything glows: at once while it moves.
    pub fn settle_edge_glow(&mut self, now: Instant, busy: bool) -> Option<Duration> {
        if !self.edge_glow.list_open {
            self.edge_glow.over_ambient = false;
        }
        let free = match self.edge_glow_rule() {
            GlowRule::Free => true,
            GlowRule::AskFirst => self.edge_glow.over_ambient,
            GlowRule::Busy => false,
        };
        let glow = &mut self.edge_glow;
        let step = glow
            .moved_at
            .map_or(Duration::ZERO, |at| now.saturating_duration_since(at))
            .min(STEP)
            .as_secs_f32();
        glow.moved_at = Some(now);
        // The wall is needed for something else: gone at once, not over a moment.
        if busy || !free {
            glow.spots.clear();
            return None;
        }
        let asked = glow.asked.take();
        let wanted = |s: &Spot| {
            asked
                .as_ref()
                .is_some_and(|(p, q)| s.projector == *p && s.quad == *q)
        };
        if let Some((projector, quad)) = &asked {
            if !glow.spots.iter().any(wanted) {
                glow.spots.push(Spot {
                    projector: projector.clone(),
                    quad: *quad,
                    level: 0.0,
                });
            }
        }
        let mut moving = false;
        for s in &mut glow.spots {
            let to = if wanted(s) { 1.0 } else { 0.0 };
            moving |= (s.level - to).abs() > 0.0;
            s.level = if wanted(s) {
                (s.level + step / COMES).min(1.0)
            } else {
                (s.level - step / GOES).max(0.0)
            };
        }
        glow.spots.retain(|s| s.level > 0.0 || wanted(s));
        match (glow.spots.is_empty(), moving) {
            (true, _) => None,
            (false, true) => Some(Duration::ZERO),
            (false, false) => Some(LOOK_AGAIN),
        }
    }

    /// What glows on `projector` now: each place with its strength, 0 to 1.
    #[must_use]
    pub fn edge_glow_on(&self, projector: &str) -> Vec<([Vec2; 4], f32)> {
        self.edge_glow
            .spots
            .iter()
            .filter(|s| s.projector == projector && s.level > 0.0)
            .map(|s| {
                let l = s.level.clamp(0.0, 1.0);
                // Eased at both ends.
                (s.quad, l * l * (3.0 - 2.0 * l))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    const HERE: [Vec2; 4] = [
        Vec2::new(0.1, 0.1),
        Vec2::new(0.5, 0.1),
        Vec2::new(0.5, 0.12),
        Vec2::new(0.1, 0.12),
    ];
    const THERE: [Vec2; 4] = [
        Vec2::new(0.1, 0.5),
        Vec2::new(0.5, 0.5),
        Vec2::new(0.5, 0.52),
        Vec2::new(0.1, 0.52),
    ];

    struct Wall {
        e: Editor,
        now: Instant,
    }

    impl Wall {
        fn new() -> Self {
            Self {
                e: Editor::new(demo_project(), None),
                now: Instant::now(),
            }
        }

        /// One frame of 16 ms in which `at` is pointed at. Returns how strongly `left` glows.
        fn frame(&mut self, at: Option<[Vec2; 4]>, busy: bool) -> f32 {
            self.now += Duration::from_millis(16);
            self.e.begin_edge_glow();
            if let Some(q) = at {
                self.e.glow_at("left", q);
            }
            let _ = self.e.edge_glow_over_ambient();
            self.e.settle_edge_glow(self.now, busy);
            self.e
                .edge_glow_on("left")
                .iter()
                .map(|s| s.1)
                .fold(0.0, f32::max)
        }

        fn lit(&mut self) {
            for _ in 0..40 {
                self.frame(Some(HERE), false);
            }
            assert!(self.frame(Some(HERE), false) > 0.99);
        }
    }

    #[test]
    fn it_comes_softly_stays_while_pointed_at_and_goes_by_itself() {
        let mut w = Wall::new();
        let first = w.frame(Some(HERE), false);
        assert!(first < 0.05, "{first}");
        let mut last = first;
        for _ in 0..40 {
            let now = w.frame(Some(HERE), false);
            assert!(now >= last && now - last < 0.15, "{last} to {now}");
            last = now;
        }
        assert!(last > 0.99);
        assert!(w.e.edge_glow_on("right").is_empty());
        // Nobody points any more: the pointer left, the panel closed, the focus went.
        for _ in 0..14 {
            w.frame(None, false);
        }
        assert!(w.e.edge_glow_on("left").is_empty());
        assert!(w.e.edge_glow.spots.is_empty());
    }

    #[test]
    fn running_down_a_list_never_flashes() {
        let mut w = Wall::new();
        // A new row every frame: nothing gets far enough to be a flash.
        for k in 0..60 {
            let at = if k % 2 == 0 { HERE } else { THERE };
            assert!(w.frame(Some(at), false) < 0.2);
        }
    }

    #[test]
    fn it_is_gone_at_once_when_the_wall_is_needed() {
        type Take = fn(&mut Editor);
        let takes: [(&str, Take); 5] = [
            ("blackout", |e| e.project.blackout = true),
            ("a pattern", |e| {
                e.scan_pattern = Some((
                    "left".into(),
                    std::sync::Arc::new(lumap_sources::Frame::solid(2, 2, [0, 0, 0, 255])),
                ));
            }),
            ("an overlay", |e| {
                e.project.outputs[0].overlay = Some(lumap_core::project::Overlay::Grid);
            }),
            ("a game", |e| e.project.game.enabled = true),
            ("a held wall", |e| e.stage.wall_held = true),
        ];
        for (what, take) in takes {
            let mut w = Wall::new();
            w.lit();
            take(&mut w.e);
            assert!(w.frame(Some(HERE), false) <= 0.0, "{what}");
            assert_eq!(w.e.edge_glow_rule(), GlowRule::Busy, "{what}");
        }
        // A scan or a check only the app knows of.
        let mut w = Wall::new();
        w.lit();
        assert!(w.frame(Some(HERE), true) <= 0.0);
    }

    #[test]
    fn over_a_live_ambient_scene_it_must_be_asked_for_every_time() {
        let mut w = Wall::new();
        w.e.show_mode = true;
        assert_eq!(w.e.edge_glow_rule(), GlowRule::AskFirst);
        for _ in 0..20 {
            assert!(w.frame(Some(HERE), false) <= 0.0);
        }
        w.e.set_edge_glow_over_ambient(true);
        w.lit();
        // The list closes for a frame: the answer does not outlive it.
        w.e.begin_edge_glow();
        w.e.settle_edge_glow(w.now, false);
        assert!(!w.e.edge_glow.over_ambient);
        assert!(w.frame(Some(HERE), false) <= 0.0);
    }
}
