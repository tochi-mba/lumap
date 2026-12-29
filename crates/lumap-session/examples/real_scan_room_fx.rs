//! Diagnostic harness: renders a geometry/normal/occluder audit overlay and live PR Room FX
//! composites onto real room scans saved by lumap.
//!
//! ```text
//! cargo run --release -p lumap-session --features test-sandbox --example real_scan_room_fx -- \
//!     --scans <dir-with-scan-folders> --out <output-dir>
//! ```
#![forbid(unsafe_code)]

use anyhow::{bail, Context, Result};
use image::{Rgba as ImgRgba, RgbaImage};
use lumap_session::room::fields::compute as compute_room_fields;
use lumap_session::scan::ScanData;
use lumap_vision::room_fields::RoomFields;
use lumap_vision::room_fx::coral_edge::CoralEdge;
use lumap_vision::room_fx::eyes_in_gaps::EyesInGaps;
use lumap_vision::room_fx::fx_kit::sure_only;
use lumap_vision::room_fx::slime_roads::SlimeRoads;
use lumap_vision::room_fx::wind_tunnel::WindTunnel;
use lumap_vision::room_fx::{
    Blueprint, Cobwebs, Drive as NatureDrive, Fireflies, Frost, Kintsugi, Lanterns, LightDrive,
    Peekaboo, ShadowPortals, ShadowVines, Snowfall, Topography, Waterfall, WindowLight, Wonder,
};
use lumap_vision::{Gray, Rgba};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const FRAME_W: u32 = 640;
const FRAME_H: u32 = 360;
const SEED: u32 = 0x00c0_ffee;
const SEPARATOR_PX: u32 = 4;
const ALPHA_LIT_THRESHOLD: f32 = 0.05 * 255.0;
const BEFORE_AFTER_FILES: &[&str] = &[
    "01_peekaboo",
    "04_frost",
    "05_cobwebs",
    "07_vines",
    "09_waterfall",
    "12_coral_edge",
    "13_slime_roads",
    "contact_sheet",
];

struct Cli {
    scans_dir: PathBuf,
    out_dir: PathBuf,
    before_dir: Option<PathBuf>,
}

struct FxMetric {
    label: &'static str,
    lit_px: u64,
    unreached_lit_px: u64,
    unreached_bleed_pct: f64,
}

fn parse_args() -> Result<Cli> {
    let mut scans_dir = None;
    let mut out_dir = None;
    let mut before_dir = None;
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--scans" => {
                scans_dir = Some(PathBuf::from(
                    args.next().context("--scans requires a directory path")?,
                ));
            }
            "--out" => {
                out_dir = Some(PathBuf::from(
                    args.next().context("--out requires a directory path")?,
                ));
            }
            "--before" => {
                before_dir = Some(PathBuf::from(
                    args.next().context("--before requires a directory path")?,
                ));
            }
            other => bail!("unknown argument: {other}"),
        }
    }
    Ok(Cli {
        scans_dir: scans_dir.context("missing --scans <dir>")?,
        out_dir: out_dir.context("missing --out <dir>")?,
        before_dir,
    })
}

fn list_scan_dirs(root: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(root).with_context(|| format!("reading {}", root.display()))? {
        let path = entry?.path();
        if path.is_dir() && path.join("scan.toml").is_file() {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
}

fn sample_photo_bg(photo: &Rgba, w: u32, h: u32) -> RgbaImage {
    let mut img = RgbaImage::from_pixel(w, h, ImgRgba([14, 16, 20, 255]));
    if photo.width == 0 || photo.height == 0 || !photo.is_consistent() {
        return img;
    }
    for y in 0..h {
        let py = ((u64::from(y) * u64::from(photo.height)) / u64::from(h)) as u32;
        for x in 0..w {
            let px = ((u64::from(x) * u64::from(photo.width)) / u64::from(w)) as u32;
            let [r, g, b, a] = photo.get(px.min(photo.width - 1), py.min(photo.height - 1));
            if a > 0 {
                // Darken room photo slightly so projected light reads naturally as in a dim room.
                let k = 0.42 * (f32::from(a) / 255.0);
                img.put_pixel(
                    x,
                    y,
                    ImgRgba([
                        (f32::from(r) * k) as u8,
                        (f32::from(g) * k) as u8,
                        (f32::from(b) * k) as u8,
                        255,
                    ]),
                );
            }
        }
    }
    img
}

fn composite_onto(bg: &RgbaImage, fx: &Rgba) -> RgbaImage {
    let mut out = bg.clone();
    let w = bg.width().min(fx.width);
    let h = bg.height().min(fx.height);
    for y in 0..h {
        for x in 0..w {
            let [fr, fg, fb, fa] = fx.get(x, y);
            if fa == 0 && fr == 0 && fg == 0 && fb == 0 {
                continue;
            }
            let base = bg.get_pixel(x, y).0;
            let alpha = f32::from(fa) / 255.0;
            // Additive projection model with soft ceiling matching real wall light bounce.
            let add_r = f32::from(fr) * alpha + f32::from(base[0]);
            let add_g = f32::from(fg) * alpha + f32::from(base[1]);
            let add_b = f32::from(fb) * alpha + f32::from(base[2]);
            out.put_pixel(
                x,
                y,
                ImgRgba([
                    add_r.clamp(0.0, 255.0) as u8,
                    add_g.clamp(0.0, 255.0) as u8,
                    add_b.clamp(0.0, 255.0) as u8,
                    255,
                ]),
            );
        }
    }
    out
}

fn blend_px(img: &mut RgbaImage, x: i32, y: i32, col: [u8; 3], alpha: f32) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    let p = img.get_pixel(x as u32, y as u32).0;
    let a = alpha.clamp(0.0, 1.0);
    let mix = |b: u8, c: u8| (f32::from(b) * (1.0 - a) + f32::from(c) * a).clamp(0.0, 255.0) as u8;
    img.put_pixel(
        x as u32,
        y as u32,
        ImgRgba([mix(p[0], col[0]), mix(p[1], col[1]), mix(p[2], col[2]), 255]),
    );
}

fn draw_line(img: &mut RgbaImage, a: [f32; 2], b: [f32; 2], col: [u8; 3], thick: i32) {
    let steps = (b[0] - a[0]).hypot(b[1] - a[1]).ceil().max(1.0) as i32;
    for s in 0..=steps {
        let t = s as f32 / steps as f32;
        let x = (a[0] + (b[0] - a[0]) * t).round() as i32;
        let y = (a[1] + (b[1] - a[1]) * t).round() as i32;
        for dy in -thick..=thick {
            for dx in -thick..=thick {
                blend_px(img, x + dx, y + dy, col, 1.0);
            }
        }
    }
}

fn draw_arrow(img: &mut RgbaImage, at: [f32; 2], dir: [f32; 2], len: f32, col: [u8; 3]) {
    let tip = [at[0] + dir[0] * len, at[1] + dir[1] * len];
    draw_line(img, at, tip, col, 1);
    let perp = [-dir[1], dir[0]];
    let back = len * 0.28;
    let left = [
        tip[0] - dir[0] * back + perp[0] * back * 0.65,
        tip[1] - dir[1] * back + perp[1] * back * 0.65,
    ];
    let right = [
        tip[0] - dir[0] * back - perp[0] * back * 0.65,
        tip[1] - dir[1] * back - perp[1] * back * 0.65,
    ];
    draw_line(img, tip, left, col, 1);
    draw_line(img, tip, right, col, 1);
}

fn draw_dot(img: &mut RgbaImage, at: [f32; 2], r: i32, col: [u8; 3]) {
    let (cx, cy) = (at[0].round() as i32, at[1].round() as i32);
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy <= r * r {
                blend_px(img, cx + dx, cy + dy, col, 1.0);
            }
        }
    }
}

fn draw_geometry_audit(bg: &RgbaImage, fields: &RoomFields, peek: &Peekaboo) -> RgbaImage {
    let mut img = bg.clone();
    let (w, h) = (fields.width, fields.height);
    for y in 0..h {
        for x in 0..w {
            let unreached = fields.unreached_mask.get(x, y);
            if unreached > 0.5 {
                blend_px(&mut img, x as i32, y as i32, [230, 50, 50], 0.34);
            }
            let relief = fields.relief.get(x, y);
            if relief > 0.12 {
                blend_px(&mut img, x as i32, y as i32, [50, 140, 255], relief * 0.45);
            }
            if fields.clutter_keep.get(x, y) < 0.5 && ((x + y) % 8 < 2) {
                blend_px(&mut img, x as i32, y as i32, [250, 220, 40], 0.65);
            }
        }
    }
    for rail in fields.anchors.rails() {
        draw_line(&mut img, rail.a, rail.b, [30, 240, 255], 1);
        let mid = rail.at(0.5);
        if rail.normal != [0.0, 0.0] {
            draw_arrow(&mut img, mid, rail.normal, 24.0, [40, 255, 90]);
        }
    }
    for c in &fields.anchors.corners {
        draw_dot(&mut img, c.at, 4, [255, 190, 30]);
    }
    for place in peek.places() {
        draw_dot(&mut img, place.at, 4, [255, 60, 230]);
        draw_arrow(&mut img, place.at, place.out, 28.0, [255, 80, 240]);
    }
    img
}

fn make_light_drive(frame: usize, dt: f64, trigger_at: Option<usize>) -> LightDrive<'static> {
    LightDrive {
        color: [1.0, 1.0, 1.0, 1.0],
        intensity: 1.0,
        audio: 0.25,
        raw_beat: if frame % 20 == 10 { 0.8 } else { 0.0 },
        respect_clutter: true,
        lamps: Default::default(),
        trigger: if trigger_at == Some(frame) { 1.0 } else { 0.0 },
        people: None,
        t: frame as f64 * dt,
        dt,
        real_dt: Some(dt),
    }
}

fn render_wonder<W: Wonder>(
    wonder: &mut W,
    fields: &RoomFields,
    frames: usize,
    dt: f64,
    trigger_at: Option<usize>,
) -> Rgba {
    let mut out = Rgba::new(FRAME_W, FRAME_H);
    for i in 0..frames {
        let drive = make_light_drive(i, dt, trigger_at);
        wonder.real_time(dt as f32);
        wonder.render(&mut out, fields, &drive);
    }
    out
}

fn measure_fx(label: &'static str, fx: &Rgba, fields: &RoomFields) -> FxMetric {
    let w = fx.width.min(fields.width);
    let h = fx.height.min(fields.height);
    let mut lit_px = 0u64;
    let mut unreached_lit_px = 0u64;
    for y in 0..h {
        for x in 0..w {
            let [_, _, _, a] = fx.get(x, y);
            if f32::from(a) > ALPHA_LIT_THRESHOLD {
                lit_px += 1;
                if fields.unreached_mask.get(x, y) >= 0.5 {
                    unreached_lit_px += 1;
                }
            }
        }
    }
    let unreached_bleed_pct = if lit_px > 0 {
        (unreached_lit_px as f64 * 100.0) / lit_px as f64
    } else {
        0.0
    };
    FxMetric {
        label,
        lit_px,
        unreached_lit_px,
        unreached_bleed_pct,
    }
}

fn side_by_side(before: &RgbaImage, after: &RgbaImage) -> RgbaImage {
    let bw = before.width();
    let aw = after.width();
    let h = before.height().max(after.height());
    let mut out = RgbaImage::from_pixel(bw + SEPARATOR_PX + aw, h, ImgRgba([18, 20, 26, 255]));
    for y in 0..before.height() {
        for x in 0..bw {
            out.put_pixel(x, y, *before.get_pixel(x, y));
        }
    }
    for y in 0..h {
        for x in 0..SEPARATOR_PX {
            out.put_pixel(bw + x, y, ImgRgba([220, 224, 232, 255]));
        }
    }
    let ox = bw + SEPARATOR_PX;
    for y in 0..after.height() {
        for x in 0..aw {
            out.put_pixel(ox + x, y, *after.get_pixel(x, y));
        }
    }
    out
}

fn maybe_write_before_after(
    before_dir: Option<&Path>,
    out_dir: &Path,
    name: &str,
    file: &str,
    after: &RgbaImage,
) -> Result<()> {
    let Some(dir) = before_dir else {
        return Ok(());
    };
    if !BEFORE_AFTER_FILES.contains(&file) {
        return Ok(());
    }
    let before_path = dir.join(format!("{name}_{file}.png"));
    if !before_path.is_file() {
        return Ok(());
    }
    let before = image::open(&before_path)
        .with_context(|| format!("opening {}", before_path.display()))?
        .to_rgba8();
    let combined = side_by_side(&before, after);
    let dest = out_dir.join(format!("{name}_before_after_{file}.png"));
    save(&combined, &dest)?;
    println!("  before_after: {}", dest.display());
    Ok(())
}

fn render_contact_sheet(panels: &[(&str, RgbaImage)]) -> RgbaImage {
    let cols = 4u32;
    let rows = (panels.len() as u32).div_ceil(cols);
    let gap = 6u32;
    let tw = 320u32;
    let th = 180u32;
    let cw = cols * tw + (cols + 1) * gap;
    let ch = rows * th + (rows + 1) * gap;
    let mut sheet = RgbaImage::from_pixel(cw, ch, ImgRgba([18, 20, 26, 255]));
    for (idx, (_, img)) in panels.iter().enumerate() {
        let col = (idx as u32) % cols;
        let row = (idx as u32) / cols;
        let ox = gap + col * (tw + gap);
        let oy = gap + row * (th + gap);
        for y in 0..th {
            let sy = y * img.height() / th;
            for x in 0..tw {
                let sx = x * img.width() / tw;
                sheet.put_pixel(ox + x, oy + y, *img.get_pixel(sx, sy));
            }
        }
    }
    sheet
}

fn save(img: &RgbaImage, path: &Path) -> Result<()> {
    img.save(path)
        .with_context(|| format!("saving {}", path.display()))
}

struct PanelSink<'a> {
    bg: &'a RgbaImage,
    fields: &'a RoomFields,
    name: &'a str,
    out_dir: &'a Path,
    before_dir: Option<&'a Path>,
    panels: Vec<(&'static str, RgbaImage)>,
    metrics: Vec<FxMetric>,
}

impl PanelSink<'_> {
    fn push(&mut self, label: &'static str, file: &str, fx: &Rgba) -> Result<()> {
        let m = measure_fx(label, fx, self.fields);
        println!(
            "  fx {label}: lit_px={} unreached_lit_px={} unreached_bleed_pct={:.2}%",
            m.lit_px, m.unreached_lit_px, m.unreached_bleed_pct
        );
        self.metrics.push(m);
        let img = composite_onto(self.bg, fx);
        save(
            &img,
            &self.out_dir.join(format!("{}_{file}.png", self.name)),
        )?;
        maybe_write_before_after(self.before_dir, self.out_dir, self.name, file, &img)?;
        self.panels.push((label, img));
        Ok(())
    }
}

fn render_wonder_panels(
    sink: &mut PanelSink<'_>,
    fields: &RoomFields,
    peek: &mut Peekaboo,
) -> Result<()> {
    sink.push(
        "peekaboo",
        "01_peekaboo",
        &render_wonder(peek, fields, 26, 0.08, Some(1)),
    )?;
    let mut lanterns = Lanterns::new(fields, SEED);
    sink.push(
        "lanterns",
        "02_lanterns",
        &render_wonder(&mut lanterns, fields, 25, 0.08, None),
    )?;
    let mut window = WindowLight::new(fields, SEED);
    sink.push(
        "window_light",
        "03_window_light",
        &render_wonder(&mut window, fields, 20, 0.1, Some(1)),
    )?;
    let mut frost = Frost::new(fields, SEED);
    sink.push(
        "frost",
        "04_frost",
        &render_wonder(&mut frost, fields, 120, 0.2, Some(10)),
    )?;
    let mut cobwebs = Cobwebs::new(fields, SEED);
    sink.push(
        "cobwebs",
        "05_cobwebs",
        &render_wonder(&mut cobwebs, fields, 100, 0.1, None),
    )?;
    let mut blueprint = Blueprint::new(fields, SEED);
    sink.push(
        "blueprint",
        "06_blueprint",
        &render_wonder(&mut blueprint, fields, 140, 0.1, None),
    )
}

fn render_nature_panels(
    sink: &mut PanelSink<'_>,
    fields: &RoomFields,
    nature_drive: &NatureDrive<'_>,
) -> Result<()> {
    let mut vines = ShadowVines::new(fields, u64::from(SEED));
    let mut buf = Rgba::new(FRAME_W, FRAME_H);
    for _ in 0..120 {
        vines.step(nature_drive, 0.08);
    }
    vines.render(&mut buf, [0.35, 1.0, 0.72, 1.0], nature_drive);
    sink.push("vines", "07_vines", &buf)?;

    let mut waterfall = Waterfall::new(fields, u64::from(SEED));
    let mut buf = Rgba::new(FRAME_W, FRAME_H);
    for _ in 0..80 {
        waterfall.step(nature_drive, 0.05);
    }
    waterfall.render(&mut buf, [0.38, 0.80, 1.0, 1.0], nature_drive);
    sink.push("waterfall", "09_waterfall", &buf)?;

    let mut snow = Snowfall::new(fields, u64::from(SEED));
    let mut buf = Rgba::new(FRAME_W, FRAME_H);
    for _ in 0..80 {
        snow.step(nature_drive, 0.08);
    }
    snow.render(&mut buf, [0.85, 0.93, 1.0, 1.0], nature_drive);
    sink.push("snowfall", "10_snowfall", &buf)?;

    let mut eyes = EyesInGaps::new(fields, u64::from(SEED));
    let mut buf = Rgba::new(FRAME_W, FRAME_H);
    for _ in 0..90 {
        eyes.render_default(&mut buf, nature_drive, 0.05);
    }
    sink.push("eyes_in_gaps", "11_eyes_in_gaps", &buf)?;

    let mut coral = CoralEdge::new(fields, u64::from(SEED));
    let mut buf = Rgba::new(FRAME_W, FRAME_H);
    for _ in 0..100 {
        coral.render_default(&mut buf, nature_drive, 0.06);
    }
    sink.push("coral_edge", "12_coral_edge", &buf)?;

    let mut slime = SlimeRoads::new(fields, u64::from(SEED));
    let mut buf = Rgba::new(FRAME_W, FRAME_H);
    for _ in 0..120 {
        slime.render_default(&mut buf, nature_drive, 0.06);
    }
    sink.push("slime_roads", "13_slime_roads", &buf)
}

fn render_extra_panels(
    sink: &mut PanelSink<'_>,
    fields: &RoomFields,
    nature_drive: &NatureDrive<'_>,
) -> Result<()> {
    let mut portals = ShadowPortals::new(fields, SEED);
    let mut buf = Rgba::new(FRAME_W, FRAME_H);
    for i in 0..60 {
        let drive = make_light_drive(i, 0.05, Some(1));
        portals.render(&mut buf, fields, &drive);
    }
    sink.push("portals", "08_portals", &buf)?;

    let mut kintsugi = Kintsugi::new(fields, SEED);
    let mut buf = Rgba::new(FRAME_W, FRAME_H);
    for i in 0..80 {
        let drive = make_light_drive(i, 0.06, Some(1));
        kintsugi.render(&mut buf, fields, &drive);
    }
    sink.push("kintsugi", "14_kintsugi", &buf)?;

    let mut fireflies = Fireflies::new(fields, u64::from(SEED));
    let mut buf = Rgba::new(FRAME_W, FRAME_H);
    for _ in 0..80 {
        fireflies.step(nature_drive, 0.06);
    }
    fireflies.render(&mut buf, [1.0, 0.86, 0.38, 1.0], nature_drive);
    sink.push("fireflies", "15_fireflies", &buf)?;

    let mut wind = WindTunnel::new(fields, u64::from(SEED));
    let wind_drive = NatureDrive {
        real_dt: Some(0.05),
        ..*nature_drive
    };
    let mut buf = Rgba::new(FRAME_W, FRAME_H);
    for _ in 0..60 {
        wind.render_default(&mut buf, &wind_drive, 0.05);
    }
    sink.push("wind_tunnel", "16_wind_tunnel", &buf)?;

    let mut topo = Topography::new(fields, SEED);
    let mut buf = Rgba::new(FRAME_W, FRAME_H);
    for i in 0..60 {
        let drive = make_light_drive(i, 0.05, Some(1));
        topo.render(&mut buf, fields, &drive);
    }
    sink.push("topography", "17_topography", &buf)
}

fn lit_px_for(metrics: &[FxMetric], label: &str) -> u64 {
    metrics
        .iter()
        .find(|m| m.label == label)
        .map_or(0, |m| m.lit_px)
}

fn audit_peekaboos(fields: &RoomFields, peek: &Peekaboo) {
    let fw = fields.width as f32;
    let fh = fields.height as f32;
    let mut bad = 0usize;
    for (i, p) in peek.places().iter().enumerate() {
        let in_bounds = p.at[0].is_finite()
            && p.at[1].is_finite()
            && p.at[0] >= 0.0
            && p.at[0] < fw
            && p.at[1] >= 0.0
            && p.at[1] < fh;
        let out_len = p.out[0].hypot(p.out[1]);
        let unit_ok = out_len.is_finite() && (out_len - 1.0).abs() <= 0.05;
        let in_unreached =
            in_bounds && fields.unreached_mask.get(p.at[0] as u32, p.at[1] as u32) >= 0.5;
        let ok = in_bounds && unit_ok && !in_unreached;
        if !ok {
            bad += 1;
        }
        println!(
            "  peek[{i}] at=({:.1},{:.1}) out=({:.2},{:.2}) len={out_len:.2} bounds={in_bounds} unreached={in_unreached} ok={ok}",
            p.at[0], p.at[1], p.out[0], p.out[1]
        );
    }
    println!(
        "  peekaboo_count={} peekaboo_bad={bad}",
        peek.places().len()
    );
}

fn process_scan(scan_dir: &Path, out_dir: &Path, before_dir: Option<&Path>) -> Result<()> {
    let name = scan_dir
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "scan".to_string());
    let scan = ScanData::load("projector-1", scan_dir)
        .map_err(|e| anyhow::anyhow!("loading {}: {e}", scan_dir.display()))?;
    let raw_fields = Arc::new(compute_room_fields(&scan, (FRAME_W, FRAME_H)));
    let fields = sure_only(&raw_fields, &scan.features);
    let bg = sample_photo_bg(&scan.photo, FRAME_W, FRAME_H);
    let people = Gray::new(FRAME_W, FRAME_H);
    let nature_drive = NatureDrive {
        audio: 0.2,
        beat: 0.2,
        raw_beat: 0.0,
        ..NatureDrive::quiet(&fields, &people, 1.0)
    };

    let mut peek = Peekaboo::new(&fields, SEED);
    println!(
        "=== {name} === features={} sure_rails={} peaks={} peek_places={}",
        scan.features.len(),
        fields.anchors.rails().count(),
        fields.anchors.peaks.len(),
        peek.places().len()
    );
    for (i, r) in fields.anchors.rails().enumerate() {
        println!(
            "  rail[{i}] a=({:.1},{:.1}) b=({:.1},{:.1}) n=({:.2},{:.2}) score={:.2} level={}",
            r.a[0],
            r.a[1],
            r.b[0],
            r.b[1],
            r.normal[0],
            r.normal[1],
            r.score,
            r.is_level()
        );
    }
    audit_peekaboos(&fields, &peek);

    let audit_img = draw_geometry_audit(&bg, &fields, &peek);
    save(
        &audit_img,
        &out_dir.join(format!("{name}_00_geometry_audit.png")),
    )?;

    let mut sink = PanelSink {
        bg: &bg,
        fields: &fields,
        name: &name,
        out_dir,
        before_dir,
        panels: Vec::new(),
        metrics: Vec::new(),
    };
    render_wonder_panels(&mut sink, &fields, &mut peek)?;
    render_extra_panels(&mut sink, &fields, &nature_drive)?;
    render_nature_panels(&mut sink, &fields, &nature_drive)?;
    sink.panels.sort_by_key(|(label, _)| panel_order(label));

    println!(
        "  summary {name}: peekaboo_count={} cobweb_lit_px={} coral_lit_px={} slime_lit_px={} waterfall_lit_px={}",
        peek.places().len(),
        lit_px_for(&sink.metrics, "cobwebs"),
        lit_px_for(&sink.metrics, "coral_edge"),
        lit_px_for(&sink.metrics, "slime_roads"),
        lit_px_for(&sink.metrics, "waterfall"),
    );

    let sheet = render_contact_sheet(&sink.panels);
    save(&sheet, &out_dir.join(format!("{name}_contact_sheet.png")))?;
    maybe_write_before_after(before_dir, out_dir, &name, "contact_sheet", &sheet)?;
    Ok(())
}

fn panel_order(label: &str) -> u8 {
    match label {
        "peekaboo" => 1,
        "lanterns" => 2,
        "window_light" => 3,
        "frost" => 4,
        "cobwebs" => 5,
        "blueprint" => 6,
        "vines" => 7,
        "portals" => 8,
        "waterfall" => 9,
        "snowfall" => 10,
        "eyes_in_gaps" => 11,
        "coral_edge" => 12,
        "slime_roads" => 13,
        "kintsugi" => 14,
        "fireflies" => 15,
        "wind_tunnel" => 16,
        "topography" => 17,
        _ => 99,
    }
}

fn main() -> Result<()> {
    let cli = parse_args()?;
    fs::create_dir_all(&cli.out_dir)
        .with_context(|| format!("creating {}", cli.out_dir.display()))?;
    let scans = list_scan_dirs(&cli.scans_dir)?;
    if scans.is_empty() {
        bail!(
            "no scan folders containing scan.toml found in {}",
            cli.scans_dir.display()
        );
    }
    for dir in &scans {
        process_scan(dir, &cli.out_dir, cli.before_dir.as_deref())?;
    }
    Ok(())
}
