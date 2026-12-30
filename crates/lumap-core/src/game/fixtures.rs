//! Bundled 4-room simulator fixtures and Unity / Godot 4 / Unreal starter helper
//! snippets for adaptive rooms and spatial audio.

use super::layout::{build_layout_profile, recompute_layout_profile, StageLayoutProfile};
use super::spatial_audio::{apply_spatial_audio, PointerAudioParams, StageSpatialAudio};
use super::{
    flatten_corners, StageController, StageFeature, StageKit, StageSurface, STAGE_KIT_VERSION,
};
use crate::room_sound::Layout;

fn make_surface(
    id: &str,
    output_id: &str,
    role: &str,
    bounds: [f32; 4],
    aspect_ratio: f32,
) -> StageSurface {
    let [x, y, w, h] = bounds;
    let corners = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
    StageSurface {
        id: id.to_string(),
        name: id.to_string(),
        output_id: output_id.to_string(),
        role: role.to_string(),
        role_auto: false,
        bounds,
        corners,
        corners_flat: flatten_corners(&corners),
        masks: Vec::new(),
        aspect_ratio,
    }
}

fn base_fixture_kit(
    name: &str,
    canvas_width: u32,
    canvas_height: u32,
    surfaces: Vec<StageSurface>,
    room_features: Vec<StageFeature>,
    projectors: Vec<[f32; 4]>,
    layout: &Layout,
) -> StageKit {
    let mut kit = StageKit {
        version: STAGE_KIT_VERSION,
        project_name: name.to_string(),
        canvas_width,
        canvas_height,
        color_space: "sRGB".to_string(),
        spout_sender: "lumap-game".to_string(),
        osc_port: 9001,
        surfaces,
        controller_location: None,
        controller: StageController::default(),
        lamps: Vec::new(),
        room_features,
        safe_map: None,
        depth_size: None,
        projectors,
        layout_profile: StageLayoutProfile::default(),
        spatial_audio: StageSpatialAudio::default(),
    };
    kit.layout_profile = build_layout_profile(&kit, None);
    recompute_layout_profile(&mut kit);
    apply_spatial_audio(&mut kit, layout, PointerAudioParams::default());
    kit
}

/// Fixture 1: single mapped wall in a bedroom (stereo speakers).
#[must_use]
pub fn single_wall_bedroom_fixture() -> StageKit {
    base_fixture_kit(
        "Single-wall bedroom",
        1920,
        1080,
        vec![make_surface(
            "wall-main",
            "main",
            "wall",
            [0.08, 0.1, 0.84, 0.8],
            1.87,
        )],
        Vec::new(),
        vec![[0.0, 0.0, 1.0, 1.0]],
        &Layout::stereo(),
    )
}

/// Fixture 2: L-corner desk with left wall, right wall, and desk surface across two projectors.
#[must_use]
pub fn l_corner_desk_fixture() -> StageKit {
    base_fixture_kit(
        "L-corner desk",
        3840,
        1080,
        vec![
            make_surface("wall-left", "left", "wall", [0.04, 0.08, 0.42, 0.72], 1.6),
            make_surface("wall-right", "right", "wall", [0.52, 0.08, 0.44, 0.72], 1.7),
            make_surface("desk-top", "left", "table", [0.12, 0.82, 0.34, 0.14], 2.4),
        ],
        Vec::new(),
        vec![[0.0, 0.0, 0.5, 1.0], [0.5, 0.0, 0.5, 1.0]],
        &Layout::quad(),
    )
}

/// Fixture 3: single wall with a physical door and scanned shelf ledge.
#[must_use]
pub fn wall_door_and_shelf_fixture() -> StageKit {
    base_fixture_kit(
        "Wall, door and shelf",
        1920,
        1080,
        vec![
            make_surface("wall-center", "main", "wall", [0.05, 0.08, 0.62, 0.84], 1.5),
            make_surface("door-right", "main", "door", [0.70, 0.12, 0.24, 0.82], 0.52),
        ],
        vec![StageFeature {
            id: "shelf-ledge-1".to_string(),
            kind: "ledge".to_string(),
            output_id: "main".to_string(),
            outline_flat: vec![0.12, 0.46, 0.52, 0.46, 0.52, 0.50, 0.12, 0.50],
            keep_dark: false,
            score: 0.92,
        }],
        vec![[0.0, 0.0, 1.0, 1.0]],
        &Layout::surround_5_1(),
    )
}

/// Fixture 4: wide dual-projector wrap-around room (left wall, center wall, right wall, floor).
#[must_use]
pub fn wide_dual_projector_fixture() -> StageKit {
    base_fixture_kit(
        "Wide dual-projector",
        3840,
        1080,
        vec![
            make_surface("wall-left", "left", "wall", [0.02, 0.08, 0.28, 0.72], 1.38),
            make_surface(
                "wall-center",
                "left",
                "wall",
                [0.32, 0.06, 0.36, 0.74],
                1.73,
            ),
            make_surface(
                "wall-right",
                "right",
                "wall",
                [0.70, 0.08, 0.28, 0.72],
                1.38,
            ),
            make_surface(
                "floor-front",
                "right",
                "floor",
                [0.32, 0.82, 0.36, 0.16],
                3.2,
            ),
        ],
        Vec::new(),
        vec![[0.0, 0.0, 0.5, 1.0], [0.5, 0.0, 0.5, 1.0]],
        &Layout::surround_7_1(),
    )
}

/// Returns all 4 synthetic room fixtures keyed by `fixtures/<name>`.
#[must_use]
pub fn bundled_room_fixtures() -> Vec<(&'static str, StageKit)> {
    vec![
        (
            "single-wall-bedroom.stage.json",
            single_wall_bedroom_fixture(),
        ),
        ("l-corner-desk.stage.json", l_corner_desk_fixture()),
        (
            "wall-door-and-shelf.stage.json",
            wall_door_and_shelf_fixture(),
        ),
        (
            "wide-dual-projector.stage.json",
            wide_dual_projector_fixture(),
        ),
    ]
}

/// Serialises all 4 synthetic room simulator fixtures to pretty JSON.
#[must_use]
pub fn bundled_room_fixture_json() -> Vec<(&'static str, String)> {
    bundled_room_fixtures()
        .into_iter()
        .filter_map(|(name, kit)| kit.to_json_pretty().ok().map(|json| (name, json)))
        .collect()
}

/// Drop-in Unity C# adaptive layout query methods for `LumapStage.cs`.
#[must_use]
pub const fn unity_adaptive_stage_helper() -> &'static str {
    r#"// Adaptive room queries matching stage.json v2 layout_profile
public StageSurfaceData GetPrimarySurface() {
    if (Kit == null || Kit.surfaces == null || Kit.surfaces.Count == 0) return null;
    if (Kit.layout_profile != null && !string.IsNullOrEmpty(Kit.layout_profile.primary_surface)) {
        var found = Kit.surfaces.Find(s => s.id == Kit.layout_profile.primary_surface);
        if (found != null) return found;
    }
    return Kit.surfaces[0];
}

public List<StageSurfaceData> GetSurfacesLeftToRight() {
    var list = new List<StageSurfaceData>(Kit != null ? Kit.surfaces : new List<StageSurfaceData>());
    list.Sort((a, b) => (a.bounds[0] + a.bounds[2] * 0.5f).CompareTo(b.bounds[0] + b.bounds[2] * 0.5f));
    return list;
}

public StageSurfaceData FindByRoleOrFallback(string role) {
    if (Kit == null || Kit.surfaces == null) return null;
    var match = Kit.surfaces.Find(s => string.Equals(s.role, role, StringComparison.OrdinalIgnoreCase));
    return match ?? GetPrimarySurface();
}

public Vector2 GetBestHudPosition() {
    if (Kit != null && Kit.layout_profile != null && Kit.layout_profile.best_hud_spot != null && Kit.layout_profile.best_hud_spot.Length >= 2)
        return new Vector2(Kit.layout_profile.best_hud_spot[0], Kit.layout_profile.best_hud_spot[1]);
    var p = GetPrimarySurface();
    return p != null ? new Vector2(p.bounds[0] + p.bounds[2] * 0.5f, p.bounds[1] + p.bounds[3] * 0.25f) : new Vector2(0.5f, 0.25f);
}

public List<Rect> GenerateLedgeColliders() {
    var rects = new List<Rect>();
    if (Kit != null && Kit.room_features != null) {
        foreach (var f in Kit.room_features) {
            if ((f.kind == "ledge" || f.kind == "lip") && f.outline_flat != null && f.outline_flat.Length >= 4) {
                float x0 = 1f, y0 = 1f, x1 = 0f, y1 = 0f;
                for (int i = 0; i + 1 < f.outline_flat.Length; i += 2) {
                    x0 = Mathf.Min(x0, f.outline_flat[i]); y0 = Mathf.Min(y0, f.outline_flat[i + 1]);
                    x1 = Mathf.Max(x1, f.outline_flat[i]); y1 = Mathf.Max(y1, f.outline_flat[i + 1]);
                }
                rects.Add(new Rect(x0, y0, Mathf.Max(0.01f, x1 - x0), Mathf.Max(0.01f, y1 - y0)));
            }
        }
    }
    if (rects.Count == 0) {
        var p = GetPrimarySurface();
        float bx = p != null ? p.bounds[0] : 0.1f, by = p != null ? p.bounds[1] : 0.1f;
        float bw = p != null ? p.bounds[2] : 0.8f, bh = p != null ? p.bounds[3] : 0.8f;
        rects.Add(new Rect(bx + bw * 0.15f, by + bh * 0.55f, bw * 0.25f, Mathf.Max(0.015f, bh * 0.04f)));
        rects.Add(new Rect(bx + bw * 0.60f, by + bh * 0.40f, bw * 0.25f, Mathf.Max(0.015f, bh * 0.04f)));
    }
    return rects;
}"#
}

/// Drop-in Unity C# `LumapSpatialAudio.cs` helper component turning stage hits into spatial panning.
#[must_use]
pub const fn unity_spatial_audio_helper() -> &'static str {
    r"using UnityEngine;

namespace Lumap.GameMode {
    public class LumapSpatialAudio : MonoBehaviour {
        public LumapStage stage;
        public float roomRadiusMeters = 3.0f;

        public float PanForStageX(float stageX) {
            return Mathf.Clamp(stageX * 2f - 1f, -1f, 1f);
        }

        public Vector3 WorldPositionForStage(float stageX, float stageY) {
            float angleDeg = (Mathf.Clamp01(stageX) * 2f - 1f) * 24f;
            float rad = angleDeg * Mathf.Deg2Rad;
            float depth = roomRadiusMeters * (1f + Mathf.Clamp01(stageY) * 0.35f);
            return new Vector3(Mathf.Sin(rad) * depth, 0f, Mathf.Cos(rad) * depth);
        }

        public void PlayAtStage(AudioSource source, AudioClip clip, float stageX, float stageY, float gain = 1f) {
            if (source == null || clip == null) return;
            source.panStereo = PanForStageX(stageX);
            source.transform.position = WorldPositionForStage(stageX, stageY);
            source.PlayOneShot(clip, Mathf.Clamp01(gain));
        }
    }
}"
}

/// Drop-in Godot 4 `GDScript` adaptive layout query methods for `lumap_stage.gd`.
#[must_use]
pub const fn godot_adaptive_stage_helper() -> &'static str {
    r#"func get_primary_surface() -> Dictionary:
	var lp: Dictionary = kit.get("layout_profile", {})
	var target: String = lp.get("primary_surface", "")
	for s in kit.get("surfaces", []):
		if s.get("id", "") == target:
			return s
	var all: Array = kit.get("surfaces", [])
	return all[0] if all.size() > 0 else {}

func get_surfaces_left_to_right() -> Array:
	var arr: Array = kit.get("surfaces", []).duplicate()
	arr.sort_custom(func(a, b): return (a["bounds"][0] + a["bounds"][2] * 0.5) < (b["bounds"][0] + b["bounds"][2] * 0.5))
	return arr

func find_by_role_or_fallback(role: String) -> Dictionary:
	for s in kit.get("surfaces", []):
		if str(s.get("role", "")).to_lower() == role.to_lower():
			return s
	return get_primary_surface()

func get_best_hud_position() -> Vector2:
	var lp: Dictionary = kit.get("layout_profile", {})
	var spot: Array = lp.get("best_hud_spot", [])
	if spot.size() >= 2:
		return Vector2(float(spot[0]), float(spot[1]))
	return Vector2(0.5, 0.25)

func generate_ledge_colliders() -> Array:
	var out: Array = []
	for f in kit.get("room_features", []):
		var kind := str(f.get("kind", ""))
		if kind == "ledge" or kind == "lip":
			var flat: Array = f.get("outline_flat", [])
			if flat.size() >= 4:
				var x0 := 1.0; var y0 := 1.0; var x1 := 0.0; var y1 := 0.0
				for i in range(0, flat.size() - 1, 2):
					x0 = minf(x0, float(flat[i])); y0 = minf(y0, float(flat[i + 1]))
					x1 = maxf(x1, float(flat[i])); y1 = maxf(y1, float(flat[i + 1]))
				out.append(Rect2(x0, y0, maxf(0.01, x1 - x0), maxf(0.01, y1 - y0)))
	if out.is_empty():
		var p := get_primary_surface()
		var b: Array = p.get("bounds", [0.1, 0.1, 0.8, 0.8])
		out.append(Rect2(b[0] + b[2] * 0.15, b[1] + b[3] * 0.55, b[2] * 0.25, maxf(0.015, b[3] * 0.04)))
		out.append(Rect2(b[0] + b[2] * 0.60, b[1] + b[3] * 0.40, b[2] * 0.25, maxf(0.015, b[3] * 0.04)))
	return out"#
}

/// Drop-in Godot 4 `GDScript` `lumap_audio.gd` spatial audio helper.
#[must_use]
pub const fn godot_spatial_audio_helper() -> &'static str {
    r"class_name LumapAudio
extends Node

@export var room_radius_m: float = 3.0

static func pan_for_stage_x(stage_x: float) -> float:
	return clampf(stage_x * 2.0 - 1.0, -1.0, 1.0)

func world_pos_for_stage(stage_x: float, stage_y: float) -> Vector3:
	var angle_rad := deg_to_rad((clampf(stage_x, 0.0, 1.0) * 2.0 - 1.0) * 24.0)
	var depth := room_radius_m * (1.0 + clampf(stage_y, 0.0, 1.0) * 0.35)
	return Vector3(sin(angle_rad) * depth, 0.0, -cos(angle_rad) * depth)

func play_at_stage(player: AudioStreamPlayer3D, stage_x: float, stage_y: float, gain: float = 1.0) -> void:
	if player == null:
		return
	player.global_position = world_pos_for_stage(stage_x, stage_y)
	player.volume_db = linear_to_db(clampf(gain, 0.001, 1.0))
	player.play()"
}

/// Drop-in Unreal Engine C++ header snippet for reading `stage.json` `layout_profile` & `spatial_audio`.
#[must_use]
pub const fn unreal_adaptive_stage_helper() -> &'static str {
    r#"// LumapStageAdapter.h: minimal Unreal helper for stage.json v2 layout_profile & spatial_audio
#pragma once
#include "CoreMinimal.h"

struct FLumapSurfaceBounds {
    FString Id;
    FString Role;
    FVector4 PlayableBounds; // x, y, width, height in 0..1 stage space
    float SoundAngleDeg = 0.0f;
    float SoundPan = 0.0f;
};"#
}
