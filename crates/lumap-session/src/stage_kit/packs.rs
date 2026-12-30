//! The engine starter packs inside the Complete Game Kit: the Unity scripts and shaders for the
//! Built-in, URP and HDRP pipelines, the Godot 4 scripts and shader, and the `TouchDesigner`
//! script. The files are the ones in `examples/unity-starter`, `examples/godot-starter` and
//! `examples/touchdesigner-starter`, built in, so the kit and the examples never drift apart.

use lumap_core::game::{StageKit, UNITY_BAKED_WARP_SHADER};
use std::path::Path;

/// Which parts of the Complete Game Kit to write beside `stage.json` and `stage_template.png`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct KitPacks {
    /// Each projector's baked warp and edge blend (`baked_warp.json`, `warp_*.png`, `blend_*.png`).
    pub baked_warp: bool,
    /// Unity's Built-in render pipeline.
    pub unity_builtin: bool,
    /// Unity's Universal Render Pipeline.
    pub unity_urp: bool,
    /// Unity's High Definition Render Pipeline.
    pub unity_hdrp: bool,
    /// Godot 4.
    pub godot: bool,
    /// The script that builds a network in `TouchDesigner`.
    pub touchdesigner: bool,
    /// Export the scan's 16-bit greyscale depth picture (`depth.png`). Off by default.
    pub depth: bool,
    /// Export the scan's room photo (`room.jpg`). Off by default; asked about each time.
    pub room_photo: bool,
}

impl KitPacks {
    /// Everything except the optional room depth picture and room photo (both opt-in).
    pub const ALL: Self = Self {
        baked_warp: true,
        unity_builtin: true,
        unity_urp: true,
        unity_hdrp: true,
        godot: true,
        touchdesigner: true,
        depth: false,
        room_photo: false,
    };
    /// `stage.json` and the template only.
    pub const NONE: Self = Self {
        baked_warp: false,
        unity_builtin: false,
        unity_urp: false,
        unity_hdrp: false,
        godot: false,
        touchdesigner: false,
        depth: false,
        room_photo: false,
    };

    /// True when any Unity pipeline is chosen (the shared scripts come with each).
    #[must_use]
    pub fn unity(self) -> bool {
        self.unity_builtin || self.unity_urp || self.unity_hdrp
    }
}

impl Default for KitPacks {
    fn default() -> Self {
        Self::ALL
    }
}

/// The Unity scripts every pipeline uses.
const UNITY_SCRIPTS: [(&str, &str); 8] = [
    (
        "unity/LumapSpout.cs",
        include_str!("../../../../examples/unity-starter/LumapSpout.cs"),
    ),
    (
        "unity/LumapInput.cs",
        include_str!("../../../../examples/unity-starter/LumapInput.cs"),
    ),
    (
        "unity/LumapWarpOutput.cs",
        include_str!("../../../../examples/unity-starter/LumapWarpOutput.cs"),
    ),
    (
        "unity/LumapStage.cs",
        include_str!("../../../../examples/unity-starter/LumapStage.cs"),
    ),
    (
        "unity/LumapVisionOsc.cs",
        include_str!("../../../../examples/unity-starter/LumapVisionOsc.cs"),
    ),
    (
        "unity/LumapHaptics.cs",
        include_str!("../../../../examples/unity-starter/LumapHaptics.cs"),
    ),
    (
        "unity/LumapBakedWarpBinder.cs",
        include_str!("../../../../examples/unity-starter/LumapBakedWarpBinder.cs"),
    ),
    (
        "unity/LumapRoomBreaker.cs",
        include_str!("../../../../examples/unity-starter/LumapRoomBreaker.cs"),
    ),
];

/// The Godot 4 files.
const GODOT_FILES: [(&str, &str); 4] = [
    (
        "godot/lumap_stage.gd",
        include_str!("../../../../examples/godot-starter/lumap_stage.gd"),
    ),
    (
        "godot/lumap_osc.gd",
        include_str!("../../../../examples/godot-starter/lumap_osc.gd"),
    ),
    (
        "godot/lumap_baked_warp.gdshader",
        include_str!("../../../../examples/godot-starter/lumap_baked_warp.gdshader"),
    ),
    (
        "godot/README.md",
        include_str!("../../../../examples/godot-starter/README.md"),
    ),
];

/// The `TouchDesigner` script, by its path in the kit.
const TOUCHDESIGNER_SCRIPT: (&str, &str) = (
    "touchdesigner/lumap_touchdesigner.py",
    include_str!("../../../../examples/touchdesigner-starter/lumap_touchdesigner.py"),
);
/// The `TouchDesigner` starter's guide.
const TOUCHDESIGNER_README: &str =
    include_str!("../../../../examples/touchdesigner-starter/README.md");
/// The line of the script that names the kit's folder.
const TOUCHDESIGNER_KIT_LINE: &str = "\nKIT = \"\"\n";

/// The `TouchDesigner` script for the kit in `dir`, which it is told of, so that nobody types a
/// path. A JSON string is a Python one too, with its backslashes doubled.
#[must_use]
pub fn touchdesigner_script(dir: &Path) -> String {
    let dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    let named = serde_json::Value::from(&*dir.to_string_lossy());
    TOUCHDESIGNER_SCRIPT.1.replace("\r\n", "\n").replacen(
        TOUCHDESIGNER_KIT_LINE,
        &format!("\nKIT = {named}\n"),
        1,
    )
}

/// The URP baked warp shader.
const URP_SHADER: &str =
    include_str!("../../../../examples/unity-starter/urp/LumapBakedWarpURP.shader");
/// The HDRP baked warp shader.
const HDRP_SHADER: &str =
    include_str!("../../../../examples/unity-starter/hdrp/LumapBakedWarpHDRP.shader");
/// The Unity starter's guide.
const UNITY_README: &str = include_str!("../../../../examples/unity-starter/README.md");

/// Every starter file `packs` asks for, as `(path in the kit, contents)`, the kit's own
/// `README.md` (written for `kit`) first. `dir` is the folder the kit goes to.
#[must_use]
pub fn pack_files(packs: KitPacks, kit: &StageKit, dir: &Path) -> Vec<(String, String)> {
    let mut files = vec![("README.md".to_string(), readme(packs, kit))];
    if packs.unity() {
        files.push(("unity/README.md".into(), UNITY_README.into()));
        files.extend(
            UNITY_SCRIPTS
                .iter()
                .map(|(p, c)| ((*p).to_string(), (*c).to_string())),
        );
        files.push((
            "unity/LumapSpatialAudio.cs".into(),
            lumap_core::game::unity_spatial_audio_helper().to_string(),
        ));
    }
    if packs.unity_builtin {
        files.push((
            "unity/builtin/LumapBakedWarp.shader".into(),
            UNITY_BAKED_WARP_SHADER.into(),
        ));
    }
    if packs.unity_urp {
        files.push((
            "unity/urp/LumapBakedWarpURP.shader".into(),
            URP_SHADER.into(),
        ));
    }
    if packs.unity_hdrp {
        files.push((
            "unity/hdrp/LumapBakedWarpHDRP.shader".into(),
            HDRP_SHADER.into(),
        ));
    }
    if packs.godot {
        files.extend(
            GODOT_FILES
                .iter()
                .map(|(p, c)| ((*p).to_string(), (*c).to_string())),
        );
        files.push((
            "godot/lumap_audio.gd".into(),
            lumap_core::game::godot_spatial_audio_helper().to_string(),
        ));
    }
    if packs.touchdesigner {
        files.push((TOUCHDESIGNER_SCRIPT.0.into(), touchdesigner_script(dir)));
        files.push((
            "touchdesigner/README.md".into(),
            TOUCHDESIGNER_README.into(),
        ));
    }
    if packs.unity() || packs.godot {
        files.push((
            "unreal/LumapStageAdapter.h".into(),
            lumap_core::game::unreal_adaptive_stage_helper().to_string(),
        ));
    }
    let stage_json = serde_json::to_string_pretty(kit).unwrap_or_else(|_| "{}".to_string());
    if packs.unity() {
        files.extend(starter_project_files(
            lumap_core::game_kit_starter::StarterEngine::Unity,
            "unity-project",
            &stage_json,
        ));
    }
    if packs.godot {
        files.extend(starter_project_files(
            lumap_core::game_kit_starter::StarterEngine::Godot4,
            "godot-project",
            &stage_json,
        ));
    }
    files
}

fn starter_project_files(
    engine: lumap_core::game_kit_starter::StarterEngine,
    prefix: &str,
    stage_json: &str,
) -> Vec<(String, String)> {
    use lumap_core::game_kit_starter::{
        default_starter_manifest, validate_starter_manifest, StarterEngine,
    };
    let mut manifest = default_starter_manifest(engine, stage_json);
    for file in &mut manifest.files {
        match (engine, file.relative_path.as_str()) {
            (StarterEngine::Unity, "Assets/lumap/LumapSpout.cs") => {
                file.contents = UNITY_SCRIPTS[0].1.to_string();
            }
            (StarterEngine::Unity, "Assets/lumap/LumapInput.cs") => {
                file.contents = UNITY_SCRIPTS[1].1.to_string();
            }
            (StarterEngine::Godot4, "lumap/LumapSpout.gd") => {
                file.contents = GODOT_FILES[0].1.to_string();
            }
            (StarterEngine::Godot4, "lumap/LumapInput.gd") => {
                file.contents = GODOT_FILES[1].1.to_string();
            }
            _ => {}
        }
    }
    if let Err(issues) = validate_starter_manifest(&manifest) {
        log::warn!(
            "starter project validation issues for {prefix}: {}",
            issues.join("; ")
        );
        return Vec::new();
    }
    manifest
        .files
        .into_iter()
        .map(|f| (format!("{prefix}/{}", f.relative_path), f.contents))
        .collect()
}

/// The kit's front page: what is in it, for this room.
fn readme(packs: KitPacks, kit: &StageKit) -> String {
    let mut parts = Vec::new();
    if packs.baked_warp {
        parts.push(
            "- `baked_warp.json`, `warp_<projector>.png`, `blend_<projector>.png`: each \
             projector's warp and edge blend, to play mapped without lumap running."
                .to_string(),
        );
    }
    if packs.unity() {
        let mut pipes = Vec::new();
        if packs.unity_builtin {
            pipes.push("`unity/builtin` (Built-in)");
        }
        if packs.unity_urp {
            pipes.push("`unity/urp` (URP 14+)");
        }
        if packs.unity_hdrp {
            pipes.push("`unity/hdrp` (HDRP 14+)");
        }
        parts.push(format!(
            "- `unity/`: the scripts (see `unity/README.md`), and the baked warp shader for {}.\n\
             - `unity-project/`: starter project skeleton with `Packages/manifest.json` (KlakSpout registry) \
             and this room's `Assets/lumap/stage.json` (not yet opened inside Unity on a rig).",
            pipes.join(", ")
        ));
    }
    if packs.godot {
        parts.push(
            "- `godot/`: Godot 4 scripts and shader (see `godot/README.md`).\n\
             - `godot-project/`: starter project skeleton with `project.godot` and this room's \
             `lumap/stage.json` (not yet opened inside Godot on a rig)."
                .to_string(),
        );
    }
    if packs.touchdesigner {
        parts.push(
            "- `touchdesigner/`: a script that builds the network in TouchDesigner, for this \
             folder (see `touchdesigner/README.md`)."
                .to_string(),
        );
    }
    let roles: Vec<String> = kit
        .surfaces
        .iter()
        .map(|s| {
            let how = if s.role_auto {
                "from its name"
            } else {
                "chosen"
            };
            format!("- `{}`: {} ({how})", s.id, s.role)
        })
        .collect();
    format!(
        "# {name}: Complete Game Kit\n\n\
         Made by lumap for a game that plays on this room's mapped surfaces.\n\n\
         - `stage.json` (version {version}): the stage canvas ({w}x{h}), every surface's \
         corners, masks and role, the room features, the readable places and the controller.\n\
         - `stage_template.png`: the surfaces to scale, to line a scene up on.\n\
         {parts}\n\n\
         ## This room\n\n\
         Render the game at {w}x{h} and send it over Spout as `{sender}`. lumap sends what the \
         camera sees, the players and the phone gamepad to UDP port {port} (`/lumap/zone/*`, \
         `/lumap/stage/point/0`, `/lumap/stage/hand/<n>`, `/lumap/hand/<n>`, \
         `/lumap/stage/touch/<id>`, `/lumap/stage/viewer/0`, `/lumap/player/<seat>/*`, \
         `/lumap/gamepad/*`) and listens for `/game/rumble` \
         and `/game/lightbar` on its own OSC port (9000 unless changed). A light bar colour from \
         the game lasts while it runs; `/game/lightbar release` gives the light back to the \
         Room Lamp.\n\n\
         ### Vision OSC payloads\n\n\
         | Address | Floats | Notes |\n\
         |---|---|---|\n\
         | `/lumap/hand/<n>` | `[x, y, pinch, seen, z_m, confidence]` | Camera space (`n = 0..11`, max 12 hands; first 3 floats match legacy `/lumap/hand/0`) |\n\
         | `/lumap/stage/hand/<n>` | `[x, y, pinch, seen, z_m, confidence]` | Stage space (`z_m = 0.0` when 2D webcam only; `seen = 0` once when gone) |\n\
         | `/lumap/stage/touch/<id>` | `[x, y, depth_m_or_strength, touching]` | Shared by dwell buttons, shadow touch, two-camera touch, and depth bridges |\n\
         | `/lumap/stage/viewer/0` | `[x, y, z, yaw, pitch, seen]` | Smoothed viewer eye pose (`seen = 0` once when lost) |\n\
         | `/lumap/stage/pointer/<n>` | `[x, y, aiming, trigger, r, g, b]` | Gyro controller pointer (`n = 0..7`); mirrors seat 0 onto `/lumap/point/0` when no camera spot is active |\n\
         | `/lumap/stage/point/0` | `[x, y, strength, seen]` | Brightest stage light spot |\n\
         | `/lumap/point/0` | `[x, y, strength]` | Brightest camera-space light spot |\n\
         | `/lumap/zone/<id>` | `[value]` | Zone motion/presence (`0..1`) |\n\n\
         Surface roles:\n\n{roles}\n",
        name = kit.project_name,
        version = kit.version,
        w = kit.canvas_width,
        h = kit.canvas_height,
        parts = parts.join("\n"),
        sender = kit.spout_sender,
        port = kit.osc_port,
        roles = roles.join("\n"),
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn pack_files_includes_validated_unity_and_godot_starter_projects() {
        let project = lumap_core::project::demo_project();
        let kit = lumap_core::game::build_stage_kit(&project);
        let dir = Path::new(".");

        let all = pack_files(KitPacks::ALL, &kit, dir);
        let find = |p: &str| {
            all.iter()
                .find(|(path, _)| path == p)
                .map(|(_, c)| c.as_str())
        };

        let manifest = find("unity-project/Packages/manifest.json").unwrap();
        assert!(manifest.contains(lumap_core::game_kit_starter::KLAKSPOUT_REGISTRY_URL));
        assert!(manifest.contains(lumap_core::game_kit_starter::KLAKSPOUT_PACKAGE));
        let u_stage = find("unity-project/Assets/lumap/stage.json").unwrap();
        assert!(u_stage.contains(&kit.project_name));
        assert!(find("unity-project/Assets/lumap/LumapSpout.cs")
            .unwrap()
            .contains("class LumapSpout"));
        assert!(find("unity-project/Assets/Scenes/Main.unity").is_some());

        assert!(find("godot-project/project.godot").is_some());
        let g_stage = find("godot-project/lumap/stage.json").unwrap();
        assert!(g_stage.contains(&kit.project_name));
        assert!(find("godot-project/main.tscn").is_some());

        let none = pack_files(KitPacks::NONE, &kit, dir);
        assert!(none.iter().all(|(p, _)| !p.starts_with("unity-project/")));
        assert!(none.iter().all(|(p, _)| !p.starts_with("godot-project/")));
    }
}
