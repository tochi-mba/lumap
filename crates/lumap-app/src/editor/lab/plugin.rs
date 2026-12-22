//! The lab's hands and eyes inside egui: a plugin that feeds synthetic input into the editor
//! window (clicks, typing, keys, drags, scrolling, as if a person did them) and reads back the
//! widget tree egui builds for screen readers, so a script can find a button by its label.

use eframe::egui::{
    self, accesskit, Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2,
    TouchPhase, ViewportId,
};
use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};

/// One widget, as the lab's `/lab/ui/tree` reports it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Widget {
    /// Role, e.g. "Button", "`TextInput`".
    pub role: String,
    /// Accessible name (what tests click by).
    pub label: String,
    /// Current value, for inputs and sliders.
    pub value: Option<String>,
    /// Bounds in points: left, top, right, bottom.
    pub rect: [f32; 4],
    /// False when greyed out.
    pub enabled: bool,
    /// Internal AccessKit node id (used for zero-pointer `Click` / `ScrollIntoView`).
    #[serde(skip)]
    pub node_id: Option<accesskit::NodeId>,
}

impl Widget {
    /// Centre of the widget.
    pub fn centre(&self) -> Pos2 {
        Pos2::new(
            f32::midpoint(self.rect[0], self.rect[2]),
            f32::midpoint(self.rect[1], self.rect[3]),
        )
    }
}

/// A dialog that stands open over the editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opened {
    /// When it was first seen open.
    pub at: std::time::Instant,
    /// The lab's own click or key opened it, and nobody has touched anything since.
    pub by_lab: bool,
}

/// Said to the lab when its click or typing met a control only a person may answer.
pub const ONLY_A_PERSON: &str = "Refused: only a person at this computer may answer that. The \
                                 lab can press Ask me later and go on.";

/// Whether the lab's events are what the editor is acting on this frame.
#[derive(Clone, Copy)]
struct LabHand(bool);

/// A control refused the lab since its last request.
#[derive(Clone, Copy)]
struct Refused;

/// True while what happens in the editor is the lab's doing: its events came this frame, or were
/// the last thing pressed here.
#[must_use]
pub fn is_the_lab(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<LabHand>(egui::Id::NULL))
        .is_some_and(|hand| hand.0)
}

/// For a control that takes a yes: true when the lab pressed it, which is refused and said in
/// the lab's answer.
#[must_use]
pub fn refuse_the_lab(ctx: &egui::Context) -> bool {
    let lab = is_the_lab(ctx);
    if lab {
        ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, Refused));
    }
    lab
}

/// Whether a control refused the lab since this was last asked.
pub fn was_refused(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| {
        let refused = d.get_temp::<Refused>(egui::Id::NULL).is_some();
        d.remove::<Refused>(egui::Id::NULL);
        refused
    })
}

/// What the plugin and the lab share.
#[derive(Default)]
pub struct Shared {
    /// Batches of events, one batch per frame, for the editor window.
    pub queue: VecDeque<Vec<Event>>,
    /// Where the lab's last events left the mouse.
    pub pointer: Pos2,
    /// Some of it was thrown away by [`let_go`] since the last event was put in.
    pub dropped: bool,
    /// The latest widget tree.
    pub tree: Vec<Widget>,
    /// Frames the tree has been seen (to wait for a fresh one).
    pub tree_frames: u64,
    /// Last frame instant when real platform user input arrived (before synthetic queue events).
    pub person_at: Option<std::time::Instant>,
    /// When a person last pressed a button or a key, typed or pasted: what they do on purpose,
    /// where `person_at` also counts the mouse moving.
    pub pressed_at: Option<std::time::Instant>,
    /// When the lab's own events last reached the editor.
    pub lab_at: Option<std::time::Instant>,
    /// The Go live check, while it is open.
    pub golive: Option<Opened>,
    /// Settings, while it is open.
    pub settings: Option<Opened>,
    /// The question about unsaved changes, while it is asked.
    pub prompt: Option<Opened>,
    /// What the show asks the person about, while it is asked.
    pub asks: Option<Opened>,
    /// Frames since the lab's last events reached the editor: what they did is known after one.
    pub settled_frames: u8,
    /// True while a platform primary/secondary/middle pointer button is currently held down.
    pub pointer_down: bool,
    /// True when egui reported a focused text field wanting keyboard input on the last frame.
    pub wants_keyboard: bool,
}

/// The egui plugin.
pub struct LabPlugin {
    shared: Arc<Mutex<Shared>>,
}

impl LabPlugin {
    /// A plugin sharing `shared` with the lab.
    pub fn new(shared: Arc<Mutex<Shared>>) -> Self {
        Self { shared }
    }
}

impl egui::Plugin for LabPlugin {
    fn debug_name(&self) -> &'static str {
        "lumap-lab"
    }

    fn input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        if input.viewport_id != ViewportId::ROOT {
            return;
        }
        let mut s = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        // Inspect real human platform input BEFORE appending any synthetic lab events.
        let now = std::time::Instant::now();
        for ev in &input.events {
            match ev {
                Event::PointerButton { pressed, .. } => {
                    s.pointer_down = *pressed;
                    s.person_at = Some(now);
                    s.pressed_at = Some(now);
                }
                Event::Key { .. }
                | Event::Text(_)
                | Event::Ime(_)
                // A screen reader's click: the lab's own are added below.
                | Event::AccessKitActionRequest(_)
                | Event::Paste(_)
                | Event::Cut
                | Event::Copy => {
                    s.person_at = Some(now);
                    s.pressed_at = Some(now);
                }
                Event::PointerMoved(_) | Event::MouseWheel { .. } => {
                    s.person_at = Some(now);
                }
                // A button let go over another program's window is never heard of here.
                Event::PointerGone | Event::WindowFocused(false) => {
                    s.pointer_down = false;
                }
                _ => {}
            }
        }
        if let Some(batch) = s.queue.pop_front() {
            s.lab_at = Some(now);
            s.settled_frames = 0;
            for ev in &batch {
                if let Event::PointerMoved(pos) | Event::PointerButton { pos, .. } = ev {
                    s.pointer = *pos;
                }
            }
            input.events.extend(batch);
        } else {
            s.settled_frames = s.settled_frames.saturating_add(1);
        }
        // A frame with both is the lab's: a person's key never lends it a hand.
        let lab = s.settled_frames == 0 && s.lab_at.is_some()
            || s.lab_at
                .is_some_and(|at| s.pressed_at.is_none_or(|p| p < at));
        drop(s);
        ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, LabHand(lab)));
    }

    fn output_hook(&mut self, ctx: &egui::Context, output: &mut egui::FullOutput) {
        if ctx.viewport_id() != ViewportId::ROOT {
            return;
        }
        let wants_kb = ctx.egui_wants_keyboard_input();
        if let Some(update) = &output.platform_output.accesskit_update {
            let tree = widgets(update);
            let mut s = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
            s.tree = tree;
            s.tree_frames += 1;
            s.wants_keyboard = wants_kb;
        } else {
            let mut s = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
            s.wants_keyboard = wants_kb;
        }
    }
}

/// What stands for the text in a field for a password.
pub const HIDDEN: &str = "(hidden)";

/// The labelled widgets of an AccessKit update. What is typed in a field for a password is not
/// among them, not even while the person has it shown: [`HIDDEN`] stands for it.
pub fn widgets(update: &accesskit::TreeUpdate) -> Vec<Widget> {
    let secret = |node: &accesskit::Node| node.role() == accesskit::Role::PasswordInput;
    // The lines of its text are widgets of their own under it.
    let lines: HashSet<accesskit::NodeId> = update
        .nodes
        .iter()
        .filter(|(_, node)| secret(node))
        .flat_map(|(_, node)| node.children().iter().copied())
        .collect();
    update
        .nodes
        .iter()
        .filter(|(id, _)| !lines.contains(id))
        .filter_map(|(id, node)| {
            let label = node.label().filter(|s| !s.is_empty()).map_or_else(
                || {
                    node.labelled_by()
                        .iter()
                        .filter_map(|caption| {
                            let (_, source) =
                                update.nodes.iter().find(|(key, _)| key == caption)?;
                            source.label().or_else(|| source.value())
                        })
                        .collect::<Vec<_>>()
                        .join(" ")
                },
                str::to_owned,
            );
            let value = match node.value() {
                Some(text) if secret(node) && !text.is_empty() => Some(HIDDEN.to_string()),
                text => text.map(str::to_string),
            };
            if label.is_empty() && value.is_none() {
                return None;
            }
            let b = node.bounds()?;
            Some(Widget {
                role: format!("{:?}", node.role()),
                label,
                value,
                rect: [b.x0 as f32, b.y0 as f32, b.x1 as f32, b.y1 as f32],
                enabled: !node.is_disabled(),
                node_id: Some(*id),
            })
        })
        .collect()
}

/// Only enabled text editors may receive typed input, even if their caption occurs first.
pub fn field<'a>(tree: &'a [Widget], label: &str) -> Option<&'a Widget> {
    tree.iter()
        .filter(|w| {
            w.enabled
                && matches!(
                    w.role.as_str(),
                    "TextInput"
                        | "MultilineTextInput"
                        | "SearchInput"
                        | "EmailInput"
                        | "UrlInput"
                        | "PasswordInput"
                        | "NumberInput"
                        | "SpinButton"
                )
        })
        .filter(|w| w.label.contains(label))
        .min_by_key(|w| w.label != label)
}

/// Finds the `nth` widget labelled exactly `label` (then, failing that, containing it).
pub fn find<'a>(tree: &'a [Widget], label: &str, nth: usize) -> Option<&'a Widget> {
    let exact: Vec<&Widget> = tree.iter().filter(|w| w.label == label).collect();
    if let Some(w) = exact.get(nth) {
        return Some(w);
    }
    tree.iter().filter(|w| w.label.contains(label)).nth(nth)
}

/// Throws away everything the lab has not done yet. A button or key it holds down is still let
/// go, or it would stay down.
pub fn let_go(shared: &mut Shared) {
    if shared.queue.is_empty() {
        return;
    }
    let first = shared
        .queue
        .drain(..)
        .flatten()
        .find(|e| matches!(e, Event::PointerButton { .. } | Event::Key { .. }));
    if let Some(
        up @ (Event::PointerButton { pressed: false, .. } | Event::Key { pressed: false, .. }),
    ) = first
    {
        shared.queue.push_back(vec![up]);
    }
    shared.dropped = true;
}

/// How far the mouse goes and comes back so that letting a button up is no click: twice what
/// egui lets a click wander.
const NO_CLICK: egui::Vec2 = egui::vec2(12.0, 12.0);

/// [`let_go`] for **Pause**: a button the lab holds down comes up where the mouse is, and what
/// it was over is not clicked, nor dragged any further.
pub fn stop_now(shared: &mut Shared) {
    let_go(shared);
    let at = shared.pointer;
    for batch in &mut shared.queue {
        if let [Event::PointerButton { pos, .. }] = batch.as_mut_slice() {
            *pos = at;
            batch.insert(0, Event::PointerMoved(at));
            batch.insert(0, Event::PointerMoved(at + NO_CLICK));
        }
    }
}

/// The frames of events for a click at `pos`: move there, press, release.
pub fn click(pos: Pos2) -> Vec<Vec<Event>> {
    vec![
        vec![Event::PointerMoved(pos)],
        vec![button(pos, true)],
        vec![button(pos, false)],
    ]
}

/// AccessKit `ScrollIntoView` action request for `node_id` (moves scroll area without moving
/// the person's mouse).
pub fn scroll_into_view(node_id: accesskit::NodeId) -> Vec<Vec<Event>> {
    vec![vec![Event::AccessKitActionRequest(
        accesskit::ActionRequest {
            action: accesskit::Action::ScrollIntoView,
            target_tree: accesskit::TreeId::ROOT,
            target_node: node_id,
            data: None,
        },
    )]]
}

/// AccessKit `ScrollIntoView` followed by `Click` for `node_id`, leaving the pointer free.
pub fn accesskit_click(node_id: accesskit::NodeId) -> Vec<Vec<Event>> {
    vec![vec![
        Event::AccessKitActionRequest(accesskit::ActionRequest {
            action: accesskit::Action::ScrollIntoView,
            target_tree: accesskit::TreeId::ROOT,
            target_node: node_id,
            data: None,
        }),
        Event::AccessKitActionRequest(accesskit::ActionRequest {
            action: accesskit::Action::Click,
            target_tree: accesskit::TreeId::ROOT,
            target_node: node_id,
            data: None,
        }),
    ]]
}

/// The frames of a drag from `from` to `to`, in small steps.
pub fn drag(from: Pos2, to: Pos2) -> Vec<Vec<Event>> {
    let mut frames = vec![vec![Event::PointerMoved(from)], vec![button(from, true)]];
    let steps = 8;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        frames.push(vec![Event::PointerMoved(from + (to - from) * t)]);
    }
    frames.push(vec![button(to, false)]);
    frames
}

/// The frames of a key press: down, then up.
pub fn key(key: Key, modifiers: Modifiers) -> Vec<Vec<Event>> {
    let e = |pressed| Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    };
    vec![vec![e(true)], vec![e(false)]]
}

/// The frames of a wheel scroll at `pos`.
pub fn scroll(pos: Pos2, dy: f32) -> Vec<Vec<Event>> {
    vec![
        vec![Event::PointerMoved(pos)],
        vec![Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: egui::vec2(0.0, dy),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        }],
    ]
}

/// Parses "ctrl", "shift", "alt", "cmd" names into modifiers.
pub fn modifiers(names: &[String]) -> Modifiers {
    let mut m = Modifiers::NONE;
    for n in names {
        match n.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => m.ctrl = true,
            "shift" => m.shift = true,
            "alt" | "option" => m.alt = true,
            "cmd" | "command" | "meta" => m.command = true,
            _ => {}
        }
    }
    // lumap's shortcuts are written with `COMMAND`, which egui sets for Ctrl off a Mac.
    if m.ctrl {
        m.command = true;
    }
    m
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    fn w(label: &str, x: f32) -> Widget {
        Widget {
            role: "Button".into(),
            label: label.into(),
            value: None,
            rect: [x, 0.0, x + 10.0, 10.0],
            enabled: true,
            node_id: None,
        }
    }

    #[test]
    fn typing_prefers_an_enabled_input_over_its_caption() {
        let mut tree = vec![w("Name", 1.0), w("Name", 30.0)];
        assert!(field(&tree, "Name").is_none());
        tree[1].role = "TextInput".into();
        assert_eq!(field(&tree, "Name"), tree.get(1));
        assert_eq!(find(&tree, "Name", 0), tree.first());
        tree[1].enabled = false;
        assert!(field(&tree, "Name").is_none());
    }

    #[test]
    fn widgets_are_found_exactly_then_by_part_of_their_label() {
        let tree = vec![
            w("Go live", 0.0),
            w("Go live now", 20.0),
            w("Go live", 40.0),
        ];
        assert_eq!(find(&tree, "Go live", 1).unwrap().rect[0], 40.0);
        assert_eq!(find(&tree, "now", 0).unwrap().label, "Go live now");
        assert!(find(&tree, "Scan", 0).is_none());
        assert_eq!(tree[1].centre(), Pos2::new(25.0, 5.0));
    }

    #[test]
    fn letting_go_drops_what_waits_and_only_lets_a_held_button_up() {
        let mut shared = Shared::default();
        let_go(&mut shared);
        assert!(!shared.dropped, "nothing waited");
        shared.queue.extend(click(Pos2::ZERO));
        let_go(&mut shared);
        assert!(shared.queue.is_empty() && shared.dropped);
        // The press has gone out: its release still follows, and the next click does not.
        shared.queue.extend(click(Pos2::ZERO).into_iter().skip(2));
        shared.queue.extend(click(Pos2::ZERO));
        let_go(&mut shared);
        assert_eq!(shared.queue, [vec![button(Pos2::ZERO, false)]]);
    }

    /// [`let_go`] alone lets the button up where it is, which egui takes for a click.
    #[test]
    fn pause_between_press_and_release_clicks_nothing() {
        for paused in [false, true] {
            let ctx = egui::Context::default();
            let mut at = Pos2::ZERO;
            let mut clicked = false;
            let mut frame = |events: Vec<Event>, at: &mut Pos2| {
                let input = egui::RawInput {
                    events,
                    ..Default::default()
                };
                let _ = ctx.run_ui(input, |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        let button = ui.button("Blackout");
                        *at = button.rect.center();
                        clicked |= button.clicked();
                    });
                });
            };
            frame(Vec::new(), &mut at);
            let pos = at;
            let mut shared = Shared {
                pointer: pos,
                ..Shared::default()
            };
            shared.queue.extend(click(pos));
            for _ in 0..2 {
                let batch = shared.queue.pop_front().unwrap();
                frame(batch, &mut at);
            }
            if paused {
                stop_now(&mut shared);
                assert!(shared.dropped);
            }
            while let Some(batch) = shared.queue.pop_front() {
                frame(batch, &mut at);
            }
            assert_eq!(clicked, !paused);
        }
    }

    #[test]
    fn input_sequences_have_the_right_shape() {
        assert_eq!(click(Pos2::ZERO).len(), 3);
        assert_eq!(drag(Pos2::ZERO, Pos2::new(10.0, 0.0)).len(), 11);
        assert_eq!(key(Key::Space, Modifiers::NONE).len(), 2);
        assert_eq!(scroll(Pos2::ZERO, -40.0).len(), 2);
        let m = modifiers(&["Ctrl".into(), "shift".into(), "nonsense".into()]);
        assert!(m.ctrl && m.shift && !m.alt);
    }

    #[test]
    fn spin_button_and_labelled_by_field_take_typed_input_while_miss_errors() {
        let mut tree = vec![w("BPM", 1.0), w("BPM", 30.0)];
        tree[1].role = "SpinButton".into();
        assert_eq!(field(&tree, "BPM"), tree.get(1));

        // Real egui labelled_by TextEdit resolves via widgets() and accepts typed text.
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut text = String::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let lbl = ui.label("Show title");
                ui.text_edit_singleline(&mut text).labelled_by(lbl.id);
            });
        });
        output.textures_delta.clear();
        if let Some(update) = &output.platform_output.accesskit_update {
            let list = widgets(update);
            assert!(field(&list, "Show title").is_some());
        }
        assert!(field(&tree, "Missing field").is_none());
    }

    #[test]
    fn a_password_is_not_in_the_lab_s_tree_even_while_it_is_shown() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut secret = String::from("made-up-plum-7");
        let mut open = String::from("porch");
        for shown in [false, true] {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.text_edit_singleline(&mut open);
                    let field = ui.add(egui::TextEdit::singleline(&mut secret).password(!shown));
                    crate::theme::named(crate::theme::secret(field), "Password");
                });
            });
            output.textures_delta.clear();
            let update = output.platform_output.accesskit_update.take().unwrap();
            let list = widgets(&update);
            let told = format!("{list:?}");
            assert!(told.contains("porch") && !told.contains("plum"), "{told}");
            let field = field(&list, "Password").unwrap();
            assert_eq!(field.value.as_deref(), Some(HIDDEN));
        }
    }
}
