//! Guided, optional, re-enterable setup wizard: **Meet your companion**.
//!
//! Six plain-language steps from picking a friend on the wall with zero key up to the developer
//! kit. Technical words (`API`, `MCP`, `endpoint`, `profile`) appear only on Step 6.

use crate::editor::panels::steps::companion_rig_ui::RigSlot;
use crate::editor::panels::{Actions, PanelState};
use crate::editor::Editor;
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};
use lumap_core::companion::manners::TalkPolicy;
use lumap_core::companion::rights::CompanionRight;
use lumap_core::companion::{
    AvatarRig, AvatarStyle, CompanionCommand, CompanionMood, LayeredRig, SpriteSheetRig,
};

/// The door label that opens or re-enters the guided setup wizard.
pub const WIZARD_TITLE: &str = "Meet your companion";
/// Primary button on Step 1 that puts the chosen friend on the wall offline.
pub const SAY_HELLO_BUTTON: &str = "Say hello";
/// One-press button that turns the companion off.
pub const TURN_OFF_BUTTON: &str = "Turn companion off";
/// Honest offline line shown after saying hello with no brain connected.
pub const NO_BRAIN_LINE: &str = "I can chat properly once I have a brain.";

/// One of the six optional setup steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WizardStep {
    /// Choose a character face, hear a sample line, and put it on the wall.
    #[default]
    PickFriend,
    /// Plain permission switches (all off until chosen).
    WhatMayItDo,
    /// Chattiness, quiet hours, bedtime, and wake name.
    HowItBehaves,
    /// Built-in Claude key, local model, or own helper.
    ItsBrain,
    /// Own picture, sprite sheet, or separate face layers.
    ItsLooks,
    /// Technical setup and generated SDK kit.
    ForDevelopers,
}

impl WizardStep {
    /// Every step in order.
    pub const ALL: [Self; 6] = [
        Self::PickFriend,
        Self::WhatMayItDo,
        Self::HowItBehaves,
        Self::ItsBrain,
        Self::ItsLooks,
        Self::ForDevelopers,
    ];

    /// 0-based index into [`Self::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// 1-based step number.
    #[must_use]
    pub const fn number(self) -> usize {
        self.index() + 1
    }

    /// Button label shown in the step strip.
    #[must_use]
    pub fn button_label(self) -> String {
        format!("{}. {}", self.number(), self.label())
    }

    /// Plain step title.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::PickFriend => "Pick a friend",
            Self::WhatMayItDo => "What may it do",
            Self::HowItBehaves => "How it behaves",
            Self::ItsBrain => "Its brain",
            Self::ItsLooks => "Its looks",
            Self::ForDevelopers => "For developers",
        }
    }

    /// Previous step, if any.
    #[must_use]
    pub fn prev(self) -> Option<Self> {
        self.index()
            .checked_sub(1)
            .and_then(|i| Self::ALL.get(i).copied())
    }

    /// Next step, if any.
    #[must_use]
    pub fn next(self) -> Option<Self> {
        Self::ALL.get(self.index() + 1).copied()
    }
}

/// Built-in starter character tile shown on Step 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FriendPreset {
    /// Display name.
    pub name: &'static str,
    /// Procedural avatar style.
    pub style: AvatarStyle,
    /// Accent colour (normalised RGBA).
    pub accent: [f32; 4],
    /// Short plain description.
    pub tagline: &'static str,
    /// Sample voice preview line spoken with no key.
    pub sample_line: &'static str,
}

/// Starter characters available with zero account or key.
pub const FRIEND_PRESETS: [FriendPreset; 4] = [
    FriendPreset {
        name: "Nova",
        style: AvatarStyle::Face,
        accent: [0.35, 0.90, 1.0, 1.0],
        tagline: "Friendly wall pal",
        sample_line: "Hi! Ready to hang out on your wall.",
    },
    FriendPreset {
        name: "Glow",
        style: AvatarStyle::Orb,
        accent: [1.0, 0.72, 0.30, 1.0],
        tagline: "Calm floating light",
        sample_line: "Hello. I will keep a soft watch here.",
    },
    FriendPreset {
        name: "Pip",
        style: AvatarStyle::Minimal,
        accent: [0.45, 0.92, 0.68, 1.0],
        tagline: "Simple ring and dot",
        sample_line: "Hey there. Nice wall you have.",
    },
    FriendPreset {
        name: "Byte",
        style: AvatarStyle::Retro,
        accent: [0.55, 1.0, 0.55, 1.0],
        tagline: "Old-school screen buddy",
        sample_line: "Greetings. Standing by offline.",
    },
];

/// Plain-language permission switch on Step 2, mapped to [`CompanionRight`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WizardRight {
    /// Listen and reply when spoken to locally.
    TalkToMe,
    /// Let the companion see the room camera.
    LookThroughCamera,
    /// Adjust ambient room lighting and brightness.
    ChangeRoomLight,
    /// Ask before creating new wall pieces, cues, or notes.
    MakeThings,
    /// Answer guests in the room (never lets guests change room settings).
    SpeakToGuests,
}

impl WizardRight {
    /// All Step 2 switches in display order.
    pub const ALL: [Self; 5] = [
        Self::TalkToMe,
        Self::LookThroughCamera,
        Self::ChangeRoomLight,
        Self::MakeThings,
        Self::SpeakToGuests,
    ];

    /// Index into [`CompanionWizardState::rights`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Plain-English switch label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::TalkToMe => "Talk to me",
            Self::LookThroughCamera => "Look through the camera",
            Self::ChangeRoomLight => "Change the room's light",
            Self::MakeThings => "Make things",
            Self::SpeakToGuests => "Speak to guests",
        }
    }

    /// Honest note about what leaves this computer.
    #[must_use]
    pub const fn privacy_note(self) -> &'static str {
        match self {
            Self::TalkToMe => "Stays on this computer. Listens only while you talk.",
            Self::LookThroughCamera => {
                "May leave this computer if you connect an outside helper or cloud brain."
            }
            Self::ChangeRoomLight => {
                "Stays on this computer. Changes ambient room scenes and brightness."
            }
            Self::MakeThings => {
                "Stays on this computer. Always asks you first before adding things."
            }
            Self::SpeakToGuests => {
                "Stays on this computer, though guests in the room can hear replies."
            }
        }
    }

    /// Corresponding baseline rule group from `lumap_core::companion::rights`.
    #[must_use]
    pub const fn base_right(self) -> CompanionRight {
        match self {
            Self::TalkToMe | Self::ChangeRoomLight => CompanionRight::DoesIt,
            Self::LookThroughCamera | Self::MakeThings => CompanionRight::AsksFirst,
            Self::SpeakToGuests => CompanionRight::Never,
        }
    }
}

/// Optional thinking backend chosen on Step 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BrainChoice {
    /// No brain connected yet (offline greetings and shortcuts only).
    #[default]
    NoneYet,
    /// Built-in Claude key stored in Settings.
    ClaudeKey,
    /// Local model running on this computer.
    LocalModel,
    /// Owner's own external assistant helper.
    OwnAi,
}

impl BrainChoice {
    /// The three active choices presented on Step 4.
    pub const CHOICES: [Self; 3] = [Self::ClaudeKey, Self::LocalModel, Self::OwnAi];

    /// Plain button label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::NoneYet => "No brain yet (offline only)",
            Self::ClaudeKey => "Built-in Claude key",
            Self::LocalModel => "A model on this computer",
            Self::OwnAi => "My own AI",
        }
    }

    /// Short plain explanation.
    #[must_use]
    pub const fn explanation(self) -> &'static str {
        match self {
            Self::NoneYet => "Greetings, timers, and room shortcuts still work with no key.",
            Self::ClaudeKey => {
                "Uses your Claude key from Settings for quick replies (often under a cent each)."
            }
            Self::LocalModel => {
                "Keeps every word inside your home. Point a local model at lumap when ready."
            }
            Self::OwnAi => {
                "Connect any assistant you build or already run. See Step 6 when you are ready."
            }
        }
    }
}

/// UI state for the re-enterable **Meet your companion** wizard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompanionWizardState {
    /// Active step (any step may be revisited later).
    pub step: WizardStep,
    /// Index into [`FRIEND_PRESETS`].
    pub selected_friend: usize,
    /// True after **Say hello** has put the friend on the wall.
    pub said_hello: bool,
    /// Step 2 switches, indexed by [`WizardRight::index`]. All start `false` (off).
    pub rights: [bool; 5],
    /// Selected brain choice from Step 4.
    pub brain: BrainChoice,
    /// Last voice preview message triggered from Step 1.
    pub voice_preview: Option<String>,
    /// True after hydrating fields from `editor.project.companion`.
    pub hydrated: bool,
}

impl Default for CompanionWizardState {
    fn default() -> Self {
        Self {
            step: WizardStep::PickFriend,
            selected_friend: 0,
            said_hello: false,
            rights: [false; 5],
            brain: BrainChoice::NoneYet,
            voice_preview: None,
            hydrated: false,
        }
    }
}

impl CompanionWizardState {
    /// Builds wizard state hydrated from the saved companion settings in `editor`.
    #[cfg(test)]
    #[must_use]
    pub fn from_editor(editor: &Editor) -> Self {
        let mut state = Self::default();
        state.hydrate_from(editor);
        state
    }

    /// Hydrates step choices and all five Step 2 permission switches from `editor`.
    pub fn hydrate_from(&mut self, editor: &Editor) {
        let c = &editor.project.companion;
        self.selected_friend = FRIEND_PRESETS
            .iter()
            .position(|p| p.name.eq_ignore_ascii_case(c.name.trim()))
            .or_else(|| {
                FRIEND_PRESETS
                    .iter()
                    .position(|p| p.style == c.avatar_style)
            })
            .unwrap_or(0);
        self.said_hello = c.enabled && !c.hidden_until_called;
        self.sync_rights_from(editor);
        if self.brain == BrainChoice::NoneYet && editor.companion.tell.claude_key_present {
            self.brain = BrainChoice::ClaudeKey;
        }
        self.hydrated = true;
    }

    /// Mirrors all five persisted permission switches from `editor.project.companion`.
    pub fn sync_rights_from(&mut self, editor: &Editor) {
        let c = &editor.project.companion;
        self.rights[WizardRight::TalkToMe.index()] = c.mic.enabled;
        self.rights[WizardRight::LookThroughCamera.index()] = c.allow_camera_view;
        self.rights[WizardRight::ChangeRoomLight.index()] = c.allow_ambient_edits;
        self.rights[WizardRight::MakeThings.index()] = c.allow_make_things;
        self.rights[WizardRight::SpeakToGuests.index()] = c.allow_speak_to_guests;
    }

    /// Currently selected starter character preset.
    #[must_use]
    pub fn selected_preset(&self) -> FriendPreset {
        FRIEND_PRESETS
            .get(self.selected_friend)
            .copied()
            .unwrap_or(FRIEND_PRESETS[0])
    }

    /// True only when the user explicitly switched `right` on in Step 2.
    #[must_use]
    pub const fn allows(&self, right: WizardRight) -> bool {
        self.rights[right.index()]
    }

    /// Updates a Step 2 switch and persists it onto `editor.project.companion`.
    pub fn set_right(&mut self, editor: &mut Editor, right: WizardRight, enabled: bool) {
        self.rights[right.index()] = enabled;
        match right {
            WizardRight::TalkToMe if enabled => {
                editor.by_consent_control(|e| e.companion_settings(|c| c.mic.enabled = true));
            }
            WizardRight::TalkToMe => {
                editor.companion_settings(|c| c.mic.enabled = false);
            }
            WizardRight::LookThroughCamera if enabled => {
                editor.by_consent_control(|e| {
                    e.companion_settings(|c| c.allow_camera_view = true);
                });
            }
            WizardRight::LookThroughCamera => {
                editor.companion_settings(|c| c.allow_camera_view = false);
            }
            WizardRight::ChangeRoomLight => {
                editor.companion_settings(|c| c.allow_ambient_edits = enabled);
            }
            WizardRight::MakeThings => {
                editor.companion_settings(|c| c.allow_make_things = enabled);
            }
            WizardRight::SpeakToGuests => {
                editor.companion_settings(|c| c.allow_speak_to_guests = enabled);
            }
        }
    }

    /// Puts the chosen friend on the wall offline with zero key.
    pub fn say_hello(&mut self, editor: &mut Editor) {
        let preset = self.selected_preset();
        editor.companion_settings(|c| {
            c.name = preset.name.to_string();
            c.avatar_style = preset.style;
            c.accent = preset.accent;
        });
        editor.call_companion_back();
        editor.apply_companion_command(CompanionCommand::SetEnabled(true));
        let speak = editor.project.companion.speak_audio;
        editor.apply_companion_command(CompanionCommand::Say {
            text: format!("Hi! I'm {}. {NO_BRAIN_LINE}", preset.name),
            mood: Some(CompanionMood::Happy),
            duration: Some(8.0),
            speak: Some(speak),
        });
        self.said_hello = true;
    }

    /// Turns the companion off in one press and persists `hidden_until_called` so it stays hidden
    /// across restarts until explicitly called back.
    pub fn turn_off(&mut self, editor: &mut Editor) {
        editor.apply_companion_command(CompanionCommand::SetEnabled(false));
        editor.companion_go_away();
        self.said_hello = false;
    }
}

/// Renders the **Meet your companion** wizard body.
pub fn show(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    panel_state: &mut PanelState,
    actions: &mut Actions,
    wizard: &mut CompanionWizardState,
) {
    if !wizard.hydrated {
        wizard.hydrate_from(editor);
    } else {
        wizard.sync_rights_from(editor);
    }
    crate::theme::section_header(ui, WIZARD_TITLE);

    // Step 1 stays uncluttered with one bright button; navigation pills let users revisit any
    // step cleanly without technical jargon on Steps 1 to 5.
    step_strip(ui, wizard);
    ui.add_space(6.0);

    match wizard.step {
        WizardStep::PickFriend => step_pick_friend(ui, editor, wizard),
        WizardStep::WhatMayItDo => step_what_may_it_do(ui, editor, wizard),
        WizardStep::HowItBehaves => step_how_it_behaves(ui, editor),
        WizardStep::ItsBrain => step_its_brain(ui, editor, wizard),
        WizardStep::ItsLooks => step_its_looks(ui, editor, actions),
        WizardStep::ForDevelopers => step_for_developers(ui, editor, panel_state, actions),
    }

    ui.add_space(8.0);
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        if let Some(prev) = wizard.step.prev() {
            if ui.button(format!("Back: {}", prev.label())).clicked() {
                wizard.step = prev;
            }
        }
        if let Some(next) = wizard.step.next() {
            if ui.button(format!("Next: {}", next.label())).clicked() {
                wizard.step = next;
            }
        }
        if editor.project.companion.enabled && ui.button(TURN_OFF_BUTTON).clicked() {
            wizard.turn_off(editor);
        }
    });
}

fn step_strip(ui: &mut egui::Ui, wizard: &mut CompanionWizardState) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for s in WizardStep::ALL {
            if crate::theme::choice(ui, wizard.step == s, s.button_label()).clicked() {
                wizard.step = s;
            }
        }
    });
}

fn step_pick_friend(ui: &mut egui::Ui, editor: &mut Editor, wizard: &mut CompanionWizardState) {
    ui.label(
        RichText::new("Pick a friend to put on your wall. No account or key needed to start.")
            .weak(),
    );
    ui.add_space(6.0);

    egui::Grid::new("lumap-wizard-friends")
        .num_columns(4)
        .spacing(Vec2::splat(8.0))
        .show(ui, |ui| {
            for (idx, preset) in FRIEND_PRESETS.iter().enumerate() {
                let selected = wizard.selected_friend == idx;
                let border = if selected {
                    crate::theme::SIGNAL
                } else {
                    crate::theme::LINE
                };
                let fill = if selected {
                    crate::theme::RAISED
                } else {
                    crate::theme::INK
                };
                egui::Frame::new()
                    .fill(fill)
                    .stroke(Stroke::new(if selected { 1.6 } else { 1.0 }, border))
                    .corner_radius(6.0)
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.set_min_width(126.0);
                        ui.vertical_centered(|ui| {
                            draw_friend_face(ui, preset);
                            if ui
                                .selectable_label(selected, RichText::new(preset.name).strong())
                                .clicked()
                            {
                                wizard.selected_friend = idx;
                            }
                            ui.label(RichText::new(preset.tagline).weak().small());
                            if ui.small_button(format!("Hear {}", preset.name)).clicked() {
                                wizard.selected_friend = idx;
                                wizard.voice_preview = Some(preset.sample_line.to_string());
                                if editor.project.companion.enabled {
                                    let speak = editor.project.companion.speak_audio;
                                    editor.apply_companion_command(CompanionCommand::Say {
                                        text: preset.sample_line.to_string(),
                                        mood: Some(CompanionMood::Happy),
                                        duration: Some(4.0),
                                        speak: Some(speak),
                                    });
                                }
                            }
                        });
                    });
            }
        });

    if let Some(sample) = &wizard.voice_preview {
        ui.add_space(4.0);
        let name = wizard.selected_preset().name;
        ui.label(
            RichText::new(format!("{name} says: \"{sample}\""))
                .weak()
                .small(),
        );
    }

    ui.add_space(8.0);
    // The single bright action button on Step 1.
    let say_hello = egui::Button::new(
        RichText::new(SAY_HELLO_BUTTON)
            .color(crate::theme::INK)
            .strong(),
    )
    .fill(crate::theme::SIGNAL)
    .stroke(Stroke::new(1.0, crate::theme::SIGNAL))
    .min_size(Vec2::new(148.0, crate::theme::TARGET));
    if ui.add(say_hello).clicked() {
        wizard.say_hello(editor);
    }

    if wizard.said_hello || editor.project.companion.enabled {
        ui.add_space(6.0);
        crate::theme::notice(ui, NO_BRAIN_LINE, crate::theme::SIGNAL);
        ui.label(
            RichText::new(
                "Two ways to give it a brain: add a Claude key, or use a model on this computer.",
            )
            .weak()
            .small(),
        );
    }
}

fn draw_friend_face(ui: &mut egui::Ui, preset: &FriendPreset) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(42.0), egui::Sense::hover());
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Image,
            true,
            format!("{} character preview", preset.name),
        )
    });
    let accent = Color32::from_rgba_unmultiplied(
        (preset.accent[0] * 255.0).round() as u8,
        (preset.accent[1] * 255.0).round() as u8,
        (preset.accent[2] * 255.0).round() as u8,
        255,
    );
    let p = ui.painter();
    let c = rect.center();
    let r = rect.width() * 0.44;
    match preset.style {
        AvatarStyle::Face => {
            p.circle_filled(c, r, crate::theme::INK);
            p.circle_stroke(c, r, Stroke::new(1.8, accent));
            p.circle_filled(c + Vec2::new(-6.0, -3.0), 2.4, crate::theme::TEXT);
            p.circle_filled(c + Vec2::new(6.0, -3.0), 2.4, crate::theme::TEXT);
            p.line_segment(
                [c + Vec2::new(-6.0, 6.0), c + Vec2::new(6.0, 6.0)],
                Stroke::new(1.8, accent),
            );
        }
        AvatarStyle::Orb => {
            p.circle_filled(c, r, accent.gamma_multiply(0.35));
            p.circle_filled(c, r * 0.62, accent);
            p.circle_filled(c + Vec2::new(-4.0, -4.0), 3.0, Color32::WHITE);
        }
        AvatarStyle::Minimal => {
            p.circle_stroke(c, r, Stroke::new(2.0, accent));
            p.circle_filled(c, 5.0, accent);
        }
        AvatarStyle::Retro => {
            let box_rect = egui::Rect::from_center_size(c, Vec2::splat(r * 1.9));
            p.rect_filled(box_rect, 4.0, crate::theme::INK);
            p.rect_stroke(
                box_rect,
                4.0,
                Stroke::new(1.6, accent),
                egui::StrokeKind::Inside,
            );
            p.rect_filled(
                egui::Rect::from_center_size(c + Vec2::new(-6.0, -3.0), Vec2::new(5.0, 3.0)),
                1.0,
                accent,
            );
            p.rect_filled(
                egui::Rect::from_center_size(c + Vec2::new(6.0, -3.0), Vec2::new(5.0, 3.0)),
                1.0,
                accent,
            );
            p.line_segment(
                [c + Vec2::new(-7.0, 7.0), c + Vec2::new(7.0, 7.0)],
                Stroke::new(1.6, accent),
            );
        }
    }
}

fn step_what_may_it_do(ui: &mut egui::Ui, editor: &mut Editor, wizard: &mut CompanionWizardState) {
    ui.label(RichText::new("Turn on only what you want your companion to do.").weak());
    ui.add_space(6.0);
    for right in WizardRight::ALL {
        let mut on = wizard.allows(right);
        if crate::theme::toggle(ui, &mut on, right.label()).changed() {
            wizard.set_right(editor, right, on);
        }
        ui.label(
            RichText::new(format!(
                "  {} ({})",
                right.privacy_note(),
                right.base_right().label()
            ))
            .weak()
            .small(),
        );
        ui.add_space(3.0);
    }
}

fn step_how_it_behaves(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.label(RichText::new("Choose when it speaks and when the room stays quiet.").weak());
    ui.add_space(6.0);

    // Chattiness.
    let current_policy = editor.companion_manners().talk_policy;
    ui.label(RichText::new("How chatty").strong());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for policy in TalkPolicy::ALL {
            if crate::theme::choice(ui, current_policy == policy, policy.label()).clicked() {
                editor.set_companion_talk_policy(policy);
            }
        }
    });

    ui.add_space(6.0);
    // Quiet hours.
    let quiet = editor.project.night_mode.quiet.clone();
    let mut quiet_on = quiet.on;
    let mut from_hour = quiet.from.hour;
    let mut to_hour = quiet.to.hour;
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut quiet_on, "Keep quiet hours");
        ui.label("from");
        ui.add(
            egui::DragValue::new(&mut from_hour)
                .range(0..=23)
                .suffix(":00"),
        );
        ui.label("to");
        ui.add(
            egui::DragValue::new(&mut to_hour)
                .range(0..=23)
                .suffix(":00"),
        );
    });
    if quiet_on != quiet.on || from_hour != quiet.from.hour || to_hour != quiet.to.hour {
        editor.edit_night_mode("Set quiet hours", |cfg| {
            cfg.quiet.on = quiet_on;
            cfg.quiet.from.hour = from_hour;
            cfg.quiet.to.hour = to_hour;
        });
    }

    ui.add_space(4.0);
    // Bedtime schedule.
    let night = &editor.project.night_mode;
    let mut sched = night.schedule_enabled;
    let mut start_hour = night.start_hour;
    let mut end_hour = night.end_hour;
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut sched, "Evening bedtime schedule");
        ui.label("starts");
        ui.add(
            egui::DragValue::new(&mut start_hour)
                .range(0..=23)
                .suffix(":00"),
        );
        ui.label("ends");
        ui.add(
            egui::DragValue::new(&mut end_hour)
                .range(0..=23)
                .suffix(":00"),
        );
    });
    if sched != editor.project.night_mode.schedule_enabled
        || start_hour != editor.project.night_mode.start_hour
        || end_hour != editor.project.night_mode.end_hour
    {
        editor.edit_night_mode("Set bedtime", |cfg| {
            cfg.schedule_enabled = sched;
            cfg.start_hour = start_hour;
            cfg.end_hour = end_hour;
        });
    }

    ui.add_space(6.0);
    // Wake name.
    let mut wake = editor.project.companion.mic.wake_word.clone();
    ui.horizontal_wrapped(|ui| {
        let lbl = ui.label("Name it answers to");
        let resp = ui
            .add(egui::TextEdit::singleline(&mut wake).desired_width(140.0))
            .labelled_by(lbl.id);
        if resp.changed() {
            editor.companion_settings_live(false, |c| c.mic.wake_word = wake);
        }
        if resp.lost_focus() {
            editor.commit();
        }
    });
}

fn step_its_brain(ui: &mut egui::Ui, editor: &Editor, wizard: &mut CompanionWizardState) {
    ui.label(
        RichText::new("Pick how it thinks when you ask something open-ended. Optional.").weak(),
    );
    ui.add_space(6.0);
    for choice in BrainChoice::CHOICES {
        let selected = wizard.brain == choice;
        if crate::theme::choice(ui, selected, choice.label()).clicked() {
            wizard.brain = choice;
        }
        ui.label(
            RichText::new(format!("  {}", choice.explanation()))
                .weak()
                .small(),
        );
        ui.add_space(3.0);
    }

    if wizard.brain == BrainChoice::ClaudeKey {
        let tell = &editor.companion.tell;
        let line = if tell.claude_key_present {
            format!(
                "Claude key is ready. Today: ${:.2} of ${:.2} daily limit.",
                tell.claude_today_usd, tell.claude_day_limit_usd
            )
        } else {
            "No Claude key saved yet. Open Settings > Companion / AI to paste one.".to_string()
        };
        crate::theme::notice(
            ui,
            &line,
            if tell.claude_key_present {
                crate::theme::SIGNAL
            } else {
                crate::theme::WARNING
            },
        );
    }
    if wizard.brain == BrainChoice::NoneYet {
        ui.label(
            RichText::new(format!(
                "{NO_BRAIN_LINE} Offline greetings and room shortcuts still work."
            ))
            .weak()
            .small(),
        );
    }
}

fn step_its_looks(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    ui.label(
        RichText::new("Keep the drawn face, or give it your own picture, sprite sheet, or layers.")
            .weak(),
    );
    ui.add_space(6.0);

    ui.horizontal_wrapped(|ui| {
        if ui.button("Use own picture").clicked() {
            actions.pick_companion_avatar = true;
        }
        if ui.button("Sprite sheet").clicked() {
            editor.apply_companion_command(CompanionCommand::SetAvatarRig(Some(
                AvatarRig::SpriteSheet(SpriteSheetRig::default()),
            )));
        }
        if ui.button("Separate layers").clicked() {
            editor.apply_companion_command(CompanionCommand::SetAvatarRig(Some(
                AvatarRig::Layered(LayeredRig::default()),
            )));
        }
        if ui.button("Back to drawn face").clicked() {
            editor.apply_companion_command(CompanionCommand::SetAvatar(String::new()));
            editor.apply_companion_command(CompanionCommand::SetAvatarRig(None));
        }
    });

    ui.add_space(4.0);
    let path = editor.project.companion.avatar_path.trim();
    if !path.is_empty() {
        let short = std::path::Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(path);
        ui.label(RichText::new(format!("Current picture: {short}")).small());
    }
    match editor.project.companion.avatar_rig.as_ref() {
        None => {
            ui.label(
                RichText::new("Face style: drawn face or single picture.")
                    .weak()
                    .small(),
            );
        }
        Some(AvatarRig::SpriteSheet(sheet)) => {
            ui.label(
                RichText::new("Sprite sheet ready. Pick one image with moods in rows.").small(),
            );
            if ui.small_button("Choose sprite sheet image").clicked() {
                actions.pick_companion_rig = Some(RigSlot::Sheet);
            }
            if !sheet.path.is_empty() {
                ui.label(
                    RichText::new(format!("Sheet: {}", sheet.path))
                        .weak()
                        .small(),
                );
            }
        }
        Some(AvatarRig::Layered(_)) => {
            ui.label(
                RichText::new("Separate layers ready. Pick head, eyes, and mouth images.").small(),
            );
            ui.horizontal_wrapped(|ui| {
                for slot in RigSlot::LAYERS {
                    if ui.small_button(slot.label()).clicked() {
                        actions.pick_companion_rig = Some(slot);
                    }
                }
            });
        }
    }
}

fn step_for_developers(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    panel_state: &mut PanelState,
    actions: &mut Actions,
) {
    ui.label(
        RichText::new(
            "Start the local API and MCP server, choose an access profile, copy the endpoint, or \
             export the generated SDK kit.",
        )
        .weak()
        .small(),
    );
    ui.add_space(4.0);
    super::developer_kit_body(ui, editor, panel_state, actions);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "companion_wizard_tests.rs"]
mod tests;
