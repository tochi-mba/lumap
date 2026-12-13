//! Stage kit and baked-warp asset export for game engines (`stage.json`, `stage_template.png`,
//! `baked_warp.json`, per-output UV warp/blend PNGs, and `LumapBakedWarp.shader`).

use anyhow::Context;
use lumap_core::project::Project;
use std::path::Path;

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
}
