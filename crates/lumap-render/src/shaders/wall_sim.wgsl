// Offline Simulated Wall compositor: optically blends up to 4 FocusBlur-filtered projector outputs
// onto the real scanned room photo with physical wall albedo, cast shadows, ambient daylight slider,
// split-wipe comparison, and virtual controller lightbar wall spill.

struct WallSimUniforms {
    // [mode (0=Sim, 1=Raw, 2=Wipe), split_vertical, optics_enabled, proj_count]
    flags: vec4<u32>,
    // [split_x, ambient_level (<0 => measured from scan), projector_gain, view_aspect]
    scalars: vec4<f32>,
    // picture px per projector px for up to 4 projectors
    proj_scales: vec4<f32>,
    // top mip level for up to 4 projectors
    proj_top_mips: vec4<f32>,
    // [ctrl_pos.x, ctrl_pos.y (<0 => hidden), ctrl_intensity, is_all_projectors (0|1)]
    ctrl_geom: vec4<f32>,
    // [ctrl_rgb.r, ctrl_rgb.g, ctrl_rgb.b, max_blur_radius]
    ctrl_color: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: WallSimUniforms;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var room_photo: texture_2d<f32>;
@group(0) @binding(3) var room_wb: texture_2d<f32>;

@group(0) @binding(4) var proj_img_0: texture_2d<f32>;
@group(0) @binding(5) var proj_img_1: texture_2d<f32>;
@group(0) @binding(6) var proj_img_2: texture_2d<f32>;
@group(0) @binding(7) var proj_img_3: texture_2d<f32>;

@group(0) @binding(8) var proj_opt_0: texture_2d<f32>;
@group(0) @binding(9) var proj_opt_1: texture_2d<f32>;
@group(0) @binding(10) var proj_opt_2: texture_2d<f32>;
@group(0) @binding(11) var proj_opt_3: texture_2d<f32>;

@group(0) @binding(12) var proj_uv_0: texture_2d<f32>;
@group(0) @binding(13) var proj_uv_1: texture_2d<f32>;
@group(0) @binding(14) var proj_uv_2: texture_2d<f32>;
@group(0) @binding(15) var proj_uv_3: texture_2d<f32>;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VsOut {
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    var out: VsOut;
    out.clip = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>((x + 1.0) * 0.5, 1.0 - (y + 1.0) * 0.5);
    return out;
}

fn decode_corr_uv(tex: texture_2d<f32>, view_uv: vec2<f32>) -> vec2<f32> {
    let dims = vec2<f32>(textureDimensions(tex, 0));
    let px = vec2<i32>(clamp(floor(view_uv * dims), vec2<f32>(0.0), dims - vec2<f32>(1.0)));
    let c = textureLoad(tex, px, 0);
    let r = u32(round(c.r * 255.0));
    let g = u32(round(c.g * 255.0));
    let b = u32(round(c.b * 255.0));
    let a = u32(round(c.a * 255.0));
    let u_enc = (r << 8u) | g;
    let v_enc = (b << 8u) | a;
    if u_enc == 0u || v_enc == 0u {
        return vec2<f32>(-1.0, -1.0);
    }
    return vec2<f32>(f32(u_enc - 1u) / 65534.0, f32(v_enc - 1u) / 65534.0);
}

fn sample_focus(
    img: texture_2d<f32>,
    opt_tex: texture_2d<f32>,
    p_uv: vec2<f32>,
    scale: f32,
    top_mip: f32,
    shadow_floor: f32,
) -> vec3<f32> {
    let opt = textureSampleLevel(opt_tex, samp, p_uv, 0.0);
    if u.flags.z == 0u {
        return textureSampleLevel(img, samp, p_uv, 0.0).rgb;
    }
    let r = opt.r * u.ctrl_color.w * scale;
    var rgb: vec3<f32>;
    if r < 0.5 {
        rgb = textureSampleLevel(img, samp, p_uv, 0.0).rgb;
    } else {
        let lod = min(max(log2(2.0 * r), 0.0), top_mip);
        let d = 0.5 * r / vec2<f32>(textureDimensions(img, 0));
        var c = textureSampleLevel(img, samp, p_uv, lod).rgb;
        c += textureSampleLevel(img, samp, p_uv + vec2<f32>(d.x, d.y), lod).rgb;
        c += textureSampleLevel(img, samp, p_uv + vec2<f32>(-d.x, d.y), lod).rgb;
        c += textureSampleLevel(img, samp, p_uv + vec2<f32>(d.x, -d.y), lod).rgb;
        c += textureSampleLevel(img, samp, p_uv + vec2<f32>(-d.x, -d.y), lod).rgb;
        rgb = c / 5.0;
    }
    let trans = min(opt.g, shadow_floor);
    return rgb * trans;
}

fn sample_slot(slot: u32, view_uv: vec2<f32>, shadow_floor: f32) -> vec3<f32> {
    var p_uv = view_uv;
    if u.ctrl_geom.w > 0.5 {
        if slot == 0u { p_uv = decode_corr_uv(proj_uv_0, view_uv); }
        else if slot == 1u { p_uv = decode_corr_uv(proj_uv_1, view_uv); }
        else if slot == 2u { p_uv = decode_corr_uv(proj_uv_2, view_uv); }
        else { p_uv = decode_corr_uv(proj_uv_3, view_uv); }
        if p_uv.x < 0.0 || p_uv.y < 0.0 || p_uv.x > 1.0 || p_uv.y > 1.0 {
            return vec3<f32>(0.0);
        }
    }
    if slot == 0u {
        return sample_focus(proj_img_0, proj_opt_0, p_uv, u.proj_scales.x, u.proj_top_mips.x, shadow_floor);
    } else if slot == 1u {
        return sample_focus(proj_img_1, proj_opt_1, p_uv, u.proj_scales.y, u.proj_top_mips.y, shadow_floor);
    } else if slot == 2u {
        return sample_focus(proj_img_2, proj_opt_2, p_uv, u.proj_scales.z, u.proj_top_mips.z, shadow_floor);
    } else {
        return sample_focus(proj_img_3, proj_opt_3, p_uv, u.proj_scales.w, u.proj_top_mips.w, shadow_floor);
    }
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let wb = textureSampleLevel(room_wb, samp, in.uv, 0.0);
    let room_rgb = textureSampleLevel(room_photo, samp, in.uv, 0.0).rgb;

    var proj_sum = vec3<f32>(0.0);
    for (var s = 0u; s < min(u.flags.w, 4u); s = s + 1u) {
        proj_sum += sample_slot(s, in.uv, wb.b);
    }

    if u.flags.x == 1u {
        return vec4<f32>(clamp(proj_sum, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
    }

    let albedo = clamp(room_rgb / max(wb.r, 0.20), vec3<f32>(0.06), vec3<f32>(1.0));
    let slider_amb = mix(0.035, 0.92, pow(clamp(u.scalars.y, 0.0, 1.0), 1.35));
    let amb = select(slider_amb, wb.g, u.scalars.y < 0.0);
    let bare_wall = albedo * (amb * 0.85 + 0.04) + vec3<f32>(amb * 0.08);
    let reflected = proj_sum * mix(vec3<f32>(0.28), albedo, 0.78) * u.scalars.z;
    let wash = amb * 0.32;
    var sim_rgb = bare_wall + reflected * (1.0 - wash * 0.45);
    sim_rgb = sim_rgb / (vec3<f32>(1.0) + max(sim_rgb - vec3<f32>(0.90), vec3<f32>(0.0)) * 0.65);

    if u.ctrl_geom.x >= 0.0 && u.ctrl_geom.y >= 0.0 && u.ctrl_geom.z > 0.0 {
        let delta = (in.uv - u.ctrl_geom.xy) * vec2<f32>(max(u.scalars.w, 0.1), 1.0);
        let d2 = dot(delta, delta);
        let spill = exp(-d2 / 0.0009) * 0.95 + exp(-d2 / 0.012) * 0.35;
        sim_rgb += u.ctrl_color.rgb * u.ctrl_geom.z * spill * (1.0 - amb * 0.60);
    }
    sim_rgb = clamp(sim_rgb, vec3<f32>(0.0), vec3<f32>(1.0));

    if u.flags.x == 2u {
        let axis = select(in.uv.y, in.uv.x, u.flags.y != 0u);
        let dist = abs(axis - u.scalars.x);
        if dist < 0.0035 {
            return vec4<f32>(0.84, 1.0, 0.25, 1.0);
        }
        return vec4<f32>(select(bare_wall, sim_rgb, axis >= u.scalars.x), 1.0);
    }
    return vec4<f32>(sim_rgb, 1.0);
}
