//! Contextual "On the Wall" bottom-sheet actions dispatched from Phone Remote
//! (`POST /api/wall/item/action`), sharing `execute_widget_control_action` with the
//! hardware spatial radial/tile menu.

use super::super::room_audio::PiecePreviewKind;
use super::super::spatial_menu::SpatialMenuEffect;
use super::super::Editor;
use lumap_control::web::wire::{WallItemAction, WallItemKind, WallItemVerb};
use lumap_core::ambient::zones::Zone;
use lumap_core::companion::manners::{HushSource, DEFAULT_HUSH_SECS};
use lumap_core::companion::{CompanionCommand, CompanionMood};
use lumap_core::piece_audio::PieceAudioPreset;
use lumap_core::spatial_grab::SpatialSoundEvent;
use lumap_core::spatial_menu::MenuTargetKind;
use lumap_core::widget_controls::WidgetActionKind;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub(super) fn validate_surface(
    project: &lumap_core::project::Project,
    surface: Option<&str>,
) -> Result<String, String> {
    let dest = surface.map_or("", str::trim);
    if project.surface(dest).is_none() {
        return Err(format!("Unknown surface {dest:?}."));
    }
    Ok(dest.to_string())
}

pub(super) fn parse_piece_audio_preset(slug: &str) -> Option<PieceAudioPreset> {
    match slug.trim().to_ascii_lowercase().as_str() {
        "silent" | "off" => Some(PieceAudioPreset::Silent),
        "soft_quartz" | "soft" | "quartz" => Some(PieceAudioPreset::SoftQuartz),
        "grandfather" | "classic" => Some(PieceAudioPreset::Grandfather),
        "church_bells" | "bell" | "bells" => Some(PieceAudioPreset::ChurchBells),
        "zen_bowl" | "zen" | "bowl" => Some(PieceAudioPreset::ZenBowl),
        "custom" => Some(PieceAudioPreset::Custom),
        _ => None,
    }
}

pub(super) fn edit_piece<F: FnOnce(&mut lumap_core::project::Piece) + Send + 'static>(
    editor: &mut Editor,
    label: &str,
    id: &str,
    f: F,
) -> bool {
    let pid = id.to_string();
    editor.edit_ambient_named(label, move |p| {
        if let Some(piece) = p.ambient.pieces.iter_mut().find(|x| x.id == pid) {
            f(piece);
        }
    })
}

fn edit_pin<F: FnOnce(&mut lumap_core::memory_pins::SpatialMemoryPin) + Send + 'static>(
    editor: &mut Editor,
    label: &str,
    id: &str,
    f: F,
) -> bool {
    let pid = id.to_string();
    let ok = editor.edit_named(label, move |p| {
        if let Some(pin) = p.memory_pins.get_mut(&pid) {
            f(pin);
        }
    });
    let zones = editor.companion.active_pin_zones.clone();
    editor.tick_memory_pins(now_unix_secs(), &zones);
    ok
}

impl Editor {
    /// Executes a contextual action from the Phone Remote's "On the Wall" bottom sheet
    /// (`POST /api/wall/item/action`).
    pub fn apply_wall_item_action(
        &mut self,
        act: &WallItemAction,
        now_s: f64,
    ) -> Result<bool, String> {
        let changed = if act.action == WallItemVerb::WidgetAction {
            self.apply_wall_widget_deck_action(act, now_s)?
        } else {
            match act.kind {
                WallItemKind::Piece => self.apply_piece_wall_action(act)?,
                WallItemKind::Follower => self.apply_follower_wall_action(act)?,
                WallItemKind::Pin => self.apply_pin_wall_action(act, now_s)?,
                WallItemKind::WallButton => self.apply_button_wall_action(act, now_s)?,
                WallItemKind::Companion => self.apply_companion_wall_action(act)?,
            }
        };
        self.remote_dirty = true;
        Ok(changed)
    }

    fn apply_wall_widget_deck_action(
        &mut self,
        act: &WallItemAction,
        now_s: f64,
    ) -> Result<bool, String> {
        let slug = act
            .widget_action
            .as_deref()
            .ok_or_else(|| "Missing widget_action id.".to_string())?;
        let wa = WidgetActionKind::from_stable_id(slug)
            .ok_or_else(|| format!("Unknown widget_action {slug:?}."))?;
        let target = self
            .menu_target_for_wall_item(act.kind, &act.id)
            .ok_or_else(|| format!("No wall item {:?}.", act.id))?;
        self.execute_widget_control_action(&target, wa, now_s);
        Ok(true)
    }

    fn menu_target_for_wall_item(&self, kind: WallItemKind, id: &str) -> Option<MenuTargetKind> {
        match kind {
            WallItemKind::Piece => {
                let p = self.project.ambient.piece(id)?;
                Some(MenuTargetKind::AmbientPiece {
                    id: p.id.clone(),
                    label: p.id.clone(),
                    surface_id: p.surface.clone(),
                    anchor: p.zone.map_or([0.5, 0.5], |z| {
                        [(z.x + z.w * 0.5) as f32, (z.y + z.h * 0.5) as f32]
                    }),
                    visible: p.visible,
                })
            }
            WallItemKind::Follower => {
                let s = self.project.followers.slot(id)?;
                let sid = self
                    .follower_current_surface(&s.id)
                    .or_else(|| s.pinned_surface.clone())
                    .unwrap_or_default();
                Some(MenuTargetKind::Follower {
                    id: s.id.clone(),
                    name: if s.name.trim().is_empty() {
                        s.id.clone()
                    } else {
                        s.name.clone()
                    },
                    surface_id: sid,
                    anchor: [0.5, 0.5],
                    pinned: s.pinned_surface.is_some(),
                })
            }
            WallItemKind::Pin => {
                let p = self.project.memory_pins.get(id)?;
                Some(MenuTargetKind::MemoryPin {
                    id: p.id.clone(),
                    title: p.text.clone(),
                    surface_id: p.surface_id.clone(),
                    anchor: p.anchor,
                    has_timer: p.timer_due_unix.is_some(),
                })
            }
            WallItemKind::WallButton => {
                let b = self
                    .wall_buttons_config()
                    .buttons
                    .into_iter()
                    .find(|x| x.id == id)?;
                Some(MenuTargetKind::WallButton {
                    id: b.id,
                    label: b.label,
                    surface_id: b.surface_id,
                    anchor: b.anchor,
                })
            }
            WallItemKind::Companion => None,
        }
    }

    fn apply_piece_wall_action(&mut self, act: &WallItemAction) -> Result<bool, String> {
        let snap = self
            .project
            .ambient
            .piece(&act.id)
            .cloned()
            .ok_or_else(|| format!("No ambient piece {:?}.", act.id))?;
        match act.action {
            WallItemVerb::MoveWall => {
                let dest = validate_surface(&self.project, act.surface.as_deref())?;
                let d2 = dest.clone();
                let ok = edit_piece(self, &format!("Move {}", act.id), &act.id, move |pc| {
                    pc.surface = d2;
                });
                let _ = self.play_widget_event_sfx(Some(&dest), None, SpatialSoundEvent::Drop);
                Ok(ok)
            }
            WallItemVerb::Show | WallItemVerb::Hide => {
                let vis = act.visible.unwrap_or(act.action == WallItemVerb::Show);
                Ok(edit_piece(
                    self,
                    "Toggle piece visibility",
                    &act.id,
                    move |pc| pc.visible = vis,
                ))
            }
            WallItemVerb::Remove => {
                let pid = act.id.clone();
                Ok(self.edit_ambient_named(&format!("Remove {pid}"), move |p| {
                    p.ambient.pieces.retain(|x| x.id != pid);
                }))
            }
            WallItemVerb::Nudge
            | WallItemVerb::Resize
            | WallItemVerb::ZFront
            | WallItemVerb::ZBack => self.apply_piece_layout_action(act),
            WallItemVerb::AudioMute
            | WallItemVerb::AudioPreset
            | WallItemVerb::AudioVolume
            | WallItemVerb::TestChime => self.apply_piece_audio_action(act, &snap),
            _ => Err("That action does not apply to an ambient piece.".into()),
        }
    }

    fn apply_piece_layout_action(&mut self, act: &WallItemAction) -> Result<bool, String> {
        match act.action {
            WallItemVerb::Nudge => {
                let (cx, cy) = (act.x.unwrap_or(0.5), act.y.unwrap_or(0.5));
                Ok(edit_piece(self, "Nudge piece", &act.id, move |pc| {
                    let cur = pc.zone.unwrap_or(Zone::new(0.25, 0.25, 0.5, 0.4));
                    pc.zone = Some(Zone::centred(
                        lumap_core::geom::Vec2::new(cx, cy),
                        cur.w,
                        cur.h,
                    ));
                }))
            }
            WallItemVerb::Resize => {
                let (w, h) = match act.size.as_deref() {
                    Some("small") => (0.28, 0.24),
                    Some("large") => (0.72, 0.60),
                    _ => (0.45, 0.38),
                };
                Ok(edit_piece(self, "Resize piece", &act.id, move |pc| {
                    let c = pc
                        .zone
                        .map_or_else(|| lumap_core::geom::Vec2::new(0.5, 0.5), Zone::centre);
                    pc.zone = Some(Zone::centred(c, w, h));
                }))
            }
            WallItemVerb::ZFront | WallItemVerb::ZBack => {
                let (pid, front) = (act.id.clone(), act.action == WallItemVerb::ZFront);
                Ok(self.edit_ambient_named("Reorder piece", move |p| {
                    if let Some(idx) = p.ambient.pieces.iter().position(|x| x.id == pid) {
                        let item = p.ambient.pieces.remove(idx);
                        if front {
                            p.ambient.pieces.push(item);
                        } else {
                            p.ambient.pieces.insert(0, item);
                        }
                    }
                }))
            }
            _ => Err("Unsupported piece layout verb.".into()),
        }
    }

    fn apply_piece_audio_action(
        &mut self,
        act: &WallItemAction,
        snap: &lumap_core::project::Piece,
    ) -> Result<bool, String> {
        match act.action {
            WallItemVerb::AudioMute => {
                let muted = act.muted.unwrap_or(snap.audio.enabled);
                Ok(edit_piece(self, "Mute piece audio", &act.id, move |pc| {
                    pc.audio.enabled = !muted;
                }))
            }
            WallItemVerb::AudioPreset => {
                let slug = act.preset.as_deref().unwrap_or("silent");
                let preset = parse_piece_audio_preset(slug)
                    .ok_or_else(|| format!("Unknown audio preset {slug:?}."))?;
                Ok(edit_piece(
                    self,
                    "Set piece audio preset",
                    &act.id,
                    move |pc| pc.audio.apply_preset(preset),
                ))
            }
            WallItemVerb::AudioVolume => {
                let vol = act.volume.unwrap_or(0.7).clamp(0.0, 1.0);
                Ok(edit_piece(
                    self,
                    "Set piece audio volume",
                    &act.id,
                    move |pc| pc.audio.volume = vol,
                ))
            }
            WallItemVerb::TestChime => Ok(self.preview_piece_audio(
                Some(&snap.surface),
                &snap.audio,
                PiecePreviewKind::Chime,
            )),
            _ => Err("Unsupported piece audio verb.".into()),
        }
    }

    fn apply_follower_wall_action(&mut self, act: &WallItemAction) -> Result<bool, String> {
        if self.project.followers.slot(&act.id).is_none() {
            return Err(format!("No follower slot {:?}.", act.id));
        }
        match act.action {
            WallItemVerb::MoveWall => {
                let dest = validate_surface(&self.project, act.surface.as_deref())?;
                let ok = self.pin_follower_slot(&act.id, Some(&dest));
                let _ = self.play_widget_event_sfx(Some(&dest), None, SpatialSoundEvent::Drop);
                Ok(ok)
            }
            WallItemVerb::Pin | WallItemVerb::Lock => Ok(self.pin_follower_slot(&act.id, None)),
            WallItemVerb::Unpin | WallItemVerb::Unlock => Ok(self.unpin_follower_slot(&act.id)),
            WallItemVerb::Show | WallItemVerb::Hide => {
                let show = act.visible.unwrap_or(act.action == WallItemVerb::Show);
                let Some(surface) = self.follower_current_surface(&act.id) else {
                    return Ok(false);
                };
                self.edit_named("Toggle follower visibility", move |p| {
                    if let Some(s) = p.surface_mut(&surface) {
                        s.visible = show;
                    }
                });
                Ok(true)
            }
            _ => Err("That action does not apply to a follower screen.".into()),
        }
    }

    fn apply_pin_wall_action(&mut self, act: &WallItemAction, now_s: f64) -> Result<bool, String> {
        if self.project.memory_pins.get(&act.id).is_none() {
            return Err(format!("No spatial note {:?}.", act.id));
        }
        match act.action {
            WallItemVerb::MoveWall => {
                let dest = validate_surface(&self.project, act.surface.as_deref())?;
                let target = MenuTargetKind::MemoryPin {
                    id: act.id.clone(),
                    title: String::new(),
                    surface_id: String::new(),
                    anchor: [0.5, 0.5],
                    has_timer: false,
                };
                self.apply_spatial_menu_effect(
                    &SpatialMenuEffect::MovedItemToSurface {
                        target,
                        from_surface: String::new(),
                        to_surface: dest.clone(),
                    },
                    now_s,
                );
                let _ = self.play_widget_event_sfx(Some(&dest), None, SpatialSoundEvent::Drop);
                Ok(true)
            }
            WallItemVerb::Snooze => {
                let mins = u64::from(act.minutes.unwrap_or(15).max(1));
                self.apply_spatial_menu_effect(
                    &SpatialMenuEffect::SnoozedPin {
                        id: act.id.clone(),
                        added_secs: mins * 60,
                    },
                    now_s,
                );
                Ok(true)
            }
            WallItemVerb::EditText => {
                let text = act.text.clone().unwrap_or_default();
                Ok(edit_pin(self, "Edit memory note", &act.id, move |p| {
                    p.text = text;
                }))
            }
            WallItemVerb::SetZone => {
                let zone = act.zone.clone();
                Ok(edit_pin(self, "Set memory note zone", &act.id, move |p| {
                    p.zone = zone;
                }))
            }
            WallItemVerb::Nudge => {
                let ax = act.x.unwrap_or(0.5).clamp(0.04, 0.96) as f32;
                let ay = act.y.unwrap_or(0.5).clamp(0.04, 0.96) as f32;
                Ok(edit_pin(self, "Nudge memory note", &act.id, move |p| {
                    p.anchor = [ax, ay];
                }))
            }
            WallItemVerb::Dismiss | WallItemVerb::Remove => Ok(self.dismiss_memory_pin(&act.id)),
            WallItemVerb::UndoDismiss => Ok(edit_pin(self, "Restore memory note", &act.id, |p| {
                p.dismissed = false;
            })),
            _ => Err("That action does not apply to a memory note.".into()),
        }
    }

    fn apply_button_wall_action(
        &mut self,
        act: &WallItemAction,
        now_s: f64,
    ) -> Result<bool, String> {
        let btn = self
            .wall_buttons_config()
            .buttons
            .into_iter()
            .find(|b| b.id == act.id)
            .ok_or_else(|| format!("No wall button {:?}.", act.id))?;
        let bid = act.id.clone();
        match act.action {
            WallItemVerb::Press => {
                self.execute_wall_rule_action(&btn.action, now_s)?;
                let _ = self.play_widget_event_sfx(
                    Some(&btn.surface_id),
                    Some([f64::from(btn.anchor[0]), f64::from(btn.anchor[1])]),
                    SpatialSoundEvent::WallButton,
                );
                Ok(true)
            }
            WallItemVerb::MoveWall => {
                let dest = validate_surface(&self.project, act.surface.as_deref())?;
                let d2 = dest.clone();
                let ok = self.edit_wall_buttons("Move wall button", |cfg| {
                    if let Some(b) = cfg.get_mut(&bid) {
                        b.surface_id = d2;
                    }
                });
                let _ = self.play_widget_event_sfx(Some(&dest), None, SpatialSoundEvent::Drop);
                Ok(ok)
            }
            WallItemVerb::Enable
            | WallItemVerb::Disable
            | WallItemVerb::Show
            | WallItemVerb::Hide => {
                let en = act.visible.unwrap_or(matches!(
                    act.action,
                    WallItemVerb::Enable | WallItemVerb::Show
                ));
                Ok(self.edit_wall_buttons("Toggle wall button", |cfg| {
                    if let Some(b) = cfg.get_mut(&bid) {
                        b.enabled = en;
                    }
                }))
            }
            WallItemVerb::Remove => Ok(self.edit_wall_buttons("Remove wall button", |cfg| {
                cfg.buttons.retain(|b| b.id != bid);
            })),
            _ => Err("That action does not apply to a wall button.".into()),
        }
    }

    fn apply_companion_wall_action(&mut self, act: &WallItemAction) -> Result<bool, String> {
        match act.action {
            WallItemVerb::MoveWall => {
                let dest = validate_surface(&self.project, act.surface.as_deref())?;
                let ok = self.apply_companion_command(CompanionCommand::Move {
                    x: Some(0.5),
                    y: Some(0.5),
                    surface: Some(dest.clone()),
                    size: None,
                    instant: false,
                });
                let _ = self.play_widget_event_sfx(Some(&dest), None, SpatialSoundEvent::Drop);
                Ok(ok)
            }
            WallItemVerb::MoveBesideMe => {
                let surface = self
                    .project
                    .followers
                    .slots
                    .first()
                    .and_then(|s| self.follower_current_surface(&s.id))
                    .or_else(|| self.project.surfaces.first().map(|s| s.id.clone()));
                Ok(self.apply_companion_command(CompanionCommand::Move {
                    x: Some(0.76),
                    y: Some(0.5),
                    surface,
                    size: None,
                    instant: false,
                }))
            }
            WallItemVerb::LookAtMe | WallItemVerb::OpenOneBox => {
                if act.action == WallItemVerb::OpenOneBox {
                    self.status = "Companion One-Box focused from Phone Remote.".into();
                }
                Ok(self
                    .apply_companion_command(CompanionCommand::SetMood(CompanionMood::Listening)))
            }
            WallItemVerb::Quiet1h => {
                self.hush_companion(DEFAULT_HUSH_SECS, HushSource::PhoneRemote);
                Ok(true)
            }
            _ => Err("That action does not apply to the Companion.".into()),
        }
    }
}
