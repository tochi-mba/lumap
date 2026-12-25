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
}

impl CardHelp {
    /// Every card help topic.
    #[cfg(test)]
    pub const ALL: [Self; 9] = [
        Self::EdgeBlending,
        Self::ScanTheRoom,
        Self::CameraCard,
        Self::PhoneCamera,
        Self::Midi,
        Self::Osc,
        Self::PhoneRemote,
        Self::ShowMaker,
        Self::Automations,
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
        move || egui::WidgetInfo::labeled(egui::accesskit::Role::Button, !show_mode, a11y.clone())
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
mod tests {
    use super::*;
    use lumap_core::terms::split_target;
    use serde::Deserialize;
    use std::collections::BTreeSet;

    #[derive(Deserialize)]
    struct NavDoc {
        sections: Vec<NavSection>,
    }

    #[derive(Deserialize)]
    struct NavSection {
        pages: Vec<NavPage>,
    }

    #[derive(Deserialize)]
    struct NavPage {
        file: String,
    }

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .unwrap()
            .to_path_buf()
    }

    fn heading_slug(text: &str) -> String {
        text.trim()
            .to_lowercase()
            .chars()
            .filter_map(|c| match c {
                ' ' => Some('-'),
                '-' | '_' => Some(c),
                c if c.is_alphanumeric() => Some(c),
                _ => None,
            })
            .collect()
    }

    fn md_headings(md: &str) -> BTreeSet<String> {
        let mut counts = std::collections::BTreeMap::<String, usize>::new();
        let mut ids = BTreeSet::new();
        let mut in_code = false;
        for line in md.lines() {
            let t = line.trim();
            if t.starts_with("```") {
                in_code = !in_code;
                continue;
            }
            if in_code || !t.starts_with('#') {
                continue;
            }
            let hashes = t.bytes().take_while(|&b| b == b'#').count();
            if !(1..=6).contains(&hashes) {
                continue;
            }
            let raw = t[hashes..].trim().trim_end_matches(" (Studio only)");
            let base = heading_slug(raw);
            let n = counts.entry(base.clone()).or_insert(0);
            let id = if *n == 0 { base } else { format!("{base}-{n}") };
            *n += 1;
            ids.insert(id);
        }
        ids
    }

    fn assert_valid_target(root: &Path, nav_pages: &BTreeSet<String>, label: &str, target: &str) {
        let (page, frag) = split_target(target);
        assert!(
            nav_pages.contains(page),
            "{label}: target {target:?} page {page:?} missing from docs/nav.json"
        );
        let md_path = root.join("docs").join(page);
        let md = std::fs::read_to_string(&md_path)
            .unwrap_or_else(|e| panic!("{label}: cannot read {}: {e}", md_path.display()));
        let html_rel = page.strip_suffix(".md").unwrap_or(page);
        let html_path = root.join("site/docs").join(format!("{html_rel}.html"));
        let html = std::fs::read_to_string(&html_path)
            .unwrap_or_else(|e| panic!("{label}: cannot read {}: {e}", html_path.display()));
        if let Some(heading) = frag {
            let ids = md_headings(&md);
            assert!(
                ids.contains(heading),
                "{label}: anchor #{heading} missing in {} (available: {ids:?})",
                md_path.display()
            );
            assert!(
                html.contains(&format!("id=\"{heading}\"")),
                "{label}: id=\"{heading}\" missing in generated {}",
                html_path.display()
            );
        }
    }

    #[test]
    fn every_help_topic_and_term_resolves_to_valid_page_and_heading() {
        let root = repo_root();
        let nav_raw = std::fs::read_to_string(root.join("docs/nav.json")).unwrap();
        let nav: NavDoc = serde_json::from_str(&nav_raw).unwrap();
        let nav_pages: BTreeSet<String> = nav
            .sections
            .into_iter()
            .flat_map(|s| s.pages.into_iter().map(|p| p.file))
            .collect();

        for term in lumap_core::terms::all() {
            assert_valid_target(&root, &nav_pages, &term.name, &term.goes_to);
        }
        assert_valid_target(&root, &nav_pages, "Documentation", DOCUMENTATION_TARGET);
        assert_valid_target(&root, &nav_pages, "First show", FIRST_SHOW_TARGET);
        let guide = crate::editor::panels::first_light::GUIDE;
        assert_valid_target(&root, &nav_pages, "Light up my wall", guide);
        assert_valid_target(&root, &nav_pages, "Troubleshooting", TROUBLESHOOTING_TARGET);
    }

    #[test]
    fn card_workspace_param_and_go_live_help_links_all_resolve_cleanly() {
        let root = repo_root();
        let nav_raw = std::fs::read_to_string(root.join("docs/nav.json")).unwrap();
        let nav: NavDoc = serde_json::from_str(&nav_raw).unwrap();
        let nav_pages: BTreeSet<String> = nav
            .sections
            .into_iter()
            .flat_map(|s| s.pages.into_iter().map(|p| p.file))
            .collect();

        for ws in Workspace::ALL {
            assert_valid_target(&root, &nav_pages, ws.label(), workspace_target(ws));
        }
        for card in CardHelp::ALL {
            assert!(
                goes_to(card.term_name()).is_some(),
                "CardHelp::{card:?} must resolve from docs/terms.json"
            );
            assert_valid_target(&root, &nav_pages, card.title(), card_target(card));
        }

        for check in [
            "No projectors yet",
            "Every projector is off in show mode",
            "P1 has no display yet",
            "No surfaces yet",
            "1 surface still shows a test pattern",
            "Video needs ffmpeg, and lumap cannot find it",
            "Not saved yet: lumap keeps a draft until you save",
            "No cues: GO has nothing to fade to",
            "The music has lost a file: song.mp3",
            "The music needs ffplay beside ffmpeg, and lumap cannot find it",
            "Not checked with the camera since the scan",
            "Moved since the scan: P1 (12 px)",
            "The camera moved since the scan",
            "Projector position not checked since opening",
            "Something stands in the light of P1",
            "The show will not be recorded: camera off",
            "Blackout is on: the wall stays dark until it is lifted",
            "The master is at 0: nothing will be seen",
            "Missing on the disk: clip.mp4",
            "Cannot be shown: clip.mp4 (clip): it is not a film",
            "An ambient sound has lost its file: rain.wav",
            "OSC is not listening: port 9000",
            "The MIDI port did not open: Launchpad",
            "The laptop is on battery: plug it in before the show",
            "Eco is on (dimmed controller)",
            "Camera trouble: busy",
            "The computer is busy (running at 14 fps)",
        ] {
            let target = go_live_topic(check);
            assert_valid_target(&root, &nav_pages, check, target);
        }

        for addr in [
            "/output/left/blend/width",
            "/output/left/blend_gamma",
            "/output/left/color/gamma",
            "/output/left/color/contrast",
            "/output/left/color/gain/r",
            "/output/left/color/temperature",
            "/surface/wall/opacity",
            "/surface/wall/blend_mode",
            "/surface/wall/crop/left",
            "/surface/wall/fit",
            "/surface/wall/focus/x",
            "/show/master",
            "/show/blackout",
            "/music/crossfade",
            "/ambient/sound_level",
            "/ambient/level",
            "/room/snow/intensity",
            "/source/look/speed",
        ] {
            let Some((name, target)) = param_topic(addr) else {
                panic!("missing param topic for {addr}");
            };
            assert!(!name.is_empty());
            assert_valid_target(&root, &nav_pages, addr, target);
        }
    }

    #[test]
    fn local_docs_resolution_and_online_url_work() {
        let dir = tempfile::tempdir().unwrap();
        let rig = dir.path().join("rig");
        std::fs::create_dir_all(&rig).unwrap();
        let edge = rig.join("edge-blending.html");
        std::fs::write(&edge, "<html></html>").unwrap();

        assert_eq!(
            resolve_local_in(dir.path(), "rig/edge-blending.md#overlap"),
            Some((edge, Some("overlap".into())))
        );
        assert_eq!(resolve_local_in(dir.path(), "rig/missing.md"), None);
        assert_eq!(
            online_url("perform/control.md#midi-learn"),
            "https://tochi-mba.github.io/lumap/docs/perform/control.html#midi-learn"
        );
    }

    #[test]
    fn projector_safe_help_disables_in_show_mode_and_opens_qr_sheet_when_projector_open() {
        use egui_kittest::kittest::{NodeT, Queryable};
        let mut applied = false;
        let mut h = egui_kittest::Harness::new_ui(move |ui| {
            if !applied {
                crate::theme::apply(ui.ctx());
                applied = true;
            }
            help_link_button(
                ui,
                "Open edge blending help",
                "Edge blending",
                card_target(CardHelp::EdgeBlending),
                true,
                true,
            );
            sheet(ui.ctx());
        });
        h.run_steps(2);
        assert!(h
            .get_by_label("Open edge blending help")
            .accesskit_node()
            .is_disabled());
        assert!(!is_sheet_open(&h.ctx));
        drop(h);

        let mut applied2 = false;
        let mut h2 = egui_kittest::Harness::new_ui(move |ui| {
            if !applied2 {
                crate::theme::apply(ui.ctx());
                applied2 = true;
            }
            help_link_button(
                ui,
                "Open edge blending help",
                "Edge blending",
                card_target(CardHelp::EdgeBlending),
                false,
                true,
            );
            sheet(ui.ctx());
        });
        h2.run_steps(2);
        h2.get_by_label("Open edge blending help").click();
        h2.run_steps(2);
        assert!(is_sheet_open(&h2.ctx));
        assert!(h2.query_by_label("Copy link").is_some());
        assert!(h2
            .query_by_label_contains("rig/edge-blending.html")
            .is_some());
        assert!(h2.query_by_label_contains(NEWER_DOCS_ONLINE).is_some());
        h2.get_by_label("Close").click();
        h2.run_steps(2);
        assert!(!is_sheet_open(&h2.ctx));
    }

    /// The page a new person is sent to, written out so that a changed constant is noticed.
    const FIRST_LIGHT_PAGE: &str = "docs/get-started/first-light.html";

    /// A new person has no projector window open, so the link asks for the web page itself. The
    /// harness keeps what the app asked for and opens nothing. A click is three events and
    /// `step` runs a frame for each, so what is read is the frame of the release.
    #[test]
    fn the_newcomers_link_asks_for_the_first_light_page() {
        use crate::editor::ui_tests::app;
        use egui_kittest::kittest::Queryable;
        use lumap_core::project::demo_project;

        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::Vec2::new(1400.0, 900.0))
            .build_ui_state(
                |ui, app: &mut crate::editor::LumapApp| app.frame(ui),
                app(Editor::new(demo_project(), None)),
            );
        crate::theme::apply(&h.ctx);
        h.state_mut().panels.home = true;
        h.run_steps(3);
        h.get_by_label("New here? Follow the first show")
            .scroll_to_me();
        h.run_steps(6);
        h.get_by_label("New here? Follow the first show").click();
        h.step();
        let asked: Vec<String> = h
            .output()
            .platform_output
            .commands
            .iter()
            .filter_map(|c| match c {
                egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(asked, [format!("{DOCS_SITE_ROOT}{FIRST_LIGHT_PAGE}")]);
        assert!(!is_sheet_open(&h.ctx));
    }

    #[test]
    fn palette_start_and_settings_help_entries_obey_projector_safety() {
        use crate::editor::ui_tests::app;
        use egui_kittest::kittest::Queryable;
        use lumap_core::project::demo_project;

        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::Vec2::new(1400.0, 900.0))
            .build_ui_state(
                |ui, app: &mut crate::editor::LumapApp| app.frame(ui),
                app(Editor::new(demo_project(), None)),
            );
        crate::theme::apply(&h.ctx);
        h.state_mut().editor.open_outputs.push("left".into());
        h.state_mut().panels.home = true;
        h.run_steps(3);

        // The welcome page is longer than the window since Party now and First light joined
        // it: the link is under the fold until the page is scrolled to it.
        h.get_by_label("New here? Follow the first show")
            .scroll_to_me();
        h.run_steps(20);
        h.get_by_label("New here? Follow the first show").click();
        h.run_steps(2);
        assert!(is_sheet_open(&h.ctx));
        assert!(
            h.query_all_by_label_contains(FIRST_LIGHT_PAGE)
                .next()
                .is_some(),
            "the welcome link leads to the page about lighting up the wall"
        );
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        assert!(!is_sheet_open(&h.ctx));

        h.state_mut().panels.home = false;
        h.state_mut().panels.settings_open = true;
        h.run_steps(3);
        assert!(h.query_by_label("Latest releases").is_some());
        assert!(h.query_by_label("Newer docs online").is_some());
        h.get_by_label("Documentation").focus();
        h.run_steps(1);
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
        assert!(is_sheet_open(&h.ctx));
        h.get_by_label("Close").click();
        h.run_steps(2);
        h.state_mut().panels.settings_open = false;

        for (query, page) in [
            ("Open the documentation", "docs/get-started/window.html"),
            ("Open the first-show tutorial", FIRST_LIGHT_PAGE),
            ("Troubleshooting", "docs/reference/troubleshooting.html"),
        ] {
            h.state_mut().panels.palette.open_fresh();
            h.state_mut().panels.palette.query = query.into();
            h.run_steps(2);
            assert!(h.query_by_label(query).is_some(), "missing {query}");
            h.key_press(egui::Key::Enter);
            h.run_steps(2);
            assert!(is_sheet_open(&h.ctx), "{query} should open QR sheet");
            assert!(
                h.query_all_by_label_contains(page).next().is_some(),
                "{query} should lead to {page}"
            );
            h.get_by_label("Close").click();
            h.run_steps(2);
        }
    }
}
