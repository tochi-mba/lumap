//! Headless subcommands.

#![allow(clippy::print_stdout, clippy::print_stderr)]

use anyhow::{bail, Context};
use clap::Args;
use lumap_core::project::{demo_project, Project};
use lumap_render::gpu::{GpuContext, GpuRenderer};
use lumap_render::scene::{Scene, DEFAULT_MESH_DENSITY};
use lumap_render::software;
use lumap_sources::SourceSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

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

/// `lumap validate`.
pub fn validate(path: &Path) -> anyhow::Result<ExitCode> {
    let project = load(path)?;
    let issues = project.validate();
    for issue in &issues {
        println!("{issue}");
    }
    let errors = issues.iter().filter(|i| i.error).count();
    println!(
        "{}: {} source(s), {} output(s), {} surface(s); {} error(s), {} warning(s)",
        path.display(),
        project.sources.len(),
        project.outputs.len(),
        project.surfaces.len(),
        errors,
        issues.len() - errors
    );
    Ok(if errors == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

/// `lumap migrate`.
pub fn migrate(path: &Path, out: Option<&Path>) -> anyhow::Result<ExitCode> {
    let project = load(path)?;
    let target = out.unwrap_or(path);
    project
        .save(target)
        .with_context(|| format!("writing {}", target.display()))?;
    println!(
        "wrote {} (schema {})",
        target.display(),
        lumap_core::project::SCHEMA_VERSION
    );
    Ok(ExitCode::SUCCESS)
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
    project
        .save(path)
        .with_context(|| format!("writing {}", path.display()))?;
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
    let mut project = load(&args.project)?;
    if !project.is_valid() {
        for issue in project.validate().iter().filter(|i| i.error) {
            eprintln!("{issue}");
        }
        bail!("project has errors; run `lumap validate`");
    }
    if args.ambient {
        if !project.ambient_drawable() {
            bail!("the ambient scene has nothing to show: no piece on a surface that exists");
        }
        project = project.with_ambient(1.0);
    }
    let base_dir = args.project.parent().unwrap_or(Path::new("."));
    let (mut sources, errors) = SourceSet::open(&project, base_dir);
    for e in &errors {
        eprintln!("warning: {e}");
    }
    // Room views draw through the scans beside the show.
    let (scans, warnings) = lumap_render::room::load_scans(&project, base_dir);
    for w in &warnings {
        eprintln!("warning: {w}");
    }
    lumap_render::room::attach(&project, &scans, &mut sources);
    sources.poll();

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
        println!(
            "wrote {} ({w}x{h}, {})",
            path.display(),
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
    let base = show.parent().unwrap_or(Path::new("."));
    let mut lit = Vec::new();
    for o in &project.outputs {
        let Some(scan) = &o.scan else { continue };
        let folder = lumap_sources::resolve(scan, base);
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
    let probe = std::process::Command::new(&tools.ffprobe)
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries"])
        .args(["stream=width,height", "-of", "csv=p=0:s=x"])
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
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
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
        "exported {} ({} projector(s), {} surface(s){})",
        saved.path.display(),
        saved.outputs,
        saved.surfaces,
        if saved.has_scan { " + scan" } else { "" }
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
    let (m, rep) = crate::mappings::apply_to_project(&mut p, Some(target), mapping)
        .map_err(anyhow::Error::msg)?;
    p.save(target)
        .with_context(|| format!("writing {}", target.display()))?;
    println!(
        "applied \"{}\" to {} ({} projector(s), {} surface(s), {} preserved, {} scan(s))",
        m.name,
        target.display(),
        rep.outputs,
        rep.surfaces,
        rep.preserved_sources,
        rep.scans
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
                format!(" — {}", m.note)
            };
            println!(
                "{}  {} ({}p · {}s{scan_tag}){note_tag}",
                m.slug, m.name, m.outputs, m.surfaces
            );
        }
    }
    ExitCode::SUCCESS
}

/// Writes `stage.json` and `stage_template.png` for `project` into `dir`.
pub fn write_stage_kit(
    project: &Project,
    dir: &Path,
) -> anyhow::Result<lumap_core::game::StageKit> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let kit = lumap_core::game::build_stage_kit(project);
    let json = kit
        .to_json_pretty()
        .context("serialising stage.json for game stage kit")?;
    let json_path = dir.join("stage.json");
    std::fs::write(&json_path, json).with_context(|| format!("writing {}", json_path.display()))?;

    let (w, h, rgba) = lumap_core::game::render_stage_template_rgba(&kit);
    let img = image::RgbaImage::from_raw(w, h, rgba)
        .context("building stage_template.png image buffer")?;
    let png_path = dir.join("stage_template.png");
    img.save(&png_path)
        .with_context(|| format!("writing {}", png_path.display()))?;
    Ok(kit)
}

/// `lumap export-stage`: writes `stage.json` and `stage_template.png` for a game engine, plus
/// optional baked warp PNGs, blend masks, and `LumapBakedWarp.shader` when `baked_warp` is true.
pub fn export_stage(project_path: &Path, out: &Path, baked_warp: bool) -> anyhow::Result<ExitCode> {
    let project = load(project_path)?;
    let kit = write_stage_kit(&project, out)?;
    if baked_warp {
        let manifest = write_baked_warp_kit(&project, out)?;
        println!(
            "exported baked warp maps for {} output(s) to {}",
            manifest.outputs.len(),
            out.display(),
        );
    }
    println!(
        "exported stage kit to {} ({}x{}, {} surface(s), spout {:?}, osc port {})",
        out.display(),
        kit.canvas_width,
        kit.canvas_height,
        kit.surfaces.len(),
        kit.spout_sender,
        kit.osc_port,
    );
    Ok(ExitCode::SUCCESS)
}

/// Writes `baked_warp.json`, per-output `warp_<id>.png` / `blend_<id>.png`, and
/// `LumapBakedWarp.shader` into `dir`.
pub fn write_baked_warp_kit(
    project: &Project,
    dir: &Path,
) -> anyhow::Result<lumap_core::game_warp::BakedWarpManifest> {
    use lumap_core::game_warp::{
        build_baked_warp_manifest, render_edge_blend_mask_l8, render_uv_displacement_rgba,
        UNITY_BAKED_WARP_SHADER,
    };
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let manifest = build_baked_warp_manifest(project);
    let manifest_path = dir.join("baked_warp.json");
    let json = serde_json::to_string_pretty(&manifest).context("serialising baked_warp.json")?;
    std::fs::write(&manifest_path, json)
        .with_context(|| format!("writing {}", manifest_path.display()))?;
    let shader_path = dir.join("LumapBakedWarp.shader");
    std::fs::write(&shader_path, UNITY_BAKED_WARP_SHADER)
        .with_context(|| format!("writing {}", shader_path.display()))?;

    for out in &manifest.outputs {
        let rgba = render_uv_displacement_rgba(project, &out.output_id, out.width, out.height);
        let warp_img = image::RgbaImage::from_raw(out.width, out.height, rgba)
            .context("building baked UV displacement buffer")?;
        let warp_path = dir.join(&out.warp_file);
        warp_img
            .save(&warp_path)
            .with_context(|| format!("writing {}", warp_path.display()))?;

        let mask = render_edge_blend_mask_l8(project, &out.output_id, out.width, out.height);
        let mask_img = image::GrayImage::from_raw(out.width, out.height, mask)
            .context("building baked edge-blend mask buffer")?;
        let blend_path = dir.join(&out.blend_file);
        mask_img
            .save(&blend_path)
            .with_context(|| format!("writing {}", blend_path.display()))?;
    }
    Ok(manifest)
}

/// Arguments for `lumap assistant`.
#[derive(Debug, Args)]
pub struct AssistantArgs {
    /// Assistant action (`fix-scan`, `chat`, `eval`, or `prompts`).
    #[command(subcommand)]
    pub command: AssistantCommand,
}

/// Subcommands under `lumap assistant`.
#[derive(Debug, clap::Subcommand)]
pub enum AssistantCommand {
    /// Diagnose and tighten a room scan using the assistant loop.
    FixScan {
        /// Optional show `.lumap.toml` file (loads `<show>.assistant/notes.md`).
        #[arg(long)]
        project: Option<PathBuf>,
        /// Reasoning effort (`low`, `high`, or `xhigh`).
        #[arg(long, default_value = "high")]
        effort: String,
        /// Hard USD budget ceiling.
        #[arg(long, default_value_t = 0.50)]
        max_budget_usd: f64,
        /// Allow attaching room photos to model messages.
        #[arg(long)]
        allow_photos: bool,
    },
    /// Interactive assistant prompt against the loaded show.
    Chat {
        /// Question or instruction for the assistant.
        prompt: String,
        /// Optional show `.lumap.toml` file.
        #[arg(long)]
        project: Option<PathBuf>,
        /// Reasoning effort (`low`, `high`, or `xhigh`).
        #[arg(long, default_value = "high")]
        effort: String,
        /// Hard USD budget ceiling.
        #[arg(long, default_value_t = 0.50)]
        max_budget_usd: f64,
        /// Allow attaching room photos to model messages.
        #[arg(long)]
        allow_photos: bool,
    },
    /// Run deterministic offline fake-client assistant evaluations.
    Eval,
    /// Generate or verify the system prompt derived from `.claude/skills/lumap-show/SKILL.md`.
    Prompts {
        /// Verify the generated prompt matches `SKILL.md` without drift (exit 1 on drift).
        #[arg(long)]
        check: bool,
        /// Prompt specialization (`fix-scan`, `chat`, or `eval`).
        #[arg(long, default_value = "fix-scan")]
        mode: String,
    },
}

/// `lumap assistant <fix-scan|chat|eval|prompts>`.
pub fn assistant(args: &AssistantArgs) -> anyhow::Result<ExitCode> {
    use crate::editor::assistant_loop::{
        build_system_prompt, check_prompt_sync, run_eval_suite, Effort, PromptMode, SKILL_MD,
    };
    use crate::editor::assistant_tools::{load_notes, notes_path};

    match &args.command {
        AssistantCommand::Prompts { check, mode } => {
            let parsed_mode = PromptMode::parse_mode(mode).map_err(anyhow::Error::msg)?;
            let generated = build_system_prompt(SKILL_MD, parsed_mode, "");
            if *check {
                match check_prompt_sync(SKILL_MD, &generated) {
                    Ok(()) => {
                        println!(
                            "assistant prompts OK ({}, {} bytes)",
                            parsed_mode.as_str(),
                            generated.len()
                        );
                        Ok(ExitCode::SUCCESS)
                    }
                    Err(errors) => {
                        for err in errors {
                            eprintln!("prompt drift: {err}");
                        }
                        Ok(ExitCode::from(1))
                    }
                }
            } else {
                println!("{generated}");
                Ok(ExitCode::SUCCESS)
            }
        }
        AssistantCommand::Eval => {
            let results = run_eval_suite();
            let mut failed = 0usize;
            for (name, res) in results {
                match res {
                    Ok(()) => println!("PASS {name}"),
                    Err(e) => {
                        eprintln!("FAIL {name}: {e}");
                        failed += 1;
                    }
                }
            }
            if failed == 0 {
                Ok(ExitCode::SUCCESS)
            } else {
                Ok(ExitCode::from(1))
            }
        }
        AssistantCommand::FixScan {
            project,
            effort,
            max_budget_usd,
            allow_photos,
        }
        | AssistantCommand::Chat {
            project,
            effort,
            max_budget_usd,
            allow_photos,
            ..
        } => {
            let parsed_effort = Effort::parse_effort(effort).map_err(anyhow::Error::msg)?;
            let notes = load_notes(project.as_deref());
            let mode = match &args.command {
                AssistantCommand::FixScan { .. } => PromptMode::FixScan,
                _ => PromptMode::Chat,
            };
            let system = build_system_prompt(SKILL_MD, mode, &notes);
            let notes_file = notes_path(project.as_deref());
            let has_key = std::env::var_os("ANTHROPIC_API_KEY").is_some_and(|v| !v.is_empty());
            if !has_key {
                eprintln!(
                    "ANTHROPIC_API_KEY is not set; prompt ready ({} bytes, effort={}, budget=${:.2}, photos={}, notes={:?}). Set ANTHROPIC_API_KEY or run `lumap assistant eval` / `lumap assistant prompts --check`.",
                    system.len(),
                    parsed_effort.as_str(),
                    max_budget_usd,
                    allow_photos,
                    notes_file
                );
                return Ok(ExitCode::from(1));
            }
            println!(
                "assistant ready (mode={}, effort={}, thinking_budget={}, budget=${:.2}, photos={})",
                mode.as_str(),
                parsed_effort.as_str(),
                parsed_effort.thinking_budget_tokens(),
                max_budget_usd,
                allow_photos
            );
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// `lumap mcp-companion`: bridges stdio MCP JSON-RPC 2.0 to a running lumap Remote HTTP server.
pub fn mcp_companion(remote: &str, token: Option<&str>) -> anyhow::Result<ExitCode> {
    let env_token = token
        .map(str::to_string)
        .or_else(|| std::env::var("LUMAP_REMOTE_TOKEN").ok());
    lumap_control::mcp::bridge_stdio_to_remote_with_token(
        std::io::stdin().lock(),
        std::io::stdout().lock(),
        remote,
        env_token.as_deref(),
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

    #[test]
    fn write_baked_warp_kit_writes_manifest_shader_and_pngs() {
        let dir = tempfile::tempdir().unwrap();
        let project = demo_project();
        let manifest = write_baked_warp_kit(&project, dir.path()).unwrap();
        assert!(!manifest.outputs.is_empty());
        assert!(dir.path().join("baked_warp.json").exists());
        assert!(dir.path().join("LumapBakedWarp.shader").exists());
        for out in &manifest.outputs {
            assert!(dir.path().join(&out.warp_file).exists());
            assert!(dir.path().join(&out.blend_file).exists());
        }
    }
}
