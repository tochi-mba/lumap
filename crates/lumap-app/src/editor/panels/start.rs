//! The start page: what lumap shows before a show is open, or from Menu > Home. Three paths:
//! try the demo, set up my room (projector, scan, effect), or open a show.

use super::super::MonitorInfo;
use super::{Actions, PanelState};
use crate::settings::Settings;
use crate::update::flow::Banner;
use crate::update::CheckUi;
use eframe::egui::{self, RichText};

mod recent_preview;

/// Inputs for rendering the start page.
pub struct StartPageCtx<'a> {
    /// Detected connected monitors / projectors.
    pub monitors: &'a [MonitorInfo],
    /// The display this window is on, when known.
    pub editor_monitor: Option<&'a str>,
    /// Persisted application settings (recent shows, etc.).
    pub settings: &'a Settings,
    /// Path or label of the currently open show, if any.
    pub current_show: Option<&'a str>,
    /// UI state of the background update check.
    pub check: &'a CheckUi,
    /// Banner state for available updates.
    pub banner: &'a Banner,
    /// How far the open show is through setting up a room: a projector, a scan, an effect.
    /// All false for a fresh demo or an empty show.
    pub progress: [bool; 3],
}

/// The demo, the one way to try lumap with nothing plugged in.
pub const TRY_DEMO: &str = "Start from the demo";
/// The option beside it for the simplest demo.
pub const ONE_PROJECTOR: &str = "One projector only";
/// The one button that looks for displays again.
pub const RESCAN: &str = "Rescan displays";
/// The three path headings, in order.
pub const PATHS: [&str; 3] = ["Try it", "Set up my room", "Open a show"];
/// The steps of setting up a room, as the progress row names them.
pub const STEPS: [&str; 3] = ["1. Projector", "2. Scan", "3. Effect"];

/// The button that starts an empty show.
pub const EMPTY_ROOM: &str = "New Empty Room";
/// The one bright button on the welcome page when a previous session is available.
pub const CONTINUE_LAST_NIGHT_BUTTON: &str = "Put last night's show back on the wall";
/// Secondary choice to dismiss the last-night reminder and start fresh without deleting files.
pub const START_FRESH_INSTEAD: &str = "Start fresh instead";

/// How wide the buttons of setting up a room are, so they stand in one column.
const BUTTON_WIDTH: f32 = 168.0;

/// "1 projector", "2 projectors".
pub fn projectors(n: usize) -> String {
    format!("{n} projector{}", if n == 1 { "" } else { "s" })
}

/// The displays in plain words, and which of them this window is on.
fn displays_found(monitors: &[MonitorInfo], editor_monitor: Option<&str>) -> String {
    if monitors.is_empty() {
        return "No displays found yet.".into();
    }
    let here = editor_monitor
        .and_then(|name| monitors.iter().position(|m| m.name == name))
        .unwrap_or(0);
    let list: Vec<String> = monitors
        .iter()
        .enumerate()
        .map(|(i, m)| {
            format!(
                "{} ({}x{}{})",
                super::steps::setup::display_name(m),
                m.width,
                m.height,
                if i == here { ", this screen" } else { "" }
            )
        })
        .collect();
    format!("Displays found: {}", list.join(", "))
}

/// What a step of setting up a room says: one is done only when every step before it is, so
/// they always fill in from the left.
fn step_label(i: usize, progress: [bool; 3]) -> (String, bool) {
    let done = progress[..=i].iter().all(|d| *d);
    (
        format!("{}{}", STEPS[i], if done { " (done)" } else { "" }),
        done,
    )
}

/// Draws the start page over the whole window.
pub fn start_page(
    ui: &mut egui::Ui,
    ctx: &StartPageCtx<'_>,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let StartPageCtx {
        monitors,
        editor_monitor,
        settings,
        current_show,
        check,
        banner,
        progress,
    } = *ctx;
    let saved_mappings = state.saved_mappings.clone();
    let vp_w = ui.ctx().content_rect().width();
    let pad = if vp_w < 700.0 { 16 } else { 32 };
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(crate::theme::INK)
                .inner_margin(egui::Margin::same(pad)),
        )
        .show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.set_max_width(ui.available_width().min(820.0));
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        header(ui);
                        ui.add_space(20.0);
                        let has_last_night = continue_last_night_card(ui, ctx, actions);
                        if has_last_night {
                            ui.add_space(16.0);
                        }
                        let displays = displays_found(monitors, editor_monitor);
                        start_card(
                            ui,
                            monitors,
                            &displays,
                            current_show,
                            progress,
                            !has_last_night,
                            actions,
                        );
                        if !saved_mappings.is_empty() || state.deleted_room.is_some() {
                            ui.add_space(16.0);
                            spots_card(ui, &saved_mappings, state.deleted_room.as_ref(), actions);
                        }
                        ui.add_space(16.0);
                        recent_card(ui, settings, actions);
                        ui.add_space(16.0);
                        card(ui, |ui| super::looks::welcome_row(ui, actions));
                        ui.add_space(16.0);
                        if *banner != Banner::None {
                            card(ui, |ui| {
                                crate::theme::section_header(ui, "App update");
                                ui.horizontal_wrapped(|ui| {
                                    super::update_banner(ui, banner, actions);
                                });
                                ui.label(
                                    RichText::new(
                                        "Downloads are verified. You decide when to install.",
                                    )
                                    .weak()
                                    .small(),
                                );
                            });
                            ui.add_space(16.0);
                        }
                        footer(ui, settings, state, actions, check);
                    });
                });
            });
        });
}

fn header(ui: &mut egui::Ui) {
    // The art belongs to the built-in scene collection. Decode once, never on a show frame.
    if ui.available_width() < 640.0 {
        heading(ui);
        return;
    }
    ui.horizontal(|ui| {
        let width = ui.available_width();
        ui.allocate_ui_with_layout(
            egui::vec2(width * 0.55, 116.0),
            egui::Layout::top_down(egui::Align::Min),
            heading,
        );
        let size = egui::vec2(ui.available_width(), 116.0);
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let key = egui::Id::unique("welcome-scene");
        let tex = ui
            .data(|d| d.get_temp::<egui::TextureHandle>(key))
            .or_else(|| {
                let frame = lumap_sources::generator::render_sized(
                    lumap_core::project::GeneratorKind::AstrolabeVault,
                    1.5,
                    [1.0; 4],
                    320,
                    180,
                );
                let pixels = egui::ColorImage::from_rgba_unmultiplied([320, 180], &frame.rgba);
                let tex =
                    ui.ctx()
                        .load_texture("Astrolabe vault", pixels, egui::TextureOptions::LINEAR);
                ui.data_mut(|d| d.insert_temp(key, tex.clone()));
                Some(tex)
            });
        if let Some(tex) = tex {
            let aspect = rect.aspect_ratio() / tex.aspect_ratio();
            let uv = egui::Rect::from_center_size(
                egui::pos2(0.5, 0.5),
                egui::vec2(aspect.min(1.0), aspect.recip().min(1.0)),
            );
            egui::Image::new(&tex)
                .uv(uv)
                .corner_radius(12)
                .paint_at(ui, rect);
        }
    });
}

fn heading(ui: &mut egui::Ui) {
    ui.label(
        RichText::new("REX TECHNOLOGIES")
            .size(11.0)
            .family(crate::theme::strong_family())
            .color(crate::theme::SIGNAL),
    );
    ui.label(
        RichText::new("Welcome to lumap")
            .size(32.0)
            .family(crate::theme::strong_family()),
    );
    ui.label(
        RichText::new(
            "Turn walls, objects and stages into a canvas. Try a scene or connect your first projector.",
        )
        .weak(),
    );
}

/// A rounded panel on the ink page.
fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(crate::theme::PANEL)
        .stroke(egui::Stroke::new(1.0, crate::theme::LINE))
        .corner_radius(egui::CornerRadius::same(crate::theme::TOKENS.radius_lg))
        .inner_margin(egui::Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

fn start_card(
    ui: &mut egui::Ui,
    monitors: &[MonitorInfo],
    displays: &str,
    current_show: Option<&str>,
    progress: [bool; 3],
    allow_primary_highlight: bool,
    actions: &mut Actions,
) {
    card(ui, |ui| {
        if let Some(name) = current_show {
            if crate::theme::primary_button(ui, &format!("Continue editing {name}")).clicked() {
                actions.leave_home = true;
            }
            ui.add_space(10.0);
        }
        try_it(
            ui,
            monitors,
            actions,
            allow_primary_highlight && current_show.is_none(),
        );
        ui.add_space(12.0);
        set_up_my_room(
            ui,
            monitors.len().saturating_sub(1),
            displays,
            allow_primary_highlight && current_show.is_none() && monitors.len() > 1,
            progress,
            actions,
        );
        ui.add_space(12.0);
        crate::theme::section_header(ui, PATHS[2]);
        ui.label(
            RichText::new(
                "A show you saved, or your own videos and pictures. Recent shows are below.",
            )
            .weak()
            .small(),
        );
        ui.horizontal_wrapped(|ui| {
            if ui.button("Open a show...").clicked() {
                actions.open = true;
            }
            if ui
                .button("Add media…")
                .on_hover_text("Start a new show with your own videos or pictures")
                .clicked()
            {
                actions.add_media = true;
                actions.leave_home = true;
            }
            let ctx = ui.ctx().clone();
            super::dialogs::help_topics::help_link_button(
                ui,
                "New here? Follow the first show",
                "Your first show",
                super::dialogs::help_topics::FIRST_SHOW_TARGET,
                super::dialogs::help_topics::is_show_mode(&ctx),
                super::dialogs::help_topics::has_open_outputs(&ctx),
            );
        });
    });
}

/// Path 1: the demo. With no projector plugged in it plays in the Wall Sim preview.
fn try_it(ui: &mut egui::Ui, monitors: &[MonitorInfo], actions: &mut Actions, fresh: bool) {
    crate::theme::section_header(ui, PATHS[0]);
    let no_projector = monitors.len() <= 1;
    ui.label(
        RichText::new(if no_projector {
            "No projector needed: a ready-made room with surfaces and looks plays in the Wall Sim \
             preview window."
        } else {
            "No setup needed: a ready-made room with surfaces and looks, on the displays you have."
        })
        .weak()
        .small(),
    );
    let one_key = ui.make_persistent_id("lumap-welcome-one-projector");
    let mut one: bool = ui.data(|d| d.get_temp(one_key)).unwrap_or(false);
    ui.horizontal_wrapped(|ui| {
        let demo = if fresh && no_projector {
            crate::theme::primary_button(ui, TRY_DEMO)
        } else {
            ui.button(TRY_DEMO)
        };
        if demo
            .on_hover_text("Two projectors side by side with blended edges, or one if ticked")
            .clicked()
        {
            actions.load_demo = Some(if one { 1 } else { 2 });
            if no_projector {
                actions.open_wall_sim = Some(true);
            }
        }
        if ui
            .checkbox(&mut one, ONE_PROJECTOR)
            .on_hover_text("The simplest demo: one projector on one wall")
            .changed()
        {
            ui.data_mut(|d| d.insert_temp(one_key, one));
        }
    });
}

/// Path 2: projector, scan, effect, with where the open show is on that road. `extra` is how
/// many displays there are besides this one.
fn set_up_my_room(
    ui: &mut egui::Ui,
    extra: usize,
    displays: &str,
    highlight_create: bool,
    progress: [bool; 3],
    actions: &mut Actions,
) {
    crate::theme::section_header(ui, PATHS[1]);
    progress_and_displays(ui, displays, progress, actions);
    let wide = |text: &str| egui::Button::new(text).min_size(egui::vec2(BUTTON_WIDTH, 0.0));
    egui::Grid::new("lumap-welcome-setup")
        .num_columns(2)
        .spacing([10.0, 6.0])
        .show(ui, |ui| {
            if extra > 0 {
                let text = format!("Create {}", projectors(extra));
                let btn = if highlight_create {
                    crate::theme::primary_button_wide(ui, &text, BUTTON_WIDTH)
                } else {
                    ui.add(wide(&text))
                };
                if btn.clicked() {
                    actions.new_for_displays = true;
                }
                needs(
                    ui,
                    "1. A new show with one projector for each display besides this one.",
                );
                ui.end_row();
                if ui.add(wide(EMPTY_ROOM)).clicked() {
                    actions.new_blank = true;
                }
                needs(
                    ui,
                    "1. Or a new show with nothing in it: add the projectors yourself.",
                );
            } else {
                if ui.add(wide(EMPTY_ROOM)).clicked() {
                    actions.new_blank = true;
                }
                needs(
                    ui,
                    "1. Only this screen is connected: plug in your projector and press Rescan \
                     displays, or start empty and add it later.",
                );
            }
            ui.end_row();
            if ui.add(wide("Scan my room")).clicked() {
                actions.quick_scan_room = true;
            }
            needs(
                ui,
                "2. Needs a projector and a camera. The projector shows stripes for about 20 \
                 seconds while the camera learns the room.",
            );
            ui.end_row();
            if ui.add(wide("Snow on wall")).clicked() {
                actions.quick_room_effect = Some(lumap_core::project::RoomEffect::Snow);
            }
            needs(
                ui,
                "3. Needs nothing to start: snow falls on your projector now, and settles on \
                 ledges and objects once the room is scanned.",
            );
            ui.end_row();
            if ui.add(wide("Set up Ambient room")).clicked() {
                actions.quick_open_ambient = true;
            }
            needs(
                ui,
                "3. Needs nothing to start: calm looks, clocks and widgets for when no show runs.",
            );
            ui.end_row();
            if ui.add(wide("Play Room Breaker")).clicked() {
                actions.quick_play_game = true;
            }
            needs(
                ui,
                "3. A bat-and-ball game on your surfaces. No projector? It plays in the preview \
                 window.",
            );
            ui.end_row();
        });
}

/// Where the open show is on the road to a room, and the displays, said once with one Rescan.
fn progress_and_displays(
    ui: &mut egui::Ui,
    displays: &str,
    progress: [bool; 3],
    actions: &mut Actions,
) {
    ui.horizontal_wrapped(|ui| {
        for i in 0..STEPS.len() {
            let (step, done) = step_label(i, progress);
            let tone = if done {
                crate::theme::PillTone::Signal
            } else {
                crate::theme::PillTone::Neutral
            };
            crate::theme::pill_tone(ui, &step, tone).on_hover_text(if done {
                "Done in the open show"
            } else {
                "Still to do"
            });
        }
    });
    ui.add_space(4.0);
    // The displays, said once, with the one Rescan.
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(displays).weak().small());
        if ui
            .small_button(RESCAN)
            .on_hover_text("Look again for projectors and screens you just plugged in")
            .clicked()
        {
            actions.rescan_displays = true;
        }
    });
}

/// What a start-page action needs first, beside its button.
fn needs(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).weak().small()).wrap());
}

fn spots_card(
    ui: &mut egui::Ui,
    saved_mappings: &[crate::mappings::SavedMapping],
    deleted: Option<&crate::mappings::SavedMapping>,
    actions: &mut Actions,
) {
    let all_key = ui.make_persistent_id("lumap-welcome-spots-all");
    card(ui, |ui| {
        let mut show_all: bool = ui.data(|d| d.get_temp(all_key)).unwrap_or(false);
        crate::theme::section_header(ui, "Start from a saved spot");
        ui.label(
            RichText::new("Recall a mapped room & projector calibration into a fresh show.")
                .weak()
                .small(),
        );
        ui.add_space(6.0);
        if let Some(room) = deleted {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("Deleted the room {}.", room.name)).weak());
                if ui.small_button("Bring it back").clicked() {
                    actions.bring_back_room = true;
                }
            });
        }
        let limit = if show_all { saved_mappings.len() } else { 6 };
        for m in saved_mappings.iter().take(limit) {
            ui.horizontal(|ui| {
                let label = format!(
                    "{}: {}, {}{}",
                    m.name,
                    lumap_core::words::count(m.outputs, "projector"),
                    lumap_core::words::count(m.surfaces, "surface"),
                    if m.has_scan { ", scanned" } else { "" }
                );
                let mut b = ui.button(label);
                if !m.note.is_empty() {
                    b = b.on_hover_text(&m.note);
                }
                if b.clicked() {
                    actions.start_from_mapping = Some(m.path.clone());
                }
                if !m.note.is_empty() {
                    ui.label(RichText::new(&m.note).weak().small());
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if super::delete_room::button(ui, m) {
                        actions.delete_mapping = Some(m.slug.clone());
                    }
                });
            });
        }
        if saved_mappings.len() > 6
            && ui
                .small_button(if show_all {
                    "Show fewer spots".to_string()
                } else {
                    format!("Show all spots ({})", saved_mappings.len())
                })
                .clicked()
        {
            show_all = !show_all;
            ui.data_mut(|d| d.insert_temp(all_key, show_all));
        }
    });
}

fn recent_card(ui: &mut egui::Ui, settings: &Settings, actions: &mut Actions) {
    let recent = super::shell::cached_existing_recent(ui.ctx(), settings);
    if settings.recent.is_empty() {
        return;
    }
    let all_key = ui.make_persistent_id("lumap-welcome-recent-all");
    card(ui, |ui| {
        let mut show_all: bool = ui.data(|d| d.get_temp(all_key)).unwrap_or(false);
        crate::theme::section_header(ui, "Recent shows");
        let limit = if show_all { settings.recent.len() } else { 6 };
        let visible_paths = settings
            .recent
            .iter()
            .take(limit)
            .filter(|path| recent.contains(path))
            .cloned()
            .collect::<Vec<_>>();
        let previews = recent_preview::load(ui.ctx(), &visible_paths);
        for p in settings.recent.iter().take(limit) {
            let name = p.file_name().map_or_else(
                || p.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            );
            let exists = recent.contains(p);
            ui.horizontal_wrapped(|ui| {
                if exists {
                    recent_preview::paint(ui, previews.get(p));
                    if ui
                        .button(&name)
                        .on_hover_text(p.display().to_string())
                        .clicked()
                    {
                        actions.open_path = Some(p.clone());
                    }
                } else {
                    ui.label(RichText::new(&name).color(crate::theme::WARNING))
                        .on_hover_text(p.display().to_string());
                    if ui
                        .small_button("Find show")
                        .on_hover_text("Open the show from its new location")
                        .clicked()
                    {
                        actions.open = true;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let del = ui
                        .small_button("Hide")
                        .on_hover_text(format!("Take {name} off this list. The file stays."));
                    let lbl = format!("Hide {name} from recent shows");
                    del.widget_info(move || {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, lbl.clone())
                    });
                    if del.clicked() {
                        actions.remove_recent = Some(p.clone());
                    }
                });
            });
            if let Some(dir) = p.parent() {
                let location = dir.display().to_string();
                ui.add(egui::Label::new(RichText::new(&location).weak().small()).truncate())
                    .on_hover_text(location);
            }
        }
        if settings.recent.len() > 6
            && ui
                .small_button(if show_all {
                    "Show fewer recent shows".to_string()
                } else {
                    format!("Show all recent shows ({})", settings.recent.len())
                })
                .clicked()
        {
            show_all = !show_all;
            ui.data_mut(|d| d.insert_temp(all_key, show_all));
        }
    });
}

fn footer(
    ui: &mut egui::Ui,
    settings: &Settings,
    state: &mut PanelState,
    actions: &mut Actions,
    check: &CheckUi,
) {
    ui.horizontal_wrapped(|ui| {
        let mut show = !settings.skip_welcome;
        if ui
            .checkbox(&mut show, "Show this page when lumap opens")
            .changed()
        {
            actions.start_page = Some(show);
        }
        ui.add_space(8.0);
        super::settings::text_size(ui, settings, actions);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            super::settings::check_button(ui, check, actions, "Check for updates");
            if ui.small_button("Settings…").clicked() {
                state.settings_open = true;
            }
            if ui.small_button("Shortcuts").clicked() {
                state.help = true;
            }
            ui.label(
                RichText::new(concat!("lumap ", env!("CARGO_PKG_VERSION")))
                    .weak()
                    .small(),
            );
        });
    });
    if check.checking
        || check.detail.contains("up to date")
        || check.detail.contains("Couldn't check")
    {
        ui.label(RichText::new(&check.detail).weak().small());
    }
}

fn cached_2s<K: Clone + PartialEq + Send + Sync + 'static, V: Clone + Send + Sync + 'static>(
    ctx: &egui::Context,
    id: &str,
    key: K,
    compute: impl FnOnce() -> V,
) -> V {
    #[derive(Clone)]
    struct Entry<K, V>(std::time::Instant, K, V);
    let cache_id = egui::Id::NULL.with(id);
    let now = std::time::Instant::now();
    if let Some(hit) = ctx.data(|d| d.get_temp::<Entry<K, V>>(cache_id)) {
        if hit.1 == key && now.saturating_duration_since(hit.0).as_secs() < 2 {
            return hit.2;
        }
    }
    let value = compute();
    ctx.data_mut(|d| d.insert_temp(cache_id, Entry(now, key, value.clone())));
    value
}

fn continue_last_night_card(
    ui: &mut egui::Ui,
    ctx: &StartPageCtx<'_>,
    actions: &mut Actions,
) -> bool {
    let (last, trouble) = cached_2s(
        ui.ctx(),
        "lumap-welcome-ln",
        ctx.settings.last_night.clone(),
        || ctx.settings.effective_last_night(),
    );
    let dismiss_key = egui::Id::NULL.with("lumap-welcome-dismiss-ln");
    let err_key = egui::Id::NULL.with("lumap-welcome-dismiss-ln-err");
    if let Some(last) = last {
        if ui.data(|d| d.get_temp::<u64>(dismiss_key)) == Some(last.saved_at_unix) {
            return false;
        }
        render_last_night_card(ui, &last, ctx, dismiss_key, actions);
        return true;
    }
    let Some(msg) = trouble.filter(|_| !ui.data(|d| d.get_temp::<bool>(err_key)).unwrap_or(false))
    else {
        return false;
    };
    card(ui, |ui| {
        crate::theme::section_header(ui, "Continue last night");
        crate::theme::notice(ui, &msg, crate::theme::WARNING);
        ui.add_space(6.0);
        if ui
            .add(egui::Button::new("Dismiss notice").min_size(egui::vec2(0.0, 26.0)))
            .clicked()
        {
            ui.data_mut(|d| d.insert_temp(err_key, true));
        }
    });
    true
}

fn render_last_night_card(
    ui: &mut egui::Ui,
    last: &crate::recover::LastNight,
    ctx: &StartPageCtx<'_>,
    dismiss_key: egui::Id,
    actions: &mut Actions,
) {
    let show = last.display_show_name();
    let when = crate::recover::format_time_ago(last.saved_at_unix, crate::recover::now_unix_secs());
    let file_ok = last.path.as_deref().is_some_and(|p| {
        cached_2s(ui.ctx(), "lumap-welcome-ln-file", p.to_path_buf(), || {
            p.is_file()
        })
    });
    let report = lumap_session::resume::preview_windows_on_monitors(
        &last.windows,
        ctx.monitors,
        ctx.editor_monitor,
    );
    let (readout, warn) = report.readout_lines(
        last.windows.len(),
        ctx.monitors,
        super::steps::setup::display_name,
    );

    card(ui, |ui| {
        crate::theme::section_header(ui, "Continue last night");
        ui.add(
            egui::Label::new(
                RichText::new(format!("{show} — last saved {when}"))
                    .family(crate::theme::strong_family())
                    .color(crate::theme::TOKENS.text),
            )
            .wrap(),
        );
        needs(ui, &last.scene_summary());
        for line in readout {
            needs(ui, &line);
        }
        if let Some(msg) = warn {
            ui.add_space(4.0);
            crate::theme::notice(ui, msg, crate::theme::WARNING);
        }
        if last.show_mode {
            needs(ui, "Live Show Mode stays off until you press Go live.");
        }
        ui.add_space(8.0);
        let why_not = format!(
            "Cannot find {show} where it was saved. Use Locate show… or {START_FRESH_INSTEAD}."
        );
        ui.horizontal_wrapped(|ui| {
            let btn = crate::theme::primary_button_enabled(
                ui,
                file_ok,
                CONTINUE_LAST_NIGHT_BUTTON,
                &why_not,
            );
            btn.widget_info(move || {
                egui::WidgetInfo::labeled(egui::Role::Button, file_ok, CONTINUE_LAST_NIGHT_BUTTON)
            });
            if btn
                .on_hover_text(format!(
                    "Open {show} and restore connected projector windows"
                ))
                .clicked()
                && file_ok
            {
                if let Some(path) = &last.path {
                    actions.open_path = Some(path.clone());
                }
                // Never open windows before an unsaved-changes confirmation modal settles.
                if ctx.current_show.is_none() && !report.open_outputs.is_empty() {
                    actions.open_placed_outputs = true;
                }
            }
            if !file_ok
                && ui
                    .add(egui::Button::new("Locate show…").min_size(egui::vec2(0.0, 26.0)))
                    .clicked()
            {
                actions.open = true;
            }
            let fresh = ui
                .add(egui::Button::new(START_FRESH_INSTEAD).min_size(egui::vec2(0.0, 26.0)))
                .on_hover_text(
                    "Hide this reminder and start fresh. Your show file stays where it is.",
                );
            fresh.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, START_FRESH_INSTEAD)
            });
            if fresh.clicked() {
                ui.data_mut(|d| d.insert_temp(dismiss_key, last.saved_at_unix));
            }
        });
        if !file_ok {
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(RichText::new(&why_not).color(crate::theme::WARNING).small())
                    .wrap(),
            );
        }
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::recover::{LastNight, LastWindow, LastWorkspace};
    use egui_kittest::kittest::Queryable as _;
    use egui_kittest::Harness;

    struct StartRig {
        monitors: Vec<MonitorInfo>,
        settings: Settings,
        current_show: Option<String>,
        panels: PanelState,
        last_actions: Actions,
    }

    fn harness_for(
        monitors: Vec<MonitorInfo>,
        last: LastNight,
        current_show: Option<&str>,
        width: f32,
    ) -> Harness<'static, StartRig> {
        let rig = StartRig {
            monitors,
            settings: Settings {
                last_night: Some(last),
                ..Settings::default()
            },
            current_show: current_show.map(str::to_string),
            panels: PanelState::default(),
            last_actions: Actions::default(),
        };
        Harness::builder()
            .with_size(egui::vec2(width, 820.0))
            .build_ui_state(
                |ui, r: &mut StartRig| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    let mut actions = Actions::default();
                    let check = CheckUi {
                        checking: false,
                        enabled: true,
                        detail: String::new(),
                    };
                    let ctx = StartPageCtx {
                        monitors: &r.monitors,
                        editor_monitor: Some("DISPLAY1"),
                        settings: &r.settings,
                        current_show: r.current_show.as_deref(),
                        check: &check,
                        banner: &Banner::None,
                        progress: [false; 3],
                    };
                    start_page(ui, &ctx, &mut r.panels, &mut actions);
                    if actions.open_path.is_some() {
                        r.last_actions.open_path = actions.open_path;
                    }
                    r.last_actions.open_placed_outputs |= actions.open_placed_outputs;
                    r.last_actions.check_placed |= actions.check_placed;
                },
                rig,
            )
    }

    fn mon(name: &str, x: i32, width: u32, height: u32) -> MonitorInfo {
        MonitorInfo {
            name: name.into(),
            x,
            y: 0,
            width,
            height,
            scale: 1.0,
        }
    }

    fn ln(path: std::path::PathBuf, show_name: &str, ts: u64) -> LastNight {
        LastNight {
            path: Some(path),
            show_name: show_name.into(),
            windows: vec![LastWindow {
                output_id: "left".into(),
                display_name: Some("DISPLAY2".into()),
                width: 1280,
                height: 720,
            }],
            show_mode: true,
            ambient_enabled: true,
            master: 0.8,
            cue: Some("c1".into()),
            cue_name: Some("Sunset".into()),
            workspace: LastWorkspace::Perform,
            saved_at_unix: ts,
        }
    }

    #[test]
    fn continue_last_night_opens_show_and_windows_when_display_connected() {
        let dir = tempfile::tempdir().unwrap();
        let show = dir.path().join("friday.lumap.toml");
        lumap_core::project::demo_project().save(&show).unwrap();
        let displays = vec![
            mon("DISPLAY1", 0, 1920, 1080),
            mon("DISPLAY2", 1920, 1280, 720),
        ];
        let ts = crate::recover::now_unix_secs();
        let mut h = harness_for(displays, ln(show.clone(), "Friday Night", ts), None, 900.0);
        h.run_steps(3);
        assert!(h.query_by_label("Continue last night").is_some());
        assert!(h
            .query_by_label_contains("Friday Night — last saved")
            .is_some());
        assert!(h
            .query_by_label_contains("Workspace: Perform · Master: 80% · Ambient: On · Cue: Sunset")
            .is_some());
        assert!(h
            .query_by_label("Live Show Mode stays off until you press Go live.")
            .is_some());
        let btn = h.get_by_label(CONTINUE_LAST_NIGHT_BUTTON);
        assert!(btn.rect().height() >= 24.0);
        btn.click();
        h.run_steps(2);
        assert_eq!(h.state().last_actions.open_path, Some(show));
        assert!(h.state().last_actions.open_placed_outputs && !h.state().last_actions.check_placed);
    }

    #[test]
    fn unplugged_projector_missing_file_and_unsaved_guard_work_in_narrow_view() {
        let dir = tempfile::tempdir().unwrap();
        let (missing, existing) = (
            dir.path().join("gone.lumap.toml"),
            dir.path().join("here.lumap.toml"),
        );
        lumap_core::project::demo_project().save(&existing).unwrap();
        let mut h = harness_for(
            vec![mon("DISPLAY1", 0, 1920, 1080)],
            ln(missing, "Missing Show", 1_700_000_000),
            Some("Unsaved work"),
            440.0,
        );
        h.run_steps(3);
        assert!(h
            .query_by_label(lumap_session::resume::PROJECTOR_OFF_LINE)
            .is_some());
        assert!(h
            .query_by_label_contains("Cannot find Missing Show where it was saved.")
            .is_some());
        assert!(h.query_by_label("Locate show…").is_some());
        h.get_by_label(START_FRESH_INSTEAD).click();
        h.run_steps(2);
        assert!(h.query_by_label(CONTINUE_LAST_NIGHT_BUTTON).is_none());

        h.state_mut().last_actions = Actions::default();
        h.state_mut().settings.last_night = Some(ln(existing.clone(), "Here", 1_700_000_001));
        h.state_mut().monitors = vec![
            mon("DISPLAY1", 0, 1920, 1080),
            mon("DISPLAY2", 1920, 1280, 720),
        ];
        h.run_steps(3);
        h.get_by_label(CONTINUE_LAST_NIGHT_BUTTON).click();
        h.run_steps(2);
        assert_eq!(h.state().last_actions.open_path, Some(existing));
        assert!(!h.state().last_actions.open_placed_outputs);
    }
}
