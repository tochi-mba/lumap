//! Prints the scan bench's table (see `lumap_vision::scan_bench`): `cargo xtask scan-bench`.
#![allow(clippy::format_push_string)]
#![allow(clippy::print_stdout, clippy::print_stderr)]

use lumap_vision::graycode::{Axis, GrayCode, PatternFrame};
use lumap_vision::scan_bench::{
    self, guard, real, report, Film, Preset, Real, Report, Sizes, Table,
};
use lumap_vision::Rgba;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

const USAGE: &str = "\
Scans random drawn rooms whose sides are known, and prints how close the scan came.
The same numbers draw the same rooms, so run it before and after a change and compare.

cargo xtask scan-bench [ROOMS] [--first N] [--clean] [--full] [--each] [--threads N]
cargo xtask scan-bench --cameras NAMES [ROOMS] [--first N] [--without FAULTS] [--each] [--photos FOLDER] [--threads N]

- ROOMS: how many rooms to scan (40, or 10 with --cameras)
- --first N: the number of the first room (1)
- --each: print a table for every room as well
- --threads N: how many rooms to scan at once (4, or as many as the processor has)
- --write-baseline PATH: save the measured baseline TOML to PATH
- --check-baseline PATH: compare against PATH and fail on regressions past allowance

With one simple camera, small pictures:
- --clean: use a camera with no blur or noise, to see what the camera's faults cost
- --full: draw full-size pictures, a phone's 1280x720 and a 1920x1080 projector (slow)

With the cameras people really have, at their own size:
- --cameras NAMES: \"all\", or some of them with commas between";

/// What was asked for.
struct Asked {
    rooms: Option<u64>,
    first: u64,
    sizes: Sizes,
    clean: bool,
    each: bool,
    threads: usize,
    cameras: Vec<Preset>,
    without: Vec<String>,
    photos: Option<PathBuf>,
    write_baseline: Option<PathBuf>,
    check_baseline: Option<PathBuf>,
}

impl Asked {
    /// Reads the command line; the text is what was not understood.
    fn read(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut out = Self {
            rooms: None,
            first: 1,
            sizes: Sizes::SMALL,
            clean: false,
            each: false,
            threads: std::thread::available_parallelism().map_or(1, |n| n.get().min(4)),
            cameras: Vec::new(),
            without: Vec::new(),
            photos: None,
            write_baseline: None,
            check_baseline: None,
        };
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or_else(|| arg.clone());
            match arg.as_str() {
                "--full" => out.sizes = Sizes::FULL,
                "--each" => out.each = true,
                "--clean" => out.clean = true,
                "--first" => out.first = number(&value()?)?,
                "--threads" => out.threads = number(&value()?)?.clamp(1, 64) as usize,
                "--photos" => out.photos = Some(value()?.into()),
                "--cameras" => out.cameras = cameras(&value()?)?,
                "--without" => out.without = faults(&value()?)?,
                "--write-baseline" => out.write_baseline = Some(value()?.into()),
                "--check-baseline" => out.check_baseline = Some(value()?.into()),
                count => match number(count)? {
                    0 => return Err(arg),
                    n => out.rooms = Some(n),
                },
            }
        }
        // Each of these belongs to one of the two ways to run, and is not silently ignored.
        if out.cameras.is_empty() && !out.without.is_empty() {
            return Err("--without (it needs --cameras)".into());
        }
        if out.cameras.is_empty() && out.photos.is_some() {
            return Err("--photos (it needs --cameras)".into());
        }
        if !out.cameras.is_empty() && (out.clean || out.sizes != Sizes::SMALL) {
            return Err("--clean or --full together with --cameras".into());
        }
        Ok(out)
    }

    fn seeds(&self, usual: u64) -> Vec<u64> {
        let last = self.first.saturating_add(self.rooms.unwrap_or(usual) - 1);
        (self.first..=last).collect()
    }
}

fn number(text: &str) -> Result<u64, String> {
    text.parse().map_err(|_| text.to_owned())
}

fn cameras(names: &str) -> Result<Vec<Preset>, String> {
    if names == "all" {
        return Ok(Preset::ALL.to_vec());
    }
    names
        .split(',')
        .map(|name| Preset::named(name).ok_or_else(|| name.to_owned()))
        .collect()
}

fn faults(names: &str) -> Result<Vec<String>, String> {
    names
        .split(',')
        .map(|name| {
            let known = real::FAULTS.iter().any(|f| f.0 == name);
            known
                .then(|| name.to_owned())
                .ok_or_else(|| name.to_owned())
        })
        .collect()
}

fn usage() -> String {
    let names: Vec<&str> = Preset::ALL.iter().map(|p| p.name()).collect();
    let faults: Vec<String> = real::FAULTS
        .iter()
        .map(|(name, what)| format!("  - {name}: {what}"))
        .collect();
    format!(
        "{USAGE}\n  ({})\n- --photos FOLDER: also write three photos of the first room as each camera \
         takes them\n- --without FAULTS: leave some of these out, to see what they cost:\n{}",
        names.join(", "),
        faults.join("\n")
    )
}

/// Does `work` on every one of `jobs`, `threads` at once, and gives the results in their order.
fn all<J: Sync, T: Send>(jobs: &[J], threads: usize, work: impl Fn(&J) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let mut done: Vec<(usize, T)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.min(jobs.len()))
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(job) = jobs.get(i) else { break mine };
                        mine.push((i, work(job)));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| {
                w.join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    });
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

fn main() -> ExitCode {
    if std::env::args().skip(1).any(|a| a == "--help" || a == "-h") {
        println!("{}", usage());
        return ExitCode::SUCCESS;
    }
    let asked = match Asked::read(std::env::args().skip(1)) {
        Ok(asked) => asked,
        Err(what) => {
            eprintln!(
                "The scan bench does not understand \"{what}\".\n\n{}",
                usage()
            );
            return ExitCode::FAILURE;
        }
    };
    if asked.cameras.is_empty() {
        return match simple(&asked) {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::FAILURE,
            Err(why) => {
                eprintln!("The scan bench baseline failed: {why}");
                ExitCode::FAILURE
            }
        };
    }
    match real_cameras(&asked) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(why) => {
            eprintln!("The scan bench failed: {why}");
            ExitCode::FAILURE
        }
    }
}

/// Applies `--write-baseline` and `--check-baseline`. Returns `Ok(false)` on regression.
fn apply_baseline(asked: &Asked, current: &guard::Baseline) -> Result<bool, String> {
    if let Some(path) = &asked.write_baseline {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(path, current.to_toml()).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("wrote baseline to {}", path.display());
    }
    if let Some(path) = &asked.check_baseline {
        let text =
            std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let base = guard::Baseline::parse_toml(&text)?;
        let cmp = guard::compare(&base, current, &guard::Allowance::default());
        println!("{cmp}");
        return Ok(cmp.is_ok());
    }
    Ok(true)
}

/// The table of one simple camera.
fn simple(asked: &Asked) -> Result<bool, String> {
    let seeds = asked.seeds(40);
    let tables = all(&seeds, asked.threads, |&seed| {
        eprintln!("room {seed} (of {})", seeds.len());
        scan_bench::run([seed], asked.sizes, asked.clean)
    });
    let mut table = Table::default();
    for (seed, one) in seeds.iter().zip(tables) {
        if asked.each {
            println!("room {seed}: {one}\n");
        }
        table.join(one);
    }
    println!("{table}");
    let rooms = format!(
        "{} to {}",
        asked.first,
        seeds.last().unwrap_or(&asked.first)
    );
    apply_baseline(asked, &guard::Baseline::from_table(rooms, &table))
}

/// The table of the cameras people have.
fn real_cameras(asked: &Asked) -> Result<bool, String> {
    let projector = Sizes::FULL.projector;
    let camera = |preset: Preset, seed: u64| {
        asked.without.iter().fold(preset.camera(seed), |c, fault| {
            c.without(fault).unwrap_or(c)
        })
    };
    let seeds = asked.seeds(10);
    if let Some(folder) = &asked.photos {
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        for &preset in &asked.cameras {
            let real = camera(preset, asked.first);
            photograph(folder, preset.name(), asked.first, real, projector)
                .map_err(|e| e.to_string())?;
        }
    }
    let began = Instant::now();
    let jobs: Vec<(Preset, u64)> = asked
        .cameras
        .iter()
        .flat_map(|&preset| seeds.iter().map(move |&seed| (preset, seed)))
        .collect();
    let mut one_each = all(&jobs, asked.threads, |&(preset, seed)| {
        eprintln!("{} in room {seed}", preset.name());
        scan_bench::run_real(seed, camera(preset, seed), projector)
    })
    .into_iter();
    if asked.each {
        println!("{}", report::HEADING);
    }
    let mut reports = Vec::new();
    for &preset in &asked.cameras {
        let mut report = Report::default();
        for (seed, one) in seeds.iter().zip(one_each.by_ref()) {
            if asked.each {
                println!("{}", one.row(&format!("{seed} {}", preset.name())));
            }
            report.join(one);
        }
        reports.push((preset, report));
    }
    let mut rooms = format!(
        "{} to {}",
        asked.first,
        seeds.last().unwrap_or(&asked.first)
    );
    if !asked.without.is_empty() {
        rooms += &format!(" without {}", asked.without.join(" "));
    }
    let impossible: usize = reports.iter().map(|r| r.1.table.impossible).sum();
    if impossible > 0 {
        println!("{impossible} scans had a number that makes no possible room");
    }
    println!("{}", report::table(&rooms, &reports));
    eprintln!(
        "{} scans took {:.0} s, {} at once",
        jobs.len(),
        began.elapsed().as_secs_f64(),
        asked.threads
    );
    apply_baseline(asked, &guard::Baseline::from_reports(rooms, &reports))
}

/// Writes the white and the black photo of a room, and one of stripes 32 pixels wide.
fn photograph(
    folder: &Path,
    name: &str,
    seed: u64,
    camera: Real,
    projector: (u32, u32),
) -> std::io::Result<()> {
    let Some(room) = camera.room(seed, projector) else {
        return Ok(());
    };
    let mut film = Film::new(&room, camera);
    let code = GrayCode::new(projector.0, projector.1);
    for (i, frame) in code.frames().iter().enumerate() {
        let photo = film.color(frame, i as u64);
        let what = match frame {
            PatternFrame::White => "white",
            PatternFrame::Black => "black",
            PatternFrame::Bit {
                axis: Axis::X,
                bit: 4,
                inverted: false,
            } => "stripes",
            PatternFrame::Bit { axis: Axis::Y, .. } => break,
            PatternFrame::Bit { .. } => continue,
        };
        save(
            &folder.join(format!("{name}-room-{seed}-{what}.ppm")),
            &photo,
        )?;
    }
    Ok(())
}

/// Writes a picture in the plainest format there is, which needs no library.
fn save(path: &Path, photo: &Rgba) -> std::io::Result<()> {
    let mut bytes = format!("P6\n{} {}\n255\n", photo.width, photo.height).into_bytes();
    bytes.extend(
        photo
            .data
            .chunks_exact(4)
            .flat_map(|px| [px[0], px[1], px[2]]),
    );
    std::fs::File::create(path)?.write_all(&bytes)
}
