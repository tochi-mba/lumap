//! Token normalization, typo tolerance, pin/timer, and companion-action parsers for [`super::understand`].

use super::{
    make_ask, ClarifyTarget, CompanionMoveTarget, LocalIntent, PendingAction, TalkContext,
    Understood,
};
use crate::companion::ambient::{zone_named, AmbientListing, PieceWhat};
use crate::companion::places::{key_words, resolve_place, words, RoomSurface, Unclear};

const NO_TYPO_WORDS: &str = "about after again already always another anything around because \
    before below between black bright cannot dinner doing email except forget google great green \
    hello house internet kitchen later leave light lights maybe morning movie music never nobody \
    nothing outside paint phone rather really shall should sleep sound start still story thanks \
    these thing think those today tomorrow unless until watch water where which while white \
    window without world write";

const SYNTAX_WORDS: &str = "the a an my our your this that it one all some on onto to in into at \
    of by near beside next from with for and or up down over under left right top bottom middle \
    center centre front whole full upper lower put show add place stick display take remove delete \
    clear hide move swap replace change switch turn set make brighter dimmer dim quiet shh shhh \
    hush silence mute unmute wake focus dnd disturb evening wind night bedtime come here go home \
    pin unpin stay follow look face point avoid keep away cover dont undo back stop cancel timer \
    minute minutes min mins second seconds sec secs hour hours hr hrs what time is can you do \
    help please could would will just now me room wall surface surfaces other yes yeah yep no ok \
    okay sure first second third fourth fifth last there everything remember note notes brightness \
    level ambient scene mode pomodoro off more less whats tell";

const PLACE_WORDS: &str =
    "surface wall ceiling floor number no num left leftmost right rightmost top upper \
    above high higher bottom lower below low middle center centre central front ahead main big \
    bigger biggest large larger largest straight small smaller smallest little tiny first second \
    third fourth fifth sixth seventh eighth ninth tenth";

fn word_in_list(list: &str, w: &str) -> bool {
    list.split_ascii_whitespace().any(|item| item == w)
}

pub(super) fn parse_say_literal(trimmed: &str) -> Option<String> {
    let lower = trimmed.to_ascii_lowercase();
    let tail = lower.strip_prefix("say:")?;
    let msg = trimmed[trimmed.len() - tail.len()..].trim();
    (!msg.is_empty()).then(|| msg.to_string())
}

pub(super) fn normalize_text(input: &str) -> String {
    let mut s = input.to_ascii_lowercase();
    for (from, to) in [
        ("don't", "dont"),
        ("do not", "dont"),
        ("can't", "cant"),
        ("won't", "wont"),
        ("what's", "whats"),
        ("it's", "its"),
        ("i'm", "im"),
        ("there's", "theres"),
        ("wind-down", "wind down"),
        ("wake-up", "wake up"),
        ("do-not-disturb", "do not disturb"),
    ] {
        s = s.replace(from, to);
    }
    s
}

fn listing_vocab(listing: &AmbientListing) -> Vec<String> {
    let mut out = Vec::new();
    for s in &listing.surfaces {
        out.extend(words(&s.name));
        for x in s
            .nicknames
            .iter()
            .chain(&s.features)
            .chain(s.pins.iter().map(|p| &p.name))
        {
            out.extend(words(x));
        }
    }
    for p in &listing.pieces {
        out.extend(words(&p.shows));
        out.extend(words(&p.id));
    }
    for c in &listing.can_put {
        out.extend(words(&c.name));
        out.extend(words(&c.label));
    }
    out.sort();
    out.dedup();
    out
}

pub(super) fn correct_typos(tokens: &[String], listing: &AmbientListing) -> Vec<String> {
    let vocab = listing_vocab(listing);
    tokens
        .iter()
        .map(|tok| {
            if tok.len() < 5
                || vocab.iter().any(|v| v == tok)
                || word_in_list(SYNTAX_WORDS, tok)
                || word_in_list(NO_TYPO_WORDS, tok)
            {
                return tok.clone();
            }
            let lev1: Vec<&String> = vocab.iter().filter(|v| is_lev1(tok, v)).collect();
            if lev1.len() == 1 {
                return lev1[0].clone();
            }
            if lev1.is_empty() {
                let dam1: Vec<&String> = vocab.iter().filter(|v| is_transpose1(tok, v)).collect();
                if dam1.len() == 1 {
                    return dam1[0].clone();
                }
            }
            tok.clone()
        })
        .collect()
}

fn is_lev1(a: &str, b: &str) -> bool {
    let (ab, bb) = (a.as_bytes(), b.as_bytes());
    if ab.len().abs_diff(bb.len()) > 1 || a == b {
        return false;
    }
    if ab.len() == bb.len() {
        return ab.iter().zip(bb).filter(|(x, y)| x != y).count() == 1;
    }
    let (short, long) = if ab.len() < bb.len() {
        (ab, bb)
    } else {
        (bb, ab)
    };
    let (mut i, mut j, mut diff) = (0, 0, false);
    while i < short.len() && j < long.len() {
        if short[i] == long[j] {
            i += 1;
        } else if diff {
            return false;
        } else {
            diff = true;
        }
        j += 1;
    }
    true
}

fn is_transpose1(a: &str, b: &str) -> bool {
    let (ab, bb) = (a.as_bytes(), b.as_bytes());
    if ab.len() != bb.len() || ab.len() < 2 {
        return false;
    }
    let d: Vec<usize> = (0..ab.len()).filter(|&i| ab[i] != bb[i]).collect();
    d.len() == 2 && d[1] == d[0] + 1 && ab[d[0]] == bb[d[1]] && ab[d[1]] == bb[d[0]]
}

pub(super) fn strip_polite_framing(tokens: &[String]) -> Vec<String> {
    let mut s = tokens;
    loop {
        if s.first()
            .is_some_and(|w| matches!(w.as_str(), "please" | "just" | "okay" | "ok"))
        {
            s = &s[1..];
        } else if s.len() >= 3
            && matches!(s[0].as_str(), "can" | "could" | "would" | "will")
            && s[1] == "you"
        {
            s = &s[2..];
        } else {
            break;
        }
    }
    while s.len() > 1
        && s.last()
            .is_some_and(|w| matches!(w.as_str(), "please" | "now"))
    {
        s = &s[..s.len() - 1];
    }
    s.to_vec()
}

pub(super) fn has_only_pub(tokens: &[String], allowed: &[&str]) -> bool {
    tokens.iter().all(|t| allowed.contains(&t.as_str()))
}

pub(super) fn parse_companion_command(
    tokens: &[String],
    listing: &AmbientListing,
    ctx: &TalkContext,
) -> Option<Understood> {
    let joined = tokens.join(" ");
    match joined.as_str() {
        "unpin" | "follow me" | "resume following" => {
            return Some(Understood::Do(LocalIntent::PinHere {
                pinned: false,
                surface: None,
            }));
        }
        "come here" | "come to me" => {
            return Some(Understood::Do(LocalIntent::CompanionMove(
                CompanionMoveTarget::BesideUser,
            )));
        }
        "go home" | "return home" | "back home" => {
            return Some(Understood::Do(LocalIntent::CompanionMove(
                CompanionMoveTarget::Home,
            )));
        }
        "pin here" | "stay here" | "stay on this wall" => {
            let surface = ctx.is_fresh().then(|| ctx.last_surface.clone()).flatten();
            return Some(Understood::Do(LocalIntent::PinHere {
                pinned: true,
                surface,
            }));
        }
        "look at me" | "look here" | "face me" => {
            return Some(Understood::Do(LocalIntent::LookAtMe { target: None }));
        }
        _ => {}
    }
    for prefix in ["point at ", "point to ", "look at "] {
        if let Some(target) = joined.strip_prefix(prefix).map(str::trim) {
            if target.is_empty() || target == "me" {
                return Some(Understood::Do(LocalIntent::LookAtMe { target: None }));
            }
            return (resolve_place_strict(listing, target).is_ok()
                || pin_name_matching(listing, target).is_some())
            .then(|| {
                Understood::Do(LocalIntent::LookAtMe {
                    target: Some(target.into()),
                })
            });
        }
    }
    for prefix in [
        "dont cover ",
        "keep away from ",
        "stay away from ",
        "stay clear of ",
        "keep clear of ",
        "keep off ",
        "avoid ",
    ] {
        if let Some(phrase) = joined.strip_prefix(prefix).map(str::trim) {
            return (!phrase.is_empty() && pin_name_matching(listing, phrase).is_some()).then(
                || {
                    Understood::Do(LocalIntent::AvoidPin {
                        pin_phrase: phrase.into(),
                    })
                },
            );
        }
    }
    for prefix in ["go to ", "come to ", "move to "] {
        if let Some(rest) = joined.strip_prefix(prefix) {
            return Some(match resolve_place_strict(listing, rest.trim()) {
                Ok((sid, _)) => Understood::Do(LocalIntent::CompanionMove(
                    CompanionMoveTarget::Surface(sid),
                )),
                Err(u) => make_ask(u, ClarifyTarget::Place, PendingAction::GoToSurface),
            });
        }
    }
    None
}

pub(super) fn parse_pin_or_timer(
    trimmed: &str,
    tokens: &[String],
    listing: &AmbientListing,
    ctx: &TalkContext,
) -> Option<Understood> {
    let first = tokens.first().map(String::as_str)?;
    if matches!(first, "timer" | "pomodoro")
        || (tokens.contains(&"timer".to_string())
            && !tokens
                .iter()
                .any(|t| matches!(t.as_str(), "put" | "add" | "show" | "remove" | "take")))
    {
        if first == "pomodoro" && tokens.len() == 1 {
            return Some(Understood::Do(LocalIntent::StartTimer {
                duration_secs: 25 * 60,
                label: "Pomodoro".into(),
                surface: ctx.is_fresh().then(|| ctx.last_surface.clone()).flatten(),
            }));
        }
        return parse_timer_phrase(tokens, listing, ctx);
    }
    if let Some(rest) = strip_any_prefix(
        trimmed,
        &[
            "unpin ",
            "dismiss pin ",
            "remove pin ",
            "remove note ",
            "delete note ",
        ],
    ) {
        let q = rest.trim();
        if !q.is_empty() && q != "here" {
            return Some(Understood::Do(LocalIntent::RemoveMemoryPin {
                query: q.into(),
            }));
        }
    }
    if let Some(rest) = strip_any_prefix(trimmed, &["pin ", "remember "]) {
        let rest_norm = rest.trim();
        if !rest_norm.eq_ignore_ascii_case("here") {
            return parse_memory_pin(rest_norm, listing, ctx);
        }
    }
    None
}

fn strip_any_prefix<'a>(s: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    let lower = s.to_ascii_lowercase();
    prefixes
        .iter()
        .find_map(|p| lower.starts_with(p).then(|| &s[p.len()..]))
}

pub(super) fn extract_duration(tokens: &[String]) -> Option<(u64, Vec<String>)> {
    for i in 0..tokens.len() {
        if let Ok(n) = tokens[i].parse::<f64>() {
            if !n.is_finite() || n <= 0.0 || n > 86_400.0 {
                return None;
            }
            let (mult, used) = match tokens.get(i + 1).map(String::as_str) {
                Some("s" | "sec" | "secs" | "second" | "seconds") => (1.0, 2),
                Some("m" | "min" | "mins" | "minute" | "minutes") => (60.0, 2),
                Some("h" | "hr" | "hrs" | "hour" | "hours") => (3600.0, 2),
                _ => (60.0, 1),
            };
            let mut rest = tokens[..i].to_vec();
            rest.extend_from_slice(&tokens[i + used..]);
            return Some(((n * mult).round() as u64, rest));
        }
    }
    None
}

fn parse_timer_phrase(
    tokens: &[String],
    listing: &AmbientListing,
    ctx: &TalkContext,
) -> Option<Understood> {
    let cleaned: Vec<String> = tokens
        .iter()
        .filter(|t| {
            !matches!(
                t.as_str(),
                "set" | "start" | "a" | "an" | "the" | "timer" | "for"
            )
        })
        .cloned()
        .collect();
    let (secs, rest) = extract_duration(&cleaned)?;
    if secs == 0 {
        return Some(Understood::NotMine);
    }
    let (note_tokens, place_opt) = split_trailing_place(&rest, listing);
    if note_tokens.iter().any(|t| {
        matches!(
            t.as_str(),
            "if" | "unless"
                | "until"
                | "when"
                | "while"
                | "maybe"
                | "later"
                | "tomorrow"
                | "before"
                | "after"
                | "because"
        )
    }) {
        return Some(Understood::NotMine);
    }
    let surface = match place_opt {
        Some(p) => Some(resolve_place_strict(listing, &p).ok()?.0),
        None => ctx.is_fresh().then(|| ctx.last_surface.clone()).flatten(),
    };
    let label = if note_tokens.is_empty() {
        if secs % 3600 == 0 {
            format!("{} hr timer", secs / 3600)
        } else if secs % 60 == 0 {
            format!("{} min timer", secs / 60)
        } else {
            format!("{secs} s timer")
        }
    } else {
        note_tokens.join(" ")
    };
    Some(Understood::Do(LocalIntent::StartTimer {
        duration_secs: secs,
        label,
        surface,
    }))
}

fn split_trailing_place(
    tokens: &[String],
    listing: &AmbientListing,
) -> (Vec<String>, Option<String>) {
    for i in (0..tokens.len()).rev() {
        if matches!(tokens[i].as_str(), "on" | "at" | "by" | "near") && i + 1 < tokens.len() {
            let candidate = tokens[i + 1..].join(" ");
            if resolve_place_strict(listing, &candidate).is_ok() {
                return (tokens[..i].to_vec(), Some(candidate));
            }
        }
    }
    (tokens.to_vec(), None)
}

fn parse_memory_pin(rest: &str, listing: &AmbientListing, ctx: &TalkContext) -> Option<Understood> {
    let lower = rest.to_ascii_lowercase();
    let split = [" on ", " at ", " by ", " near "]
        .iter()
        .filter_map(|sep| lower.rfind(sep).map(|idx| (idx, sep.len())))
        .max_by_key(|(idx, _)| *idx);
    let (note, place_opt) = match split {
        Some((idx, len)) => (rest[..idx].trim(), Some(rest[idx + len..].trim())),
        None => (rest.trim(), None),
    };
    if note.is_empty() {
        return None;
    }
    if let Some(place) = place_opt {
        return Some(match resolve_place_strict(listing, place) {
            Ok((sid, pin)) => Understood::Do(LocalIntent::AddMemoryPin {
                surface: sid,
                text: note.into(),
                near_pin: pin,
                timer_minutes: None,
            }),
            Err(u) if place_words_known(listing, place) => make_ask(
                u,
                ClarifyTarget::Place,
                PendingAction::AddPin {
                    text: note.into(),
                    timer_minutes: None,
                },
            ),
            Err(_) => Understood::NotMine,
        });
    }
    if let Some(sid) = ctx
        .is_fresh()
        .then(|| ctx.last_surface.clone())
        .flatten()
        .or_else(|| (listing.surfaces.len() == 1).then(|| listing.surfaces[0].id.clone()))
    {
        return Some(Understood::Do(LocalIntent::AddMemoryPin {
            surface: sid,
            text: note.into(),
            near_pin: None,
            timer_minutes: None,
        }));
    }
    let ids: Vec<String> = listing.surfaces.iter().map(|s| s.id.clone()).collect();
    Some(if ids.is_empty() {
        Understood::NotMine
    } else {
        make_ask(
            Unclear {
                message: format!("Where should I pin \"{note}\"?"),
                candidates: ids,
            },
            ClarifyTarget::Place,
            PendingAction::AddPin {
                text: note.into(),
                timer_minutes: None,
            },
        )
    })
}

pub(super) fn resolve_piece_or_pronoun(
    tokens: &[String],
    listing: &AmbientListing,
    ctx: &TalkContext,
) -> Option<String> {
    let clean: Vec<String> = tokens
        .iter()
        .filter(|t| !matches!(t.as_str(), "the" | "a" | "an" | "my" | "our"))
        .cloned()
        .collect();
    if clean.is_empty() {
        return None;
    }
    if clean.len() == 1 && matches!(clean[0].as_str(), "it" | "that" | "this") {
        return ctx.is_fresh().then(|| ctx.last_thing.clone()).flatten();
    }
    let keys = key_words(&clean.join(" "));
    let any_piece = !keys.is_empty()
        && listing.pieces.iter().any(|p| {
            let mut pw = words(&p.shows);
            pw.extend(words(&p.id));
            keys.iter().all(|k| {
                pw.contains(k)
                    || k.strip_suffix('s')
                        .is_some_and(|s| s.len() >= 3 && pw.iter().any(|w| w == s))
            })
        });
    if !any_piece {
        return None;
    }
    let singular: Vec<String> = keys
        .iter()
        .map(|k| {
            if listing
                .pieces
                .iter()
                .any(|p| words(&p.shows).contains(k) || words(&p.id).contains(k))
            {
                k.clone()
            } else {
                k.strip_suffix('s')
                    .filter(|s| s.len() >= 3)
                    .unwrap_or(k)
                    .to_string()
            }
        })
        .collect();
    Some(singular.join(" "))
}

pub(super) fn split_shows_and_place(
    tokens: &[String],
    listing: &AmbientListing,
    ctx: &TalkContext,
    allow_place_only: bool,
) -> Option<(Option<String>, Option<String>)> {
    if tokens.is_empty() {
        return allow_place_only
            .then(|| ctx.is_fresh().then(|| ctx.last_surface.clone()).flatten())
            .flatten()
            .map(|s| (None, Some(s)));
    }
    if let Some(idx) = tokens
        .iter()
        .rposition(|t| matches!(t.as_str(), "on" | "from" | "at" | "in"))
    {
        let (left, right) = (&tokens[..idx], &tokens[idx + 1..]);
        let place = right.join(" ");
        if right.is_empty() || !place_words_known(listing, &place) {
            return None;
        }
        if left.is_empty() {
            return Some((None, Some(place)));
        }
        return Some((
            Some(resolve_piece_or_pronoun(left, listing, ctx)?),
            Some(place),
        ));
    }
    let joined = tokens.join(" ");
    if allow_place_only && resolve_place_strict(listing, &joined).is_ok() {
        return Some((None, Some(joined)));
    }
    let thing = resolve_piece_or_pronoun(tokens, listing, ctx)?;
    let is_pronoun = tokens.len() == 1 && matches!(tokens[0].as_str(), "it" | "that" | "this");
    let place = (is_pronoun && ctx.is_fresh())
        .then(|| {
            ctx.last_surface.as_ref().filter(|sid| {
                listing.pieces.iter().any(|p| {
                    p.surface == **sid
                        && (p.id.eq_ignore_ascii_case(&thing)
                            || p.shows.to_ascii_lowercase().contains(&thing))
                })
            })
        })
        .flatten()
        .cloned();
    Some((Some(thing), place))
}

pub(super) fn split_zone_and_place(
    tokens: &[String],
    ctx: &TalkContext,
) -> Option<(String, Option<String>)> {
    let clean: Vec<String> = tokens
        .iter()
        .filter(|t| !matches!(t.as_str(), "the" | "a" | "an" | "side"))
        .cloned()
        .collect();
    if clean.is_empty() {
        return None;
    }
    if clean.len() == 1 && clean[0] == "there" {
        return ctx
            .is_fresh()
            .then(|| ctx.last_surface.clone())
            .flatten()
            .map(|s| (s, None));
    }
    if let Some(of_idx) = clean.iter().position(|t| t == "of") {
        if of_idx > 0 && of_idx + 1 < clean.len() {
            let zone_str = clean[..of_idx].join(" ");
            if zone_named(&zone_str).is_some() {
                return Some((clean[of_idx + 1..].join(" "), Some(zone_str)));
            }
        }
    }
    Some((clean.join(" "), None))
}

pub(super) fn resolve_place_strict(
    listing: &AmbientListing,
    phrase: &str,
) -> Result<(String, Option<String>), Unclear> {
    let sid = resolve_place(&listing.surfaces, phrase)?;
    if !place_words_known(listing, phrase) {
        return Err(Unclear::plain("Leftover words in place."));
    }
    Ok((sid, pin_name_matching(listing, phrase)))
}

pub(super) fn pin_name_matching(listing: &AmbientListing, phrase: &str) -> Option<String> {
    let keys = key_words(phrase);
    (!keys.is_empty()).then(|| {
        listing.surfaces.iter().flat_map(|s| &s.pins).find_map(|p| {
            let pw = key_words(&p.name);
            (!pw.is_empty() && keys.iter().all(|k| pw.contains(k))).then(|| p.name.clone())
        })
    })?
}

pub(super) fn place_words_known(listing: &AmbientListing, phrase: &str) -> bool {
    let keys = key_words(phrase);
    !keys.is_empty()
        && keys.iter().all(|k| {
            word_in_list(PLACE_WORDS, k)
                || k.parse::<usize>().is_ok()
                || listing.surfaces.iter().any(|s| surface_has_word(s, k))
        })
}

fn surface_has_word(s: &RoomSurface, w: &str) -> bool {
    key_words(&s.name).iter().any(|x| x == w)
        || s.nicknames
            .iter()
            .any(|n| key_words(n).iter().any(|x| x == w))
        || s.features
            .iter()
            .any(|f| key_words(f).iter().any(|x| x == w))
        || s.pins
            .iter()
            .any(|p| key_words(&p.name).iter().any(|x| x == w))
}

pub(super) fn strict_choice_words_ok(listing: &AmbientListing, what: &PieceWhat) -> bool {
    let Some(name) = what.name.as_deref() else {
        return false;
    };
    let keys = key_words(name);
    !keys.is_empty()
        && listing.can_put.iter().any(|c| {
            let mut cw = key_words(&c.name);
            cw.extend(key_words(&c.label));
            keys.iter().all(|k| cw.contains(k))
        })
}

pub(super) fn strict_put_words_ok(listing: &AmbientListing, what: &PieceWhat, place: &str) -> bool {
    strict_choice_words_ok(listing, what)
        && (place_words_known(listing, place) || listing.surfaces.iter().any(|s| s.id == place))
}
