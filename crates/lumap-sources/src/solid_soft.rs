//! The source behind every solid: a plain colour, one of the Library's lights
//! ([`crate::light_shapes`]), Last Light, or Borrow a Colour.
//!
//! The flat light with a soft edge that this file draws itself is the light of shows saved before
//! lights had shapes. It keeps the look it had.

use crate::borrow_colour_src::{is_borrow_colour_source, BorrowColourSource};
use crate::last_light_src::{is_last_light_source, LastLightSource};
use crate::light_shapes::{outline_of, project_night, LightRoom, ShapedLight};
use crate::{Frame, FrameSource};
use lumap_core::lamps::{
    kelvin_to_rgb, LightSettings, LightShape, MAX_SOFT_EDGE_PCT, MAX_WARMTH_K,
};
use lumap_core::project::{Project, SourceKind};
use std::sync::Arc;

const LIGHT_BASE_SIZE: u32 = 256;

/// The tables kept beside a show's sources, keyed by source id, that mark a Solid as drawn by
/// something else: a soft-edged light, Hidden Strip Lights (the key lumap-session's
/// `room::whole::HIDDEN_STRIP_EXTRA_KEY` names) and Dome over Your Mug.
const DRAWN_SOLID_KEYS: [&str; 3] = [
    lumap_core::lamps::LIGHTS_EXTRA_KEY,
    "hidden_strip_lights",
    lumap_core::snow_dome::SNOW_DOME_EXTRA_KEY,
];

/// True when the Solid `source_id` is its plain colour from edge to edge. A soft-edged light,
/// Hidden Strip Lights, Dome over Your Mug, Last Light and Borrow a Colour are drawn: their flat
/// colour would flash the whole surface. A mark that cannot be read still counts as drawn: the
/// cost of a wrong "drawn" is one frame's wait, of a wrong "flat" a flash.
pub(crate) fn is_flat(project: &Project, source_id: &str) -> bool {
    let marked = DRAWN_SOLID_KEYS.iter().any(|key| {
        project.extra.get(*key).is_some_and(|marks| {
            marks
                .as_table()
                .is_some_and(|sources| sources.contains_key(source_id))
        })
    });
    !marked
        && !is_last_light_source(project, source_id)
        && !is_borrow_colour_source(project, source_id)
}

/// Smooth border feather multiplier (`0.0` at and just inside the border when `soft_edge_pct > 0`,
/// rising smoothly to `1.0` inside).
#[must_use]
pub fn edge_feather(x: u32, y: u32, width: u32, height: u32, soft_edge_pct: f32) -> f32 {
    if !soft_edge_pct.is_finite() || soft_edge_pct <= 0.0 || width < 3 || height < 3 {
        return 1.0;
    }
    let short = width.min(height) as f32;
    let feather_px = (short * (soft_edge_pct.clamp(0.0, MAX_SOFT_EDGE_PCT) / 100.0)).max(1.0);
    let dx = x.min(width - 1 - x) as f32;
    let dy = y.min(height - 1 - y) as f32;
    let dist = dx.min(dy);
    let inset = if feather_px >= 3.0 { 1.0 } else { 0.0 };
    let t = ((dist - inset) / (feather_px - inset).max(1.0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Renders a solid light frame with Kelvin warmth and border soft-edge feathering to `#000000`.
#[must_use]
pub fn render_soft_solid(
    color: [f32; 4],
    settings: LightSettings,
    width: u32,
    height: u32,
) -> Frame {
    let clean = settings.sanitised();
    let plain = clean.soft_edge_pct <= 0.0 && (clean.warmth_k - MAX_WARMTH_K).abs() < 1.0;
    if plain && clean.brightness >= 1.0 {
        let c = color.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        return Frame::solid(width.max(1), height.max(1), c);
    }
    let warm = kelvin_to_rgb(clean.warmth_k);
    let base = [
        color[0].clamp(0.0, 1.0) * warm[0] * clean.brightness,
        color[1].clamp(0.0, 1.0) * warm[1] * clean.brightness,
        color[2].clamp(0.0, 1.0) * warm[2] * clean.brightness,
    ];
    let a = (color[3].clamp(0.0, 1.0) * 255.0).round() as u8;
    let (w, h) = (width.max(1), height.max(1));
    Frame::from_fn_scoped(w, h, |x, y| {
        let f = edge_feather(x, y, w, h, clean.soft_edge_pct);
        [
            (base[0] * f * 255.0).round() as u8,
            (base[1] * f * 255.0).round() as u8,
            (base[2] * f * 255.0).round() as u8,
            a,
        ]
    })
}

/// The size a picture for a place of `aspect` is drawn at.
fn size_for(aspect: Option<f64>) -> (u32, u32) {
    match aspect {
        Some(a) if a.is_finite() && a > 0.0 => crate::size_at_aspect(a, LIGHT_BASE_SIZE),
        _ => (LIGHT_BASE_SIZE, LIGHT_BASE_SIZE),
    }
}

/// Frame source for solids, the Library's lights, Last Light and Borrow a Colour.
pub struct SoftSolidSource {
    source_id: String,
    color: [f32; 4],
    settings: LightSettings,
    has_light: bool,
    aspect: Option<f64>,
    frame: Arc<Frame>,
    /// The light, when it has a shape; `frame` is not used then.
    shaped: Option<ShapedLight>,
    light_room: LightRoom,
    last_light: Option<LastLightSource>,
    /// What Last Light was last told of the room, for a Last Light made after it.
    room: Arc<crate::last_light_src::LastLightRoom>,
    borrow_colour: Option<BorrowColourSource>,
}

impl SoftSolidSource {
    /// Opens a `SourceKind::Solid` from a project; stays 16x16 flat until `solid_light`,
    /// `last_light_sources`, or `borrow_colour_sources` is configured in `Project::extra`.
    #[must_use]
    pub fn new(source_id: String, color: [f32; 4]) -> Self {
        let flat = color.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        Self {
            source_id,
            color,
            settings: LightSettings::flat(),
            has_light: false,
            aspect: None,
            frame: Arc::new(Frame::solid(16, 16, flat)),
            shaped: None,
            light_room: LightRoom::default(),
            last_light: None,
            room: Arc::default(),
            borrow_colour: None,
        }
    }

    /// Takes a light's settings, `None` for a plain colour.
    fn take_light(&mut self, light: Option<LightSettings>) {
        let has_light = light.is_some();
        let next = light.unwrap_or(LightSettings::flat());
        if has_light == self.has_light && next == self.settings {
            return;
        }
        (self.has_light, self.settings) = (has_light, next);
        self.rebuild();
    }

    fn rebuild(&mut self) {
        if self.settings.shape != LightShape::Flat {
            let shaped = self
                .shaped
                .get_or_insert_with(|| ShapedLight::new(self.settings, self.color));
            shaped.set(self.settings, self.color);
            shaped.set_room(self.light_room);
            shaped.set_aspect(self.aspect);
            return;
        }
        self.shaped = None;
        if !self.has_light {
            let flat = self
                .color
                .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
            self.frame = Arc::new(Frame::solid(16, 16, flat));
            return;
        }
        let (w, h) = size_for(self.aspect);
        self.frame = Arc::new(render_soft_solid(self.color, self.settings, w, h));
    }
}

impl FrameSource for SoftSolidSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        if let Some(ll) = &mut self.last_light {
            return ll.frame(t);
        }
        if let Some(bc) = &mut self.borrow_colour {
            return bc.frame(t);
        }
        if let Some(shaped) = &mut self.shaped {
            return Some(shaped.frame(t));
        }
        Some(Arc::clone(&self.frame))
    }

    fn is_live(&self) -> bool {
        self.last_light.as_ref().is_some_and(FrameSource::is_live)
            || self
                .borrow_colour
                .as_ref()
                .is_some_and(FrameSource::is_live)
            || self.shaped.as_ref().is_some_and(|s| s.a_second() > 0.0)
    }

    fn rests(&self) -> bool {
        if let Some(ll) = &self.last_light {
            return ll.rests();
        }
        self.has_light || self.borrow_colour.as_ref().is_some_and(FrameSource::rests)
    }

    fn configure(&mut self, kind: &SourceKind) {
        if let Some(bc) = &mut self.borrow_colour {
            bc.configure(kind);
            return;
        }
        if let SourceKind::Solid { color } = kind {
            if color
                .iter()
                .zip(self.color)
                .any(|(a, b)| (a - b).abs() > 1e-5)
            {
                self.color = *color;
                self.rebuild();
            }
        }
    }

    fn configure_project(&mut self, project: &Project) {
        let _ = self.configure_project_changed(project);
    }

    fn configure_project_changed(&mut self, project: &Project) -> bool {
        let was_ll = self.last_light.is_some();
        let was_bc = self.borrow_colour.is_some();
        let was_has_light = self.has_light;
        let was_settings = self.settings;
        if is_last_light_source(project, &self.source_id) {
            self.borrow_colour = None;
            let ll = self.last_light.get_or_insert_with(LastLightSource::new);
            ll.take_room(&self.room, &self.source_id);
            ll.configure_project(project);
            let _ = ll.set_shown_aspect(self.aspect);
            return !was_ll || was_bc;
        }
        self.last_light = None;
        if is_borrow_colour_source(project, &self.source_id) {
            let (id, aspect) = (&self.source_id, self.aspect);
            let bc = self
                .borrow_colour
                .get_or_insert_with(|| BorrowColourSource::new(id.clone(), aspect));
            bc.take_room(&self.room);
            bc.configure_project(project);
            return was_ll || !was_bc;
        }
        self.borrow_colour = None;
        self.take_light(LightSettings::read(project, &self.source_id));
        let mut shaped_changed = false;
        if let Some(shaped) = &mut self.shaped {
            let was_stale = shaped.is_stale();
            shaped.set_outline(outline_of(project, &self.source_id));
            shaped.set_project_night(project_night(project));
            // A surface says its shape itself; an ambient piece's is read here.
            if self.aspect.is_none() {
                shaped.set_aspect(crate::shape::piece_aspect(project, &self.source_id));
            }
            shaped_changed = shaped.is_stale() && !was_stale;
        }
        was_ll
            || was_bc
            || self.has_light != was_has_light
            || self.settings != was_settings
            || shaped_changed
    }

    fn set_light_room(&mut self, room: LightRoom) {
        self.light_room = room;
        if let Some(shaped) = &mut self.shaped {
            shaped.set_room(room);
        }
    }

    fn set_hour(&mut self, hour: Option<crate::ShowHour>) {
        if let Some(ll) = &mut self.last_light {
            ll.set_hour(hour);
        }
    }

    fn set_last_light_room(&mut self, room: &Arc<crate::last_light_src::LastLightRoom>) {
        self.room = Arc::clone(room);
        if let Some(ll) = &mut self.last_light {
            ll.take_room(room, &self.source_id);
        }
        if let Some(bc) = &mut self.borrow_colour {
            bc.take_room(room);
        }
    }

    fn set_shown_aspect(&mut self, aspect: Option<f64>) -> bool {
        if aspect == self.aspect {
            return false;
        }
        self.aspect = aspect;
        if let Some(ll) = &mut self.last_light {
            return ll.set_shown_aspect(aspect);
        }
        if let Some(bc) = &mut self.borrow_colour {
            return bc.set_shown_aspect(aspect);
        }
        if !self.has_light {
            return false;
        }
        self.rebuild();
        true
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_core::project::Source;

    #[test]
    fn soft_edge_white_renders_to_black_before_border() {
        let frame = render_soft_solid([1.0; 4], LightSettings::default(), 256, 256);
        assert_eq!(frame.pixel(0, 0), [0, 0, 0, 255]);
        assert_eq!(frame.pixel(1, 1), [0, 0, 0, 255]);
        assert_eq!(frame.pixel(i64::from(frame.width) - 1, 10), [0, 0, 0, 255]);
        let center = frame.pixel(i64::from(frame.width / 2), i64::from(frame.height / 2));
        assert!(center[0] >= 250 && center[1] > 150 && center[2] > 90);
        // Smooth monotonic ramp from border inward.
        let near = frame.pixel(10, i64::from(frame.height / 2));
        assert!(near[0] > 0 && near[0] < center[0]);
    }

    #[test]
    fn warmth_1800k_to_6500k_shifts_monotonically_from_amber_to_neutral() {
        let candle = kelvin_to_rgb(1800.0);
        let warm = kelvin_to_rgb(3000.0);
        let day = kelvin_to_rgb(6500.0);
        assert!(candle[2] < warm[2] && warm[2] < day[2]);
        assert!(candle[1] < warm[1] && warm[1] < day[1]);
        assert!((day[0] - 1.0).abs() < 1e-4 && (day[2] - 1.0).abs() < 1e-4);
    }

    #[test]
    fn solid_light_roundtrips_through_project_extra_and_configures_source() {
        let mut project = Project::default();
        project.sources.push(Source {
            id: "warm-white".into(),
            kind: SourceKind::Solid { color: [1.0; 4] },
        });
        LightSettings {
            warmth_k: 2400.0,
            soft_edge_pct: 20.0,
            ..LightSettings::default()
        }
        .write(&mut project, "warm-white");
        let mut src = SoftSolidSource::new("warm-white".into(), [1.0; 4]);
        // Legacy solid before project config stays flat.
        assert_eq!(src.frame(0.0).unwrap().pixel(0, 0), [255, 255, 255, 255]);
        src.configure_project(&project);
        let f = src.frame(0.0).unwrap();
        assert_eq!(f.pixel(0, 0), [0, 0, 0, 255]);
        let center = f.pixel(128, 128);
        assert!(center[0] > center[2]);
    }

    #[test]
    fn borrow_colour_marker_delegates_soft_solid_to_borrow_colour_source() {
        use crate::borrow_colour_src::mark_borrow_colour_source;

        let mut project = Project::default();
        project.sources.push(Source {
            id: "borrow-1".into(),
            kind: SourceKind::Solid { color: [1.0; 4] },
        });
        mark_borrow_colour_source(&mut project, "borrow-1");
        let mut src = SoftSolidSource::new("borrow-1".into(), [1.0; 4]);
        src.configure_project(&project);
        assert!(src.borrow_colour.is_some());
        assert!(src.frame(0.0).is_some());
    }

    /// Only a Solid that nothing else draws is its flat colour: every mark kept beside the
    /// sources counts, also one that cannot be read.
    #[test]
    fn a_solid_that_something_else_draws_is_never_called_flat() {
        let mut p = Project::default();
        for id in ["plain", "soft", "strip", "dome", "unreadable"] {
            p.sources.push(Source {
                id: id.into(),
                kind: SourceKind::Solid {
                    color: [0.95, 0.85, 0.10, 1.0],
                },
            });
        }
        LightSettings::default().write(&mut p, "soft");
        for (key, id, mark) in [
            (
                "hidden_strip_lights",
                "strip",
                serde_json::json!({ "reach_px": 110.0 }),
            ),
            ("snow_dome", "dome", serde_json::json!({ "object": "mug" })),
            (
                lumap_core::lamps::LIGHTS_EXTRA_KEY,
                "unreadable",
                serde_json::json!("not settings"),
            ),
        ] {
            let mut marks = p
                .extra
                .get(key)
                .and_then(|v| serde_json::to_value(v).ok())
                .and_then(|v| v.as_object().cloned())
                .unwrap_or_default();
            marks.insert(id.to_string(), mark);
            p.extra.insert(
                key.to_string(),
                serde_json::from_value(serde_json::Value::Object(marks)).unwrap(),
            );
        }
        assert!(is_flat(&p, "plain"));
        for id in ["soft", "strip", "dome", "unreadable"] {
            assert!(!is_flat(&p, id), "{id}");
        }
    }

    /// A new colour on the content thread: a drawn Solid keeps its last picture until the next
    /// one is drawn, and never shows its flat colour from edge to edge in between.
    #[test]
    fn a_new_colour_never_flashes_flat_while_the_content_thread_draws() {
        use crate::borrow_colour_src::mark_borrow_colour_source;
        use crate::last_light_src::mark_last_light_source;
        use crate::SourceSet;
        use lumap_core::borrow_colour::{
            read_borrow_colour_state, write_borrow_colour_state, BorrowOrigin,
        };

        const BLUE: [f32; 3] = [0.16, 0.40, 0.88];
        let mut p = Project::default();
        for id in ["borrow", "last-light", "soft", "plain"] {
            p.sources.push(Source {
                id: id.into(),
                kind: SourceKind::Solid {
                    color: [0.95, 0.85, 0.10, 1.0],
                },
            });
        }
        mark_borrow_colour_source(&mut p, "borrow");
        mark_last_light_source(&mut p, "last-light");
        LightSettings::default().write(&mut p, "soft");
        let (mut set, _) = SourceSet::open(&p, std::path::Path::new("."));
        set.enable_content_thread();

        let drawn = ["borrow", "last-light", "soft"];
        let none_is_flat = |set: &SourceSet, when: &str| {
            for id in drawn {
                if let Some(f) = set.frame(id) {
                    assert!(f.width > 16, "{id} is {} wide {when}", f.width);
                }
            }
        };
        // Wait for the initial pictures to arrive, checking every frame along the way.
        let mut ready = false;
        for _ in 0..200 {
            set.poll();
            none_is_flat(&set, "while starting");
            if drawn.iter().all(|id| set.frame(id).is_some()) {
                ready = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(ready, "initial drawn solids never arrived");
        let soft_before = Arc::clone(set.frame("soft").unwrap());

        // As a borrow does it: the colour kept beside the sources, and their own with it.
        let mut state = read_borrow_colour_state(&p);
        state.record_borrow(BLUE, BorrowOrigin::CameraRing);
        write_borrow_colour_state(&mut p, &state);
        for s in &mut p.sources {
            s.kind = SourceKind::Solid {
                color: [BLUE[0], BLUE[1], BLUE[2], 1.0],
            };
        }
        set.sync(&p);
        // What the wall shows until the thread has drawn. A plain one has its colour at once.
        none_is_flat(&set, "at once");
        assert_eq!(set.frame("plain").unwrap().pixel(0, 0), [41, 102, 224, 255]);
        set.poll_now();
        none_is_flat(&set, "once drawn");
        for id in ["borrow", "soft"] {
            let f = set.frame(id).unwrap();
            let px = f.pixel(i64::from(f.width / 2), i64::from(f.height / 2));
            assert!(px[2] > px[0], "{id} has the new colour: {px:?}");
        }
        assert!(!Arc::ptr_eq(&soft_before, set.frame("soft").unwrap()));
    }

    /// Adding a soft light while the content thread is already running never flashes a flat
    /// frame, and dragging Warmth or Soft edge reaches the wall with no other edit.
    #[test]
    fn a_soft_tile_added_with_the_content_thread_running_comes_up_soft_and_sliders_reach_it() {
        use crate::live_input::camera;
        use crate::SourceSet;

        let cameras = camera::backend();
        let mut p = Project::default();
        let (mut set, _) = SourceSet::open_with(&p, std::path::Path::new("."), &cameras);
        set.enable_content_thread();

        p.sources.push(Source {
            id: "soft".into(),
            kind: SourceKind::Solid { color: [1.0; 4] },
        });
        LightSettings {
            warmth_k: 6500.0,
            soft_edge_pct: 10.0,
            ..LightSettings::default()
        }
        .write(&mut p, "soft");
        set.reload_diff(&p, std::path::Path::new("."), &cameras);

        let mut first = None;
        for _ in 0..200 {
            set.poll();
            if let Some(f) = set.frame("soft") {
                assert!(
                    f.width > 16,
                    "first frame was flat ({}x{})",
                    f.width,
                    f.height
                );
                assert_eq!(f.pixel(0, 0), [0, 0, 0, 255], "first frame had hard border");
                first = Some(Arc::clone(f));
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(first.is_some(), "soft tile never produced a frame");
        let first = first.unwrap();
        let first_mid = first.pixel(i64::from(first.width / 2), i64::from(first.height / 2));

        // Drag Warmth from 6500 K to 1800 K with no other edit.
        LightSettings {
            warmth_k: 1800.0,
            soft_edge_pct: 10.0,
            ..LightSettings::default()
        }
        .write(&mut p, "soft");
        set.sync(&p);
        let mut warmed = None;
        for _ in 0..200 {
            set.poll();
            if let Some(f) = set.frame("soft") {
                let mid = f.pixel(i64::from(f.width / 2), i64::from(f.height / 2));
                if mid[2] < first_mid[2] {
                    warmed = Some(Arc::clone(f));
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(warmed.is_some(), "warmth slider did not reach the wall");
        let warmed = warmed.unwrap();

        // Drag Soft edge from 10% to 45% with no other edit.
        LightSettings {
            warmth_k: 1800.0,
            soft_edge_pct: 45.0,
            ..LightSettings::default()
        }
        .write(&mut p, "soft");
        set.sync(&p);
        let probe_y = i64::from(warmed.height / 2);
        let before_near = warmed.pixel(20, probe_y)[0];
        let mut softened = false;
        for _ in 0..200 {
            set.poll();
            if let Some(f) = set.frame("soft") {
                if f.pixel(20, probe_y)[0] < before_near {
                    softened = true;
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(softened, "soft edge slider did not reach the wall");
    }

    /// When one sync brings both a new colour and a first light setting, the project is
    /// configured before anything is drawn or cached so no flat frame is ever stored.
    #[test]
    fn one_sync_bringing_a_new_colour_and_first_soft_settings_never_caches_flat() {
        use crate::SourceSet;

        let mut p = Project::default();
        p.sources.push(Source {
            id: "lamp".into(),
            kind: SourceKind::Solid { color: [1.0; 4] },
        });
        let (mut set, _) = SourceSet::open(&p, std::path::Path::new("."));
        set.poll_now();
        assert_eq!(set.frame("lamp").unwrap().width, 16);

        p.sources[0].kind = SourceKind::Solid {
            color: [0.16, 0.40, 0.88, 1.0],
        };
        LightSettings {
            warmth_k: 3000.0,
            soft_edge_pct: 25.0,
            ..LightSettings::default()
        }
        .write(&mut p, "lamp");
        set.sync(&p);
        let f = set.frame("lamp").unwrap();
        assert!(
            f.width > 16,
            "sync cached a flat {}x{} frame",
            f.width,
            f.height
        );
        assert_eq!(f.pixel(0, 0), [0, 0, 0, 255]);
    }

    #[test]
    fn a_new_shape_keeps_the_borrowed_colour() {
        use crate::borrow_colour_src::mark_borrow_colour_source;
        use lumap_core::borrow_colour::{
            read_borrow_colour_state, write_borrow_colour_state, BorrowOrigin, BorrowedSwatch,
        };

        let mut project = Project::default();
        project.sources.push(Source {
            id: "borrow-1".into(),
            kind: SourceKind::Solid { color: [1.0; 4] },
        });
        mark_borrow_colour_source(&mut project, "borrow-1");
        let mut state = read_borrow_colour_state(&project);
        state.primary = Some(BorrowedSwatch::new(
            [0.1, 0.2, 0.9],
            BorrowOrigin::ManualPick,
        ));
        write_borrow_colour_state(&mut project, &state);
        let picture = |reshape: bool| {
            let mut src = SoftSolidSource::new("borrow-1".into(), [1.0; 4]);
            if !reshape {
                let _ = src.set_shown_aspect(Some(2.0));
            }
            src.configure_project(&project);
            let first = src.frame(0.0).unwrap();
            if reshape {
                assert_eq!(first.width, first.height);
                assert!(src.set_shown_aspect(Some(2.0)));
            }
            let f = src.frame(60.0).unwrap();
            (
                f.width == f.height,
                f.pixel(i64::from(f.width / 2), i64::from(f.height / 2)),
            )
        };
        let (wide_square, expected) = picture(false);
        let (still_square, after) = picture(true);
        assert!(!wide_square && !still_square);
        assert!(expected[2] > expected[0], "{expected:?}");
        assert_eq!(expected, after, "a dragged corner took the colour away");
    }

    #[test]
    fn legacy_warm_amber_show_loads_from_toml_and_keeps_its_look() {
        let toml = r#"
schema_version = 1
name = "Old Warm Amber"

[[sources]]
id = "warm-amber"
kind = "solid"
color = [1.0, 0.78, 0.5, 1.0]

[solid_light.warm-amber]
warmth_k = 2400.0
soft_edge_pct = 15.0
"#;
        let project = Project::from_toml(toml).unwrap();
        assert!(!is_flat(&project, "warm-amber"));
        let settings = LightSettings::read(&project, "warm-amber").unwrap();
        assert_eq!(settings.shape, LightShape::Flat);
        assert_eq!(settings.warmth_k, 2400.0);
        assert_eq!(settings.soft_edge_pct, 15.0);

        let mut src = SoftSolidSource::new("warm-amber".into(), [1.0, 0.78, 0.5, 1.0]);
        src.configure_project(&project);
        let f = src.frame(0.0).unwrap();
        assert_eq!((f.width, f.height), (256, 256));
        assert_eq!(f.pixel(0, 0), [0, 0, 0, 255]);
        let warm = kelvin_to_rgb(2400.0);
        let mid = f.pixel(128, 128);
        assert_eq!(mid[0], (1.0 * warm[0] * 255.0_f32).round() as u8);
        assert_eq!(mid[1], (0.78 * warm[1] * 255.0_f32).round() as u8);
        assert_eq!(mid[2], (0.5 * warm[2] * 255.0_f32).round() as u8);
        assert_eq!(mid[3], 255);
    }
}
