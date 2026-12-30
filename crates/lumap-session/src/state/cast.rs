//! Session state for Phone Cast & Aim-and-Flick media/link casting, sandboxed temporary
//! upload cache, customizable Surface Drop conflict execution and temporary overlays.
//! Taking one off again is in `cast_undo.rs`.

#[path = "cast_undo.rs"]
mod undo;

use super::ambient::{Content, Put};
use super::Editor;
use lumap_control::web::cast::cast_upload_dir;
use lumap_core::ambient::zones::Zone;
use lumap_core::cast_rules::{
    compute_side_by_side_zones, pick_free_neighbor_wall, read_cast_rules_config,
    sanitize_upload_filename, validate_cast_upload, validate_cast_url, write_cast_rules_config,
    CastKind, CastRulesConfig, ConflictPolicy, TargetWidgetFilter, ValidatedUpload,
    MAX_CAST_TEXT_CHARS,
};
use lumap_core::project::{Playback, SourceKind, WidgetConfig, WidgetKind};
use lumap_core::spatial_grab::SpatialSoundEvent;
use lumap_core::widget_controls::WallTransportHud;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// Request to cast a URL, uploaded image/video, text note, or ambient preset onto a surface.
#[derive(Debug, Clone, PartialEq)]
pub struct CastRequest {
    /// Optional HTTP-assigned cast id so `/api/cast/pin` matches the phone's `cast_id`.
    pub cast_id: Option<String>,
    /// Payload category.
    pub kind: CastKind,
    /// Target surface id (picked directly or locked at `touchstart` during Aim & Flick).
    pub surface_id: String,
    /// Validated URL, local cache file path, plain-text body, or ambient preset name.
    pub payload: String,
    /// Optional human title for HUD and Phone Remote cards.
    pub title: Option<String>,
    /// Optional explicit policy chosen from the 3-tap `AskEachTime` thumb sheet.
    pub policy_override: Option<ConflictPolicy>,
    /// Session clock timestamp in seconds.
    pub now_s: f64,
}

/// Outcome returned after executing or staging a [`CastRequest`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CastOutcome {
    /// Placed onto `surface_id` under `applied_policy`.
    Placed {
        /// Unique cast / piece id.
        cast_id: String,
        /// Final surface id that received the item.
        surface_id: String,
        /// Policy executed.
        applied_policy: ConflictPolicy,
        /// Displaced item moved to a neighbor wall (when `RouteToFreeWall`).
        bumped_to_surface: Option<String>,
        /// True when 5 s Undo is available.
        undo_available: bool,
    },
    /// Appended onto `surface_id`'s playback queue (`StackQueue`).
    Queued {
        /// Surface id owning the queue.
        surface_id: String,
        /// New queue depth.
        queue_len: usize,
    },
    /// Target wall is occupied and configured to `AskEachTime`.
    NeedsChoice {
        /// Occupied surface id.
        surface_id: String,
        /// Existing widget/piece labels on that surface.
        existing_labels: Vec<String>,
        /// Fast 3-tap conflict choices to present on the phone.
        options: Vec<ConflictPolicy>,
    },
}

#[derive(Debug, Clone)]
struct TemporaryCastEntry {
    cast_id: String,
    piece_id: String,
    surface_id: String,
    expires_at_s: Option<f64>,
    previous_piece_id: Option<String>,
    /// What taking it off again needs; the newest casts keep it.
    change: Option<undo::CastChange>,
}

#[derive(Debug, Default)]
struct CastSessionStore {
    entries: Vec<TemporaryCastEntry>,
    queues: HashMap<String, Vec<String>>,
    seq: u64,
}

fn cast_store() -> &'static Mutex<HashMap<u64, CastSessionStore>> {
    static STORE: OnceLock<Mutex<HashMap<u64, CastSessionStore>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(in crate::state) fn drop_session(session_id: u64) {
    if let Ok(mut guard) = cast_store().lock() {
        guard.remove(&session_id);
    }
}

fn with_cast<R>(session_id: u64, f: impl FnOnce(&CastSessionStore) -> R) -> R {
    match cast_store().lock() {
        Ok(guard) => match guard.get(&session_id) {
            Some(st) => f(st),
            None => f(&CastSessionStore::default()),
        },
        Err(_) => f(&CastSessionStore::default()),
    }
}

fn with_cast_mut<R>(session_id: u64, f: impl FnOnce(&mut CastSessionStore) -> R) -> R {
    match cast_store().lock() {
        Ok(mut guard) => f(guard.entry(session_id).or_default()),
        Err(_) => f(&mut CastSessionStore::default()),
    }
}

impl Editor {
    /// Reads customizable Phone Cast & Surface Drop rules from `project.extra`.
    #[must_use]
    pub fn cast_rules(&self) -> CastRulesConfig {
        read_cast_rules_config(&self.project)
    }

    /// Updates Phone Cast & Surface Drop rules in `project.extra` and `ambient-room.toml` (zero schema bump).
    pub fn edit_cast_rules(&mut self, _label: &str, f: impl FnOnce(&mut CastRulesConfig)) -> bool {
        let before = self.cast_rules();
        let mut next = before.clone();
        f(&mut next);
        let clean = next.sanitised();
        if clean == before {
            return false;
        }
        write_cast_rules_config(&mut self.project, &clean);
        self.keep_room_ambient();
        self.dirty = true;
        self.remote_dirty = true;
        true
    }

    /// Returns `(item_id, TargetWidgetFilter)` for every visible item currently on `surface_id`.
    #[must_use]
    pub fn cast_surface_occupants(&self, surface_id: &str) -> Vec<(String, TargetWidgetFilter)> {
        let mut out = Vec::new();
        for piece in &self.project.ambient.pieces {
            if piece.visible && piece.surface == surface_id {
                let filter = self
                    .project
                    .source(&piece.source)
                    .map_or(TargetWidgetFilter::AnyWidget, |s| {
                        TargetWidgetFilter::from_source_kind(&s.kind)
                    });
                out.push((piece.id.clone(), filter));
            }
        }
        for slot in &self.project.followers.slots {
            let active = self
                .follower_current_surface(&slot.id)
                .or_else(|| slot.pinned_surface.clone());
            if active.as_deref() == Some(surface_id) {
                out.push((slot.id.clone(), TargetWidgetFilter::Follower));
            }
        }
        if self.project.game.enabled || self.builtin_game_active() {
            out.push(("game".into(), TargetWidgetFilter::Game));
        }
        out
    }

    /// Per-session sandboxed temporary directory for phone-cast uploads.
    #[must_use]
    pub fn cast_cache_dir(&self) -> PathBuf {
        std::env::temp_dir().join(format!("lumap-cast-{}", self.session_id))
    }

    /// Validates magic bytes + size limits and writes an uploaded image/video to the sandboxed cache.
    pub fn save_cast_upload_bytes(
        &mut self,
        kind: CastKind,
        filename: &str,
        bytes: &[u8],
    ) -> Result<(PathBuf, ValidatedUpload), String> {
        let header_len = bytes.len().min(64);
        let validated = validate_cast_upload(kind, filename, bytes.len(), &bytes[..header_len])?;
        let dir = self.cast_cache_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("Could not prepare cast cache: {e}"))?;
        let seq = with_cast_mut(self.session_id, |st| {
            st.seq += 1;
            st.seq
        });
        let safe_name = sanitize_upload_filename(&validated.safe_filename);
        let dest = dir.join(format!("cast-{seq}-{safe_name}"));
        std::fs::write(&dest, bytes).map_err(|e| format!("Could not write cast upload: {e}"))?;
        Ok((dest, validated))
    }

    /// Promotes a temporary cast item (`"Keep in room"`): it no longer expires, and a photo or
    /// film sent from a phone is copied out of the temp folder (see [`Self::keep_cast_file`]).
    pub fn pin_cast_to_room(&mut self, cast_id: &str) -> bool {
        let stands = self.cast_stands(cast_id);
        let piece = with_cast_mut(self.session_id, |st| {
            st.entries
                .iter_mut()
                .find(|e| e.cast_id == cast_id)
                .map(|entry| {
                    entry.expires_at_s = None;
                    entry.piece_id.clone()
                })
        });
        let Some(piece_id) = piece else {
            return false;
        };
        self.keep_cast_file(&piece_id);
        if stands {
            self.note_cast_kept(cast_id);
        }
        self.keep_room_ambient();
        true
    }

    /// The folder kept casts are copied into: `kept-casts` beside the room file, or beside the
    /// show file when there is no room file.
    #[must_use]
    pub fn kept_casts_dir(&self) -> Option<PathBuf> {
        let home = self.room_file.as_deref().or(self.path.as_deref())?;
        Some(home.parent()?.join("kept-casts"))
    }

    /// A kept cast's photo or film still lives in the temp folder, which the system may clean:
    /// copy it into [`Self::kept_casts_dir`] and point the piece's source at the copy. Returns
    /// the copy, or `None` when nothing needed copying or it could not be (said in the status).
    pub fn keep_cast_file(&mut self, piece_id: &str) -> Option<PathBuf> {
        let source_id = self.project.ambient.piece(piece_id)?.source.clone();
        let from = match &self.project.source(&source_id)?.kind {
            SourceKind::Image { path } | SourceKind::Video { path, .. } => PathBuf::from(path),
            _ => return None,
        };
        let temp = [cast_upload_dir(), self.cast_cache_dir()];
        if !temp.iter().any(|d| from.starts_with(d)) {
            return None;
        }
        let Ok(meta) = std::fs::symlink_metadata(&from) else {
            return None;
        };
        if meta.file_type().is_symlink() || !meta.file_type().is_file() {
            return None;
        }
        let Ok(real_from) = std::fs::canonicalize(&from) else {
            return None;
        };
        if !temp
            .iter()
            .any(|d| std::fs::canonicalize(d).is_ok_and(|real_d| real_from.starts_with(real_d)))
        {
            return None;
        }
        let Some(dir) = self.kept_casts_dir() else {
            self.status = "The kept cast stays in the temp folder until the show is saved, \
                           because there is no room or show file to keep it beside."
                .into();
            return None;
        };
        let to = dir.join(real_from.file_name()?);
        if let Err(e) = std::fs::create_dir_all(&dir).and_then(|()| std::fs::copy(&real_from, &to))
        {
            self.status = format!(
                "The kept cast could not be copied beside the room file, so a temp clean-up \
                 may remove it: {e}"
            );
            return None;
        }
        let kept = to.to_string_lossy().into_owned();
        self.edit_ambient_named("Keep cast in room", move |p| {
            if let Some(source) = p.sources.iter_mut().find(|s| s.id == source_id) {
                if let SourceKind::Image { path } | SourceKind::Video { path, .. } =
                    &mut source.kind
                {
                    *path = kept;
                }
            }
        });
        Some(to)
    }

    /// Executes a Phone Cast or Aim-and-Flick request against `self.cast_rules()`.
    pub fn cast_onto_surface(&mut self, req: CastRequest) -> Result<CastOutcome, String> {
        if self.project.surface(&req.surface_id).is_none() {
            return Err(format!("Unknown surface \"{}\".", req.surface_id));
        }
        let upload_dirs = [cast_upload_dir(), self.cast_cache_dir()];
        let validated_payload = validate_cast_payload(req.kind, &req.payload, &upload_dirs)?;
        let occupants = self.cast_surface_occupants(&req.surface_id);
        let filters: Vec<TargetWidgetFilter> = occupants.iter().map(|(_, f)| *f).collect();
        let (resolved_policy, overlay_secs) =
            self.cast_rules()
                .resolve_policy(&req.surface_id, req.kind, &filters);
        let policy = req.policy_override.unwrap_or(resolved_policy);

        if policy == ConflictPolicy::AskEachTime && !occupants.is_empty() {
            return Ok(CastOutcome::NeedsChoice {
                surface_id: req.surface_id,
                existing_labels: occupants.iter().map(|(id, _)| id.clone()).collect(),
                options: vec![
                    ConflictPolicy::AutoReplaceExisting,
                    ConflictPolicy::SideBySideSplit,
                    ConflictPolicy::RouteToFreeWall,
                ],
            });
        }

        if policy == ConflictPolicy::StackQueue {
            let queue_len = with_cast_mut(self.session_id, |st| {
                let q = st.queues.entry(req.surface_id.clone()).or_default();
                q.push(validated_payload.clone());
                q.len()
            });
            self.play_cast_landing_cue(&req.surface_id, &format!("Queued ({queue_len})"));
            return Ok(CastOutcome::Queued {
                surface_id: req.surface_id,
                queue_len,
            });
        }

        let (before, was_on) = (
            self.project.ambient.pieces.clone(),
            self.project.ambient.enabled,
        );
        let (bumped_to, target_zone, prev_piece) =
            self.apply_cast_conflict_policy(policy, &req.surface_id, &occupants);

        if req.kind == CastKind::AmbientPreset {
            if let Some(preset) = super::rules::find_atmosphere(&validated_payload) {
                if !self.apply_ambient_preset_by(preset, true) {
                    return Err(self.status.clone());
                }
                let cast_id = req.cast_id.unwrap_or_else(|| {
                    let (seq, _) = self.fresh_cast_piece(req.kind);
                    format!("here-{seq}")
                });
                return Ok(CastOutcome::Placed {
                    cast_id,
                    surface_id: req.surface_id,
                    applied_policy: policy,
                    bumped_to_surface: bumped_to,
                    undo_available: true,
                });
            }
        }

        let (seq, piece_id) = self.fresh_cast_piece(req.kind);
        // Never the shape of the web door's ids (`cast-7`), so no phone's cast is mistaken for it.
        let cast_id = req.cast_id.unwrap_or_else(|| format!("here-{seq}"));
        let content = build_cast_content(req.kind, &validated_payload, req.title.as_deref());
        let put = Put {
            id: piece_id,
            surface: req.surface_id.clone(),
            content,
            opacity: Some(1.0),
            blend: None,
            hours: None,
            sound: None,
        };
        let placed_id = self.ambient_put_at(put, target_zone)?;
        self.edit_ambient(|p| p.ambient.enabled = true);

        let expires_at_s = (policy == ConflictPolicy::TemporaryOverlay)
            .then(|| req.now_s + f64::from(overlay_secs.max(5)));
        let change = undo::CastChange::made(before, was_on, &self.project, &placed_id);
        with_cast_mut(self.session_id, |st| {
            st.entries.push(TemporaryCastEntry {
                cast_id: cast_id.clone(),
                piece_id: placed_id,
                surface_id: req.surface_id.clone(),
                expires_at_s,
                previous_piece_id: prev_piece,
                change: Some(change),
            });
            undo::keep_newest(st);
        });

        self.play_cast_landing_cue(&req.surface_id, &format!("Cast {}", req.kind.label()));
        Ok(CastOutcome::Placed {
            cast_id,
            surface_id: req.surface_id,
            applied_policy: policy,
            bumped_to_surface: bumped_to,
            undo_available: true,
        })
    }

    /// The next cast's number and its piece's id: one no piece in the room has, since the
    /// numbers start again with lumap and a cast kept in the room keeps its id.
    fn fresh_cast_piece(&mut self, kind: CastKind) -> (u64, String) {
        let named = |seq: u64| format!("cast-{}-{seq}", kind.slug());
        let mut seq = with_cast(self.session_id, |st| st.seq) + 1;
        while self.project.ambient.piece(&named(seq)).is_some() {
            seq += 1;
        }
        with_cast_mut(self.session_id, |st| st.seq = seq);
        (seq, named(seq))
    }

    fn apply_cast_conflict_policy(
        &mut self,
        policy: ConflictPolicy,
        surface_id: &str,
        occupants: &[(String, TargetWidgetFilter)],
    ) -> (Option<String>, Option<Zone>, Option<String>) {
        let (mut bumped_to, mut target_zone, mut prev_piece) = (None, None, None);
        if occupants.is_empty() {
            return (bumped_to, target_zone, prev_piece);
        }
        match policy {
            ConflictPolicy::SideBySideSplit => {
                let first_id = occupants[0].0.clone();
                let ex_zone = self.project.ambient.piece(&first_id).and_then(|p| p.zone);
                let (z_existing, z_cast) = compute_side_by_side_zones(ex_zone, None, surface_id);
                self.edit_ambient_named("Split wall for cast", move |p| {
                    if let Some(ex) = p.ambient.pieces.iter_mut().find(|x| x.id == first_id) {
                        ex.zone = Some(z_existing);
                    }
                });
                target_zone = Some(z_cast);
            }
            ConflictPolicy::RouteToFreeWall => {
                let occupied: Vec<String> = self
                    .project
                    .surfaces
                    .iter()
                    .filter(|s| !self.cast_surface_occupants(&s.id).is_empty())
                    .map(|s| s.id.clone())
                    .collect();
                let rects = self.room_surface_rects();
                if let Some(dest) = pick_free_neighbor_wall(surface_id, &rects, &occupied) {
                    let first_id = occupants[0].0.clone();
                    let dest_c = dest.clone();
                    self.edit_ambient_named("Bump piece to free wall", move |p| {
                        if let Some(ex) = p.ambient.pieces.iter_mut().find(|x| x.id == first_id) {
                            ex.surface = dest_c;
                        }
                    });
                    bumped_to = Some(dest);
                }
            }
            ConflictPolicy::TemporaryOverlay => {
                prev_piece = self
                    .project
                    .ambient
                    .pieces
                    .iter()
                    .find(|p| p.visible && p.surface == surface_id)
                    .map(|p| p.id.clone());
                if let Some(pid) = prev_piece.clone() {
                    self.edit_ambient_named("Pause piece for temporary cast", move |p| {
                        if let Some(ex) = p.ambient.pieces.iter_mut().find(|x| x.id == pid) {
                            ex.visible = false;
                        }
                    });
                }
            }
            ConflictPolicy::AutoReplaceExisting
            | ConflictPolicy::AskEachTime
            | ConflictPolicy::StackQueue => {}
        }
        (bumped_to, target_zone, prev_piece)
    }

    /// Expires finished `TemporaryOverlay` casts and restores their underlying wall piece.
    pub fn tick_cast_overlays(&mut self, now_s: f64) -> usize {
        let expired: Vec<TemporaryCastEntry> = with_cast_mut(self.session_id, |st| {
            let mut due = Vec::new();
            let mut keep = Vec::new();
            for e in st.entries.drain(..) {
                if e.expires_at_s.is_some_and(|exp| now_s >= exp) {
                    due.push(e);
                } else {
                    keep.push(e);
                }
            }
            st.entries = keep;
            due
        });
        for e in &expired {
            let _ = self.ambient_remove(&e.piece_id);
            if let Some(prev_id) = &e.previous_piece_id {
                let pid = prev_id.clone();
                self.edit_ambient_named("Restore piece after cast overlay", move |p| {
                    if let Some(ex) = p.ambient.pieces.iter_mut().find(|x| x.id == pid) {
                        ex.visible = true;
                    }
                });
            }
        }
        expired.len()
    }

    fn play_cast_landing_cue(&mut self, surface_id: &str, label: &str) {
        let _ = self.play_widget_event_sfx(Some(surface_id), None, SpatialSoundEvent::Drop);
        let _ = WallTransportHud::trigger(
            surface_id,
            label,
            None,
            self.night_status().active,
            self.is_focus_active(),
        );
        let held = self.cast_held_words();
        self.status = format!("Cast: {label} -> {surface_id}{held}");
    }

    /// Executes a validated Phone Cast HTTP route action on session state.
    pub(super) fn apply_cast_route_action(
        &mut self,
        action: lumap_control::web::cast::CastRouteAction,
    ) -> Result<bool, String> {
        use lumap_control::web::cast::CastRouteAction;
        match action {
            CastRouteAction::CastItem {
                cast_id,
                kind,
                surface_id,
                payload,
                title,
                policy_override,
                ..
            } => {
                let now_s = self.companion.turn_clock;
                match self.cast_onto_surface(CastRequest {
                    cast_id,
                    kind,
                    surface_id,
                    payload,
                    title,
                    policy_override,
                    now_s,
                })? {
                    CastOutcome::NeedsChoice { .. } => Ok(false),
                    CastOutcome::Placed { .. } | CastOutcome::Queued { .. } => {
                        self.remote_dirty = true;
                        Ok(true)
                    }
                }
            }
            CastRouteAction::PinCast { cast_id } => Ok(self.pin_cast_to_room(&cast_id)),
            CastRouteAction::UndoCast { cast_id } => self.take_back_cast(&cast_id).map(|()| true),
            CastRouteAction::UpdateRules { rules } => {
                Ok(self.edit_cast_rules("Update Phone Cast drop rules", |c| {
                    *c = rules.clone();
                }))
            }
        }
    }
}

/// `raw` when it names a file inside one of `dirs` (the folders phone uploads are written to),
/// or why not. The name is checked as written before anything on the disk is touched, so a path
/// to another computer is never opened; then the file and the folder are resolved (links and
/// `..` followed) and compared again.
fn uploaded_file(raw: &str, dirs: &[PathBuf]) -> Result<String, String> {
    const REFUSED: &str = "Only a photo or film sent from a phone can be cast.";
    let path = Path::new(raw);
    let lexically_inside = !path.components().any(|c| matches!(c, Component::ParentDir))
        && dirs.iter().any(|d| path.starts_with(d));
    if !lexically_inside {
        return Err(REFUSED.into());
    }
    let real = std::fs::canonicalize(path).map_err(|_| REFUSED.to_string())?;
    let inside = dirs
        .iter()
        .any(|d| std::fs::canonicalize(d).is_ok_and(|real_dir| real.starts_with(real_dir)));
    if inside && real.is_file() {
        Ok(raw.to_string())
    } else {
        Err(REFUSED.into())
    }
}

fn validate_cast_payload(
    kind: CastKind,
    raw: &str,
    upload_dirs: &[PathBuf],
) -> Result<String, String> {
    match kind {
        CastKind::Url => validate_cast_url(raw),
        CastKind::TextNote => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Err("Enter a note before casting.".into());
            }
            if trimmed.chars().count() > MAX_CAST_TEXT_CHARS {
                return Err(format!("Note exceeds {MAX_CAST_TEXT_CHARS} characters."));
            }
            Ok(trimmed.to_string())
        }
        CastKind::Image | CastKind::Video => uploaded_file(raw.trim(), upload_dirs),
        CastKind::AmbientPreset => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Err("Cast payload cannot be empty.".into());
            }
            Ok(trimmed.to_string())
        }
    }
}

fn build_cast_content(kind: CastKind, payload: &str, title: Option<&str>) -> Content {
    match kind {
        CastKind::Image => Content::Kind(SourceKind::Image {
            path: payload.to_string(),
        }),
        CastKind::Video => Content::Kind(SourceKind::Video {
            path: payload.to_string(),
            playback: Playback::default(),
        }),
        CastKind::TextNote => {
            let mut w = WidgetConfig::preset(WidgetKind::MessageBoard);
            w.title = title.unwrap_or_default().to_string();
            w.text = payload.to_string();
            Content::Kind(SourceKind::Widget(w))
        }
        CastKind::Url => {
            if let Some(path) = super::cast_qr::qr_picture(payload) {
                return Content::Kind(SourceKind::Image {
                    path: path.to_string_lossy().into_owned(),
                });
            }
            let mut w = WidgetConfig::preset(WidgetKind::MessageBoard);
            w.title = title.unwrap_or_default().to_string();
            w.text = payload.to_string();
            Content::Kind(SourceKind::Widget(w))
        }
        CastKind::AmbientPreset => Content::Look(payload.to_string()),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::cast_rules::CastRuleOverride;
    use lumap_core::project::demo_project;

    #[test]
    fn cast_rules_split_bump_temporary_overlay_and_undo_work_end_to_end() {
        let mut proj = demo_project();
        let mut second = proj.surfaces[0].clone();
        second.id = "wall-right".into();
        proj.surfaces.push(second);
        let mut ed = Editor::new(proj, None);

        let w0 = ed.project.surfaces[0].id.clone();
        ed.ambient_put(Put {
            id: "desk-clock".into(),
            surface: w0.clone(),
            content: Content::Kind(SourceKind::Clock {
                face: lumap_core::project::ClockFace::Digital,
                seconds: true,
                hours24: true,
                color: [1.0; 4],
                glow: 0.0,
                wide: false,
            }),
            opacity: None,
            blend: None,
            hours: None,
            sound: None,
        })
        .unwrap();

        ed.edit_cast_rules("Split clocks", |r| {
            r.rules.push(CastRuleOverride {
                id: "clock-split".into(),
                existing_filter: TargetWidgetFilter::Clock,
                policy: ConflictPolicy::SideBySideSplit,
                ..Default::default()
            });
        });

        let res = ed
            .cast_onto_surface(CastRequest {
                cast_id: None,
                kind: CastKind::Url,
                surface_id: w0.clone(),
                payload: "https://example.com/menu".into(),
                title: Some("Menu".into()),
                policy_override: None,
                now_s: 10.0,
            })
            .unwrap();
        let CastOutcome::Placed {
            cast_id,
            applied_policy,
            ..
        } = res
        else {
            panic!("expected Placed")
        };
        assert_eq!(applied_policy, ConflictPolicy::SideBySideSplit);
        assert!(ed
            .project
            .ambient
            .piece("desk-clock")
            .unwrap()
            .zone
            .is_some());
        assert!(ed.pin_cast_to_room(&cast_id));
        assert_eq!(ed.take_back_cast(&cast_id), Ok(()));
        let clock = ed.project.ambient.piece("desk-clock").unwrap();
        assert!(clock.zone.is_none(), "the clock has its whole wall again");
        assert_eq!(ed.project.ambient.pieces.len(), 1);
    }

    #[test]
    fn a_cast_opens_only_a_file_in_the_upload_folder() {
        use lumap_control::web::cast::CastRouteAction;
        use lumap_control::web::RemoteCommand;
        let mut ed = Editor::new(demo_project(), None);
        let wall = ed.project.surfaces[0].id.clone();
        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];
        let outside_dir =
            std::env::temp_dir().join(format!("lumap-not-uploads-{}", std::process::id()));
        std::fs::create_dir_all(&outside_dir).unwrap();
        let outside = outside_dir.join("private.png");
        std::fs::write(&outside, png).unwrap();
        let inside_dir = cast_upload_dir();
        std::fs::create_dir_all(&inside_dir).unwrap();
        let inside = inside_dir.join(format!("cast-test-{}.png", std::process::id()));
        std::fs::write(&inside, png).unwrap();
        let escape = inside_dir
            .join("..")
            .join(outside_dir.file_name().unwrap())
            .join("private.png");
        let cast = |path: &Path| {
            RemoteCommand::Cast(CastRouteAction::CastItem {
                cast_id: None,
                kind: CastKind::Image,
                surface_id: wall.clone(),
                payload: path.to_string_lossy().into_owned(),
                title: None,
                policy_override: Some(ConflictPolicy::AutoReplaceExisting),
                via_flick: false,
            })
        };
        assert!(ed.run_remote_command(cast(&outside), 1.0).is_err());
        assert!(ed.run_remote_command(cast(&escape), 1.0).is_err());
        assert!(ed
            .run_remote_command(cast(Path::new(r"\\192.168.1.77\share\a.png")), 1.0)
            .is_err());
        assert_eq!(ed.run_remote_command(cast(&inside), 2.0), Ok(true));
        let _ = std::fs::remove_file(&inside);
        let _ = std::fs::remove_dir_all(&outside_dir);
    }

    #[test]
    fn keeping_a_cast_copies_its_file_beside_the_room_file() {
        use lumap_control::web::cast::CastRouteAction;
        use lumap_control::web::RemoteCommand;
        let home = tempfile::tempdir().unwrap();
        let mut ed = Editor::new(demo_project(), None);
        ed.room_file = Some(home.path().join("ambient-room.toml"));
        let wall = ed.project.surfaces[0].id.clone();
        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 7];
        let uploads = cast_upload_dir();
        std::fs::create_dir_all(&uploads).unwrap();
        let sent = uploads.join(format!("cast-keep-{}.png", std::process::id()));
        std::fs::write(&sent, png).unwrap();
        let cast = RemoteCommand::Cast(CastRouteAction::CastItem {
            cast_id: Some("cast-keep".into()),
            kind: CastKind::Image,
            surface_id: wall,
            payload: sent.to_string_lossy().into_owned(),
            title: None,
            policy_override: Some(ConflictPolicy::TemporaryOverlay),
            via_flick: false,
        });
        assert_eq!(ed.run_remote_command(cast, 1.0), Ok(true));
        let pin = RemoteCommand::Cast(CastRouteAction::PinCast {
            cast_id: "cast-keep".into(),
        });
        assert_eq!(ed.run_remote_command(pin, 2.0), Ok(true));

        let kept = home
            .path()
            .join("kept-casts")
            .join(sent.file_name().unwrap());
        assert_eq!(std::fs::read(&kept).unwrap(), png);
        let shows_kept = ed.project.sources.iter().any(
            |s| matches!(&s.kind, SourceKind::Image { path } if Path::new(path) == kept.as_path()),
        );
        assert!(shows_kept, "the piece still shows the temp file");
        // The temp folder can be cleaned now: the room keeps its copy.
        std::fs::remove_file(&sent).unwrap();
        assert!(kept.is_file());
        // The kept piece no longer expires.
        assert_eq!(ed.tick_cast_overlays(1.0e9), 0);
        // Keeping it changed nothing on the wall, so it can still be taken off again.
        assert_eq!(ed.take_back_cast("cast-keep"), Ok(()));
        assert!(ed.project.ambient.pieces.is_empty());
    }
}
