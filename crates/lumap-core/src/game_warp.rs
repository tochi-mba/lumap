//! Standalone baked warp manifests, 16-bit UV displacement maps, edge-blend masks, and a
//! Unity HLSL post-process shader for running a mapped build fullscreen without lumap running.

use crate::game::{build_stage_kit, stage_output_rects};
use crate::geom::{Homography, Vec2};
use crate::mask::combined_coverage;
use crate::project::{Project, Surface};
use crate::warp::{Warp, WarpKind};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Maximum baked displacement/blend texture width exported per output.
pub const MAX_BAKED_WIDTH: u32 = 1920;
/// Maximum baked displacement/blend texture height exported per output.
pub const MAX_BAKED_HEIGHT: u32 = 1080;

/// Standalone Unity Built-in / post-process shader consuming `warp_<output>.png` (16-bit split
/// `(u_hi, u_lo, v_hi, v_lo)` encoded in RGBA8) and `blend_<output>.png` (L8 coverage/feather).
pub const UNITY_BAKED_WARP_SHADER: &str = r#"Shader "Custom/LumapBakedWarp"
{
    Properties
    {
        _MainTex ("Stage Frame", 2D) = "black" {}
        _WarpMap ("Baked UV Displacement (16-bit RG/BA)", 2D) = "black" {}
        _BlendMask ("Edge Blend & Surface Mask", 2D) = "white" {}
        _FlipY ("Flip Sample V", Float) = 0
    }
    SubShader
    {
        Cull Off ZWrite Off ZTest Always

        Pass
        {
            CGPROGRAM
            #pragma vertex vert
            #pragma fragment frag
            #include "UnityCG.cginc"

            struct appdata
            {
                float4 vertex : POSITION;
                float2 uv : TEXCOORD0;
            };

            struct v2f
            {
                float4 pos : SV_POSITION;
                float2 uv : TEXCOORD0;
            };

            sampler2D _MainTex;
            sampler2D _WarpMap;
            sampler2D _BlendMask;
            float _FlipY;

            v2f vert(appdata v)
            {
                v2f o;
                o.pos = UnityObjectToClipPos(v.vertex);
                o.uv = v.uv;
                return o;
            }

            fixed4 frag(v2f i) : SV_Target
            {
                float2 outUv = i.uv;
                fixed4 enc = tex2D(_WarpMap, outUv);
                fixed mask = tex2D(_BlendMask, outUv).r;
                if (mask <= 0.001)
                {
                    return fixed4(0, 0, 0, 1);
                }

                float u = (enc.r * 65280.0 + enc.g * 255.0) / 65535.0;
                float vTop = (enc.b * 65280.0 + enc.a * 255.0) / 65535.0;
                float v = _FlipY > 0.5 ? vTop : (1.0 - vTop);

                fixed4 col = tex2D(_MainTex, float2(saturate(u), saturate(v)));
                return fixed4(col.rgb * mask, 1.0);
            }
            ENDCG
        }
    }
}
"#;

/// Manifest written as `baked_warp.json` beside `stage.json` during `--baked-warp` export.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BakedWarpManifest {
    /// Manifest schema version (`1`).
    pub version: u32,
    /// Project name.
    pub project_name: String,
    /// Stage canvas dimensions in pixels.
    pub canvas_width: u32,
    /// Stage canvas height in pixels.
    pub canvas_height: u32,
    /// Exported per-projector baked textures & warp records.
    pub outputs: Vec<BakedOutputWarp>,
}

/// Baked warp assets for one projector output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BakedOutputWarp {
    /// Projector output id.
    pub output_id: String,
    /// Width of `warp_file` and `blend_file` in pixels.
    pub width: u32,
    /// Height of `warp_file` and `blend_file` in pixels.
    pub height: u32,
    /// Relative PNG filename encoding `(u_hi, u_lo, v_hi, v_lo)` normalized stage coords.
    pub warp_file: String,
    /// Relative 8-bit grayscale PNG encoding combined surface mask and projector edge-blend fade.
    pub blend_file: String,
    /// Physical visible surfaces baked into this output's maps.
    pub surfaces: Vec<BakedSurfaceWarp>,
}

/// Geometry descriptor for one surface inside a [`BakedOutputWarp`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BakedSurfaceWarp {
    /// Surface id.
    pub id: String,
    /// `"quad"` or `"bezier"`.
    pub warp_kind: String,
    /// Axis-aligned stage bounds `[x, y, w, h]` in normalized `0..=1` stage coordinates.
    pub stage_bounds: [f32; 4],
    /// Row-major 3x3 homography mapping normalized projector `(x, y, 1)` to normalized stage
    /// `(u, v, w)` when `warp_kind == "quad"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homography_proj_to_stage: Option<[f64; 9]>,
    /// Bezier control-point grid in normalized output `(x, y)` order when `warp_kind == "bezier"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bezier_points: Option<Vec<[f64; 2]>>,
}

/// Clamps output dimensions for baked PNG assets while keeping aspect ratio.
#[must_use]
pub fn baked_map_size(output_w: u32, output_h: u32) -> (u32, u32) {
    let w = f64::from(output_w.max(1));
    let h = f64::from(output_h.max(1));
    let s = (f64::from(MAX_BAKED_WIDTH) / w)
        .min(f64::from(MAX_BAKED_HEIGHT) / h)
        .min(1.0);
    (
        (w * s).round().max(1.0) as u32,
        (h * s).round().max(1.0) as u32,
    )
}

/// Builds a [`BakedWarpManifest`] across all enabled (or all, if none enabled) outputs.
#[must_use]
pub fn build_baked_warp_manifest(project: &Project) -> BakedWarpManifest {
    let kit = build_stage_kit(project);
    let mut stage_by_id: HashMap<&str, ([f32; 4], [[f32; 2]; 4])> = HashMap::new();
    for s in &kit.surfaces {
        stage_by_id.insert(s.id.as_str(), (s.bounds, s.corners));
    }

    let enabled: Vec<_> = project.outputs.iter().filter(|o| o.enabled).collect();
    let list = if enabled.is_empty() {
        project.outputs.iter().collect()
    } else {
        enabled
    };

    let outputs = list
        .into_iter()
        .map(|o| {
            let (width, height) = baked_map_size(o.width, o.height);
            let surfaces = project
                .surfaces
                .iter()
                .filter(|s| s.visible && s.output == o.id)
                .filter_map(|s| {
                    let (stage_bounds, stage_corners) = stage_by_id.get(s.id.as_str()).copied()?;
                    let st_pts = stage_corners.map(|[x, y]| Vec2::new(f64::from(x), f64::from(y)));
                    match &s.warp {
                        WarpKind::Quad(q) => {
                            let h = Homography::from_points(q.corners, st_pts)
                                .ok()
                                .map(|hm| hm.matrix().0);
                            Some(BakedSurfaceWarp {
                                id: s.id.clone(),
                                warp_kind: "quad".into(),
                                stage_bounds,
                                homography_proj_to_stage: h,
                                bezier_points: None,
                            })
                        }
                        WarpKind::Bezier(b) => Some(BakedSurfaceWarp {
                            id: s.id.clone(),
                            warp_kind: "bezier".into(),
                            stage_bounds,
                            homography_proj_to_stage: None,
                            bezier_points: Some(
                                b.control_points.iter().map(|p| [p.x, p.y]).collect(),
                            ),
                        }),
                    }
                })
                .collect();
            BakedOutputWarp {
                output_id: o.id.clone(),
                width,
                height,
                warp_file: format!("warp_{}.png", o.id),
                blend_file: format!("blend_{}.png", o.id),
                surfaces,
            }
        })
        .collect();

    BakedWarpManifest {
        version: 1,
        project_name: kit.project_name,
        canvas_width: kit.canvas_width,
        canvas_height: kit.canvas_height,
        outputs,
    }
}

fn surface_stage_quad(project: &Project, s: &Surface) -> Option<[Vec2; 4]> {
    if project.game.surface_id.is_some() {
        return Some([
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ]);
    }
    let (out_rects, [min_x, min_y, stage_w, stage_h]) = stage_output_rects(project);
    let &[ox, oy, ow, oh] = out_rects.get(&s.output)?;
    let corners = match &s.warp {
        WarpKind::Quad(q) => q.corners,
        WarpKind::Bezier(b) => [
            b.evaluate(0.0, 0.0),
            b.evaluate(1.0, 0.0),
            b.evaluate(1.0, 1.0),
            b.evaluate(0.0, 1.0),
        ],
    };
    Some(corners.map(|c| {
        Vec2::new(
            ((ox + c.x * ow - min_x) / stage_w).clamp(0.0, 1.0),
            ((oy + c.y * oh - min_y) / stage_h).clamp(0.0, 1.0),
        )
    }))
}

fn bilerp_quad(q: [Vec2; 4], u: f64, v: f64) -> Vec2 {
    let top = Vec2::new(
        q[0].x + (q[1].x - q[0].x) * u,
        q[0].y + (q[1].y - q[0].y) * u,
    );
    let bot = Vec2::new(
        q[3].x + (q[2].x - q[3].x) * u,
        q[3].y + (q[2].y - q[3].y) * u,
    );
    Vec2::new(top.x + (bot.x - top.x) * v, top.y + (bot.y - top.y) * v)
}

fn rasterize_output_surfaces(
    project: &Project,
    output_id: &str,
    width: u32,
    height: u32,
    mut on_pixel: impl FnMut(u32, u32, f64, f64, f64),
) {
    let wf = f64::from(width.max(1));
    let hf = f64::from(height.max(1));
    let mut covered = vec![0.0_f64; width.max(1) as usize * height.max(1) as usize];
    for s in project
        .surfaces
        .iter()
        .filter(|s| s.visible && s.output == output_id)
    {
        if let Some(only) = &project.game.surface_id {
            if &s.id != only {
                continue;
            }
        }
        let Some(stage_q) = surface_stage_quad(project, s) else {
            continue;
        };
        let density = match &s.warp {
            WarpKind::Quad(_) => 1,
            WarpKind::Bezier(_) => 16,
        };
        let Ok(mesh) = s.warp.tessellate(density) else {
            continue;
        };
        for tri in mesh.indices.chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            let p0 = Vec2::new(mesh.positions[i0].x * wf, mesh.positions[i0].y * hf);
            let p1 = Vec2::new(mesh.positions[i1].x * wf, mesh.positions[i1].y * hf);
            let p2 = Vec2::new(mesh.positions[i2].x * wf, mesh.positions[i2].y * hf);
            let area = (p1 - p0).cross(p2 - p0);
            if area.abs() < 1e-9 {
                continue;
            }
            let x0 =
                (p0.x.min(p1.x).min(p2.x).floor() as i64).clamp(0, i64::from(width) - 1) as u32;
            let y0 =
                (p0.y.min(p1.y).min(p2.y).floor() as i64).clamp(0, i64::from(height) - 1) as u32;
            let x1 = (p0.x.max(p1.x).max(p2.x).ceil() as i64).clamp(0, i64::from(width) - 1) as u32;
            let y1 =
                (p0.y.max(p1.y).max(p2.y).ceil() as i64).clamp(0, i64::from(height) - 1) as u32;
            let inv = 1.0 / area;
            for py in y0..=y1 {
                for px in x0..=x1 {
                    let pt = Vec2::new(f64::from(px) + 0.5, f64::from(py) + 0.5);
                    let w0 = (p1 - pt).cross(p2 - pt) * inv;
                    let w1 = (p2 - pt).cross(p0 - pt) * inv;
                    let w2 = (p0 - pt).cross(p1 - pt) * inv;
                    if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                        continue;
                    }
                    let (t0, t1, t2) = (mesh.texcoords[i0], mesh.texcoords[i1], mesh.texcoords[i2]);
                    let q = w0 * t0[2] + w1 * t1[2] + w2 * t2[2];
                    if q.abs() < 1e-9 {
                        continue;
                    }
                    let su = ((w0 * t0[0] + w1 * t1[0] + w2 * t2[0]) / q).clamp(0.0, 1.0);
                    let sv = ((w0 * t0[1] + w1 * t1[1] + w2 * t2[1]) / q).clamp(0.0, 1.0);
                    let cov = combined_coverage(&s.masks, Vec2::new(su, sv));
                    if cov <= 0.0 {
                        continue;
                    }
                    let idx = py as usize * width.max(1) as usize + px as usize;
                    covered[idx] = covered[idx].max(cov);
                    let stage_pt = bilerp_quad(stage_q, su, sv);
                    on_pixel(px, py, stage_pt.x, stage_pt.y, cov);
                }
            }
        }
    }
    let _ = covered;
}

/// Renders a 16-bit split `(u_hi, u_lo, v_hi, v_lo)` RGBA8 displacement map for `output_id`.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn render_uv_displacement_rgba(
    project: &Project,
    output_id: &str,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let (w, h) = (width.max(1), height.max(1));
    let mut out = vec![0u8; w as usize * h as usize * 4];
    rasterize_output_surfaces(project, output_id, w, h, |px, py, u, v, _cov| {
        let u16v = (u.clamp(0.0, 1.0) * 65535.0).round() as u16;
        let v16v = (v.clamp(0.0, 1.0) * 65535.0).round() as u16;
        let idx = (py as usize * w as usize + px as usize) * 4;
        out[idx] = (u16v >> 8) as u8;
        out[idx + 1] = (u16v & 0xff) as u8;
        out[idx + 2] = (v16v >> 8) as u8;
        out[idx + 3] = (v16v & 0xff) as u8;
    });
    out
}

/// Renders an 8-bit grayscale edge-blend + surface coverage mask for `output_id`.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn render_edge_blend_mask_l8(
    project: &Project,
    output_id: &str,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let (w, h) = (width.max(1), height.max(1));
    let mut mask = vec![0u8; w as usize * h as usize];
    let blend = project
        .output(output_id)
        .map(|o| o.blend)
        .unwrap_or_default();
    let (wf, hf) = (f64::from(w), f64::from(h));
    rasterize_output_surfaces(project, output_id, w, h, |px, py, _u, _v, cov| {
        let nx = (f64::from(px) + 0.5) / wf;
        let ny = (f64::from(py) + 0.5) / hf;
        let f = (cov * blend.encoded_factor(nx, ny)).clamp(0.0, 1.0);
        let idx = py as usize * w as usize + px as usize;
        mask[idx] = mask[idx].max((f * 255.0).round() as u8);
    });
    mask
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::blend::BlendCurve;
    use crate::project::demo_project;
    use crate::warp::{BezierMesh, Quad};

    #[test]
    fn manifest_and_displacement_encode_quad_bezier_and_edge_blend_accurately() {
        let mut p = demo_project();
        p.outputs[0].blend.left.width = 0.25;
        p.outputs[0].blend.left.curve = BlendCurve::Linear;
        // Put a Quad surface covering `[0.0, 0.5]` horizontally and a Bezier mesh covering `[0.5, 1.0]`.
        let out_id = p.outputs[0].id.clone();
        p.surfaces[0].output = out_id.clone();
        p.surfaces[0].warp = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.0, 0.0),
                Vec2::new(0.5, 0.0),
                Vec2::new(0.5, 1.0),
                Vec2::new(0.0, 1.0),
            ],
        });
        let mut bz = BezierMesh::flat(1, 1).unwrap();
        for pt in &mut bz.control_points {
            pt.x = 0.5 + pt.x * 0.5;
        }
        p.surfaces[1].output = out_id.clone();
        p.surfaces[1].warp = WarpKind::Bezier(bz);

        let manifest = build_baked_warp_manifest(&p);
        let first_out = &manifest.outputs[0];
        assert_eq!(first_out.output_id, out_id);
        let quad_entry = first_out
            .surfaces
            .iter()
            .find(|s| s.id == p.surfaces[0].id)
            .unwrap();
        assert!(quad_entry.homography_proj_to_stage.is_some());
        let bezier_entry = first_out
            .surfaces
            .iter()
            .find(|s| s.id == p.surfaces[1].id)
            .unwrap();
        assert_eq!(bezier_entry.warp_kind, "bezier");
        assert_eq!(bezier_entry.bezier_points.as_ref().unwrap().len(), 16);

        let rgba = render_uv_displacement_rgba(&p, &out_id, 64, 32);
        let blend = render_edge_blend_mask_l8(&p, &out_id, 64, 32);
        // Far left of `left` output is blended dark by edge feather; centre is full white.
        assert!(blend[32 * 16] < blend[32 * 16 + 24], "{blend:?}");
        // Unpack 16-bit stage_u near `x = 16` (`0.25` across left output -> left half of 2-projector stage).
        let px = (16usize * 64 + 16) * 4;
        let dec_u = f64::from((u16::from(rgba[px]) << 8) | u16::from(rgba[px + 1])) / 65535.0;
        let dec_v = f64::from((u16::from(rgba[px + 2]) << 8) | u16::from(rgba[px + 3])) / 65535.0;
        assert!((dec_u - 0.125).abs() < 0.02, "u={dec_u}");
        assert!((dec_v - 0.5).abs() < 0.03, "v={dec_v}");
        assert!(UNITY_BAKED_WARP_SHADER.contains("_WarpMap"));
        assert!(UNITY_BAKED_WARP_SHADER.contains("_BlendMask"));
    }
}
