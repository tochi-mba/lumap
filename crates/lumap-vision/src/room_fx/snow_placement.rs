use super::{lamp_tone, share, Cell, Icicle, Lamp, Rng, ICICLES};

/// The colour of the lamp nearest `p` and how much of it shows there, within `reach` of one.
pub(super) fn lit_by(
    lamps: &super::super::Lamps,
    p: [f32; 2],
    reach: f32,
) -> Option<([f32; 3], f32)> {
    let lamp: &Lamp = lamps.nearest(p)?;
    let r = (p[0] - lamp.pos[0]).hypot(p[1] - lamp.pos[1]);
    let k = share(1.0 - r / reach);
    (k > 0.0).then(|| (lamp_tone(lamp), k.sqrt()))
}

/// Hangs icicles under a ledge, unevenly, mostly short ones and a few long.
pub(super) fn hang(icicles: &mut Vec<Icicle>, ledge: &[Cell], unit: f32, rng: &mut Rng) {
    let mut x = 4.0 * unit;
    while (x as usize) < ledge.len() && icicles.len() < ICICLES {
        let c = ledge[x as usize];
        let u = rng.unit() as f32;
        let most = (4.0 + 22.0 * u * u * u) * unit;
        icicles.push(Icicle {
            p: [c.x, c.y],
            most,
            len: most * 0.55,
            wide: (0.7 + 1.1 * u) * unit,
            rang: f32::NEG_INFINITY,
        });
        x += (6.0 + 20.0 * rng.unit() as f32) * unit;
    }
}

/// The cells of each column of a frame `w` wide, top down.
pub(super) fn by_column(cells: &[Cell], w: usize) -> (Vec<u32>, Vec<u32>) {
    let of = |c: &Cell| (c.x as usize).min(w - 1);
    let mut column: Vec<u32> = (0..cells.len() as u32).collect();
    column.sort_by(|a, b| {
        let (a, b) = (&cells[*a as usize], &cells[*b as usize]);
        of(a).cmp(&of(b)).then(a.y.total_cmp(&b.y))
    });
    let mut starts = vec![0u32; w + 1];
    for c in cells {
        starts[of(c) + 1] += 1;
    }
    for x in 0..w {
        starts[x + 1] += starts[x];
    }
    (starts, column)
}
