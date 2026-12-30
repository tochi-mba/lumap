//! What the Game card opens with: the people, a chip for each, and the games, a tile for each
//! with a moving picture of it on this room's surfaces. One button plays the tile that is
//! chosen. While a game runs, the chips have the scores.

use super::super::super::state::game_players::{GamePerson, Presence};
use super::super::Actions;
use super::game_films::{Films, Tile};
use crate::editor::Editor;
use eframe::egui::{self, Color32, RichText, Sense};
use lumap_core::arcade::{colour_name, most_players, shape_name, GameKind, Held};
use lumap_core::library::{self, Item, Kind};
use std::sync::Arc;
use std::time::Instant;

/// Switches Game Mode (Spout) on from the launcher.
pub const CONNECT_OWN_GAME: &str = "Connect your own game";
/// Said when nobody is there and phones can join.
pub const NOBODY: &str =
    "Switch on a controller, scan the code with a phone, or use the arrows and Space";
/// Said when nobody is there and the phone remote is off: there is no code to scan.
pub const NOBODY_NO_PHONES: &str =
    "Switch on a controller, start the phone remote to play with phones, or use the arrows and \
     Space";

/// The narrowest a tile is drawn: two stand side by side in the panel as it opens.
const TILE: f32 = 118.0;
/// The most tiles in a row: more would be a strip of stamps.
const MOST_IN_A_ROW: usize = 4;
/// Between a tile's edge and what is in it.
const PAD: f32 = 6.0;

/// How a screen reader says who `person` is and how they do; the UI tests find the chip by it.
#[must_use]
pub fn spoken(person: &GamePerson) -> String {
    let seat = person.seat;
    let mut said = vec![
        format!("Player {seat}"),
        person.name.clone(),
        format!("{} {}", colour_name(seat).to_lowercase(), shape_name(seat)),
    ];
    match person.presence {
        Presence::Playing => {}
        Presence::Away => said.push("away".into()),
        Presence::On => said.push("switched on".into()),
    }
    said.extend(person.score.map(|score| format!("score {score}")));
    let battery = person.battery.map(str::to_lowercase);
    said.extend(battery.map(|battery| format!("battery {battery}")));
    said.join(", ")
}

/// The row of chips, or how to become one.
pub(super) fn people(ui: &mut egui::Ui, editor: &Editor, films: &mut Films) {
    let people = editor.game_people(Instant::now());
    if people.is_empty() {
        let phones = editor.remote_base_url().is_some();
        let words = if phones { NOBODY } else { NOBODY_NO_PHONES };
        ui.label(RichText::new(words).small());
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for person in &people {
            chip(ui, films, person);
        }
    });
}

/// One person: their shape in their colour, what they are called, and their score, or what is
/// the matter. Somebody away has a hollow one.
fn chip(ui: &mut egui::Ui, films: &mut Films, person: &GamePerson) {
    const MARK: f32 = 16.0;
    const GAP: f32 = 5.0;
    let there = person.presence == Presence::Playing;
    let colour = if there {
        crate::theme::TEXT
    } else {
        crate::theme::MUTED
    };
    let name: String = person.name.chars().take(16).collect();
    let after = match (person.presence, person.score) {
        (Presence::Away, _) => Some("away".to_string()),
        (_, Some(score)) => Some(score.to_string()),
        _ if person.low => Some("low battery".to_string()),
        _ => None,
    };
    let strong = egui::FontId::new(12.0, crate::theme::strong_family());
    let small = egui::FontId::proportional(11.0);
    let name = ui.painter().layout_no_wrap(name, strong.clone(), colour);
    let scored = person.score.is_some() && person.presence != Presence::Away;
    let after = after.map(|words| {
        let (font, colour) = if scored {
            (strong, crate::theme::TEXT)
        } else {
            (small, crate::theme::MUTED)
        };
        ui.painter().layout_no_wrap(words, font, colour)
    });
    let more = after.as_ref().map_or(0.0, |g| g.size().x + GAP);
    let size = egui::vec2(MARK + name.size().x + more + GAP + 2.0 * 7.0, 24.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let said = spoken(person);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
    let painter = ui.painter();
    let round = egui::CornerRadius::same(12);
    if person.presence != Presence::Away {
        painter.rect_filled(rect, round, crate::theme::RAISED);
    }
    let edge = egui::Stroke::new(1.0, crate::theme::LINE);
    painter.rect_stroke(rect, round, edge, egui::StrokeKind::Inside);
    let middle = rect.center().y;
    let mut x = rect.left() + 7.0;
    let mark =
        egui::Rect::from_min_size(egui::pos2(x, middle - MARK * 0.5), egui::vec2(MARK, MARK));
    let tint = Color32::WHITE.gamma_multiply(match person.presence {
        Presence::Playing => 1.0,
        Presence::On => 0.6,
        Presence::Away => 0.3,
    });
    painter.image(films.mark(ui.ctx(), person.seat), mark, whole(), tint);
    x += MARK + GAP;
    let line = |x: f32, galley: &Arc<egui::Galley>| egui::pos2(x, middle - galley.size().y * 0.5);
    let wide = name.size().x;
    painter.galley(line(x, &name), name, colour);
    x += wide + GAP;
    if let Some(after) = after {
        painter.galley(line(x, &after), after, colour);
    }
    response.on_hover_text(about(person));
}

/// What a chip says when the pointer rests on it.
fn about(person: &GamePerson) -> String {
    let what = match (person.presence, person.held) {
        (Presence::Away, _) => "Out of reach, or its battery is empty",
        (Presence::On, _) => "Switched on. Any button joins once a game is chosen",
        (_, Held::Keys) => "The arrows or WASD, and Space",
        _ => "In the game",
    };
    let battery = person.battery.map(|b| format!(". Battery: {b}"));
    format!(
        "Player {}. {what}{}",
        person.seat,
        battery.unwrap_or_default()
    )
}

fn whole() -> egui::Rect {
    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0))
}

/// How many tiles stand in a row `room` across, with `gap` between them.
fn columns(room: f32, gap: f32) -> usize {
    let fit = ((room + gap) / (TILE + gap)).floor().max(1.0);
    (fit as usize).min(MOST_IN_A_ROW)
}

/// The name on `tile`.
#[must_use]
pub fn title(editor: &Editor, tile: Tile) -> String {
    match tile {
        Tile::Game(kind) => Item::Game(kind).name().to_string(),
        Tile::Own(place) => {
            let own = editor.project.game.own.get(place);
            own.map_or_else(String::new, |own| own.name.clone())
        }
    }
}

const fn kind(tile: Tile) -> GameKind {
    match tile {
        Tile::Game(kind) => kind,
        Tile::Own(_) => GameKind::OwnGame,
    }
}

/// Why `tile` cannot be played as things are.
fn why_not(editor: &Editor, tile: Tile) -> Option<&'static str> {
    match tile {
        Tile::Game(_) => None,
        Tile::Own(place) => editor.project.game.own.get(place)?.problem(),
    }
}

/// How a screen reader says `tile`; the UI tests find it by this.
#[must_use]
pub fn tile_name(editor: &Editor, tile: Tile) -> String {
    let who = why_not(editor, tile).map_or_else(
        || kind(tile).players().to_string(),
        |why| format!("cannot be played yet: {why}"),
    );
    format!("{}, {who}", title(editor, tile))
}

/// What the button that plays `tile` says.
#[must_use]
pub fn play_name(editor: &Editor, tile: Tile) -> String {
    match tile {
        Tile::Game(kind) => kind.play_label().to_string(),
        Tile::Own(_) => format!("Play {}", title(editor, tile)),
    }
}

/// The tiles, the button that plays the chosen one, and the way to a game of another engine.
pub(super) fn tiles(ui: &mut egui::Ui, editor: &mut Editor, films: &mut Films, act: &mut Actions) {
    let own = editor.project.game.own.len();
    let all: Vec<Tile> = library::of(Kind::Game)
        .filter_map(|item| match item {
            Item::Game(kind) => Some(Tile::Game(kind)),
            _ => None,
        })
        .chain((0..own).map(Tile::Own))
        .collect();
    let held = editor.game.pads.pads.iter();
    let held = held.filter(|p| p.role.player().is_some()).count();
    if held > 1 {
        let room = editor.room_for_players();
        ui.label(RichText::new(format!("Room for {room} on this wall")).small())
            .on_hover_text(
                "How many can play on your mapped surfaces without standing on each other. \
                 More may join: it is only a little crowded",
            );
    }
    // Until somebody chooses, the first game that everybody with a controller can play.
    let suits = |t: &&Tile| held <= usize::from(most_players(kind(**t)));
    let chosen = films.chosen.filter(|t| all.contains(t));
    let chosen = chosen.or_else(|| all.iter().find(suits).copied());
    let chosen = chosen.unwrap_or(Tile::Game(GameKind::LightChase));

    let now = ui.input(|i| i.time);
    let aspect = films.aspect(editor, now);
    let gap = ui.spacing().item_spacing.x;
    let room = ui.available_width();
    let across = columns(room, gap);
    let width = (room - gap * (across as f32 - 1.0)) / across as f32;
    let (seen, looked_at, mut play) =
        draw_grid(ui, editor, films, &all, chosen, aspect, across, width);
    let still =
        editor.power.pause_previews || editor.show_mode || ui.style().animation_time < f32::EPSILON;
    films.turn(ui.ctx(), editor, &seen, looked_at, still);

    ui.add_space(2.0);
    let chosen = films.chosen.filter(|t| all.contains(t)).unwrap_or(chosen);
    let why = why_not(editor, chosen);
    let label = play_name(editor, chosen);
    ui.horizontal_wrapped(|ui| {
        let button =
            crate::theme::primary_button_enabled(ui, why.is_none(), &label, why.unwrap_or(""));
        play |= button.on_hover_text(blurb(editor, chosen)).clicked();
        connect_button(ui, editor);
    });
    if held > 0 {
        ui.label(RichText::new(for_whom(kind(chosen), held)).weak().small());
    }
    if play && start(editor, chosen) && editor.open_outputs.is_empty() {
        act.open_placed_outputs = true;
    }
}

/// Draws the tile grid and handles pointer selection and arrow / Enter / Space navigation.
#[allow(clippy::too_many_arguments)]
fn draw_grid(
    ui: &mut egui::Ui,
    editor: &Editor,
    films: &mut Films,
    all: &[Tile],
    chosen: Tile,
    aspect: f32,
    across: usize,
    width: f32,
) -> (Vec<Tile>, Option<Tile>, bool) {
    let mut seen = Vec::new();
    let mut tile_ids = Vec::with_capacity(all.len());
    let mut focused_idx = None;
    let mut looked_at = Some(chosen);
    let mut play = false;
    let mut idx = 0usize;
    for row in all.chunks(across) {
        let texts: Vec<Texts> = row
            .iter()
            .map(|&tile| Texts::of(ui, editor, tile, width - 2.0 * PAD))
            .collect();
        let tall = texts.iter().map(Texts::height).fold(0.0, f32::max);
        ui.horizontal_top(|ui| {
            for (&tile, texts) in row.iter().zip(texts) {
                let size = egui::vec2(width, tall);
                let picked = tile == chosen;
                let response = one(
                    ui,
                    editor,
                    films,
                    tile,
                    texts,
                    Look {
                        size,
                        aspect,
                        picked,
                    },
                );
                tile_ids.push(response.id);
                if ui.is_rect_visible(response.rect) {
                    seen.push(tile);
                }
                if response.has_focus() {
                    ui.memory_mut(|m| {
                        m.set_focus_lock_filter(
                            response.id,
                            egui::EventFilter {
                                horizontal_arrows: true,
                                vertical_arrows: true,
                                ..Default::default()
                            },
                        );
                    });
                    focused_idx = Some(idx);
                    looked_at = Some(tile);
                } else if response.hovered() {
                    looked_at = Some(tile);
                }
                if response.clicked() {
                    films.chosen = Some(tile);
                }
                play |= response.double_clicked() && why_not(editor, tile).is_none();
                idx += 1;
            }
        });
    }
    if let Some(cur) = focused_idx {
        let (target, activate) = tile_key_action(ui, cur, all.len(), across);
        if let Some(next) = target {
            films.chosen = Some(all[next]);
            ui.memory_mut(|m| m.request_focus(tile_ids[next]));
        }
        if activate && why_not(editor, all[cur]).is_none() {
            films.chosen = Some(all[cur]);
            play = true;
        }
    }
    (seen, looked_at, play)
}

/// Opens the game on `tile`. It lets go of the keyboard focus, so Space and the arrows reach it.
fn start(editor: &mut Editor, tile: Tile) -> bool {
    match tile {
        Tile::Game(kind) => {
            editor.open_room_game(kind);
            true
        }
        Tile::Own(place) => editor.open_own_game(place),
    }
}

fn blurb(editor: &Editor, tile: Tile) -> String {
    match tile {
        Tile::Game(kind) => Item::Game(kind).line().to_string(),
        Tile::Own(place) => {
            let own = editor.project.game.own.get(place);
            own.map_or_else(String::new, lumap_core::arcade::OwnGame::sentence)
        }
    }
}

/// The words on a tile, laid out for its width.
struct Texts {
    title: Arc<egui::Galley>,
    who: Arc<egui::Galley>,
}

impl Texts {
    fn of(ui: &egui::Ui, editor: &Editor, tile: Tile, width: f32) -> Self {
        let why = why_not(editor, tile);
        let lay = |text: String, font: egui::FontId, colour: Color32| {
            ui.painter().layout(text, font, colour, width)
        };
        let strong = egui::FontId::new(13.0, crate::theme::strong_family());
        let small = egui::FontId::proportional(11.0);
        // Why it cannot be played is to be read; how many can is there when it is looked for.
        let (who, colour) = match why {
            Some(why) => (why, crate::theme::TEXT),
            None => (kind(tile).players(), crate::theme::MUTED),
        };
        Self {
            title: lay(title(editor, tile), strong, crate::theme::TEXT),
            who: lay(who.to_string(), small, colour),
        }
    }

    fn height(&self) -> f32 {
        self.title.size().y + self.who.size().y
    }
}

/// How a tile is drawn: `size` is its width and the height of its words.
#[derive(Clone, Copy)]
struct Look {
    size: egui::Vec2,
    aspect: f32,
    picked: bool,
}

/// One game: its picture, its name and who can play it, or why nobody can.
fn one(
    ui: &mut egui::Ui,
    editor: &Editor,
    films: &Films,
    tile: Tile,
    texts: Texts,
    look: Look,
) -> egui::Response {
    let inner = look.size.x - 2.0 * PAD;
    let tall = (inner / look.aspect.max(0.1)).clamp(36.0, inner * 0.75);
    let size = egui::vec2(look.size.x, tall + look.size.y + 3.0 * PAD);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let name = tile_name(editor, tile);
    let picked = look.picked;
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, true, picked, name.clone())
    });
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let round = egui::CornerRadius::same(6);
        let fill = if response.hovered() {
            crate::theme::HOVER
        } else {
            crate::theme::RAISED
        };
        painter.rect_filled(rect, round, fill);
        let edge = if picked {
            egui::Stroke::new(2.0, crate::theme::SIGNAL)
        } else if response.has_focus() {
            egui::Stroke::new(2.0, crate::theme::TEXT)
        } else {
            egui::Stroke::new(1.0, crate::theme::LINE)
        };
        painter.rect_stroke(rect, round, edge, egui::StrokeKind::Inside);
        let screen =
            egui::Rect::from_min_size(rect.min + egui::vec2(PAD, PAD), egui::vec2(inner, tall));
        painter.rect_filled(screen, egui::CornerRadius::same(3), Color32::BLACK);
        if let Some(picture) = films.picture(tile) {
            // The whole wall, whatever its shape: a tall door stands in the middle.
            let wide = (tall * look.aspect).min(inner);
            let fitted = egui::vec2(wide, wide / look.aspect.max(0.1));
            let at = egui::Rect::from_center_size(screen.center(), fitted);
            let dim = if why_not(editor, tile).is_some() {
                0.35
            } else {
                1.0
            };
            painter.image(picture, at, whole(), Color32::WHITE.gamma_multiply(dim));
        }
        let mut at = egui::pos2(rect.left() + PAD, screen.bottom() + PAD);
        let next = texts.title.size().y;
        painter.galley(at, texts.title, crate::theme::TEXT);
        at.y += next;
        painter.galley(at, texts.who, crate::theme::TEXT);
    }
    response.on_hover_text(blurb(editor, tile))
}

/// How many can play `kind`, and how many of the `held` controllers that are on that means.
fn for_whom(kind: GameKind, held: usize) -> String {
    let most = usize::from(most_players(kind));
    let players = kind.players();
    match held {
        0 => players.to_string(),
        1 => format!("{players}. Your controller plays"),
        n if n <= most => format!("{players}. All {n} of your controllers play"),
        n => format!("{players}. {most} of your {n} controllers at a time"),
    }
}

/// Reads arrow / Enter / Space navigation keys while a game tile has keyboard focus.
fn tile_key_action(
    ui: &egui::Ui,
    cur: usize,
    count: usize,
    across: usize,
) -> (Option<usize>, bool) {
    let last = count.saturating_sub(1);
    let (left, right, up, down, enter, space) = ui.input_mut(|i| {
        (
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft),
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight),
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
            i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
            i.consume_key(egui::Modifiers::NONE, egui::Key::Space),
        )
    });
    let target = if right {
        Some((cur + 1).min(last))
    } else if left {
        Some(cur.saturating_sub(1))
    } else if down {
        Some((cur + across).min(last))
    } else if up {
        Some(cur.saturating_sub(across))
    } else {
        None
    };
    (target.filter(|&t| t != cur), enter || space)
}

fn connect_button(ui: &mut egui::Ui, editor: &mut Editor) {
    let on = editor.project.game.enabled;
    let resp = ui
        .add_enabled(!on, egui::Button::new(CONNECT_OWN_GAME))
        .on_hover_text(
            "Show the picture a game made in Unity or another engine sends over Spout across \
             your surfaces",
        )
        .on_disabled_hover_text(
            "Game Mode (Spout) is already on: switch it off under For game developers",
        );
    if resp.clicked() {
        editor.toggle_game_mode(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_tiles_stand_in_a_narrow_panel_then_one_and_never_a_strip_of_them() {
        assert_eq!(columns(270.0, 8.0), 2);
        assert_eq!(columns(200.0, 8.0), 1);
        assert_eq!(columns(40.0, 8.0), 1);
        assert_eq!(columns(2000.0, 8.0), MOST_IN_A_ROW);
    }

    #[test]
    fn a_chip_says_who_it_is_in_more_than_a_colour() {
        let mut ana = GamePerson {
            seat: 2,
            name: "Ana".into(),
            held: Held::Pad,
            presence: Presence::Playing,
            battery: Some("Low"),
            low: true,
            score: Some(3),
        };
        let playing = "Player 2, Ana, blue square, score 3, battery low";
        assert_eq!(spoken(&ana), playing);
        ana.presence = Presence::Away;
        (ana.score, ana.battery) = (None, None);
        assert_eq!(spoken(&ana), "Player 2, Ana, blue square, away");
        assert!(about(&ana).contains("Out of reach"));
        ana.presence = Presence::On;
        assert!(spoken(&ana).ends_with("switched on"));
    }

    #[test]
    fn it_says_how_many_of_the_controllers_play() {
        assert_eq!(for_whom(GameKind::RoomBreaker, 0), "1 player");
        assert!(for_whom(GameKind::RoomBreaker, 3).contains("1 of your 3"));
        assert!(for_whom(GameKind::LightChase, 3).contains("All 3"));
    }
}
