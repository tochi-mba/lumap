//! Ambient-piece verb parsers (`put`, `remove`, `hide`, `move`, `replace`) for [`super::understand`].

use super::parse::{
    pin_name_matching, place_words_known, split_shows_and_place, split_zone_and_place,
    strict_choice_words_ok, strict_put_words_ok,
};
use super::{make_ask, resolve_ambient_op, ClarifyTarget, PendingAction, TalkContext, Understood};
use crate::companion::ambient::{AmbientListing, AmbientRequest, PieceWhat};
use crate::companion::places::{key_words, words, Unclear};

pub(super) fn parse_swap_command(
    tokens: &[String],
    listing: &AmbientListing,
) -> Option<Understood> {
    let rest = tokens.strip_prefix(&["swap".to_string()])?;
    let sep = rest
        .iter()
        .position(|t| matches!(t.as_str(), "and" | "with" | "for"))?;
    let a = find_piece_id(listing, &rest[..sep].join(" "))?;
    let b = find_piece_id(listing, &rest[sep + 1..].join(" "))?;
    (a != b).then_some(Understood::Do(super::LocalIntent::SwapPieces {
        a_id: a,
        b_id: b,
    }))
}

fn find_piece_id(listing: &AmbientListing, phrase: &str) -> Option<String> {
    let keys = key_words(phrase);
    if keys.is_empty() {
        return None;
    }
    let matches: Vec<&str> = listing
        .pieces
        .iter()
        .filter(|p| {
            let mut pw = words(&p.shows);
            pw.extend(words(&p.id));
            if let Some(s) = listing.surfaces.iter().find(|s| s.id == p.surface) {
                pw.extend(key_words(&s.name));
                for n in &s.nicknames {
                    pw.extend(key_words(n));
                }
            }
            keys.iter().all(|k| pw.contains(k))
        })
        .map(|p| p.id.as_str())
        .collect();
    (matches.len() == 1).then(|| matches[0].to_string())
}

pub(super) fn parse_ambient_verb(
    tokens: &[String],
    listing: &AmbientListing,
    ctx: &TalkContext,
) -> Option<Understood> {
    match tokens.first().map(String::as_str)? {
        "put" | "add" | "show" | "place" | "stick" | "display" => {
            if tokens[0] == "show" && tokens.len() >= 2 {
                let rest = tokens[1..].join(" ");
                if matches!(find_piece_id(listing, &rest), Some(id) if !listing.pieces.iter().any(|p| p.id == id && p.visible))
                {
                    let req = AmbientRequest::Set {
                        piece: None,
                        shows: Some(rest),
                        place: None,
                        visible: Some(true),
                        day_parts: None,
                    };
                    return Some(resolve_ambient_op(listing, &req, None, None));
                }
            }
            parse_put(tokens, listing, ctx)
        }
        "take" | "remove" | "delete" | "clear" | "hide" => {
            parse_remove_or_hide(tokens, listing, ctx)
        }
        "turn" | "switch" => parse_turn_or_switch(tokens, listing, ctx),
        "move" => parse_move(tokens, listing, ctx),
        "replace" | "change" => parse_replace(tokens, listing, ctx),
        _ => None,
    }
}

fn parse_put(tokens: &[String], listing: &AmbientListing, ctx: &TalkContext) -> Option<Understood> {
    let mut rest = &tokens[1..];
    if rest.first().map(String::as_str) == Some("up") {
        rest = &rest[1..];
    }
    let prep_idx = rest.iter().rposition(|t| {
        matches!(
            t.as_str(),
            "on" | "onto" | "to" | "in" | "into" | "at" | "by" | "near" | "beside"
        )
    });
    let (what_tokens, prep, place_tokens) = match prep_idx {
        Some(idx) if idx + 1 < rest.len() => {
            (&rest[..idx], Some(rest[idx].as_str()), &rest[idx + 1..])
        }
        _ => (rest, None, &[][..]),
    };
    let what_tokens = what_tokens
        .strip_suffix(&["up".to_string()])
        .unwrap_or(what_tokens);
    let what_phrase = resolve_what_phrase(what_tokens, ctx)?;
    let what = PieceWhat {
        name: Some(what_phrase.clone()),
        ..PieceWhat::default()
    };
    let near_mode = matches!(prep, Some("by" | "near" | "beside"));
    let (place_str, zone) = if place_tokens.is_empty() {
        let sid = ctx
            .is_fresh()
            .then(|| ctx.last_surface.clone())
            .flatten()
            .or_else(|| (listing.surfaces.len() == 1).then(|| listing.surfaces[0].id.clone()));
        match sid {
            Some(s) => (s, None),
            None => return Some(ask_missing_place_for_put(listing, what, &what_phrase)),
        }
    } else {
        split_zone_and_place(place_tokens, ctx)?
    };
    if !strict_put_words_ok(listing, &what, &place_str) {
        return Some(Understood::NotMine);
    }
    let near_pin = near_mode
        .then(|| pin_name_matching(listing, &place_str))
        .flatten();
    let req = AmbientRequest::Put {
        what,
        place: place_str,
        zone,
    };
    Some(resolve_ambient_op(
        listing,
        &req,
        near_pin,
        Some((ClarifyTarget::Place, req.clone(), near_mode)),
    ))
}

fn ask_missing_place_for_put(
    listing: &AmbientListing,
    what: PieceWhat,
    what_phrase: &str,
) -> Understood {
    if let Err(u) = listing.choice(&what) {
        if u.candidates.is_empty() {
            return Understood::NotMine;
        }
        let req = AmbientRequest::Put {
            what,
            place: String::new(),
            zone: None,
        };
        return make_ask(
            u,
            ClarifyTarget::Choice,
            PendingAction::Ambient {
                req,
                near_pin: false,
            },
        );
    }
    let ids: Vec<String> = listing.surfaces.iter().map(|s| s.id.clone()).collect();
    if ids.is_empty() {
        return Understood::NotMine;
    }
    let req = AmbientRequest::Put {
        what,
        place: String::new(),
        zone: None,
    };
    make_ask(
        Unclear {
            message: format!("Where should I put the {what_phrase}?"),
            candidates: ids,
        },
        ClarifyTarget::Place,
        PendingAction::Ambient {
            req,
            near_pin: false,
        },
    )
}

fn parse_remove_or_hide(
    tokens: &[String],
    listing: &AmbientListing,
    ctx: &TalkContext,
) -> Option<Understood> {
    let verb = tokens[0].as_str();
    let mut rest = tokens[1..].to_vec();
    if verb == "take" {
        if rest.first().map(String::as_str) == Some("down") {
            rest.remove(0);
        } else if rest.last().map(String::as_str) == Some("down") {
            rest.pop();
        } else {
            return None;
        }
    }
    let all = rest
        .iter()
        .any(|t| matches!(t.as_str(), "all" | "everything"));
    let filtered: Vec<String> = rest
        .into_iter()
        .filter(|t| !matches!(t.as_str(), "all" | "everything"))
        .collect();
    if verb == "clear" && !filtered.is_empty() {
        let place = filtered.join(" ");
        if !place_words_known(listing, &place) {
            return Some(Understood::NotMine);
        }
        let req = AmbientRequest::Remove {
            piece: None,
            shows: None,
            place: Some(place),
            all: true,
        };
        return Some(resolve_ambient_op(listing, &req, None, None));
    }
    let (shows, place) = split_shows_and_place(&filtered, listing, ctx, all)?;
    let req = if verb == "hide" {
        AmbientRequest::Set {
            piece: None,
            shows,
            place,
            visible: Some(false),
            day_parts: None,
        }
    } else {
        AmbientRequest::Remove {
            piece: None,
            shows,
            place,
            all,
        }
    };
    Some(resolve_ambient_op(
        listing,
        &req,
        None,
        Some((ClarifyTarget::Piece, req.clone(), false)),
    ))
}

fn parse_turn_or_switch(
    tokens: &[String],
    listing: &AmbientListing,
    ctx: &TalkContext,
) -> Option<Understood> {
    if tokens.iter().any(|t| matches!(t.as_str(), "to" | "with")) {
        return parse_replace(tokens, listing, ctx);
    }
    let (has_on, has_off) = (
        tokens.iter().any(|t| t == "on"),
        tokens.iter().any(|t| t == "off"),
    );
    if has_on == has_off {
        return None;
    }
    let rest: Vec<String> = tokens[1..]
        .iter()
        .filter(|t| !matches!(t.as_str(), "on" | "off"))
        .cloned()
        .collect();
    let (shows, place) = split_shows_and_place(&rest, listing, ctx, false)?;
    let req = AmbientRequest::Set {
        piece: None,
        shows,
        place,
        visible: Some(has_on),
        day_parts: None,
    };
    Some(resolve_ambient_op(
        listing,
        &req,
        None,
        Some((ClarifyTarget::Piece, req.clone(), false)),
    ))
}

fn parse_move(
    tokens: &[String],
    listing: &AmbientListing,
    ctx: &TalkContext,
) -> Option<Understood> {
    let rest = &tokens[1..];
    if let Some((thing, dir_zone)) = parse_same_surface_move(rest, listing, ctx) {
        let current = piece_surface(listing, &thing, ctx)
            .or_else(|| ctx.is_fresh().then(|| ctx.last_surface.clone()).flatten())?;
        let req = AmbientRequest::Move {
            piece: None,
            shows: Some(thing),
            place: Some(current.clone()),
            to: current,
            zone: Some(dir_zone),
        };
        return Some(resolve_ambient_op(listing, &req, None, None));
    }
    let to_idx = rest
        .iter()
        .rposition(|t| matches!(t.as_str(), "to" | "onto" | "into"))?;
    if to_idx == 0 || to_idx + 1 >= rest.len() {
        return None;
    }
    let (shows, place) = split_shows_and_place(&rest[..to_idx], listing, ctx, false)?;
    let (to_place, zone) = split_zone_and_place(&rest[to_idx + 1..], ctx)?;
    if !place_words_known(listing, &to_place) {
        return Some(Understood::NotMine);
    }
    let req = AmbientRequest::Move {
        piece: None,
        shows,
        place,
        to: to_place,
        zone,
    };
    Some(resolve_ambient_op(
        listing,
        &req,
        None,
        Some((ClarifyTarget::TargetPlace, req.clone(), false)),
    ))
}

fn parse_same_surface_move(
    rest: &[String],
    listing: &AmbientListing,
    ctx: &TalkContext,
) -> Option<(String, String)> {
    if rest.len() < 2 {
        return None;
    }
    let has_place = rest
        .iter()
        .any(|t| matches!(t.as_str(), "wall" | "surface" | "shelf"));
    let dir_zone = match rest.last()?.as_str() {
        "up" | "higher" => "top",
        "down" | "lower" => "bottom",
        "left" if !has_place => "left",
        "right" if !has_place => "right",
        "middle" | "center" | "centre" => "middle",
        _ => return None,
    };
    let thing_tokens: Vec<String> = rest[..rest.len() - 1]
        .iter()
        .filter(|t| !matches!(t.as_str(), "to" | "the" | "a" | "an"))
        .cloned()
        .collect();
    Some((
        super::parse::resolve_piece_or_pronoun(&thing_tokens, listing, ctx)?,
        dir_zone.to_string(),
    ))
}

fn parse_replace(
    tokens: &[String],
    listing: &AmbientListing,
    ctx: &TalkContext,
) -> Option<Understood> {
    let rest = &tokens[1..];
    let sep = rest
        .iter()
        .position(|t| matches!(t.as_str(), "with" | "to" | "for"))?;
    if sep == 0 || sep + 1 >= rest.len() {
        return None;
    }
    let (shows, place) = split_shows_and_place(&rest[..sep], listing, ctx, false)?;
    let what = PieceWhat {
        name: Some(resolve_what_phrase(&rest[sep + 1..], ctx)?),
        ..PieceWhat::default()
    };
    if !strict_choice_words_ok(listing, &what) {
        return Some(Understood::NotMine);
    }
    let req = AmbientRequest::Replace {
        piece: None,
        shows,
        place,
        what,
    };
    Some(resolve_ambient_op(
        listing,
        &req,
        None,
        Some((ClarifyTarget::Piece, req.clone(), false)),
    ))
}

fn resolve_what_phrase(tokens: &[String], ctx: &TalkContext) -> Option<String> {
    let clean: Vec<String> = tokens
        .iter()
        .filter(|t| {
            !matches!(
                t.as_str(),
                "the" | "a" | "an" | "my" | "our" | "some" | "new"
            )
        })
        .cloned()
        .collect();
    if clean.is_empty() {
        return None;
    }
    if clean.len() == 1 && matches!(clean[0].as_str(), "it" | "that" | "this") {
        return ctx.is_fresh().then(|| ctx.last_thing.clone()).flatten();
    }
    let joined = clean.join(" ");
    Some(match joined.as_str() {
        "analog clock" | "round clock" => "hands clock".into(),
        "digital clock" => "clock".into(),
        "weather" => "weather local".into(),
        "pomodoro" => "timer pomodoro".into(),
        "calendar" | "agenda" => "day agenda".into(),
        "photos" => "photo frame".into(),
        "lyrics" => "kinetic type".into(),
        "quote" => "quote of day".into(),
        "checklist" | "todo" | "to do" => "todo list".into(),
        "moon" | "sun" => "moon sun".into(),
        "breathing" | "breath" => "breath pacer".into(),
        _ => joined,
    })
}

fn piece_surface(listing: &AmbientListing, shows_or_id: &str, ctx: &TalkContext) -> Option<String> {
    let keys = key_words(shows_or_id);
    let matches_piece = |p: &crate::companion::ambient::ListedPiece| {
        p.id.eq_ignore_ascii_case(shows_or_id) || {
            let mut pw = words(&p.shows);
            pw.extend(words(&p.id));
            !keys.is_empty() && keys.iter().all(|k| pw.contains(k))
        }
    };
    if ctx.is_fresh() {
        if let Some(last_surf) = &ctx.last_surface {
            if let Some(p) = listing
                .pieces
                .iter()
                .rev()
                .find(|p| &p.surface == last_surf && matches_piece(p))
            {
                return Some(p.surface.clone());
            }
        }
    }
    listing
        .pieces
        .iter()
        .find(|p| matches_piece(p))
        .map(|p| p.surface.clone())
}
