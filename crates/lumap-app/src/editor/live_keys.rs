//! Single authoritative table of keys that act during a live show, plus transient live-only
//! sound mute, lyric markers (`K`), recording notices (`R`), and non-live key feedback.

use super::LumapApp;
use eframe::egui::{self, Key, Modifiers, RichText};
use std::time::{Duration, Instant};

/// Status and top-bar wording while `M` has muted all sound for the rest of the live show.
pub const LIVE_MUTED_TEXT: &str = "Sound muted until the show ends";
/// Top-bar notice shown immediately when `R` starts a recording during a live show.
pub const RECORDING_NOTICE_TEXT: &str = "Recording. Press R again to stop.";

const MUTED_KEY: &str = "lumap-live-sound-muted";
const NON_LIVE_NOTICE_KEY: &str = "lumap-live-non-live-key-notice";
const LYRIC_MARKS_KEY: &str = "lumap-live-lyric-marks";
const NOTICE_DURATION: Duration = Duration::from_secs(3);

/// Every action a keyboard shortcut can perform during a live show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveAction {
    /// GO: fade to the next cue (`Space`).
    Go,
    /// Blackout: darken the wall (`B`). Always works, even over an open sheet.
    Blackout,
    /// Turn hand signs on or off (`H`).
    Hands,
    /// Show or hide the ambient scene (`A`).
    Ambient,
    /// Mute or unmute all sound until the show ends, unsaved (`M`).
    MuteAll,
    /// Start recording immediately and show a top-bar notice; press again within 2 s to stop (`R`).
    Record,
    /// Mark lyrics at the current show or song time (`K`).
    MarkLyric,
    /// Trigger the big moment on room effects (`E`).
    Moment,
    /// Save the show file (`Ctrl+S`).
    Save,
    /// Undo the last hand paint wipe (`Ctrl+Z`).
    UndoWipe,
    /// Show the live-only key list (`?` / `F1`).
    Help,
    /// Toggle Practice wall (`Ctrl+Shift+M`).
    WallSim,
    /// Press Escape twice within 2 s to leave show mode.
    EscapeTwice,
}

/// One row of the single authoritative live-keys table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveKeyEntry {
    /// Human-readable key label shown in the live `? / F1` list.
    pub key_label: &'static str,
    /// Plain-English description shown beside the key.
    pub action_label: &'static str,
    /// Action dispatched when pressed.
    pub action: LiveAction,
}

/// Single source of truth for keys that act in a live show. Both the live key handler and the
/// live `? / F1` key list read this table so they cannot drift apart.
pub const LIVE_KEYS: &[LiveKeyEntry] = &[
    LiveKeyEntry {
        key_label: "Space",
        action_label: "GO: fade to the next cue",
        action: LiveAction::Go,
    },
    LiveKeyEntry {
        key_label: "B",
        action_label: "Blackout (always works)",
        action: LiveAction::Blackout,
    },
    LiveKeyEntry {
        key_label: "H",
        action_label: "Turn hand signs on or off",
        action: LiveAction::Hands,
    },
    LiveKeyEntry {
        key_label: "A",
        action_label: "Show or hide the ambient scene",
        action: LiveAction::Ambient,
    },
    LiveKeyEntry {
        key_label: "M",
        action_label: "Mute all sound until the show ends (not saved)",
        action: LiveAction::MuteAll,
    },
    LiveKeyEntry {
        key_label: "R",
        action_label: "Record now (press R again within 2 s to stop)",
        action: LiveAction::Record,
    },
    LiveKeyEntry {
        key_label: "K",
        action_label: "Mark lyrics",
        action: LiveAction::MarkLyric,
    },
    LiveKeyEntry {
        key_label: "E",
        action_label: "Big moment now: every room effect on the wall",
        action: LiveAction::Moment,
    },
    LiveKeyEntry {
        key_label: "Ctrl+S",
        action_label: "Save the show",
        action: LiveAction::Save,
    },
    LiveKeyEntry {
        key_label: "Ctrl+Z",
        action_label: "Bring wiped paint back",
        action: LiveAction::UndoWipe,
    },
    LiveKeyEntry {
        key_label: "? / F1",
        action_label: "Keys that act live (this list)",
        action: LiveAction::Help,
    },
    LiveKeyEntry {
        key_label: "Ctrl+Shift+M",
        action_label: "Open or close Practice wall",
        action: LiveAction::WallSim,
    },
    LiveKeyEntry {
        key_label: "Escape twice",
        action_label: "Leave show mode",
        action: LiveAction::EscapeTwice,
    },
];

/// Rows displayed in the live-show `? / F1` cheat sheet, derived directly from [`LIVE_KEYS`].
pub fn live_help_rows() -> impl Iterator<Item = (&'static str, &'static str)> {
    LIVE_KEYS.iter().map(|e| (e.key_label, e.action_label))
}

/// Maps a key chord to its [`LiveAction`] if it belongs in [`LIVE_KEYS`].
#[must_use]
pub fn matches_live_key(modifiers: Modifiers, key: Key) -> Option<LiveAction> {
    let shift_cmd = Modifiers::COMMAND | Modifiers::SHIFT;
    if modifiers.matches_exact(shift_cmd) && key == Key::M {
        return Some(LiveAction::WallSim);
    }
    if modifiers.matches_exact(Modifiers::COMMAND) {
        return match key {
            Key::S => Some(LiveAction::Save),
            Key::Z => Some(LiveAction::UndoWipe),
            _ => None,
        };
    }
    if modifiers.matches_exact(Modifiers::SHIFT) {
        return match key {
            Key::Questionmark | Key::Slash => Some(LiveAction::Help),
            _ => None,
        };
    }
    if modifiers.matches_exact(Modifiers::NONE) {
        return match key {
            Key::Space => Some(LiveAction::Go),
            Key::B => Some(LiveAction::Blackout),
            Key::H => Some(LiveAction::Hands),
            Key::A => Some(LiveAction::Ambient),
            Key::M => Some(LiveAction::MuteAll),
            Key::R => Some(LiveAction::Record),
            Key::K => Some(LiveAction::MarkLyric),
            Key::E => Some(LiveAction::Moment),
            Key::Questionmark | Key::F1 => Some(LiveAction::Help),
            Key::Escape => Some(LiveAction::EscapeTwice),
            _ => None,
        };
    }
    None
}

/// True while `M` has muted all live sound for the current live show (unsaved).
#[must_use]
pub fn is_live_sound_muted(ctx: &egui::Context) -> bool {
    ctx.data(|d| {
        d.get_temp::<bool>(egui::Id::unique(MUTED_KEY))
            .unwrap_or(false)
    })
}

/// Sets the transient live-show sound mute flag.
pub fn set_live_sound_muted(ctx: &egui::Context, muted: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(MUTED_KEY), muted));
}

/// Toggles transient live-show sound mute (`M`) without changing the saved show or undo history.
pub fn toggle_live_sound_mute(ctx: &egui::Context, app: &mut LumapApp) {
    let muted = !is_live_sound_muted(ctx);
    set_live_sound_muted(ctx, muted);
    if muted {
        app.editor.jukebox.set_muted(true);
        app.editor.ambient_sound.stop();
        app.live.game_sfx.set_muted(true);
        app.editor.status = LIVE_MUTED_TEXT.into();
    } else {
        app.editor.jukebox.set_muted(app.editor.project.blackout);
        app.live.game_sfx.set_muted(app.editor.game.sfx_muted);
        app.editor.status = "Sound back on".into();
    }
}

/// Keeps the transient live-show mute in effect for the whole show, and restores audio when the
/// show ends. Never mutates `project.ambient.sound`, `dirty`, or undo history.
pub fn sync_live_sound_mute(ctx: &egui::Context, app: &mut LumapApp) {
    let muted = is_live_sound_muted(ctx);
    if !app.editor.show_mode {
        if muted {
            set_live_sound_muted(ctx, false);
            app.editor.jukebox.set_muted(app.editor.project.blackout);
            app.live.game_sfx.set_muted(app.editor.game.sfx_muted);
        }
        return;
    }
    if muted {
        app.editor.jukebox.set_muted(true);
        app.editor.ambient_sound.stop();
        app.live.game_sfx.set_muted(true);
    }
}

/// Records a transient lyric marker from `K` (never toggles mute or edits the saved show).
pub fn mark_lyric(ctx: &egui::Context, app: &mut LumapApp, clock: f64) {
    let at = app.editor.jukebox.position(clock).unwrap_or(clock).max(0.0);
    let mut marks = ctx.data(|d| {
        d.get_temp::<Vec<f64>>(egui::Id::unique(LYRIC_MARKS_KEY))
            .unwrap_or_default()
    });
    marks.push(at);
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(LYRIC_MARKS_KEY), marks));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let whole = at.floor() as u64;
    let mins = whole / 60;
    let secs = whole % 60;
    app.editor.status = format!("Lyric marker at {mins}:{secs:02}");
}

/// Number of transient lyric markers noted in this session (for tests and notices).
#[cfg(test)]
#[must_use]
pub fn lyric_mark_count(ctx: &egui::Context) -> usize {
    ctx.data(|d| {
        d.get_temp::<Vec<f64>>(egui::Id::unique(LYRIC_MARKS_KEY))
            .map_or(0, |m| m.len())
    })
}

/// Updates status immediately after `R` runs in a live show so a stray press is obvious.
pub fn apply_record_notice(app: &mut LumapApp, was_active: bool) {
    if !app.editor.show_mode {
        return;
    }
    if (!was_active && app.record.active()) || app.live.record_armed.is_some() {
        app.editor.status = RECORDING_NOTICE_TEXT.into();
    }
}

#[derive(Debug, Clone)]
struct NonLiveNotice {
    text: String,
    until: Instant,
}

/// Records a one-time editor-window notice that a pressed key does nothing during a live show.
pub fn notice_non_live_key(ctx: &egui::Context, key: Key, now: Instant) {
    let text = format!("{} does nothing in a live show.", key.name());
    ctx.data_mut(|d| {
        d.insert_temp(
            egui::Id::unique(NON_LIVE_NOTICE_KEY),
            NonLiveNotice {
                text,
                until: now + NOTICE_DURATION,
            },
        );
    });
}

/// Clears any stale non-live key notice when a real live key runs.
pub fn clear_non_live_key_notice(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<NonLiveNotice>(egui::Id::unique(NON_LIVE_NOTICE_KEY)));
}

/// Reads the currently visible non-live key notice, if it has not expired.
#[must_use]
pub fn current_non_live_notice(ctx: &egui::Context, now: Instant) -> Option<String> {
    let notice =
        ctx.data(|d| d.get_temp::<NonLiveNotice>(egui::Id::unique(NON_LIVE_NOTICE_KEY)))?;
    if now <= notice.until {
        Some(notice.text)
    } else {
        ctx.data_mut(|d| d.remove::<NonLiveNotice>(egui::Id::unique(NON_LIVE_NOTICE_KEY)));
        None
    }
}

/// Draws compact non-modal notices in the live-show editor top area (never on a projector, never
/// taking keyboard focus so `Space` and `B` continue working).
pub fn live_top_notices(ui: &mut egui::Ui, ctx: &egui::Context, app: &LumapApp, now: Instant) {
    let muted = is_live_sound_muted(ctx);
    let recording = app.record.active() || app.live.record_armed.is_some();
    let non_live = current_non_live_notice(ctx, now);
    if !muted && !recording && non_live.is_none() {
        return;
    }
    egui::Panel::top("lumap-live-notices")
        .frame(
            egui::Frame::new()
                .fill(crate::theme::RAISED)
                .inner_margin(egui::Margin::symmetric(10, 4)),
        )
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if recording {
                    ui.label(
                        RichText::new(RECORDING_NOTICE_TEXT)
                            .small()
                            .strong()
                            .color(crate::theme::LIVE),
                    );
                }
                if muted {
                    ui.label(
                        RichText::new(LIVE_MUTED_TEXT)
                            .small()
                            .color(crate::theme::WARNING),
                    );
                }
                if let Some(msg) = non_live {
                    ui.label(RichText::new(msg).small().color(crate::theme::MUTED));
                    ctx.request_repaint_after(Duration::from_millis(250));
                }
            });
        });
}

/// Draws the `? / F1` live-show key list strictly from [`LIVE_KEYS`], never drifting from what
/// acts during a live show.
pub fn live_help_window(ctx: &egui::Context, open: &mut bool) {
    if !*open {
        return;
    }
    let vp = ctx.content_rect();
    let max_w = (vp.width() - 32.0).clamp(200.0, 460.0);
    let max_scroll_h = (vp.height() - 160.0).clamp(120.0, 460.0);
    let col_w = ((max_w - 48.0) * 0.4).clamp(72.0, 140.0);
    let gap_x = if max_w < 360.0 { 12.0 } else { 24.0 };
    egui::Window::new("Keyboard shortcuts")
        .collapsible(false)
        .resizable(false)
        .default_width(max_w)
        .max_width(max_w)
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            ui.label(
                RichText::new("Only the keys that act during a live show are listed here.")
                    .small()
                    .weak(),
            );
            ui.add_space(4.0);
            egui::ScrollArea::vertical()
                .id_salt("lumap-live-shortcuts-scroll")
                .auto_shrink([false, true])
                .max_height(max_scroll_h)
                .show(ui, |ui| {
                    egui::Grid::new("lumap-live-shortcuts-grid")
                        .num_columns(2)
                        .min_col_width(col_w)
                        .spacing([gap_x, 4.0])
                        .show(ui, |ui| {
                            for (k, what) in live_help_rows() {
                                crate::theme::keycap(ui, k);
                                ui.add(egui::Label::new(what).wrap());
                                ui.end_row();
                            }
                        });
                });
            ui.add_space(8.0);
            if ui.button("Close").clicked() {
                *open = false;
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable as _;

    #[test]
    fn live_help_rows_equal_single_live_keys_table() {
        let rows: Vec<_> = live_help_rows().collect();
        assert_eq!(rows.len(), LIVE_KEYS.len());
        for (entry, (k, label)) in LIVE_KEYS.iter().zip(rows) {
            assert_eq!(entry.key_label, k);
            assert_eq!(entry.action_label, label);
        }
        assert_eq!(
            matches_live_key(Modifiers::NONE, Key::M),
            Some(LiveAction::MuteAll)
        );
        assert_eq!(
            matches_live_key(Modifiers::NONE, Key::R),
            Some(LiveAction::Record)
        );
        assert_eq!(
            matches_live_key(Modifiers::NONE, Key::K),
            Some(LiveAction::MarkLyric)
        );
        assert_eq!(matches_live_key(Modifiers::NONE, Key::C), None);
        assert_eq!(matches_live_key(Modifiers::NONE, Key::Delete), None);
    }

    #[test]
    fn live_help_window_renders_every_entry_from_live_keys() {
        let mut open = true;
        let mut h = egui_kittest::Harness::new_ui(move |ui| {
            let ctx = ui.ctx().clone();
            live_help_window(&ctx, &mut open);
        });
        h.run_steps(2);
        for entry in LIVE_KEYS {
            assert!(
                h.query_by_label(entry.action_label).is_some(),
                "missing {}",
                entry.action_label
            );
        }
        // Design-only keys must not appear in the live list.
        assert!(h
            .query_by_label("Duplicate the selected surfaces")
            .is_none());
    }

    #[test]
    fn non_live_key_notice_expires_and_clears() {
        let ctx = egui::Context::default();
        let now = Instant::now();
        notice_non_live_key(&ctx, Key::G, now);
        assert_eq!(
            current_non_live_notice(&ctx, now),
            Some("G does nothing in a live show.".into())
        );
        assert_eq!(
            current_non_live_notice(&ctx, now + NOTICE_DURATION + Duration::from_secs(1)),
            None
        );
        notice_non_live_key(&ctx, Key::L, now);
        clear_non_live_key_notice(&ctx);
        assert_eq!(current_non_live_notice(&ctx, now), None);
    }
}
