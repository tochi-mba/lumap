//! Drawing Light Chase over pure black: each surface's outline (kept inside the surface, and
//! lit up when the light is caught on it), the running light and its trail, a ring for each
//! cursor as wide as its reach that brightens as it closes in, and the score and clock in
//! front of the player.

use super::super::players::PLAYER_COLOURS;
use super::super::render::{hud_scale, Canvas};
use super::{LightChase, Phase, LIGHT_RADIUS};

const WHITE: [u8; 3] = [255, 255, 255];
const GOLD: [u8; 3] = [250, 204, 21];
/// Player 1's colour.
pub(super) const P1: [u8; 3] = PLAYER_COLOURS[0];
/// Player 2's colour.
pub(super) const P2: [u8; 3] = PLAYER_COLOURS[1];
const OUTLINE: [u8; 3] = [70, 110, 160];

impl LightChase {
    /// Draws the game into `out` (`width * height * 4` RGBA8 bytes) over pure `#000000` black.
    pub fn render_rgba(&self, width: u32, height: u32, out: &mut [u8]) {
        let Some(mut canvas) = Canvas::over_black(out, width, height) else {
            return;
        };
        self.draw_zones(&mut canvas);
        canvas.clip = None;
        self.draw_light(&mut canvas);
        self.draw_cursors(&mut canvas);
        self.draw_hud(&mut canvas);
    }

    /// The radii in pixels of something round `radius` stage heights across on the wall.
    fn round(&self, canvas: &Canvas<'_>, radius: f32) -> [f32; 2] {
        [
            (radius / self.aspect * canvas.w as f32).max(1.5),
            (radius * canvas.h as f32).max(1.5),
        ]
    }

    fn draw_zones(&self, canvas: &mut Canvas<'_>) {
        let unit = canvas.unit();
        for (i, zone) in self.zones.iter().enumerate() {
            let quad = zone.corners.map(|c| canvas.at(c));
            canvas.keep_to(quad);
            let boost = (zone.flash * 150.0) as u8;
            let col = OUTLINE.map(|c| c.saturating_add(boost));
            if zone.flash > 0.0 {
                canvas.quad(quad, 0.5, GOLD, 0.35 * zone.flash);
            }
            if i == self.zone && self.phase != Phase::Over {
                canvas.quad(quad, 0.5, WHITE, 0.06);
            }
            canvas.outline(quad, (1.6 * unit).max(1.0), col, 0.8);
        }
    }

    fn draw_light(&self, canvas: &mut Canvas<'_>) {
        let r = self.round(canvas, LIGHT_RADIUS);
        for (i, &p) in self.trail.iter().enumerate().skip(1) {
            let fade = 1.0 - i as f32 / (self.trail.len() as f32 + 1.0);
            let at = canvas.at(p);
            canvas.disc(at, [r[0] * fade, r[1] * fade], GOLD, 0.45 * fade);
        }
        let pulse = 0.5 + 0.5 * (self.clock * 6.0).sin();
        let at = canvas.at(self.light);
        canvas.glow(at, [r[0] * 3.2, r[1] * 3.2], GOLD, 0.6 + 0.3 * pulse);
        canvas.disc(at, r, WHITE, 1.0);
    }

    fn draw_cursors(&self, canvas: &mut Canvas<'_>) {
        let unit = canvas.unit();
        let reach = self.round(canvas, self.pace.catch_radius);
        for (cursor, col) in self.cursors.iter().zip([P1, P2]) {
            if !cursor.joined {
                continue;
            }
            let at = canvas.at(cursor.at);
            let lit = 0.55 + 0.45 * cursor.closeness;
            canvas.glow(
                at,
                [reach[0] * 1.4, reach[1] * 1.4],
                col,
                0.25 * cursor.closeness,
            );
            canvas.ring(at, reach, (1.2 + 1.6 * cursor.closeness) * unit, col, lit);
            let dot = self.round(canvas, 0.008);
            canvas.disc(at, dot, col, 1.0);
        }
    }

    /// The scores and the clock along the top, and what the players have to be told.
    fn draw_hud(&self, canvas: &mut Canvas<'_>) {
        let scale = hud_scale(canvas.h);
        let cx = self.home_x() * canvas.w as f32;
        let top = 0.03 * canvas.h as f32;
        canvas.text(cx, top, scale, &self.score_line(), [236, 240, 245]);
        let middle = 0.5 * canvas.h as f32 - 3.5 * scale as f32;
        match self.phase {
            Phase::Ready => canvas.text(cx, middle, scale, "SPACE TO START", GOLD),
            Phase::Over => canvas.text(cx, middle, scale, &self.result_line(), P1),
            Phase::Running => {}
        }
    }

    /// The line along the top: the scores and the time left.
    pub(super) fn score_line(&self) -> String {
        let secs = self.time_left.max(0.0).ceil() as u32;
        let clock = format!("{}:{:02}", secs / 60, secs % 60);
        if self.cursors[1].joined {
            format!("P1 {}   P2 {}   {clock}", self.scores[0], self.scores[1])
        } else {
            format!("CAUGHT {}   {clock}", self.scores[0])
        }
    }

    /// What is written when time is up.
    pub(super) fn result_line(&self) -> String {
        if !self.cursors[1].joined {
            return format!("TIME! {} CAUGHT - PRESS R", self.scores[0]);
        }
        match self.winner() {
            Some(0) => "P1 WINS - PRESS R".to_string(),
            Some(_) => "P2 WINS - PRESS R".to_string(),
            None => "TIE - PRESS R".to_string(),
        }
    }
}
