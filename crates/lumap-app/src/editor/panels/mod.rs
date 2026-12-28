//! The editor's panels: the shell (top bar, steps, coach line, toasts), the start page, the
//! settings window, the status bar, each step's panels, the inspector, the check before going
//! live, the dialogs and the show-mode screen.

use super::thumbs::Thumbnails;
use super::Editor;
use eframe::egui::{self};
use lumap_core::params::ParamValue;
use lumap_core::project::SourceKind;
use std::path::PathBuf;
use std::time::Instant;

mod choices;
pub use choices::{LiveCloseAnswer, PendingChoice};
mod dialogs_io;
#[cfg(test)]
pub use dialogs_io::FakeDialogs;
pub use dialogs_io::{FileDialogs, NativeDialogs};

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
    /// *Put it back*: the bumped projectors' pictures back on the room (`put_back.rs`).
    pub put_back: bool,
    /// *Re-align*: the same, now or not at all; *Scan again* is offered when it cannot tell.
    pub realign: bool,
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
    /// Add media through the dialog.
    pub add_media: bool,
    /// Add an image-sequence folder through the dialog.
    pub add_folder: bool,
    /// Put what was copied in another program on the selected surface.
    pub paste: bool,
    /// Add songs to the show's music through the dialog.
    pub add_songs: bool,
    /// Create outputs for the detected monitors.
    pub create_outputs: bool,
    /// Start a new show with one projector on each display besides the editor's.
    pub new_for_displays: bool,
    /// The unsaved-changes prompt response.
    pub resolve_pending: Option<PendingChoice>,
    /// Show (true) or skip (false) the start page when lumap opens.
    pub start_page: Option<bool>,
    /// Allow closing immediately while a live show is running (Settings switch).
    pub allow_close_during_show: Option<bool>,
    /// User answer from the "A show is running" close confirmation modal.
    pub live_close_answer: Option<LiveCloseAnswer>,
    /// Leave the start page for the editor.
    pub leave_home: bool,
    /// Begin first light, or go on with the one that was closed in the middle.
    pub first_light: bool,
    /// New ffmpeg path to remember and use.
    pub ffmpeg_path: Option<String>,
    /// MIDI input port to open (empty closes it).
    pub midi_port: Option<String>,
    /// OSC feedback target `host:port` (empty disables).
    pub feedback: Option<String>,
    /// Phone remote port (0 stops it).
    pub remote_port: Option<u16>,
    /// Rotate one phone remote role's link token (**End this link**).
    pub rotate_remote_role: Option<lumap_control::web::RemoteRole>,
    /// Network address for phone remote links (empty lets lumap pick).
    pub remote_host: Option<String>,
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
    /// Walkaround spot id waiting for its scan to finish.
    pub scan_spot: Option<String>,
    /// Start a scan, drift check or re-align (of one projector, or of all).
    pub scan: Option<(crate::editor::scan::Kind, Option<String>)>,
    /// That scan is careful (slower, for daylight), whatever the checkbox says.
    pub scan_careful: bool,
    /// Read a scan's kept photos again, or delete them.
    pub tape: Option<scan::tape_ui::Ask>,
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
    /// Go to the Library to put something on the surfaces a scan was mapped to.
    pub dress_mapped: bool,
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
    /// Check the camera before each scan, or not (the setting).
    pub prove_camera: Option<bool>,
    /// Set the camera for each scan, or not (the setting).
    pub set_camera_for_scan: Option<bool>,
    /// Check whether the camera opened by this key sees the projectors.
    pub check_sees: Option<String>,
    /// What the camera opened by this key is meant to look at.
    pub looks_at: Option<(String, lumap_core::project::LooksAt)>,
    /// The answer to the window about what the camera sees.
    pub sees_answer: Option<steps::sees::SeesAnswer>,
    /// Save current projector/surface calibration as a named room spot `(name, note, include_scans)`.
    pub save_mapping: Option<(String, String, bool)>,
    /// Apply a saved or imported `.lumap-map.toml` onto the current show.
    pub apply_mapping: Option<PathBuf>,
    /// Start a new show pre-mapped from a saved `.lumap-map.toml` spot.
    pub start_from_mapping: Option<PathBuf>,
    /// Ask whether to delete a saved spot from the user library, by slug.
    pub delete_mapping: Option<String>,
    /// Delete this saved spot: the person said so.
    pub delete_room: Option<crate::mappings::SavedMapping>,
    /// Bring back the saved spot deleted last.
    pub bring_back_room: bool,
    /// List the show's unused scans, or move the ones the person agreed to.
    pub unused_scans: Option<unused_scans::Do>,
    /// List the show's earlier versions, put one back or undo that.
    pub versions: Option<versions::Do>,
    /// What to do with a show a newer lumap made, instead of saving over it.
    pub newer_file: Option<newer_file::Answer>,
    /// Export current mapping via a file dialog.
    pub export_mapping: bool,
    /// Import a mapping file via a file dialog onto the current show.
    pub import_mapping: bool,
    /// Export the Complete Game Kit with these packs (asks for a folder).
    pub export_game_kit: Option<lumap_session::stage_kit::KitPacks>,
    /// Pick an uploaded face image for the AI Companion.
    pub pick_companion_avatar: bool,
    /// Export the standardized `lumap.companion.v1` SDK bundle.
    pub export_companion_sdk: bool,
    /// Pick an image for this part of the companion's animated face.
    pub pick_companion_rig: Option<steps::companion_rig_ui::RigSlot>,
    /// Open (`Some(true)`) or close the companion's push-to-talk microphone.
    pub companion_push_to_talk: Option<bool>,
    /// Start (`Some(true)`) or cancel (`Some(false)`) controller lightbar location scan.
    pub locate_controller: Option<bool>,
    /// Locate one lamp alone, by the controller's id.
    pub locate_lamp: Option<String>,
    /// Put the lamps in their places by hand, one after another.
    pub place_lamps: bool,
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
    /// Show this room effect on the wall without putting it in the show, or take it off again.
    pub try_effect: Option<lumap_core::project::RoomEffect>,
    /// Test the walkaround spot the camera stands in (`Some(true)`), or stop the test.
    pub spot_test: Option<bool>,
    /// Run the white/black projector footprint check against saved scans.
    pub check_placed: bool,
    /// Setlist action (add/remove/reorder/play/skip/stop).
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
    /// The light notice was answered: its projector is being scanned again.
    pub light_scan_again: bool,
    /// The light notice was answered: what is in the light stays there.
    pub light_stays: bool,
    /// Moved-projector bar's *Put it back*: two photos, and its projector's picture back on
    /// the room (`put_back.rs`).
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
    /// Save a Claude API key into the OS password store.
    pub claude_key_save: Option<String>,
    /// Test a Claude API key (empty string tests the stored or environment key).
    pub claude_key_test: Option<String>,
    /// Delete the stored Claude API key from the OS password store.
    pub claude_key_forget: bool,
    /// Auto-open placed projector windows if none are open yet (e.g. when launching a game).
    pub open_placed_outputs: bool,
    /// `open_path` is last night's show: open it and put last night back.
    pub continue_last_night: bool,
    /// Quick-launch Room Breaker from Welcome / Command Palette.
    pub quick_play_game: bool,
    /// Jump straight to Ambient setup (Step 4 -> Room).
    pub quick_open_ambient: bool,
    /// Jump straight to Setup and start a full room scan when projectors exist.
    pub quick_scan_room: bool,
    /// Open Stage view inside the Rig workspace from the Output Status popover.
    pub open_stage_view: bool,
    /// Apply a 1-click Ambient Room Preset and show it live.
    pub ambient_preset: Option<crate::editor::state::ambient::AmbientPreset>,
    /// Switch Starter vs Studio disclosure mode (persists to settings).
    pub set_ui_mode: Option<crate::settings::UiMode>,
    /// How large the editor's text is from now on.
    pub set_text_size: Option<crate::settings::TextSize>,
    /// Density and animation preferences are independent of the show.
    pub appearance: Option<(bool, bool)>,
    /// Start a blank room from the Welcome screen (leaving Home once pending resolves).
    pub new_blank: bool,
    /// Load the 1-projector or 2-projector demo project from the Welcome screen.
    pub load_demo: Option<usize>,
    /// Relink a file-backed source (`Image`, `Video`, `Sequence`) via a file/folder picker.
    pub relink_source: Option<String>,
    /// Browse a local folder (`true`) or text file (`false`) for a `Widget` source id.
    pub browse_widget_path: Option<(String, bool)>,
    /// Open Room Calibration Studio on a specific track (`QuickScan` or `Verify`).
    pub open_calibration_studio: Option<scan::StudioTab>,
    /// Run opt-in close-up sharpening across all unsure spots in ready scans.
    pub closer_unsure: bool,
    /// Fallback from camera errors: close scan studio and switch to manual 4-corner pin.
    pub manual_corner_pin: bool,
    /// Toggle the Offline Simulated Wall Mini-Window (`Ctrl+Shift+M` or Top Bar `"Wall Sim"`).
    pub toggle_wall_sim: bool,
    /// Open (`Some(true)`) or close (`Some(false)`) the Simulated Wall Mini-Window.
    pub open_wall_sim: Option<bool>,
    /// Switch Simulated Wall Mini-Window composite mode.
    pub wall_sim_mode: Option<crate::settings::WallSimModeSetting>,
    /// Toggle Embedded `PiP` <-> Detached OS Window host for Simulated Wall Mini-Window.
    pub wall_sim_toggle_host: bool,
    /// Switch Simulated Wall Mini-Window to `AllProjectors(MainCamera)` view and open it.
    pub wall_sim_all_projectors: bool,
    /// Dismiss the unplugged-projector Wall Sim prompt pill for the active project.
    pub dismiss_wall_sim_prompt: bool,
    /// Capture a camera proof sheet across cues ("Show me how it looks").
    pub proof_sheet: bool,
    /// Apply a fix action from the proof sheet.
    pub proof_apply_fix: Option<lumap_control::lab::Action>,
    /// Dismiss the latest proof sheet card.
    pub proof_dismiss: bool,
    /// *Party now*: ask what the room dances to.
    pub party: bool,
}

/// Active sub-tab in the unified Surface Inspector (`Content` | `Transform` | `Masks & Pins`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SurfaceTab {
    /// Source selection, inline transport, shared-source indicator, and all source parameters.
    #[default]
    Content,
    /// Visibility, opacity, level, blend, layer order, warp, crop, align, and precise controls.
    Transform,
    /// Cut-out masks and named surface pins.
    MasksPins,
}

/// Active sub-tab in the left rail of the Design workspace.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DesignTab {
    /// Surface layers, groups, masks, and alignment overlays.
    #[default]
    Surfaces,
    /// Media, looks, generators, and room-aware presets library.
    Library,
}

/// Active sub-tab in the left rail of the Perform workspace.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PerformTab {
    /// Show cue list, soundtrack, and recording controls.
    #[default]
    Cues,
    /// Persistent hierarchical Scene Outliner for live tweaking.
    Layers,
}

/// Transient UI state for the panels.
#[allow(clippy::struct_excessive_bools)]
pub struct PanelState {
    /// File dialogs (native, or scripted in tests).
    pub dialogs: Box<dyn FileDialogs>,
    pub(super) choosing: Option<super::chooser::PendingFile>,
    /// The start page is up instead of the editor.
    pub home: bool,
    /// Active top-level workspace (`Rig | Design | Ambient | Interactive | Perform`).
    pub workspace: shell::Workspace,
    /// Sub-tab inside `Workspace::Design`'s unified left rail.
    pub design_tab: DesignTab,
    /// What somebody wanted before a step that was missing, offered again when it is done.
    pub missing: Option<missing::Waiting>,
    /// First light, the guided first run, while its pages are up.
    pub first_light: Option<Box<first_light::Run>>,
    /// Hidden Design rails. Other workspaces keep their own panels.
    pub hide_library_rail: bool,
    /// Hide the properties rail without losing selection or panel width.
    pub hide_inspector: bool,
    /// Start a fresh pair of resizable Design rails on layout reset.
    pub layout_revision: u32,
    /// Prefer the right rail when the viewport has room for only one.
    pub compact_inspector: bool,
    /// Surface to scroll into view on the next outliner frame.
    pub reveal_layer: Option<String>,
    /// Sub-tab inside `Workspace::Perform`'s left rail.
    pub perform_tab: PerformTab,
    /// Active tab inside the right-hand Surface Inspector.
    pub surface_tab: SurfaceTab,
    /// Additive disclosure mode (`Starter` hides low-frequency tuning; `Studio` expands it).
    pub ui_mode: crate::settings::UiMode,
    /// Ableton-style hover explanation shown in the status bar Info View for this frame.
    pub info_hint: Option<String>,
    /// The Settings window is open.
    pub settings_open: bool,
    /// Messages in the corner.
    pub toasts: Vec<shell::Toast>,
    /// Help, Save a report, while it is being saved on its thread.
    pub report: Option<crate::editor::flight::ReportJob>,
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
    /// The Complete Game Kit dialog is open, with the packs ticked in it.
    pub game_kit: Option<lumap_session::stage_kit::KitPacks>,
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
    /// When the MIDI ports were last listed (`None`: never, so the list says nothing yet).
    pub midi_ports_at: Option<Instant>,
    /// How the MIDI ports are listed: the system's, or a scripted list in tests.
    pub midi_lister: fn() -> Vec<String>,
    /// A list of the MIDI ports being fetched on another thread, if one is.
    pub midi_listing: Option<std::sync::mpsc::Receiver<Vec<String>>>,
    /// The open controller a list of ports did not have: pulled out, and opened again by
    /// itself when a later list has it back.
    pub midi_gone: Option<String>,
    /// Address typed into the MIDI learn box.
    pub midi_address: String,
    /// The fader range the next learned control gets: its lowest and highest value.
    pub midi_range: (f64, f64),
    /// Scenes of a made show whose hits are listed under them, by cue id.
    pub open_scenes: std::collections::BTreeSet<String>,
    /// OSC address selected for Camera learn.
    pub cam_address: String,
    /// OSC feedback field.
    pub feedback_target: String,
    /// Phone remote port field.
    pub remote_port: u16,
    /// Update mode shown in the show inspector.
    pub update_mode: crate::update::flow::Mode,
    /// The Content step's library.
    pub library: steps::content::LibraryState,
    /// The scan sheet is up.
    pub scan_sheet: bool,
    /// Scans are careful (slower, for daylight) whatever the room.
    pub scan_careful: bool,
    /// Whether the next scan keeps its photos, and what is kept.
    pub tapes: scan::tape_ui::Tapes,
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
    /// The same from the desk's own camera, while somebody draws there.
    pub desk_seen: Option<crate::editor::vision::Seen>,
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
    /// Map, Content and the command palette list a made show's own layers and looks too
    /// (they are hidden by default: the made show's cues drive them).
    pub show_made: bool,
    /// The live cue the running order last scrolled to.
    pub cue_scrolled: Option<usize>,
    /// The recorder, as the panels show it.
    pub record: crate::editor::record::View,
    /// Which shows are recorded without being asked to.
    pub record_policy: crate::settings::RecordPolicy,
    /// Another policy was just chosen.
    pub record_policy_set: Option<crate::settings::RecordPolicy>,
    /// The recording card's other cameras, sync flash and card pulls.
    pub record_card: steps::record::Card,
    /// The takes browser and the beat cut.
    pub cut: steps::record_cut::CutPanel,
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
    /// Whether the top-bar Output Status Pill & Monitor Picker popover is open.
    pub output_popover_open: bool,
    /// The saved room the person is asked about before it is deleted.
    pub ask_delete_room: Option<crate::mappings::SavedMapping>,
    /// The window about the show's unused scans, while it is open.
    pub unused_scans: Option<unused_scans::Ask>,
    /// The window with the show's earlier versions, while it is open.
    pub versions: Option<versions::Open>,
    /// The question before a show made with a newer lumap is saved over.
    pub newer_file: Option<newer_file::Ask>,
    /// The saved room deleted last in this session, which can be brought back.
    pub deleted_room: Option<crate::mappings::SavedMapping>,
    /// Leave the Welcome screen after the current Unsaved Changes prompt resolves.
    pub leave_home_after_pending: bool,
    /// Multi-show playlist configuration and live playback state.
    pub playlist: lumap_core::playlist::PlaylistRunner,
    /// The setlist saved or opened last ("Open last setlist").
    pub last_setlist: crate::editor::setlist::LastSetlist,
    /// Mirror of `live.camera_hold` for toolbar / floating pill / camera card.
    pub camera_hold: Option<Instant>,
    /// Mirror of `live.camera_busy` for floating pill / camera card.
    pub camera_busy: bool,
    /// Which cameras are on and what for: what the mark "Camera on" says.
    pub camera_use: crate::editor::camera_use::CameraUse,
    /// The check of what the cameras see.
    pub sees: steps::sees::SeesUi,
    /// Daylight slow close-up checkbox toggle next to `"Look closer"`.
    pub closeup_slow: bool,
    /// Mirror of `editor.room_light` for Ambient room-light status display.
    pub room_light: Option<lumap_sources::room_light::RoomLightReading>,
    /// Latest glare / stray-light reports per projector id.
    pub glare_reports: std::collections::HashMap<String, lumap_vision::glare::GlareReport>,
    /// Mirror of `live.light_notice`: something stays in a projector's light.
    pub light_notice: Option<crate::editor::follow::LightNotice>,
    /// Mirror of `live.moved_alert` for the moved-projector banner and Redesign wizard.
    pub moved_alert: Option<crate::editor::follow::MovedAlert>,
    /// A finished scan waits for its review until the show is over.
    pub scan_waits: bool,
    /// Multi-camera Add/Rename card UI state on Setup's Camera card.
    pub cameras_ui: steps::camera::CamerasUiState,
    /// Guided 1-camera walkaround mode state & 3D orbit room preview.
    pub walkaround: super::scan::walkaround::WalkaroundState,
    /// The room's depth, worked out from two walkaround spots.
    pub walk_depth: scan::WalkDepth,
    /// Guided 2nd-camera placement-by-light wizard state.
    pub place_by_light: scan::place_by_light::PlaceByLightState,
    /// Mirror of `wall_sim.open` for Top Bar pill, Show Mode deck, and popover labels.
    pub wall_sim_open: bool,
    /// True when an unplugged projector should show the Simulated Wall prompt bar.
    pub wall_sim_prompt: bool,
    /// True when a live show or cue is running (pauses speaker knock calibration).
    pub live_show_active: bool,
    /// True when Focus or Night Quiet hours are active (pauses speaker knock calibration).
    pub quiet_hours_active: bool,
    /// Active ambient sound ceiling (`0..=1`) used to keep speaker knocks gentle.
    pub ambient_sound_level: f32,
    /// Latest proof sheet summary and image for Perform.
    pub proof_summary: Option<crate::editor::lab::proof::ProofSummary>,
    /// Cached texture for the latest proof sheet image `(sheet_path, texture)`.
    pub proof_tex: Option<(String, egui::TextureHandle)>,
    /// Masked draft typed into Settings -> Companion / AI -> Claude key.
    pub claude_key_draft: String,
    /// Whether a Claude key is stored in the OS password store (`None` while loading).
    pub claude_key_stored: Option<bool>,
    /// True when `ANTHROPIC_API_KEY` is present in the environment.
    pub claude_key_env: bool,
    /// True while a Claude key test request is in flight.
    pub claude_key_testing: bool,
    /// Result banner `(ok, message)` for the Claude key field.
    pub claude_key_status: Option<(bool, String)>,
    /// Background OS password store / key test receiver.
    pub claude_key_job: Option<std::sync::mpsc::Receiver<settings::settings_claude::ClaudeKeyJob>>,
    /// Today's Claude spend mirrored from `LiveState.assistant` for Settings display.
    pub companion_today_usd: f64,
    /// The live-show close confirmation modal is open.
    pub live_close_open: bool,
    /// Checkbox state in the live-show close confirmation modal.
    pub live_close_dont_ask: bool,
    /// State of the "It looks wrong" diagnostic helper window.
    pub looks_wrong: looks_wrong::LooksWrongState,
    /// The "Try your hands" window, and what the camera sees of a hand.
    pub try_hand: steps::try_hand::TryHand,
    /// The games' moving pictures, and which game Play starts.
    pub films: steps::game_films::Films,
}

impl Default for PanelState {
    #[allow(clippy::too_many_lines)]
    fn default() -> Self {
        let (ffmpeg_tools, ffmpeg_origin) = lumap_sources::video::Tools::discover();
        let saved_mappings = crate::mappings::mappings_dir()
            .map(|d| crate::mappings::list_in(&d))
            .unwrap_or_default();
        Self {
            dialogs: Box::new(NativeDialogs),
            choosing: None,
            home: false,
            workspace: shell::Workspace::default(),
            design_tab: DesignTab::default(),
            missing: None,
            first_light: None,
            hide_library_rail: false,
            hide_inspector: false,
            layout_revision: 0,
            compact_inspector: false,
            reveal_layer: None,
            perform_tab: PerformTab::default(),
            surface_tab: SurfaceTab::default(),
            ui_mode: crate::settings::UiMode::default(),
            info_hint: None,
            settings_open: false,
            toasts: Vec::new(),
            report: None,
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
            game_kit: None,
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
            midi_ports_at: None,
            midi_lister: || lumap_control::midi::ports().unwrap_or_default(),
            midi_listing: None,
            midi_gone: None,
            midi_address: "/show/master".into(),
            midi_range: (0.0, 1.0),
            open_scenes: std::collections::BTreeSet::new(),
            cam_address: "/show/master".into(),
            feedback_target: String::new(),
            remote_port: 8080,
            update_mode: crate::update::flow::Mode::default(),
            library: steps::content::LibraryState::default(),
            films: steps::game_films::Films::default(),
            scan_sheet: false,
            scan_careful: false,
            tapes: scan::tape_ui::Tapes::default(),
            locate_after_scan: true,
            camera_preview: false,
            camera_tex: None,
            want_camera: false,
            camera_frame: None,
            seen: None,
            desk_seen: None,
            camera_meters: false,
            zone_drag: None,
            scan_ui: scan::ScanUi::default(),
            song: None,
            show_minutes: 10.0,
            show_to_music: true,
            show_hits: false,
            show_made: false,
            cue_scrolled: None,
            record: crate::editor::record::View::default(),
            record_policy: crate::settings::RecordPolicy::default(),
            record_policy_set: None,
            record_card: steps::record::Card::default(),
            cut: steps::record_cut::CutPanel::default(),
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
            show_tab: steps::controllers::ShowTab::default(),
            coach_dismissed: false,
            palette: command_palette::PaletteState::default(),
            show_unlock_armed: None,
            lab: crate::editor::lab::activity::LabUiState::default(),
            output_popover_open: false,
            ask_delete_room: None,
            unused_scans: None,
            versions: None,
            newer_file: None,
            deleted_room: None,
            leave_home_after_pending: false,
            playlist: lumap_core::playlist::PlaylistRunner::default(),
            last_setlist: crate::editor::setlist::LastSetlist::default(),
            camera_hold: None,
            camera_busy: false,
            camera_use: crate::editor::camera_use::CameraUse::default(),
            sees: steps::sees::SeesUi::default(),
            closeup_slow: false,
            room_light: None,
            glare_reports: std::collections::HashMap::new(),
            light_notice: None,
            moved_alert: None,
            scan_waits: false,
            cameras_ui: steps::camera::CamerasUiState::default(),
            walkaround: super::scan::walkaround::WalkaroundState::default(),
            walk_depth: scan::WalkDepth::default(),
            place_by_light: scan::place_by_light::PlaceByLightState::default(),
            wall_sim_open: false,
            wall_sim_prompt: false,
            live_show_active: false,
            quiet_hours_active: false,
            ambient_sound_level: 0.55,
            proof_summary: None,
            proof_tex: None,
            claude_key_draft: String::new(),
            claude_key_stored: None,
            claude_key_env: lumap_session::state::companion_tell::anthropic_key_set(),
            claude_key_testing: false,
            claude_key_status: None,
            claude_key_job: None,
            companion_today_usd: 0.0,
            live_close_open: false,
            live_close_dont_ask: false,
            looks_wrong: looks_wrong::LooksWrongState::default(),
            try_hand: steps::try_hand::TryHand::default(),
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
            .field("workspace", &self.workspace)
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
    if param_menu::moved(r) {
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
    let span = Some((*range.start(), *range.end()));
    let r = if label == "Blend gamma" {
        // The numeric field and slider are separate accessibility nodes.
        ui.horizontal(|ui| {
            let slider = ui.add(
                egui::Slider::new(&mut v, range.clone())
                    .show_value(false)
                    .text(label),
            );
            let value = ui.add(egui::DragValue::new(&mut v).range(range).speed(0.01));
            value
                .ctx
                .accesskit_node_builder(value.id, |node| node.set_label(label));
            with_term_description(slider, label).union(with_term_description(value, label))
        })
        .inner
    } else {
        with_term_description(ui.add(egui::Slider::new(&mut v, range).text(label)), label)
    };
    param_menu::param_menu(&r, editor, address, span, param_menu::plain);
    if param_menu::moved(&r) {
        let live_allowed = editor.show_mode
            && matches!(
                address,
                "/show/master" | "/music/volume" | "/ambient/level" | "/ambient/sound_level"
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
    let r = with_term_description(ui.checkbox(&mut v, label), label);
    if r.changed() {
        editor.set_param(address, ParamValue::Bool(v));
        editor.commit();
    }
    param_menu::param_menu(&r, editor, address, None, param_menu::plain);
}

pub use show_mode::{live_lock_screen, LiveCtx};
pub(super) use status_bar::update_banner;
pub use status_bar::{status_bar, StatusBarCtx};

mod widgets;
pub(in crate::editor::panels) use widgets::{describe, draft_area, draft_field, rename_box};
#[allow(unused_imports)]
pub(in crate::editor) use widgets::{
    term_description, term_label, term_rich_label, with_term_description, with_term_extra,
};
pub use widgets::{KEYS_WHILE_TYPING, SHORTCUTS};

/// Render a collapsible Studio-only tuning section (`Starter` hides or collapses low-frequency controls,
/// `Studio` opens it inline by default). Users can still toggle the section manually in either mode.
pub(in crate::editor::panels) fn studio_section(
    ui: &mut egui::Ui,
    id: &str,
    title: &str,
    ui_mode: crate::settings::UiMode,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let default_open = ui_mode.is_studio();
    let r = egui::CollapsingHeader::new(
        egui::RichText::new(title)
            .size(11.0)
            .color(crate::theme::MUTED),
    )
    .id_salt(("studio-sec", id, ui_mode.is_studio()))
    .default_open(default_open)
    .show(ui, add_contents);
    r.header_response
        .on_hover_text("Expanded automatically in Studio mode");
}

/// Records an Ableton-style hover explanation into `info_hint` when `response` is hovered.
pub(in crate::editor::panels) fn hint_on_hover(
    info_hint: &mut Option<String>,
    response: &egui::Response,
    text: impl Into<String>,
) {
    if response.hovered() || response.has_focus() {
        *info_hint = Some(text.into());
    }
}

/// Small `"MIDI"` learn button that arms MIDI learn for `address` when clicked.
pub(in crate::editor::panels) fn midi_learn_button(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    address: &str,
    mode: lumap_core::midimap::MidiMode,
) {
    let armed = editor
        .midi_learn
        .as_ref()
        .is_some_and(|(a, _)| a == address);
    let r = ui
        .add(crate::theme::Switch::toggle(
            armed,
            if armed { "MIDI…" } else { "MIDI" },
        ))
        .on_hover_text(format!("Click, then move a MIDI control to map {address}"));
    r.widget_info(move || {
        egui::WidgetInfo::labeled(
            egui::accesskit::Role::Button,
            true,
            format!("MIDI learn {address}"),
        )
    });
    if r.clicked() {
        editor.arm_midi_learn(address, mode);
    }
}

pub mod assistant;
pub mod camera_pill;
pub mod command_palette;
pub mod first_light;
pub mod follow_wizard;
pub mod golive;
mod inspectors;
mod lab_pill;
pub mod lab_progress;
pub mod looks;
pub mod looks_wrong;
pub mod missing;
pub mod output_pill;
pub mod param_menu;
pub mod scan;
pub(crate) mod settings;
pub mod shell;
mod shell_chrome;
mod source_settings;
pub(crate) mod start;
pub mod steps;

pub use dialogs::dialogs;
pub use inspectors::inspector;
pub use settings::settings_window;
pub use start::{start_page, StartPageCtx};

pub mod confirm_delete;
pub mod delete_room;
pub mod dialogs;
pub mod file_sheet;
pub mod newer_file;
pub mod show_mode;
mod status_bar;
pub mod unused_scans;
pub mod versions;
