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
    /// How far each side goes, in projector pixels at its middle.
    pub by: [f64; 4],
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

    /// Whether the photo tells of any side: without one a press does nothing.
    #[must_use]
    pub fn tells(&self) -> bool {
        self.moved() + self.right() > 0
    }

    /// The names of the sides left alone, by reason.
    fn kept(&self) -> Vec<(Kept, Vec<&str>)> {
        let mut by_reason: Vec<(Kept, Vec<&str>)> = Vec::new();
        for (side, name) in self.sides.iter().zip(self.names) {
            if let SideSnap::Left(kept) = side {
                match by_reason.iter_mut().find(|(k, _)| k == kept) {
                    Some((_, names)) => names.push(name),
                    None => by_reason.push((*kept, vec![name])),
                }
            }
        }
        by_reason
    }

    /// The sides left alone, by reason: "Left the top and the left: no clear edge there."
    #[must_use]
    pub fn left_words(&self) -> Option<String> {
        let said: Vec<String> = self
            .kept()
            .iter()
            .map(|(kept, names)| match names.len() {
                4 => format!("Left all 4 sides: {}.", why(*kept)),
                _ => format!("Left {}: {}.", listed(names), why(*kept)),
            })
            .collect();
        (!said.is_empty()).then(|| said.join(" "))
    }

    /// What a press would do, in a few words for the end of the button's name.
    #[must_use]
    pub fn ahead(&self) -> String {
        match (self.moved(), self.right()) {
            (0, 0) => "nothing to snap to".into(),
            (0, 4) => "already on the edges".into(),
            (0, _) => "no side will move".into(),
            (1, _) => "1 side will move".into(),
            (4, _) => "all 4 sides will move".into(),
            (n, _) => format!("{n} sides will move"),
        }
    }

    /// What a press would do, in sentences: how far each side would go, and why the others
    /// would stay.
    #[must_use]
    pub fn forecast(&self) -> String {
        let moves: Vec<String> = (0..4)
            .filter(|i| self.sides[*i] == SideSnap::Moved)
            .map(|i| format!("{} by {:.1} px", self.names[i], self.by[i]))
            .collect();
        let mut said = Vec::new();
        if !moves.is_empty() {
            let moves: Vec<&str> = moves.iter().map(String::as_str).collect();
            said.push(format!("Moves {}.", listed(&moves)));
        }
        match self.right() {
            0 => {}
            1 => said.push("1 side is on its edge already.".into()),
            4 => said.push("Already on the edges.".into()),
            n => said.push(format!("{n} sides are on their edges already.")),
        }
        for (kept, names) in self.kept() {
            let who = match names.len() {
                4 => "All 4 sides stay".to_string(),
                1 => format!("The {} stays", names[0]),
                _ => format!("{} stay", listed(&names).replacen("the", "The", 1)),
            };
            said.push(format!("{who}: {}.", why(kept)));
        }
        said.join(" ")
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

/// How far `p` is from the line through `a` and `b`.
fn off_line(p: Vec2, a: Vec2, b: Vec2) -> f64 {
    let along = b - a;
    let long = along.length();
    if long > 0.0 {
        (p - a).cross(along).abs() / long
    } else {
        p.distance(a)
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
    let by = std::array::from_fn(|i| {
        let next = (i + 1) % 4;
        let middle = corners_px[i].lerp(corners_px[next], 0.5);
        match (snapped.corners.get(i), snapped.corners.get(next)) {
            (Some(a), Some(b)) => off_line(middle, *a, *b),
            _ => 0.0,
        }
    });
    Some(EdgeSnap {
        corners,
        sides,
        by,
        names: names(&corners_px),
    })
}

#[cfg(test)]
mod tests;
