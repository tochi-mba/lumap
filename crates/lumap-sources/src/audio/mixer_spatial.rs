use super::{FLOW_FRAMES, SAMPLE_RATE};
use lumap_core::room_sound::{lowpass_for_far, shares, Layout, Place, NEAREST_HZ};
use std::f64::consts::TAU;

pub(super) fn one_pole_alpha(cutoff_hz: f64) -> f32 {
    let hz = if cutoff_hz.is_finite() {
        cutoff_hz.clamp(20.0, 20_000.0)
    } else {
        NEAREST_HZ
    };
    (1.0 - (-TAU * hz / f64::from(SAMPLE_RATE)).exp()) as f32
}

pub(super) fn step_towards(cur: &mut f32, target: f32, step: &mut f32) {
    if (*cur - target).abs() <= step.abs() || *step == 0.0 {
        *cur = target;
        *step = 0.0;
    } else {
        *cur = (*cur + *step).clamp(0.0, 1.0);
    }
}

pub(super) struct SpatialState {
    pub(super) place: Place,
    pub(super) spread: f32,
    pub(super) gains: Vec<f32>,
    target_gains: Vec<f32>,
    step_gains: Vec<f32>,
    explicit_lowpass: Option<f64>,
    lp_alpha: f32,
    lp_state: [f32; 2],
}

impl SpatialState {
    pub(super) fn new(place: Place, layout: &Layout, explicit_lowpass: Option<f64>) -> Self {
        let place = place.clamped();
        let initial: Vec<f32> = shares(place, layout)
            .into_iter()
            .map(|g| g as f32)
            .collect();
        let lp_hz = explicit_lowpass.unwrap_or_else(|| lowpass_for_far(place.far));
        let len = initial.len();
        Self {
            place,
            spread: place.spread as f32,
            target_gains: initial.clone(),
            gains: initial,
            step_gains: vec![0.0; len],
            explicit_lowpass,
            lp_alpha: one_pole_alpha(lp_hz),
            lp_state: [0.0; 2],
        }
    }

    pub(super) fn set_place(&mut self, place: Place, layout: &Layout, snap: bool) {
        let place = place.clamped();
        self.place = place;
        self.spread = place.spread as f32;
        let next: Vec<f32> = shares(place, layout)
            .into_iter()
            .map(|g| g as f32)
            .collect();
        if snap || self.gains.len() != next.len() {
            self.gains = next.clone();
            self.target_gains = next;
            self.step_gains = vec![0.0; self.gains.len()];
        } else {
            for ((target, step), (&cur, nxt)) in self
                .target_gains
                .iter_mut()
                .zip(&mut self.step_gains)
                .zip(self.gains.iter().zip(next))
            {
                *target = nxt;
                *step = (nxt - cur) / FLOW_FRAMES;
            }
        }
        if self.explicit_lowpass.is_none() {
            self.lp_alpha = one_pole_alpha(lowpass_for_far(place.far));
        }
    }

    pub(super) fn set_lowpass_hz(&mut self, hz: f64) {
        let clamped = if hz.is_finite() {
            hz.clamp(20.0, 20_000.0)
        } else {
            NEAREST_HZ
        };
        self.explicit_lowpass = Some(clamped);
        self.lp_alpha = one_pole_alpha(clamped);
    }

    pub(super) fn mix_frame(
        &mut self,
        l: f32,
        r: f32,
        ch_gain: f32,
        accum: &mut [f32],
        out_ch: usize,
    ) {
        self.lp_state[0] += self.lp_alpha * (l - self.lp_state[0]);
        self.lp_state[1] += self.lp_alpha * (r - self.lp_state[1]);
        let (fl, fr) = (self.lp_state[0], self.lp_state[1]);
        let mono = 0.5 * (fl + fr);
        if out_ch == 2 && self.spread > 0.0 && self.gains.len() == 2 {
            accum[0] += (mono * (1.0 - self.spread) + fl * self.spread) * ch_gain * self.gains[0];
            accum[1] += (mono * (1.0 - self.spread) + fr * self.spread) * ch_gain * self.gains[1];
        } else {
            for (dst, &sg) in accum[..out_ch].iter_mut().zip(&self.gains) {
                *dst += mono * ch_gain * sg;
            }
        }
        for ((g, &target), step) in self
            .gains
            .iter_mut()
            .zip(&self.target_gains)
            .zip(&mut self.step_gains)
        {
            step_towards(g, target, step);
        }
    }
}
