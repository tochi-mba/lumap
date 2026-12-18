//! Pure offline natural-language room command parser (`companion-knows-the-rooms-words`).
//!
//! Understands everyday room and companion requests locally with zero network calls, reusing
//! [`super::ambient::AmbientListing::resolve`] and [`super::places::resolve_place`] rather than
//! duplicating lookup logic. Enforces the strict rule: every meaningful word must be accounted
//! for, or [`Understood::NotMine`] is returned so nothing half-understood runs by mistake.

#[path = "understand_ambient.rs"]
mod ambient_parse;
#[path = "understand_parse.rs"]
mod parse;
#[path = "understand_types.rs"]
mod types;

pub use types::*;

use super::ambient::{AmbientListing, AmbientRequest};
use super::places::{words, RoomSurface, Unclear};

/// Builds two short, concrete example phrases tailored to `listing`.
#[must_use]
pub fn room_examples(listing: &AmbientListing) -> [String; 2] {
    let place = listing.surfaces.first().map_or_else(
        || "the shelf".into(),
        |s| {
            s.nicknames
                .first()
                .cloned()
                .unwrap_or_else(|| s.name.clone())
        },
    );
    let ex1 = if listing.surfaces.is_empty() {
        "map a surface in Design first".to_string()
    } else if listing.can_put.iter().any(|c| c.name == "globe") {
        format!("put a globe on {place}")
    } else if let Some(first) = listing.can_put.first() {
        format!("put {} on {place}", first.name)
    } else {
        format!("go to {place}")
    };
    let ex2 = if let Some(piece) = listing.pieces.first() {
        format!("take down the {}", piece.shows)
    } else if listing.can_put.iter().any(|c| c.name == "clock") && !listing.surfaces.is_empty() {
        format!("put a clock on {place}")
    } else {
        "dimmer".to_string()
    };
    [ex1, ex2]
}

/// Friendly offline capability reply with two tailored examples from this room (zero raw errors).
#[must_use]
pub fn what_can_you_do_reply(listing: &AmbientListing) -> String {
    what_can_you_do_reply_varied(listing, 0)
}

/// Varied short capability replies with two tailored examples from this room.
#[must_use]
pub fn what_can_you_do_reply_varied(listing: &AmbientListing, variant: usize) -> String {
    let [a, b] = room_examples(listing);
    match variant % 3 {
        0 => format!(
            "I can put up, move or remove clocks, globes and looks on your room's surfaces, \
             set timers, pin notes, brighten or dim the wall, switch evening wind-down, and quiet down. \
             Try: \"{a}\" or \"{b}\"."
        ),
        1 => format!(
            "Right here offline I handle wall pieces, timers, pinned notes, brightness, and quiet mode. \
             Try: \"{a}\" or \"{b}\"."
        ),
        _ => format!(
            "Ask me to place or move things on your surfaces, start a timer, dim the wall, or hush. \
             Try: \"{a}\" or \"{b}\"."
        ),
    }
}

/// Friendly reply when a request is [`Understood::NotMine`] and no external AI helper is set up.
#[must_use]
pub fn not_mine_reply(listing: &AmbientListing) -> String {
    not_mine_reply_varied(listing, 0)
}

/// Varied short offline fallback replies with two tailored examples from this room (never an error).
#[must_use]
pub fn not_mine_reply_varied(listing: &AmbientListing, variant: usize) -> String {
    let [a, b] = room_examples(listing);
    match variant % 3 {
        0 => format!(
            "I can handle everyday room requests here on this computer, like putting up or moving \
             clocks and looks, timers, notes, brightness and quiet mode. Try: \"{a}\" or \"{b}\"."
        ),
        1 => format!(
            "That one is outside my local room controls, though I can move pieces, set timers, or \
             adjust the wall offline. Try: \"{a}\" or \"{b}\"."
        ),
        _ => format!(
            "I only run everyday room commands here without an outside helper. \
             Try: \"{a}\" or \"{b}\"."
        ),
    }
}

/// Varied short templates for everyday local room confirmations (`companion-knows-the-rooms-words`).
#[must_use]
pub fn local_reply_varied(kind: &str, arg: &str, variant: usize) -> String {
    let v = variant % 3;
    match kind {
        "ambient" => match v {
            0 => format!("Done: {arg}."),
            1 => format!("All set: {arg}."),
            _ => format!("{arg}."),
        },
        "brightness" => match v {
            0 => format!("Brightness at {arg}%."),
            1 => format!("Wall set to {arg}%."),
            _ => format!("Set brightness to {arg}%."),
        },
        "quiet_hour" => [
            "Quiet for an hour.",
            "Hushed for an hour.",
            "Staying quiet for an hour.",
        ][v]
            .into(),
        "quiet_now" => ["Quiet now.", "Keeping quiet.", "Muted for now."][v].into(),
        "wake_up" => ["Awake and listening.", "Back awake.", "Voice back on."][v].into(),
        "move_home" => ["Back home.", "Heading home.", "At home now."][v].into(),
        "come_here" => ["Coming over.", "Right beside you.", "On my way."][v].into(),
        "move_surface" => match v {
            0 => format!("Moved to {arg}."),
            1 => format!("Over on {arg}."),
            _ => format!("Now on {arg}."),
        },
        "undo_one" => [
            "Undid the last change.",
            "Took that back.",
            "Reverted that change.",
        ][v]
            .into(),
        "look_you" => ["Looking at you.", "Right here.", "Listening."][v].into(),
        _ => arg.to_string(),
    }
}

/// Formats fractional 24-hour local time as `"It is H:MM AM/PM."`.
#[must_use]
pub fn format_local_time(hour_f: f64) -> String {
    let mins = ((hour_f.rem_euclid(24.0)) * 60.0).round() as u32 % (24 * 60);
    let (h24, m) = (mins / 60, mins % 60);
    let ap = if h24 < 12 { "AM" } else { "PM" };
    let h12 = match h24 % 12 {
        0 => 12,
        x => x,
    };
    format!("It is {h12}:{m:02} {ap}.")
}

/// Parses `text` against `listing` and `ctx` completely offline.
#[must_use]
pub fn understand(text: &str, listing: &AmbientListing, ctx: &TalkContext) -> Understood {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Understood::NotMine;
    }
    if let Some(literal) = parse::parse_say_literal(trimmed) {
        return Understood::Do(LocalIntent::SayLiteral { text: literal });
    }
    let norm = parse::normalize_text(trimmed);
    let raw_tokens = words(&norm);
    if raw_tokens.is_empty() {
        return Understood::NotMine;
    }
    if let Some(ans) = parse::parse_pin_or_timer(trimmed, &raw_tokens, listing, ctx) {
        return ans;
    }
    let corrected = parse::correct_typos(&raw_tokens, listing);
    let tokens = parse::strip_polite_framing(&corrected);
    if tokens.is_empty() {
        return Understood::NotMine;
    }
    if ctx.is_fresh() {
        if let Some(ans) = resolve_follow_up(&tokens, listing, ctx) {
            return ans;
        }
    }
    parse_meta_or_undo(&tokens, listing, ctx)
        .or_else(|| parse_room_state_command(&tokens, listing))
        .or_else(|| parse::parse_companion_command(&tokens, listing, ctx))
        .or_else(|| ambient_parse::parse_swap_command(&tokens, listing))
        .or_else(|| ambient_parse::parse_ambient_verb(&tokens, listing, ctx))
        .unwrap_or(Understood::NotMine)
}

fn parse_meta_or_undo(
    tokens: &[String],
    listing: &AmbientListing,
    ctx: &TalkContext,
) -> Option<Understood> {
    let joined = tokens.join(" ");
    match joined.as_str() {
        "what time is it" | "whats the time" | "what time" | "tell me the time" | "time" => {
            Some(Understood::Do(LocalIntent::WhatTimeIsIt))
        }
        "what can you do"
        | "what do you do"
        | "what can you help with"
        | "help"
        | "help me"
        | "commands" => Some(Understood::Do(LocalIntent::WhatCanYouDo)),
        "stop" | "stop talking" | "cancel" | "abort" | "never mind" | "nevermind" => {
            Some(Understood::Do(LocalIntent::Stop))
        }
        "undo all" | "undo all that" | "undo everything" | "undo all of that" => {
            Some(Understood::Do(LocalIntent::Undo { all: true }))
        }
        "undo" | "undo that" | "undo last" => {
            Some(Understood::Do(LocalIntent::Undo { all: false }))
        }
        "put it back" | "put that back" => {
            if ctx.is_fresh() {
                if let Some(LastTurnKind::Moved {
                    piece_id,
                    from_surface,
                    ..
                }) = &ctx.last_turn
                {
                    let req = AmbientRequest::Move {
                        piece: Some(piece_id.clone()),
                        shows: None,
                        place: None,
                        to: from_surface.clone(),
                        zone: None,
                    };
                    if let Ok(op) = listing.resolve(&req) {
                        return Some(Understood::Do(LocalIntent::Ambient { op, near_pin: None }));
                    }
                }
            }
            Some(Understood::Do(LocalIntent::Undo { all: false }))
        }
        _ => None,
    }
}

fn parse_room_state_command(tokens: &[String], listing: &AmbientListing) -> Option<Understood> {
    let joined = tokens.join(" ");
    if let Some(b) = parse_brightness(tokens, &joined) {
        return Some(Understood::Do(LocalIntent::Brightness(b)));
    }
    if let Some(q) = parse_quiet_or_wake(tokens, &joined) {
        return Some(Understood::Do(q));
    }
    if let Some(f) = parse_focus_or_evening(tokens, &joined) {
        return Some(Understood::Do(f));
    }
    if matches!(
        joined.as_str(),
        "hide the room"
            | "hide room"
            | "hide ambient"
            | "hide the ambient"
            | "hide the ambient scene"
            | "hide everything"
            | "turn off the room"
            | "turn the room off"
            | "ambient off"
            | "lights out"
            | "clear the wall"
    ) || (joined == "hide" && listing.on_wall)
    {
        return Some(resolve_ambient_op(
            listing,
            &AmbientRequest::Hide,
            None,
            None,
        ));
    }
    if matches!(
        joined.as_str(),
        "show the room"
            | "show room"
            | "show ambient"
            | "show the ambient"
            | "show the ambient scene"
            | "turn on the room"
            | "turn the room on"
            | "ambient on"
            | "wake the wall"
    ) {
        return Some(resolve_ambient_op(
            listing,
            &AmbientRequest::Show,
            None,
            None,
        ));
    }
    None
}

fn parse_brightness(tokens: &[String], joined: &str) -> Option<BrightnessChange> {
    if matches!(
        joined,
        "brighter"
            | "make it brighter"
            | "turn it up"
            | "brightness up"
            | "brighten"
            | "brighten up"
            | "turn up the brightness"
            | "a bit brighter"
            | "brighten the room"
    ) {
        return Some(BrightnessChange::Brighter);
    }
    if matches!(
        joined,
        "dimmer"
            | "dim"
            | "dim the room"
            | "dim the wall"
            | "make it dimmer"
            | "turn it down"
            | "brightness down"
            | "a bit dimmer"
            | "darker"
            | "make it darker"
            | "turn down the brightness"
    ) {
        return Some(BrightnessChange::Dimmer);
    }
    let has_bright = tokens
        .iter()
        .any(|t| matches!(t.as_str(), "brightness" | "dim" | "bright" | "level"));
    let num = tokens.iter().find_map(|t| t.parse::<f64>().ok())?;
    let valid = has_bright
        && tokens.iter().all(|t| {
            t.parse::<f64>().is_ok()
                || matches!(
                    t.as_str(),
                    "set"
                        | "the"
                        | "ambient"
                        | "room"
                        | "wall"
                        | "brightness"
                        | "level"
                        | "dim"
                        | "bright"
                        | "to"
                        | "at"
                        | "percent"
                        | "pct"
                )
        });
    (valid && (0.0..=100.0).contains(&num)).then(|| {
        BrightnessChange::Set((if num > 1.0 { num / 100.0 } else { num }).clamp(0.05, 1.0))
    })
}

fn parse_quiet_or_wake(tokens: &[String], joined: &str) -> Option<LocalIntent> {
    if matches!(
        joined,
        "quiet"
            | "shh"
            | "shhh"
            | "hush"
            | "be quiet"
            | "silence"
            | "mute"
            | "mute the room"
            | "quiet mode"
            | "mute sound"
            | "mute ambient"
            | "turn off sound"
            | "turn sound off"
    ) {
        return Some(LocalIntent::Quiet { minutes: None });
    }
    if matches!(
        joined,
        "quiet for an hour" | "quiet for 1 hour" | "quiet an hour" | "shh for an hour"
    ) {
        return Some(LocalIntent::Quiet { minutes: Some(60) });
    }
    if tokens.first().map(String::as_str) == Some("quiet")
        && tokens.get(1).map(String::as_str) == Some("for")
    {
        if let Some((secs, rest)) = parse::extract_duration(&tokens[2..]) {
            if rest.is_empty() && secs >= 60 {
                return Some(LocalIntent::Quiet {
                    minutes: Some((secs / 60) as u32),
                });
            }
        }
    }
    matches!(
        joined,
        "wake up" | "unmute" | "sound on" | "turn sound on" | "turn on sound" | "unmute sound"
    )
    .then_some(LocalIntent::WakeUp)
}

fn parse_focus_or_evening(tokens: &[String], joined: &str) -> Option<LocalIntent> {
    let off = tokens.iter().any(|t| {
        matches!(
            t.as_str(),
            "off" | "stop" | "end" | "exit" | "disable" | "leave"
        )
    });
    let is_focus = tokens
        .iter()
        .any(|t| matches!(t.as_str(), "focus" | "dnd" | "disturb"))
        && parse::has_only_pub(
            tokens,
            &[
                "focus", "mode", "dnd", "do", "not", "disturb", "turn", "on", "off", "start",
                "stop", "end", "exit", "enable", "disable", "leave", "the", "dont",
            ],
        );
    if is_focus {
        return Some(LocalIntent::Focus { enabled: !off });
    }
    let is_evening = tokens
        .iter()
        .any(|t| matches!(t.as_str(), "evening" | "wind" | "bedtime"))
        || joined == "night mode";
    (is_evening
        && parse::has_only_pub(
            tokens,
            &[
                "evening", "wind", "down", "night", "bedtime", "mode", "turn", "on", "off",
                "start", "stop", "end", "enable", "disable", "the",
            ],
        ))
    .then_some(LocalIntent::Evening { enabled: !off })
}

pub(super) fn resolve_ambient_op(
    listing: &AmbientListing,
    req: &AmbientRequest,
    near_pin: Option<String>,
    pending: Option<(ClarifyTarget, AmbientRequest, bool)>,
) -> Understood {
    match listing.resolve(req) {
        Ok(op) => Understood::Do(LocalIntent::Ambient { op, near_pin }),
        Err(u) if u.candidates.is_empty() && !listing.may_change => {
            Understood::Ask(UnclearQuestion {
                message: u.message,
                candidates: Vec::new(),
                question: None,
            })
        }
        Err(u) if u.candidates.is_empty() => Understood::NotMine,
        Err(u) => match pending {
            Some((t, r, np)) => make_ask(
                u,
                t,
                PendingAction::Ambient {
                    req: r,
                    near_pin: np,
                },
            ),
            None => Understood::Ask(UnclearQuestion {
                message: u.message,
                candidates: u.candidates,
                question: None,
            }),
        },
    }
}

pub(super) fn make_ask(u: Unclear, target: ClarifyTarget, pending: PendingAction) -> Understood {
    Understood::Ask(UnclearQuestion {
        message: u.message.clone(),
        candidates: u.candidates.clone(),
        question: Some(OpenQuestion {
            message: u.message,
            candidates: u.candidates,
            target,
            pending,
        }),
    })
}

fn resolve_follow_up(
    tokens: &[String],
    listing: &AmbientListing,
    ctx: &TalkContext,
) -> Option<Understood> {
    let joined = tokens.join(" ");
    if let Some(q) = &ctx.open_question {
        if matches!(
            joined.as_str(),
            "yes" | "yeah" | "yep" | "ok" | "okay" | "sure"
        ) && q.candidates.len() == 1
        {
            return Some(apply_candidate(q, q.candidates[0].clone(), listing));
        }
        if let Some(picked) = pick_candidate(tokens, &q.candidates, listing, ctx) {
            return Some(apply_candidate(q, picked, listing));
        }
        if matches!(
            joined.as_str(),
            "no" | "cancel" | "never mind" | "nevermind"
        ) {
            return Some(Understood::Do(LocalIntent::Stop));
        }
    }
    if matches!(
        joined.as_str(),
        "other"
            | "the other"
            | "other one"
            | "the other one"
            | "no the other"
            | "no the other one"
            | "try the other one"
    ) {
        return switch_to_other_surface(listing, ctx);
    }
    None
}

fn switch_to_other_surface(listing: &AmbientListing, ctx: &TalkContext) -> Option<Understood> {
    let (piece_id, current, candidates) = match ctx.last_turn.as_ref()? {
        LastTurnKind::Put {
            piece_id,
            surface,
            candidates,
        } => (piece_id.as_str(), surface.as_str(), candidates.as_slice()),
        LastTurnKind::Moved {
            piece_id,
            to_surface,
            candidates,
            ..
        } => (
            piece_id.as_str(),
            to_surface.as_str(),
            candidates.as_slice(),
        ),
        LastTurnKind::CompanionMoved {
            to_surface: Some(s),
            candidates,
        } => {
            let other = other_surface_from(s, candidates, listing)?;
            return Some(Understood::Do(LocalIntent::CompanionMove(
                CompanionMoveTarget::Surface(other),
            )));
        }
        _ => return None,
    };
    let other = other_surface_from(current, candidates, listing)?;
    let piece = listing
        .pieces
        .iter()
        .rfind(|p| p.surface == current && (p.id == piece_id || p.shows == piece_id))
        .map(|p| p.id.clone());
    let req = AmbientRequest::Move {
        piece: piece.clone(),
        shows: piece.is_none().then(|| piece_id.to_string()),
        place: Some(current.to_string()),
        to: other,
        zone: None,
    };
    Some(resolve_ambient_op(listing, &req, None, None))
}

fn other_surface_from(
    current: &str,
    candidates: &[String],
    listing: &AmbientListing,
) -> Option<String> {
    candidates
        .iter()
        .find(|c| c.as_str() != current)
        .cloned()
        .or_else(|| {
            (listing.surfaces.len() == 2)
                .then(|| {
                    listing
                        .surfaces
                        .iter()
                        .find(|s| s.id != current)
                        .map(|s| s.id.clone())
                })
                .flatten()
        })
}

fn pick_candidate(
    tokens: &[String],
    candidates: &[String],
    listing: &AmbientListing,
    ctx: &TalkContext,
) -> Option<String> {
    if candidates.is_empty() {
        return None;
    }
    let clean: Vec<String> = tokens
        .iter()
        .filter(|t| !matches!(t.as_str(), "the" | "one" | "no" | "yes" | "please"))
        .cloned()
        .collect();
    if clean.is_empty() {
        return None;
    }
    let joined = clean.join(" ");
    if matches!(joined.as_str(), "other" | "other one") && candidates.len() >= 2 {
        return ctx
            .last_surface
            .as_ref()
            .and_then(|prev| candidates.iter().find(|c| *c != prev).cloned())
            .or_else(|| Some(candidates[1].clone()));
    }
    let ord = match joined.as_str() {
        "first" | "1" => Some(0),
        "second" | "2" => Some(1),
        "third" | "3" => Some(2),
        "fourth" | "4" => Some(3),
        "last" => Some(candidates.len() - 1),
        _ => None,
    };
    if let Some(idx) = ord {
        return candidates.get(idx).cloned();
    }
    if matches!(joined.as_str(), "left" | "right" | "top" | "bottom") {
        let matched: Vec<&RoomSurface> = candidates
            .iter()
            .filter_map(|id| listing.surfaces.iter().find(|s| &s.id == id))
            .collect();
        if matched.len() >= 2 {
            let best = match joined.as_str() {
                "left" => matched.iter().min_by(|a, b| a.across.total_cmp(&b.across)),
                "right" => matched.iter().max_by(|a, b| a.across.total_cmp(&b.across)),
                "top" => matched
                    .iter()
                    .min_by(|a, b| a.center[1].total_cmp(&b.center[1])),
                _ => matched
                    .iter()
                    .max_by(|a, b| a.center[1].total_cmp(&b.center[1])),
            };
            if let Some(s) = best {
                return Some(s.id.clone());
            }
        }
    }
    let hits: Vec<&String> = candidates
        .iter()
        .filter(|c| {
            let mut w = words(c);
            if let Some(s) = listing.surfaces.iter().find(|s| &s.id == *c) {
                w.extend(words(&s.name));
                for n in &s.nicknames {
                    w.extend(words(n));
                }
            }
            if let Some(p) = listing.pieces.iter().find(|p| &p.id == *c) {
                w.extend(words(&p.shows));
                w.extend(words(&p.surface));
            }
            clean.iter().all(|k| w.contains(k))
        })
        .collect();
    (hits.len() == 1).then(|| hits[0].clone())
}

fn apply_candidate(q: &OpenQuestion, picked: String, listing: &AmbientListing) -> Understood {
    match &q.pending {
        PendingAction::Ambient { req, near_pin } => {
            let mut next = req.clone();
            match (&mut next, q.target) {
                (AmbientRequest::Put { what, place, .. }, ClarifyTarget::Choice) => {
                    what.name = Some(picked);
                    if place.is_empty() {
                        *place = listing
                            .surfaces
                            .first()
                            .map(|s| s.id.clone())
                            .unwrap_or_default();
                    }
                }
                (AmbientRequest::Put { place, .. }, ClarifyTarget::Place) => *place = picked,
                (AmbientRequest::Move { to, .. }, ClarifyTarget::TargetPlace) => *to = picked,
                (
                    AmbientRequest::Move { piece, .. }
                    | AmbientRequest::Remove { piece, .. }
                    | AmbientRequest::Replace { piece, .. }
                    | AmbientRequest::Set { piece, .. },
                    ClarifyTarget::Piece,
                ) => {
                    *piece = Some(picked);
                }
                (AmbientRequest::Remove { place, .. }, ClarifyTarget::Place) => {
                    *place = Some(picked);
                }
                _ => {}
            }
            let pin = match &next {
                AmbientRequest::Put { place, .. } if *near_pin => {
                    parse::pin_name_matching(listing, place)
                }
                _ => None,
            };
            resolve_ambient_op(listing, &next, pin, None)
        }
        PendingAction::AddPin {
            text,
            timer_minutes,
        } => Understood::Do(LocalIntent::AddMemoryPin {
            surface: picked,
            text: text.clone(),
            near_pin: None,
            timer_minutes: *timer_minutes,
        }),
        PendingAction::GoToSurface => Understood::Do(LocalIntent::CompanionMove(
            CompanionMoveTarget::Surface(picked),
        )),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "understand_tests.rs"]
mod tests;
