//! Stage kit and baked-warp asset export for game engines (`stage.json`, `stage_template.png`,
//! `baked_warp.json`, per-output UV warp/blend PNGs, and `LumapBakedWarp.shader`), and the
//! Complete Game Kit that adds the engine starter packs.

pub mod film_kit;
mod packs;
pub mod room_pictures;

pub use packs::{pack_files, touchdesigner_script, KitPacks};

use anyhow::Context;
use lumap_core::game::StageKit;
use lumap_core::project::Project;
use room_pictures::{RoomPictures, RoomScan};
use std::path::{Path, PathBuf};

/// Writes `stage.json` and `stage_template.png` for `project` into `dir`.
pub fn write_stage_kit(project: &Project, dir: &Path) -> anyhow::Result<StageKit> {
    let kit = lumap_core::game::build_stage_kit(project);
    write_stage_files(&kit, dir)?;
    Ok(kit)
}

/// Writes `kit` as `stage.json` into `dir` (made if missing) and gives back the text written.
pub fn write_stage_json(kit: &StageKit, dir: &Path) -> anyhow::Result<String> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let json = kit
        .to_json_pretty()
        .context("serialising stage.json for game stage kit")?;
    let json_path = dir.join("stage.json");
    std::fs::write(&json_path, &json)
        .with_context(|| format!("writing {}", json_path.display()))?;
    Ok(json)
}

/// Writes `kit` as `stage.json` and `stage_template.png` into `dir`; gives back the JSON.
pub fn write_stage_files(kit: &StageKit, dir: &Path) -> anyhow::Result<String> {
    let json = write_stage_json(kit, dir)?;
    let (w, h, rgba) = lumap_core::game::render_stage_template_rgba(kit);
    let img = image::RgbaImage::from_raw(w, h, rgba)
        .context("building stage_template.png image buffer")?;
    let png_path = dir.join("stage_template.png");
    img.save(&png_path)
        .with_context(|| format!("writing {}", png_path.display()))?;
    Ok(json)
}

/// What a Complete Game Kit export wrote.
#[derive(Debug, Clone)]
pub struct GameKitReport {
    /// The room layout written as `stage.json`.
    pub kit: StageKit,
    /// The `stage.json` text, for telling later whether the room changed.
    pub json: String,
    /// How many projectors got baked warp maps (`0` without the baked warp pack).
    pub baked_outputs: usize,
    /// Every file written, under the kit's folder.
    pub files: Vec<PathBuf>,
}

/// Writes the Complete Game Kit into `dir`: `stage.json` (from `kit`, which may carry the room
/// features and the legibility map the editor knows), `stage_template.png`, the baked warps
/// when asked, and the chosen engine starter packs in `unity/`, `godot/` and `touchdesigner/`.
/// It knows no scan, so a pack that asks for a picture of the room is refused: see
/// [`write_game_kit_with`].
pub fn write_game_kit(
    project: &Project,
    kit: &StageKit,
    dir: &Path,
    packs: KitPacks,
) -> anyhow::Result<GameKitReport> {
    write_game_kit_with(project, kit, dir, packs, &[])
}

/// [`write_game_kit`] with the room's scans, for `depth.png` and `room.jpg` when `packs` asks
/// for them. Nothing is written when one it asks for cannot be made.
pub fn write_game_kit_with(
    project: &Project,
    kit: &StageKit,
    dir: &Path,
    packs: KitPacks,
    scans: &[RoomScan],
) -> anyhow::Result<GameKitReport> {
    let pictures = RoomPictures::draw(project, kit, packs, scans)?;
    let json = write_stage_files(kit, dir)?;
    let mut files = vec![dir.join("stage.json"), dir.join("stage_template.png")];
    let mut baked_outputs = 0;
    if packs.baked_warp {
        let manifest = write_baked_warp_kit(project, dir)?;
        baked_outputs = manifest.outputs.len();
        files.push(dir.join("baked_warp.json"));
        files.push(dir.join("LumapBakedWarp.shader"));
        for out in &manifest.outputs {
            files.push(dir.join(&out.warp_file));
            files.push(dir.join(&out.blend_file));
        }
    }
    for (rel, contents) in pack_files(packs, kit, dir) {
        let path = dir.join(&rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        std::fs::write(&path, contents).with_context(|| format!("writing {}", path.display()))?;
        files.push(path);
    }
    files.extend(pictures.save(dir)?);
    Ok(GameKitReport {
        kit: kit.clone(),
        json,
        baked_outputs,
        files,
    })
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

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

    #[test]
    fn the_complete_game_kit_writes_stage_v2_baked_warps_and_every_starter_pack() {
        let dir = tempfile::tempdir().unwrap();
        let mut project = demo_project();
        project.game.set_surface_role("logo", Some("portal"));
        let kit = lumap_core::game::build_stage_kit(&project);
        let report = write_game_kit(&project, &kit, dir.path(), KitPacks::ALL).unwrap();
        assert_eq!(report.baked_outputs, project.outputs.len());
        for rel in [
            "stage.json",
            "stage_template.png",
            "baked_warp.json",
            "warp_left.png",
            "blend_right.png",
            "README.md",
            "unity/README.md",
            "unity/LumapStage.cs",
            "unity/LumapVisionOsc.cs",
            "unity/LumapSpout.cs",
            "unity/LumapInput.cs",
            "unity/LumapWarpOutput.cs",
            "unity/LumapHaptics.cs",
            "unity/LumapBakedWarpBinder.cs",
            "unity/LumapSpatialAudio.cs",
            "unity/builtin/LumapBakedWarp.shader",
            "unity/urp/LumapBakedWarpURP.shader",
            "unity/hdrp/LumapBakedWarpHDRP.shader",
            "godot/lumap_stage.gd",
            "godot/lumap_osc.gd",
            "godot/lumap_audio.gd",
            "godot/lumap_baked_warp.gdshader",
            "unreal/LumapStageAdapter.h",
            "touchdesigner/lumap_touchdesigner.py",
            "touchdesigner/README.md",
        ] {
            assert!(dir.path().join(rel).is_file(), "{rel} missing");
            assert!(
                report.files.contains(&dir.path().join(rel)),
                "{rel} not reported"
            );
        }
        let json = std::fs::read_to_string(dir.path().join("stage.json")).unwrap();
        assert_eq!(json, report.json);
        let back: StageKit = serde_json::from_str(&json).unwrap();
        assert_eq!(back.version, 2);
        let logo = back.surfaces.iter().find(|s| s.id == "logo").unwrap();
        assert_eq!(logo.role, "portal");
        assert!((logo.corners_flat[0] - logo.corners[0][0]).abs() < 1e-9);
        let read = |rel: &str| std::fs::read_to_string(dir.path().join(rel)).unwrap();
        assert!(read("unity/urp/LumapBakedWarpURP.shader").contains("UniversalPipeline"));
        assert!(read("unity/hdrp/LumapBakedWarpHDRP.shader").contains("HDRenderPipeline"));
        assert!(read("unity/LumapStage.cs").contains("corners_flat"));
        // What the scripts listen for is what lumap sends.
        for script in ["unity/LumapVisionOsc.cs", "godot/lumap_osc.gd"] {
            let text = read(script);
            for address in [
                "/lumap/gamepad/steer",
                "/lumap/stage/point/0",
                "/lumap/stage/hand/0",
                "/lumap/player/",
                "/lumap/hello",
            ] {
                assert!(text.contains(address), "{script}: {address}");
            }
        }
        assert!(read("unity/LumapHaptics.cs").contains("\"release\""));
        let readme = read("README.md");
        assert!(readme.contains("`logo`: portal (chosen)"), "{readme}");
        assert!(
            readme.contains("`wall-left`: wall (from its name)"),
            "{readme}"
        );
    }

    #[test]
    fn a_kit_without_packs_is_the_stage_and_its_front_page() {
        let dir = tempfile::tempdir().unwrap();
        let project = demo_project();
        let kit = lumap_core::game::build_stage_kit(&project);
        let report = write_game_kit(&project, &kit, dir.path(), KitPacks::NONE).unwrap();
        assert_eq!(report.baked_outputs, 0);
        assert!(!dir.path().join("baked_warp.json").exists());
        assert!(!dir.path().join("unity").exists());
        assert!(!dir.path().join("godot").exists());
        assert_eq!(report.files.len(), 3);
        // Only URP: the shared scripts come, the other pipelines do not.
        let urp_only = KitPacks {
            unity_urp: true,
            ..KitPacks::NONE
        };
        assert!(urp_only.unity());
        assert!(!KitPacks::NONE.unity());
        let files = pack_files(urp_only, &kit, dir.path());
        assert!(files.iter().any(|(p, _)| p == "unity/LumapStage.cs"));
        assert!(files
            .iter()
            .any(|(p, _)| p == "unity/urp/LumapBakedWarpURP.shader"));
        assert!(!files.iter().any(|(p, _)| p.starts_with("unity/hdrp")));
        assert!(!files.iter().any(|(p, _)| p.starts_with("unity/builtin")));
        assert!(!files.iter().any(|(p, _)| p.starts_with("godot")));
        assert!(!files.iter().any(|(p, _)| p.starts_with("touchdesigner")));
        assert_eq!(KitPacks::default(), KitPacks::ALL);
    }

    #[test]
    fn the_touchdesigner_script_knows_the_folder_of_its_kit() {
        let dir = tempfile::tempdir().unwrap();
        // A name with a space and an accent, as people's folders have.
        let folder = dir.path().join("My ré kit");
        let project = demo_project();
        let kit = lumap_core::game::build_stage_kit(&project);
        let only = KitPacks {
            touchdesigner: true,
            ..KitPacks::NONE
        };
        write_game_kit(&project, &kit, &folder, only).unwrap();
        let script =
            std::fs::read_to_string(folder.join("touchdesigner/lumap_touchdesigner.py")).unwrap();
        let line = script
            .lines()
            .find_map(|l| l.strip_prefix("KIT = "))
            .unwrap();
        let named: String = serde_json::from_str(line).unwrap();
        assert!(Path::new(&named).is_absolute(), "{named}");
        assert!(Path::new(&named).join("stage.json").is_file(), "{named}");
        let readme = std::fs::read_to_string(folder.join("README.md")).unwrap();
        assert!(readme.contains("`touchdesigner/`"), "{readme}");
        assert!(!folder.join("unity").exists());
    }
}
