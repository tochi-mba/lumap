// Focus preview: the picture blurred by the projector's measured blur, place by place.
// Mirrors lumap_render::focus::blur. A preview only: never in the oracle's path.

struct FocusUniforms {
    info: vec4<f32>, // picture px per projector px, top mip level, MAX_RADIUS, unused
};

@group(0) @binding(0) var<uniform> u: FocusUniforms;
@group(0) @binding(1) var img: texture_2d<f32>;
@group(0) @binding(2) var radius: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VsOut {
    // One triangle covering the whole target.
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    var out: VsOut;
    out.clip = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>((x + 1.0) * 0.5, 1.0 - (y + 1.0) * 0.5);
    return out;
}

// One mip level from the one before: at the centre of each 2x2 block, the linear sampler
// averages it.
@fragment
fn fs_down(in: VsOut) -> @location(0) vec4<f32> {
    return textureSampleLevel(img, samp, in.uv, 0.0);
}

@fragment
fn fs_blur(in: VsOut) -> @location(0) vec4<f32> {
    let opt = textureSampleLevel(radius, samp, in.uv, 0.0);
    let r = opt.r * u.info.z * u.info.x;
    var rgb: vec3<f32>;
    if r < 0.5 {
        rgb = textureSampleLevel(img, samp, in.uv, 0.0).rgb;
    } else {
        let lod = min(max(log2(2.0 * r), 0.0), u.info.y);
        let d = 0.5 * r / vec2<f32>(textureDimensions(img, 0));
        var c = textureSampleLevel(img, samp, in.uv, lod).rgb;
        c += textureSampleLevel(img, samp, in.uv + vec2<f32>(d.x, d.y), lod).rgb;
        c += textureSampleLevel(img, samp, in.uv + vec2<f32>(-d.x, d.y), lod).rgb;
        c += textureSampleLevel(img, samp, in.uv + vec2<f32>(d.x, -d.y), lod).rgb;
        c += textureSampleLevel(img, samp, in.uv + vec2<f32>(-d.x, -d.y), lod).rgb;
        rgb = c / 5.0;
    }
    let shaded = clamp(rgb * opt.g + vec3<f32>(opt.b), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(shaded, 1.0);
}
