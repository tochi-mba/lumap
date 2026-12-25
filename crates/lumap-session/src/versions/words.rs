//! What the list of earlier versions says: when each is from, and what putting it back changes.

use lumap_core::project::{Project, OWN_SOURCE};
use lumap_core::rules::watch::weekday_name;
use lumap_core::sun::civil_from_unix_secs;
use lumap_core::undo::format_local_hm;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Said of a version that is the show as it is open now.
pub const SAME: &str = "The same as what is open now.";

/// The local day `secs` (since 1970) falls on, counted from 1970-01-01, `offset` seconds east of
/// UTC.
#[must_use]
pub fn day_of(secs: u64, offset: i32) -> i64 {
    local(secs, offset).div_euclid(86_400)
}

fn local(secs: u64, offset: i32) -> i64 {
    i64::try_from(secs)
        .unwrap_or(i64::MAX)
        .saturating_add(i64::from(offset))
}

/// When `at` was, as a person says it on the day of `now`: "Today 21:40", "Yesterday 21:40",
/// "Friday 21:40", "12 December 21:40", and with its year when that is another. `seconds` says
/// the seconds too, for two of one minute.
#[must_use]
pub fn when(at: u64, now: u64, offset: i32, seconds: bool) -> String {
    let (day, today) = (day_of(at, offset), day_of(now, offset));
    let secs = i64::try_from(at).unwrap_or(i64::MAX);
    let (year, month, date) = civil_from_unix_secs(secs, offset);
    let month = MONTHS[(month as usize).saturating_sub(1).min(11)];
    let that_day = match today - day {
        0 => "Today".to_string(),
        1 => "Yesterday".to_string(),
        2..=6 => weekday_name(day).to_string(),
        _ => {
            let now = i64::try_from(now).unwrap_or(i64::MAX);
            if civil_from_unix_secs(now, offset).0 == year {
                format!("{date} {month}")
            } else {
                format!("{date} {month} {year}")
            }
        }
    };
    let clock = local(at, offset);
    let mut said = format!("{that_day} {}", format_local_hm(clock));
    if seconds {
        said = format!("{said}:{:02}", clock.rem_euclid(60));
    }
    said
}

/// `when` inside a sentence: "today 21:40", but "Friday 21:40".
#[must_use]
pub fn in_a_sentence(when: &str) -> String {
    for day in ["Today", "Yesterday"] {
        if let Some(rest) = when.strip_prefix(day) {
            return format!("{}{rest}", day.to_lowercase());
        }
    }
    when.to_string()
}

/// "a", "a and b", "a, b and c".
fn listed(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// One kind of thing a show has several of, by what each is known by and called.
struct Things<'p, T> {
    one: &'static str,
    /// Two of them, before their names.
    two: &'static str,
    /// More than two, after their number.
    many: &'static str,
    now: Vec<(&'p str, &'p str, &'p T)>,
    old: Vec<(&'p str, &'p str, &'p T)>,
}

/// What putting the old show back brings back, takes away and changes.
#[derive(Default)]
struct Differs {
    brings: Vec<String>,
    takes: Vec<String>,
    changes: Vec<String>,
}

impl Differs {
    fn note<T: PartialEq>(&mut self, things: &Things<'_, T>) {
        let has = |list: &[(&str, &str, &T)], id: &str| list.iter().any(|(i, ..)| *i == id);
        let names = |from: &[(&str, &str, &T)], but: &[(&str, &str, &T)]| -> Vec<String> {
            from.iter()
                .filter(|(id, ..)| !has(but, id))
                .map(|(_, name, _)| (*name).to_string())
                .collect()
        };
        let say = |names: &[String]| match names {
            [] => None,
            [one] => Some(format!("the {} {one}", things.one)),
            [a, b] => Some(format!("the {} {a} and {b}", things.two)),
            more => Some(format!("{} {}", more.len(), things.many)),
        };
        self.brings.extend(say(&names(&things.old, &things.now)));
        self.takes.extend(say(&names(&things.now, &things.old)));
        let changed: Vec<String> = things
            .old
            .iter()
            .filter(|(id, _, was)| things.now.iter().any(|(i, _, is)| i == id && is != was))
            .map(|(_, name, _)| (*name).to_string())
            .collect();
        self.changes.extend(say(&changed));
    }

    fn part(&mut self, changed: bool, what: &str) {
        if changed {
            self.changes.push(what.to_string());
        }
    }
}

/// `list` as [`Things`] of a show, by the id and the name `of` gives.
fn things<'p, T>(
    (one, two, many): (&'static str, &'static str, &'static str),
    now: &'p [T],
    old: &'p [T],
    of: impl Fn(&'p T) -> (&'p str, &'p str),
) -> Things<'p, T> {
    let named = |list: &'p [T]| {
        list.iter()
            .map(|t| {
                let (id, name) = of(t);
                (id, name, t)
            })
            .collect()
    };
    Things {
        one,
        two,
        many,
        now: named(now),
        old: named(old),
    }
}

/// What putting `old` back in place of `now` changes, in sentences; `None` when nothing does.
#[must_use]
pub fn differs(now: &Project, old: &Project) -> Option<String> {
    let mut d = Differs::default();
    d.note(&things(
        ("projector", "projectors", "projectors"),
        &now.outputs,
        &old.outputs,
        |o| (o.id.as_str(), o.id.as_str()),
    ));
    d.note(&things(
        ("surface", "surfaces", "surfaces"),
        &now.surfaces,
        &old.surfaces,
        |s| (s.id.as_str(), s.id.as_str()),
    ));
    // The content made for the ambient scene's pieces is part of that scene.
    let theirs = |p: &Project| -> Vec<_> {
        let own = |id: &str| id.starts_with(OWN_SOURCE);
        p.sources.iter().filter(|s| !own(&s.id)).cloned().collect()
    };
    let (now_content, old_content) = (theirs(now), theirs(old));
    d.note(&things(
        ("content", "content", "pieces of content"),
        &now_content,
        &old_content,
        |s| (s.id.as_str(), s.id.as_str()),
    ));
    d.note(&things(
        ("cue", "cues", "cues"),
        &now.cues,
        &old.cues,
        |c| {
            let named = !c.name.trim().is_empty();
            let name = if named { &c.name } else { &c.id };
            (c.id.as_str(), name.as_str())
        },
    ));
    let order = |p: &Project| p.cues.iter().map(|c| c.id.clone()).collect::<Vec<_>>();
    let same_cues = d.brings.is_empty() && d.takes.is_empty();
    d.part(
        same_cues && order(now) != order(old),
        "the order of the cues",
    );
    d.part(now.ambient != old.ambient, "the ambient scene");
    d.part(now.rules != old.rules, "the automations");
    d.part(now.soundtrack != old.soundtrack, "the music");
    d.part(rest(now) != rest(old), "other settings");
    let unsaid = d.brings.is_empty() && d.takes.is_empty() && d.changes.is_empty();
    d.part(
        unsaid && the_shows_own(now) != the_shows_own(old),
        "the order of things",
    );
    let said: Vec<String> = [
        ("Brings back", &d.brings),
        ("Takes away", &d.takes),
        ("Changes", &d.changes),
    ]
    .iter()
    .filter(|(_, parts)| !parts.is_empty())
    .map(|(does, parts)| format!("{does} {}.", listed(parts)))
    .collect();
    (!said.is_empty()).then(|| said.join(" "))
}

/// `project` without what is not the show's to bring back: where its walk photos are, and where
/// a controller lay.
fn the_shows_own(project: &Project) -> Project {
    let mut own = project.clone();
    own.walkaround = None;
    own.game.controller_location = None;
    own
}

/// [`the_shows_own`] without what [`differs`] names on its own.
fn rest(project: &Project) -> Project {
    let mut rest = the_shows_own(project);
    rest.outputs.clear();
    rest.surfaces.clear();
    rest.sources.clear();
    rest.cues.clear();
    rest.rules.clear();
    rest.ambient = lumap_core::project::Ambient::default();
    rest.soundtrack = lumap_core::soundtrack::Soundtrack::default();
    rest
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    /// Tuesday 22 December 2026, 20:00 UTC.
    const NOW: u64 = 1_797_969_600;
    const HOUR: u64 = 3600;
    const DAY: u64 = 24 * HOUR;

    #[test]
    fn a_day_is_said_the_way_a_person_says_it() {
        let said = |at| when(at, NOW, 0, false);
        assert_eq!(said(NOW - HOUR), "Today 19:00");
        assert_eq!(said(NOW - DAY + HOUR), "Yesterday 21:00");
        assert_eq!(said(NOW - 3 * DAY), "Saturday 20:00");
        assert_eq!(said(NOW - 10 * DAY), "12 December 20:00");
        assert_eq!(said(NOW - 365 * DAY), "22 December 2025 20:00");
        assert_eq!(when(NOW + 7, NOW, 0, true), "Today 20:00:07");
        // Five hours east it is the small hours of the 23rd.
        assert_eq!(when(NOW - HOUR, NOW, 5 * 3600, false), "Today 00:00");
        assert_eq!(
            when(NOW - 2 * HOUR, NOW, 5 * 3600, false),
            "Yesterday 23:00"
        );
        assert_eq!(in_a_sentence("Yesterday 21:40"), "yesterday 21:40");
        assert_eq!(in_a_sentence("Friday 21:40"), "Friday 21:40");
    }

    #[test]
    fn what_differs_is_named() {
        let now = demo_project();
        assert_eq!(differs(&now, &now), None);
        let mut old = now.clone();
        let gone = old.surfaces.remove(0).id;
        assert_eq!(
            differs(&now, &old).unwrap(),
            format!("Takes away the surface {gone}.")
        );
        assert_eq!(
            differs(&old, &now).unwrap(),
            format!("Brings back the surface {gone}.")
        );
        let mut moved = now.clone();
        for s in &mut moved.surfaces {
            s.opacity = 0.25;
        }
        moved.master = 0.5;
        let said = differs(&now, &moved).unwrap();
        assert!(said.starts_with("Changes "), "{said}");
        assert!(said.contains("surfaces"), "{said}");
        assert!(said.ends_with("other settings."), "{said}");
    }

    #[test]
    fn where_the_walk_photos_are_is_no_difference() {
        let now = demo_project();
        let mut old = now.clone();
        old.walkaround = Some("elsewhere".into());
        assert_eq!(differs(&now, &old), None);
        // The same things in another order are not the same show.
        old.surfaces.reverse();
        let said = differs(&now, &old).unwrap();
        assert_eq!(said, "Changes the order of things.");
    }
}
