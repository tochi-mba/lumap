//! The editor's panels: the shell (top bar, steps, coach line, toasts), the start page, the
//! settings window, the status bar, each step's panels, the inspector, the check before going
//! live, the dialogs and the show-mode screen.

use super::canvas::CanvasState;
use super::thumbs::Thumbnails;
use super::Editor;
use eframe::egui::{self, Color32, RichText};
use lumap_core::params::ParamValue;
use lumap_core::project::SourceKind;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Native file dialogs, behind a trait so tests can script them.
pub trait FileDialogs {
    /// Choose a project to open.
    fn pick_project(&mut self) -> Option<PathBuf>;
    /// Choose where to save a project.
    fn save_project(&mut self, suggested: Option<&Path>) -> Option<PathBuf>;
    /// Choose media files to add as sources.
    fn pick_media(&mut self) -> Vec<PathBuf>;
    /// Choose a folder of image frames.
    fn pick_folder(&mut self) -> Option<PathBuf>;
    /// Choose songs for the show's music.
    fn pick_songs(&mut self) -> Vec<PathBuf>;
    /// Choose a `.lumap-map.toml` room mapping to import.
    fn pick_mapping(&mut self) -> Option<PathBuf>;
    /// Choose where to export a `.lumap-map.toml` room mapping.
    fn save_mapping(&mut self, suggested_name: &str) -> Option<PathBuf>;
    /// Choose an audio file for an ambient piece.
    fn pick_sound(&mut self) -> Option<PathBuf>;
    /// Choose a JSON track file for an ambient piece's moving sound.
    fn pick_track(&mut self) -> Option<PathBuf>;
}

/// The real dialogs.
#[derive(Debug, Default)]
pub struct NativeDialogs;

impl FileDialogs for NativeDialogs {
    fn pick_project(&mut self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("lumap project", &["toml"])
            .pick_file()
    }
    fn save_project(&mut self, suggested: Option<&Path>) -> Option<PathBuf> {
        let mut d = rfd::FileDialog::new().add_filter("lumap project", &["toml"]);
        if let Some(p) = suggested {
            if let Some(dir) = p.parent() {
                d = d.set_directory(dir);
            }
            if let Some(name) = p.file_name() {
                d = d.set_file_name(name.to_string_lossy());
            }
        } else {
            d = d.set_file_name("show.lumap.toml");
        }
        d.save_file()
    }
    fn pick_media(&mut self) -> Vec<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("media", super::state::MEDIA_EXTENSIONS)
            .pick_files()
            .unwrap_or_default()
    }
    fn pick_folder(&mut self) -> Option<PathBuf> {
        rfd::FileDialog::new().pick_folder()
    }
    fn pick_songs(&mut self) -> Vec<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("songs", &lumap_sources::audio::EXTENSIONS)
            .pick_files()
            .unwrap_or_default()
    }
    fn pick_mapping(&mut self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("lumap mapping", &["toml"])
            .pick_file()
    }
    fn save_mapping(&mut self, suggested_name: &str) -> Option<PathBuf> {
        let slug = crate::mappings::slugify(suggested_name);
        rfd::FileDialog::new()
            .add_filter("lumap mapping", &["toml"])
            .set_file_name(format!("{slug}.lumap-map.toml"))
            .save_file()
    }
    fn pick_sound(&mut self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("sound", &lumap_sources::audio::EXTENSIONS)
            .pick_file()
    }
    fn pick_track(&mut self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("track json", &["json"])
            .pick_file()
    }
}

/// Scripted dialogs for tests.
#[cfg(test)]
#[derive(Debug, Default)]
pub struct FakeDialogs {
    /// Returned by the next `pick_project`.
    pub project: Option<PathBuf>,
    /// Returned by the next `save_project`.
    pub save: Option<PathBuf>,
    /// Returned by the next `pick_media`.
    pub media: Vec<PathBuf>,
    /// Returned by the next `pick_folder`.
    pub folder: Option<PathBuf>,
    /// Returned by the next `pick_songs`.
    pub songs: Vec<PathBuf>,
    /// Returned by the next `pick_mapping`.
    pub mapping_open: Option<PathBuf>,
    /// Returned by the next `save_mapping`.
    pub mapping_save: Option<PathBuf>,
    /// Returned by the next `pick_sound`.
    pub sound: Option<PathBuf>,
    /// Returned by the next `pick_track`.
    pub track: Option<PathBuf>,
}

#[cfg(test)]
impl FileDialogs for FakeDialogs {
    fn pick_project(&mut self) -> Option<PathBuf> {
        self.project.take()
    }
    fn save_project(&mut self, _suggested: Option<&Path>) -> Option<PathBuf> {
        self.save.take()
    }
    fn pick_media(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.media)
    }
    fn pick_folder(&mut self) -> Option<PathBuf> {
        self.folder.take()
    }
    fn pick_songs(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.songs)
    }
    fn pick_mapping(&mut self) -> Option<PathBuf> {
        self.mapping_open.take()
    }
    fn save_mapping(&mut self, _suggested_name: &str) -> Option<PathBuf> {
        self.mapping_save.take()
    }
    fn pick_sound(&mut self) -> Option<PathBuf> {
        self.sound.take()
    }
    fn pick_track(&mut self) -> Option<PathBuf> {
        self.track.take()
    }
}

/// The user's explicit choice when an unsaved project blocks an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingChoice {
    /// Save first; proceed only if writing succeeds.
    Save,
    /// Proceed without saving.
    Discard,
    /// Keep editing; do not proceed.
    Cancel,
}

/// Things the panels ask the app to do; the app runs them after the frame.
#[derive(Debug, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct Actions {
    /// Save (or Save As when untitled).
    pub save: bool,
    /// Save As.
    pub save_as: bool,
    /// Open through the dialog.
    pub open: bool,
    /// Open this path.
    pub open_path: Option<PathBuf>,
    /// New project.
    pub new: bool,
    /// Add media through the dialog.
    pub add_media: bool,
    /// Add an image-sequence folder through the dialog.
    pub add_folder: bool,
    /// Add songs to the show's music through the dialog.
    pub add_songs: bool,
    /// Create outputs for the detected monitors.
    pub create_outputs: bool,
    /// The unsaved-changes prompt response.
    pub resolve_pending: Option<PendingChoice>,
    /// Show (true) or skip (false) the start page when lumap opens.
    pub start_page: Option<bool>,
    /// Leave the start page for the editor.
    pub leave_home: bool,
    /// New ffmpeg path to remember and use.
    pub ffmpeg_path: Option<String>,
    /// MIDI input port to open (empty closes it).
    pub midi_port: Option<String>,
    /// OSC feedback target `host:port` (empty disables).
    pub feedback: Option<String>,
    /// Phone remote port (0 stops it).
    pub remote_port: Option<u16>,
    /// OSC listening port (0 stops it).
    pub osc_port: Option<u16>,
    /// A click on the update banner or the Check now button.
    pub update: Option<crate::update::Request>,
    /// A new update mode from the show inspector.
    pub update_mode: Option<crate::update::flow::Mode>,
    /// A look picked on the start page, to put on every surface.
    pub look: Option<String>,
    /// Start a scan, drift check or re-align (of one projector, or of all).
    pub scan: Option<(crate::editor::scan::Kind, Option<String>)>,
    /// That scan is careful (slower, for daylight), whatever the checkbox says.
    pub scan_careful: bool,
    /// Stop the running scan.
    pub scan_cancel: bool,
    /// Close the scan sheet.
    pub scan_close: bool,
    /// The camera was fixed: check its view again.
    pub scan_retry: bool,
    /// Scan with the camera as it is.
    pub scan_accept: bool,
    /// Put the scans' measured blend widths on the projectors.
    pub measured_blends: bool,
    /// Go to Map with the wall photo and the found surfaces showing.
    pub review_found: bool,
    /// Play what the scan found on the real wall.
    pub scan_reveal: bool,
    /// Shift the scans by this camera move (across, down, camera pixels).
    pub follow_camera: Option<(f64, f64)>,
    /// Start, apply, repeat or close the alignment check.
    pub align: Option<crate::editor::scan::align::Ask>,
    /// Read this surface again close up.
    pub scan_closer: Option<String>,
    /// Skip the close-up checks that are running.
    pub closer_skip: bool,
    /// Check unsure places close up after each scan, or not (the setting).
    pub scan_closeups: Option<bool>,
    /// Save current projector/surface calibration as a named room spot `(name, note, include_scans)`.
    pub save_mapping: Option<(String, String, bool)>,
    /// Apply a saved or imported `.lumap-map.toml` onto the current show.
    pub apply_mapping: Option<PathBuf>,
    /// Start a new show pre-mapped from a saved `.lumap-map.toml` spot.
    pub start_from_mapping: Option<PathBuf>,
    /// Delete a saved spot from the user library by slug.
    pub delete_mapping: Option<String>,
    /// Export current mapping via a file dialog.
    pub export_mapping: bool,
    /// Import a mapping file via a file dialog onto the current show.
    pub import_mapping: bool,
    /// Export the Game Mode Stage Kit (`stage.json` + `stage_template.png`).
    pub export_stage_kit: bool,
    /// Pick an uploaded face image for the AI Companion.
    pub pick_companion_avatar: bool,
    /// Export the standardized `lumap.companion.v1` SDK bundle.
    pub export_companion_sdk: bool,
    /// Start (`Some(true)`) or cancel (`Some(false)`) controller lightbar location scan.
    pub locate_controller: Option<bool>,
    /// Pick an audio file for this ambient piece id.
    pub ambient_sound_pick: Option<String>,
    /// Pick an optional JSON track file for this ambient piece id.
    pub ambient_track_pick: Option<String>,
    /// Play this ambient piece's sound once as a preview.
    pub ambient_sound_preview: Option<String>,
}

/// Transient UI state for the panels.
#[allow(clippy::struct_excessive_bools)]
pub struct PanelState {
    /// File dialogs (native, or scripted in tests).
    pub dialogs: Box<dyn FileDialogs>,
    /// The start page is up instead of the editor.
    pub home: bool,
    /// The step the editor is on.
    pub step: shell::Step,
    /// The Settings window is open.
    pub settings_open: bool,
    /// Messages in the corner.
    pub toasts: Vec<shell::Toast>,
    /// The editor status last turned into a toast.
    pub last_status: String,
    /// The first status has been seen (it is not shown: it is the one lumap starts with).
    pub status_seen: bool,
    /// The keyboard cheat sheet is up.
    pub help: bool,
    /// Text for a new Spout sender name.
    pub spout_sender: String,
    /// A projector size being typed or dragged: projector id, width, height.
    pub size_edit: Option<(String, u32, u32)>,
    /// Mesh size for "convert to Bezier".
    pub mesh_cols: u32,
    /// Mesh size for "convert to Bezier".
    pub mesh_rows: u32,
    /// Error from the last file operation.
    pub error: Option<String>,
    /// Id being edited in the rename box.
    pub rename: Option<(String, String)>,
    /// Text being typed into a [`draft_field`]: whose it is, and the text.
    pub draft: Option<(String, String)>,
    /// The check before going live is open.
    pub golive: bool,
    /// OSC port field.
    pub osc_port: u16,
    /// Thumbnail textures.
    pub thumbs: Thumbnails,
    /// Whether ffmpeg was found at startup.
    pub ffmpeg_ok: bool,
    /// Where the ffmpeg lumap uses came from.
    pub ffmpeg_origin: lumap_sources::video::Origin,
    /// ffmpeg path field.
    pub ffmpeg_path: String,
    /// Name for the next stored cue.
    pub cue_name: String,
    /// Fade time for the next stored cue.
    pub cue_fade: f64,
    /// MIDI port field.
    pub midi_port: String,
    /// MIDI ports found last time the list was refreshed.
    pub midi_ports: Vec<String>,
    /// Address typed into the MIDI learn box.
    pub midi_address: String,
    /// OSC feedback field.
    pub feedback_target: String,
    /// Phone remote port field.
    pub remote_port: u16,
    /// Update mode shown in the show inspector.
    pub update_mode: crate::update::flow::Mode,
    /// The look chosen in the surface inspector (index into `LOOKS`).
    pub look: usize,
    /// The Content step's library.
    pub library: steps::content::LibraryState,
    /// The scan sheet is up.
    pub scan_sheet: bool,
    /// Scans are careful (slower, for daylight) whatever the room.
    pub scan_careful: bool,
    /// Automatically locate a connected controller's lightbar when a room scan finishes.
    pub locate_after_scan: bool,
    /// Setup's camera card shows the live picture.
    pub camera_preview: bool,
    /// The camera picture's texture and when it was made.
    pub camera_tex: Option<(f64, egui::TextureHandle)>,
    /// A panel showed the camera picture this frame, so the app keeps it fresh.
    pub want_camera: bool,
    /// The newest camera picture, for panels that show it.
    pub camera_frame: Option<std::sync::Arc<lumap_sources::Frame>>,
    /// The camera's latest live report (zones, gestures), for meters.
    pub seen: Option<crate::editor::vision::Seen>,
    /// A zone's meter was on screen this frame, so the camera should watch the zones.
    pub camera_meters: bool,
    /// Where a zone being drawn on the camera picture started.
    pub zone_drag: Option<egui::Pos2>,
    /// What the scan sheet keeps from frame to frame.
    pub scan_ui: scan::ScanUi,
    /// The song selected in the music card.
    pub song: Option<usize>,
    /// How long the next made show is, in minutes, when it does not end with the music.
    pub show_minutes: f64,
    /// The next made show is as long as its music.
    pub show_to_music: bool,
    /// The running order lists the hits of a made show too, not only its scenes.
    pub show_hits: bool,
    /// The live cue the running order last scrolled to.
    pub cue_scrolled: Option<usize>,
    /// The recorder, as the panels show it.
    pub record: crate::editor::record::View,
    /// "Record every show" was just switched on or off.
    pub record_every: Option<bool>,
    /// Recordings folder field.
    pub record_folder: String,
    /// A new recordings folder to remember and use.
    pub record_folder_set: Option<String>,
    /// What starts when the computer starts, as Settings shows it.
    pub start_up: crate::editor::startup::View,
    /// "Start this show with the computer" was just switched on or off.
    pub start_up_set: Option<bool>,
    /// Saved room mappings in the user library (`mappings/`).
    pub saved_mappings: Vec<crate::mappings::SavedMapping>,
    /// The "Save room mapping" modal is open.
    pub save_mapping_open: bool,
    /// Spot name typed in the Save room mapping modal.
    pub mapping_name: String,
    /// Placement reminder note typed in the Save room mapping modal.
    pub mapping_note: String,
    /// Whether saving/exporting a mapping bundles companion camera scans.
    pub mapping_include_scans: bool,
}

impl Default for PanelState {
    fn default() -> Self {
        let (ffmpeg_tools, ffmpeg_origin) = lumap_sources::video::Tools::discover();
        let saved_mappings = crate::mappings::mappings_dir()
            .map(|d| crate::mappings::list_in(&d))
            .unwrap_or_default();
        Self {
            dialogs: Box::new(NativeDialogs),
            home: false,
            step: shell::Step::default(),
            settings_open: false,
            toasts: Vec::new(),
            last_status: String::new(),
            status_seen: false,
            help: false,
            spout_sender: String::new(),
            size_edit: None,
            mesh_cols: 2,
            mesh_rows: 2,
            error: None,
            rename: None,
            draft: None,
            golive: false,
            osc_port: 9000,
            thumbs: Thumbnails::default(),
            ffmpeg_ok: ffmpeg_tools.available(),
            ffmpeg_origin,
            ffmpeg_path: std::env::var("LUMAP_FFMPEG").unwrap_or_default(),
            cue_name: String::new(),
            cue_fade: 2.0,
            midi_port: String::new(),
            midi_ports: Vec::new(),
            midi_address: "/show/master".into(),
            feedback_target: String::new(),
            remote_port: 8080,
            update_mode: crate::update::flow::Mode::default(),
            look: 0,
            library: steps::content::LibraryState::default(),
            scan_sheet: false,
            scan_careful: false,
            locate_after_scan: true,
            camera_preview: false,
            camera_tex: None,
            want_camera: false,
            camera_frame: None,
            seen: None,
            camera_meters: false,
            zone_drag: None,
            scan_ui: scan::ScanUi::default(),
            song: None,
            show_minutes: 10.0,
            show_to_music: true,
            show_hits: false,
            cue_scrolled: None,
            record: crate::editor::record::View::default(),
            record_every: None,
            record_folder: String::new(),
            record_folder_set: None,
            start_up: crate::editor::startup::View::default(),
            start_up_set: None,
            saved_mappings,
            save_mapping_open: false,
            mapping_name: String::new(),
            mapping_note: String::new(),
            mapping_include_scans: true,
        }
    }
}

impl PanelState {
    /// Reloads the saved room mappings list from disk.
    pub fn refresh_mappings(&mut self) {
        self.saved_mappings = crate::mappings::mappings_dir()
            .map(|d| crate::mappings::list_in(&d))
            .unwrap_or_default();
    }

    /// Opens the "Save room spot" dialog pre-filled from the current show name.
    pub fn open_save_mapping(&mut self, suggested_name: &str) {
        if self.mapping_name.trim().is_empty() {
            self.mapping_name = if suggested_name.trim().is_empty() {
                "Living room".into()
            } else {
                suggested_name.trim().to_string()
            };
        }
        self.mapping_include_scans = true;
        self.save_mapping_open = true;
    }
}

impl std::fmt::Debug for PanelState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PanelState")
            .field("home", &self.home)
            .field("step", &self.step)
            .field("help", &self.help)
            .finish_non_exhaustive()
    }
}

fn num(editor: &mut Editor, address: &str) -> f64 {
    editor
        .get_param(address)
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
}

/// A slider bound to a parameter address, routed through undo.
fn param_slider(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    label: &str,
    address: &str,
    range: std::ops::RangeInclusive<f64>,
) {
    let mut v = num(editor, address);
    let r = ui.add(egui::Slider::new(&mut v, range).text(label));
    if r.changed() {
        editor.set_param(address, ParamValue::Number(v));
    }
    if r.drag_stopped() || r.lost_focus() {
        editor.commit();
    }
}

fn param_toggle(ui: &mut egui::Ui, editor: &mut Editor, label: &str, address: &str) {
    let mut v = editor
        .get_param(address)
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if ui.checkbox(&mut v, label).changed() {
        editor.set_param(address, ParamValue::Bool(v));
        editor.commit();
    }
}

/// Bottom status strip.
#[allow(clippy::too_many_arguments)]
pub fn status_bar(
    ui: &mut egui::Ui,
    editor: &Editor,
    canvas: &CanvasState,
    pace: &crate::editor::pace::Pace,
    now: Instant,
    banner: &crate::update::flow::Banner,
    check: &crate::update::CheckUi,
    moved: &crate::editor::moved::Watch,
    keeping_room: bool,
    actions: &mut Actions,
) {
    egui::Panel::bottom("lumap-status").show(ui, |ui| {
        ui.horizontal(|ui| {
            update_banner(ui, banner, actions);
            camera_moved(ui, moved, actions);
            if keeping_room {
                crate::theme::pill(ui, "Keeping room", true).on_hover_text(
                    "Starts with the computer and relaunches automatically if it stalls.",
                );
                ui.separator();
            }
            if let Some(msg) = pace.busy_message() {
                ui.label(
                    RichText::new(msg)
                        .color(crate::theme::LIVE)
                        .family(crate::theme::strong_family()),
                );
                ui.separator();
            }
            let lagging = editor.sources.lagging_videos();
            if let Some((worst_id, worst_s)) = lagging.first() {
                let tip: String = lagging
                    .iter()
                    .map(|(id, s)| format!("{id}: {s:.1} s behind"))
                    .collect::<Vec<_>>()
                    .join("\n");
                ui.label(
                    RichText::new(format!("Video behind: {worst_id} ({worst_s:.1} s)"))
                        .color(crate::theme::LIVE),
                )
                .on_hover_text(tip);
                ui.separator();
            }
            settings::check_button(ui, check, actions, "Check updates");
            let selected = editor.selected_surfaces();
            if selected.len() > 1 {
                ui.label(RichText::new(format!("{} surfaces selected", selected.len())).weak());
            }
            ui.separator();
            crate::theme::pill(
                ui,
                &match &editor.osc {
                    Some(s) => format!("OSC {}", s.local_addr().port()),
                    None => "OSC off".into(),
                },
                false,
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                fps_readout(ui, editor, pace);
                ui.separator();
                ui.label(RichText::new(format!("{:.0}%", canvas.zoom * 100.0)).weak())
                    .on_hover_text("Scroll to zoom, middle-drag to pan, 0 to fit");
                ui.separator();
                crate::theme::pill(
                    ui,
                    if canvas.handles.snap {
                        "snap on"
                    } else {
                        "snap off"
                    },
                    false,
                );
                ui.separator();
                if editor.dirty {
                    let secs = editor.autosave_due_in(now).as_secs();
                    ui.label(
                        RichText::new(if editor.path.is_some() {
                            format!("unsaved · autosave in {secs}s")
                        } else {
                            "unsaved".into()
                        })
                        .color(crate::theme::SIGNAL),
                    );
                } else {
                    ui.label(RichText::new("saved").weak());
                }
            });
        });
    });
}

/// Frame-rate status readout: warns under 30 fps and shows slowest part + heavy sources on hover.
fn fps_readout(ui: &mut egui::Ui, editor: &Editor, pace: &crate::editor::pace::Pace) {
    let fps = pace.fps();
    let label = if let Some(costs) = pace.costs() {
        let (part, ms) = costs.bottleneck();
        format!("{fps:.0} fps · {part} {ms:.0} ms")
    } else {
        format!("{fps:.0} fps")
    };
    let text = if pace.is_busy() || (fps > 0.0 && fps < crate::editor::pace::BUSY_FPS) {
        RichText::new(label).color(crate::theme::LIVE)
    } else if fps > 0.0 && fps < crate::editor::pace::WARN_FPS {
        RichText::new(label).color(crate::theme::SIGNAL)
    } else {
        RichText::new(label).weak()
    };
    let resp = ui.label(text);
    let mut tip = if let Some(c) = pace.costs() {
        use crate::editor::pace::Part;
        format!(
            "Frame {:.1} ms (worst {:.1} ms)\nShow {:.1} · Camera {:.1} · Upkeep {:.1} · Panels {:.1} · Windows {:.1} · Waiting {:.1} ms",
            c.frame_ms,
            c.worst_ms,
            c.part_ms(Part::Show),
            c.part_ms(Part::Camera),
            c.part_ms(Part::Upkeep),
            c.part_ms(Part::Panels),
            c.part_ms(Part::Windows),
            c.waiting_ms(),
        )
    } else {
        "Measuring frame timing...".to_string()
    };
    let heavy = editor.sources.heaviest_sources(3);
    if !heavy.is_empty() {
        let list: Vec<String> = heavy
            .into_iter()
            .map(|(id, ms)| format!("{id} {ms:.1} ms"))
            .collect();
        tip.push_str("\nHeaviest sources: ");
        tip.push_str(&list.join(", "));
    }
    resp.on_hover_text(tip);
}

/// "Camera moved N px since the scan", with the two ways out. Quiet when it has not.
fn camera_moved(ui: &mut egui::Ui, moved: &crate::editor::moved::Watch, actions: &mut Actions) {
    let (Some(text), Some(m)) = (moved.notice(), moved.moved.as_ref()) else {
        return;
    };
    crate::theme::pill(ui, &text, false);
    if moved.shifting {
        return;
    }
    if ui
        .button("Re-align")
        .on_hover_text("Move the scans to where the camera stands now: nothing is projected")
        .clicked()
    {
        actions.follow_camera = Some((m.dx, m.dy));
    }
    if ui
        .button("Rescan")
        .on_hover_text("Scan the room again with the camera where it is")
        .clicked()
    {
        actions.scan = Some((crate::editor::scan::Kind::Full, None));
    }
    ui.separator();
}

/// The update offer in the status bar: a line and the choices it allows. Quiet when there is
/// nothing to say.
pub(super) fn update_banner(
    ui: &mut egui::Ui,
    banner: &crate::update::flow::Banner,
    actions: &mut Actions,
) {
    use crate::update::flow::Banner;
    use crate::update::Request;
    let (text, choices): (&str, &[(&str, Request)]) = match banner {
        Banner::None => return,
        Banner::Available(t) => (
            t,
            &[
                ("Download", Request::Download),
                ("Later", Request::Later),
                ("Skip", Request::Skip),
            ],
        ),
        Banner::Downloading(t) => (t, &[]),
        Banner::Ready(t) => (
            t,
            &[
                ("Install and restart", Request::Install),
                ("Later", Request::Later),
                ("Skip", Request::Skip),
            ],
        ),
    };
    ui.label(RichText::new(text).color(crate::theme::ACCENT));
    for (label, request) in choices {
        if ui.small_button(*label).clicked() {
            actions.update = Some(*request);
        }
    }
    ui.separator();
}

fn describe(kind: &SourceKind) -> String {
    match kind {
        SourceKind::TestPattern { pattern } => format!("{pattern:?}").to_lowercase(),
        SourceKind::Solid { color } => {
            format!("solid {:.2} {:.2} {:.2}", color[0], color[1], color[2])
        }
        SourceKind::Image { path } => format!("image {path}"),
        SourceKind::Spout { sender } => format!(
            "spout {}",
            if sender.is_empty() {
                "(active)"
            } else {
                sender
            }
        ),
        SourceKind::Video { path, playback } => format!(
            "video {path}{}",
            if playback.paused { " (paused)" } else { "" }
        ),
        SourceKind::Sequence { path, .. } => format!("sequence {path}"),
        SourceKind::Generator { pattern, .. } => format!("generator {pattern:?}").to_lowercase(),
        SourceKind::Camera { device } => format!(
            "camera {}",
            if device.is_empty() {
                "(the show's camera)"
            } else {
                device
            }
        ),
        SourceKind::Room {
            projector, effect, ..
        } => format!("{} on {projector}", effect.label()),
        SourceKind::Paint {
            projector, brush, ..
        } => format!("{} paint on {projector}", brush.label()),
        SourceKind::Clock { face, .. } => format!("clock, {}", face.label().to_lowercase()),
        SourceKind::Notifications { .. } => "the computer's notifications".to_string(),
        SourceKind::NoticeGlow { .. } => "a glow at each notification".to_string(),
        SourceKind::DeviceStatus(d) => format!("device status, {}", d.style.name()),
        SourceKind::NowPlaying(np) => format!("now playing, {}", np.style.name()),
        SourceKind::RoomView { content } => format!("{content} over the room"),
        SourceKind::RoomEdges { projector, .. } => format!("edges of the room from {projector}"),
    }
}

/// A one-line field that edits a copy of `current` and hands back the new text once, when the
/// field loses focus (Enter, Tab or a click elsewhere) with something changed. Until something
/// is typed the field shows `current`, so undo and changes made elsewhere show up. `key` says
/// whose copy `draft` holds; one field is typed in at a time, so the panels share one draft.
fn draft_field(
    ui: &mut egui::Ui,
    draft: &mut Option<(String, String)>,
    key: &str,
    current: &str,
    width: f32,
    hint: &str,
) -> (egui::Response, Option<String>) {
    let mine = draft.as_ref().is_some_and(|(k, _)| k == key);
    let mut text = match draft {
        Some((_, t)) if mine => t.clone(),
        _ => current.to_string(),
    };
    let r = ui.add(
        egui::TextEdit::singleline(&mut text)
            .desired_width(width)
            .hint_text(hint),
    );
    if r.changed() {
        *draft = Some((key.to_string(), text.clone()));
    }
    let mut done = None;
    if r.lost_focus() && mine {
        if text != current {
            done = Some(text);
        }
        *draft = None;
    }
    (r, done)
}

/// Inline id editor shared by the inspectors. Returns true when a rename happened.
fn rename_box(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState, id: &str) -> bool {
    let mut renamed = false;
    ui.horizontal(|ui| {
        let label = ui.label("Name");
        let editing = state.rename.as_ref().is_some_and(|(orig, _)| orig == id);
        let mut text = if editing {
            state
                .rename
                .as_ref()
                .map(|(_, t)| t.clone())
                .unwrap_or_default()
        } else {
            id.to_string()
        };
        let r = ui.text_edit_singleline(&mut text).labelled_by(label.id);
        if r.changed() {
            state.rename = Some((id.to_string(), text.clone()));
        }
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (enter || (r.lost_focus() && editing)) && text != id {
            match editor.rename(id, &text) {
                Ok(()) => {
                    state.error = None;
                    renamed = true;
                }
                Err(e) => state.error = Some(e),
            }
            state.rename = None;
        }
    });
    renamed
}

/// The cheat sheet, grouped the way the work goes: everywhere, then step by step.
pub const SHORTCUTS: &[(&str, &[(&str, &str)])] = &[
    (
        "Everywhere",
        &[
            ("1 / 2 / 3 / 4", "Setup / Map / Content / Show"),
            ("Ctrl+Z / Ctrl+Y", "Undo / redo"),
            ("Ctrl+N / Ctrl+O / Ctrl+S", "New / open / save"),
            ("B", "Blackout"),
            ("M", "Ambient sound on and off"),
            ("R", "Record the show (twice to stop when live)"),
            ("?", "This list"),
        ],
    ),
    (
        "1 Setup",
        &[
            ("I", "Identify: flash each projector's name on its wall"),
            ("T", "Stage view: every placed projector on the desktop"),
            (
                "[ / ]",
                "Blend gamma of the shown projector down / up (gamma match)",
            ),
        ],
    ),
    (
        "2 Map",
        &[
            (
                "Drag handle",
                "Move a corner, control point or cut-out point",
            ),
            ("Shift+drag", "Move the whole surface or cut-out"),
            (
                "Arrows",
                "Nudge the active handle by 1 px (Shift ×10, Alt ×0.1)",
            ),
            ("Click surface", "Select it (Shift adds to the selection)"),
            ("Scroll / middle-drag", "Zoom and pan the canvas, 0 fits"),
            ("G / S", "Grid / snapping"),
            ("L", "Lock or unlock the selected surface"),
            ("Ctrl+D", "Duplicate the selected surface"),
            ("Delete", "Delete the selection"),
        ],
    ),
    (
        "4 Show",
        &[
            ("Space", "GO: fade to the next cue"),
            ("F10", "Go live without the check"),
            ("Escape twice", "Leave show mode"),
        ],
    ),
];

/// Overlay while files hover over the window.
pub fn drop_overlay(ctx: &egui::Context) {
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("drop-overlay"),
    ));
    let rect = ctx.content_rect();
    painter.rect_filled(rect, 0.0, Color32::from_black_alpha(140));
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "Drop to add to the show",
        egui::FontId::new(28.0, crate::theme::strong_family()),
        crate::theme::TEXT,
    );
}

pub fn show_mode_screen(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    pace: &crate::editor::pace::Pace,
    record: &crate::editor::record::View,
) {
    let fps = pace.fps();
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(crate::theme::INK))
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.3);
                ui.label(
                    RichText::new("REX TECHNOLOGIES")
                        .size(11.0)
                        .family(crate::theme::strong_family())
                        .color(crate::theme::SIGNAL),
                );
                ui.label(
                    RichText::new("SHOW MODE")
                        .size(32.0)
                        .family(crate::theme::strong_family())
                        .color(crate::theme::TEXT),
                );
                ui.label(
                    RichText::new(&editor.project.name)
                        .size(18.0)
                        .color(crate::theme::MUTED),
                );
                ui.add_space(12.0);
                let mut fps_line = format!(
                    "{} projector window(s) · {fps:.0} fps",
                    editor.open_outputs.len()
                );
                if let Some(c) = pace.costs() {
                    if fps > 0.0 && fps < crate::editor::pace::WARN_FPS {
                        let (part, ms) = c.bottleneck();
                        fps_line.push_str(&format!(" ({part} {ms:.0} ms)"));
                    }
                }
                let fps_color =
                    if pace.is_busy() || (fps > 0.0 && fps < crate::editor::pace::BUSY_FPS) {
                        crate::theme::LIVE
                    } else if fps > 0.0 && fps < crate::editor::pace::WARN_FPS {
                        crate::theme::SIGNAL
                    } else {
                        crate::theme::MUTED
                    };
                ui.label(RichText::new(fps_line).color(fps_color));
                if let Some(msg) = pace.busy_message() {
                    ui.add_space(6.0);
                    crate::theme::pill(ui, &msg, true);
                    let heavy = editor.sources.heaviest_sources(3);
                    if !heavy.is_empty() {
                        let list: Vec<String> = heavy
                            .into_iter()
                            .map(|(id, ms)| format!("{id} {ms:.1} ms"))
                            .collect();
                        ui.label(
                            RichText::new(format!("Heaviest sources: {}", list.join(", ")))
                                .small()
                                .color(crate::theme::LIVE),
                        );
                    }
                }
                ui.label(
                    RichText::new(match &editor.osc {
                        Some(s) => format!("OSC on {}", s.local_addr()),
                        None => "OSC off".into(),
                    })
                    .color(crate::theme::MUTED),
                );
                if editor.project.blackout {
                    crate::theme::pill(ui, "BLACKOUT", true);
                }
                steps::ambient::sound_toggle(ui, editor);
                if let Some(t) = editor.transport(editor.sources.time()) {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(steps::show::run_line(&t))
                            .size(18.0)
                            .family(crate::theme::strong_family())
                            .color(crate::theme::SIGNAL),
                    );
                    if let Some(song) = &t.song {
                        ui.label(RichText::new(song).color(crate::theme::MUTED));
                    }
                }
                if let Some(pill) = record.pill() {
                    crate::theme::pill(ui, &pill, true);
                    ui.label(
                        RichText::new("Recording · press R twice to stop")
                            .small()
                            .color(crate::theme::MUTED),
                    );
                }
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Locked · press Escape twice to leave")
                        .small()
                        .color(crate::theme::MUTED),
                );
                ui.add_space(12.0);
                ui.label(RichText::new(&editor.status).color(crate::theme::MUTED));
            });
        });
}

mod dialogs;
pub mod golive;
mod inspectors;
pub mod looks;
pub mod scan;
mod settings;
pub mod shell;
mod start;
pub mod steps;

pub use dialogs::dialogs;
pub use inspectors::inspector;
pub use settings::settings_window;
pub use start::start_page;
