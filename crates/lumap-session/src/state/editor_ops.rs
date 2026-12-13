//! Source lifecycle, OSC polling, live parameter/warp/crop/mask edits, and color-gain measurement.

use super::{Editor, Geometry, GeometryKind, Selection, SetGeometry, SetSourceKind};
use lumap_core::ambient::Phase;
use lumap_core::mask::Mask;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::{Crop, SourceKind};
use lumap_core::undo::SetValue;
use lumap_core::warp::WarpKind;
use std::path::{Path, PathBuf};

impl Editor {
    /// Clears any per-frame scene cache entries after an edit or action.
    pub fn invalidate_frame_scenes(&mut self) {
        if let Some(m) = &mut self.frame_scenes {
            m.clear();
        }
        self.remote_dirty = true;
    }

    /// Folder relative paths resolve against.
    pub fn base_dir(&self) -> PathBuf {
        self.path
            .as_deref()
            .and_then(Path::parent)
            .unwrap_or(Path::new("."))
            .to_path_buf()
    }

    /// Incrementally updates opened sources (after sources were added, removed or edited).
    /// Unchanged sources (including running cameras, videos, generators, and widgets) keep running.
    pub fn reload_sources(&mut self) {
        let errors = self
            .sources
            .reload_diff(&self.project, &self.base_dir(), &self.cameras);
        self.poll_sources(false);
        self.sources_epoch += 1;
        self.invalidate_frame_scenes();
        self.game.bound_sender = None;
        self.sync_game_source();
        self.jukebox.forget();
        if !errors.is_empty() {
            self.status = format!("{} piece(s) of content failed to open", errors.len());
        }
    }

    /// Draws the content for this frame (or all sources when `everything` is set).
    pub fn poll_sources(&mut self, everything: bool) {
        if everything {
            self.sources.poll();
            return;
        }
        let sun = self.today_sun();
        let mut shown: std::collections::HashSet<&str> = self
            .project
            .surfaces
            .iter()
            .filter(|s| s.visible && s.opacity > 0.0)
            .map(|s| s.source.as_str())
            .collect();
        if self.ambient.showing() {
            let pieces = self
                .project
                .ambient_pieces_at_with_sun(self.ambient_time, sun);
            shown.extend(pieces.into_iter().map(|(piece, _)| piece.source.as_str()));
        }
        if self.project.companion.enabled {
            shown.insert(lumap_core::companion::COMPANION_SOURCE_ID);
        }
        if self.project.game.enabled || self.builtin_game_active() {
            shown.insert(lumap_core::game::GAME_SOURCE_ID);
        }
        match &self.selection {
            Selection::Source(id) => {
                shown.insert(id);
            }
            Selection::Surface { id, .. } => {
                if let Some(s) = self.project.surface(id) {
                    shown.insert(&s.source);
                }
            }
            Selection::None | Selection::Output(_) => {}
        }
        // A room view shows its content.
        for s in &self.project.sources {
            if let SourceKind::RoomView { content } = &s.kind {
                if shown.contains(s.id.as_str()) {
                    shown.insert(content);
                }
            }
        }
        self.sources.poll_shown(|id| shown.contains(id));
    }

    /// True while something moves by itself and needs every frame: a fade, a list that runs
    /// itself, music, or the show maker at work.
    pub fn show_busy(&self) -> bool {
        let companion_moving = self.project.companion.enabled
            && ((self.companion.target[0] - self.companion.position[0]).abs() > 1e-3
                || (self.companion.target[1] - self.companion.position[1]).abs() > 1e-3
                || self.companion.speech.is_some()
                || self.companion.camera_person.is_some());
        self.cues.is_fading()
            || self.show_running()
            || self.countdown.is_some()
            || self.maker.busy()
            || companion_moving
            || self.builtin_game_active()
            || matches!(self.ambient.phase(), Phase::FadingIn | Phase::FadingOut)
    }

    /// Starts (or restarts) the OSC server on `port` (`127.0.0.1`); `0` disables.
    pub fn set_osc_port(&mut self, port: u16) {
        let _ = self.set_osc_port_with_bind(port, false);
    }

    /// Applies pending OSC patches directly (no undo: live control is not an edit).
    pub fn poll_osc(&mut self) -> usize {
        let Some(osc) = &self.osc else { return 0 };
        let patches = osc.drain();
        let now = self.sources.time();
        patches
            .into_iter()
            .filter(|p| {
                let cmd = lumap_core::command::Command::SetParam {
                    address: p.address.to_string(),
                    value: p.value.clone(),
                };
                self.dispatch(
                    lumap_core::command::CommandEnvelope::new(lumap_core::command::Actor::Osc, cmd),
                    now,
                )
                .is_ok_and(|o| o.changed)
            })
            .count()
    }

    /// Sets a parameter through the undo history, coalescing drags until [`Editor::commit`].
    pub fn set_param(&mut self, address: &str, value: ParamValue) -> bool {
        if self.show_mode {
            return false;
        }
        let Ok(addr) = ParamAddress::parse(address) else {
            return false;
        };
        let Some(before) = self.project.get_param(&addr) else {
            return false;
        };
        if before == value {
            return true;
        }
        if let Some(fb) = &self.feedback {
            fb.send(&ParamPatch {
                address: addr,
                value: value.clone(),
            });
        }
        self.history.push_named(
            &mut self.project,
            format!("Change {address}"),
            Box::new(SetValue {
                key: address.to_string(),
                before,
                after: value,
            }),
        );
        self.dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    /// Reads a parameter.
    pub fn get_param(&self, address: &str) -> Option<ParamValue> {
        ParamAddress::parse(address)
            .ok()
            .and_then(|a| self.project.get_param(&a))
    }

    /// Replaces a surface's warp through the history.
    pub fn set_warp(&mut self, surface: &str, warp: WarpKind) -> bool {
        if self.show_mode {
            return false;
        }
        let Some(before) = self.project.surface(surface).map(|s| s.warp.clone()) else {
            return false;
        };
        if before == warp {
            return true;
        }
        self.history.push_named(
            &mut self.project,
            format!("Move corners of {surface}"),
            Box::new(SetGeometry {
                surface: surface.into(),
                what: GeometryKind::Warp,
                before: Geometry::Warp(before),
                after: Geometry::Warp(warp),
            }),
        );
        self.dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    /// Replaces a surface's crop through the history (coalesces while dragging).
    pub fn set_crop(&mut self, surface: &str, crop: Crop) -> bool {
        if self.show_mode {
            return false;
        }
        let Some(before) = self.project.surface(surface).map(|s| s.crop) else {
            return false;
        };
        if before == crop {
            return true;
        }
        self.history.push_named(
            &mut self.project,
            format!("Crop {surface}"),
            Box::new(SetGeometry {
                surface: surface.into(),
                what: GeometryKind::Crop,
                before: Geometry::Crop(before),
                after: Geometry::Crop(crop),
            }),
        );
        self.dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    /// Edits a source's kind in place (transport, generator settings, paths) as one undo step
    /// and pushes the change into the live source without reopening files where possible.
    pub fn edit_source(&mut self, id: &str, f: impl FnOnce(&mut SourceKind)) -> bool {
        self.edit_source_live(id, true, f)
    }

    /// Edits a source's kind in place, optionally coalescing continuous drags until `commit` or
    /// [`Editor::commit`]. Ambient-owned sources (`OWN_SOURCE`) can also be restyled while live.
    pub fn edit_source_live(
        &mut self,
        id: &str,
        commit: bool,
        f: impl FnOnce(&mut SourceKind),
    ) -> bool {
        let is_ambient = id.starts_with(lumap_core::project::OWN_SOURCE);
        if self.show_mode && !(is_ambient && self.wall_can_be_borrowed()) {
            return false;
        }
        let Some(before) = self.project.source(id).map(|s| s.kind.clone()) else {
            return false;
        };
        let mut after = before.clone();
        f(&mut after);
        if after == before {
            if commit {
                self.history.commit();
            }
            return true;
        }
        self.history.push_named(
            &mut self.project,
            format!("Edit {id}"),
            Box::new(SetSourceKind {
                id: id.to_string(),
                before: before.clone(),
                after: after.clone(),
            }),
        );
        if commit {
            self.history.commit();
        }
        self.dirty = true;
        self.invalidate_frame_scenes();
        if is_ambient {
            self.ambient_on_since = None;
        }
        let reopen = before.path() != after.path()
            || std::mem::discriminant(&before) != std::mem::discriminant(&after);
        if reopen {
            self.reload_sources();
        } else {
            self.sources.sync(&self.project);
        }
        if self.show_mode {
            self.autosave_now();
            self.keep_ambient_live();
        }
        true
    }

    /// Replaces a surface's masks through the history.
    pub fn set_masks(&mut self, surface: &str, masks: Vec<Mask>) -> bool {
        if self.show_mode {
            return false;
        }
        let Some(before) = self.project.surface(surface).map(|s| s.masks.clone()) else {
            return false;
        };
        if before == masks {
            return true;
        }
        self.history.push_named(
            &mut self.project,
            format!("Edit masks on {surface}"),
            Box::new(SetGeometry {
                surface: surface.into(),
                what: GeometryKind::Masks,
                before: Geometry::Masks(before),
                after: Geometry::Masks(masks),
            }),
        );
        self.dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    /// Ends a drag so the next edit is a new undo step.
    pub fn commit(&mut self) {
        self.history.commit();
    }

    /// A fresh id with `prefix` that nothing in the project uses.
    pub fn fresh_id(&self, prefix: &str) -> String {
        self.project.fresh_id(prefix)
    }

    /// White-balance gains from bright unclipped scan pixels.
    pub fn measure_output_color_gain(&mut self, id: &str) -> Result<[f64; 3], String> {
        let scan = self
            .scans
            .get(id)
            .ok_or_else(|| format!("Scan projector {id} first to measure a white photo."))?;
        let gain = measure_white_balance_gain(&scan.photo).ok_or_else(|| {
            format!("Projector {id}'s scan photo has no bright unclipped pixels to measure.")
        })?;
        self.edit(move |p| {
            if let Some(out) = p.output_mut(id) {
                out.color.gain = gain;
            }
        });
        self.history.name_top(format!("Measure colour of {id}"));
        self.status = format!(
            "Measured white balance for {id}: R {:.2} · G {:.2} · B {:.2}",
            gain[0], gain[1], gain[2]
        );
        Ok(gain)
    }
}

/// Computes normalised `[R, G, B]` gains (`0.2..=1.0`) from bright unclipped white-lit pixels.
#[must_use]
pub fn measure_white_balance_gain(photo: &lumap_vision::Rgba) -> Option<[f64; 3]> {
    let pixels: Vec<[u8; 4]> = photo
        .data
        .chunks_exact(4)
        .filter_map(|c| {
            let max_c = c[0].max(c[1]).max(c[2]);
            (c[3] >= 128 && (48..252).contains(&max_c)).then_some([c[0], c[1], c[2], max_c])
        })
        .collect();
    if pixels.is_empty() {
        return None;
    }
    let peak = pixels.iter().map(|p| p[3]).max().unwrap_or(0);
    let floor = (u16::from(peak) / 3).max(48) as u8;
    let (mut sr, mut sg, mut sb, mut n) = (0.0_f64, 0.0_f64, 0.0_f64, 0u64);
    for p in pixels.iter().filter(|p| p[3] >= floor) {
        sr += f64::from(p[0]);
        sg += f64::from(p[1]);
        sb += f64::from(p[2]);
        n += 1;
    }
    if n == 0 {
        return None;
    }
    let (mr, mg, mb) = (sr / n as f64, sg / n as f64, sb / n as f64);
    let min_c = mr.min(mg).min(mb);
    if min_c <= 1.0 {
        return None;
    }
    let round2 = |v: f64| ((v.clamp(0.2, 1.0)) * 100.0).round() / 100.0;
    Some([round2(min_c / mr), round2(min_c / mg), round2(min_c / mb)])
}
