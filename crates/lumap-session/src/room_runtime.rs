//! Live runtime attaching room and paint sources to the editor, keeping each source's inputs
//! current, tracking shadow backdrops, and caching camera-to-canvas maps for light painting.

use super::{
    bring_to_life, glass_ball, keep_shadow, listening, signals, snow_dome, source_size,
    watches_shadows, Inputs, LiveSignals, RoomSource, ScanData, VisionShared,
};
use crate::vision::{PaintFloor, OFF_CANVAS};
use crate::Editor;
use lumap_core::game::ControllerLocation;
use lumap_core::project::{CameraRole, PaintInput, RoomEffect, SourceKind};
use lumap_sources::Frame;
use lumap_vision::room_fx::Lamp;
use lumap_vision::Gray;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long a backdrop stands after the app last gave one. While a camera watches for
/// shadows one comes several times a second; when it stops, the backlight goes with it.
pub(super) const BACKDROP_KEEPS: Duration = Duration::from_secs(1);

/// Whether `effect` lays a backlight under what it draws, so that a wall the rest of the show
/// leaves dark has light for a shadow to stand in.
fn backlit(effect: RoomEffect) -> bool {
    matches!(effect, RoomEffect::ShadowFill | RoomEffect::ShadowMonsters)
}

/// The live room and paint sources the app has attached, by source id.
#[derive(Default)]
pub struct Runtime {
    pub(super) attached: HashMap<String, (SourceKind, Arc<Mutex<Inputs>>)>,
    epoch: Option<u64>,
    sim_pointer: Option<(String, [f32; 2], bool)>,
    /// What the desk's own camera reports, while somebody draws with their hands there.
    desk: Option<Arc<VisionShared>>,
    /// What each projector shows behind its shadow effects, and when the app said so.
    backdrops: HashMap<String, (Instant, Arc<Gray>)>,
    /// When the runtime first synced: the clock its ear and trigger follow.
    pub(super) born: Option<Instant>,
    /// Follows the room's sound for the effects.
    pub(super) ear: signals::Ear,
    /// Follows each lamp's triggers for the effects, by the controller's id.
    pub(super) triggers: HashMap<String, signals::Trigger>,
    /// Follows how each lamp is shaken, the same way.
    pub(super) shakes: HashMap<String, listening::Shaken>,
    /// The lamps located when the room was last listened to, with where each stands.
    pub(super) lamps: Vec<(Lamp, ControllerLocation)>,
    /// Each paint source's newest frame, by source id, shared with the thread that draws it.
    paint_frames: HashMap<String, Arc<Mutex<Option<Arc<Frame>>>>>,
    /// Which canvas pixel each camera pixel sees, by projector: for the scan (by address) and
    /// canvas size it was worked out for.
    canvas_maps: HashMap<String, CanvasMap>,
    /// Live Dome over Your Mug instances.
    domes: snow_dome::SnowDomes,
    /// Live Glass Ball instances.
    glass_balls: glass_ball::GlassBalls,
    /// Shared single-mind runtime for creatures spanning one or more projectors.
    pub creatures: super::creatures::CreatureMinds,
    /// Live *Bring it to life* picture treatments (half-resolution background threads).
    treatments: bring_to_life::Treatments,
    /// When true, hands `calm = true` to every live room effect source on sync.
    calm: bool,
}

/// A camera-to-canvas map (see [`canvas_map`]) with the scan's address and the canvas size it
/// was made for.
type CanvasMap = (usize, (u32, u32), Arc<Vec<u32>>);

/// For each pixel of `scan`'s camera, row by row, the pixel of a paint canvas `size` big that
/// it sees (the canvas covers the projector's whole frame, as the pen draws on it), or
/// [`OFF_CANVAS`] where the scan read nothing.
#[must_use]
pub fn canvas_map(scan: &ScanData, size: (u32, u32)) -> Vec<u32> {
    let corr = &scan.corr;
    let (w, h) = size;
    let sx = f64::from(w) / f64::from(corr.proj_w.max(1));
    let sy = f64::from(h) / f64::from(corr.proj_h.max(1));
    (0..corr.cam_h)
        .flat_map(|y| (0..corr.cam_w).map(move |x| (x, y)))
        .map(|(x, y)| {
            let Some(p) = corr.get(x, y) else {
                return OFF_CANVAS;
            };
            let (u, v) = ((p.x * sx).floor(), (p.y * sy).floor());
            if u < 0.0 || v < 0.0 || u >= f64::from(w) || v >= f64::from(h) {
                OFF_CANVAS
            } else {
                v as u32 * w + u as u32
            }
        })
        .collect()
}

impl Runtime {
    /// Tells the shadow effects on `projector` what it shows behind them: the luma of that
    /// picture at any size, as [`super::expectation`] works it out. They lay their backlight over
    /// its dark parts and draw nothing darker than it. A backdrop is forgotten a second
    /// after it was given.
    pub fn set_backdrop(&mut self, projector: &str, backdrop: Arc<Gray>, now: Instant) {
        self.backdrops
            .insert(projector.to_string(), (now, backdrop));
    }

    /// The attached sources whose picture follows the shadows on `projector`, in id order,
    /// each with whether it lays a backlight: what [`super::expectation`] leaves out of the
    /// picture the camera is told to expect.
    pub fn shadow_watchers(&self, projector: &str) -> Vec<(String, bool)> {
        let mut out: Vec<(String, bool)> = self
            .attached
            .iter()
            .filter_map(|(id, (kind, _))| match kind {
                SourceKind::Room {
                    projector: p,
                    effect,
                    ..
                } if p == projector && watches_shadows(kind) && !keep_shadow::steady(*effect) => {
                    Some((id.clone(), backlit(*effect)))
                }
                _ => None,
            })
            .collect();
        out.sort();
        out
    }

    /// Sets an offline virtual shadow/light pointer from the Simulated Wall Mini-Window
    /// (`(projector_id, normalized_uv, is_light_spot)`).
    pub fn set_sim_pointer(&mut self, pointer: Option<(String, [f32; 2], bool)>) {
        self.sim_pointer = pointer;
    }

    /// Hands that draw come from this worker, when a desk has a camera of its own.
    pub fn set_desk(&mut self, desk: Option<Arc<VisionShared>>) {
        self.desk = desk;
    }

    /// Sets whether live room effects run in calm mode (`Inputs::calm`).
    pub fn set_calm(&mut self, calm: bool) {
        self.calm = calm;
    }

    /// Attaches a live source for every room and paint source of the show (again after the
    /// sources were reopened), and keeps each one's inputs current.
    pub fn sync(&mut self, editor: &mut Editor, vision: Option<&Arc<VisionShared>>) {
        if self.epoch != Some(editor.sources_epoch) {
            // The show's sources were gone through again. A room or paint source that came
            // through untouched is still drawing (its thread holds its inputs) and carries
            // on with its paint, its snow and its place in time; one that was opened again
            // has stopped, and is attached anew below.
            self.attached
                .retain(|_, (_, shared)| Arc::strong_count(shared) > 1);
            self.epoch = Some(editor.sources_epoch);
        }
        let now = Instant::now();
        self.backdrops
            .retain(|_, (at, _)| now.saturating_duration_since(*at) < BACKDROP_KEEPS);
        let heard = self.listen(editor, now);
        // Room views and the room's edges draw from the scans too.
        let mut views = std::mem::take(&mut editor.room_views);
        views.sync(editor);
        editor.room_views = views;
        self.domes.sync(editor, vision, &heard, now);
        self.glass_balls.sync(editor, vision, &heard, now);
        self.creatures.sync(editor, &self.lamps, &heard, now);
        self.treatments.sync(editor, vision, &heard, self.calm);
        let wanted: Vec<(String, SourceKind)> = editor
            .project
            .sources
            .iter()
            .filter(|s| matches!(s.kind, SourceKind::Room { .. } | SourceKind::Paint { .. }))
            .map(|s| (s.id.clone(), s.kind.clone()))
            .collect();
        self.attached
            .retain(|id, _| wanted.iter().any(|(w, _)| w == id));
        for (id, kind) in wanted {
            let projector = match &kind {
                SourceKind::Room { projector, .. } | SourceKind::Paint { projector, .. } => {
                    projector.clone()
                }
                _ => continue,
            };
            let scan = editor.scans.get(&projector);
            let by_hand = matches!(
                &kind,
                SourceKind::Paint {
                    input: PaintInput::Hand,
                    ..
                }
            );
            let desk = editor.project.camera.camera_for(CameraRole::Drawing);
            let own_camera =
                by_hand && desk.is_some_and(|d| scan.as_ref().is_none_or(|s| s.stats.camera != d));
            let watched = match &self.desk {
                _ if by_hand && editor.hands.trying => None,
                Some(desk) if by_hand => Some(Arc::clone(desk)),
                _ => vision.cloned(),
            };
            let sim_pointer = self
                .sim_pointer
                .as_ref()
                .filter(|(p, _, _)| *p == projector)
                .map(|(_, uv, spot)| (*uv, *spot));
            let backdrop = match &kind {
                SourceKind::Room { effect, .. } if backlit(*effect) => {
                    self.backdrops.get(&projector).map(|(_, b)| Arc::clone(b))
                }
                _ => None,
            };
            let signals = LiveSignals {
                lamps: crate::room_river::hands(&self.lamps_on(&projector), editor, &kind),
                sim_pointer,
                ..heard
            };
            let inputs = Inputs {
                scan,
                vision: watched,
                own_camera,
                sim_pointer,
                backdrop,
                signals,
                pad_spots: editor.pad_paint_spots(&projector),
                paint_back: 0,
                moment: editor.moments.asked_at(&id),
                calm: self.calm,
            };
            let same_kind = self
                .attached
                .get(&id)
                .is_some_and(|(k, _)| std::mem::discriminant(k) == std::mem::discriminant(&kind));
            if same_kind {
                if let Some((k, shared)) = self.attached.get_mut(&id) {
                    *shared.lock().unwrap_or_else(PoisonError::into_inner) = inputs;
                    k.clone_from(&kind);
                }
                continue;
            }
            let shared = Arc::new(Mutex::new(inputs));
            let source = RoomSource::start(&id, kind.clone(), Arc::clone(&shared));
            if matches!(kind, SourceKind::Paint { .. }) {
                self.paint_frames
                    .insert(id.clone(), Arc::clone(&source.latest));
            }
            editor.sources.insert(id.clone(), Box::new(source));
            self.attached.insert(id, (kind, shared));
        }
        self.paint_frames
            .retain(|id, _| self.attached.contains_key(id));
    }

    /// The canvases painted with a light on `projector`, in id order, each as the spot tracker
    /// reads it (see [`PaintFloor`]): its newest frame, current to the camera's frame, and
    /// which canvas pixel each camera pixel sees through the scan. A paint source with no
    /// scan yet has none.
    pub fn paint_floors(&mut self, projector: &str) -> Vec<(String, PaintFloor)> {
        let mut ids: Vec<&String> = self
            .attached
            .iter()
            .filter(|(_, (k, _))| {
                matches!(k, SourceKind::Paint {
                    projector: p,
                    input: PaintInput::Light,
                    ..
                } if p == projector)
            })
            .map(|(id, _)| id)
            .collect();
        ids.sort();
        let mut out = Vec::new();
        for id in ids {
            let Some(frame) = self.paint_frames.get(id) else {
                continue;
            };
            let scan = self.attached[id]
                .1
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .scan
                .clone();
            let Some(scan) = scan else {
                continue;
            };
            let size = source_size(Some(&scan));
            let key = Arc::as_ptr(&scan) as usize;
            let map = match self.canvas_maps.get(projector) {
                Some((k, s, map)) if *k == key && *s == size => Arc::clone(map),
                _ => {
                    let map = Arc::new(canvas_map(&scan, size));
                    self.canvas_maps
                        .insert(projector.to_string(), (key, size, Arc::clone(&map)));
                    map
                }
            };
            out.push((
                id.clone(),
                PaintFloor {
                    frame: Arc::clone(frame),
                    canvas_px: map,
                    canvas: size,
                },
            ));
        }
        out
    }

    /// True when some attached source watches the camera (paint, or a shadow effect).
    pub fn needs_camera(&self) -> (bool, bool, bool) {
        let mut spot = false;
        let mut hands = false;
        let mut shadows = false;
        for (k, _) in self.attached.values() {
            spot |= keep_shadow::torch_projector(k).is_some();
            hands |= matches!(
                k,
                SourceKind::Paint {
                    input: PaintInput::Hand,
                    ..
                }
            );
            shadows |= watches_shadows(k);
        }
        (spot, hands, shadows)
    }

    /// Projectors somebody paints on with a light: the ones whose picture the spot tracker is
    /// told about (see [`super::brightest`]), so that it never follows the paint.
    pub fn spot_projectors(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .attached
            .values()
            .filter_map(|(k, _)| keep_shadow::torch_projector(k).cloned())
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// Projectors whose room effects need shadows.
    pub fn shadow_projectors(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .attached
            .values()
            .filter_map(|(k, _)| match k {
                SourceKind::Room { projector, .. } if watches_shadows(k) => Some(projector.clone()),
                _ => None,
            })
            .collect();
        out.sort();
        out.dedup();
        out
    }
}
