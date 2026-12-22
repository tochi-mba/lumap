//! A second ago: the wall shows the people in front of it in slices of time. The one who is
//! there now stands in rings of light; to both sides of them their figure comes again and
//! again, each a little longer ago, cut into slices by the real edges of the room. A hand that
//! waves swings a ribbon of threads, and the swing runs out along it over the wardrobe and
//! the door. A camera that lags is no fault here: its lag is the first slice.
//!
//! What is kept is the shape of people's shadows over the last three seconds, small and in
//! memory only (see `past`): never a picture, never a face, and gone with the effect. Only
//! light on true black is drawn, and never on the people themselves.
//!
//! With nobody there the ribbon drifts across the room, through the lamps that stand in it,
//! and light goes from piece to piece of the wall along its edges. The big moment: every slice
//! snaps to now, everybody on the wall moves as one, and then they fall apart again.

mod figures;
mod flow;
mod panes;
mod past;
#[cfg(test)]
mod tests;

use self::figures::{keep_off_people, Canon, Tones, Wall};
use self::flow::Flow;
use self::panes::Panes;
use self::past::{Past, CELL, MOST_PEOPLE};
use super::fx_kit::{ease_in_out, swell, BigMoments};
use super::light_kit::{fits, unit, Drive};
use super::nature::apply_clutter_mask;
use crate::image::{Gray, Rgba};
use crate::paint::light::{self, Bloom};
use crate::room_fields::RoomFields;
use crate::shadowplay::{pool_falloff, wash_alpha, WASH};

/// How far apart two big moments are that nobody asked for, in seconds.
const EVERY: (f32, f32) = (28.0, 45.0);
/// The big moment: seconds for every slice to come to now, to stay there, and to fall apart
/// again. No slice ever runs backwards while they do.
const SNAP: f32 = 0.45;
const HOLD: f32 = 1.2;
const FALL: f32 = 4.2;
/// How long after a beat it has run out through all the slices, in seconds of their age for
/// each second.
const BEAT_RUNS: f32 = 2.4;
/// The backlight's colour, at the brightness of the camera's backlight ([`WASH`]) to the eye
/// and to the camera: a little cool, as dusk is.
const DUSK: [f32; 3] = [0.87, 1.0, 1.38];

/// The effect. Made once per scan; a frame allocates nothing.
#[derive(Debug, Clone)]
pub struct SecondAgo {
    width: u32,
    height: u32,
    panes: Panes,
    past: Past,
    flow: Flow,
    moments: BigMoments,
    /// Seconds since the last big moment, and how far apart the slices were when it came.
    snap: Option<f32>,
    from: f32,
    apart: f32,
    clock: f64,
    /// Seconds since the last beat, and whether it is still sounding.
    since_beat: f32,
    on_beat: bool,
    /// How much each person has arrived, 0 to 1.
    there: [f32; MOST_PEOPLE],
    bloom: Bloom,
    /// How strong the backlight is in each cell of the frame, 0 to 1.
    pool: Vec<f32>,
}

impl SecondAgo {
    /// The pieces of the wall in `fields`, seeded with `seed`, with nobody there yet.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        let empty = RoomFields::default();
        let fields = if fits(fields, fields.width, fields.height) {
            fields
        } else {
            &empty
        };
        let (w, h) = (fields.width, fields.height);
        let panes = Panes::new(fields);
        let past = Past::new(w, h);
        let half = CELL as u32 / 2;
        let pool = (0..past.cols * past.rows)
            .map(|i| {
                let (x, y) = (i % past.cols * CELL, i / past.cols * CELL);
                pool_falloff(x as u32 + half, y as u32 + half, w, h)
            })
            .collect();
        Self {
            width: w,
            height: h,
            flow: Flow::new(fields, &panes),
            panes,
            past,
            moments: BigMoments::new(u64::from(seed), EVERY.0, EVERY.1),
            snap: None,
            from: 1.0,
            apart: 1.0,
            clock: 0.0,
            since_beat: f32::INFINITY,
            on_beat: false,
            there: [0.0; MOST_PEOPLE],
            bloom: Bloom::default(),
            pool,
        }
    }

    /// How many pieces the room's edges cut the wall into.
    #[must_use]
    pub fn pieces(&self) -> usize {
        self.panes.list.len()
    }

    /// How far apart in time the slices are: 1 as they are, 0 while all of them show now.
    #[must_use]
    pub fn apart(&self) -> f32 {
        self.apart
    }

    /// Whether anybody is still on the wall, now or some slices back.
    #[must_use]
    pub fn anybody(&self) -> bool {
        self.past.anybody()
    }

    /// The bytes it holds: the same from its first frame to its last.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.past.capacity()
            + self.flow.capacity()
            + self.bloom.capacity()
            + self.pool.capacity() * size_of::<f32>()
    }

    /// Moves one frame on and draws it into `out`. `backdrop` is what the projector shows
    /// behind the effect while a camera watches for shadows, at any size: where that is dark
    /// the effect lays the backlight the camera counts on, exactly as
    /// [`crate::shadowplay::pool`] does, since nobody throws a shadow in the dark.
    pub fn render(
        &mut self,
        out: &mut Rgba,
        fields: &RoomFields,
        drive: &Drive<'_>,
        backdrop: Option<&Gray>,
    ) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if w == 0 || h == 0 || !fits(fields, w, h) {
            return;
        }
        let dt = drive.step();
        self.clock += f64::from(dt);
        self.past.take(drive.people_at(w, h), dt);
        let lamps = drive.lamps.within(w, h);
        self.flow
            .step(self.clock, dt, &lamps, self.past.company());
        self.keep_time(drive, dt);
        let mut canons: [Option<Canon>; MOST_PEOPLE] =
            std::array::from_fn(|who| Canon::of(&self.past, who, w));
        let now = self.past.when(0.0);
        for (who, there) in self.there.iter_mut().enumerate() {
            let to = f32::from(u8::from(self.past.stand(now, who).here));
            *there += (to - *there) * (1.0 - (-dt / 0.6).exp());
        }
        Canon::share(&mut canons, &self.there, w);
        let since = self.snap.unwrap_or(f32::INFINITY);
        let flare = swell(since - SNAP * 0.6, 0.25, 0.7);
        let tones = Tones::new(drive.rgb());
        let wall = Wall {
            fields,
            panes: &self.panes,
            past: &self.past,
            tones: &tones,
            apart: self.apart,
            fine: (w.min(h) as f32 / 540.0).clamp(0.6, 3.0),
            strength: drive.strength() * (1.0 + 0.3 * flare),
            beat: (self.since_beat * BEAT_RUNS, 0.8 * unit(drive.audio)),
            breath: 1.0 + 0.12 * (self.clock * 0.9).rem_euclid(std::f64::consts::TAU).sin() as f32,
        };
        self.flow.edges(out, &wall, 0.5 * flare);
        self.flow.ribbon(out, &wall, &canons);
        for canon in canons.iter().flatten() {
            canon.draw(out, &wall);
        }
        if self.past.company() {
            keep_off_people(out, &self.past, wall.fine);
        }
        self.bloom.finish(out, 1.0);
        apply_clutter_mask(out, fields, drive.respect_clutter);
        if let Some(backdrop) = backdrop.filter(|b| b.width > 0 && b.is_consistent()) {
            self.backlight(out, backdrop);
        }
    }

    /// The beat, and the big moment: what it is due, and how far apart the slices are.
    fn keep_time(&mut self, drive: &Drive<'_>, dt: f32) {
        let hit = drive.hit();
        self.since_beat += dt;
        let beating = hit > 0.6;
        if beating && !self.on_beat {
            self.since_beat = 0.0;
        }
        self.on_beat = beating;
        if let Some(since) = &mut self.snap {
            *since += dt;
        }
        if self.moments.step(dt, hit) {
            self.snap = Some(0.0);
            self.from = self.apart;
            // It starts from whoever is there, else from the middle of the wall.
            let first = (0..MOST_PEOPLE).find_map(|who| Canon::of(&self.past, who, self.width));
            let (w, h) = (self.width as f32, self.height as f32);
            let at = [first.map_or(w * 0.5, |c| c.x), h * 0.5];
            self.flow.pulse(at, drive.rgb());
        }
        self.apart = match self.snap {
            Some(s) if s < SNAP => self.from * (1.0 - ease_in_out(s / SNAP)),
            Some(s) if s < SNAP + HOLD => 0.0,
            Some(s) if s < SNAP + HOLD + FALL => {
                let k = (s - SNAP - HOLD) / FALL;
                k * k * (3.0 - 2.0 * k)
            }
            _ => {
                self.snap = None;
                1.0
            }
        };
    }

    /// Lays the backlight under the finished frame, and over a bright picture keeps the light
    /// no darker than what it hides: a deep colour on a bright wall would read as a shadow,
    /// and the effect would see a person in its own picture.
    fn backlight(&self, out: &mut Rgba, backdrop: &Gray) {
        let (w, h) = (out.width as usize, out.height as usize);
        let (across, down) = (
            f64::from(backdrop.width) / w as f64,
            f64::from(backdrop.height) / h as f64,
        );
        for (i, falloff) in self.pool.iter().enumerate() {
            let (left, top) = (i % self.past.cols * CELL, i / self.past.cols * CELL);
            let half = CELL as f64 / 2.0;
            let behind = backdrop.sample(
                (left as f64 + half) * across,
                (top as f64 + half) * down,
            ) as f32;
            let wall = behind / 255.0;
            let wash = wash_alpha(behind as u8) * falloff;
            let least = wall * ((wall - WASH) / 0.2).clamp(0.0, 1.0);
            if wash <= 0.0 && least <= 0.0 {
                continue;
            }
            let alpha = (wash * DUSK[2]).min(1.0);
            let dusk = DUSK.map(|c| wash * c);
            for y in top..(top + CELL).min(h) {
                for px in out.data[(y * w + left) * 4..][..CELL.min(w - left) * 4]
                    .chunks_exact_mut(4)
                {
                    lay_under(px, dusk, alpha, least);
                }
            }
        }
    }
}

/// Adds premultiplied `dusk` with its `alpha` to the straight pixel `px`, whose own light is
/// never less than `least`: the light comes on top of the backlight, so that a deep blue line
/// is no darker than the wall beside it.
#[inline]
fn lay_under(px: &mut [u8], dusk: [f32; 3], alpha: f32, least: f32) {
    let front = f32::from(px[3]) / 255.0;
    let lit: [f32; 3] = std::array::from_fn(|c| {
        let own = (f32::from(px[c]) / 255.0).max(least);
        (own * front + dusk[c]).min(1.0)
    });
    let most = lit[0].max(lit[1]).max(lit[2]);
    let whole = (front + alpha * (1.0 - front)).max(most);
    if whole <= 0.0 {
        return;
    }
    for (v, sum) in px.iter_mut().zip(lit) {
        *v = (sum / whole * 255.0 + 0.5) as u8;
    }
    px[3] = (whole.min(1.0) * 255.0).ceil() as u8;
}
