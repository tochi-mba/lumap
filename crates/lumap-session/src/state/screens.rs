//! Session state for picking, starting, taking off, and guarding live windows and displays
//! (`SourceKind::Screen`).
//!
//! Opening a show never starts a capture: a screen source stays black in `ScreenStatus::Waiting`
//! until the person picks a window/display or clicks **Show it**.

use super::{Editor, Snapshot};
use crate::displays::{placed_on_index, DisplayBook, MonitorInfo};
use lumap_core::project::{Fit, Project, ScreenShare, ScreenShows, Source, SourceKind};
use lumap_sources::live_input::screens::{
    CaptureRequest, DisplayEntry, ScreenCatalog, ScreenRuntime, ScreenRuntimeInfo, ScreenTarget,
    WindowEntry, ERR_ONLY_ON_WINDOWS, ERR_PROJECTOR_DISPLAY, ERR_PROJECTOR_MOVED, ERR_WIN10_2004,
    HINT_MINIMISED_NO_SIZE,
};
use lumap_sources::Frame;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Live picker thumbnail cadence: at most 2 captures per second for visible items.
pub const PICKER_PREVIEW_INTERVAL: Duration = Duration::from_millis(500);

type ValidatedScreenPick = (ScreenShows, String, (u32, u32), Option<String>, bool);

#[derive(Default)]
struct PreviewSlot {
    frame: Option<Arc<Frame>>,
    updated_at: Option<Instant>,
    in_flight: Option<Receiver<Option<Arc<Frame>>>>,
}

/// Interactive state for the **Screen or window** picker sheet.
#[derive(Default)]
pub struct ScreenPickerState {
    /// True while the picker window is open.
    pub open: bool,
    /// Target surface ids to assign when pressing `Put on <Surface>`.
    pub target_surfaces: Vec<String>,
    /// Existing screen source id being retargeted (**Choose again** / **Show it**), if any.
    pub retarget_source: Option<String>,
    /// Optional plain executable name filter (e.g. `"vlc.exe"`) when opened from **Show it**.
    pub filter_app: Option<String>,
    /// Currently highlighted window or display target in the picker.
    pub selected: Option<ScreenTarget>,
    /// Editable name for the screen (`ScreenShare::called`), defaulted to plain program name.
    pub custom_name: String,
    /// True once the person edited `custom_name` by hand.
    pub name_edited: bool,
    /// Surface id shown in the canvas highlight while hovering/previewing the target.
    pub hover_surface: Option<String>,
    /// Last inline error message inside the picker.
    pub error: Option<String>,
    /// The web address being pasted for **Put web page on**. Never in the debug text.
    pub web_address: String,
    /// Latest window/display catalog snapshot while the picker is open.
    pub catalog: ScreenCatalog,
    previews: HashMap<ScreenTarget, PreviewSlot>,
}

impl std::fmt::Debug for ScreenPickerState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScreenPickerState")
            .field("open", &self.open)
            .field("target_surfaces", &self.target_surfaces)
            .field("retarget_source", &self.retarget_source)
            .field("filter_app", &self.filter_app)
            .field("selected", &self.selected)
            .field("custom_name", &self.custom_name)
            .finish_non_exhaustive()
    }
}

impl ScreenPickerState {
    /// Opens the picker, optionally retargeting an existing source or filtering by app name.
    pub fn open_for(
        &mut self,
        runtime: &ScreenRuntime,
        target_surfaces: Vec<String>,
        filter_app: Option<String>,
        retarget_source: Option<String>,
    ) {
        self.open = true;
        self.target_surfaces = target_surfaces;
        self.retarget_source = retarget_source;
        self.filter_app = filter_app;
        self.selected = None;
        self.custom_name.clear();
        self.name_edited = false;
        self.error = None;
        runtime.set_picker_open(true);
        self.catalog = runtime.catalog();
    }

    /// Closes the picker and stops live thumbnail polling immediately. The windows go on being
    /// listed when something else is `listing` them.
    pub fn close(&mut self, runtime: &ScreenRuntime, listing: bool) {
        self.open = false;
        self.previews.clear();
        self.error = None;
        self.hover_surface = None;
        runtime.set_picker_open(listing);
    }

    /// Refreshes the catalog and throttled (2/s) preview thumbnails for `visible_targets` only.
    pub fn refresh(
        &mut self,
        runtime: &ScreenRuntime,
        visible_targets: &[ScreenTarget],
        now: Instant,
    ) {
        if !self.open {
            return;
        }
        self.catalog = runtime.catalog();
        self.previews.retain(|k, _| visible_targets.contains(k));
        for slot in self.previews.values_mut() {
            if let Some(rx) = &slot.in_flight {
                match rx.try_recv() {
                    Ok(frame) => {
                        if frame.is_some() {
                            slot.frame = frame;
                        }
                        slot.updated_at = Some(now);
                        slot.in_flight = None;
                    }
                    Err(TryRecvError::Empty) => {}
                    Err(TryRecvError::Disconnected) => {
                        slot.updated_at = Some(now);
                        slot.in_flight = None;
                    }
                }
            }
        }
        if !runtime.supported() {
            return;
        }
        for target in visible_targets {
            if let ScreenTarget::Window { hwnd, .. } = target {
                if self.catalog.window(*hwnd).is_some_and(|w| w.minimised) {
                    continue;
                }
            }
            let slot = self.previews.entry(target.clone()).or_default();
            let due = slot
                .updated_at
                .is_none_or(|at| now.saturating_duration_since(at) >= PICKER_PREVIEW_INTERVAL);
            if due && slot.in_flight.is_none() {
                let (tx, rx) = channel();
                let backend = Arc::clone(runtime.backend());
                let req = CaptureRequest {
                    target: target.clone(),
                    width: 320,
                    height: 180,
                    fps: 2,
                    cursor: false,
                };
                if std::thread::Builder::new()
                    .name("lumap-screen-thumb".into())
                    .spawn(move || {
                        let res = backend.thumbnail(&req).ok().flatten();
                        let _ = tx.send(res);
                    })
                    .is_ok()
                {
                    slot.in_flight = Some(rx);
                }
            }
        }
    }

    /// Returns the latest preview frame for `target`, if captured while open.
    #[must_use]
    pub fn preview(&self, target: &ScreenTarget) -> Option<&Arc<Frame>> {
        self.previews.get(target).and_then(|s| s.frame.as_ref())
    }

    /// Selects a window or display and populates the default plain name if unedited.
    pub fn select_window(&mut self, w: &WindowEntry, existing_sources: &[Source]) {
        self.selected = Some(ScreenTarget::Window {
            hwnd: w.hwnd,
            pid: w.pid,
        });
        self.error = None;
        if !self.name_edited {
            self.custom_name = default_screen_name(existing_sources, &w.app, None);
        }
    }

    /// Selects a whole display and populates the default plain name if unedited.
    pub fn select_display(&mut self, d: &DisplayEntry, existing_sources: &[Source]) {
        self.selected = Some(ScreenTarget::Display {
            hmonitor: d.hmonitor,
            id: d.id.clone(),
        });
        self.error = None;
        if !self.name_edited {
            self.custom_name = default_screen_name(existing_sources, "", Some(&d.label));
        }
    }
}

/// Per-session screen-share coordinator owned by [`Editor`].
#[derive(Debug, Default)]
pub struct ScreensState {
    /// Picker sheet state and throttled preview thumbnails.
    pub picker: ScreenPickerState,
    /// Previous `surface.source` and its fit per surface id, so **Take off** restores what was
    /// there before.
    pub previous_sources: HashMap<String, (String, Fit)>,
    /// Last Eco-mode flag applied to active captures (`15` fps in Eco, `30` normally).
    pub last_eco: Option<bool>,
    /// Latest OS monitor list recorded by [`Editor::tick_screens`].
    pub monitors: Vec<MonitorInfo>,
    /// Latest OS monitor hosting the editor window, recorded by [`Editor::tick_screens`].
    pub editor_monitor: Option<String>,
    /// Which monitor each display is, and what lumap is not sure of.
    pub displays: DisplayBook,
    /// The windows that were on the wall when the show was saved, offered again.
    pub back: super::screens_back::WindowsBack,
}

/// Generates a unique plain-English screen name (e.g. `"VLC"`, `"VLC 2"`), never using a title
/// or folder path.
#[must_use]
pub fn default_screen_name(sources: &[Source], app: &str, display_label: Option<&str>) -> String {
    let base = if !app.trim().is_empty() {
        ScreenShare::default_called_from_app(app)
    } else if let Some(lbl) = display_label {
        lbl.split(" (").next().unwrap_or(lbl).trim().to_string()
    } else {
        "Screen".to_string()
    };
    let in_use = |candidate: &str| {
        sources.iter().any(|s| {
            matches!(&s.kind, SourceKind::Screen(sc) if sc.called.eq_ignore_ascii_case(candidate))
        })
    };
    if !in_use(&base) {
        return base;
    }
    for n in 2..=99 {
        let candidate = format!("{base} {n}");
        if !in_use(&candidate) {
            return candidate;
        }
    }
    base
}

/// Computes the suggested capture size from the target surfaces' own pixel dimensions, clamped
/// to at most `natural` so extra pixels are never captured.
#[must_use]
pub fn suggested_capture_size(
    project: &Project,
    surfaces: &[String],
    natural: (u32, u32),
) -> (u32, u32) {
    let (nw, nh) = (natural.0.max(2), natural.1.max(2));
    let mut best_w = 0u32;
    let mut best_h = 0u32;
    for sid in surfaces {
        let Some(surface) = project.surface(sid) else {
            continue;
        };
        let Some(out) = project.output(&surface.output) else {
            continue;
        };
        let (min_x, max_x, min_y, max_y) = surface_bounds(surface);
        let sw = ((max_x - min_x) * f64::from(out.width)).round().max(2.0) as u32;
        let sh = ((max_y - min_y) * f64::from(out.height)).round().max(2.0) as u32;
        best_w = best_w.max(sw);
        best_h = best_h.max(sh);
    }
    if best_w == 0 || best_h == 0 {
        return (nw, nh);
    }
    (best_w.min(nw), best_h.min(nh))
}

fn norm_display(s: &str) -> &str {
    s.trim_start_matches('\\')
}

fn surface_bounds(surface: &lumap_core::project::Surface) -> (f64, f64, f64, f64) {
    let pts = surface.warp.points();
    if pts.is_empty() {
        return (0.0, 1.0, 0.0, 1.0);
    }
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for p in pts {
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }
    (
        min_x.clamp(0.0, 1.0),
        max_x.clamp(0.0, 1.0),
        min_y.clamp(0.0, 1.0),
        max_y.clamp(0.0, 1.0),
    )
}

/// True when `display_id` hosts any placed (or open) projector output window.
#[must_use]
pub fn is_projector_display(
    display_id: &str,
    project: &Project,
    open_outputs: &[String],
    monitors: &[MonitorInfo],
) -> bool {
    let target = norm_display(display_id);
    if target.is_empty() {
        return false;
    }
    project.outputs.iter().any(|out| {
        let relevant = out.enabled || open_outputs.contains(&out.id);
        if !relevant {
            return false;
        }
        if let Some(p) = &out.placement {
            if !p.monitor.is_empty() && norm_display(&p.monitor).eq_ignore_ascii_case(target) {
                return true;
            }
        }
        placed_on_index(out, monitors)
            .is_some_and(|(_, m)| norm_display(&m.name).eq_ignore_ascii_case(target))
    })
}

/// Legibility classification from surface pixel dimensions (`Good for text`, `Large text only`,
/// or `Films and pictures only`).
#[must_use]
pub const fn text_suitability(width: u32, height: u32) -> &'static str {
    if width >= 1200 && height >= 680 {
        "Good for text"
    } else if width >= 640 && height >= 360 {
        "Large text only"
    } else {
        "Films and pictures only"
    }
}

impl Editor {
    /// Opens the **Screen or window** picker targeting `target_surfaces`.
    pub fn open_screen_picker(
        &mut self,
        target_surfaces: Vec<String>,
        filter_app: Option<String>,
        retarget_source: Option<String>,
    ) {
        let rt = Arc::clone(self.sources.screens());
        self.screens
            .picker
            .open_for(&rt, target_surfaces, filter_app, retarget_source);
    }

    /// Closes the **Screen or window** picker and stops preview thumbnail capture.
    pub fn close_screen_picker(&mut self) {
        let rt = Arc::clone(self.sources.screens());
        let listing = self.screens.back.is_listing();
        self.screens.picker.close(&rt, listing);
    }

    /// Live status and metadata for screen source `source_id`.
    #[must_use]
    pub fn screen_info(&self, source_id: &str) -> ScreenRuntimeInfo {
        self.sources.screens().info(source_id)
    }

    /// Maintains screen captures each frame: cleans up orphaned captures, stops any display
    /// capture if a projector window moved onto that display, applies Eco-mode 15 fps cap, and
    /// returns `true` when the editor's own display is currently being captured.
    pub fn tick_screens(&mut self, monitors: &[MonitorInfo], editor_monitor: Option<&str>) -> bool {
        self.screens.monitors = monitors.to_vec();
        self.screens.editor_monitor = editor_monitor.map(str::to_string);
        let screens = Arc::clone(self.sources.screens());
        screens.set_editor_monitor(editor_monitor.map(str::to_string));

        let screen_ids: Vec<(String, u32, bool)> = self
            .project
            .sources
            .iter()
            .filter_map(|s| match &s.kind {
                SourceKind::Screen(sc) => Some((s.id.clone(), sc.fps, sc.pointer)),
                _ => None,
            })
            .collect();

        for (id, fps, pointer) in screen_ids {
            let referenced = self.project.surfaces.iter().any(|sf| sf.source == id);
            if !referenced {
                screens.detach(&id);
                continue;
            }
            let effective_fps = if self.power.eco_active {
                ScreenShare::ECO_FPS
            } else {
                fps.max(1)
            };
            let info = screens.info(&id);
            if info.target.is_some()
                && (info.fps != effective_fps
                    || self.screens.last_eco != Some(self.power.eco_active))
            {
                let surfaces: Vec<String> = self
                    .project
                    .surfaces
                    .iter()
                    .filter(|sf| sf.source == id)
                    .map(|sf| sf.id.clone())
                    .collect();
                let natural = info.size.unwrap_or((1280, 720));
                let suggested = suggested_capture_size(&self.project, &surfaces, natural);
                screens.update_attachment(&id, suggested, effective_fps, pointer);
            }
        }
        self.screens.last_eco = Some(self.power.eco_active);

        let open_outs = self.open_outputs.clone();
        for out_id in &open_outs {
            if let Some(out) = self.project.output(out_id) {
                let mon_name = placed_on_index(out, monitors)
                    .map(|(_, m)| m.name.as_str())
                    .or_else(|| out.placement.as_ref().map(|p| p.monitor.as_str()))
                    .unwrap_or("");
                if !mon_name.is_empty() && screens.is_capturing_display(mon_name) {
                    let ended = screens.detach_for_moved_projector(mon_name);
                    if !ended.is_empty() {
                        self.problem(ERR_PROJECTOR_MOVED);
                    }
                }
            }
        }

        self.tick_windows_back(Instant::now());
        screens.editor_display_captured()
    }

    /// Validates a picked window or display against platform, projector, and Windows-build rules.
    fn validate_screen_pick(
        &self,
        target: &ScreenTarget,
        monitors: &[MonitorInfo],
        editor_monitor: Option<&str>,
    ) -> Result<ValidatedScreenPick, String> {
        let screens = self.sources.screens();
        if !screens.supported() {
            return Err(ERR_ONLY_ON_WINDOWS.to_string());
        }
        screens.check_capture_support()?;
        let cat = screens.catalog();
        if let Some(err) = cat.error.as_ref() {
            return Err(err.clone());
        }
        match target {
            ScreenTarget::Window { hwnd, pid } => {
                let w = cat
                    .window(*hwnd)
                    .ok_or_else(|| "That window closed before it could be shown.".to_string())?;
                if w.pid != *pid {
                    return Err("That window closed and another took its place.".to_string());
                }
                if w.minimised || w.rect.width == 0 || w.rect.height == 0 {
                    return Err(HINT_MINIMISED_NO_SIZE.to_string());
                }
                Ok((
                    ScreenShows::Window,
                    ScreenShare::sanitize_app(&w.app),
                    (w.rect.width, w.rect.height),
                    Some(w.display.clone()),
                    w.admin,
                ))
            }
            ScreenTarget::Display { hmonitor, id } => {
                let d = cat
                    .display_for(*hmonitor, id)
                    .ok_or_else(|| "That display is not connected.".to_string())?;
                if is_projector_display(&d.id, &self.project, &self.open_outputs, monitors) {
                    return Err(ERR_PROJECTOR_DISPLAY.to_string());
                }
                if editor_monitor
                    .is_some_and(|ed| norm_display(ed).eq_ignore_ascii_case(norm_display(&d.id)))
                    && !cat.exclude_from_capture_supported()
                {
                    return Err(ERR_WIN10_2004.to_string());
                }
                Ok((
                    ScreenShows::Display,
                    String::new(),
                    (d.rect.width.max(2), d.rect.height.max(2)),
                    Some(d.id.clone()),
                    false,
                ))
            }
        }
    }

    /// Puts `target` onto `surfaces` as a new `SourceKind::Screen`, saving previous sources for
    /// **Take off**, and starts capture immediately. Refuses in show mode.
    pub fn put_screen_on_surfaces(
        &mut self,
        target: ScreenTarget,
        called: &str,
        surfaces: &[String],
        monitors: &[MonitorInfo],
        editor_monitor: Option<&str>,
    ) -> Result<String, String> {
        self.put_screen_over(target, called, surfaces, monitors, editor_monitor, None)
    }

    /// The same, but the screen source `over`, when there is one, is used again with its rate and
    /// pointer instead of a new one. The caller sees to it that nothing in the show
    /// uses it.
    pub(super) fn put_screen_over(
        &mut self,
        target: ScreenTarget,
        called: &str,
        surfaces: &[String],
        monitors: &[MonitorInfo],
        editor_monitor: Option<&str>,
        over: Option<&str>,
    ) -> Result<String, String> {
        if self.show_mode {
            return Err("Leave show mode before adding a screen.".to_string());
        }
        if surfaces.is_empty() {
            return Err("Choose a surface first.".to_string());
        }
        let (shows, app, natural, display, admin) =
            self.validate_screen_pick(&target, monitors, editor_monitor)?;
        let called = if called.trim().is_empty() {
            default_screen_name(&self.project.sources, &app, display.as_deref())
        } else {
            called.trim().to_string()
        };
        let earlier = over.and_then(|id| self.project.source(id));
        let (fps, pointer) = match earlier.map(|s| &s.kind) {
            Some(SourceKind::Screen(was)) => (was.fps.max(1), was.pointer),
            _ => (ScreenShare::DEFAULT_FPS, true),
        };
        let share = ScreenShare {
            called: called.clone(),
            shows,
            app: app.clone(),
            fps,
            pointer,
        };
        for sid in surfaces {
            if let Some(s) = self.project.surface(sid) {
                self.screens
                    .previous_sources
                    .entry(sid.clone())
                    .or_insert_with(|| (s.source.clone(), s.fit));
            }
        }
        let mut new_id = String::new();
        let ok = self.edit_named(format!("Put {called} on surface"), |p| {
            let id = over.map_or_else(|| p.fresh_id("screen"), str::to_string);
            new_id.clone_from(&id);
            let kind = SourceKind::Screen(share);
            match p.sources.iter_mut().find(|s| s.id == id) {
                Some(source) => source.kind = kind,
                None => p.sources.push(Source {
                    id: id.clone(),
                    kind,
                }),
            }
            for sid in surfaces {
                p.put_on(sid, &id);
            }
        });
        if !ok || new_id.is_empty() {
            return Err("Could not add the screen.".to_string());
        }
        self.reload_sources();
        let suggested = suggested_capture_size(&self.project, surfaces, natural);
        let fps = if self.power.eco_active {
            ScreenShare::ECO_FPS
        } else {
            fps
        };
        self.sources
            .screens()
            .attach(&new_id, target, suggested, fps, pointer, display, admin);
        self.remember_shared(&new_id, &app, false);
        self.status = format!("{called} is live.");
        Ok(new_id)
    }

    /// Re-attaches an existing `SourceKind::Screen` source (`source_id`) to `target` (**Show it**
    /// or **Choose again**).
    pub fn retarget_screen_source(
        &mut self,
        source_id: &str,
        target: ScreenTarget,
        called: Option<&str>,
        monitors: &[MonitorInfo],
        editor_monitor: Option<&str>,
    ) -> Result<(), String> {
        let (shows, app, natural, display, admin) =
            self.validate_screen_pick(&target, monitors, editor_monitor)?;
        let surfaces: Vec<String> = self
            .project
            .surfaces
            .iter()
            .filter(|s| s.source == source_id)
            .map(|s| s.id.clone())
            .collect();
        let suggested = suggested_capture_size(&self.project, &surfaces, natural);
        let mut effective_fps = ScreenShare::DEFAULT_FPS;
        let mut effective_ptr = true;
        self.edit_named("Choose screen again", |p| {
            if let Some(src) = p.sources.iter_mut().find(|s| s.id == source_id) {
                if let SourceKind::Screen(sc) = &mut src.kind {
                    sc.shows = shows;
                    sc.app.clone_from(&app);
                    if let Some(name) = called.map(str::trim).filter(|n| !n.is_empty()) {
                        sc.called = name.to_string();
                    }
                    effective_fps = sc.fps.max(1);
                    effective_ptr = sc.pointer;
                }
            }
        });
        if self.power.eco_active {
            effective_fps = ScreenShare::ECO_FPS;
        }
        self.reload_sources();
        self.sources.screens().attach(
            source_id,
            target,
            suggested,
            effective_fps,
            effective_ptr,
            display,
            admin,
        );
        self.remember_shared(source_id, &app, false);
        Ok(())
    }

    /// Starts an unstarted `SourceKind::Screen` source (**Show it**). If one matching window is
    /// found, starts it at once; otherwise opens the picker filtered to that app.
    pub fn show_screen_source(&mut self, source_id: &str) -> Result<bool, String> {
        let Some(SourceKind::Screen(share)) =
            self.project.source(source_id).map(|s| s.kind.clone())
        else {
            return Err("No screen source found.".to_string());
        };
        let screens = Arc::clone(self.sources.screens());
        if !screens.supported() {
            return Err(ERR_ONLY_ON_WINDOWS.to_string());
        }
        screens.set_picker_open(true);
        let cat = screens.catalog();
        if share.shows == ScreenShows::Window && !share.app.is_empty() {
            let matches: Vec<&WindowEntry> = cat
                .windows
                .iter()
                .filter(|w| w.app.eq_ignore_ascii_case(&share.app))
                .collect();
            if matches.len() == 1 && !matches[0].minimised {
                let target = ScreenTarget::Window {
                    hwnd: matches[0].hwnd,
                    pid: matches[0].pid,
                };
                let monitors = self.screens.monitors.clone();
                let editor_monitor = self.screens.editor_monitor.clone();
                self.retarget_screen_source(
                    source_id,
                    target,
                    None,
                    &monitors,
                    editor_monitor.as_deref(),
                )?;
                return Ok(true);
            }
        }
        let target_surfaces: Vec<String> = self
            .project
            .surfaces
            .iter()
            .filter(|s| s.source == source_id)
            .map(|s| s.id.clone())
            .collect();
        self.open_screen_picker(
            target_surfaces,
            (!share.app.is_empty()).then(|| share.app.clone()),
            Some(source_id.to_string()),
        );
        Ok(false)
    }

    /// Restores a minimised window (**Open it again**).
    pub fn open_screen_window_again(&self, source_id: &str) -> Result<(), String> {
        let info = self.sources.screens().info(source_id);
        let Some(ScreenTarget::Window { hwnd, .. }) = info.target else {
            return Err("No window to open again.".to_string());
        };
        self.sources.screens().restore_window(hwnd)
    }

    /// Stops capture for `source_id` and restores every surface showing it to what it showed
    /// before (**Take off**). Works in Show mode too (nothing can be added; taking off works).
    pub fn take_off_screen(&mut self, source_id: &str) -> bool {
        self.sources.screens().detach(source_id);
        let affected: Vec<(String, Option<(String, Fit)>)> = self
            .project
            .surfaces
            .iter()
            .filter(|s| s.source == source_id)
            .map(|s| {
                let prev = self
                    .screens
                    .previous_sources
                    .get(&s.id)
                    .filter(|(pid, _)| pid != source_id && self.project.source(pid).is_some())
                    .cloned()
                    .or_else(|| {
                        self.project
                            .sources
                            .iter()
                            .find(|src| {
                                src.id != source_id && !matches!(src.kind, SourceKind::Screen(_))
                            })
                            .map(|src| (src.id.clone(), Fit::for_content(&src.kind)))
                    });
                (s.id.clone(), prev)
            })
            .collect();
        if affected.is_empty() {
            return false;
        }
        if self.show_mode {
            for (sid, prev) in &affected {
                if let (Some(s), Some(prev)) = (self.project.surface_mut(sid), prev) {
                    (s.source, s.fit) = prev.clone();
                }
            }
            self.reload_sources();
            self.status = "Taken off: it is as it was before.".into();
            return true;
        }
        let prev_sel = self.selection.clone();
        let before = Arc::new(self.project.clone());
        let mut after = self.project.clone();
        for (sid, prev) in &affected {
            if let (Some(s), Some(prev)) = (after.surface_mut(sid), prev) {
                (s.source, s.fit) = prev.clone();
            }
        }
        after
            .sources
            .retain(|s| s.id != source_id || after.surfaces.iter().any(|sf| sf.source == s.id));
        let after_arc = Arc::new(after);
        self.project = (*after_arc).clone();
        self.history.commit();
        self.history.push_applied(
            Some("Take off screen".into()),
            Box::new(Snapshot {
                before,
                after: after_arc,
            }),
        );
        self.history.commit();
        self.dirty = true;
        self.selection = prev_sel;
        self.reload_sources();
        self.status = "Taken off: it is as it was before.".into();
        true
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{demo_project, Placement};
    use lumap_sources::live_input::screens::FakeScreenBackend;
    use lumap_sources::live_input::screens::ScreenStatus;

    fn editor_with_fake_screens(fake: Arc<FakeScreenBackend>) -> Editor {
        let p = demo_project();
        let rt = ScreenRuntime::new(fake);
        let (sources, _) = lumap_sources::SourceSet::open_with_screens(
            &p,
            std::path::Path::new("."),
            &lumap_sources::live_input::camera::backend(),
            &rt,
        );
        let mut e = Editor::new(p, None);
        e.sources = sources;
        e
    }

    #[test]
    fn put_on_take_off_undo_and_reopen_never_auto_starts() {
        let win = FakeScreenBackend::sample_window(10, 100, "vlc.exe", "Private Film Title");
        let disp = FakeScreenBackend::sample_display(1, r"\\.\DISPLAY1", 0, true);
        let fake = Arc::new(FakeScreenBackend::new(vec![win], vec![disp]));
        let mut e = editor_with_fake_screens(Arc::clone(&fake));

        let sid = e.project.surfaces[0].id.clone();
        let orig_src = e.project.surfaces[0].source.clone();

        // Name defaults to plain program name, second gets " 2".
        let n1 = default_screen_name(&e.project.sources, "vlc.exe", None);
        assert_eq!(n1, "Vlc");

        let screen_id = e
            .put_screen_on_surfaces(
                ScreenTarget::Window { hwnd: 10, pid: 100 },
                "",
                std::slice::from_ref(&sid),
                &[],
                None,
            )
            .unwrap();
        assert_eq!(e.project.surface(&sid).unwrap().source, screen_id);
        let n2 = default_screen_name(&e.project.sources, "vlc.exe", None);
        assert_eq!(n2, "Vlc 2");

        // Take off restores previous source and detaches capture.
        assert!(e.take_off_screen(&screen_id));
        assert_eq!(e.project.surface(&sid).unwrap().source, orig_src);
        assert!(!e.sources.screens().any_active());

        // Undo puts screen content back on surface, but starts NO capture (Waiting).
        assert!(e.undo());
        assert_eq!(e.project.surface(&sid).unwrap().source, screen_id);
        assert!(!e.sources.screens().any_active());
        assert_eq!(e.screen_info(&screen_id).status, ScreenStatus::Waiting);
    }

    #[test]
    fn projector_display_is_refused_and_moving_projector_onto_captured_display_ends_it() {
        let d1 = FakeScreenBackend::sample_display(1, r"\\.\DISPLAY1", 0, true);
        let d2 = FakeScreenBackend::sample_display(2, r"\\.\DISPLAY2", 1920, false);
        let fake = Arc::new(FakeScreenBackend::new(Vec::new(), vec![d1, d2]));
        let mut e = editor_with_fake_screens(Arc::clone(&fake));
        e.project.outputs[0].placement = Some(Placement {
            monitor: r"\\.\DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
        let monitors = vec![
            MonitorInfo {
                name: r"\\.\DISPLAY1".into(),
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                scale: 1.0,
            },
            MonitorInfo {
                name: r"\\.\DISPLAY2".into(),
                x: 1920,
                y: 0,
                width: 1920,
                height: 1080,
                scale: 1.0,
            },
        ];
        let sid = e.project.surfaces[0].id.clone();

        // Projector display is refused.
        let err = e
            .put_screen_on_surfaces(
                ScreenTarget::Display {
                    hmonitor: 2,
                    id: r"\\.\DISPLAY2".into(),
                },
                "Wall",
                std::slice::from_ref(&sid),
                &monitors,
                Some(r"\\.\DISPLAY1"),
            )
            .unwrap_err();
        assert_eq!(err, ERR_PROJECTOR_DISPLAY);

        // Editor display works when Windows build >= 19041, and sets exclude-from-capture.
        let scr_id = e
            .put_screen_on_surfaces(
                ScreenTarget::Display {
                    hmonitor: 1,
                    id: r"\\.\DISPLAY1".into(),
                },
                "Laptop",
                &[sid],
                &monitors,
                Some(r"\\.\DISPLAY1"),
            )
            .unwrap();
        assert!(e.tick_screens(&monitors, Some(r"\\.\DISPLAY1")));

        // Move open projector onto DISPLAY1 -> capture ends and says why.
        e.project.outputs[0].placement = Some(Placement {
            monitor: r"\\.\DISPLAY1".into(),
            x: 0,
            y: 0,
        });
        e.open_outputs.push(e.project.outputs[0].id.clone());
        assert!(!e.tick_screens(&monitors, Some(r"\\.\DISPLAY1")));
        assert_eq!(
            e.screen_info(&scr_id).error.as_deref(),
            Some(ERR_PROJECTOR_MOVED)
        );
    }

    #[test]
    fn show_mode_blocks_adding_but_allows_taking_off() {
        let win = FakeScreenBackend::sample_window(10, 100, "chrome.exe", "Tab");
        let fake = Arc::new(FakeScreenBackend::new(vec![win], Vec::new()));
        let mut e = editor_with_fake_screens(fake);
        let sid = e.project.surfaces[0].id.clone();
        let orig = e.project.surfaces[0].source.clone();

        let scr = e
            .put_screen_on_surfaces(
                ScreenTarget::Window { hwnd: 10, pid: 100 },
                "Browser",
                std::slice::from_ref(&sid),
                &[],
                None,
            )
            .unwrap();
        e.show_mode = true;
        assert!(e
            .put_screen_on_surfaces(
                ScreenTarget::Window { hwnd: 10, pid: 100 },
                "Again",
                std::slice::from_ref(&sid),
                &[],
                None,
            )
            .is_err());
        assert!(e.take_off_screen(&scr));
        assert_eq!(e.project.surface(&sid).unwrap().source, orig);
        assert!(!e.sources.screens().any_active());
    }
}
