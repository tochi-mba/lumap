//! *Snap to edges* for a four-corner surface: where its sides go and what to say about each.
//! The choosing is `lumap_vision::side_snap`; it leaves a side alone wherever the photo does
//! not tell.

use super::{quad_corners_px, ScanData, Surface, Vec2, WarpKind};
use lumap_vision::correspondence::Correspondence;
use lumap_vision::side_snap::{self, Kept, Seen, SideSnap};

/// What one press of *Snap to edges* does to a surface.
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeSnap {
    /// The new corners, 0 to 1 across and down the projector's picture; the old ones wherever
    /// no side moved.
    pub corners: [[f64; 2]; 4],
    /// What became of each side, from the first corner on.
    pub sides: [SideSnap; 4],
    /// What each side is called: where it is in the projector's picture.
    names: [&'static str; 4],
}

/// Why a side stayed, as the end of "Left the top: ...".
const fn why(kept: Kept) -> &'static str {
    match kept {
        Kept::Unread => "the scan read too little there",
        Kept::OutOfPicture => "it is outside the camera's picture",
        Kept::Burnt => "the photo is burnt out there",
        Kept::NoEdge => "no clear edge there",
        Kept::TwoEdges => "two edges there are as likely",
        Kept::TooFar => "the edge there is too far off or too faint to be sure",
        Kept::OthersFit => "the other sides fit already and its edge is further off",
    }
}

/// "the top", "the top and the left", "the top, the right and the left".
fn listed(names: &[&str]) -> String {
    let the: Vec<String> = names.iter().map(|n| format!("the {n}")).collect();
    match the.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        Some((last, _)) => last.clone(),
        None => String::new(),
    }
}

impl EdgeSnap {
    fn count(&self, what: SideSnap) -> usize {
        self.sides.iter().filter(|s| **s == what).count()
    }

    /// How many sides moved.
    #[must_use]
    pub fn moved(&self) -> usize {
        self.count(SideSnap::Moved)
    }

    /// How many were on their edges already.
    #[must_use]
    pub fn right(&self) -> usize {
        self.count(SideSnap::Right)
    }

    /// How many were left alone because the photo does not tell.
    #[must_use]
    pub fn left(&self) -> usize {
        4 - self.moved() - self.right()
    }

    /// The sides left alone, by reason: "Left the top and the left: no clear edge there."
    #[must_use]
    pub fn left_words(&self) -> Option<String> {
        let mut by_reason: Vec<(Kept, Vec<&str>)> = Vec::new();
        for (side, name) in self.sides.iter().zip(self.names) {
            if let SideSnap::Left(kept) = side {
                match by_reason.iter_mut().find(|(k, _)| k == kept) {
                    Some((_, names)) => names.push(name),
                    None => by_reason.push((*kept, vec![name])),
                }
            }
        }
        let said: Vec<String> = by_reason
            .iter()
            .map(|(kept, names)| match names.len() {
                4 => format!("Left all 4 sides: {}.", why(*kept)),
                _ => format!("Left {}: {}.", listed(names), why(*kept)),
            })
            .collect();
        (!said.is_empty()).then(|| said.join(" "))
    }

    /// What happened, in sentences.
    #[must_use]
    pub fn words(&self) -> String {
        let (moved, right) = (self.moved(), self.right());
        let mut said = vec![match (moved, right) {
            (0, 0) => "Nothing moved.".to_string(),
            (0, 4) => "Already on the edges.".to_string(),
            (0, 1) => "Nothing moved: 1 side is already on its edge.".to_string(),
            (0, n) => format!("Nothing moved: {n} sides are already on their edges."),
            (4, _) => "Moved all 4 sides.".to_string(),
            (1, _) => "Moved 1 side.".to_string(),
            (n, _) => format!("Moved {n} sides."),
        }];
        if moved > 0 {
            match right {
                0 => {}
                1 => said.push("1 was right already.".into()),
                n => said.push(format!("{n} were right already.")),
            }
        }
        said.extend(self.left_words());
        if moved > 0 {
            said.push("Undo puts it back.".into());
        }
        said.join(" ")
    }
}

/// What the four sides of `corners` are called by where they lie. A shape turned so far that
/// two would share a name goes by the order of its corners.
fn names(corners: &[Vec2; 4]) -> [&'static str; 4] {
    let middle = (corners[0] + corners[1] + corners[2] + corners[3]).scale(0.25);
    let named: [&'static str; 4] = std::array::from_fn(|i| {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        let out = a.lerp(b, 0.5) - middle;
        // Lying or standing by the side itself: a long flat shape's ends are far from its middle.
        if (b.x - a.x).abs() >= (b.y - a.y).abs() {
            if out.y < 0.0 {
                "top"
            } else {
                "bottom"
            }
        } else if out.x < 0.0 {
            "left side"
        } else {
            "right side"
        }
    });
    let all = ["top", "right side", "bottom", "left side"];
    if all.iter().all(|n| named.contains(n)) {
        named
    } else {
        all
    }
}

/// Puts each side of a corner-pinned `surface` on the straight edge the scan's photo shows for
/// it, and leaves it where it is when the photo does not tell. `reach` is how far off an edge
/// is looked for in camera pixels; without one it is as far as a hand slips. `None` for a
/// curved surface or one on another projector.
#[must_use]
pub fn snap_surface_to_edges(
    scan: &ScanData,
    surface: &Surface,
    reach: Option<f64>,
) -> Option<EdgeSnap> {
    let (corners_px, pw, ph) = quad_corners_px(scan, surface)?;
    let lens = scan.lens();
    let error = |i: usize| {
        scan.light
            .error_at(&scan.corr, i)
            .map_or(Correspondence::band_sigma(scan.corr.band(i)), |e| {
                e.sigma[0].max(e.sigma[1])
            })
    };
    let seen = Seen {
        corr: &scan.corr,
        white: &scan.white,
        black: &scan.black,
        lens: lens.as_ref(),
        error: &error,
    };
    let snapped = side_snap::snap(&seen, &corners_px, reach);
    let WarpKind::Quad(before) = &surface.warp else {
        return None;
    };
    let mut corners = before.corners.map(|c| [c.x, c.y]);
    let mut sides = [SideSnap::Right; 4];
    for (i, corner) in corners.iter_mut().enumerate() {
        let (new, old) = (snapped.corners.get(i)?, corners_px[i]);
        sides[i] = *snapped.sides.get(i)?;
        // A corner that stayed is the very number it was, not one gone through pixels.
        if new.distance(old) > 0.0 {
            *corner = [new.x / pw, new.y / ph];
        }
    }
    Some(EdgeSnap {
        corners,
        sides,
        names: names(&corners_px),
    })
}

#[cfg(test)]
mod tests;
