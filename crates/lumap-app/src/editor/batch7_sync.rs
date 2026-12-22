//! Batch 7 per-frame app orchestration helpers: screen capture OS protection,
//! workstation lock auto-cover, Known Phones desktop sync, top-bar Cover/Uncover
//! and pointer warning banner, and screen-picker target outline painting.

use super::displays::MonitorInfo;
use super::handles::Mapping;
use super::panels::steps::controllers::invite_links::{left_in_words, InviteRow};
use super::panels::steps::controllers::{
    take_known_phones_actions, KnownPhoneRow, KnownPhonesUiAction, KnownPhonesUiState,
    PendingPhoneRow,
};
use super::panels::steps::screens_picker;
use super::Editor;
use eframe::egui::{self, RichText, Stroke};
use lumap_control::web::phones::InviteLifetime;
use lumap_control::web::trackpad_keyboard::PHONE_POINTER_ACTIVE_BANNER;
use lumap_control::web::RemoteRole;
use lumap_core::project::SourceKind;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Default)]
struct PhonesSessionMeta {
    invite_until_closed: bool,
    role_pin: Option<(RemoteRole, String)>,
}

fn meta_id() -> egui::Id {
    egui::Id::unique("lumap-batch7-phones-meta")
}

fn protect_id() -> egui::Id {
    egui::Id::unique("lumap-batch7-content-protected")
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

fn format_last_seen(last_seen_unix: u64, now: u64) -> String {
    let ago = now.saturating_sub(last_seen_unix);
    if ago < 60 {
        "Just now".into()
    } else if ago < 3600 {
        format!("{}m ago", ago / 60)
    } else {
        format!("{}h ago", ago / 3600)
    }
}

/// The invite links that are open at `now`, each with the address a phone opens it at. None
/// while the remote is off, when no phone could.
fn open_invites(editor: &Editor, now: u64) -> Vec<InviteRow> {
    // The address without the role's token: an invitation carries its own code, nothing else.
    let Some(base) = editor
        .remote_role_url(RemoteRole::Full)
        .and_then(|url| url.split_once('?').map(|(base, _)| base.to_string()))
    else {
        return Vec::new();
    };
    editor
        .open_phone_invites()
        .into_iter()
        .map(|inv| InviteRow {
            link: format!("{base}?invite={}", inv.code),
            left: left_in_words(inv.expires_unix, now),
            role: inv.role,
            id: inv.id,
        })
        .collect()
}

/// Runs per-frame Batch 7 maintenance: screen capture protection, couch/privacy ticks,
/// and Known Phones card state + actions synchronization.
pub(super) fn tick_batch7(
    ctx: &egui::Context,
    editor: &mut Editor,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
    clock: f64,
) {
    let protect = editor.tick_screens(monitors, editor_monitor);
    let prev_protect = ctx.data(|d| d.get_temp::<bool>(protect_id()).unwrap_or(false));
    if protect != prev_protect {
        ctx.data_mut(|d| d.insert_temp(protect_id(), protect));
        ctx.send_viewport_cmd(egui::ViewportCommand::ContentProtected(protect));
    }

    editor.tick_couch_and_privacy(clock, now_unix_ms());

    let mut meta = ctx
        .data(|d| d.get_temp::<PhonesSessionMeta>(meta_id()))
        .unwrap_or_default();
    for action in take_known_phones_actions(ctx) {
        match action {
            KnownPhonesUiAction::AllowPending(id) => {
                let _ = editor.approve_pending_phone(&id);
            }
            KnownPhonesUiAction::DenyPending(id) => {
                let _ = editor.deny_pending_phone(&id);
            }
            KnownPhonesUiAction::RemovePhone(id) => {
                let _ = editor.remove_known_phone(&id);
            }
            KnownPhonesUiAction::PartyOver => {
                let _ = editor.party_over();
            }
            KnownPhonesUiAction::SetInviteUntilClosed(until_closed) => {
                meta.invite_until_closed = until_closed;
            }
            KnownPhonesUiAction::MakeInvite(role) => {
                let life = if meta.invite_until_closed {
                    InviteLifetime::UntilClosed
                } else {
                    InviteLifetime::TenMinutes
                };
                let _ = editor.create_phone_invite(role, life);
            }
            KnownPhonesUiAction::CloseInvite(id) => {
                let _ = editor.close_phone_invite(&id);
            }
            KnownPhonesUiAction::GenerateRolePin(role) => {
                let pin = editor.issue_role_pin(role);
                meta.role_pin = Some((pin.role, pin.pin));
            }
        }
    }
    ctx.data_mut(|d| d.insert_temp(meta_id(), meta.clone()));
    // A write of the phones' file that failed, said where the owner looks.
    editor.say_phone_save_trouble();

    let now_s = now_unix_secs();
    // One look at the phone store a frame, which never waits on its file being written.
    let (known, waiting) = editor.phones_view();
    let phones = known
        .into_iter()
        .map(|p| KnownPhoneRow {
            id: p.id,
            name: p.name,
            role: p.role,
            last_seen_label: format_last_seen(p.last_seen_unix, now_s),
        })
        .collect();
    let pending = waiting
        .into_iter()
        .map(|p| PendingPhoneRow {
            pending_id: p.pending_id,
            proposed_name: p.proposed_name,
            role: p.role,
            code: p.code,
        })
        .collect();
    super::panels::steps::controllers::set_known_phones_ui(
        ctx,
        KnownPhonesUiState {
            phones,
            pending,
            invite_until_closed: meta.invite_until_closed,
            invites: open_invites(editor, now_s),
            role_pin: meta.role_pin,
        },
    );
}

/// Live status of connected phone gyro / touchpad pointers (up to 4 slots).
pub(super) fn phone_pointers_status(ui: &mut egui::Ui, editor: &Editor) {
    use lumap_control::web::wire::PhonePointerMode;
    let pointers = editor.remote_phone_pointers();
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Phone pointers").strong().small());
        let pill_text = if pointers.is_empty() {
            "None active".to_string()
        } else {
            format!("{} connected", pointers.len())
        };
        let tone = if pointers.iter().any(|p| p.active) {
            crate::theme::PillTone::Signal
        } else {
            crate::theme::PillTone::Neutral
        };
        crate::theme::pill_tone(ui, &pill_text, tone);
    });
    if pointers.is_empty() {
        ui.label(
            RichText::new(
                "Open the Room tab on a phone, then Point and draw, to aim a light at the walls.",
            )
            .weak()
            .small(),
        );
        return;
    }
    for ptr in pointers {
        ui.horizontal_wrapped(|ui| {
            let (swatch_rect, _) =
                ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
            let col = egui::Color32::from_rgb(ptr.rgb[0], ptr.rgb[1], ptr.rgb[2]);
            ui.painter().rect_filled(swatch_rect, 4.0, col);
            ui.label(RichText::new(&ptr.label).strong().small());
            let mode_label = match ptr.mode {
                PhonePointerMode::Gyro => "Aims by moving",
                PhonePointerMode::Touchpad => "Aims with a finger",
            };
            crate::theme::pill_tone(ui, mode_label, crate::theme::PillTone::Neutral);
            let state_label = if ptr.grabbing_id.is_some() {
                "Moving item"
            } else if ptr.locked_beam {
                "Locked beam"
            } else if ptr.active {
                "Aiming"
            } else {
                "Parked"
            };
            let state_tone = if ptr.active {
                crate::theme::PillTone::Signal
            } else {
                crate::theme::PillTone::Neutral
            };
            crate::theme::pill_tone(ui, state_label, state_tone);
            if let Some(target) = ptr
                .aim_piece_id
                .as_deref()
                .or(ptr.aim_surface_id.as_deref())
            {
                ui.label(RichText::new(target).weak().small());
            }
        });
    }
}

/// Draws the hands switch of a live show, the Screen Cover/Uncover pill and the
/// `"A phone can move the pointer"` notice.
pub(super) fn top_bar_privacy_and_pointer(ui: &mut egui::Ui, editor: &mut Editor) {
    super::panels::hands_pill::hands_pill(ui, editor);
    if editor.couch_policy.allow_phone_pointer {
        let r = ui
            .add(
                egui::Button::new(
                    RichText::new(PHONE_POINTER_ACTIVE_BANNER)
                        .small()
                        .color(crate::theme::CANVAS_BG),
                )
                .fill(crate::theme::WARNING),
            )
            .on_hover_text(
                "A Full phone remote may move this computer's pointer. Click to turn off.",
            );
        if r.clicked() {
            editor.set_allow_phone_pointer(false);
        }
    }
    super::web_page_ui::phones_line(ui, editor);

    let screen_ids: Vec<String> = editor
        .project
        .surfaces
        .iter()
        .filter_map(|sf| {
            let src = editor.project.source(&sf.source)?;
            matches!(src.kind, SourceKind::Screen(_)).then(|| src.id.clone())
        })
        .collect();
    if screen_ids.is_empty() && !editor.cover_screens.cover_all {
        return;
    }
    let id_refs: Vec<&str> = screen_ids.iter().map(String::as_str).collect();
    if let Some(label) = editor.cover_screens.top_bar_button_label(&id_refs) {
        let uncover = label == "Uncover";
        let r = crate::theme::choice(ui, uncover, label).on_hover_text(if uncover {
            "Show covered windows and displays on the wall again"
        } else {
            "Cover every shared screen on the wall right now"
        });
        if r.clicked() {
            if uncover {
                editor.computer_uncover_all_screens();
            } else {
                editor.computer_cover_all_screens();
            }
        }
    }
}

/// The surface the **Screen or window** picker outlines on projector `output_id`: none under
/// Blackout, where nothing lights the wall.
pub(super) fn picker_outline_on_wall<'e>(
    editor: &'e Editor,
    output_id: &str,
) -> Option<&'e lumap_core::project::Surface> {
    if editor.project.blackout {
        return None;
    }
    let sid = screens_picker::preview_highlight_surface(editor)?;
    editor
        .project
        .surface(&sid)
        .filter(|s| s.output == output_id)
}

/// Outlines the destination surface on projector windows while **Screen or window** picker is open.
pub(super) fn paint_picker_surface_outline(
    ui: &egui::Ui,
    editor: &Editor,
    output_id: &str,
    map: &Mapping,
) {
    let Some(sf) = picker_outline_on_wall(editor, output_id) else {
        return;
    };
    let pts: Vec<egui::Pos2> = sf
        .warp
        .points()
        .into_iter()
        .map(|p| map.to_screen(p))
        .collect();
    if pts.len() >= 2 {
        ui.painter().add(egui::Shape::closed_line(
            pts,
            Stroke::new(3.0, crate::theme::SIGNAL),
        ));
    }
}
