// Output post pass: colour adjustment, gamma-correct edge blend, master and blackout, then the
// eye-safe beam dimming and the finishing tile. Mirrors lumap_render::scene::Scene::finish exactly.

struct PostUniforms {
    widths: vec4<f32>,   // left, right, top, bottom
    curves: vec4<u32>,   // 0 linear, 1 smooth, 2 cosine
    params: vec4<f32>,   // blend gamma, brightness, contrast, output gamma
    params2: vec4<f32>,  // master, blackout, sharpen, 1: the composite is light
    gain: vec4<f32>,     // R, G, B channel gains, 1.0
    tile: vec4<f32>,     // cells across and down the output
    tile_by: vec4<f32>,  // strength (0: no tile), swing, step
};

@group(0) @binding(0) var<uniform> u: PostUniforms;
@group(0) @binding(1) var composite: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
// Eye-safe beam dimming: 0 lets the light through, 1 turns it off (BeamRaster, R8Unorm). A
// 1 by 1 clear texture when nothing is dimmed.
@group(0) @binding(3) var beam: texture_2d<f32>;
// The finishing tile's cells, 1 up and 0 down (lumap_render::tile).
@group(0) @binding(4) var tile: texture_2d<f32>;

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

const PI: f32 = 3.14159265358979;

fn curve(kind: u32, t_in: f32) -> f32 {
    let t = clamp(t_in, 0.0, 1.0);
    if kind == 0u {
        return t;
    }
    if kind == 1u {
        return t * t * (3.0 - 2.0 * t);
    }
    return 0.5 - 0.5 * cos(PI * t);
}

fn edge(width: f32, kind: u32, d: f32) -> f32 {
    if width <= 0.0 {
        return 1.0;
    }
    return curve(kind, d / width);
}

// Light as an sRGB-encoded colour: lumap_render::software::from_light.
fn from_light(c_in: vec3<f32>) -> vec3<f32> {
    let c = clamp(c_in, vec3<f32>(0.0), vec3<f32>(1.0));
    let low = c * 12.92;
    let high = 1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055);
    return select(high, low, c <= vec3<f32>(0.0031308));
}

// 1 where a cell of the tile scales up, -1 where it scales down. The tile repeats, and the cell
// left of the first one is the last.
fn tile_side(cell: vec2<i32>) -> f32 {
    let size = vec2<i32>(textureDimensions(tile));
    return select(-1.0, 1.0, textureLoad(tile, (cell + size) % size, 0).r > 0.5);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    if u.params2.y > 0.5 {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    var c_in = textureSample(composite, samp, in.uv).rgb;
    // Unsharp mask, as the software renderer's `sharpen`: away from the four neighbours' mean.
    if u.params2.z > 0.0 {
        let texel = 1.0 / vec2<f32>(textureDimensions(composite));
        let l = textureSample(composite, samp, in.uv - vec2<f32>(texel.x, 0.0)).rgb;
        let r = textureSample(composite, samp, in.uv + vec2<f32>(texel.x, 0.0)).rgb;
        let t = textureSample(composite, samp, in.uv - vec2<f32>(0.0, texel.y)).rgb;
        let b = textureSample(composite, samp, in.uv + vec2<f32>(0.0, texel.y)).rgb;
        let mean = (l + r + t + b) * 0.25;
        c_in = clamp(c_in + u.params2.z * (c_in - mean), vec3<f32>(0.0), vec3<f32>(1.0));
    }
    if u.params2.w > 0.5 {
        c_in = from_light(c_in);
    }
    let x = in.uv.x;
    let y = in.uv.y;
    let lin = edge(u.widths.x, u.curves.x, x)
        * edge(u.widths.y, u.curves.y, 1.0 - x)
        * edge(u.widths.z, u.curves.z, y)
        * edge(u.widths.w, u.curves.w, 1.0 - y);
    let factor = pow(lin, 1.0 / u.params.x) * clamp(u.params2.x, 0.0, 1.0);
    var c = clamp((c_in - vec3<f32>(0.5)) * u.params.z + vec3<f32>(0.5), vec3<f32>(0.0), vec3<f32>(1.0));
    c = clamp(c * u.params.y * u.gain.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    if abs(u.params.w - 1.0) >= 1e-9 {
        c = pow(c, vec3<f32>(1.0 / max(u.params.w, 1e-3)));
    }
    c = clamp(c * factor, vec3<f32>(0.0), vec3<f32>(1.0));
    // The nearest beam pixel, as BeamRaster::pass reads it.
    let bd = vec2<i32>(textureDimensions(beam));
    let bp = clamp(vec2<i32>(floor(in.uv * vec2<f32>(bd))), vec2<i32>(0), bd - vec2<i32>(1));
    let through = 1.0 - textureLoad(beam, bp, 0).r;
    c = clamp(c * through, vec3<f32>(0.0), vec3<f32>(1.0));
    // As FinishTile::over.
    if u.tile_by.x > 0.0 {
        let at = in.uv * u.tile.xy - 0.5;
        let cell = vec2<i32>(floor(at));
        let soft = smoothstep(vec2<f32>(0.25), vec2<f32>(0.75), fract(at));
        let side = mix(
            mix(tile_side(cell), tile_side(cell + vec2<i32>(1, 0)), soft.x),
            mix(tile_side(cell + vec2<i32>(0, 1)), tile_side(cell + vec2<i32>(1, 1)), soft.x),
            soft.y,
        );
        let light = c * c * vec3<f32>(0.2126, 0.7152, 0.0722);
        let share = light.b / max(light.r + light.g + light.b, 1e-6);
        let by = min(u.tile_by.x, u.tile_by.y / max(share, 1e-6));
        c.b = clamp(c.b + side * min(c.b * by, u.tile_by.z), 0.0, 1.0);
    }
    return vec4<f32>(c, 1.0);
}
