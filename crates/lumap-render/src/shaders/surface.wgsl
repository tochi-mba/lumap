// Draws one warped surface into the composite buffer with premultiplied alpha.

struct Uniforms {
    crop: vec4<f32>,    // x, y, w, h in normalised source space
    opacity: f32,
    level: f32,       // colour scale: the surface's level
    mapped: f32,      // 1: the source map below in place of the crop
    linear_light: f32, // 1: the source is decoded to light before it is blended
    map0: vec4<f32>,  // the source map's rows: (u, v, 1) to (x w, y w, w)
    map1: vec4<f32>,
    map2: vec4<f32>,
    tint: vec4<f32>,  // rgb: multiplies the source as it is encoded, before it is decoded
    part: vec4<f32>,  // x, y, w, h of the picture in its source, when bars show beside it
    soft: vec2<f32>,  // how far past it the picture fades out
    bars: f32,        // 0: none; 1: clear; 2: black
    pad: f32,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var src_tex: texture_2d<f32>;
@group(0) @binding(2) var src_samp: sampler;
@group(0) @binding(3) var mask_tex: texture_2d<f32>;

struct VsIn {
    @location(0) pos: vec2<f32>,
    @location(1) uvw: vec3<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uvw: vec3<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var out: VsOut;
    out.clip = vec4<f32>(in.pos.x * 2.0 - 1.0, 1.0 - in.pos.y * 2.0, 0.0, 1.0);
    // Clip w is 1 for every vertex, so the rasteriser interpolates uvw linearly in screen
    // space; dividing by uvw.z in the fragment stage then yields perspective-correct uv.
    out.uvw = in.uvw;
    return out;
}

// The light of an sRGB-encoded colour: lumap_render::software::to_light.
fn to_light(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((max(c, vec3<f32>(0.0)) + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(high, low, c <= vec3<f32>(0.04045));
}

// A picture shown whole on a surface of another shape: lumap_core::project::PictureEdge and
// the end of lumap_render::software::draw_surface. The gradients are those of the place before
// it is held to the picture, so the edge picks no other mip level than the picture beside it.
fn with_bars(suv: vec2<f32>, mask: f32) -> vec4<f32> {
    let lo = u.part.xy;
    let hi = u.part.xy + u.part.zw;
    let past = max(max(lo - suv, suv - hi), vec2<f32>(0.0));
    let on = clamp(vec2<f32>(1.0) - past / u.soft, vec2<f32>(0.0), vec2<f32>(1.0));
    let cover = on.x * on.y;
    // Half a pixel inside the edge, so that no neighbour from past it is mixed in.
    let half_px = min(vec2<f32>(0.5) / vec2<f32>(textureDimensions(src_tex, 0)), 0.5 * u.part.zw);
    let at = clamp(suv, lo + half_px, hi - half_px);
    let s = textureSampleGrad(src_tex, src_samp, at, dpdx(suv), dpdy(suv));
    let seen = s.a * cover;
    var solid = seen;
    if (u.bars > 1.5) {
        solid = s.a;  // black, and as see-through as the picture's nearest edge
    }
    var rgb = s.rgb * u.tint.rgb;
    if (u.linear_light > 0.5) {
        rgb = to_light(rgb);
    }
    let over = u.opacity * mask;
    return vec4<f32>(rgb * (seen * over * u.level), solid * over);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    if (abs(in.uvw.z) < 1e-12) {
        return vec4<f32>(0.0);
    }
    let uv = clamp(in.uvw.xy / in.uvw.z, vec2<f32>(0.0), vec2<f32>(1.0));
    let mask = textureSample(mask_tex, src_samp, uv).r;
    var suv = u.crop.xy + uv * u.crop.zw;
    if (u.mapped > 0.5) {
        let h = vec3<f32>(uv, 1.0);
        let q = vec3<f32>(dot(u.map0.xyz, h), dot(u.map1.xyz, h), dot(u.map2.xyz, h));
        if (abs(q.z) < 1e-12) {
            suv = vec2<f32>(0.0);
        } else {
            suv = q.xy / q.z;
        }
    }
    if (u.bars > 0.5) {
        return with_bars(suv, mask);
    }
    let s = textureSample(src_tex, src_samp, suv);
    let a = s.a * u.opacity * mask;
    var rgb = s.rgb * u.tint.rgb;
    if (u.linear_light > 0.5) {
        rgb = to_light(rgb);
    }
    return vec4<f32>(rgb * (a * u.level), a);
}
