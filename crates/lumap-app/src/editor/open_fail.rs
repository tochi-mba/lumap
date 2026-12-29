//! Plain-language failure state and welcome-page card when a show file cannot be opened.
//!
//! Every open path (startup double-click, `lumap show --start-up`, Menu > Open, Recent shows,
//! drag and drop) builds its message through [`OpenFailure::for_path`] so the person always sees
//! which file failed, why in plain words, and safe next steps without altering or deleting the
//! file.

use super::panels::Actions;
use crate::theme;
use eframe::egui::{self, RichText};
use lumap_core::project::ProjectError;
use lumap_session::{autosave, versions};
use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// One live-coloured word at the top of the card.
pub const HEADING: &str = "Could not open";
/// Button that opens the file picker.
pub const CHOOSE_ANOTHER: &str = "Choose another show";
/// Button that opens a blank show.
pub const START_NEW: &str = "Start a new show";
/// Button that opens the newest copy from `<show>.history`.
pub const OPEN_EARLIER: &str = "Open an earlier version";
/// Marker shown beside a broken file in *Recent shows*.
pub const RECENT_FAILED_MARKER: &str = "could not be opened";

/// Plain-language category for a failed show open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenFailKind {
    /// The file is missing (moved, deleted, or drive unplugged).
    Missing,
    /// The file was written by a newer lumap schema.
    TooNew,
    /// The file is not readable due to permissions or another program holding it.
    Unreadable,
    /// The file is damaged or not valid TOML / show schema.
    Damaged,
    /// Any other I/O or load failure.
    Other,
}

/// Structured information for a show file that could not be opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenFailure {
    /// Path of the show that failed to open.
    pub path: PathBuf,
    /// Category of the failure.
    pub kind: OpenFailKind,
    /// Plain-language explanation of what went wrong.
    pub reason: String,
    /// Technical details (path, raw error, line/column when available) for *Details* and logs.
    pub details: String,
    /// Recoverable autosave or safety copy found for this show, if any.
    pub autosave: Option<PathBuf>,
    /// Label for the autosave button (for example `"Open the autosave from 21:40"`).
    pub autosave_label: Option<String>,
    /// Newest earlier version found in `<show>.history`, if any.
    pub earlier_version: Option<PathBuf>,
    /// True once the card has received initial focus.
    focused_once: bool,
    /// True after *Copy* was clicked inside *Details*.
    copied: bool,
}

impl OpenFailure {
    /// Builds an [`OpenFailure`] from a typed [`ProjectError`] for any open path.
    #[must_use]
    pub fn for_path(path: &Path, err: &ProjectError) -> Self {
        let autosave =
            autosave::recoverable(path).filter(|auto| !autosave::is_replaced(path, auto));
        let autosave_label = autosave.as_deref().map(autosave_button_label);
        let earlier_version = newest_earlier_version(path);
        Self::from_parts(path, err, autosave, autosave_label, earlier_version)
    }

    /// Builds an [`OpenFailure`] with explicit recovery candidates (useful in unit tests).
    #[must_use]
    pub fn from_parts(
        path: &Path,
        err: &ProjectError,
        autosave: Option<PathBuf>,
        autosave_label: Option<String>,
        earlier_version: Option<PathBuf>,
    ) -> Self {
        let (kind, reason) = classify(err);
        let details = format_details(path, err);
        Self {
            path: path.to_path_buf(),
            kind,
            reason: reason.to_string(),
            details,
            autosave,
            autosave_label,
            earlier_version,
            focused_once: false,
            copied: false,
        }
    }

    /// Short file name for plain-language display.
    #[must_use]
    pub fn file_name(&self) -> String {
        self.path.file_name().map_or_else(
            || self.path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        )
    }

    /// Plain-language sentence for the welcome card.
    #[must_use]
    pub fn sentence(&self) -> String {
        format!("lumap could not open {}. {}", self.file_name(), self.reason)
    }

    /// Plain-language summary suitable for status/toast fallback when away from the welcome page.
    #[must_use]
    pub fn short_summary(&self) -> String {
        match &self.autosave {
            Some(auto) => format!(
                "{} A safety copy is kept at {}.",
                self.sentence(),
                auto.display()
            ),
            None => self.sentence(),
        }
    }

    /// Writes the exact technical details shown under *Details* to the log.
    pub fn log(&self) {
        log::error!("{}", self.details);
    }
}

/// Classifies a [`ProjectError`] into a plain-language reason.
#[must_use]
pub fn classify(err: &ProjectError) -> (OpenFailKind, &'static str) {
    match err {
        ProjectError::Io(io) if io.kind() == ErrorKind::NotFound => (
            OpenFailKind::Missing,
            "The file is not there any more. It may have been moved or its drive unplugged.",
        ),
        ProjectError::TooNew { .. } => (
            OpenFailKind::TooNew,
            "This show was made with a newer lumap. Update lumap to open it.",
        ),
        ProjectError::Io(io)
            if matches!(
                io.kind(),
                ErrorKind::PermissionDenied | ErrorKind::WouldBlock
            ) =>
        {
            (
                OpenFailKind::Unreadable,
                "lumap is not allowed to open this file, or something else is holding it.",
            )
        }
        ProjectError::Parse(_) => (
            OpenFailKind::Damaged,
            "The file is damaged: something in it is not written the way lumap writes it.",
        ),
        ProjectError::Io(_)
        | ProjectError::UnknownParam(_)
        | ProjectError::BadValue(_, _)
        | ProjectError::OwnerOnly(_) => (OpenFailKind::Other, "lumap could not read this file."),
    }
}

/// Extracts line and column if a TOML/parse message contains them.
#[must_use]
pub fn extract_line_col(text: &str) -> Option<(usize, usize)> {
    let lower = text.to_ascii_lowercase();
    let idx = lower.find("at line ")?;
    let rest = &lower[idx + "at line ".len()..];
    let (line_part, after_line) = rest.split_once(" column ")?;
    let line: usize = line_part.trim().parse().ok()?;
    let col_digits: String = after_line
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let col: usize = col_digits.parse().ok()?;
    Some((line, col))
}

/// Formats technical details (path, optional line/column, raw message) for *Details* and logs.
#[must_use]
pub fn format_details(path: &Path, err: &ProjectError) -> String {
    let raw = err.to_string();
    match extract_line_col(&raw) {
        Some((line, col)) => format!(
            "Could not open {}\nLine {line}, column {col}\n{raw}",
            path.display()
        ),
        None => format!("Could not open {}\n{raw}", path.display()),
    }
}

/// Finds the newest readable earlier version of this show in `<path>.history`, skipping any
/// copy from a former show that previously lived at `path`.
fn newest_earlier_version(path: &Path) -> Option<PathBuf> {
    let store = versions::Store::of(path);
    let listed = store.listed().ok()?;
    listed
        .into_iter()
        .find(|(v, former)| !former && lumap_core::project::Project::load(&v.file).is_ok())
        .map(|(v, _)| v.file)
}

/// Adjusts `launch` after `first_show`: when no show opened (or opening failed), nothing goes
/// live and any resumed live state from a restart is dropped so the demo never lights a wall.
#[must_use]
pub(crate) fn launch_after_first_show(
    launch: &super::Launch,
    editor: &super::Editor,
    fail: Option<&OpenFailure>,
    default_osc_port: u16,
) -> super::Launch {
    let mut next = launch.clone();
    if fail.is_some() {
        next.resumed = None;
    }
    next.show &= editor.path.is_some();
    next.start_up &= editor.path.is_some();
    next.osc_port = Some(launch.osc_port.unwrap_or(default_osc_port));
    next
}

/// Builds the button label for opening an autosave, adding local `HH:MM` when known.
#[must_use]
pub fn autosave_button_label(auto: &Path) -> String {
    let hm = std::fs::metadata(auto)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| {
            let offset = i64::from(lumap_sources::live_input::localtime::utc_offset());
            let secs = d.as_secs().cast_signed().saturating_add(offset);
            let day = secs.rem_euclid(86_400);
            let hour = day / 3600;
            let min = (day % 3600) / 60;
            format!("{hour:02}:{min:02}")
        });
    match hm {
        Some(time) => format!("Open the autosave from {time}"),
        None => "Open the autosave".into(),
    }
}

fn card_id() -> egui::Id {
    egui::Id::NULL.with("lumap-open-fail-card")
}

fn failed_set_id() -> egui::Id {
    egui::Id::NULL.with("lumap-open-fail-recent")
}

/// Stores an [`OpenFailure`] in `ctx` temp memory and remembers its path for *Recent shows*.
pub fn store(ctx: &egui::Context, fail: OpenFailure) {
    let path = fail.path.clone();
    ctx.data_mut(|d| {
        d.insert_temp(card_id(), fail);
        let mut set = d
            .get_temp::<BTreeSet<PathBuf>>(failed_set_id())
            .unwrap_or_default();
        set.insert(path);
        d.insert_temp(failed_set_id(), set);
    });
}

/// Returns true when `path` failed to open during this session (for *Recent shows*).
#[must_use]
pub fn failed_recently(ctx: &egui::Context, path: &Path) -> bool {
    ctx.data(|d| {
        d.get_temp::<BTreeSet<PathBuf>>(failed_set_id())
            .is_some_and(|set| set.contains(path))
    })
}

/// Clears `path` from the session's failed-recently set (called once the file opens again).
pub fn clear_failed(ctx: &egui::Context, path: &Path) {
    ctx.data_mut(|d| {
        if let Some(mut set) = d.get_temp::<BTreeSet<PathBuf>>(failed_set_id()) {
            if set.remove(path) {
                d.insert_temp(failed_set_id(), set);
            }
        }
    });
}

/// Syncs `slot` into `ctx` before the frame draws (so `start_page` sees it without modifying
/// `PanelState` or `frame.rs`), and clears the failed-recently marker once `open_path` succeeds.
pub fn sync_into(ctx: &egui::Context, slot: &mut Option<OpenFailure>, open_path: Option<&Path>) {
    if let Some(fail) = slot.take() {
        store(ctx, fail);
    }
    if let Some(path) = open_path {
        let active_fail = ctx
            .data(|d| d.get_temp::<OpenFailure>(card_id()))
            .is_some_and(|f| f.path == path);
        if !active_fail {
            clear_failed(ctx, path);
        }
    }
}

/// Syncs any card state back out of `ctx` into `slot` after the frame draws.
pub fn take_back(ctx: &egui::Context, slot: &mut Option<OpenFailure>) {
    *slot = ctx.data(|d| d.get_temp::<OpenFailure>(card_id()));
}

/// Clears any open-failure card currently shown in `ctx`.
pub fn dismiss(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<OpenFailure>(card_id()));
}

/// Draws the "Could not open" card at the top of the welcome page above *Party now*.
/// Returns `true` when the card was rendered.
pub fn card(ui: &mut egui::Ui, actions: &mut Actions) -> bool {
    let Some(mut fail) = ui.ctx().data(|d| d.get_temp::<OpenFailure>(card_id())) else {
        return false;
    };
    let close = ui.input(|i| i.key_pressed(egui::Key::Escape));
    let nothing_focused = ui.memory(|m| m.focused().is_none());
    let mut keep_open = true;
    egui::Frame::new()
        .fill(theme::PANEL)
        .stroke(egui::Stroke::new(1.0, theme::LINE))
        .corner_radius(egui::CornerRadius::same(theme::TOKENS.radius_lg))
        .inner_margin(egui::Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                theme::pill_tone(ui, HEADING, theme::PillTone::Signal);
                ui.label(
                    RichText::new(fail.file_name())
                        .family(theme::strong_family())
                        .color(theme::TOKENS.text),
                );
            });
            ui.add_space(6.0);
            ui.add(
                egui::Label::new(RichText::new(fail.sentence()).color(theme::TOKENS.text)).wrap(),
            );
            ui.add_space(10.0);
            card_actions(ui, &mut fail, nothing_focused, actions, &mut keep_open);
            ui.add_space(6.0);
            ui.collapsing("Details", |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(&fail.details)
                            .monospace()
                            .small()
                            .color(theme::TOKENS.muted),
                    )
                    .wrap(),
                );
                ui.horizontal(|ui| {
                    let copy_label = if fail.copied { "Copied" } else { "Copy" };
                    if ui.small_button(copy_label).clicked() {
                        ui.ctx().copy_text(fail.details.clone());
                        fail.copied = true;
                    }
                });
            });
        });

    if close || !keep_open {
        dismiss(ui.ctx());
        if close {
            actions.leave_home = true;
        }
    } else {
        ui.ctx().data_mut(|d| d.insert_temp(card_id(), fail));
    }
    true
}

fn card_actions(
    ui: &mut egui::Ui,
    fail: &mut OpenFailure,
    nothing_focused: bool,
    actions: &mut Actions,
    keep_open: &mut bool,
) {
    let mut focused_first = fail.focused_once;
    ui.horizontal_wrapped(|ui| {
        let mut claim_focus = |resp: &egui::Response| {
            if !focused_first && nothing_focused {
                resp.request_focus();
                focused_first = true;
            }
        };
        if let (Some(auto), Some(label)) = (&fail.autosave, &fail.autosave_label) {
            let btn = theme::primary_button(ui, label);
            let accessible = label.clone();
            btn.widget_info(move || {
                egui::WidgetInfo::labeled(egui::Role::Button, true, accessible.clone())
            });
            claim_focus(&btn);
            if btn.clicked() {
                actions.open_path = Some(auto.clone());
                *keep_open = false;
            }
        }
        if let Some(version) = &fail.earlier_version {
            let btn = if fail.autosave.is_none() {
                theme::primary_button(ui, OPEN_EARLIER)
            } else {
                ui.button(OPEN_EARLIER)
            };
            btn.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, OPEN_EARLIER));
            claim_focus(&btn);
            if btn.clicked() {
                actions.open_path = Some(version.clone());
                *keep_open = false;
            }
        }
        let choose = if fail.autosave.is_none() && fail.earlier_version.is_none() {
            theme::primary_button(ui, CHOOSE_ANOTHER)
        } else {
            ui.button(CHOOSE_ANOTHER)
        };
        choose.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, CHOOSE_ANOTHER));
        claim_focus(&choose);
        if choose.clicked() {
            actions.open = true;
            *keep_open = false;
        }
        let fresh = ui.button(START_NEW);
        fresh.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, START_NEW));
        if fresh.clicked() {
            actions.new_blank = true;
            *keep_open = false;
        }
    });
    fail.focused_once = focused_first;
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::panels::{start_page, PanelState, StartPageCtx};
    use crate::settings::Settings;
    use crate::update::flow::Banner;
    use crate::update::CheckUi;
    use egui_kittest::kittest::Queryable as _;
    use egui_kittest::Harness;

    #[test]
    fn classify_covers_every_open_failure_kind() {
        let missing = OpenFailure::from_parts(
            Path::new("/shows/Birthday.lumap.toml"),
            &ProjectError::Io(std::io::Error::from(ErrorKind::NotFound)),
            None,
            None,
            None,
        );
        assert_eq!(missing.kind, OpenFailKind::Missing);
        assert!(missing.sentence().contains("Birthday.lumap.toml"));
        assert!(missing
            .sentence()
            .contains("not there any more. It may have been moved or its drive unplugged."));

        let newer = OpenFailure::from_parts(
            Path::new("/shows/Birthday.lumap.toml"),
            &ProjectError::TooNew {
                found: 99,
                supported: 1,
            },
            None,
            None,
            None,
        );
        assert_eq!(newer.kind, OpenFailKind::TooNew);
        assert!(newer
            .sentence()
            .contains("This show was made with a newer lumap. Update lumap to open it."));

        let denied = OpenFailure::from_parts(
            Path::new("/shows/Birthday.lumap.toml"),
            &ProjectError::Io(std::io::Error::from(ErrorKind::PermissionDenied)),
            None,
            None,
            None,
        );
        assert_eq!(denied.kind, OpenFailKind::Unreadable);

        let damaged = OpenFailure::from_parts(
            Path::new("/shows/Birthday.lumap.toml"),
            &ProjectError::Parse("expected '=' at line 12 column 5".into()),
            None,
            None,
            None,
        );
        assert_eq!(damaged.kind, OpenFailKind::Damaged);
        assert!(damaged.sentence().contains(
            "The file is damaged: something in it is not written the way lumap writes it."
        ));
        assert!(
            damaged.details.contains("Line 12, column 5"),
            "{}",
            damaged.details
        );
    }

    struct CardRig {
        settings: Settings,
        panels: PanelState,
        last_actions: Actions,
    }

    fn harness_with_failure(fail: OpenFailure) -> Harness<'static, CardRig> {
        let rig = CardRig {
            settings: Settings {
                recent: vec![fail.path.clone()],
                ..Settings::default()
            },
            panels: PanelState::default(),
            last_actions: Actions::default(),
        };
        Harness::builder()
            .with_size(egui::vec2(960.0, 820.0))
            .build_ui_state(
                move |ui, r: &mut CardRig| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        theme::apply(ui.ctx());
                        store(ui.ctx(), fail.clone());
                        ui.ctx().request_repaint();
                        return;
                    }
                    let mut actions = Actions::default();
                    let check = CheckUi {
                        checking: false,
                        enabled: true,
                        detail: String::new(),
                        install_refused: None,
                    };
                    let ctx = StartPageCtx {
                        monitors: &[],
                        editor_monitor: None,
                        settings: &r.settings,
                        current_show: None,
                        check: &check,
                        banner: &Banner::None,
                        progress: [false; 3],
                        party_refused: None,
                    };
                    start_page(ui, &ctx, &mut r.panels, &mut actions);
                    if actions.open_path.is_some() {
                        r.last_actions.open_path = actions.open_path;
                    }
                    r.last_actions.open |= actions.open;
                    r.last_actions.new_blank |= actions.new_blank;
                    r.last_actions.leave_home |= actions.leave_home;
                },
                rig,
            )
    }

    #[test]
    fn card_shows_broken_file_actions_and_leaves_file_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let broken = dir.path().join("Birthday.lumap.toml");
        std::fs::write(&broken, "not = [valid toml").unwrap();
        let auto = dir.path().join("Birthday.lumap.toml.autosave");
        lumap_core::project::demo_project().save(&auto).unwrap();
        let err = lumap_core::project::Project::load(&broken).unwrap_err();
        let fail = OpenFailure::from_parts(
            &broken,
            &err,
            Some(auto.clone()),
            Some("Open the autosave from 21:40".into()),
            None,
        );

        let mut h = harness_with_failure(fail);
        h.run_steps(3);
        assert!(h.query_by_label(HEADING).is_some());
        assert!(h
            .query_all_by_label_contains("Birthday.lumap.toml")
            .next()
            .is_some());
        assert!(h.query_by_label_contains("could not be opened").is_some());
        assert!(h.query_by_label("Open the autosave from 21:40").is_some());
        assert!(h.query_by_label(CHOOSE_ANOTHER).is_some());
        assert!(h.query_by_label(START_NEW).is_some());

        // Broken file is untouched.
        assert_eq!(
            std::fs::read_to_string(&broken).unwrap(),
            "not = [valid toml"
        );

        // Pressing Open the autosave asks to open the autosave path.
        h.get_by_label("Open the autosave from 21:40").click();
        h.run_steps(2);
        assert_eq!(
            h.state().last_actions.open_path.as_deref(),
            Some(auto.as_path())
        );
    }

    #[test]
    fn escape_dismisses_the_card_and_leaves_welcome_page() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("Gone.lumap.toml");
        let fail = OpenFailure::from_parts(
            &missing,
            &ProjectError::Io(std::io::Error::from(ErrorKind::NotFound)),
            None,
            None,
            None,
        );
        let mut h = harness_with_failure(fail);
        h.run_steps(3);
        assert!(h.query_by_label(HEADING).is_some());
        h.input_mut().events.push(egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(2);
        assert!(h.query_by_label(HEADING).is_none());
        assert!(h.state().last_actions.leave_home);
    }

    #[test]
    fn newer_lumap_card_explains_and_start_new_works() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Future.lumap.toml");
        std::fs::write(&path, "schema_version = 999\n").unwrap();
        let err = lumap_core::project::Project::load(&path).unwrap_err();
        let fail = OpenFailure::for_path(&path, &err);
        assert_eq!(fail.kind, OpenFailKind::TooNew);

        let mut h = harness_with_failure(fail);
        h.run_steps(3);
        assert!(h
            .query_by_label_contains("This show was made with a newer lumap.")
            .is_some());
        h.get_by_label(START_NEW).click();
        h.run_steps(2);
        assert!(h.state().last_actions.new_blank);
    }

    #[test]
    fn first_show_never_exits_on_broken_missing_newer_or_startup_last_show() {
        let dir = tempfile::tempdir().unwrap();
        let broken = dir.path().join("broken.lumap.toml");
        std::fs::write(&broken, "[[bad toml").unwrap();
        let newer = dir.path().join("newer.lumap.toml");
        std::fs::write(&newer, "schema_version = 999\n").unwrap();
        let missing = dir.path().join("missing.lumap.toml");

        let base_launch =
            |project: Option<PathBuf>, show: bool, start_up: bool| crate::editor::Launch {
                project,
                new_show: false,
                open_show: false,
                check_updates: false,
                osc_port: None,
                show,
                restart_on_stall: None,
                remote_port: None,
                lab: None,
                resumed: None,
                start_up,
            };

        for (path, kind) in [
            (&broken, OpenFailKind::Damaged),
            (&newer, OpenFailKind::TooNew),
            (&missing, OpenFailKind::Missing),
        ] {
            let (ed, fail) = crate::editor::first_show(
                &base_launch(Some(path.clone()), false, false),
                &Settings::default(),
            );
            assert!(ed.path.is_none(), "must not adopt failed show path");
            let fail = fail.unwrap();
            assert_eq!(fail.kind, kind);
        }

        // `lumap show --start-up` with a broken last show keeps editor.path None so the projector
        // stays black and never goes live with the demo.
        let settings = Settings {
            recent: vec![broken.clone()],
            ..Settings::default()
        };
        let (ed, fail) = crate::editor::first_show(&base_launch(None, true, true), &settings);
        assert!(ed.path.is_none());
        assert_eq!(fail.unwrap().kind, OpenFailKind::Damaged);
        assert_eq!(std::fs::read_to_string(&broken).unwrap(), "[[bad toml");
    }

    #[test]
    fn opened_safety_copy_is_autosaved_beside_it_without_overwriting_originals() {
        use lumap_core::params::ParamValue;
        use std::time::{Duration, Instant};

        let _settings = crate::editor::ui_tests::settings_guard();
        let dir = tempfile::tempdir().unwrap();
        let show_dir = dir.path().join("gone-drive");
        std::fs::create_dir_all(&show_dir).unwrap();
        // Resolve Windows 8.3 short aliases (e.g. RUNNER~1) before the folder is removed so the
        // offline path hashes identically to the canonicalized online path.
        let show_dir = std::fs::canonicalize(show_dir).unwrap();
        let show_path = show_dir.join("friday.lumap.toml");
        let original = lumap_core::project::demo_project();
        original.save(&show_path).unwrap();

        let fb = autosave::fallback_autosave_path(&show_path).unwrap();
        autosave::write(&original, &fb, "original-writer").unwrap();
        let fb_bytes_before = std::fs::read(&fb).unwrap();

        // Place an older copy beside it written by a different session.
        let older = autosave::autosave_path(&fb);
        let mut older_proj = original.clone();
        older_proj.name = "older copy".into();
        autosave::write(&older_proj, &older, "older-writer").unwrap();
        let older_bytes_before = std::fs::read(&older).unwrap();

        // Original show folder goes away.
        std::fs::remove_dir_all(&show_dir).unwrap();

        // Open the safety copy (as the "Open the autosave" button does).
        let mut ed = crate::editor::Editor::open(&fb).unwrap();
        ed.autosave = autosave::Autosave::new(Duration::ZERO);
        assert!(
            ed.save().is_err(),
            "Save must never overwrite an opened safety copy"
        );

        // Edit and let autosave run on the test clock.
        assert!(ed.set_param("/show/master", ParamValue::Number(0.25)));
        let now = Instant::now() + Duration::from_secs(15);
        assert!(ed.maybe_autosave(now));
        ed.flush_disk_writer();

        // Opened copy and older copy are untouched byte for byte.
        assert_eq!(std::fs::read(&fb).unwrap(), fb_bytes_before);
        assert_eq!(std::fs::read(&older).unwrap(), older_bytes_before);

        // New file exists in safety-copies folder with the edit and is discoverable on restart.
        let new_copy = ed.autosaved.clone().unwrap();
        assert_ne!(new_copy, fb);
        assert_ne!(new_copy, older);
        assert!(new_copy.is_file());
        assert_eq!(new_copy.parent(), fb.parent());
        assert!(
            (lumap_core::project::Project::load(&new_copy)
                .unwrap()
                .master
                - 0.25)
                .abs()
                < 1e-6
        );
        assert!(
            autosave::fallback_session_paths(&show_path).contains(&new_copy),
            "restart discovery must find the new safety copy"
        );

        // Notice names the folder in plain words, not the full path.
        assert!(
            ed.status.contains(autosave::FALLBACK_DIR_NAME),
            "status must name the safety-copies folder: {}",
            ed.status
        );
        let fb_dir_text = fb.parent().unwrap().display().to_string();
        assert!(
            !ed.status.contains(&fb_dir_text),
            "status must not dump the full path: {}",
            ed.status
        );

        // Save As failure keeps the new safety copy.
        let bad_target = dir.path().join("is-a-dir");
        std::fs::create_dir_all(&bad_target).unwrap();
        assert!(ed.save_as(&bad_target).is_err());
        assert!(
            new_copy.is_file(),
            "failed Save As must keep new safety copy"
        );

        // Save As success writes and flushes the chosen file, removes only the new safety copy,
        // and leaves the opened copy and older copy intact byte for byte.
        let elsewhere = dir.path().join("elsewhere.lumap.toml");
        ed.save_as(&elsewhere).unwrap();
        assert!(
            (lumap_core::project::Project::load(&elsewhere)
                .unwrap()
                .master
                - 0.25)
                .abs()
                < 1e-6
        );
        assert!(!new_copy.exists(), "new safety copy removed after Save As");
        assert_eq!(std::fs::read(&fb).unwrap(), fb_bytes_before);
        assert_eq!(std::fs::read(&older).unwrap(), older_bytes_before);

        let _ = std::fs::remove_file(&fb);
        let _ = std::fs::remove_file(&older);
    }

    #[test]
    fn opened_safety_copy_reuses_its_own_session_file_and_reports_unwritable_folder() {
        use lumap_core::params::ParamValue;
        use std::time::{Duration, Instant};

        let _settings = crate::editor::ui_tests::settings_guard();
        let fb_dir = autosave::fallback_dir().unwrap();
        std::fs::create_dir_all(&fb_dir).unwrap();
        let fb = fb_dir.join("test-unwritable-copy.lumap.toml.autosave");
        let original = lumap_core::project::demo_project();
        autosave::write(&original, &fb, "orig-writer").unwrap();
        let fb_bytes = std::fs::read(&fb).unwrap();

        let mut ed = crate::editor::Editor::open(&fb).unwrap();
        ed.autosave = autosave::Autosave::new(Duration::ZERO);
        let t0 = Instant::now();
        assert!(ed.set_param("/show/master", ParamValue::Number(0.41)));
        assert!(ed.maybe_autosave(t0 + Duration::from_secs(15)));
        ed.flush_disk_writer();
        let first_copy = ed.autosaved.clone().unwrap();

        // A second edit reuses the same session file rather than spamming copies.
        assert!(ed.set_param("/show/master", ParamValue::Number(0.62)));
        assert!(ed.maybe_autosave(t0 + Duration::from_secs(30)));
        ed.flush_disk_writer();
        assert_eq!(ed.autosaved.as_ref(), Some(&first_copy));
        assert!(
            (lumap_core::project::Project::load(&first_copy)
                .unwrap()
                .master
                - 0.62)
                .abs()
                < 1e-6
        );
        assert_eq!(std::fs::read(&fb).unwrap(), fb_bytes);

        // Check fallback-folder detection helper and BOTH_FAILED notice wording cleanly.
        assert!(autosave::is_in_fallback_dir(&fb));
        let blocker = fb_dir.join("blocked-dir");
        std::fs::write(&blocker, b"not a directory").unwrap();
        let blocked_child = blocker.join("copy.lumap.toml.autosave");
        assert!(!autosave::is_in_fallback_dir_of(&blocked_child, &fb_dir));
        let mut ed2 = crate::editor::Editor::open(&fb).unwrap();
        ed2.path = Some(blocked_child);
        ed2.autosave = autosave::Autosave::new(Duration::ZERO);
        assert!(ed2.set_param("/show/master", ParamValue::Number(0.11)));
        assert!(ed2.dirty);
        assert!(ed2.maybe_autosave(t0 + Duration::from_secs(45)));
        ed2.flush_disk_writer();
        assert!(ed2.problem.is_some());
        assert!(ed2.status.contains("Could not save a safety copy:"));
        if let Some(fb2) = ed2.autosave.fallback_path() {
            let _ = std::fs::remove_file(fb2);
        }

        let _ = std::fs::remove_file(&first_copy);
        let _ = std::fs::remove_file(&fb);
        let _ = std::fs::remove_file(&blocker);
    }

    #[test]
    fn for_path_skips_replaced_autosave_and_former_or_broken_history_versions() {
        let dir = tempfile::tempdir().unwrap();
        let show = dir.path().join("Room.lumap.toml");
        let original = lumap_core::project::demo_project();
        let store = versions::Store::of(&show);
        // Keep a valid copy from a former show, then mark it replaced.
        store
            .keep(&original.to_toml().unwrap(), 100, versions::Why::Saved)
            .unwrap();
        store
            .keep("not = [valid toml", 110, versions::Why::Replaced)
            .unwrap();
        // Keep a replaced autosave from a former show.
        let aside = autosave::replaced_path(&show, 1);
        original.save(&aside).unwrap();
        std::fs::write(&show, "not = [valid toml").unwrap();
        let err = lumap_core::project::Project::load(&show).unwrap_err();
        let fail = OpenFailure::for_path(&show, &err);
        assert_eq!(fail.autosave, None, "replaced autosave must not be offered");
        assert_eq!(
            fail.earlier_version, None,
            "former/unreadable history version must not be offered"
        );
    }

    #[test]
    fn launch_after_first_show_clears_resumed_show_and_startup_on_failure() {
        let launch = crate::editor::Launch {
            project: Some(PathBuf::from("broken.lumap.toml")),
            new_show: false,
            open_show: false,
            check_updates: false,
            osc_port: None,
            show: true,
            restart_on_stall: None,
            remote_port: None,
            lab: None,
            resumed: Some(crate::editor::Resumed {
                windows: vec!["left".into()],
                show: true,
                ..crate::editor::Resumed::default()
            }),
            start_up: true,
        };
        let editor = crate::editor::Editor::new(lumap_core::project::demo_project(), None);
        let fail = OpenFailure::from_parts(
            Path::new("broken.lumap.toml"),
            &ProjectError::Parse("bad".into()),
            None,
            None,
            None,
        );
        let next = launch_after_first_show(&launch, &editor, Some(&fail), 9123);
        assert!(next.resumed.is_none(), "must drop resumed live state");
        assert!(!next.show && !next.start_up, "must not go live with demo");
        assert_eq!(next.osc_port, Some(9123));
    }

    #[test]
    fn sync_into_clears_recent_failed_marker_once_repaired_show_opens() {
        let ctx = egui::Context::default();
        let path = PathBuf::from("repaired.lumap.toml");
        let fail =
            OpenFailure::from_parts(&path, &ProjectError::Parse("bad".into()), None, None, None);
        let mut slot = Some(fail);
        sync_into(&ctx, &mut slot, None);
        assert!(failed_recently(&ctx, &path));
        // Card dismissed and the repaired file opens successfully: marker clears.
        dismiss(&ctx);
        sync_into(&ctx, &mut slot, Some(&path));
        assert!(!failed_recently(&ctx, &path));
    }
}
