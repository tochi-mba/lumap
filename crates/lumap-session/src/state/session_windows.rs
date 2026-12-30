//! Projector window placement decisions when entering show mode.

use crate::displays::{placed_on, MonitorInfo};
use lumap_core::project::{Output, Project};

/// The projector windows a show opens as it goes live: every output that is on, and every one
/// that is off but has a display to itself, so a cue, a controller or the menu that switches it
/// on during the show lights the wall. Until then the off one's window paints black (see
/// `dark_in_show` in the app). Its window is opened now, with the others and before the
/// audience is watching, rather than in the middle of the show when it is switched on.
///
/// An off output gets that black full-screen window only on a display nothing else needs: not
/// one an output that is on is placed on (two outputs may be placed on one display), not the
/// editor's own (`editor_monitor`; when it is not known, the first display, as
/// `free_displays_excluding` does), and not one an earlier off output already took. Otherwise
/// the black window could open over the live picture or the operator's screen, so it stays
/// closed, and `stays_off_for_the_show` says so.
pub(super) fn windows_at_go_live(
    project: &Project,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
) -> Vec<String> {
    let dark = dark_windows(project, monitors, editor_monitor);
    project
        .outputs
        .iter()
        .filter(|o| o.enabled || dark.contains(&o.id.as_str()))
        .map(|o| o.id.clone())
        .collect()
}

/// The display `output` is placed on, by name with no leading backslashes: the connected one
/// it matches (see `placed_on`), else the name it was placed with; `None` when it is placed on
/// no named display that can be told.
fn display_of(output: &Output, monitors: &[MonitorInfo]) -> Option<String> {
    let name = match placed_on(output, monitors) {
        Some(m) => m.name.as_str(),
        None => output.placement.as_ref()?.monitor.as_str(),
    };
    let name = name.trim_start_matches('\\');
    (!name.is_empty()).then(|| name.to_string())
}

/// The switched-off outputs that get a black window at go-live (see [`windows_at_go_live`]).
fn dark_windows<'p>(
    project: &'p Project,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
) -> Vec<&'p str> {
    let editor = editor_monitor
        .or_else(|| monitors.first().map(|m| m.name.as_str()))
        .map(|name| name.trim_start_matches('\\').to_string());
    let mut taken: Vec<String> = project
        .outputs
        .iter()
        .filter(|o| o.enabled)
        .filter_map(|o| display_of(o, monitors))
        .chain(editor)
        .collect();
    let mut dark = Vec::new();
    for o in project.outputs.iter().filter(|o| !o.enabled) {
        if let Some(display) = display_of(o, monitors) {
            if !taken.contains(&display) {
                taken.push(display);
                dark.push(o.id.as_str());
            }
        }
    }
    dark
}

/// The sentence that tells the person going live which switched-off projectors have no window
/// in this show, because they are on no display or their display is needed by something else;
/// `None` when there are none.
pub(super) fn stays_off_for_the_show(
    project: &Project,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
) -> Option<String> {
    let dark = dark_windows(project, monitors, editor_monitor);
    let closed = |o: &&Output| !o.enabled && !dark.contains(&o.id.as_str());
    let (nowhere, shared): (Vec<&Output>, Vec<&Output>) = project
        .outputs
        .iter()
        .filter(closed)
        .partition(|o| display_of(o, monitors).is_none());
    let said: Vec<String> = [
        say_closed(
            &ids(&nowhere),
            ["is off and on no display", "are off and on no display"],
        ),
        say_closed(
            &ids(&shared),
            [
                "is off and shares its display with another projector or this window",
                "are off and share their display with another projector or this window",
            ],
        ),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!said.is_empty()).then(|| said.join(" "))
}

/// The ids of `list`.
fn ids<'p>(list: &[&'p Output]) -> Vec<&'p str> {
    list.iter().map(|o| o.id.as_str()).collect()
}

/// "Projector a `why`, so it stays dark for the whole show.", for one (`why[0]`) or more
/// (`why[1]`).
fn say_closed(ids: &[&str], why: [&str; 2]) -> Option<String> {
    match ids {
        [] => None,
        [one] => Some(format!(
            "Projector {one} {}, so it stays dark for the whole show.",
            why[0]
        )),
        many => Some(format!(
            "Projectors {} {}, so they stay dark for the whole show.",
            many.join(", "),
            why[1]
        )),
    }
}
