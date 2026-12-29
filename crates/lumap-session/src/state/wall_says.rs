//! One sentence that says what is on the wall, and one that says why.
//!
//! The canvas bar, the live console and the phone all show the same words. Whatever keeps the
//! picture off the wall comes first, then whatever is drawn. Every sentence is built from the
//! values that choose the picture: a wrong reason is worse than none, so where the reason is
//! not known it is left out.

use super::stage::WallOwner;
use super::Editor;
use crate::displays::{missing, MonitorInfo};
use lumap_core::project::Surface;
use lumap_core::words::count;

/// Below this the master leaves nothing to see.
const TOO_DARK: f64 = 0.05;

/// How the wall is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WallTone {
    /// Nothing is wrong.
    #[default]
    Fine,
    /// It is not showing what the show would, on purpose or not.
    Notice,
    /// During a live show nothing, or not everything, reaches the wall.
    Trouble,
}

/// What one button can do about it. Blackout, a held wall, the ambient scene and the games
/// have buttons of their own beside the sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallFix {
    /// The master goes to full.
    TurnUp,
    /// The calibration patterns come off.
    TakeOffPatterns,
    /// The Set up tool comes off.
    TakeOffTool,
    /// The blackout ends.
    EndBlackout,
}

impl WallFix {
    /// The button's words.
    pub const fn label(self) -> &'static str {
        match self {
            Self::TurnUp => "Turn up Master",
            Self::TakeOffPatterns => "Take the pattern off",
            Self::TakeOffTool => "Take it off",
            Self::EndBlackout => "End blackout",
        }
    }
}

/// Active tool-on-wall notice for the phone remote and status bars (`None` in a live show or
/// when no Set up tool is on the wall).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolOnWall {
    /// Exact sentence, e.g. `"On the wall: Grid, on projector left."`.
    pub line: String,
    /// Action button label (`"Take it off"`).
    pub button: &'static str,
    /// Confirmation text shown after taking it off (`"Taken off."`).
    pub after: &'static str,
}

/// Returns the active tool notice for remote clients, or `None` in show mode or with no tool up.
#[must_use]
pub fn tool_on_wall(editor: &Editor) -> Option<ToolOnWall> {
    let line = editor.tool_up_line()?;
    Some(ToolOnWall {
        line,
        button: WallFix::TakeOffTool.label(),
        after: "Taken off.",
    })
}

/// What is on the wall, in words.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WallSays {
    /// The sentence. Empty before the first frame.
    pub line: String,
    /// Why, when it is known.
    pub why: String,
    /// How it is doing.
    pub tone: WallTone,
    /// What can be done about it with one press.
    pub fix: Option<WallFix>,
    /// What else can be: a Set up tool can come off whatever else is in the way.
    pub also: Option<WallFix>,
}

impl WallSays {
    /// The sentence and the reason together.
    pub fn whole(&self) -> String {
        if self.why.is_empty() {
            self.line.clone()
        } else {
            format!("{} {}", self.line, self.why)
        }
    }
}

/// One thing that keeps the picture from the wall.
struct Trouble {
    line: String,
    why: &'static str,
    fix: Option<WallFix>,
}

impl Trouble {
    fn new(line: impl Into<String>, why: &'static str) -> Self {
        Self {
            line: line.into(),
            why,
            fix: None,
        }
    }
}

/// Everything that keeps the picture from the wall, what a person must see to first in front.
fn troubles(editor: &Editor, monitors: &[MonitorInfo]) -> Vec<Trouble> {
    let project = &editor.project;
    if editor.open_outputs.is_empty() {
        return vec![Trouble::new(
            "Nothing is on the wall.",
            "No projector window is open.",
        )];
    }
    let mut all = Vec::new();
    let gone = missing(project, &editor.open_outputs, monitors);
    if !gone.is_empty() {
        all.push(Trouble::new(
            format!("Projector {} is unplugged.", gone.join(", ")),
            "The picture returns by itself when it is plugged in.",
        ));
    }
    let small = editor.small_windows();
    if !small.is_empty() {
        all.push(Trouble::new(
            format!(
                "The window of projector {} does not fill its display.",
                small.join(", ")
            ),
            "",
        ));
    }
    // A Set up tool is drawn over a held wall and at full light, whatever Master says.
    let tool = editor.tool_stage_active();
    if project.blackout {
        all.push(Trouble {
            fix: tool.then_some(WallFix::EndBlackout),
            ..Trouble::new("The wall is black.", "Blackout is on.")
        });
    } else if editor.stage.wall_held && !tool {
        all.push(Trouble::new(
            "The wall is held.",
            "It shows what was there when it was held, not your changes.",
        ));
    }
    if project.master < TOO_DARK && !tool {
        all.push(Trouble {
            fix: Some(WallFix::TurnUp),
            ..Trouble::new(
                "The wall is black.",
                if project.master <= 0.0 {
                    "Master is at 0."
                } else {
                    "Master is nearly at 0."
                },
            )
        });
    }
    all
}

/// The surfaces that draw something of the show now.
fn lit(editor: &Editor) -> Vec<&Surface> {
    let project = &editor.project;
    project
        .surfaces
        .iter()
        .filter(|s| s.visible && s.opacity > 0.0 && !s.source.is_empty())
        .filter(|s| project.output(&s.output).is_some_and(|o| o.enabled))
        .collect()
}

/// What is drawn, once nothing keeps it from the wall.
fn picture(editor: &Editor) -> WallSays {
    let says = |line: String, why: &str, tone| WallSays {
        line,
        why: why.into(),
        tone,
        ..WallSays::default()
    };
    let on = |what: &str| format!("On the wall: {what}.");
    match editor.stage_state().owner {
        WallOwner::Tool => {
            let line = editor
                .tool_up()
                .map_or_else(|| on("a Set up tool"), super::tool_stage::ToolUp::line);
            WallSays {
                fix: Some(WallFix::TakeOffTool),
                ..says(
                    line,
                    "Your show comes back when you take it off.",
                    WallTone::Notice,
                )
            }
        }
        WallOwner::Scan => says(
            on("the stripes of a scan"),
            "The show returns when the camera is done.",
            WallTone::Notice,
        ),
        WallOwner::Beacon => says(
            on("the light that finds the controller"),
            "The show returns when the camera is done.",
            WallTone::Notice,
        ),
        WallOwner::Reveal => says(
            on("the room the scan found"),
            "Press any key to skip it. The show returns when it ends.",
            WallTone::Notice,
        ),
        WallOwner::Overlay => WallSays {
            fix: Some(WallFix::TakeOffPatterns),
            ..says(
                on("a calibration pattern over the show"),
                "",
                WallTone::Notice,
            )
        },
        WallOwner::Arcade => says(
            on(&format!("the game {}", editor.builtin_game_title())),
            "",
            WallTone::Fine,
        ),
        WallOwner::SpoutGame => says(on("a game from another app"), "", WallTone::Fine),
        WallOwner::Ambient => {
            // The scene has the wall and nothing to draw on it: the card's own words.
            if let Some(dark) = editor.ambient_dark_because() {
                return says(dark.into(), "", WallTone::Notice);
            }
            let pieces = count(editor.current_ambient_pieces().len(), "piece");
            let why = if editor.presence.takeover.is_some() {
                "Somebody chose it by hand, so the rules leave it alone."
            } else if editor.ambient.held() {
                "It is held on the wall."
            } else if editor.ambient.asked_for() {
                "Somebody asked for it."
            } else {
                "It comes by itself between shows."
            };
            says(
                on(&format!("the ambient scene, {pieces}")),
                why,
                WallTone::Fine,
            )
        }
        WallOwner::Show => show(editor),
    }
}

/// The show's own surfaces: the cue that set them, or how many there are.
fn show(editor: &Editor) -> WallSays {
    let lit = lit(editor).len();
    if lit == 0 {
        return WallSays {
            line: "The wall is black.".into(),
            why: "No surface has anything to show.".into(),
            tone: WallTone::Notice,
            ..WallSays::default()
        };
    }
    let surfaces = count(lit, "surface");
    let cue = editor
        .cues
        .since
        .and(editor.cues.current)
        .and_then(|i| editor.project.cues.get(i));
    let line = match cue {
        Some(cue) => format!("On the wall: cue {}, on {surfaces}.", cue.name),
        None => format!("On the wall: {surfaces} of the show."),
    };
    let why = if editor.cues.paused.is_some() {
        "The show is paused."
    } else {
        ""
    };
    WallSays {
        line,
        why: why.into(),
        tone: WallTone::Fine,
        ..WallSays::default()
    }
}

/// What is on the wall and why, with `monitors` the displays that are plugged in.
pub fn wall_says(editor: &Editor, monitors: &[MonitorInfo]) -> WallSays {
    let mut troubles = troubles(editor, monitors).into_iter();
    let Some(first) = troubles.next() else {
        return picture(editor);
    };
    let more = troubles.count();
    let mut why = first.why.to_string();
    if more > 0 {
        let more = format!("And {} in the way.", count(more, "more thing"));
        why = if why.is_empty() {
            more
        } else {
            format!("{why} {more}")
        };
    }
    let tool = editor.tool_up();
    if let Some(up) = tool {
        let up = format!("{} is on {}.", up.kind.label(), up.place());
        why = format!("{why} {up}").trim_start().to_string();
    }
    WallSays {
        line: first.line,
        why,
        tone: if editor.show_mode {
            WallTone::Trouble
        } else {
            WallTone::Notice
        },
        fix: first.fix,
        also: tool.map(|_| WallFix::TakeOffTool),
    }
}

impl Editor {
    /// The projectors whose window does not fill its display, in order.
    pub fn small_windows(&self) -> Vec<&str> {
        let mut small: Vec<&str> = self
            .windows_not_fullscreen
            .iter()
            .map(String::as_str)
            .collect();
        small.sort_unstable();
        small
    }

    /// Does what a [`WallFix`] says.
    pub fn fix_wall(&mut self, fix: WallFix) {
        match fix {
            WallFix::TurnUp => {
                let now = self.sources.time();
                if let Ok(address) = "/show/master".parse() {
                    let value = lumap_core::params::ParamValue::Number(1.0);
                    let full = lumap_core::params::ParamPatch { address, value };
                    self.handle_control(&full, now);
                }
            }
            WallFix::TakeOffTool => {
                self.exit_tool_stage();
            }
            WallFix::EndBlackout => {
                if self.project.blackout {
                    let now = self.sources.time();
                    self.toggle_blackout(now);
                }
            }
            WallFix::TakeOffPatterns => {
                self.edit_named("Take the pattern off", |p| {
                    for output in &mut p.outputs {
                        output.overlay = None;
                    }
                });
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{demo_project, Overlay, Placement};

    fn display(name: &str, x: i32) -> MonitorInfo {
        MonitorInfo {
            name: name.into(),
            x,
            y: 0,
            width: 1920,
            height: 1080,
            scale: 1.0,
        }
    }

    /// The demo show with projector left open on display D2.
    fn open() -> (Editor, Vec<MonitorInfo>) {
        let mut e = Editor::new(demo_project(), None);
        e.project.output_mut("left").unwrap().placement = Some(Placement {
            monitor: "D2".into(),
            x: 1920,
            y: 0,
        });
        e.open_outputs = vec!["left".into()];
        (e, vec![display("D1", 0), display("D2", 1920)])
    }

    type Change = fn(&mut Editor, &mut Vec<MonitorInfo>);

    /// Everything that keeps the picture from the wall, in the order it is said.
    const IN_THE_WAY: [(&str, Change); 4] = [
        ("Projector left is unplugged.", |_, m| {
            m.pop();
        }),
        (
            "The window of projector left does not fill its display.",
            |e, _| {
                e.windows_not_fullscreen.insert("left".into());
            },
        ),
        ("The wall is black. Blackout is on.", |e, _| {
            e.project.blackout = true;
        }),
        ("The wall is black. Master is at 0.", |e, _| {
            e.project.master = 0.0;
        }),
    ];

    #[test]
    fn each_thing_in_the_way_is_said_alone_and_first_of_two() {
        for (i, (said, change)) in IN_THE_WAY.iter().enumerate() {
            let (mut e, mut m) = open();
            change(&mut e, &mut m);
            let alone = wall_says(&e, &m);
            assert!(alone.whole().starts_with(said), "{}", alone.whole());
            assert!(!alone.whole().contains("more"), "{}", alone.whole());
            assert_eq!(alone.tone, WallTone::Notice);
            e.show_mode = true;
            assert_eq!(wall_says(&e, &m).tone, WallTone::Trouble);
            for (_, second) in &IN_THE_WAY[i + 1..] {
                let (mut e, mut m) = open();
                second(&mut e, &mut m);
                change(&mut e, &mut m);
                let two = wall_says(&e, &m).whole();
                assert!(two.starts_with(said), "{two}");
                assert!(two.ends_with("And 1 more thing in the way."), "{two}");
            }
        }
        // With no window open there is nothing else to say.
        let (mut e, m) = open();
        e.project.blackout = true;
        e.open_outputs.clear();
        assert_eq!(
            wall_says(&e, &m).whole(),
            "Nothing is on the wall. No projector window is open."
        );
    }

    #[test]
    fn a_held_wall_says_so_and_blackout_goes_before_it() {
        let (mut e, m) = open();
        e.set_wall_held(true);
        assert!(wall_says(&e, &m).line.starts_with("The wall is held."));
        e.project.blackout = true;
        assert_eq!(
            wall_says(&e, &m).whole(),
            "The wall is black. Blackout is on."
        );
    }

    #[test]
    fn whatever_owns_the_wall_is_named() {
        let (mut e, m) = open();
        let lit = lit(&e).len();
        assert!(lit > 0);
        assert_eq!(
            wall_says(&e, &m).line,
            format!("On the wall: {} of the show.", count(lit, "surface"))
        );
        let cue = e.store_cue("Opening", 0.0);
        assert!(e.cue_go_id(&cue, 0.0));
        assert_eq!(
            wall_says(&e, &m).line,
            format!("On the wall: cue Opening, on {}.", count(lit, "surface"))
        );
        e.start_room_game_named("Light Chase");
        assert_eq!(wall_says(&e, &m).line, "On the wall: the game Light Chase.");
        e.request_stage_owner(super::super::stage::StageTarget::Show, "test");
        e.project.output_mut("left").unwrap().overlay = Some(Overlay::Grid);
        let pattern = wall_says(&e, &m);
        assert_eq!(
            pattern.line,
            "On the wall: a calibration pattern over the show."
        );
        e.fix_wall(pattern.fix.unwrap());
        assert!(e.project.outputs.iter().all(|o| o.overlay.is_none()));
        for s in &mut e.project.surfaces {
            s.visible = false;
        }
        assert_eq!(
            wall_says(&e, &m).whole(),
            "The wall is black. No surface has anything to show."
        );
    }

    #[test]
    fn a_scene_with_nothing_to_show_is_a_dark_wall_in_the_cards_own_words() {
        use lumap_core::project::{day_part, Piece};
        let (mut e, m) = open();
        let source = e.project.sources[0].id.clone();
        let mut evening = Piece::new("evening", "wall-left", &source);
        evening.hours = Some(day_part("evening").unwrap().hours);
        e.project.ambient.pieces = vec![evening];
        e.fixed_clock_secs = Some(21.0 * 3600.0);
        e.ambient.show();
        e.tick_ambient(0.0);
        e.tick_ambient(20.0);
        let line = wall_says(&e, &m).line;
        assert_eq!(line, "On the wall: the ambient scene, 1 piece.");
        e.fixed_clock_secs = Some(23.5 * 3600.0);
        e.tick_ambient(21.0);
        e.tick_ambient(40.0);
        let dark = wall_says(&e, &m);
        assert_eq!(Some(dark.line.as_str()), e.ambient_dark_because());
        assert_eq!(
            dark.whole(),
            "The wall is dark: no piece is set for this hour."
        );
    }

    #[test]
    fn a_master_at_nothing_is_turned_up_again() {
        let (mut e, m) = open();
        e.project.master = 0.02;
        let says = wall_says(&e, &m);
        assert_eq!(says.why, "Master is nearly at 0.");
        e.fix_wall(says.fix.unwrap());
        assert!((e.project.master - 1.0).abs() < 1e-9);
        assert_eq!(wall_says(&e, &m).tone, WallTone::Fine);
    }

    #[test]
    fn a_tool_on_the_wall_gives_its_line_and_takes_off_without_undo() {
        use super::super::tool_stage::ToolKind;
        use lumap_core::project::TestPattern;

        let (mut e, m) = open();
        assert!(tool_on_wall(&e).is_none());
        let undo_before = e.history.undo_len();

        assert!(e.enter_tool_stage("left", ToolKind::Pattern(TestPattern::Grid)));
        let notice = tool_on_wall(&e).unwrap();
        assert_eq!(notice.line, "On the wall: Grid, on projector left.");
        assert_eq!(notice.button, "Take it off");
        assert_eq!(notice.after, "Taken off.");

        let says = wall_says(&e, &m);
        assert_eq!(says.line, notice.line);
        assert_eq!(says.fix, Some(WallFix::TakeOffTool));

        // Even with blackout on, the tool remains offered via `also`.
        e.project.blackout = true;
        assert_eq!(wall_says(&e, &m).also, Some(WallFix::TakeOffTool));
        e.project.blackout = false;

        // In a live show, no tool notice is returned.
        e.show_mode = true;
        assert!(tool_on_wall(&e).is_none());
        e.show_mode = false;

        // Taking it off restores the show, emits "Taken off.", and adds no undo step.
        assert_eq!(e.take_off_tool(), Some("Taken off."));
        assert_eq!(e.status, "Taken off.");
        assert!(tool_on_wall(&e).is_none());
        assert_eq!(e.history.undo_len(), undo_before);
        assert!(e.take_off_tool().is_none());
        assert!(wall_says(&e, &m).line.starts_with("On the wall: "));
    }

    #[test]
    fn remote_route_takes_off_tool_and_refuses_guest_and_game() {
        use super::super::tool_stage::ToolKind;
        use lumap_control::web::{parse_request_as, RemoteRole, RemoteState};
        use lumap_core::project::TestPattern;

        let (mut e, _) = open();
        assert!(e.enter_tool_stage("left", ToolKind::Pattern(TestPattern::Grid)));
        let undo_before = e.history.undo_len();
        let state = RemoteState {
            tool_on_wall: tool_on_wall(&e).map(|t| t.line),
            ..RemoteState::default()
        };
        for role in [RemoteRole::Guest, RemoteRole::Game] {
            let refused = parse_request_as(role, "POST", "/api/tool/take-off", "{}", &state);
            assert_eq!(refused.status, 403, "{role:?}");
            assert!(e.tool_stage_active());
        }
        let ok = parse_request_as(RemoteRole::Show, "POST", "/api/tool/take-off", "{}", &state);
        assert_eq!(ok.status, 200);
        for cmd in ok.commands {
            assert_eq!(e.run_remote_command(cmd, 0.0), Ok(true));
        }
        assert!(!e.tool_stage_active());
        assert_eq!(e.status, "Taken off.");
        assert_eq!(e.history.undo_len(), undo_before);
    }
}
