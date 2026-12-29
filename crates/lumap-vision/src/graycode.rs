//! Gray-code pattern generation and decoding.
use crate::{correspondence::Correspondence, Gray};
#[path = "graycode_balance.rs"]
mod balance;
#[path = "graycode_clean.rs"]
mod clean;
pub use clean::{SteadyStatus, SteadySummary};
#[path = "graycode_direct.rs"]
mod direct;
#[path = "graycode_error.rs"]
mod error;
pub use error::encode_noise as encode_frame_noise;
#[path = "graycode_softread.rs"]
pub(crate) mod softread;
#[path = "graycode_tint.rs"]
pub mod tint;
/// Stripe axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// Horizontal stripes (columns).
    X,
    /// Vertical stripes (rows).
    Y,
}
/// One projected frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternFrame {
    /// Solid white reference frame.
    White,
    /// Solid black reference frame.
    Black,
    /// One Gray-code stripe bit frame.
    Bit {
        /// Stripe axis.
        axis: Axis,
        /// Zero-based bit index (0 = finest).
        bit: u32,
        /// Whether pattern intensity is inverted.
        inverted: bool,
    },
}
/// A pattern sequence.
#[derive(Debug, Clone)]
pub struct GrayCode {
    w: u32,
    h: u32,
    bx: u32,
    by: u32,
    sx: u32,
    sy: u32,
    balance_x: Option<u32>,
    balance_y: Option<u32>,
    frames: Vec<PatternFrame>,
}
fn bits(n: u32) -> u32 {
    if n <= 1 {
        0
    } else {
        32 - (n - 1).leading_zeros()
    }
}
impl GrayCode {
    /// Full-resolution sequence.
    pub fn new(w: u32, h: u32) -> Self {
        Self::build(w, h, bits(w), bits(h), 0, 0)
    }
    /// Coarse sequence using high bits.
    pub fn coarse(w: u32, h: u32, n: u32) -> Self {
        let (full_x, full_y) = (bits(w), bits(h));
        let (bx, by) = (full_x.min(n), full_y.min(n));
        Self::build(w, h, bx, by, full_x - bx, full_y - by)
    }
    fn build(w: u32, h: u32, bx: u32, by: u32, sx: u32, sy: u32) -> Self {
        let mut frames = vec![PatternFrame::White, PatternFrame::Black];
        for (axis, n, start) in [(Axis::X, bx, sx), (Axis::Y, by, sy)] {
            for bit in (start..start + n).rev() {
                frames.push(PatternFrame::Bit {
                    axis,
                    bit,
                    inverted: false,
                });
                frames.push(PatternFrame::Bit {
                    axis,
                    bit,
                    inverted: true,
                });
            }
        }
        Self {
            w,
            h,
            bx,
            by,
            sx,
            sy,
            balance_x: balance::threshold(w),
            balance_y: balance::threshold(h),
            frames,
        }
    }
    /// Frames in projection order.
    pub fn frames(&self) -> &[PatternFrame] {
        &self.frames
    }
    /// The projector's size in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.w, self.h)
    }
    /// Stripe pairs this sequence shows across and down.
    pub fn bits(&self) -> (u32, u32) {
        (self.bx, self.by)
    }
    /// Stripe pairs a full-resolution sequence takes across and down: a coarse sequence shows
    /// only the first few of them.
    pub fn full_bits(&self) -> (u32, u32) {
        (self.bx + self.sx, self.by + self.sy)
    }
    /// The photo at which the stripe pairs of each axis start, after white and black.
    pub(crate) fn axes(&self) -> [usize; 2] {
        [2, 2 + 2 * self.bx as usize]
    }
    /// Renders into an existing buffer.
    pub fn render_into(&self, frame: &PatternFrame, out: &mut Gray) {
        *out = Gray::from_fn(self.w, self.h, |x, y| match *frame {
            PatternFrame::White => 255,
            PatternFrame::Black => 0,
            PatternFrame::Bit {
                axis,
                bit,
                inverted,
            } => {
                let v = match axis {
                    Axis::X => x,
                    Axis::Y => y,
                };
                let mut on = (((v ^ (v >> 1)) >> bit) & 1) != 0;
                if let Some(m) = self.balance_for(axis, bit) {
                    on ^= balance::lower_below(v, bit, m);
                }
                if on ^ inverted {
                    255
                } else {
                    0
                }
            }
        });
    }
    /// Renders one pattern.
    pub fn render(&self, frame: &PatternFrame) -> Gray {
        let mut g = Gray::new(self.w, self.h);
        self.render_into(frame, &mut g);
        g
    }
}
/// Decoder thresholds.
#[derive(Debug, Clone, Copy)]
pub struct DecodeSettings {
    /// Fallback white-minus-black brightness floor used for washed-out daylight pixels and when
    /// fewer than 3 wide stripe pairs are available. Otherwise direct-light reachability
    /// (`d > 4 * noise` on both axes and 3 of 5 widest pairs within a factor of 2) decides.
    pub min_contrast: u8,
    /// Noise floor in brightness levels added to [`Self::min_bit_ratio`] when gating stripes.
    pub min_bit_contrast: u8,
    /// Additional share of the pixel's own white-minus-black contrast a stripe must exceed
    /// above [`Self::min_bit_contrast`] to be read (`need = min_bit_contrast + contrast *
    /// min_bit_ratio`).
    pub min_bit_ratio: f64,
    /// Stripes per axis that must be read, coarsest first, for the pixel to count at all.
    pub min_bits: u32,
}
impl Default for DecodeSettings {
    fn default() -> Self {
        Self {
            min_contrast: 20,
            min_bit_contrast: 6,
            min_bit_ratio: 0.08,
            min_bits: 3,
        }
    }
}
/// Quality summary.
#[derive(Debug, Clone, Copy, Default)]
pub struct ScanStats {
    /// Fraction of camera pixels with a decoded projector mapping.
    pub valid_fraction: f64,
    /// Mean white-minus-black contrast across lit pixels.
    pub mean_contrast: f64,
    /// Horizontal Gray-code bit planes decoded.
    pub bits_x: u32,
    /// Vertical Gray-code bit planes decoded.
    pub bits_y: u32,
}
/// Finished scan.
pub struct Scan {
    /// Decoded camera-to-projector correspondence map.
    pub correspondence: Correspondence,
    /// Camera image under solid white projection, at one exposure with `black` (see
    /// [`crate::exposure::at_one_exposure`]).
    pub white: Gray,
    /// Camera image under solid black projection, at one exposure with `white`.
    pub black: Gray,
    /// Raw camera image under solid white projection (for highlight clipping checks).
    pub raw_white: Gray,
    /// Raw camera image under solid black projection.
    pub raw_black: Gray,
    /// Fitted relative exposure gains and sum-rule diagnostics.
    pub exposure: crate::exposure::Exposure,
    /// Summary statistics of the decode.
    pub stats: ScanStats,
    /// For every camera pixel, how many of its finest stripe pairs went unread on the worse
    /// axis; [`crate::trouble::UNLIT`] where the projector does not light it.
    pub unread: Vec<u8>,
    /// For every camera pixel, how much of its contrast each stripe width keeps (see
    /// [`crate::focus`]): how sharp the projector's picture is there.
    pub sharp: crate::Rgba,
    /// Direct light `d` at each camera pixel (second largest `|P - Q|` over 8 to 64 px stripes).
    pub direct: Gray,
    /// Indirect (bounced) rest at each camera pixel: `(white - black - d).max(0.0)`.
    pub indirect: Gray,
    /// Camera-resolution mask (`255`) where bounced light switched the sign of a wide stripe.
    pub glow: Gray,
    /// Estimated per-frame sensor noise level in exposure-normalized brightness units.
    pub noise: f32,
    /// How far off each reading may be: one [`crate::reading_error::ReadingError::encode`] per
    /// camera pixel, zeros where there is no reading (see [`crate::reading_error`]).
    pub error: crate::Rgba,
    /// Learned camera brightness response curve, when stripe pairs were available.
    pub response: Option<crate::exposure::response::CameraResponse>,
    /// Linear-light 16-bit RGB clean photo accumulated from colour stripe pairs, when provided.
    pub clean: Option<crate::exposure::clean::CleanResult>,
    /// Summary of per-pair camera slide correction performed during decode.
    pub steady: Option<SteadySummary>,
}
/// Collects camera photographs.
pub struct Decoder {
    code: GrayCode,
    cw: u32,
    ch: u32,
    photos: Vec<Option<Gray>>,
    color_photos: Vec<Option<crate::Rgba>>,
    noise: Vec<Option<Gray>>,
}
impl Decoder {
    /// Creates a decoder.
    pub fn new(code: &GrayCode, cw: u32, ch: u32) -> Self {
        Self {
            code: code.clone(),
            cw,
            ch,
            photos: vec![None; code.frames.len()],
            color_photos: vec![None; code.frames.len()],
            noise: vec![None; code.frames.len()],
        }
    }
    /// Whether `p` is the size every photo of this decoder must be: [`Decoder::add`] leaves
    /// out one that is not, and the decode is then not [complete](Decoder::is_complete).
    pub fn fits(&self, p: &Gray) -> bool {
        (p.width, p.height) == (self.cw, self.ch)
    }
    /// Adds a frame in any order. A photo that does not [fit](Decoder::fits) is left out.
    pub fn add(&mut self, i: usize, p: &Gray) {
        if i < self.photos.len() && self.fits(p) {
            self.photos[i] = Some(p.clone());
        }
    }
    /// Adds a colour camera frame for linear-light clean photo accumulation.
    pub fn add_color(&mut self, i: usize, p: &crate::Rgba) {
        if i < self.color_photos.len()
            && (p.width, p.height) == (self.cw, self.ch)
            && p.is_consistent()
        {
            self.color_photos[i] = Some(p.clone());
        }
    }
    /// Adds a frame with its per-pixel noise map (see [`encode_frame_noise`]).
    pub fn add_with_noise(&mut self, i: usize, p: &Gray, n: &Gray) {
        self.add(i, p);
        if i < self.noise.len() && self.fits(n) {
            self.noise[i] = Some(n.clone());
        }
    }
    /// Whether every frame arrived.
    pub fn is_complete(&self) -> bool {
        self.photos.iter().all(Option::is_some)
    }
    /// Decodes all camera pixels.
    #[allow(clippy::too_many_lines)]
    pub fn finish(&self, s: &DecodeSettings) -> Scan {
        let raw_white = self
            .photos
            .first()
            .and_then(Clone::clone)
            .unwrap_or_else(|| Gray::new(self.cw, self.ch));
        let raw_black = self
            .photos
            .get(1)
            .and_then(Clone::clone)
            .unwrap_or_else(|| Gray::new(self.cw, self.ch));
        // Only patterns that really light about half the projector can be matched by mean alone
        // in the rare fallback when no anchor exists and the sum rule leaves high spread.
        let mut balanced = vec![false; self.photos.len()];
        let mut slot = 2;
        for (axis, n, start) in [
            (Axis::X, self.code.bx, self.code.sx),
            (Axis::Y, self.code.by, self.code.sy),
        ] {
            for bit in (start..start + n).rev() {
                if let Some(b) = balanced.get_mut(slot) {
                    *b = self.code.is_pair_balanced(axis, bit);
                }
                slot += 2;
            }
        }
        let exposure = crate::exposure::solve(&self.photos, &balanced, &self.code.axes());
        let g_white = exposure.gains.first().copied().unwrap_or(1.0);
        let g_black = exposure.gains.get(1).copied().unwrap_or(1.0);
        let white_f32 = crate::exposure::divide_f32(&raw_white, g_white);
        let black_f32 = crate::exposure::divide_f32(&raw_black, g_black);
        // The levels above are what is decoded, never cut. These two are the pictures kept.
        let (white, black) =
            crate::exposure::at_one_exposure(&raw_white, &raw_black, g_white, g_black);
        let mut photos_f32: Vec<Option<Vec<f32>>> = self
            .photos
            .iter()
            .enumerate()
            .map(|(k, p)| {
                let g = exposure.gains.get(k).copied().unwrap_or(1.0);
                p.as_ref().map(|img| crate::exposure::divide_f32(img, g))
            })
            .collect();
        let mut steady_state =
            clean::SteadyState::new(&self.code, self.cw, self.ch, &white_f32, &black_f32);
        steady_state.round_b(&mut photos_f32);
        let n_pixels = self.cw as usize * self.ch as usize;
        let x_axis = direct::AxisLayout {
            base: 2,
            start: self.code.sx,
            count: self.code.bx,
        };
        let y_axis = direct::AxisLayout {
            base: 2 + 2 * self.code.bx as usize,
            start: self.code.sy,
            count: self.code.by,
        };
        let gains_f32: Vec<f32> = exposure.gains.iter().map(|&g| g as f32).collect();
        let mut rounds = 1usize;
        let (
            proj,
            confidence,
            band,
            unread,
            sharp,
            direct_img,
            indirect_img,
            glow,
            noise,
            reading_error,
            valid,
            sum,
        ) = loop {
            let noise = direct::estimate_noise(&self.photos, &photos_f32, n_pixels);
            let mut proj = vec![[f32::NAN; 2]; n_pixels];
            let mut confidence = vec![0; n_pixels];
            let mut band = vec![0u8; n_pixels];
            let mut unread = vec![crate::trouble::UNLIT; n_pixels];
            let mut sharp =
                crate::Rgba::from_fn(self.cw, self.ch, |_, _| [crate::focus::UNKNOWN; 4]);
            let mut contrast_f32 = vec![0.0f32; n_pixels];
            let mut direct_f32 = vec![0.0f32; n_pixels];
            let mut indirect_f32 = vec![0.0f32; n_pixels];
            let mut reached = vec![false; n_pixels];
            let mut rough_readings: Vec<Option<[AxisReading; 2]>> = vec![None; n_pixels];
            let mut tile_contrast = crate::focus::TileContrast::new(self.cw, self.ch);
            let mut direct_img = Gray::new(self.cw, self.ch);
            let mut indirect_img = Gray::new(self.cw, self.ch);
            // The photo pair of a stripe width on an axis, when the scan showed it.
            let slot_of = |axis: Axis, width: u32| {
                let bit = crate::focus::bit_of(width);
                let (n, start, before) = match axis {
                    Axis::X => (self.code.bx, self.code.sx, 0),
                    Axis::Y => (self.code.by, self.code.sy, self.code.bx),
                };
                (bit >= start && bit < start + n)
                    .then(|| 2 + 2 * (before + start + n - 1 - bit) as usize)
            };
            let (mut valid, mut sum) = (0usize, 0.0);
            for i in 0..n_pixels {
                let contrast = (white_f32[i] - black_f32[i]).max(0.0);
                contrast_f32[i] = contrast;
                sum += f64::from(contrast);
                let ds = direct::measure_pixel(
                    &photos_f32,
                    x_axis,
                    y_axis,
                    i,
                    contrast,
                    noise,
                    f32::from(s.min_contrast),
                );
                direct_f32[i] = ds.direct;
                indirect_f32[i] = ds.indirect;
                direct_img.data[i] = ds.direct.round().clamp(0.0, 255.0) as u8;
                indirect_img.data[i] = ds.indirect.round().clamp(0.0, 255.0) as u8;
                let washed =
                    crate::trouble::washed_f32(white_f32[i], black_f32[i], raw_white.data[i]);
                if (washed && contrast < f32::from(s.min_contrast)) || !ds.reached {
                    continue;
                }
                reached[i] = true;
                let (mut gx, mut gy) = (0.0f32, 0.0f32);
                let ref_contrast = if ds.direct > ds.indirect {
                    ds.direct
                } else {
                    contrast
                };
                let need = f32::from(s.min_bit_contrast).max(direct::REACH_NOISE_MULT * noise)
                    + ref_contrast * s.min_bit_ratio as f32;
                let mut readable = true;
                let mut missed = 0u32;
                // The widest band left unread on either axis, counted from the finest stripe of a
                // full code: a sequence that leaves the finest stripes out reads bands that wide.
                let mut coarsest = 0u32;
                let mut pair_readings = [AxisReading {
                    value: 0,
                    unknown: 0,
                    on_edge: false,
                }; 2];
                for (slot_idx, (axis, layout)) in [(Axis::X, x_axis), (Axis::Y, y_axis)]
                    .into_iter()
                    .enumerate()
                {
                    let bal = self.code.balance_top(axis, layout.start, layout.count);
                    let reading = clean::decode_axis_direct(
                        layout,
                        &photos_f32,
                        i,
                        black_f32[i],
                        ds.direct,
                        ds.indirect,
                        need,
                        noise,
                        bal,
                    );
                    pair_readings[slot_idx] = reading;
                    let unknown = reading.unknown;
                    // Too few stripes read: this is not a pixel the projector lights directly.
                    if unknown - layout.start + s.min_bits.min(layout.count) > layout.count {
                        readable = false;
                    }
                    missed = missed.max(unknown - layout.start);
                    coarsest = coarsest.max(unknown);
                    let coord = reading.coord();
                    match axis {
                        Axis::X => gx = coord,
                        Axis::Y => gy = coord,
                    }
                }
                unread[i] = missed.min(254) as u8;
                let stripes = |axis: Axis| {
                    crate::focus::pixel(
                        |width| {
                            let at = slot_of(axis, width)?;
                            let a = f64::from(photos_f32.get(at)?.as_ref()?[i]);
                            let b = f64::from(photos_f32.get(at + 1)?.as_ref()?[i]);
                            Some((a - b).abs())
                        },
                        f64::from(s.min_bit_contrast),
                    )
                };
                let (sx_kept, sy_kept) = (stripes(Axis::X), stripes(Axis::Y));
                if raw_white.data[i] < softread::CLIPPED {
                    let cx = (i as u32) % self.cw.max(1);
                    let cy = (i as u32) / self.cw.max(1);
                    tile_contrast.push_pixel(cx, cy, sx_kept, sy_kept);
                }
                let px = crate::focus::encode(sx_kept, sy_kept);
                sharp.data[i * 4..i * 4 + 4].copy_from_slice(&px);
                if readable && gx < self.code.w as f32 && gy < self.code.h as f32 {
                    proj[i] = [gx, gy];
                    confidence[i] = ds.direct.round().clamp(0.0, 255.0) as u8;
                    band[i] = coarsest.min(254) as u8;
                    rough_readings[i] = Some(pair_readings);
                    valid += 1;
                }
            }
            let glow = direct::detect_glow(&direct::GlowInput {
                width: self.cw,
                height: self.ch,
                photos_f32: &photos_f32,
                raw_white: &raw_white,
                contrast: &contrast_f32,
                direct: &direct_f32,
                indirect: &indirect_f32,
                reached: &reached,
                sharp: &sharp,
                noise,
                x_axis,
                y_axis,
            });
            for (i, &g) in glow.data.iter().enumerate() {
                if g > 0 && proj[i][0].is_finite() {
                    proj[i] = [f32::NAN; 2];
                    confidence[i] = 0;
                    band[i] = 0;
                    unread[i] = crate::trouble::UNLIT;
                    rough_readings[i] = None;
                    valid = valid.saturating_sub(1);
                }
            }
            let reading_error = self.refine_subpixel(
                &photos_f32,
                [&white_f32, &black_f32],
                &self.noise,
                &gains_f32,
                &tile_contrast,
                &rough_readings,
                &direct_f32,
                noise,
                x_axis,
                y_axis,
                &mut proj,
                &mut band,
                &mut unread,
            );
            if rounds == 1 && steady_state.round_ab(&mut photos_f32, &proj, noise) {
                rounds = 2;
                continue;
            }
            break (
                proj,
                confidence,
                band,
                unread,
                sharp,
                direct_img,
                indirect_img,
                glow,
                noise,
                reading_error,
                valid,
                sum,
            );
        };
        let steady = steady_state.summary(rounds);
        let correspondence = Correspondence {
            cam_w: self.cw,
            cam_h: self.ch,
            proj_w: self.code.w,
            proj_h: self.code.h,
            proj,
            confidence,
            band,
        };
        let (response, clean) = clean::compute(
            &self.code,
            self.cw,
            self.ch,
            &self.photos,
            &self.color_photos,
            &exposure.gains,
            Some(&steady_state),
            noise,
        );
        let total = correspondence.proj.len().max(1);
        Scan {
            correspondence,
            white,
            black,
            raw_white,
            raw_black,
            exposure,
            stats: ScanStats {
                valid_fraction: valid as f64 / total as f64,
                mean_contrast: sum / total as f64,
                bits_x: self.code.bx,
                bits_y: self.code.by,
            },
            unread,
            sharp,
            direct: direct_img,
            indirect: indirect_img,
            glow,
            noise,
            error: reading_error,
            response,
            clean,
            steady,
        }
    }

    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    fn refine_subpixel(
        &self,
        photos_f32: &[Option<Vec<f32>>],
        [white_f32, black_f32]: [&[f32]; 2],
        frame_noise: &[Option<Gray>],
        gains: &[f32],
        tile_contrast: &crate::focus::TileContrast,
        rough_readings: &[Option<[AxisReading; 2]>],
        direct_f32: &[f32],
        noise: f32,
        x_axis: direct::AxisLayout,
        y_axis: direct::AxisLayout,
        proj: &mut [[f32; 2]],
        band: &mut [u8],
        unread: &mut [u8],
    ) -> crate::Rgba {
        let cols = tile_contrast.cols();
        let rows = tile_contrast.rows();
        let n_tiles = cols as usize * rows as usize;
        if n_tiles == 0 || self.cw == 0 || self.ch == 0 {
            return crate::Rgba::default();
        }
        let (slopes_x, slopes_y) =
            softread::estimate_tile_slopes(proj, self.cw, self.ch, self.code.w, self.code.h);
        let gx_p80 = tile_contrast.global_p80(false);
        let gy_p80 = tile_contrast.global_p80(true);
        let mut cache = softread::ProfileCache::default();
        let mut tx_prof = vec![(0usize, 0usize); n_tiles];
        let mut ty_prof = vec![(0usize, 0usize); n_tiles];
        for ty in 0..rows {
            for tx in 0..cols {
                let tidx = (ty * cols + tx) as usize;
                let (cx, exp_x) = cache.get_or_build_indexed(slopes_x[tidx]);
                let sx = crate::focus::TileContrast::best_sigma_index(
                    tile_contrast.tile_p80(tx, ty, false),
                    gx_p80,
                    exp_x,
                );
                tx_prof[tidx] = (cx, sx);
                let (cy, exp_y) = cache.get_or_build_indexed(slopes_y[tidx]);
                let sy = crate::focus::TileContrast::best_sigma_index(
                    tile_contrast.tile_p80(tx, ty, true),
                    gy_p80,
                    exp_y,
                );
                ty_prof[tidx] = (cy, sy);
            }
        }
        let mut pairs_buf = Vec::with_capacity(x_axis.count.max(y_axis.count) as usize);
        let mut scores_buf = Vec::with_capacity(128);
        let (mut vars_buf, mut work) = (Vec::new(), error::Work::new(self.cw, self.ch));
        for (i, reading_pair) in rough_readings.iter().enumerate() {
            let Some([rx, ry]) = *reading_pair else {
                continue;
            };
            let cx = (i as u32) % self.cw;
            let cy = (i as u32) / self.cw;
            let tidx =
                ((cy / crate::focus::BLUR_TILE) * cols + (cx / crate::focus::BLUR_TILE)) as usize;
            let mut coarsest = 0u32;
            let mut missed = 0u32;
            for (axis_idx, (axis_kind, layout, rough, axis_size, prof_key, slope)) in [
                (
                    Axis::X,
                    x_axis,
                    rx,
                    self.code.w,
                    tx_prof[tidx],
                    slopes_x[tidx],
                ),
                (
                    Axis::Y,
                    y_axis,
                    ry,
                    self.code.h,
                    ty_prof[tidx],
                    slopes_y[tidx],
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let bal = self.code.balance_top(axis_kind, layout.start, layout.count);
                pairs_buf.clear();
                vars_buf.clear();
                for step in 0..layout.count as usize {
                    let slot = layout.slot(step);
                    let raw_ok = self
                        .photos
                        .get(slot)
                        .and_then(Option::as_ref)
                        .zip(self.photos.get(slot + 1).and_then(Option::as_ref))
                        .is_some_and(|(ra, rb)| {
                            ra.data[i] < softread::CLIPPED && rb.data[i] < softread::CLIPPED
                        });
                    let (pa, pb) = direct::pair_at(photos_f32, slot, i);
                    let wb = white_f32[i] + black_f32[i];
                    let (pv, pw) =
                        error::pair_var_weight(frame_noise, gains, slot, i, noise, pa, pb, wb);
                    vars_buf.push(pv);
                    let mut obs = pa - pb;
                    let mut weight = if raw_ok { pw } else { 0.0 };
                    if step == 0 {
                        if let Some((top_bit, m)) = bal {
                            balance::adjust_top_pair_obs(
                                proj[i][axis_idx],
                                axis_size,
                                top_bit,
                                m,
                                &mut obs,
                                &mut weight,
                            );
                        }
                    }
                    pairs_buf.push(softread::PairObs {
                        bit: layout.bit(step),
                        obs,
                        weight,
                    });
                }
                let profile = cache.profile(prof_key.0, prof_key.1);
                let query = softread::AxisQuery {
                    rough_coord: proj[i][axis_idx],
                    rough_value: rough.value,
                    rough_unknown: rough.unknown,
                    rough_on_edge: rough.on_edge,
                    axis_size,
                    direct: direct_f32[i],
                };
                let refined =
                    softread::refine_axis_scored(profile, query, &pairs_buf, &mut scores_buf);
                if let Some(r) = refined {
                    proj[i][axis_idx] = r.coord;
                } else {
                    coarsest = coarsest.max(rough.unknown);
                    missed = missed.max(rough.unknown - layout.start);
                }
                let input = error::AxisInput {
                    profile,
                    pairs: &pairs_buf,
                    vars: &vars_buf,
                    refined,
                    coord: proj[i][axis_idx],
                    unknown: rough.unknown,
                    on_edge: rough.on_edge,
                    slope,
                    axis_size,
                    direct: direct_f32[i],
                };
                work.set(i, axis_idx, error::axis_error(&input));
            }
            band[i] = coarsest.min(254) as u8;
            unread[i] = missed.min(254) as u8;
        }
        work.finish(proj, (&slopes_x, &slopes_y))
    }
}

/// One decoded axis of a Gray-code camera pixel.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AxisReading {
    /// Decoded binary coordinate (or the exact transition boundary when `on_edge` is true).
    pub(crate) value: u32,
    /// Lowest unresolved bit index (`0` = single pixel, `start + n` = nothing resolved).
    pub unknown: u32,
    /// True when recovered on a verified Gray-code stripe transition.
    pub(crate) on_edge: bool,
}

impl AxisReading {
    /// Projector coordinate for this reading.
    pub fn coord(self) -> f32 {
        if self.on_edge {
            return self.value as f32;
        }
        if self.unknown == 0 {
            self.value as f32 + 0.5
        } else {
            let low = (1u32 << self.unknown) - 1;
            let mid = (self.value & !low) + (1u32 << (self.unknown - 1));
            mid as f32
        }
    }
}

fn gray_to_bin(g: u32) -> u32 {
    let mut bin = g;
    let mut shift = g >> 1;
    while shift != 0 {
        bin ^= shift;
        shift >>= 1;
    }
    bin
}

/// Decodes one axis of a Gray-code pixel from coarsest bit (`start + n - 1`) down to `start`.
///
/// `pair(step)` returns `(normal, inverse)` brightness for `step`, where `step = 0` is bit
/// `start + n - 1` and `step = n - 1` is bit `start`.
///
/// When a sharp pixel sits right on a coarse stripe transition (`|a - b| < need`), reflected
/// Gray code guarantees that bit `bit - 1` is `1` on both sides of the edge and every finer
/// bit is `0`. Checking those finer bits recovers the exact transition coordinate and its true
/// uncertainty band instead of dropping the seam or marking a wide coarse band, while rejecting
/// genuinely blurred regions and depth-discontinuity mixtures.
pub(crate) fn decode_axis(
    start: u32,
    n: u32,
    need: u8,
    mut pair: impl FnMut(usize) -> (u8, u8),
) -> AxisReading {
    decode_axis_f32(start, n, f32::from(need), |step| {
        let (a, b) = pair(step);
        (f32::from(a), f32::from(b))
    })
}

pub(crate) fn decode_axis_f32(
    start: u32,
    n: u32,
    need: f32,
    mut pair: impl FnMut(usize) -> (f32, f32),
) -> AxisReading {
    let mut g = 0u32;
    let top = start + n;
    for step in 0..n as usize {
        let bit = top - 1 - step as u32;
        let (a, b) = pair(step);
        if (a - b).abs() < need {
            if bit > start {
                let (a1, b1) = pair(step + 1);
                if (a1 - b1).abs() >= need && a1 > b1 {
                    let mut edge_unknown = start;
                    let mut blur_hit = false;
                    let mut contradicted = false;
                    for finer in (step + 2)..n as usize {
                        let j = top - 1 - finer as u32;
                        let (aj, bj) = pair(finer);
                        if (aj - bj).abs() >= need {
                            if aj > bj {
                                contradicted = true;
                                break;
                            }
                        } else if !blur_hit {
                            edge_unknown = j + 1;
                            blur_hit = true;
                        }
                    }
                    if !contradicted {
                        let bin = gray_to_bin(g);
                        let base = bin & !((1u32 << (bit + 1)) - 1);
                        return AxisReading {
                            value: base + (1u32 << bit),
                            unknown: edge_unknown,
                            on_edge: true,
                        };
                    }
                }
            }
            return AxisReading {
                value: gray_to_bin(g),
                unknown: bit + 1,
                on_edge: false,
            };
        }
        if a > b {
            g |= 1 << bit;
        }
    }
    AxisReading {
        value: gray_to_bin(g),
        unknown: start,
        on_edge: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scan_says_where_the_picture_is_soft() {
        // The camera sees the projector one to one; its right half is out of focus, a blur
        // 13 px across.
        let code = GrayCode::new(256, 16);
        let mut dec = Decoder::new(&code, 256, 16);
        for (i, f) in code.frames().iter().enumerate() {
            let p = code.render(f);
            let photo = Gray::from_fn(256, 16, |x, y| {
                let v = if x < 128 {
                    f64::from(p.get(x, y))
                } else {
                    let (a, b) = (x.saturating_sub(6), (x + 6).min(255));
                    (a..=b).map(|u| f64::from(p.get(u, y))).sum::<f64>() / f64::from(b - a + 1)
                };
                (20.0 + v * 0.75) as u8
            });
            dec.add(i, &photo);
        }
        let scan = dec.finish(&DecodeSettings::default());
        let left = crate::focus::of(&scan.sharp, (20..100).map(|x| (x, 8)));
        let right = crate::focus::of(&scan.sharp, (150..230).map(|x| (x, 8)));
        assert_eq!(left.sharpest_px, Some(4), "{left:?}");
        assert!(right.sharpest_px.is_some_and(|w| w >= 16), "{right:?}");
    }

    #[test]
    fn coarse_stripe_edges_recover_instead_of_dropping_seams() {
        // A camera whose pixels straddle projector boundaries (2-px box PSF) hits 50/50 on
        // every coarse stripe seam (64, 128, 192). Transition recovery reads them to the edge
        // instead of dropping them or marking a wide coarse band.
        let code = GrayCode::new(256, 16);
        let mut dec = Decoder::new(&code, 255, 16);
        for (i, f) in code.frames().iter().enumerate() {
            let p = code.render(f);
            let photo = Gray::from_fn(255, 16, |x, y| {
                let v = (f64::from(p.get(x, y)) + f64::from(p.get(x + 1, y))) * 0.5;
                (20.0 + v * 0.8) as u8
            });
            dec.add(i, &photo);
        }
        let scan = dec.finish(&DecodeSettings::default());
        for seam in [63u32, 127, 191] {
            let got = scan
                .correspondence
                .get(seam, 8)
                .unwrap_or_else(|| panic!("seam at {seam} dropped"));
            let want = (seam + 1) as f32;
            assert!(
                (got.x - f64::from(want)).abs() <= 0.5,
                "seam {seam}: got {}, want {want}",
                got.x
            );
            assert!(
                scan.correspondence.band((8 * 255 + seam) as usize) <= 1,
                "seam {seam} should stay fine"
            );
        }
    }

    #[test]
    fn transition_recovery_rejects_blur_and_depth_mixtures() {
        // Depth-discontinuity mixture of x=100 (G=0101_0110) and x=156 (G=1101_0010):
        // bit 7 is 50/50, bit 6 is 1, bit 5 is 0, bit 4 is 1 (contradicts a bit-7 edge!).
        let mix = |bit: u32| -> (u8, u8) {
            let a = (((0x64u32 ^ 0x32) >> bit) & 1) * 200;
            let b = (((0x9cu32 ^ 0x4e) >> bit) & 1) * 200;
            let on = u32::midpoint(a, b) as u8;
            (on, 200 - on)
        };
        let r = decode_axis(0, 8, 40, |step| mix(7 - step as u32));
        assert!(!r.on_edge, "depth mixture must not recover as a seam");
        assert_eq!(r.unknown, 8);

        // Heavy blur: both bit 7 and bit 6 are low contrast -> no recovery.
        let r = decode_axis(0, 8, 40, |_| (100, 100));
        assert!(!r.on_edge);
        assert_eq!(r.unknown, 8);
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn coarse_band_coord_sits_at_band_middle_without_half_pixel_offset() {
        let fine = AxisReading {
            value: 10,
            unknown: 0,
            on_edge: false,
        };
        assert_eq!(fine.coord(), 10.5);

        // Band [0, 8) -> middle is 4.0 (not 4.5).
        let band8 = AxisReading {
            value: 2,
            unknown: 3,
            on_edge: false,
        };
        assert_eq!(band8.coord(), 4.0);

        // Band [10, 12) -> middle is 11.0 (not 11.5).
        let band2 = AxisReading {
            value: 10,
            unknown: 1,
            on_edge: false,
        };
        assert_eq!(band2.coord(), 11.0);

        // Verified transition edge -> exact boundary.
        let edge = AxisReading {
            value: 64,
            unknown: 0,
            on_edge: true,
        };
        assert_eq!(edge.coord(), 64.0);
    }
}
