//! Parameter addresses: reading and patching live values.

use super::{BannerStyle, FrameHarmony, Project, ProjectError, SourceKind, PICTURE_SCALE_RANGE};
use crate::params::{ParamAddress, ParamPatch, ParamValue};
use crate::undo::KeyedValues;
use crate::warp::WarpKind;

/// The largest layer order `/surface/<id>/z` accepts, either way. Far more layers than a show
/// has, and far from `i32`'s limits, so moving a layer above or below it never overflows.
const Z_LIMIT: f64 = 100_000.0;
/// The smallest share of a source a crop shows, each way.
pub(super) const MIN_CROP: f64 = 0.01;

impl Project {
    /// Reads the value at a parameter address, if it exists.
    #[allow(clippy::too_many_lines)]
    pub fn get_param(&self, address: &ParamAddress) -> Option<ParamValue> {
        use ParamValue::{Bool, Number};
        let raw = address.segments();
        let mut buf = [""; 8];
        if raw.len() > buf.len() {
            return None;
        }
        for (slot, seg) in buf.iter_mut().zip(raw.iter()) {
            *slot = seg.as_str();
        }
        let segs = &buf[..raw.len()];
        match segs {
            ["show", "blackout"] => Some(Bool(self.blackout)),
            ["camera", "hands"] => Some(Bool(!self.camera.hands_off)),
            ["show", "master"] => Some(Number(self.master)),
            ["show", "go_guard"] => Some(Number(self.go_guard)),
            ["music", "volume"] => Some(Number(self.music_volume)),
            ["music", "outside"] => Some(Bool(self.outside_music)),
            ["ambient", "last_light", what] => crate::last_light::address::param(self, what),
            ["ambient", rest @ ..] => self.ambient.param(rest),
            ["game", rest @ ..] => self.game.param(rest),
            ["lightbar", rest @ ..] => self.game.lightbar.param(rest),
            ["surface", id, rest @ ..] => {
                let s = self.surface(id)?;
                match rest {
                    ["opacity"] => Some(Number(s.opacity)),
                    ["level"] => Some(Number(s.level)),
                    ["visible"] => Some(Bool(s.visible)),
                    ["z"] => Some(Number(f64::from(s.z))),
                    ["crop", axis] => Some(Number(match *axis {
                        "x" => s.crop.x,
                        "y" => s.crop.y,
                        "w" => s.crop.w,
                        "h" => s.crop.h,
                        _ => return None,
                    })),
                    ["fit"] => Some(Number(s.fit.number())),
                    ["focus", "x"] => Some(Number(s.fit.focus.x)),
                    ["focus", "y"] => Some(Number(s.fit.focus.y)),
                    ["corner", n, axis] => {
                        let WarpKind::Quad(q) = &s.warp else {
                            return None;
                        };
                        let c = q.corners.get(n.parse::<usize>().ok()?)?;
                        match *axis {
                            "x" => Some(Number(c.x)),
                            "y" => Some(Number(c.y)),
                            _ => None,
                        }
                    }
                    _ => None,
                }
            }
            ["source", id, rest @ ..] => {
                let s = self.source(id)?;
                if super::colour_params::is_colour_address(&s.kind, rest) {
                    return super::colour_params::colour_param(&s.kind, rest);
                }
                if let SourceKind::DeviceStatus(d) = &s.kind {
                    return d.param(rest);
                }
                if let SourceKind::NowPlaying(np) = &s.kind {
                    return np.param(rest);
                }
                if let SourceKind::Pet(pet) = &s.kind {
                    return pet.param(rest);
                }
                if let SourceKind::Illusion(ill) = &s.kind {
                    return ill.param(rest);
                }
                if let SourceKind::Widget(w) = &s.kind {
                    return w.param(rest);
                }
                if let SourceKind::Screen(sc) = &s.kind {
                    return sc.param(rest);
                }
                if let Some(dome) = crate::snow_dome::read_snow_dome(self, id) {
                    if let Some(val) = dome.param(rest) {
                        return Some(val);
                    }
                }
                if let Some(ball) = crate::glass_ball::read_glass_ball(self, id) {
                    if let Some(val) = ball.param(rest) {
                        return Some(val);
                    }
                }
                if let Some(val) = crate::lamps::light_param(self, id, rest) {
                    return Some(val);
                }
                if matches!(s.kind, SourceKind::Clock { .. }) {
                    return super::clockface::clock_param(&s.kind, rest);
                }
                match (rest, &s.kind) {
                    (
                        ["speed"],
                        SourceKind::Generator { speed, .. }
                        | SourceKind::RoomEdges { speed, .. }
                        | SourceKind::Room { speed, .. },
                    ) => Some(Number(f64::from(*speed))),
                    (
                        ["color", part],
                        SourceKind::Generator { color, .. } | SourceKind::Solid { color },
                    ) => color_part(part).map(|i| Number(f64::from(color[i]))),
                    (["audio_reactive"], SourceKind::Generator { audio_reactive, .. }) => {
                        Some(Bool(*audio_reactive))
                    }
                    (
                        ["beats_per_cycle"],
                        SourceKind::Generator {
                            beats_per_cycle, ..
                        },
                    ) => Some(Number(beats_per_cycle.unwrap_or(0.0))),
                    (["dial"], SourceKind::Generator { pattern, dial, .. }) => pattern
                        .dial()
                        .map(|d| Number(f64::from(dial.unwrap_or(d.default)))),
                    (["restart"], SourceKind::Generator { .. }) => Some(Bool(false)),
                    (["text"], SourceKind::Room { text, .. }) => {
                        Some(ParamValue::Text(text.clone()))
                    }
                    ([name], SourceKind::Room { tuning, .. }) if tuning.param(name).is_some() => {
                        tuning.param(name)
                    }
                    (["size"], SourceKind::Paint { size, .. }) => Some(Number(f64::from(*size))),
                    (["fade_seconds"], SourceKind::Paint { fade_seconds, .. }) => {
                        Some(Number(f64::from(*fade_seconds)))
                    }
                    (["speed"], SourceKind::Notifications { speed, .. }) => {
                        Some(Number(f64::from(*speed)))
                    }
                    (["passes"], SourceKind::Notifications { passes, .. }) => {
                        Some(Number(f64::from(*passes)))
                    }
                    (["wide"], SourceKind::Notifications { wide, .. }) => {
                        Some(Number(f64::from(*wide)))
                    }
                    (["peak"], SourceKind::NoticeGlow { peak, .. }) => {
                        Some(Number(f64::from(*peak)))
                    }
                    (["images"], SourceKind::Notifications { images, .. }) => Some(Bool(*images)),
                    (["image_peak"], SourceKind::Notifications { image_peak, .. }) => {
                        Some(Number(f64::from(*image_peak)))
                    }
                    (["picture_scale"], SourceKind::Notifications { picture, .. }) => {
                        Some(Number(f64::from(picture.picture_scale)))
                    }
                    (["frame"], SourceKind::Notifications { picture, .. }) => {
                        Some(Bool(picture.frame))
                    }
                    (["frame_harmony"], SourceKind::Notifications { picture, .. }) => {
                        Some(ParamValue::Text(picture.frame_harmony.name().to_string()))
                    }
                    (["text_follows_frame"], SourceKind::Notifications { picture, .. }) => {
                        Some(Bool(picture.text_follows_frame))
                    }
                    ([name], SourceKind::Notifications { banner, .. })
                        if banner.param(name).is_some() =>
                    {
                        banner.param(name)
                    }
                    (["style"], SourceKind::NoticeGlow { style, .. }) => {
                        Some(ParamValue::Text(style.name().to_string()))
                    }
                    (["play"], k) => k.playback().map(|p| Bool(!p.paused)),
                    (["loop"], k) => k.playback().map(|p| Bool(p.looping)),
                    (["speed"], k) => k.playback().map(|p| Number(p.speed)),
                    (["restart"], k) => k.playback().map(|_| Bool(false)),
                    _ => None,
                }
            }
            ["output", id, rest @ ..] => {
                let o = self.output(id)?;
                match rest {
                    ["enabled"] => Some(Bool(o.enabled)),
                    ["brightness"] => Some(Number(o.color.brightness)),
                    ["contrast"] => Some(Number(o.color.contrast)),
                    ["gamma"] => Some(Number(o.color.gamma)),
                    ["sharpen"] => Some(Number(o.color.sharpen)),
                    ["linear_light"] => Some(Bool(o.color.linear_light)),
                    ["gain", "r"] => Some(Number(o.color.gain[0])),
                    ["gain", "g"] => Some(Number(o.color.gain[1])),
                    ["gain", "b"] => Some(Number(o.color.gain[2])),
                    ["blend", "gamma"] => Some(Number(o.blend.gamma)),
                    ["blend", edge, "width"] => {
                        let e = match *edge {
                            "left" => o.blend.left,
                            "right" => o.blend.right,
                            "top" => o.blend.top,
                            "bottom" => o.blend.bottom,
                            _ => return None,
                        };
                        Some(Number(e.width))
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Applies a parameter change.
    // One arm per address, the same shape as `get_param`: longer, not harder to read.
    #[allow(clippy::too_many_lines)]
    pub fn apply_patch(&mut self, patch: &ParamPatch) -> Result<(), ProjectError> {
        let unknown = || ProjectError::UnknownParam(patch.address.to_string());
        let bad = || ProjectError::BadValue(patch.address.to_string(), patch.value.clone());
        // NaN and infinities are refused: `clamp` lets NaN through, and one NaN master blacks
        // out the whole show while every control still shows the old value.
        let num = || {
            patch
                .value
                .as_f64()
                .filter(|v| v.is_finite())
                .ok_or_else(bad)
        };
        let boolean = || patch.value.as_bool().ok_or_else(bad);
        let raw = patch.address.segments();
        let mut buf = [""; 8];
        if raw.len() > buf.len() {
            return Err(unknown());
        }
        for (slot, seg) in buf.iter_mut().zip(raw.iter()) {
            *slot = seg.as_str();
        }
        let segs = &buf[..raw.len()];
        match segs {
            ["show", "blackout"] => self.blackout = boolean()?,
            ["camera", "hands"] => self.camera.hands_off = !boolean()?,
            ["show", "master"] => self.master = num()?.clamp(0.0, 1.0),
            ["show", "go_guard"] => self.go_guard = num()?.clamp(0.0, super::MAX_GO_GUARD),
            ["music", "volume"] => self.music_volume = num()?.clamp(0.0, 1.0),
            ["music", "outside"] => self.outside_music = boolean()?,
            ["ambient", "last_light", what] => {
                match crate::last_light::address::apply(self, what, &patch.value) {
                    Some(true) => {}
                    Some(false) => return Err(bad()),
                    None => return Err(unknown()),
                }
            }
            ["ambient", rest @ ..] => match self.ambient.apply(rest, &patch.value) {
                Some(true) => {}
                Some(false) => return Err(bad()),
                None => return Err(unknown()),
            },
            ["game", rest @ ..] => match self.game.apply(rest, &patch.value) {
                Some(true) => {}
                Some(false) => return Err(bad()),
                None => return Err(unknown()),
            },
            ["lightbar", rest @ ..] => match self.game.lightbar.apply(rest, &patch.value) {
                Some(true) => {}
                Some(false) => return Err(bad()),
                None => return Err(unknown()),
            },
            ["surface", id, rest @ ..] => {
                let s = self.surface_mut(id).ok_or_else(unknown)?;
                match rest {
                    ["opacity"] => s.opacity = num()?.clamp(0.0, 1.0),
                    ["level"] => s.level = num()?.clamp(0.0, 1.0),
                    ["visible"] => s.visible = boolean()?,
                    ["z"] => s.z = num()?.round().clamp(-Z_LIMIT, Z_LIMIT) as i32,
                    ["crop", axis] => {
                        let v = num()?;
                        if !s.crop.set(axis, v) {
                            return Err(unknown());
                        }
                    }
                    ["fit"] => {
                        let named = super::FitMode::ALL.into_iter().find(|m| {
                            matches!(&patch.value, ParamValue::Text(t)
                                if t.trim().eq_ignore_ascii_case(m.name()))
                        });
                        match named {
                            Some(mode) => (s.fit.mode, s.fit.toward_next) = (mode, 0.0),
                            None => s.fit.set_number(num()?),
                        }
                    }
                    ["focus", "x"] => s.fit.focus.x = num()?.clamp(0.0, 1.0),
                    ["focus", "y"] => s.fit.focus.y = num()?.clamp(0.0, 1.0),
                    ["corner", n, axis] => {
                        let v = num()?;
                        let WarpKind::Quad(q) = &mut s.warp else {
                            return Err(unknown());
                        };
                        let i = n.parse::<usize>().map_err(|_| unknown())?;
                        let c = q.corners.get_mut(i).ok_or_else(unknown)?;
                        match *axis {
                            "x" => c.x = v,
                            "y" => c.y = v,
                            _ => return Err(unknown()),
                        }
                    }
                    _ => return Err(unknown()),
                }
            }
            ["source", id, rest @ ..] => {
                if self.source(id).is_none() {
                    return Err(unknown());
                }
                if let Some(mut dome) = crate::snow_dome::read_snow_dome(self, id) {
                    if let Some(ok) = dome.apply(rest, &patch.value) {
                        if ok {
                            crate::snow_dome::write_snow_dome(self, id, dome);
                            return Ok(());
                        }
                        return Err(bad());
                    }
                }
                if let Some(mut ball) = crate::glass_ball::read_glass_ball(self, id) {
                    if let Some(ok) = ball.apply(rest, &patch.value) {
                        if ok {
                            crate::glass_ball::write_glass_ball(self, id, ball);
                            return Ok(());
                        }
                        return Err(bad());
                    }
                }
                // An old cue may still carry the white the stand-in used to be.
                if matches!(rest, ["color", ..]) && crate::stand_in::is_app_drawn(self, id) {
                    return Ok(());
                }
                match crate::lamps::apply_light(self, id, rest, &patch.value) {
                    Some(true) => return Ok(()),
                    Some(false) => return Err(bad()),
                    None => {}
                }
                let s = self
                    .sources
                    .iter_mut()
                    .find(|s| s.id == *id)
                    .ok_or_else(unknown)?;
                match super::colour_params::apply_colour(&mut s.kind, rest, &patch.value) {
                    Some(true) => return Ok(()),
                    Some(false) => return Err(bad()),
                    None => {}
                }
                if let SourceKind::DeviceStatus(d) = &mut s.kind {
                    return match d.apply(rest, &patch.value) {
                        Some(true) => Ok(()),
                        Some(false) => Err(bad()),
                        None => Err(unknown()),
                    };
                }
                if let SourceKind::NowPlaying(np) = &mut s.kind {
                    return match np.apply(rest, &patch.value) {
                        Some(true) => Ok(()),
                        Some(false) => Err(bad()),
                        None => Err(unknown()),
                    };
                }
                if let SourceKind::Pet(pet) = &mut s.kind {
                    return match pet.apply(rest, &patch.value) {
                        Some(true) => Ok(()),
                        Some(false) => Err(bad()),
                        None => Err(unknown()),
                    };
                }
                if let SourceKind::Illusion(ill) = &mut s.kind {
                    return match ill.apply(rest, &patch.value) {
                        Some(true) => Ok(()),
                        Some(false) => Err(bad()),
                        None => Err(unknown()),
                    };
                }
                if let SourceKind::Widget(w) = &mut s.kind {
                    if super::widget::owner_only(rest) {
                        return Err(ProjectError::OwnerOnly(patch.address.to_string()));
                    }
                    return match w.apply(rest, &patch.value) {
                        Some(true) => Ok(()),
                        Some(false) => Err(bad()),
                        None => Err(unknown()),
                    };
                }
                if let SourceKind::Screen(sc) = &mut s.kind {
                    return match sc.apply(rest, &patch.value) {
                        Some(true) => Ok(()),
                        Some(false) => Err(bad()),
                        None => Err(unknown()),
                    };
                }
                if matches!(s.kind, SourceKind::Clock { .. }) {
                    return match super::clockface::apply_clock(&mut s.kind, rest, &patch.value) {
                        Some(true) => Ok(()),
                        Some(false) => Err(bad()),
                        None => Err(unknown()),
                    };
                }
                if let (
                    ["speed"],
                    SourceKind::Generator { speed, .. }
                    | SourceKind::RoomEdges { speed, .. }
                    | SourceKind::Room { speed, .. },
                ) = (rest, &mut s.kind)
                {
                    *speed = num()?.clamp(0.0, 10.0) as f32;
                    return Ok(());
                }
                if let (
                    ["color", part],
                    SourceKind::Generator { color, .. } | SourceKind::Solid { color },
                ) = (rest, &mut s.kind)
                {
                    let i = color_part(part).ok_or_else(unknown)?;
                    color[i] = num()?.clamp(0.0, 1.0) as f32;
                    return Ok(());
                }
                if let (["audio_reactive"], SourceKind::Generator { audio_reactive, .. }) =
                    (rest, &mut s.kind)
                {
                    *audio_reactive = boolean()?;
                    return Ok(());
                }
                if let (
                    ["beats_per_cycle"],
                    SourceKind::Generator {
                        beats_per_cycle, ..
                    },
                ) = (rest, &mut s.kind)
                {
                    let beats = num()?;
                    *beats_per_cycle = (beats > 0.0).then(|| beats.clamp(0.25, 64.0));
                    return Ok(());
                }
                if let (["dial"], SourceKind::Generator { pattern, dial, .. }) = (rest, &mut s.kind)
                {
                    if pattern.dial().is_none() {
                        return Err(unknown());
                    }
                    *dial = Some(num()?.clamp(0.0, 1.0) as f32);
                    return Ok(());
                }
                if let (["restart"], SourceKind::Generator { restart_token, .. }) =
                    (rest, &mut s.kind)
                {
                    *restart_token = restart_token.wrapping_add(1);
                    return Ok(());
                }
                if let (["text"], SourceKind::Room { text, .. }) = (rest, &mut s.kind) {
                    let ParamValue::Text(t) = &patch.value else {
                        return Err(bad());
                    };
                    text.clone_from(t);
                    return Ok(());
                }
                if let ([name], SourceKind::Room { tuning, .. }) = (rest, &mut s.kind) {
                    match tuning.apply(name, &patch.value) {
                        Some(true) => return Ok(()),
                        Some(false) => return Err(bad()),
                        None => {}
                    }
                }
                if let (["size"], SourceKind::Paint { size, .. }) = (rest, &mut s.kind) {
                    *size = num()?.clamp(2.0, 80.0) as f32;
                    return Ok(());
                }
                if let (["fade_seconds"], SourceKind::Paint { fade_seconds, .. }) =
                    (rest, &mut s.kind)
                {
                    *fade_seconds = num()?.clamp(0.0, 30.0) as f32;
                    return Ok(());
                }
                if let (["speed"], SourceKind::Notifications { speed, .. }) = (rest, &mut s.kind) {
                    *speed = num()?.clamp(0.5, 8.0) as f32;
                    return Ok(());
                }
                if let (["passes"], SourceKind::Notifications { passes, .. }) = (rest, &mut s.kind)
                {
                    *passes = num()?.round().clamp(1.0, 10.0) as u32;
                    return Ok(());
                }
                if let (["wide"], SourceKind::Notifications { wide, .. }) = (rest, &mut s.kind) {
                    *wide = num()?.clamp(1.0, 32.0) as f32;
                    return Ok(());
                }
                if let (["peak"], SourceKind::NoticeGlow { peak, .. }) = (rest, &mut s.kind) {
                    *peak = num()?.clamp(0.0, 1.0) as f32;
                    return Ok(());
                }
                match (rest, &mut s.kind) {
                    (["images"], SourceKind::Notifications { images, .. }) => {
                        *images = boolean()?;
                        return Ok(());
                    }
                    (["image_peak"], SourceKind::Notifications { image_peak, .. }) => {
                        *image_peak = num()?.clamp(0.0, 1.0) as f32;
                        return Ok(());
                    }
                    (["picture_scale"], SourceKind::Notifications { picture, .. }) => {
                        let (lo, hi) = PICTURE_SCALE_RANGE;
                        picture.picture_scale = (num()? as f32).clamp(lo, hi);
                        return Ok(());
                    }
                    (["frame"], SourceKind::Notifications { picture, .. }) => {
                        picture.frame = boolean()?;
                        return Ok(());
                    }
                    (["frame_harmony"], SourceKind::Notifications { picture, .. }) => {
                        picture.frame_harmony = match &patch.value {
                            ParamValue::Text(t) => FrameHarmony::parse(t),
                            v => v.as_f64().and_then(FrameHarmony::from_index),
                        }
                        .ok_or_else(bad)?;
                        return Ok(());
                    }
                    (["text_follows_frame"], SourceKind::Notifications { picture, .. }) => {
                        picture.text_follows_frame = boolean()?;
                        return Ok(());
                    }
                    ([name], SourceKind::Notifications { banner, .. }) => {
                        match banner.apply(name, &patch.value) {
                            Some(true) => return Ok(()),
                            Some(false) => return Err(bad()),
                            None => {}
                        }
                    }
                    (["style"], SourceKind::NoticeGlow { style, .. }) => {
                        *style = BannerStyle::parse(&patch.value).ok_or_else(bad)?;
                        return Ok(());
                    }
                    _ => {}
                }
                let pb = s.kind.playback_mut().ok_or_else(unknown)?;
                match rest {
                    ["play"] => pb.paused = !boolean()?,
                    ["loop"] => pb.looping = boolean()?,
                    ["speed"] => pb.speed = num()?.clamp(0.0, 16.0),
                    ["restart"] => pb.restart_token = pb.restart_token.wrapping_add(1),
                    _ => return Err(unknown()),
                }
            }
            ["output", id, rest @ ..] => {
                let o = self.output_mut(id).ok_or_else(unknown)?;
                match rest {
                    ["enabled"] => o.enabled = boolean()?,
                    ["brightness"] => o.color.brightness = num()?.clamp(0.0, 4.0),
                    ["contrast"] => o.color.contrast = num()?.clamp(0.0, 4.0),
                    ["gamma"] => o.color.gamma = num()?.clamp(0.2, 5.0),
                    ["sharpen"] => o.color.sharpen = num()?.clamp(0.0, 2.0),
                    ["linear_light"] => o.color.linear_light = boolean()?,
                    ["gain", "r"] => o.color.gain[0] = num()?.clamp(0.0, 2.0),
                    ["gain", "g"] => o.color.gain[1] = num()?.clamp(0.0, 2.0),
                    ["gain", "b"] => o.color.gain[2] = num()?.clamp(0.0, 2.0),
                    ["blend", "gamma"] => o.blend.gamma = num()?.clamp(0.5, 4.0),
                    ["blend", edge, "width"] => {
                        let v = num()?.clamp(0.0, 1.0);
                        let e = match *edge {
                            "left" => &mut o.blend.left,
                            "right" => &mut o.blend.right,
                            "top" => &mut o.blend.top,
                            "bottom" => &mut o.blend.bottom,
                            _ => return Err(unknown()),
                        };
                        e.width = v;
                    }
                    _ => return Err(unknown()),
                }
            }
            _ => return Err(unknown()),
        }
        Ok(())
    }
}

impl KeyedValues<ParamValue> for Project {
    fn set_keyed(&mut self, key: &str, value: &ParamValue) {
        if let Ok(address) = ParamAddress::parse(key) {
            // Undo commands are built from values this project produced, so a failure here
            // means the target was deleted since; ignoring it is the right thing for undo.
            let _ = self.apply_patch(&ParamPatch {
                address,
                value: value.clone(),
            });
        }
    }
}

/// Which part of an RGBA colour `/source/<id>/color/<part>` names: `r`, `g`, `b` or `a`.
fn color_part(part: &str) -> Option<usize> {
    ["r", "g", "b", "a"].iter().position(|p| *p == part)
}

impl super::Crop {
    /// Sets one side of the part of the source shown (0 to 1 of it), keeping it inside the
    /// source and at least [`MIN_CROP`] of it each way: a position that would push the box
    /// out shrinks it. False for an axis that is not `x`, `y`, `w` or `h`.
    fn set(&mut self, axis: &str, v: f64) -> bool {
        match axis {
            "x" => {
                self.x = v.clamp(0.0, 1.0 - MIN_CROP);
                self.w = self.w.min(1.0 - self.x);
            }
            "y" => {
                self.y = v.clamp(0.0, 1.0 - MIN_CROP);
                self.h = self.h.min(1.0 - self.y);
            }
            // `max` keeps the upper bound a number at or above the lower one even when the
            // other side came from a file as NaN or past 1: `clamp` would end the program.
            "w" => self.w = v.clamp(MIN_CROP, (1.0 - self.x).max(MIN_CROP)),
            "h" => self.h = v.clamp(MIN_CROP, (1.0 - self.y).max(MIN_CROP)),
            _ => return false,
        }
        true
    }
}
