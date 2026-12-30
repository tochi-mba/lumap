//! Headless subcommands.

#![allow(clippy::print_stdout, clippy::print_stderr)]

use anyhow::{bail, Context};
use clap::Args;
use lumap_core::cli_speech::{
    format_validation_report, resolve_render_target, CliDiagnostic, DiagnosticLevel, RenderTarget,
};
use lumap_core::cues::{part_of, start_times};
use lumap_core::params::{ParamAddress, ParamPatch};
use lumap_core::private_parts::PrivateParts;
use lumap_core::project::widget::repair_widget_sources;
use lumap_core::project::{demo_project, Project, ProjectError, SourceKind};
use lumap_core::words::count;
use lumap_render::gpu::{GpuContext, GpuRenderer};
use lumap_render::scene::{Scene, DEFAULT_MESH_DENSITY};
use lumap_render::software;
use lumap_sources::SourceSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

/// How long `lumap render` waits for the widgets' files (photos, to-do and agenda files,
/// lyrics) before it draws without them.
const FILE_WAIT: Duration = Duration::from_secs(5);
/// How many times it polls again while files arrive: a folder is listed, then its photo is
/// decoded, then the photo after it is decoded ahead.
const FILE_ROUNDS: usize = 4;

/// Sizes in the `.ico`: the ones Explorer, the taskbar and the installer wizard ask for.
pub const ICON_SIZES: [u32; 5] = [16, 24, 32, 48, 256];

/// Arguments for `lumap render`.
#[derive(Debug, Args)]
pub struct RenderArgs {
    /// Project file.
    pub project: PathBuf,
    /// Output ids to render; defaults to every output.
    #[arg(long = "output", short = 'o')]
    pub outputs: Vec<String>,
    /// Destination: a `.png` file for a single output, otherwise a directory that receives
    /// `<output>.png` per output. Defaults to the current directory.
    #[arg(long)]
    pub out: Option<PathBuf>,
    /// Render size as `WxH`; defaults to the output's own size.
    #[arg(long, value_parser = parse_size)]
    pub size: Option<(u32, u32)>,
    /// Use the CPU reference renderer instead of the GPU.
    #[arg(long)]
    pub software: bool,
    /// Render the ambient scene (what the room shows between shows) instead of the show.
    /// Set `LUMAP_CLOCK_TIME=10:10:30` for a clock that does not move.
    #[arg(long)]
    pub ambient: bool,
    /// Render the show at this cue (1-based number, cue id, or name). Example: `--cue 3`.
    #[arg(long)]
    pub cue: Option<String>,
    /// Render the show at this time in seconds. Example: `--at 12.5`.
    #[arg(long)]
    pub at: Option<f64>,
}

/// Parses `1920x1080`.
pub fn parse_size(s: &str) -> Result<(u32, u32), String> {
    let (w, h) = s
        .split_once(['x', 'X'])
        .ok_or_else(|| format!("expected WxH, got {s:?}"))?;
    let w: u32 = w
        .trim()
        .parse()
        .map_err(|_| format!("bad width in {s:?}"))?;
    let h: u32 = h
        .trim()
        .parse()
        .map_err(|_| format!("bad height in {s:?}"))?;
    if w == 0 || h == 0 {
        return Err("size must be at least 1x1".into());
    }
    Ok((w, h))
}

fn load(path: &Path) -> anyhow::Result<Project> {
    Project::load(path).with_context(|| format!("loading {}", path.display()))
}

/// Opens `path` the way the editor does: what opening put right comes back, a sentence each.
fn load_repaired(path: &Path) -> anyhow::Result<(Project, Vec<String>)> {
    Project::load_repaired(path).with_context(|| format!("loading {}", path.display()))
}

/// Splits a parse or value error on `path` into `(location, safe_reason)` without quoting the
/// source line or any value that may hold a token.
fn unreadable_parts(text: &str, words: &str) -> (Option<(usize, usize)>, String) {
    use lumap_core::private_parts::{toml_place, toml_without_value};
    let text = repair_widget_sources(text);
    match toml::from_str::<toml::Table>(&text) {
        Err(why) => (toml_place(&text, &why), toml_without_value(why.message())),
        // It is TOML, but a value in it is not one a show can have. Opening reads a table, which
        // has lost its places, so the text is read again, and its place counts only when both
        // give the same reason for the same field. The oldest files (schema 0) had other fields,
        // so theirs can match and still be another fault's: they get no place.
        Ok(table) => {
            let same_fields = table
                .get("schema_version")
                .and_then(toml::Value::as_integer)
                .is_some_and(|version| version > 0);
            let again = toml::from_str::<Project>(&text).err();
            let at = again.filter(|_| same_fields).and_then(|mut why| {
                why.set_input(None);
                let safe = toml_without_value(&why.to_string());
                if safe == words || why.to_string() == words {
                    toml_place(&text, &why)
                } else {
                    None
                }
            });
            (at, toml_without_value(words))
        }
    }
}

/// `lumap validate`. What opening puts right (a number past its range, an id of yours under
/// the made show's prefix) is printed as a warning: the editor opens such a file and says the
/// same, so it does not fail validation on its own.
pub fn validate(path: &Path, as_json: bool) -> anyhow::Result<ExitCode> {
    let loading = || format!("loading {}", path.display());
    let text = std::fs::read_to_string(path).with_context(loading)?;
    let file_str = path.display().to_string();
    let (project, mut repaired) = match Project::from_toml_repaired(&text) {
        Err(ProjectError::Parse(words)) => {
            let (at, reason) = unreadable_parts(&text, &words);
            let diag = CliDiagnostic {
                file: file_str,
                line: at.and_then(|(l, _)| u32::try_from(l).ok()),
                column: at.and_then(|(_, c)| u32::try_from(c).ok()),
                level: DiagnosticLevel::Error,
                message: reason,
            };
            if as_json {
                let (out, code) = format_validation_report(&[diag], true);
                println!("{out}");
                return Ok(ExitCode::from(code));
            }
            bail!("{}", diag.format_text_line());
        }
        opened => opened.with_context(loading)?,
    };
    repaired.extend(files_elsewhere(&project));
    let mut diags: Vec<CliDiagnostic> = repaired
        .iter()
        .map(|sentence| CliDiagnostic {
            file: file_str.clone(),
            line: None,
            column: None,
            level: DiagnosticLevel::Warning,
            message: sentence.clone(),
        })
        .collect();
    let issues = project.validate();
    for issue in &issues {
        diags.push(CliDiagnostic {
            file: file_str.clone(),
            line: None,
            column: None,
            level: if issue.error {
                DiagnosticLevel::Error
            } else {
                DiagnosticLevel::Warning
            },
            message: issue.message.clone(),
        });
    }
    let exit_code = if as_json {
        let (report, exit_code) = format_validation_report(&diags, true);
        if !report.is_empty() {
            println!("{report}");
        }
        exit_code
    } else {
        for diag in &diags {
            let level = diag.level.as_str();
            let msg = lumap_core::cli_speech::sanitize_terminal_text(&diag.message, false);
            println!("{}: {level}: {msg}", diag.file);
        }
        let errors = issues.iter().filter(|i| i.error).count();
        println!(
            "{file_str}: {sources}, {outputs}, {surfaces}; {errors}, {warnings}",
            sources = count(project.sources.len(), "source"),
            outputs = count(project.outputs.len(), "output"),
            surfaces = count(project.surfaces.len(), "surface"),
            errors = count(errors, "error"),
            warnings = count(issues.len() - errors + repaired.len(), "warning")
        );
        u8::from(errors > 0)
    };
    Ok(ExitCode::from(exit_code))
}

/// A sentence for each file `project` names that lumap will not open, because it is on another
/// machine or no file at all. Only the names are read: nothing here looks for the files.
fn files_elsewhere(project: &Project) -> Vec<String> {
    let contents = project
        .sources
        .iter()
        .filter_map(|s| Some((format!("the content {:?}", s.id), s.kind.path()?)));
    let songs = project
        .soundtrack
        .tracks
        .iter()
        .map(|t| ("the music".to_string(), t.path.as_str()));
    let scans = project
        .outputs
        .iter()
        .filter_map(|o| Some((format!("the scan of {:?}", o.id), o.scan.as_deref()?)));
    contents
        .chain(songs)
        .chain(scans)
        .filter_map(|(what, path)| {
            let why = lumap_sources::local_path::remote(path)?.what();
            Some(format!(
                "{what} names {path:?}, which is {why}, so lumap does not open it"
            ))
        })
        .collect()
}

/// Whether both paths are one file on the disk.
fn one_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Refuses to write `target` when it is the show `from` itself and that file holds what lumap
/// never writes in a show: nothing else may have it.
fn refuse_to_lose(private: &PrivateParts, from: &Path, target: &Path) -> anyhow::Result<()> {
    if private.is_empty() || !one_file(from, target) {
        return Ok(());
    }
    let held: Vec<&str> = [
        (!private.tokens.is_empty(), "a smart home access token"),
        (
            !private.homes.is_empty(),
            "your Home Assistant's own address",
        ),
        (!private.safety_sources.is_empty(), "safety alert sources"),
    ]
    .into_iter()
    .filter_map(|(holds, what)| holds.then_some(what))
    .collect();
    bail!(
        "{} holds {}, which lumap no longer writes in a show, so writing over it would lose \
         that. Nothing was written. Give another file with --out, or open the show in lumap and \
         save it there: lumap keeps that on this computer first",
        from.display(),
        held.join(" and ")
    );
}

/// `lumap migrate`. It writes the file as the editor would open it, so each repair it writes
/// is said first.
pub fn migrate(path: &Path, out: Option<&Path>) -> anyhow::Result<ExitCode> {
    let (mut project, repaired) = load_repaired(path)?;
    let private = project.take_private();
    let target = out.unwrap_or(path);
    refuse_to_lose(&private, path, target)?;
    if let Some(lost) = lumap_session::state::newer_file::lost_by_saving_over(path) {
        if one_file(path, target) {
            bail!(
                "{} was made with a newer lumap; writing it here would drop {lost}. Give a file to \
                 write to with --out, or update lumap.",
                path.display()
            );
        }
        println!("This lumap does not know {lost}: the copy is without it.");
    }
    for sentence in repaired.into_iter().chain(private.left_out()) {
        println!("{sentence}");
    }
    save_over(&project, target, Some(path))?;
    println!(
        "wrote {} (schema {})",
        target.display(),
        lumap_core::project::SCHEMA_VERSION
    );
    Ok(ExitCode::SUCCESS)
}

/// Writes `project` to `target`, and keeps what a show's file there held before as an earlier
/// version. `from` is the file the show was read from: any other is another show's. A copy that
/// cannot be made is said and stops nothing.
fn save_over(project: &Project, target: &Path, from: Option<&Path>) -> anyhow::Result<()> {
    use lumap_session::versions::{one_file, Before, Store, NO_COPY};
    let writing = || format!("writing {}", target.display());
    if !target.is_file() {
        return project.save(target).with_context(writing);
    }
    // Its name and the rule's days are in local time.
    lumap_sources::live_input::localtime::wait_ready(Duration::from_secs(3));
    let arrives = from.is_none_or(|from| !one_file(from, target));
    let before = Before::read(target, &project.to_toml()?, arrives);
    let folder = Store::of(target).folder().to_path_buf();
    let made = before
        .keep_around(|| project.save(target).map_err(|e| e.to_string()))
        .map_err(anyhow::Error::msg)
        .with_context(writing)?;
    match made {
        // Nothing is, when the file held just this already.
        Ok(()) if folder.is_dir() => {
            println!("kept what it held before in {}", folder.display());
        }
        Ok(()) => {}
        Err(why) => println!("{NO_COPY} {why}"),
    }
    Ok(())
}

/// `lumap icon OUT`: the app icon, drawn by [`crate::theme::icon`], as a multi-size `.ico`.
pub fn icon(out: &Path) -> anyhow::Result<ExitCode> {
    use image::codecs::ico::{IcoEncoder, IcoFrame};
    let frames = ICON_SIZES
        .iter()
        .map(|&size| {
            IcoFrame::as_png(
                &crate::theme::icon(size),
                size,
                size,
                image::ExtendedColorType::Rgba8,
            )
            .with_context(|| format!("encoding the {size} px icon"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    let file = std::fs::File::create(out).with_context(|| format!("creating {}", out.display()))?;
    IcoEncoder::new(std::io::BufWriter::new(file))
        .encode_images(&frames)
        .with_context(|| format!("writing {}", out.display()))?;
    println!("wrote {} ({} sizes)", out.display(), frames.len());
    Ok(ExitCode::SUCCESS)
}

/// `lumap new`.
pub fn new_project(path: &Path, force: bool, look: Option<&str>) -> anyhow::Result<ExitCode> {
    if path.exists() && !force {
        bail!("{} exists; pass --force to overwrite", path.display());
    }
    let mut project = demo_project();
    if let Some(name) = look {
        let look = lumap_core::looks::find(name)
            .with_context(|| format!("no look called {name:?}; `lumap looks` lists them"))?;
        let surfaces: Vec<String> = project.surfaces.iter().map(|s| s.id.clone()).collect();
        for s in &surfaces {
            look.apply(&mut project, s);
        }
    }
    save_over(&project, path, None)?;
    println!("wrote {}", path.display());
    Ok(ExitCode::SUCCESS)
}

/// `lumap looks`: every built-in look with its category and blurb.
#[allow(clippy::unnecessary_wraps)]
pub fn list_looks() -> anyhow::Result<ExitCode> {
    for look in lumap_core::looks::LOOKS {
        println!(
            "{:<18} {:<8} {}",
            look.name,
            look.category().label(),
            look.blurb
        );
    }
    Ok(ExitCode::SUCCESS)
}

/// Where one rendered output goes.
pub fn output_path(out: Option<&Path>, output_id: &str, single: bool) -> PathBuf {
    match out {
        Some(p) if single && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) => {
            p.to_path_buf()
        }
        Some(dir) => dir.join(format!("{output_id}.png")),
        None => PathBuf::from(format!("{output_id}.png")),
    }
}

/// `lumap render`.
pub fn render(args: &RenderArgs) -> anyhow::Result<ExitCode> {
    let project = load(&args.project)?;
    let base_dir = lumap_sources::local_path::show_folder(Some(args.project.as_path()));
    let here = lumap_session::consents::default_dir();
    for why in only_allowed_cameras(&project, here.as_deref()) {
        eprintln!("warning: {why}");
    }
    render_project(project, &base_dir, args)
}

/// Lets a render call only the camera addresses this computer keeps a yes to in its settings
/// folder `here`, as the app does: a render has nobody to ask. Comes back with a sentence for
/// each camera content that is not opened for want of one.
fn only_allowed_cameras(project: &Project, here: Option<&Path>) -> Vec<String> {
    use lumap_sources::live_input::camera::{
        allow_only, backend, kept_places, refusal, refused, WAITING_FOR_YOU,
    };
    let answers = here.map(|dir| lumap_session::this_computer::ThisComputer::load(dir).0);
    let scope = backend().scope();
    let answers = answers.unwrap_or_default();
    refused(scope, &answers.addresses_refused);
    allow_only(scope, &answers.addresses);
    kept_places(scope, &answers.camera_passwords);
    let mut out = Vec::new();
    for source in &project.sources {
        let SourceKind::Camera { device } = &source.kind else {
            continue;
        };
        let device = if device.is_empty() {
            project.camera.main_camera()
        } else {
            device.clone()
        };
        if refusal(scope, &device).as_deref() == Some(WAITING_FOR_YOU) {
            out.push(format!(
                "the camera content {:?} was not opened, because nobody at this computer has \
                 allowed its address. Open the show in lumap and answer its question, then \
                 render again",
                source.id
            ));
        }
    }
    out
}

/// Polls `sources` again while the widgets' files arrive, for up to [`FILE_WAIT`], so a Photo
/// frame or a file-fed widget is drawn with its photo or file rather than its placeholder.
fn wait_for_widget_files(sources: &mut SourceSet) {
    let deadline = Instant::now() + FILE_WAIT;
    // The loader's count when `sources` was last polled: a load that lands before the first
    // count is read is still drawn, since the first round always polls.
    let mut polled_at = None;
    for _ in 0..FILE_ROUNDS {
        let left = deadline.saturating_duration_since(Instant::now());
        let idle = lumap_sources::widget::wait_for_files(left);
        let changes = lumap_sources::widget::file_changes();
        if polled_at == Some(changes) {
            break;
        }
        sources.poll();
        polled_at = Some(changes);
        if !idle {
            eprintln!("warning: a widget's files are still being read; drawing without them");
            break;
        }
    }
}

/// Applies the look left by prior cues in the same part (matching `put_cues_at` in `lumap-session`)
/// followed by the cue at `index`, so `lumap render --cue` and `--at` draw that state.
fn apply_cue_for_render(project: &mut Project, index: usize) {
    let before = index.checked_sub(1);
    let part = before.and_then(|i| part_of(&project.cues, i));
    let start = part.or(before).unwrap_or(index);
    let patches: Vec<ParamPatch> = project.cues[start..=index]
        .iter()
        .flat_map(|cue| cue.values.clone())
        .filter_map(|(addr, value)| {
            ParamAddress::parse(&addr)
                .ok()
                .map(|address| ParamPatch { address, value })
        })
        .collect();
    for patch in patches {
        let _ = project.apply_patch(&patch);
    }
}

/// `lumap render` of a loaded project whose relative paths start at `base_dir`.
fn render_project(
    mut project: Project,
    base_dir: &Path,
    args: &RenderArgs,
) -> anyhow::Result<ExitCode> {
    if !project.is_valid() {
        for issue in project.validate().iter().filter(|i| i.error) {
            eprintln!("{issue}");
        }
        bail!("project has errors; run `lumap validate`");
    }
    let target = resolve_render_target(&project.cues, args.cue.as_deref(), args.at, args.ambient)
        .map_err(anyhow::Error::msg)?;
    match target {
        RenderTarget::Ambient => {
            if !project.ambient_drawable() {
                bail!("the ambient scene has nothing to show: no piece on a surface that exists");
            }
            project = project.with_ambient(1.0);
        }
        RenderTarget::CueIndex(index) => apply_cue_for_render(&mut project, index),
        RenderTarget::AtSeconds(secs) => {
            let times = start_times(&project.cues);
            if !project.cues.is_empty() {
                let index = times.iter().rposition(|start| *start <= secs).unwrap_or(0);
                apply_cue_for_render(&mut project, index);
            }
        }
        RenderTarget::ShowStart => {}
    }
    let (mut sources, errors) = SourceSet::open(&project, base_dir);
    for e in &errors {
        eprintln!("warning: {e}");
    }
    // Room views draw through the scans beside the show.
    let (scans, warnings) = lumap_session::room_scan::load_scans(&project, base_dir);
    for w in &warnings {
        eprintln!("warning: {w}");
    }
    lumap_session::room_scan::attach(&project, &scans, &mut sources);
    // Hand the project to its sources, as the editor's frame does before it draws: a solid's
    // soft light, a Last Light or a Borrow a Colour piece reads its settings from the project
    // here, and would otherwise draw as a plain flat colour.
    sources.sync(&project);
    lumap_sources::live_input::localtime::wait_ready(FILE_WAIT);
    sources.poll();
    wait_for_widget_files(&mut sources);

    let ids: Vec<String> = if args.outputs.is_empty() {
        project.outputs.iter().map(|o| o.id.clone()).collect()
    } else {
        for id in &args.outputs {
            if project.output(id).is_none() {
                bail!("unknown output {id:?}");
            }
        }
        args.outputs.clone()
    };
    if ids.is_empty() {
        bail!("project has no outputs");
    }
    let mut gpu = if args.software {
        None
    } else {
        match GpuContext::headless() {
            Ok(ctx) => Some(GpuRenderer::new(ctx.device, ctx.queue)),
            Err(e) => {
                eprintln!("warning: {e}; falling back to the software renderer");
                None
            }
        }
    };
    let single = ids.len() == 1;
    for id in &ids {
        let scene = Scene::build(&project, id, &sources, DEFAULT_MESH_DENSITY)?;
        let (w, h) = args.size.unwrap_or((scene.width, scene.height));
        let image = match gpu.as_mut() {
            Some(g) => g.render_to_image(&scene, w, h)?,
            None => software::render_at(&scene, w, h),
        };
        let path = output_path(args.out.as_deref(), id, single);
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        image
            .save(&path)
            .with_context(|| format!("writing {}", path.display()))?;
        // The GPU holds a size over its texture limit to that limit: say what was written.
        println!(
            "wrote {} ({}x{}, {})",
            path.display(),
            image.width(),
            image.height(),
            if gpu.is_some() { "gpu" } else { "software" }
        );
    }
    Ok(ExitCode::SUCCESS)
}

/// `lumap crop-recording VIDEO SHOW`: a copy of a recording of the show cut to where its
/// projectors show, at the video's own shape, as recordings are made now. Written beside it
/// as `<name> - cropped.mp4`; the recording itself is left as it is.
pub fn crop_recording(video: &Path, show: &Path, force: bool) -> anyhow::Result<ExitCode> {
    use lumap_sources::record::{crop, Ffmpeg};
    let project = load(show)?;
    let base = lumap_sources::local_path::show_folder(Some(show));
    let mut lit = Vec::new();
    for o in &project.outputs {
        let Some(scan) = &o.scan else { continue };
        let folder = lumap_sources::resolve(scan, &base);
        let data = crate::editor::scan::ScanData::load(&o.id, &folder)
            .map_err(|e| anyhow::anyhow!("reading the scan in {}: {e}", folder.display()))?;
        lit.extend(crate::editor::scan::surface::shown(
            &data,
            &project.surfaces,
        ));
    }
    if lit.is_empty() {
        bail!(
            "{} has no scan that shows where its projectors light",
            show.display()
        );
    }
    let Some(area) = crop::around(&lit) else {
        println!("the projection fills the picture already: nothing to cut");
        return Ok(ExitCode::SUCCESS);
    };
    let tools = lumap_sources::video::Tools::from_env();
    // Absolute, so a video named `-x.mp4` is a file to ffprobe and ffmpeg, never an option.
    let video = &std::path::absolute(video).unwrap_or_else(|_| video.to_path_buf());
    let probe = std::process::Command::new(&tools.ffprobe)
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries"])
        .args(["stream=width,height", "-of", "csv=p=0:s=x"])
        .args(lumap_sources::local_path::ONLY_FILES)
        .arg(video)
        .output()
        .with_context(|| format!("running {}", tools.ffprobe.display()))?;
    let size = parse_size(String::from_utf8_lossy(&probe.stdout).trim())
        .map_err(|e| anyhow::anyhow!("{}: not a video ({e})", video.display()))?;
    let (x, y, w, h) = crop::pixels(area, size);
    let stem = video
        .file_stem()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let out = video.with_file_name(format!("{stem} - cropped.mp4"));
    if out.exists() && !force {
        bail!(
            "{} is there already (--force to write it again)",
            out.display()
        );
    }
    let codec = Ffmpeg::new(tools.clone())
        .codec()
        .map_err(anyhow::Error::msg)?;
    let status = std::process::Command::new(&tools.ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-y"])
        .args(lumap_sources::local_path::ONLY_FILES)
        .arg("-i")
        .arg(video)
        .args([
            "-vf",
            &format!("crop={w}:{h}:{x}:{y}"),
            "-c:v",
            codec.name(),
        ])
        .args(codec.quality((w, h)))
        .args([
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "copy",
            "-movflags",
            "+faststart",
        ])
        .arg(&out)
        .status()
        .with_context(|| format!("running {}", tools.ffmpeg.display()))?;
    if !status.success() {
        bail!("ffmpeg could not write {}", out.display());
    }
    println!("wrote {} ({w}x{h} of {}x{})", out.display(), size.0, size.1);
    Ok(ExitCode::SUCCESS)
}

/// `lumap export-mapping`: exports projector calibration, surfaces and companion scans from a show.
pub fn export_mapping(
    project: &Path,
    out: &Path,
    name: Option<&str>,
    note: Option<&str>,
    no_scans: bool,
) -> anyhow::Result<ExitCode> {
    let p = load(project)?;
    let label = name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map_or_else(|| p.name.clone(), str::to_string);
    let saved = crate::mappings::export_to(
        &p,
        Some(project),
        out,
        &label,
        note.unwrap_or(""),
        !no_scans,
    )
    .map_err(anyhow::Error::msg)?;
    println!(
        "exported {} ({projectors}, {surfaces}{})",
        saved.path.display(),
        if saved.has_scan { " + scan" } else { "" },
        projectors = count(saved.outputs, "projector"),
        surfaces = count(saved.surfaces, "surface")
    );
    Ok(ExitCode::SUCCESS)
}

/// `lumap import-mapping`: applies a `.lumap-map.toml` room mapping onto a show file while
/// preserving existing content assignments by surface id.
pub fn import_mapping(
    project: &Path,
    mapping: &Path,
    out: Option<&Path>,
) -> anyhow::Result<ExitCode> {
    let mut p = load(project)?;
    let target = out.unwrap_or(project);
    // Before anything is copied beside the show.
    let private = p.take_private();
    refuse_to_lose(&private, project, target)?;
    let (m, rep) = crate::mappings::apply_to_project(&mut p, Some(target), mapping)
        .map_err(anyhow::Error::msg)?;
    save_over(&p, target, Some(project))?;
    for sentence in private.left_out() {
        println!("{sentence}");
    }
    println!(
        "applied \"{}\" to {} ({projectors}, {surfaces}, {} preserved, {scans})",
        m.name,
        target.display(),
        rep.preserved_sources,
        projectors = count(rep.outputs, "projector"),
        surfaces = count(rep.surfaces, "surface"),
        scans = count(rep.scans, "scan")
    );
    Ok(ExitCode::SUCCESS)
}

/// `lumap mappings`: lists saved room spots in the user library.
pub fn list_mappings() -> ExitCode {
    let Some(dir) = crate::mappings::mappings_dir() else {
        println!("no mappings directory available");
        return ExitCode::SUCCESS;
    };
    let list = crate::mappings::list_in(&dir);
    if list.is_empty() {
        println!("no saved room spots in {}", dir.display());
    } else {
        for m in list {
            let scan_tag = if m.has_scan { " + scan" } else { "" };
            let note_tag = if m.note.is_empty() {
                String::new()
            } else {
                format!(" - {}", m.note)
            };
            println!(
                "{}  {} ({}p · {}s{scan_tag}){note_tag}",
                m.slug, m.name, m.outputs, m.surfaces
            );
        }
    }
    ExitCode::SUCCESS
}

pub use lumap_session::stage_kit::{write_baked_warp_kit, write_stage_kit};

/// `lumap export-stage`: writes `stage.json` and `stage_template.png` for a game engine, plus
/// optional baked warp PNGs, blend masks, and `LumapBakedWarp.shader` when `baked_warp` is true,
/// or the whole Complete Game Kit (baked warps and every engine starter pack) when `complete`.
pub fn export_stage(
    project_path: &Path,
    out: &Path,
    baked_warp: bool,
    complete: bool,
) -> anyhow::Result<ExitCode> {
    let project = load(project_path)?;
    if complete {
        let kit = lumap_core::game::build_stage_kit(&project);
        let report = lumap_session::stage_kit::write_game_kit(
            &project,
            &kit,
            out,
            lumap_session::stage_kit::KitPacks::ALL,
        )?;
        println!(
            "exported the complete game kit to {} ({files}, {warps}, {}x{})",
            out.display(),
            kit.canvas_width,
            kit.canvas_height,
            files = count(report.files.len(), "file"),
            warps = count(report.baked_outputs, "projector warp")
        );
        return Ok(ExitCode::SUCCESS);
    }
    let kit = write_stage_kit(&project, out)?;
    if baked_warp {
        let manifest = write_baked_warp_kit(&project, out)?;
        println!(
            "exported baked warp maps for {outputs} to {}",
            out.display(),
            outputs = count(manifest.outputs.len(), "output")
        );
    }
    println!(
        "exported stage kit to {} ({}x{}, {surfaces}, spout {:?}, osc port {})",
        out.display(),
        kit.canvas_width,
        kit.canvas_height,
        kit.spout_sender,
        kit.osc_port,
        surfaces = count(kit.surfaces.len(), "surface")
    );
    Ok(ExitCode::SUCCESS)
}

pub use crate::cli_assistant::{assistant, AssistantArgs};

#[cfg(test)]
#[path = "cli_mcp_tests.rs"]
#[allow(clippy::unwrap_used)]
mod cli_mcp_tests;

/// `lumap mcp-companion`: bridges stdio MCP JSON-RPC 2.0 to a running lumap Remote HTTP server.
///
/// `profile` picks the tools: `companion` (default), `show` or `studio`.
pub fn mcp_companion(remote: &str, token: Option<&str>, profile: &str) -> anyhow::Result<ExitCode> {
    let profile = lumap_control::mcp::McpProfile::parse(profile).map_err(anyhow::Error::msg)?;
    let env_token = token
        .map(str::to_string)
        .or_else(|| std::env::var("LUMAP_REMOTE_TOKEN").ok());
    lumap_control::mcp::bridge_stdio_to_remote_with_profile(
        std::io::stdin().lock(),
        std::io::stdout().lock(),
        remote,
        env_token.as_deref(),
        profile,
    )
    .with_context(|| format!("bridging MCP stdio to {remote}"))?;
    Ok(ExitCode::SUCCESS)
}
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn size_parsing() {
        assert_eq!(parse_size("1920x1080").unwrap(), (1920, 1080));
        assert_eq!(parse_size(" 8 X 4 ").unwrap(), (8, 4));
        assert!(parse_size("1920").is_err());
        assert!(parse_size("ax2").is_err());
        assert!(parse_size("2xb").is_err());
        assert!(parse_size("0x2").is_err());
    }

    #[test]
    fn a_render_calls_no_camera_this_computer_has_not_allowed() {
        use lumap_core::project::Source;
        use lumap_session::this_computer::ThisComputer;
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = format!("http://{}/snap", listener.local_addr().unwrap());
        let camera = |id: &str, device: &str| Source {
            id: id.into(),
            kind: SourceKind::Camera {
                device: device.into(),
            },
        };
        let mut project = demo_project();
        project.sources.push(camera("sent", &address));
        let here = tempfile::tempdir().unwrap();
        let said = only_allowed_cameras(&project, Some(here.path()));
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("\"sent\""), "{said:?}");
        // A camera starts when its content is asked for a picture, not before.
        let (mut sources, _) = SourceSet::open(&project, here.path());
        for _ in 0..40 {
            sources.poll();
            std::thread::sleep(Duration::from_millis(25));
            assert!(
                listener.accept().is_err(),
                "the render called the show's address"
            );
        }
        drop(sources);
        // The yes given in the app counts here too.
        let calls = lumap_sources::live_input::camera::addresses_of(&address).unwrap();
        ThisComputer::change(here.path(), |c| c.addresses.extend(calls)).unwrap();
        // The gate is this whole program's, and a test beside this one may set it in between.
        assert!((0..100).any(|_| only_allowed_cameras(&project, Some(here.path())).is_empty()));
        // And with it the same asking does reach the address, so the silence above was the gate's.
        let (mut sources, _) = SourceSet::open(&project, here.path());
        let end = Instant::now() + Duration::from_secs(20);
        while listener.accept().is_err() {
            assert!(Instant::now() < end, "an allowed camera was never called");
            only_allowed_cameras(&project, Some(here.path()));
            sources.poll();
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    #[test]
    fn validating_a_show_says_which_files_are_on_another_machine() {
        use lumap_core::project::Source;
        let image = |id: &str, path: &str| Source {
            id: id.into(),
            kind: SourceKind::Image { path: path.into() },
        };
        let mut project = demo_project();
        assert_eq!(files_elsewhere(&project), Vec::<String>::new());
        project.sources.push(image("near", "clips/a.png"));
        project
            .sources
            .push(image("climbs", "//./C:/../UNC/203.0.113.9/x/a.png"));
        project
            .soundtrack
            .tracks
            .push(lumap_core::soundtrack::Track {
                path: "\\\\203.0.113.9\\x\\a.mp3".into(),
                title: String::new(),
                seconds: 1.0,
            });
        project.outputs[0].scan = Some("//203.0.113.9/x/wall.scan".into());
        let said = files_elsewhere(&project);
        assert_eq!(said.len(), 3, "{said:?}");
        for (sentence, what) in said.iter().zip(["\"climbs\"", "the music", "the scan of"]) {
            assert!(sentence.contains(what), "{sentence}");
            assert!(
                sentence.contains("not a file on this computer"),
                "{sentence}"
            );
        }
        // They are warnings: the show opens, without those files.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sent.lumap.toml");
        project.save(&path).unwrap();
        let ended = validate(&path, false).unwrap();
        assert_eq!(format!("{ended:?}"), format!("{:?}", ExitCode::SUCCESS));
        // Nor do the pictures made for a game engine from it need them.
        export_stage(&path, &dir.path().join("kit"), false, false).unwrap();
    }

    #[test]
    fn a_render_waits_for_a_photo_frames_photo() {
        use lumap_core::project::{Source, WidgetConfig, WidgetKind};
        let dir = tempfile::tempdir().unwrap();
        let photos = dir.path().join("photos");
        std::fs::create_dir_all(&photos).unwrap();
        image::RgbImage::from_pixel(64, 48, image::Rgb([0, 255, 0]))
            .save(photos.join("green.png"))
            .unwrap();
        let mut project = demo_project();
        project.sources.push(Source {
            id: "frame".into(),
            kind: SourceKind::Widget(WidgetConfig {
                path: photos.to_string_lossy().into_owned(),
                ..WidgetConfig::preset(WidgetKind::PhotoFrame)
            }),
        });
        project.surfaces[0].source = "frame".into();
        let output = project.surfaces[0].output.clone();
        let out = dir.path().join("frame.png");
        let args = RenderArgs {
            project: dir.path().join("show.lumap.toml"),
            outputs: vec![output],
            out: Some(out.clone()),
            at: None,
            cue: None,
            size: Some((320, 180)),
            software: true,
            ambient: false,
        };
        render_project(project, dir.path(), &args).unwrap();
        let img = image::open(&out).unwrap().to_rgb8();
        let green = img
            .pixels()
            .filter(|p| {
                let [r, g, b] = p.0.map(i32::from);
                g > r + 80 && g > b + 80
            })
            .count();
        assert!(
            green > 100,
            "the photo is drawn, not the placeholder: {green} green pixels"
        );
    }

    #[test]
    fn output_paths() {
        assert_eq!(output_path(None, "left", true), PathBuf::from("left.png"));
        assert_eq!(
            output_path(Some(Path::new("frame.png")), "left", true),
            PathBuf::from("frame.png")
        );
        assert_eq!(
            output_path(Some(Path::new("frame.PNG")), "left", true),
            PathBuf::from("frame.PNG")
        );
        assert_eq!(
            output_path(Some(Path::new("frame.png")), "left", false),
            PathBuf::from("frame.png/left.png")
        );
        assert_eq!(
            output_path(Some(Path::new("dir")), "left", true),
            PathBuf::from("dir/left.png")
        );
    }
}
