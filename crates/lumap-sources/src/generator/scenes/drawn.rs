//! Analytic backgrounds for the four original animated scenes.
fn line(distance: f64, width: f64) -> f64 {
    1.0 / (1.0 + (distance / width).powi(2))
}

pub(super) fn vault(u: f64, v: f64, shape: f64, phase: f64) -> [f64; 3] {
    let x = (u - 0.5) * shape;
    let y = v - 0.5;
    let r = x.hypot(y);
    let a = y.atan2(x);
    let dial = a + phase;
    let ticks = line((60.0 * dial).sin() * r, 0.024) * line(r - 0.34, 0.018);
    let stars = line((12.0 * a - phase).sin() * r, 0.012) * line(r - 0.24, 0.014);
    let orbit = (r * (1.0 + 0.22 * (2.0 * a + phase).sin()) - 0.19).abs();
    let brass = ticks
        + stars
        + line(orbit, 0.003)
        + line(r - 0.31, 0.003)
        + line(r - 0.366, 0.004)
        + line(r - 0.075, 0.003);
    let ribs = line((8.0 * a).sin() * r, 0.015);
    [
        0.035 + brass + 0.14 * ribs,
        0.073 + 0.66 * brass + 0.18 * ribs,
        0.14 + 0.26 * brass + 0.23 * ribs,
    ]
}

pub(super) fn rain(u: f64, v: f64, shape: f64, phase: f64) -> [f64; 3] {
    let x = (u - 0.5) * shape;
    let sun = line((x - 0.15).hypot(v - 0.37), 0.075);
    let ridge = 0.56 + 0.09 * (x * 9.0).sin() + 0.025 * (x * 29.0).cos();
    let lake = (v - 0.62).max(0.0);
    let shimmer = line(x - 0.15 + 0.052 * (v * 171.0 + phase).sin(), 0.064);
    let glow = if v < ridge {
        sun
    } else {
        lake * shimmer * (1.0 + (v * 290.0 - phase).cos())
    };
    let sky = if v < ridge { 1.0 } else { 0.23 };
    let bars = line((u * std::f64::consts::TAU * 3.0).sin(), 0.088)
        .max(line((v * std::f64::consts::TAU * 2.0).sin(), 0.065));
    let wood = 0.095 * bars;
    [
        0.14 * sky + glow,
        0.31 * sky + glow * 0.63,
        0.43 * sky + glow * 0.24,
    ]
    .map(|c| c * (1.0 - bars) + wood)
}

pub(super) fn arcade(u: f64, v: f64, shape: f64, phase: f64) -> [f64; 3] {
    let x = (u - 0.5).abs() * shape;
    let y = v - 0.54;
    let mut stone = 0.0;
    let mut stained = 0.0;
    for i in 0..6 {
        let depth = 0.47 * 0.64_f64.powi(i);
        let arch = (x + 0.22 * depth).hypot(y.min(0.0)) - depth;
        let cut = super::smoothstep(0.77 * depth, 0.68 * depth, y);
        stone += cut * line(arch, 0.023 * depth);
        stained += cut
            * line(arch + 0.085 * depth, 0.04 * depth)
            * (0.58 + 0.4 * (phase + f64::from(i)).cos());
    }
    let floor = line(x - y * 1.05, 0.006) * super::smoothstep(0.0, 0.19, y);
    [
        0.065 + stone * 0.61 + stained,
        0.09 + stone * 0.52 + floor * 0.45,
        0.18 + stone * 0.69 + stained * 0.72 + floor * 0.8,
    ]
}

pub(super) fn porcelain(lon: f64, lat: f64) -> [f64; 3] {
    let x = lon.cos() * lat.cos();
    let y = lat.sin();
    let z = lon.sin() * lat.cos();
    let vein = (x * 7.0 + y * 3.0 + (y * 15.0 + z * 4.0).sin() + 0.18 * (y * 52.0).cos()).sin();
    let seam = line(vein, 0.063) + 0.62 * line((z * 9.0 - y * 6.0 + (x * 11.0).sin()).sin(), 0.035);
    let glaze =
        0.44 + 0.15 * (x * 10.0 + (z * 13.0).sin() + y * 8.0).cos() + 0.04 * (z * 88.0).sin();
    [
        glaze * 0.65 + 1.4 * seam,
        glaze * 0.86 + 0.72 * seam,
        glaze + 0.09 * seam,
    ]
}
