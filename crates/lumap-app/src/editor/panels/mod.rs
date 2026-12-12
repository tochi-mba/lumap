//! The editor's panels: the shell (top bar, steps, coach line, toasts), the start page, the
//! settings window, the status bar, each step's panels, the inspector, the check before going
//! live, the dialogs and the show-mode screen.

use super::canvas::CanvasState;
use super::thumbs::Thumbnails;
use super::Editor;
use eframe::egui::{self, Color32, RichText};
use lumap_core::params::ParamValue;
use lumap_core::project::{SourceKind, TestPattern};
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
    /// Choose an `ffmpeg` executable.
    fn pick_ffmpeg(&mut self) -> Option<PathBuf> {
        None
    }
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
    fn pick_ffmpeg(&mut self) -> Option<PathBuf> {
        rfd::FileDialog::new().pick_file()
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
    /// New project while keeping current projectors, scans, and windows.
    pub new_keep_outputs: bool,
    /// Check position on a single scanned projector.
    pub check_placed_one: Option<String>,
    /// Show or clear a full-screen test pattern on a projector.
    pub test_pattern: Option<(String, Option<lumap_control::lab::Pattern>)>,
    /// Toggle keeping the camera open between photos.
    pub camera_hold_toggle: bool,
    /// Toggle marking the camera busy / held off.
    pub camera_busy_toggle: bool,
    /// Release camera hold from the floating camera pill (`Let it go`).
    pub camera_release_hold: bool,
    /// Release camera busy from the floating camera pill (`Release`).
    pub camera_release_busy: bool,
    /// Trigger a close-up scan covering this surface `(surface_id, slow)`.
    pub closeup_surface: Option<(String, bool)>,
    /// Trigger an outline check covering this surface.
    pub outline_check_surface: Option<String>,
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
    /// Update OSC LAN binding preference (`false` = `127.0.0.1` only).
    pub osc_lan: Option<bool>,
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
    /// Enable the unreached-shadow overlay on the canvas.
    pub show_unreached: bool,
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
    /// Toggle handle snapping from the status bar.
    pub toggle_snap: bool,
    /// Reset canvas zoom to fit from the status bar.
    pub reset_zoom: bool,
    /// Jump to Step 4 Control tab from the status bar.
    pub open_control_tab: bool,
    /// Clear active selection.
    pub clear_selection: bool,
    /// Rescan connected displays from the Welcome screen.
    pub rescan_displays: bool,
    /// Browse for an `ffmpeg` binary in Settings.
    pub browse_ffmpeg: bool,
    /// Browse for the recordings folder in Settings.
    pub browse_recordings: bool,
    /// Remove a path from the recent shows list.
    pub remove_recent: Option<PathBuf>,
    /// Open a local folder in the OS file explorer.
    pub open_folder: Option<PathBuf>,
    /// Open the Settings window (from status bar or Room Lamp panel).
    pub open_settings: bool,
    /// Open a projector window if currently closed.
    pub open_output: Option<String>,
    /// Open all projector windows (placing on free displays if needed), or close them if open.
    pub toggle_projectors: bool,
    /// Close the scan sheet (if open) and put a full-wall room effect live immediately.
    pub quick_room_effect: Option<lumap_core::project::RoomEffect>,
    /// Run the white/black projector footprint check against saved scans.
    pub check_placed: bool,
    /// Show playlist action (add/remove/reorder/play/skip/stop).
    pub playlist: Option<crate::editor::playlist::PlaylistAction>,
    /// Updated power & energy-saver preferences from Settings.
    pub power_settings: Option<crate::settings::PowerSettings>,
    /// Start a camera glare / stray-light check for this projector id.
    pub glare_check: Option<String>,
    /// One-click glare dim for this surface id.
    pub glare_dim: Option<String>,
    /// One-click glare mask `(projector, optional_surface_id, proj_norm_rect)`.
    pub glare_mask: Option<(String, Option<String>, [f64; 4])>,
    /// Re-run ambient frame linter across all ambient pieces.
    pub ambient_lint_all: bool,
    /// Moved-projector actions from `follow_wizard`: re-fit anchored pieces.
    pub follow_refit: bool,
    /// Open Redesign wizard dialog from the moved-projector banner.
    pub follow_open_wizard: bool,
    /// Dismiss moved-projector alert without changing geometry.
    pub follow_ignore: bool,
    /// Apply ranked Redesign proposals.
    pub follow_apply_redesign: bool,
    /// Leave alert/wizard note for AI lab redesign.
    pub follow_hand_to_lab: bool,
    /// Close Redesign wizard dialog (back to banner or dismiss).
    pub follow_close_wizard: bool,
    /// Toggle the dockable Assistant panel from Menu.
    pub assistant_toggle: bool,
    /// Open Assistant panel to review/fix this projector's scan.
    pub fix_scan_with_claude: Option<String>,
    /// Updated AI Assistant settings from Settings or the panel's photo-consent toggle.
    pub assistant_settings: Option<crate::settings::AssistantSettings>,
    /// Auto-open placed projector windows if none are open yet (e.g. when launching a game).
    pub open_placed_outputs: bool,
    /// Quick-launch Room Breaker from Welcome / Command Palette.
    pub quick_play_game: bool,
    /// Jump straight to Ambient setup (Step 4 -> Room).
    pub quick_open_ambient: bool,
    /// Jump straight to Setup and start a full room scan when projectors exist.
    pub quick_scan_room: bool,
    /// Apply a 1-click Ambient Room Preset and show it live.
    pub ambient_preset: Option<crate::editor::state::ambient::AmbientPreset>,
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
    /// Accept OSC from other LAN devices (`0.0.0.0`) rather than loopback only.
    pub osc_lan: bool,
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
    /// OSC address selected for Camera learn.
    pub cam_address: String,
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
    /// Pending autofocus for the "Save room spot" spot name field.
    pub mapping_focus_pending: bool,
    /// Surface id to jump back to when viewing a content source opened from Surface Inspector.
    pub return_to_surface: Option<String>,
    /// Active sub-tab in Step 4, Show.
    pub show_tab: steps::controllers::ShowTab,
    /// Whether the top coach strip has been collapsed/dismissed.
    pub coach_dismissed: bool,
    /// Global `Ctrl+K` command palette state.
    pub palette: command_palette::PaletteState,
    /// Armed touch unlock timestamp inside Show Mode.
    pub show_unlock_armed: Option<Instant>,
    /// Lab activity log, top-bar pill state, and editor Pause/Resume gate.
    pub lab: crate::editor::lab::activity::LabUiState,
    /// Multi-show playlist configuration and live playback state.
    pub playlist: lumap_core::playlist::PlaylistRunner,
    /// Mirror of `live.camera_hold` for toolbar / floating pill / camera card.
    pub camera_hold: Option<Instant>,
    /// Mirror of `live.camera_busy` for floating pill / camera card.
    pub camera_busy: bool,
    /// Daylight slow close-up checkbox toggle next to `"Look closer"`.
    pub closeup_slow: bool,
    /// Mirror of `editor.room_light` for Ambient room-light status display.
    pub room_light: Option<lumap_sources::room_light::RoomLightReading>,
    /// Latest glare / stray-light reports per projector id.
    pub glare_reports: std::collections::HashMap<String, lumap_vision::glare::GlareReport>,
    /// Mirror of `live.moved_alert` for the moved-projector banner and Redesign wizard.
    pub moved_alert: Option<crate::editor::follow::MovedAlert>,
    /// Multi-camera Add/Rename card UI state on Setup's Camera card.
    pub cameras_ui: steps::camera::CamerasUiState,
    /// Guided 1-camera walkaround mode state & 3D orbit room preview.
    pub walkaround: super::scan::walkaround::WalkaroundState,
    /// Guided 2nd-camera placement-by-light wizard state.
    pub place_by_light: scan::place_by_light::PlaceByLightState,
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
            osc_lan: false,
            thumbs: Thumbnails::default(),
            ffmpeg_ok: ffmpeg_tools.available(),
            ffmpeg_origin,
            ffmpeg_path: std::env::var("LUMAP_FFMPEG").unwrap_or_default(),
            cue_name: String::new(),
            cue_fade: 2.0,
            midi_port: String::new(),
            midi_ports: Vec::new(),
            midi_address: "/show/master".into(),
            cam_address: "/show/master".into(),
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
            mapping_focus_pending: false,
            return_to_surface: None,
            show_tab: steps::controllers::ShowTab::default(),
            coach_dismissed: false,
            palette: command_palette::PaletteState::default(),
            show_unlock_armed: None,
            lab: crate::editor::lab::activity::LabUiState::default(),
            playlist: lumap_core::playlist::PlaylistRunner::default(),
            camera_hold: None,
            camera_busy: false,
            closeup_slow: false,
            room_light: None,
            glare_reports: std::collections::HashMap::new(),
            moved_alert: None,
            cameras_ui: steps::camera::CamerasUiState::default(),
            walkaround: super::scan::walkaround::WalkaroundState::default(),
            place_by_light: scan::place_by_light::PlaceByLightState::default(),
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
        self.mapping_focus_pending = true;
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

/// Commits a coalesced drag or non-drag change to undo history once interaction settles.
pub(in crate::editor::panels) fn finish_drag(editor: &mut Editor, r: &egui::Response) {
    if r.drag_stopped() || r.lost_focus() || (r.changed() && !r.dragged()) {
        editor.commit();
    }
}

/// Renders a live-updating source edit from `r`: applies immediately without pushing extra
/// undo steps while dragging, and commits once on release/focus-loss/click.
pub(in crate::editor::panels) fn apply_source_drag(
    editor: &mut Editor,
    id: &str,
    r: &egui::Response,
    f: impl FnOnce(&mut SourceKind),
) {
    if r.changed() {
        editor.edit_source_live(id, false, f);
    }
    finish_drag(editor, r);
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
        let live_allowed = editor.show_mode
            && matches!(
                address,
                "/show/master" | "/ambient/level" | "/ambient/sound_level"
            );
        if live_allowed {
            if let Ok(addr) = lumap_core::params::ParamAddress::parse(address) {
                let patch = lumap_core::params::ParamPatch {
                    address: addr,
                    value: ParamValue::Number(v),
                };
                editor.handle_control(&patch, editor.sources.time());
            }
        } else {
            editor.set_param(address, ParamValue::Number(v));
        }
    }
    finish_drag(editor, &r);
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

pub use show_mode::show_mode_screen;
pub(super) use status_bar::update_banner;
pub use status_bar::{status_bar, StatusBarCtx};

fn describe(kind: &SourceKind) -> String {
    match kind {
        SourceKind::TestPattern { pattern } => match pattern {
            TestPattern::Grid => "grid test pattern".to_string(),
            TestPattern::Bars => "colour bars test pattern".to_string(),
            TestPattern::Checker => "checker test pattern".to_string(),
            TestPattern::Ramp => "grey ramp test pattern".to_string(),
        },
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
        SourceKind::Generator { pattern, .. } => format!("{} generator", pattern.label()),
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
        SourceKind::Pet(pet) => format!("Mote pet ({})", pet.pose.label()),
        SourceKind::Illusion(il) => format!("3D illusion ({})", il.shape.label()),
        SourceKind::Widget(w) => format!("{} widget", w.kind.label()),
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
    let w = width.min(ui.available_width().max(40.0));
    let r = ui.add(
        egui::TextEdit::singleline(&mut text)
            .desired_width(w)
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
        let w = (ui.available_width() - 8.0).clamp(80.0, 220.0);
        let r = ui
            .add(egui::TextEdit::singleline(&mut text).desired_width(w))
            .labelled_by(label.id);
        if r.changed() {
            state.rename = Some((id.to_string(), text.clone()));
        }
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (enter || (r.lost_focus() && editing)) && text != id {
            let clean: String = text.split_whitespace().collect::<Vec<_>>().join("-");
            if clean != id {
                match editor.rename(id, &clean) {
                    Ok(()) => {
                        state.error = None;
                        renamed = true;
                    }
                    Err(e) => state.error = Some(e),
                }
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
            ("Ctrl+K", "Command palette (jump to anything)"),
            ("1 / 2 / 3 / 4", "Setup / Map / Content / Show"),
            ("Ctrl+Z", "Undo"),
            ("Ctrl+Y / Ctrl+Shift+Z", "Redo"),
            ("Ctrl+N / Ctrl+O", "New / open show"),
            ("Ctrl+S / Ctrl+Shift+S", "Save / save as"),
            ("B", "Blackout"),
            ("A", "Show or hide the ambient scene"),
            ("M", "Ambient sound on and off"),
            ("R", "Record the show (twice to stop when live)"),
            ("? / F1", "This list"),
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
            ("Delete / Backspace", "Delete the selection"),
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
    (
        "Built-in game mode",
        &[
            ("Left / Right or A / D", "Move paddle / ship"),
            ("Space", "Launch ball / fire"),
            ("R", "Restart game"),
            ("Escape", "Stop game"),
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

pub mod assistant;
pub mod command_palette;
pub mod follow_wizard;
pub mod golive;
mod inspectors;
mod lab_pill;
pub mod lab_progress;
pub mod looks;
pub mod scan;
mod settings;
pub mod shell;
mod start;
pub mod steps;

pub use dialogs::dialogs;
pub use inspectors::inspector;
pub use settings::settings_window;
pub use start::{start_page, StartPageCtx};

mod dialogs;
mod show_mode;
mod status_bar;

#[cfg(test)]
mod shortcuts_tests {
    use super::SHORTCUTS;

    #[test]
    fn shortcuts_help_lists_all_required_keys() {
        let joined: Vec<&str> = SHORTCUTS
            .iter()
            .flat_map(|(_, items)| items.iter().map(|(k, _)| *k))
            .collect();
        for required in ["A", "F1", "Backspace", "Ctrl+Shift+S", "Ctrl+Shift+Z"] {
            assert!(
                joined.iter().any(|k| k.contains(required)),
                "SHORTCUTS help is missing {required}: {joined:?}"
            );
        }
    }
}
