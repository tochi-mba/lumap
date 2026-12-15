//! Where the light runs in a room that was scanned: straight to the next surface, along a ledge
//! or a surface's outline, or behind the clutter, where it cannot be seen or caught until it
//! comes out at the other side. Without a scan it always runs straight.

use super::super::geom;
use super::{LightChase, LIGHT_RADIUS};

/// How long the light stays behind the clutter, in seconds.
const HIDE_FOR: f32 = 0.7;

/// A place on the light's way and how long it rests there.
pub(super) type Stop = ([f32; 2], f32);

impl LightChase {
    /// Whether the light is behind something: not seen, not caught and not felt.
    pub(super) fn hidden(&self) -> bool {
        self.dark.covers(self.light)
    }

    /// Sends the light to a place on surface `self.zone`, by a way the generator picks.
    pub(super) fn set_out(&mut self, from_zone: usize) {
        let home = self.spot_in(self.zone);
        let mut way = Vec::new();
        if self.scanned {
            match self.random_below(3) {
                0 => {}
                1 if !self.dark.is_empty() => way = self.way_behind(),
                _ => way = self.way_along(from_zone),
            }
        }
        way.push((home, self.pace.dwell));
        way.reverse();
        self.way = way;
        self.next_stop();
    }

    /// Takes the next place on the way, if there is one.
    pub(super) fn next_stop(&mut self) -> bool {
        let Some((at, rest)) = self.way.pop() else {
            return false;
        };
        self.target = at;
        self.rest = rest;
        true
    }

    /// Into the middle of some clutter and straight on until it is out again.
    fn way_behind(&mut self) -> Vec<Stop> {
        let hides = self.dark.middles();
        if hides.is_empty() {
            return Vec::new();
        }
        let middle = hides[self.random_below(hides.len())];
        let far = geom::apart(self.light, middle, self.aspect);
        let mut way = vec![(middle, HIDE_FOR)];
        if far > 1e-3 {
            let step = [
                (middle[0] - self.light[0]) / far * LIGHT_RADIUS,
                (middle[1] - self.light[1]) / far * LIGHT_RADIUS,
            ];
            let mut at = middle;
            while at.iter().all(|v| (0.02..=0.98).contains(v)) {
                if !self.dark.covers(at) {
                    way.push((at, 0.0));
                    break;
                }
                at = [at[0] + step[0], at[1] + step[1]];
            }
        }
        way
    }

    /// Along a scanned ledge or two sides of the surface it leaves, from the nearer end.
    fn way_along(&mut self, from_zone: usize) -> Vec<Stop> {
        let pick = self.random_below(self.ledges.len() + 1);
        let mut line: Vec<[f32; 2]> = if let Some(ledge) = self.ledges.get(pick) {
            // On the ledge, not in it.
            ledge.iter().map(|p| [p[0], p[1] - LIGHT_RADIUS]).collect()
        } else if let Some(zone) = self.zones.get(from_zone) {
            zone.corners[..3].to_vec()
        } else {
            return Vec::new();
        };
        let away =
            |p: Option<&[f32; 2]>| p.map_or(0.0, |p| geom::apart(self.light, *p, self.aspect));
        if away(line.last()) < away(line.first()) {
            line.reverse();
        }
        line.into_iter().map(|p| (p, 0.0)).collect()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::super::super::room::tests::feature;
    use super::super::super::table::tests::room;
    use super::super::{Phase, MAX_STEP};
    use super::*;
    use crate::arcade::ArcadeInput;

    const LEFT: [f32; 4] = [0.05, 0.3, 0.2, 0.3];
    const RIGHT: [f32; 4] = [0.75, 0.3, 0.2, 0.3];
    const CLUTTER: [f32; 4] = [0.4, 0.2, 0.2, 0.5];

    fn game() -> LightChase {
        let mut kit = room(&[LEFT, RIGHT]);
        kit.room_features = vec![
            feature("clutter", CLUTTER),
            feature("ledge", [0.1, 0.8, 0.8, 0.01]),
        ];
        let mut game = LightChase::from_stage_kit(&kit);
        game.phase = Phase::Running;
        game
    }

    #[test]
    fn the_light_goes_out_behind_the_clutter_and_comes_out_again() {
        let mut game = game();
        game.light = [0.15, 0.45];
        game.zone = 1;
        let mut way = game.way_behind();
        assert_eq!(way.len(), 2);
        assert!(way[1].0[0] > 0.6, "out at the other side: {way:?}");
        way.reverse();
        game.way = way;
        game.dwell = 0.0;
        assert!(game.next_stop());

        let (mut seen_before, mut unseen, mut seen_after) = (false, false, false);
        for _ in 0..400 {
            game.time_left = 60.0;
            game.run_light(0.02);
            // The cursor is on the light all the time.
            game.cursors[0].at = game.light;
            let hidden = game.hidden();
            let scored = game.scores[0];
            if hidden {
                game.escape = 0.0;
                game.try_catch();
                game.buzz(0.02);
                assert_eq!(game.scores[0], scored, "caught behind the clutter");
                assert_eq!(game.cursors[0].closeness, 0.0, "felt behind the clutter");
                unseen = true;
            } else if unseen {
                seen_after = true;
                game.escape = 0.0;
                game.try_catch();
                assert_eq!(game.scores[0], scored + 1, "out of it, it can be caught");
                break;
            } else {
                seen_before = true;
            }
        }
        assert!(seen_before && unseen && seen_after);
    }

    #[test]
    fn the_light_is_not_drawn_while_it_is_hidden() {
        let mut game = game();
        let lit = |game: &LightChase| {
            let mut buf = vec![0u8; 320 * 180 * 4];
            game.render_rgba(320, 180, &mut buf);
            let i = (81 * 320 + 160) * 4;
            buf[i]
        };
        game.trail.clear();
        game.light = [0.5, 0.45];
        assert!(game.hidden());
        assert_eq!(lit(&game), 0);
        game.dark = super::super::super::room::Dark::default();
        assert!(lit(&game) > 200);
    }

    #[test]
    fn a_scanned_room_is_run_in_every_way_and_the_light_never_gets_stuck() {
        let mut game = game();
        let (mut behind, mut on_the_ledge) = (false, false);
        let mut quiet = 0.0f32;
        for _ in 0..8000 {
            let before = game.light;
            game.run_light(MAX_STEP);
            behind |= game.hidden();
            on_the_ledge |= (game.light[1] - (0.8 - LIGHT_RADIUS)).abs() < 1e-3;
            quiet = if game.light == before {
                quiet + MAX_STEP
            } else {
                0.0
            };
            assert!(quiet < 2.0, "stuck at {:?}", game.light);
            assert!(game.light.iter().all(|v| (0.0..=1.0).contains(v)));
        }
        assert!(behind && on_the_ledge);
    }

    #[test]
    fn without_a_scan_it_runs_straight() {
        let mut game = LightChase::from_stage_kit(&room(&[LEFT, RIGHT]));
        for _ in 0..2000 {
            game.step(0.02, ArcadeInput::default());
            assert!(game.way.is_empty() && !game.hidden());
        }
    }
}
