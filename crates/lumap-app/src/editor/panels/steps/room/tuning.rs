//! A room effect's tuning in the content panel: the scan layers it reads (as badges), and for
//! the effects that read them its intensity, how much the music moves it, whether it keeps
//! off the scan's keep-dark clutter and whether the live camera adds to it, each with a MIDI
//! learn button. Every one is a parameter of the source (`/source/<id>/intensity` and the
//! rest), so OSC, MIDI, cues and undo reach it too.

use super::{drag_kin, edit_kin};
use crate::editor::panels::midi_learn_button;
use crate::editor::panels::param_menu::{param_menu, plain};
use crate::editor::panels::steps::locate_ui::{projector_first, PLACE_HELP};
use crate::editor::Editor;
use eframe::egui::{self, RichText};
use lumap_core::midimap::MidiMode;
use lumap_core::project::{ChristmasMood, RoomEffect, RoomTuning, ScanLayer, SourceKind};
use lumap_session::state::lamp_placing::Stands;

/// Under an effect that plays round controllers with a place.
const PLAYS_ROUND_THEM: &str = "Plays round the controllers standing in the room.";
/// Under one while no controller has a place.
const NONE_PLACED: &str = "This effect plays round a controller standing in the room, and \
     none has a place yet. Hold a controller's trigger and it follows where you point, or \
     give it a place.";
/// Under one while a controller is pointed at the wall.
const FOLLOWS: &str = "Following where you point. Give the controller a place and it stays there.";
/// Gives the controllers a place, from the effect that needs one.
const PLACE_FOR_EFFECT: &str = "Place a controller";

/// Whether `effect` reads its tuning: one that answers to sound, the controller or the camera
/// as an extra. One that draws the same whatever it says does not show it.
pub(super) fn reads_tuning(effect: RoomEffect) -> bool {
    effect.uses_audio() || effect.uses_controller() || effect.uses_live_camera_bonus()
}

/// What the camera does for `effect`, with its reaction `on` or off.
fn camera_words(effect: RoomEffect, on: bool) -> &'static str {
    match (effect, on) {
        (RoomEffect::Stillness, true) => {
            "Stand where the projector's light throws your shadow on the wall, and hold still."
        }
        (RoomEffect::Stillness, false) => {
            "The camera stays off, so nobody is seen. Flowers grow round controllers held still, \
             and along the room's edges."
        }
        (_, true) => "People's shadows join in while the camera watches.",
        (_, false) => "Runs from the scan alone; the camera stays off.",
    }
}

/// The badges for the scan layers `effect` reads, in badge order.
fn badges(ui: &mut egui::Ui, effect: RoomEffect) {
    let tags = effect.scan_tags();
    if tags.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Reads the scan's").weak().small());
        for tag in tags {
            crate::theme::pill_tone(ui, tag.label(), crate::theme::PillTone::Neutral);
        }
    });
}

/// Sets one setting of source `id`'s tuning (and its family's, over the whole room).
pub(super) fn set(editor: &mut Editor, id: &str, commit: bool, f: impl Fn(&mut RoomTuning)) {
    edit_kin(editor, id, commit, |k| {
        if let SourceKind::Room { tuning, .. } = k {
            f(tuning);
        }
    });
}

/// Plain-words hover hint for *Intensity* on `effect`.
fn intensity_tip(effect: RoomEffect) -> &'static str {
    match effect {
        RoomEffect::Trace => "How many comets and how brightly the room's edges glow.",
        RoomEffect::Letters => "More falling letters at once.",
        RoomEffect::ShadowFill => "Brighter sky and rings around each shadow.",
        RoomEffect::ShadowMonsters => "Stronger monsters and glow around each shadow.",
        RoomEffect::Snow => "More snow falling and thicker drifts on ledges.",
        RoomEffect::Bounce => "Brighter balls and stronger edge flashes.",
        RoomEffect::MarbleRun => "Brighter marbles and trails along the ledges.",
        _ => "How strong the effect is overall.",
    }
}

/// Plain-words hover hint for *Audio reactivity* on `effect`.
fn audio_tip(effect: RoomEffect) -> &'static str {
    match effect {
        RoomEffect::Trace => "Loud passages send faster comets and stronger flares on the beat.",
        RoomEffect::Letters => "Letters fall faster and pulse on loud passages.",
        RoomEffect::ShadowFill => "The sky and rings swell with the beat.",
        RoomEffect::ShadowMonsters => "Monsters open wider and roar louder on the beat.",
        RoomEffect::Snow => "Beats make the drifts puff and icicles shimmer.",
        RoomEffect::Bounce => "Beats kick the balls faster and brighten hits.",
        RoomEffect::MarbleRun => "Beats boost the marbles and brighten their wakes.",
        _ => "How strongly the music moves this effect.",
    }
}

/// A share from 0 to 1 with its MIDI learn button.
pub(super) fn share(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    (label, param): (&str, &str),
    now: f32,
    f: impl Fn(&mut RoomTuning, f32),
) {
    share_with_tip(ui, editor, id, (label, param), now, None, f);
}

fn share_with_tip(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    (label, param): (&str, &str),
    now: f32,
    tip: Option<&str>,
    f: impl Fn(&mut RoomTuning, f32),
) {
    let mut v = now;
    ui.horizontal(|ui| {
        let mut r = ui.add(egui::Slider::new(&mut v, 0.0..=1.0).text(label));
        if let Some(text) = tip {
            r = r.on_hover_text(text);
        }
        let address = format!("/source/{id}/{param}");
        param_menu(&r, editor, &address, Some((0.0, 1.0)), plain);
        drag_kin(editor, id, &r, |k| {
            if let SourceKind::Room { tuning, .. } = k {
                f(tuning, v);
            }
        });
        midi_learn_button(
            ui,
            editor,
            &format!("/source/{id}/{param}"),
            MidiMode::Fader,
        );
    });
}

/// A switch with its MIDI learn button.
pub(super) fn switch(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    (label, param): (&str, &str),
    now: bool,
    f: impl Fn(&mut RoomTuning, bool),
) {
    switch_with_tip(ui, editor, id, (label, param), now, None, f);
}

fn switch_with_tip(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    (label, param): (&str, &str),
    now: bool,
    tip: Option<&str>,
    f: impl Fn(&mut RoomTuning, bool),
) {
    let mut on = now;
    ui.horizontal(|ui| {
        let mut r = ui.checkbox(&mut on, label);
        if let Some(text) = tip {
            r = r.on_hover_text(text);
        }
        if r.changed() {
            set(editor, id, true, |t| f(t, on));
        }
        param_menu(&r, editor, &format!("/source/{id}/{param}"), None, plain);
        midi_learn_button(
            ui,
            editor,
            &format!("/source/{id}/{param}"),
            MidiMode::Switch,
        );
    });
}

/// The tuning of room source `id`, showing `effect` with `tuning`.
pub(super) fn controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    effect: RoomEffect,
    tuning: RoomTuning,
) {
    badges(ui, effect);
    if !reads_tuning(effect) {
        return;
    }
    let t = tuning.sane();
    if effect == RoomEffect::ChristmasRoom {
        christmas(ui, editor, id, &t);
    }
    if effect == RoomEffect::RoomApart {
        super::apart::controls(ui, editor, id, t.apart);
    }
    if effect == RoomEffect::FadeTheRoom {
        super::fade::controls(ui, editor, id, t.fade);
        clutter_row(ui, editor, id, effect, t.respect_clutter);
        return;
    }
    share_with_tip(
        ui,
        editor,
        id,
        ("Intensity", "intensity"),
        t.intensity,
        Some(intensity_tip(effect)),
        |tuning, v| tuning.intensity = v,
    );
    if effect.uses_audio() {
        share_with_tip(
            ui,
            editor,
            id,
            ("Audio reactivity", "audio_react"),
            t.audio_react,
            Some(audio_tip(effect)),
            |tuning, v| tuning.audio_react = v,
        );
    }
    // The shadow effects are drawn for people, wherever they stand: no clutter to keep off.
    clutter_row(ui, editor, id, effect, t.respect_clutter);
    if effect.uses_live_camera_bonus() {
        switch_with_tip(
            ui,
            editor,
            id,
            ("Live camera reaction", "camera_react"),
            t.camera_react,
            Some("Lets people's shadows join in while a camera watches."),
            |tuning, on| tuning.camera_react = on,
        );
        ui.label(
            RichText::new(camera_words(effect, t.camera_react))
                .weak()
                .small(),
        );
    }
    if effect.uses_controller() {
        lamps_row(ui, editor);
    }
    if let Some(warning) = super::wonder_notes::flashing(effect) {
        ui.label(RichText::new(warning).small());
    }
    if let Some(words) = super::wonder_notes::controllers(effect) {
        ui.label(RichText::new(words).weak().small());
        if effect.uses_controller() {
            ui.label(
                RichText::new("This works once lumap has located them in the room.")
                    .weak()
                    .small(),
            );
        }
    } else if effect.uses_controller() {
        ui.label(
            RichText::new("Follows the game controller once it is located in the room.")
                .weak()
                .small(),
        );
    }
}

fn clutter_row(ui: &mut egui::Ui, editor: &mut Editor, id: &str, effect: RoomEffect, now: bool) {
    if effect.scan_tags().contains(&ScanLayer::Clutter) {
        switch_with_tip(
            ui,
            editor,
            id,
            ("Respect keep-dark clutter", "respect_clutter"),
            now,
            Some("Keeps light off areas the scan marked as clutter to leave dark."),
            |tuning, on| tuning.respect_clutter = on,
        );
    }
}

/// How *Christmas room* is dressed: the colour of its lights, how much snow falls, and whether
/// there is a tree and somebody comes by.
fn christmas(ui: &mut egui::Ui, editor: &mut Editor, id: &str, t: &RoomTuning) {
    let look = t.christmas;
    let mut mood = look.mood;
    egui::ComboBox::from_label("Christmas lights")
        .selected_text(mood.label())
        .show_ui(ui, |ui| {
            for m in ChristmasMood::ALL {
                ui.selectable_value(&mut mood, m, m.label());
            }
        });
    if mood != look.mood {
        set(editor, id, true, |t| t.christmas.mood = mood);
    }
    share(
        ui,
        editor,
        id,
        ("Falling snow", "christmas_snow"),
        look.snow,
        |t, v| t.christmas.snow = v,
    );
    switch(
        ui,
        editor,
        id,
        ("Tree of light", "christmas_tree"),
        look.tree,
        |t, on| t.christmas.tree = on,
    );
    ui.label(
        RichText::new(if look.tree {
            "It stands where the wall is barest. A wall with no room for it has none."
        } else {
            "The lights start from the middle of the ceiling."
        })
        .weak()
        .small(),
    );
    switch(
        ui,
        editor,
        id,
        ("Christmas visitors", "christmas_visitors"),
        look.visitors,
        |t, on| t.christmas.visitors = on,
    );
    ui.label(
        RichText::new("Every few minutes a sleigh, a robin or a present that jumps.")
            .weak()
            .small(),
    );
}

/// Whether a room effect of the show plays round the controllers standing in the room.
#[must_use]
pub fn plays_round_lamps(editor: &Editor) -> bool {
    editor
        .project
        .sources
        .iter()
        .any(|s| matches!(s.kind, SourceKind::Room { effect, .. } if effect.uses_controller()))
}

/// What the effect plays round: the controllers standing in the room, or, while none has a
/// place, the button that gives them one.
fn lamps_row(ui: &mut egui::Ui, editor: &mut Editor) {
    if crate::editor::panels::steps::pads_ui::placing_row(ui, editor) {
        return;
    }
    let lamps = editor.room_lamps();
    if lamps.iter().any(|l| !l.stands.needs_a_place()) {
        ui.label(RichText::new(PLAYS_ROUND_THEM).weak().small());
        return;
    }
    let following = lamps.iter().any(|l| l.stands == Stands::Following);
    let words = if following { FOLLOWS } else { NONE_PLACED };
    ui.label(RichText::new(words).small());
    let blocked = editor.placing_blocked();
    if ui
        .add_enabled(blocked.is_none(), egui::Button::new(PLACE_FOR_EFFECT))
        .on_hover_text(PLACE_HELP)
        .on_disabled_hover_text(blocked.unwrap_or_default())
        .clicked()
    {
        editor.start_placing_all();
    }
    projector_first(ui, editor, "place them for this effect");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_effects_that_read_their_tuning_show_it() {
        for e in [
            RoomEffect::Trace,
            RoomEffect::Letters,
            RoomEffect::Snow,
            RoomEffect::Topography,
            RoomEffect::RoomArcs,
            RoomEffect::Kintsugi,
            RoomEffect::ShadowPortals,
            RoomEffect::Bounce,
            RoomEffect::MarbleRun,
            RoomEffect::ShadowFill,
            RoomEffect::ShadowMonsters,
            RoomEffect::ChristmasRoom,
            RoomEffect::RoomApart,
            RoomEffect::FadeTheRoom,
        ] {
            assert!(reads_tuning(e), "{e:?}");
        }
    }
}
