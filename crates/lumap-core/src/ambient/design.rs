//! Pure room-design planner built on the seven shared surface parts
//! ([`crate::autoshow::SurfacePart`]): `Stage`, `Star`, `Chorus`, `Line`, `Spark`,
//! `ReadingPlace`, and `KeepDark`.
//!
//! Both the nine one-click atmospheres and *Design my room* (`Calm`, `Useful`, `Playful`)
//! assign backdrops and widgets by surface part, sharpness, size, clutter, and visibility
//! instead of project list order. Hidden surfaces and `KeepDark` / heavily cluttered surfaces
//! are never used.

use crate::autoshow::{SurfaceCard, SurfacePart};
use std::collections::BTreeMap;

/// Maximum clutter share allowed on a surface before it is treated as keep-dark.
pub const MAX_CLUTTER: f64 = 0.5;
/// Minimum sharpness (when measured by a scan) required to host a readable clock.
pub const MIN_CLOCK_SHARP: f64 = 0.35;

/// Shown when no eligible surface passes the reading check for a clock.
pub const NO_SHARP_CLOCK_NOTE: &str =
    "No place on this wall is sharp enough for a clock. These scenes have none.";
/// Shown when designing from size and shape alone without a room scan.
pub const NO_SCAN_NOTE: &str =
    "Scan the room and lumap will keep things off your shelves and cables.";

/// Design aim for one of the three *Design my room* proposals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DesignAim {
    /// Quiet lighting, minimal reading load, generous unlit space.
    Calm,
    /// Clear clock/information on the sharpest surface with gentle backdrop.
    Useful,
    /// Richer colour and accents spread across secondary surfaces.
    Playful,
}

impl DesignAim {
    /// All three aims in display order.
    pub const ALL: [Self; 3] = [Self::Calm, Self::Useful, Self::Playful];

    /// Plain-English title shown under each preview picture.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Calm => "Calm",
            Self::Useful => "Useful",
            Self::Playful => "Playful",
        }
    }

    /// Short aim summary.
    #[must_use]
    pub const fn blurb(self) -> &'static str {
        match self {
            Self::Calm => "Soft light on the main wall and plenty left quiet.",
            Self::Useful => "Clear clock on the sharpest wall with a calm backdrop.",
            Self::Playful => "Lively look with accents across secondary surfaces.",
        }
    }
}

/// Role assigned to a surface within a generated design proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DesignRole {
    /// Full-surface backdrop look (fire, sky, nebula, rain).
    Backdrop,
    /// Readable clock on a sharp surface.
    Clock,
    /// Supporting widget or panel.
    Widget,
    /// Subtle accent glow on a smaller or linear surface.
    Accent,
}

impl DesignRole {
    /// Plain-English role name.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Backdrop => "backdrop",
            Self::Clock => "clock",
            Self::Widget => "widget",
            Self::Accent => "accent",
        }
    }
}

/// Placement plan for one of the nine ambient atmospheres.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AtmospherePlan {
    /// Surface id for the backdrop look, or `None` if no eligible surface exists.
    pub backdrop: Option<String>,
    /// Surface ids for each widget in recipe order.
    pub widgets: Vec<String>,
}

/// One placed element inside a [`RoomDesign`] proposal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignSlot {
    /// Surface id receiving this element.
    pub surface: String,
    /// Shared surface part from `autoshow::cast`.
    pub part: SurfacePart,
    /// What sits on the surface.
    pub role: DesignRole,
    /// Plain description fragment (e.g. `"a clock on wall"`).
    pub label: String,
}

/// One generated room design proposal (*Calm*, *Useful*, or *Playful*).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomDesign {
    /// Which aim produced this design.
    pub aim: DesignAim,
    /// Placed slots (never on hidden, `KeepDark`, or cluttered surfaces).
    pub slots: Vec<DesignSlot>,
    /// Day-version summary line.
    pub day_line: String,
    /// Night-version summary line.
    pub night_line: String,
    /// Optional note explaining missing scan or omitted clock.
    pub note: Option<&'static str>,
    /// True when this proposal includes a readable clock.
    pub has_clock: bool,
    /// Eligible surface ids intentionally left empty.
    pub empty_surfaces: Vec<String>,
}

fn part_of(card: &SurfaceCard, parts: &BTreeMap<String, SurfacePart>) -> SurfacePart {
    parts.get(&card.id).copied().unwrap_or(SurfacePart::Stage)
}

fn is_eligible(card: &SurfaceCard, part: SurfacePart) -> bool {
    !card.hidden && part != SurfacePart::KeepDark && card.clutter < MAX_CLUTTER
}

fn can_host_clock(card: &SurfaceCard, part: SurfacePart) -> bool {
    if !is_eligible(card, part) {
        return false;
    }
    if matches!(part, SurfacePart::Spark) {
        return false;
    }
    if card.reads == Some(false) {
        return false;
    }
    card.sharp.is_none_or(|s| s >= MIN_CLOCK_SHARP)
}

fn backdrop_score(card: &SurfaceCard, part: SurfacePart) -> f64 {
    let base = match part {
        SurfacePart::Stage => 100.0,
        SurfacePart::Star => 82.0,
        SurfacePart::ReadingPlace => 70.0,
        SurfacePart::Chorus => 52.0,
        SurfacePart::Line => 36.0,
        SurfacePart::Spark => 18.0,
        SurfacePart::KeepDark => -1000.0,
    };
    let clutter_pen = card.clutter * 40.0;
    let size_bonus = card.share.clamp(0.0, 1.0) * 30.0;
    let flat_bonus = card.flat.unwrap_or(0.5).clamp(0.0, 1.0) * 12.0;
    let return_bonus = card.gives_back.unwrap_or(0.5).clamp(0.0, 1.0) * 10.0;
    base + size_bonus + flat_bonus + return_bonus - clutter_pen
}

fn widget_score(card: &SurfaceCard, part: SurfacePart, readable: bool) -> f64 {
    let base = if readable {
        match part {
            SurfacePart::ReadingPlace => 100.0,
            SurfacePart::Stage => 80.0,
            SurfacePart::Star => 64.0,
            SurfacePart::Chorus => 48.0,
            SurfacePart::Line => 32.0,
            SurfacePart::Spark => 12.0,
            SurfacePart::KeepDark => -1000.0,
        }
    } else {
        match part {
            SurfacePart::Star => 90.0,
            SurfacePart::ReadingPlace => 76.0,
            SurfacePart::Chorus => 68.0,
            SurfacePart::Stage => 60.0,
            SurfacePart::Line => 48.0,
            SurfacePart::Spark => 28.0,
            SurfacePart::KeepDark => -1000.0,
        }
    };
    let sharp = card.sharp.unwrap_or(0.5);
    let sharp_bonus = if readable { sharp * 25.0 } else { sharp * 6.0 };
    let flat_bonus = card.flat.unwrap_or(0.5).clamp(0.0, 1.0) * if readable { 18.0 } else { 8.0 };
    let return_bonus =
        card.gives_back.unwrap_or(0.5).clamp(0.0, 1.0) * if readable { 14.0 } else { 8.0 };
    let reads_bonus = match (readable, card.reads) {
        (true, Some(true)) => 20.0,
        (true, Some(false)) => -45.0,
        _ => 0.0,
    };
    base + sharp_bonus + flat_bonus + return_bonus + reads_bonus + card.share.clamp(0.0, 1.0) * 10.0
        - card.clutter * 40.0
}

fn best_backdrop<'a>(
    eligible: &[(&'a SurfaceCard, SurfacePart)],
) -> Option<(&'a SurfaceCard, SurfacePart)> {
    eligible
        .iter()
        .copied()
        .max_by(|(ca, pa), (cb, pb)| backdrop_score(ca, *pa).total_cmp(&backdrop_score(cb, *pb)))
}

/// Assigns one of the nine atmospheres' backdrop and widgets to surfaces by their
/// [`SurfacePart`] rather than project list order, skipping hidden and `KeepDark` surfaces.
#[must_use]
pub fn assign_atmosphere(
    cards: &[SurfaceCard],
    parts: &BTreeMap<String, SurfacePart>,
    widget_count: usize,
) -> AtmospherePlan {
    let eligible: Vec<(&SurfaceCard, SurfacePart)> = cards
        .iter()
        .filter_map(|c| {
            let p = part_of(c, parts);
            is_eligible(c, p).then_some((c, p))
        })
        .collect();
    let Some((bg_card, _)) = best_backdrop(&eligible) else {
        return AtmospherePlan::default();
    };
    let mut others: Vec<(&SurfaceCard, SurfacePart)> = eligible
        .iter()
        .copied()
        .filter(|(c, _)| c.id != bg_card.id)
        .collect();
    // Prefer sharp reading places first for widgets (first widget is usually the clock),
    // never falling back to a Spark when a better non-backdrop surface exists.
    others.sort_by(|(ca, pa), (cb, pb)| {
        widget_score(cb, *pb, true).total_cmp(&widget_score(ca, *pa, true))
    });
    let mut widgets = Vec::with_capacity(widget_count);
    for i in 0..widget_count {
        let target = if others.is_empty() {
            bg_card
        } else {
            let readable = i == 0;
            if readable {
                others[0].0
            } else {
                // Spread subsequent widgets across non-Spark surfaces first when available.
                let usable: Vec<(&SurfaceCard, SurfacePart)> = others
                    .iter()
                    .copied()
                    .filter(|(_, p)| *p != SurfacePart::Spark)
                    .collect();
                let pool = if usable.is_empty() { &others } else { &usable };
                pool[i % pool.len()].0
            }
        };
        widgets.push(target.id.clone());
    }
    AtmospherePlan {
        backdrop: Some(bg_card.id.clone()),
        widgets,
    }
}

fn friendly_name(card: &SurfaceCard) -> &str {
    card.nicknames
        .first()
        .map(String::as_str)
        .filter(|n| !n.trim().is_empty())
        .unwrap_or(&card.id)
}

fn pick_extras<'a>(
    aim: DesignAim,
    eligible: &[(&'a SurfaceCard, SurfacePart)],
    used: &mut Vec<&'a str>,
    seed: u64,
    slots: &mut Vec<DesignSlot>,
) {
    let spare = usize::from(eligible.len() >= 3);
    let max_used = eligible.len().saturating_sub(spare);
    let mut extras: Vec<(&SurfaceCard, SurfacePart)> = eligible
        .iter()
        .copied()
        .filter(|(c, _)| !used.contains(&c.id.as_str()))
        .collect();
    if extras.is_empty() || used.len() >= max_used {
        return;
    }
    let non_spark: Vec<(&SurfaceCard, SurfacePart)> = extras
        .iter()
        .copied()
        .filter(|(_, p)| *p != SurfacePart::Spark)
        .collect();
    if !non_spark.is_empty() {
        extras = non_spark;
    }
    let aim_offset = match aim {
        DesignAim::Calm => 0,
        DesignAim::Useful => 1,
        DesignAim::Playful => 2,
    };
    let pick_idx = (seed as usize + aim_offset) % extras.len();
    extras.rotate_left(pick_idx);
    for (card, part) in extras.into_iter().take(aim_offset) {
        if used.len() >= max_used {
            break;
        }
        let role = if matches!(part, SurfacePart::Line | SurfacePart::Spark) {
            DesignRole::Accent
        } else {
            DesignRole::Widget
        };
        slots.push(DesignSlot {
            surface: card.id.clone(),
            part,
            role,
            label: format!("{} on {}", role.label(), friendly_name(card)),
        });
        used.push(card.id.as_str());
    }
}

fn build_design(
    aim: DesignAim,
    eligible: &[(&SurfaceCard, SurfacePart)],
    has_scan: bool,
    seed: u64,
) -> RoomDesign {
    let Some((bg, bg_part)) = best_backdrop(eligible) else {
        return RoomDesign {
            aim,
            slots: Vec::new(),
            day_line: "Map a wall first.".into(),
            night_line: "Map a wall first.".into(),
            note: Some(NO_SCAN_NOTE),
            has_clock: false,
            empty_surfaces: Vec::new(),
        };
    };
    let mut slots = vec![DesignSlot {
        surface: bg.id.clone(),
        part: bg_part,
        role: DesignRole::Backdrop,
        label: format!("{} on {}", aim.label().to_lowercase(), friendly_name(bg)),
    }];
    let mut used: Vec<&str> = vec![bg.id.as_str()];
    let mut clock_candidates: Vec<(&SurfaceCard, SurfacePart)> = eligible
        .iter()
        .copied()
        .filter(|(c, p)| can_host_clock(c, *p))
        .collect();
    clock_candidates.sort_by(|(ca, pa), (cb, pb)| {
        widget_score(cb, *pb, true).total_cmp(&widget_score(ca, *pa, true))
    });
    let mut has_clock = false;
    if let Some((clk, clk_part)) = clock_candidates.first().copied() {
        slots.push(DesignSlot {
            surface: clk.id.clone(),
            part: clk_part,
            role: DesignRole::Clock,
            label: format!("a clock on {}", friendly_name(clk)),
        });
        if !used.contains(&clk.id.as_str()) {
            used.push(clk.id.as_str());
        }
        has_clock = true;
    }
    pick_extras(aim, eligible, &mut used, seed, &mut slots);
    let empty_surfaces: Vec<String> = eligible
        .iter()
        .filter(|(c, _)| !used.contains(&c.id.as_str()))
        .map(|(c, _)| c.id.clone())
        .collect();
    let note = if !has_clock {
        Some(NO_SHARP_CLOCK_NOTE)
    } else if !has_scan {
        Some(NO_SCAN_NOTE)
    } else {
        None
    };
    let joined: Vec<&str> = slots.iter().map(|s| s.label.as_str()).collect();
    let summary = joined.join(", ");
    let (day_prefix, night_prefix) = match aim {
        DesignAim::Calm => ("Daylight soft wash:", "Dim evening glow:"),
        DesignAim::Useful => ("Bright focus layout:", "Warm low-glare night:"),
        DesignAim::Playful => ("Daytime colour accent:", "Gentle night motion:"),
    };
    RoomDesign {
        aim,
        slots,
        day_line: format!("{day_prefix} {summary}."),
        night_line: format!("{night_prefix} {summary}."),
        note,
        has_clock,
        empty_surfaces,
    }
}

/// Generates three room design proposals (*Calm*, *Useful*, *Playful*) using the seven shared
/// surface parts. Changing `seed` rotates secondary surface assignments (*Show me three more*).
#[must_use]
pub fn design_three(
    cards: &[SurfaceCard],
    parts: &BTreeMap<String, SurfacePart>,
    seed: u64,
) -> [RoomDesign; 3] {
    let eligible: Vec<(&SurfaceCard, SurfacePart)> = cards
        .iter()
        .filter_map(|c| {
            let p = part_of(c, parts);
            is_eligible(c, p).then_some((c, p))
        })
        .collect();
    let has_scan = cards.iter().any(|c| c.flat.is_some() || c.sharp.is_some());
    [
        build_design(DesignAim::Calm, &eligible, has_scan, seed),
        build_design(DesignAim::Useful, &eligible, has_scan, seed),
        build_design(DesignAim::Playful, &eligible, has_scan, seed),
    ]
}

#[cfg(test)]
#[path = "design_tests.rs"]
mod tests;
