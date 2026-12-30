//! Single-source-of-truth Help topic resolution backed by `docs/terms.json`, plus projector-safe
//! opening (installed local HTML beside the executable, online fallback, disabled under LIVE LOCK,
//! and a Copy link + QR sheet while any projector window is open).

use crate::editor::panels::shell::Workspace;
use crate::editor::Editor;
use eframe::egui::{self, Color32, RichText};
use std::path::{Path, PathBuf};

pub use lumap_core::terms::DOCS_SITE_ROOT;
/// Main documentation entry page (`docs/nav.json`).
pub const DOCUMENTATION_TARGET: &str = "get-started/window.md";
/// Where a new person starts: the guide's page for **Light up my wall**.
pub const FIRST_SHOW_TARGET: &str = crate::editor::panels::first_light::GUIDE;
/// Troubleshooting reference page (`docs/reference/troubleshooting.md`).
pub const TROUBLESHOOTING_TARGET: &str = "reference/troubleshooting.md";
/// Explanation shown when help links are disabled under LIVE LOCK (`show_mode`).
pub const DISABLED_IN_SHOW_MODE: &str =
    "Help links are disabled while the show is live so a browser window cannot open over a projector.";
/// Note pointing to newer online docs when local HTML docs are bundled.
pub const NEWER_DOCS_ONLINE: &str = "newer docs online";

/// One glossary / help entry of `docs/terms.json` (read once, in `lumap-core`).
pub use lumap_core::terms::Term as TermEntry;

/// Looks up a term entry in `docs/terms.json` by `name` or `also` (case-insensitive).
#[must_use]
pub fn lookup_term(query: &str) -> Option<&'static TermEntry> {
    lumap_core::terms::lookup(query)
}

/// Resolves a term's `goes_to` target directly from `docs/terms.json`.
#[must_use]
pub fn goes_to(term: &str) -> Option<&'static str> {
    lookup_term(term).map(|t| t.goes_to.as_str())
}

/// Returns the plain-English summary (`says`) for `term` from `docs/terms.json`.
#[must_use]
pub fn summary(term: &str) -> Option<&'static str> {
    lookup_term(term).map(|t| t.says.as_str())
}

/// Help targets for the key cards users get stuck on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardHelp {
    /// Rig: Edge blending.
    EdgeBlending,
    /// Rig: Scan the room.
    ScanTheRoom,
    /// Rig: Camera card.
    CameraCard,
    /// Rig: Phone as the camera.
    PhoneCamera,
    /// Perform: MIDI learn.
    Midi,
    /// Perform: OSC.
    Osc,
    /// Perform / Interactive: Phone remote.
    PhoneRemote,
    /// Perform: Show maker.
    ShowMaker,
    /// Ambient: Automations.
    Automations,
    /// Perform / Home: Party now.
    #[allow(
        dead_code,
        reason = "registered for newcomer-reaches-first-light card help link"
    )]
    PartyNow,
    /// Perform: Song strip on Beat & energy.
    #[allow(
        dead_code,
        reason = "registered for newcomer-reaches-first-light card help link"
    )]
    SongStrip,
    /// Design: Fit all to scan.
    #[allow(
        dead_code,
        reason = "registered for newcomer-reaches-first-light card help link"
    )]
    FitAllToScan,
    /// Interactive / Rig: Try your hands.
    #[allow(
        dead_code,
        reason = "registered for newcomer-reaches-first-light card help link"
    )]
    TryYourHands,
}

impl CardHelp {
    /// Every card help topic.
    #[cfg(test)]
    pub const ALL: [Self; 13] = [
        Self::EdgeBlending,
        Self::ScanTheRoom,
        Self::CameraCard,
        Self::PhoneCamera,
        Self::Midi,
        Self::Osc,
        Self::PhoneRemote,
        Self::ShowMaker,
        Self::Automations,
        Self::PartyNow,
        Self::SongStrip,
        Self::FitAllToScan,
        Self::TryYourHands,
    ];

    /// Corresponding term key in `docs/terms.json`.
    #[must_use]
    pub const fn term_name(self) -> &'static str {
        match self {
            Self::EdgeBlending => "edge blending",
            Self::ScanTheRoom => "scan",
            Self::CameraCard => "Camera card",
            Self::PhoneCamera => "phone camera",
            Self::Midi => "MIDI",
            Self::Osc => "OSC",
            Self::PhoneRemote => "phone remote",
            Self::ShowMaker => "show maker",
            Self::Automations => "automation",
            Self::PartyNow => "Party now",
            Self::SongStrip => "song strip",
            Self::FitAllToScan => "Fit all to scan",
            Self::TryYourHands => "Try your hands",
        }
    }

    /// Plain-English title shown in tooltips and the projector-safe sheet.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::EdgeBlending => "Edge blending",
            Self::ScanTheRoom => "Scan the room",
            Self::CameraCard => "The camera",
            Self::PhoneCamera => "A phone as the camera",
            Self::Midi => "MIDI learn",
            Self::Osc => "OSC",
            Self::PhoneRemote => "Phone remote",
            Self::ShowMaker => "The show maker",
            Self::Automations => "Automations",
            Self::PartyNow => "Party now",
            Self::SongStrip => "Song strip",
            Self::FitAllToScan => "Fit all to scan",
            Self::TryYourHands => "Try your hands",
        }
    }
}

/// Returns the `docs/terms.json` target for a workspace overview.
#[must_use]
pub fn workspace_target(ws: Workspace) -> &'static str {
    let key = match ws {
        Workspace::Rig => "Rig",
        Workspace::Design => "Design",
        Workspace::Ambient => "Ambient",
        Workspace::Interactive => "Interactive",
        Workspace::Perform => "Perform",
    };
    goes_to(key).unwrap_or(DOCUMENTATION_TARGET)
}

/// Returns the `docs/terms.json` target for one of the core help cards.
#[must_use]
pub fn card_target(card: CardHelp) -> &'static str {
    goes_to(card.term_name()).unwrap_or(DOCUMENTATION_TARGET)
}

/// Maps common on-screen error phrases to anchors in `docs/reference/troubleshooting.md`.
///
/// Checked against real headings in `docs/reference/troubleshooting.md` by unit tests and
/// `cargo xtask check-docs`.
pub(crate) const ERROR_TOPICS: &[(&str, &str)] = &[
    (
        "no picture",
        "reference/troubleshooting.md#a-picture-or-film-does-not-show",
    ),
    (
        "cannot be shown",
        "reference/troubleshooting.md#a-picture-or-film-does-not-show",
    ),
    (
        "video behind",
        "reference/troubleshooting.md#a-video-will-not-play",
    ),
    (
        "video will not play",
        "reference/troubleshooting.md#a-video-will-not-play",
    ),
    (
        "ffmpeg",
        "reference/troubleshooting.md#a-video-will-not-play",
    ),
    ("no sound", "reference/troubleshooting.md#no-sound"),
    ("ffplay", "reference/troubleshooting.md#no-sound"),
    ("speakers", "reference/troubleshooting.md#no-sound"),
    (
        "computer is busy",
        "reference/troubleshooting.md#the-show-stutters",
    ),
    (
        "is slow here",
        "reference/troubleshooting.md#the-show-stutters",
    ),
    (
        "no graphics card",
        "reference/troubleshooting.md#the-show-stutters",
    ),
    (
        "camera moved",
        "reference/troubleshooting.md#a-projector-was-bumped",
    ),
    (
        "moved since the scan",
        "reference/troubleshooting.md#a-projector-was-bumped",
    ),
    (
        "moved since its scan",
        "reference/troubleshooting.md#a-projector-was-bumped",
    ),
    (
        "stands in the light",
        "reference/troubleshooting.md#a-projector-was-bumped",
    ),
    (
        "no display",
        "reference/troubleshooting.md#the-window-opened-on-the-wrong-display-or-the-pill-says-disconnected",
    ),
    (
        "disconnected",
        "reference/troubleshooting.md#the-window-opened-on-the-wrong-display-or-the-pill-says-disconnected",
    ),
    (
        "blackout is on",
        "reference/troubleshooting.md#nothing-on-the-wall",
    ),
    (
        "master is at 0",
        "reference/troubleshooting.md#nothing-on-the-wall",
    ),
    (
        "missing on the disk",
        "reference/troubleshooting.md#media-moved",
    ),
    (
        "lost its file",
        "reference/troubleshooting.md#media-moved",
    ),
    (
        "fix the camera first",
        "reference/troubleshooting.md#the-scan-stops-at-fix-the-camera-first",
    ),
    (
        "runs off the",
        "reference/troubleshooting.md#the-scan-stops-at-fix-the-camera-first",
    ),
    (
        "fills only",
        "reference/troubleshooting.md#the-scan-stops-at-fix-the-camera-first",
    ),
    (
        "come closer",
        "reference/troubleshooting.md#the-scan-stops-at-fix-the-camera-first",
    ),
    (
        "black bars",
        "reference/troubleshooting.md#the-scan-stops-at-fix-the-camera-first",
    ),
    (
        "turned its own light down",
        "reference/troubleshooting.md#the-scan-stops-at-fix-the-camera-first",
    ),
    (
        "daylight",
        "reference/troubleshooting.md#the-scan-fails-in-daylight",
    ),
    (
        "washed out",
        "reference/troubleshooting.md#the-scan-fails-in-daylight",
    ),
    (
        "camera did not start",
        "reference/troubleshooting.md#starting-the-camera-never-ends",
    ),
    (
        "camera is busy",
        "reference/troubleshooting.md#starting-the-camera-never-ends",
    ),
    (
        "camera trouble",
        "reference/troubleshooting.md#starting-the-camera-never-ends",
    ),
    (
        "did not say which cameras",
        "reference/troubleshooting.md#the-camera-card-says-the-computer-did-not-say-which-cameras-it-has",
    ),
    (
        "camera is frozen",
        "reference/troubleshooting.md#a-phone-camera-stops-freezes-or-shows-black",
    ),
    (
        "stopped sending pictures",
        "reference/troubleshooting.md#a-phone-camera-stops-freezes-or-shows-black",
    ),
    (
        "standard stream",
        "reference/troubleshooting.md#a-wi-fi-camera-didnt-expose-a-standard-stream-or-fails-to-connect",
    ),
    (
        "osc message refused",
        "reference/troubleshooting.md#osc-messages-do-not-arrive",
    ),
    (
        "osc is not listening",
        "reference/troubleshooting.md#osc-messages-do-not-arrive",
    ),
    (
        "osc port",
        "reference/troubleshooting.md#osc-messages-do-not-arrive",
    ),
    (
        "midi",
        "reference/troubleshooting.md#a-midi-controller-is-not-listed-or-stops-answering",
    ),
    (
        "voice is not working",
        "reference/troubleshooting.md#ai-companion",
    ),
    (
        "voice stopped answering",
        "reference/troubleshooting.md#ai-companion",
    ),
    ("notification", "reference/troubleshooting.md#notifications"),
    ("quiet hours", "reference/troubleshooting.md#quiet-hours"),
    ("party now", "reference/troubleshooting.md#party"),
    (
        "light up my wall",
        "reference/troubleshooting.md#light-up-my-wall",
    ),
    (
        "safety copy",
        "reference/troubleshooting.md#lumap-cannot-save-a-safety-copy-next-to-your-show",
    ),
    (
        "not being kept",
        "reference/troubleshooting.md#lumap-cannot-save-a-safety-copy-next-to-your-show",
    ),
    (
        "file is in use",
        "reference/troubleshooting.md#the-file-is-in-use-by-another-program-often-onedrive",
    ),
    (
        "could not be opened",
        "reference/troubleshooting.md#a-show-will-not-open-at-start-up",
    ),
    (
        "update",
        "reference/troubleshooting.md#an-update-will-not-install",
    ),
    (
        "spout",
        "reference/troubleshooting.md#a-spout-sender-is-not-found",
    ),
];

/// Maps a visible error phrase to its troubleshooting anchor in `docs/reference/troubleshooting.md`,
/// falling back to [`TROUBLESHOOTING_TARGET`].
#[must_use]
pub fn error_topic(text: &str) -> &'static str {
    let lower = text.to_ascii_lowercase();
    for (phrase, target) in ERROR_TOPICS {
        if lower.contains(phrase) {
            return target;
        }
    }
    TROUBLESHOOTING_TARGET
}

/// Plain-English heading matching a troubleshooting `target` from [`error_topic`].
#[must_use]
pub fn error_heading(target: &str) -> &'static str {
    match target {
        "reference/troubleshooting.md#a-picture-or-film-does-not-show" => {
            "A picture or film does not show"
        }
        "reference/troubleshooting.md#a-video-will-not-play" => "A video will not play",
        "reference/troubleshooting.md#no-sound" => "No sound",
        "reference/troubleshooting.md#the-show-stutters" => "The show stutters",
        "reference/troubleshooting.md#a-projector-was-bumped" => "A projector was bumped",
        "reference/troubleshooting.md#the-window-opened-on-the-wrong-display-or-the-pill-says-disconnected" => {
            "The window opened on the wrong display, or the pill says DISCONNECTED"
        }
        "reference/troubleshooting.md#nothing-on-the-wall" => "Nothing on the wall",
        "reference/troubleshooting.md#media-moved" => "Media moved",
        "reference/troubleshooting.md#the-scan-stops-at-fix-the-camera-first" => {
            "The scan stops at \"Fix the camera first\""
        }
        "reference/troubleshooting.md#the-scan-fails-in-daylight" => "The scan fails in daylight",
        "reference/troubleshooting.md#starting-the-camera-never-ends" => {
            "\"Starting the camera\" never ends"
        }
        "reference/troubleshooting.md#the-camera-card-says-the-computer-did-not-say-which-cameras-it-has" => {
            "The camera card says \"The computer did not say which cameras it has\""
        }
        "reference/troubleshooting.md#a-phone-camera-stops-freezes-or-shows-black" => {
            "A phone camera stops, freezes or shows black"
        }
        "reference/troubleshooting.md#a-wi-fi-camera-didnt-expose-a-standard-stream-or-fails-to-connect" => {
            "A Wi-Fi camera didn't expose a standard stream or fails to connect"
        }
        "reference/troubleshooting.md#osc-messages-do-not-arrive" => "OSC messages do not arrive",
        "reference/troubleshooting.md#a-midi-controller-is-not-listed-or-stops-answering" => {
            "A MIDI controller is not listed or stops answering"
        }
        "reference/troubleshooting.md#ai-companion" => "AI Companion",
        "reference/troubleshooting.md#notifications" => "Notifications",
        "reference/troubleshooting.md#quiet-hours" => "Quiet hours",
        "reference/troubleshooting.md#party" => "Party",
        "reference/troubleshooting.md#light-up-my-wall" => "Light up my wall",
        "reference/troubleshooting.md#lumap-cannot-save-a-safety-copy-next-to-your-show" => {
            "lumap cannot save a safety copy next to your show"
        }
        "reference/troubleshooting.md#the-file-is-in-use-by-another-program-often-onedrive" => {
            "The file is in use by another program (often OneDrive)"
        }
        "reference/troubleshooting.md#a-show-will-not-open-at-start-up" => {
            "A show will not open at start-up"
        }
        "reference/troubleshooting.md#an-update-will-not-install" => "An update will not install",
        "reference/troubleshooting.md#a-spout-sender-is-not-found" => "A Spout sender is not found",
        _ => "Troubleshooting",
    }
}

/// Maps a Go-Live check line to its troubleshooting entry in `docs/reference/troubleshooting.md`.
#[must_use]
pub fn go_live_topic(check_text: &str) -> &'static str {
    let lower = check_text.to_ascii_lowercase();
    if lower.contains("no display yet") {
        "reference/troubleshooting.md#the-window-opened-on-the-wrong-display-or-the-pill-says-disconnected"
    } else if lower.contains("video needs ffmpeg") {
        "reference/troubleshooting.md#a-video-will-not-play"
    } else if lower.contains("ffplay") || lower.contains("music has lost a file") {
        "reference/troubleshooting.md#no-sound"
    } else if lower.contains("moved since the scan")
        || lower.contains("not checked with the camera since the scan")
        || lower.contains("projector position not checked")
        || lower.contains("stands in the light")
    {
        "reference/troubleshooting.md#a-projector-was-bumped"
    } else if lower.contains("blackout is on") || lower.contains("master is at 0") {
        "reference/troubleshooting.md#nothing-on-the-wall"
    } else if lower.contains("cannot be shown") {
        "reference/troubleshooting.md#a-picture-or-film-does-not-show"
    } else if lower.contains("missing on the disk") {
        "reference/troubleshooting.md#media-moved"
    } else if lower.contains("uncovered, guests will see it") {
        "reference/troubleshooting.md#the-go-live-check"
    } else if lower.contains("osc is not listening") {
        "reference/troubleshooting.md#osc-messages-do-not-arrive"
    } else if lower.contains("midi") {
        "reference/troubleshooting.md#a-midi-controller-is-not-listed-or-stops-answering"
    } else if lower.contains("camera trouble") {
        "reference/troubleshooting.md#starting-the-camera-never-ends"
    } else if lower.contains("computer is busy") {
        "reference/troubleshooting.md#the-show-stutters"
    } else {
        "reference/troubleshooting.md#the-go-live-check"
    }
}

/// Resolves `(term_title, goes_to)` for a right-clicked parameter address when `docs/terms.json`
/// documents it, powering the `"Help for this"` parameter menu action.
#[must_use]
pub fn param_topic(address: &str) -> Option<(&'static str, &'static str)> {
    let trimmed = address.trim().trim_start_matches('/');
    let segs: Vec<&str> = trimmed.split('/').collect();
    let term_key = match segs.as_slice() {
        ["output", _, "blend_gamma"] => "blend gamma",
        ["output", _, "blend", ..] => "edge blending",
        ["output", _, "color", "gamma"] => "gamma",
        ["output", _, "color", "contrast"] => "contrast",
        ["output", _, "color", "gain", ..] => "gain",
        ["output", _, "color", ..] => "white balance",
        ["surface", _, "opacity"] => "opacity",
        ["surface", _, "blend_mode"] => "blend mode",
        ["surface", _, "crop", ..] => "crop",
        ["surface", _, "fit" | "focus", ..] => "picture shape",
        ["surface", ..] => "surface",
        ["show", "master"] => "master",
        ["show", "blackout"] => "blackout",
        ["music", ..] => "crossfade",
        ["ambient", "sound_level"] => "soundscape",
        ["ambient", ..] => "ambient scene",
        ["room", ..] => "room effect",
        ["source", _, "speed"] => "generator",
        ["source", _, "warmth"] => "warmth",
        _ => return None,
    };
    let entry = lookup_term(term_key)?;
    Some((entry.name.as_str(), entry.goes_to.as_str()))
}

/// Converts a docs target (`page.md` or `page.md#heading`) into its online `.html` URL.
#[must_use]
pub fn online_url(target: &str) -> String {
    lumap_core::terms::online_url(target)
}

/// Returns the installed local HTML `docs` directory beside `lumap.exe`, when present.
#[must_use]
pub fn local_docs_dir() -> Option<PathBuf> {
    // A test never starts a browser, whatever folder stands beside the test program.
    if cfg!(test) {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let docs = exe.parent()?.join("docs");
    docs.is_dir().then_some(docs)
}

/// Resolves a docs target (`page.md#heading`) inside `docs_dir` if the generated `.html` exists.
#[must_use]
pub fn resolve_local_in(docs_dir: &Path, target: &str) -> Option<(PathBuf, Option<String>)> {
    let (page, frag) = lumap_core::terms::split_target(target);
    let rel = lumap_core::terms::html_page(page);
    let candidate = if rel == "docs.html" {
        let root_index = docs_dir.parent().map(|p| p.join("docs.html"));
        root_index
            .filter(|p| p.is_file())
            .unwrap_or_else(|| docs_dir.join("get-started").join("window.html"))
    } else {
        docs_dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR))
    };
    candidate
        .is_file()
        .then(|| (candidate, frag.map(ToString::to_string)))
}

#[derive(Debug, Clone)]
struct HelpSheetState {
    title: String,
    online_url: String,
    local_path: Option<PathBuf>,
    copied: bool,
    just_opened: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct GuardState {
    show_mode: bool,
    outputs_open: bool,
}

fn sheet_id() -> egui::Id {
    egui::Id::unique("lumap-help-sheet-state")
}

fn guard_id() -> egui::Id {
    egui::Id::unique("lumap-help-guard-state")
}

/// Records the current frame's `show_mode` and projector-window state so dialogs/panels without
/// `&Editor` (like Settings and Start) obey projector-safe rules.
pub fn sync_projector_guard(ctx: &egui::Context, editor: &Editor) {
    let guard = GuardState {
        show_mode: editor.show_mode,
        outputs_open: !editor.open_outputs.is_empty(),
    };
    ctx.data_mut(|d| d.insert_temp(guard_id(), guard));
}

/// Whether `show_mode` (LIVE LOCK) was recorded on `ctx`.
#[must_use]
pub fn is_show_mode(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<GuardState>(guard_id()))
        .is_some_and(|g| g.show_mode)
}

/// Whether any projector window was recorded as open on `ctx`.
#[must_use]
pub fn has_open_outputs(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<GuardState>(guard_id()))
        .is_some_and(|g| g.outputs_open)
}

/// Whether the projector-safe Help link/QR sheet is currently open.
#[must_use]
pub fn is_sheet_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Option<HelpSheetState>>(sheet_id()))
        .flatten()
        .is_some()
}

/// Closes the projector-safe Help link/QR sheet if open.
pub fn close_sheet(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(sheet_id(), Option::<HelpSheetState>::None));
}

/// Opens a docs target (`page.md#heading`) safely:
/// - In `show_mode`: does nothing.
/// - With any projector window open: opens the in-app Help sheet with URL, Copy link, and QR code.
/// - Otherwise: opens installed local HTML docs beside the exe when present, or the online URL.
pub fn open_target(
    ctx: &egui::Context,
    title: &str,
    target: &str,
    show_mode: bool,
    outputs_open: bool,
) {
    if show_mode {
        return;
    }
    let online = online_url(target);
    let local = local_docs_dir().and_then(|dir| resolve_local_in(&dir, target));
    if outputs_open {
        let state = HelpSheetState {
            title: title.to_string(),
            online_url: online,
            local_path: local.map(|(p, _)| p),
            copied: false,
            just_opened: true,
        };
        ctx.data_mut(|d| d.insert_temp(sheet_id(), Some(state)));
        return;
    }
    if let Some((path, frag)) = local {
        lumap_sources::live_input::os::open_local_docs_at(&path, frag.as_deref());
    } else {
        ctx.open_url(egui::OpenUrl::new_tab(online));
    }
}

/// Opens an arbitrary external web URL (such as What's new or Report a problem) under the same
/// projector-safe rules as docs targets.
pub fn open_external_url(
    ctx: &egui::Context,
    title: &str,
    url: &str,
    show_mode: bool,
    outputs_open: bool,
) {
    if show_mode {
        return;
    }
    if outputs_open {
        let state = HelpSheetState {
            title: title.to_string(),
            online_url: url.to_string(),
            local_path: None,
            copied: false,
            just_opened: true,
        };
        ctx.data_mut(|d| d.insert_temp(sheet_id(), Some(state)));
        return;
    }
    ctx.open_url(egui::OpenUrl::new_tab(url.to_string()));
}

/// Renders a projector-safe button that opens a docs `target`.
pub fn help_link_button(
    ui: &mut egui::Ui,
    label: &str,
    title: &str,
    target: &str,
    show_mode: bool,
    outputs_open: bool,
) -> egui::Response {
    let url = online_url(target);
    let hover = if outputs_open {
        format!("A projector window is open: show link and QR code for {url}")
    } else {
        format!("Open help: {url}")
    };
    let resp = ui
        .add_enabled(!show_mode, egui::Button::new(label))
        .on_hover_text(hover)
        .on_disabled_hover_text(DISABLED_IN_SHOW_MODE);
    if resp.clicked() {
        open_target(ui.ctx(), title, target, show_mode, outputs_open);
    }
    resp
}

/// Renders a projector-safe `"Why?"` button for an error message, opening its troubleshooting
/// entry with accessible name `"Why? Opens: <heading>"`.
pub fn why_link_button(
    ui: &mut egui::Ui,
    error_text: &str,
    show_mode: bool,
    outputs_open: bool,
) -> egui::Response {
    let target = error_topic(error_text);
    let heading = error_heading(target);
    let a11y = format!("Why? Opens: {heading}");
    let resp = help_link_button(ui, "Why?", heading, target, show_mode, outputs_open);
    resp.widget_info({
        let a11y = a11y.clone();
        move || egui::WidgetInfo::labeled(egui::Role::Button, !show_mode, a11y.clone())
    });
    resp
}

/// Renders a projector-safe external link button (disabled in `show_mode`, sheet+QR when
/// projectors are open, browser link otherwise).
pub fn external_url_button(
    ui: &mut egui::Ui,
    label: &str,
    url: &str,
    show_mode: bool,
    outputs_open: bool,
) -> egui::Response {
    let hover = if outputs_open {
        format!("A projector window is open: show link and QR code for {url}")
    } else {
        url.to_string()
    };
    let resp = ui
        .add_enabled(!show_mode, egui::Button::new(label))
        .on_hover_text(hover)
        .on_disabled_hover_text(DISABLED_IN_SHOW_MODE);
    if resp.clicked() {
        open_external_url(ui.ctx(), label, url, show_mode, outputs_open);
    }
    resp
}

/// Renders the accessible `?` button for a workspace header (`"Help: Rig"`, etc.).
pub fn workspace_help_button(
    ui: &mut egui::Ui,
    ws: Workspace,
    show_mode: bool,
    outputs_open: bool,
) -> egui::Response {
    let a11y = format!("Help: {}", ws.label());
    let target = workspace_target(ws);
    let resp = ui
        .add_enabled(!show_mode, egui::Button::new("?").small())
        .on_hover_text(format!("Help for {} workspace", ws.label()))
        .on_disabled_hover_text(DISABLED_IN_SHOW_MODE);
    resp.widget_info({
        let a11y = a11y.clone();
        move || egui::WidgetInfo::labeled(egui::Role::Button, !show_mode, a11y.clone())
    });
    if resp.clicked() {
        open_target(ui.ctx(), ws.label(), target, show_mode, outputs_open);
    }
    resp
}

/// Renders a projector-safe card help button (`Camera setup help`, etc.) backed by `docs/terms.json`.
pub fn card_help_button(
    ui: &mut egui::Ui,
    label: &str,
    card: CardHelp,
    show_mode: bool,
    outputs_open: bool,
) -> egui::Response {
    let target = card_target(card);
    let tip = summary(card.term_name()).map_or_else(
        || format!("Open {} help", card.title()),
        |s| format!("{s} (Opens {})", online_url(target)),
    );
    let resp = ui
        .add_enabled(!show_mode, egui::Button::new(label).small())
        .on_hover_text(tip)
        .on_disabled_hover_text(DISABLED_IN_SHOW_MODE);
    if resp.clicked() {
        open_target(ui.ctx(), card.title(), target, show_mode, outputs_open);
    }
    resp
}

/// Renders the projector-safe Help modal sheet (URL, **Copy link**, QR code, and `newer docs online`
/// note) when open.
pub fn sheet(ctx: &egui::Context) {
    let Some(mut state) = ctx
        .data(|d| d.get_temp::<Option<HelpSheetState>>(sheet_id()))
        .flatten()
    else {
        return;
    };
    let just_opened = state.just_opened;
    state.just_opened = false;
    let mut close = false;
    let vp = ctx.content_rect();
    let max_w = (vp.width() - 48.0).clamp(280.0, 420.0);
    let modal = egui::Modal::new(egui::Id::unique("lumap-help-sheet"))
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            ui.set_width(max_w);
            ui.heading(&state.title);
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "A projector window is open, so lumap will not launch a browser over the wall. \
                     Scan this code on your phone or copy the address:",
                )
                .weak()
                .small(),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(RichText::new(&state.online_url).small()).wrap());
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if crate::theme::primary_button(ui, "Copy link").clicked() {
                    ui.ctx().copy_text(state.online_url.clone());
                    state.copied = true;
                }
                if state.copied {
                    ui.label(
                        RichText::new("Link copied.")
                            .color(crate::theme::SIGNAL)
                            .small(),
                    );
                }
            });
            ui.add_space(8.0);
            paint_qr(ui, &state.online_url);
            ui.add_space(6.0);
            if let Some(local) = &state.local_path {
                ui.label(
                    RichText::new(format!(
                        "Offline copy installed at {}. Link above opens {}.",
                        local.display(),
                        NEWER_DOCS_ONLINE
                    ))
                    .weak()
                    .small(),
                );
            } else {
                ui.label(
                    RichText::new(format!("Online manual ({NEWER_DOCS_ONLINE})."))
                        .weak()
                        .small(),
                );
            }
            ui.add_space(10.0);
            if ui.button("Close").clicked() {
                close = true;
            }
        });
    if close || (!just_opened && modal.should_close()) {
        close_sheet(ctx);
    } else {
        ctx.data_mut(|d| d.insert_temp(sheet_id(), Some(state)));
    }
}

fn paint_qr(ui: &mut egui::Ui, url: &str) {
    let key = ui.make_persistent_id("help-sheet-qr-tex");
    let cached: Option<(String, egui::TextureHandle, usize)> = ui.ctx().data(|d| d.get_temp(key));
    let (tex, n) = match cached {
        Some((prev, tex, n)) if prev == url => (tex, n),
        _ => {
            let Some((n, modules)) = lumap_control::web::qr_modules(url) else {
                return;
            };
            let mut rgba = Vec::with_capacity(modules.len() * 4);
            for dark in modules {
                let c = if dark { 0u8 } else { 255u8 };
                rgba.extend_from_slice(&[c, c, c, 255]);
            }
            let image = egui::ColorImage::from_rgba_unmultiplied([n, n], &rgba);
            let tex = ui
                .ctx()
                .load_texture("help-sheet-qr", image, egui::TextureOptions::NEAREST);
            ui.ctx()
                .data_mut(|d| d.insert_temp(key, (url.to_string(), tex.clone(), n)));
            (tex, n)
        }
    };
    let cell = 3.0;
    let quiet = 4.0 * cell;
    let size = cell * n as f32 + 2.0 * quiet;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    ui.painter().rect_filled(rect, 4.0, Color32::WHITE);
    let inner = rect.shrink(quiet);
    ui.painter().image(
        tex.id(),
        inner,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "help_topics_tests.rs"]
mod tests;
