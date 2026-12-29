// What every look's shader starts with (docs/adr/0018-looks-drawn-by-the-graphics-card.md). A
// look's own file adds `fs_main`. It mirrors lumap_sources::generator::canvas: where a pixel's
// middle is, and how brightness becomes bytes. The processor's drawing is the specification.

struct Look {
    size: vec4<f32>,   // the picture's width and height in pixels; the rest unused
    ink: vec4<f32>,    // the tint's red, green and blue and its alpha, each times 255
    phases: vec4<f32>, // per-look values computed in f64 on the processor, wrapped to each look's period
};

@group(0) @binding(0) var<uniform> look: Look;

const TAU: f32 = 6.283185307179586;

// canvas.rs BAYER: ordered-dither thresholds, each a share of one 8-bit step.
const BAYER = array<f32, 16>(
    -0.46875, 0.03125, -0.34375, 0.15625, 0.28125, -0.21875, 0.40625, -0.09375,
    -0.28125, 0.21875, -0.40625, 0.09375, 0.46875, -0.03125, 0.34375, -0.15625,
);

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    // One triangle covering the whole target.
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

// Canvas::uv. `at` is the fragment's position, which is already the middle of its pixel.
fn uv_of(at: vec4<f32>) -> vec2<f32> {
    return at.xy / look.size.xy;
}

// The sine of any angle. WGSL promises how exact `sin` is only between -PI and PI.
fn wave(angle: f32) -> f32 {
    return sin(angle - TAU * round(angle / TAU));
}

// Ink::pixel: tinted, dithered and rounded to a whole byte here, so that the card's own
// rounding on the way into the texture has nothing left to decide.
fn ink_pixel(rgb: vec3<f32>, at: vec4<f32>) -> vec4<f32> {
    let p = vec2<u32>(at.xy);
    var bayer = BAYER;
    let d = bayer[((p.y & 3u) << 2u) | (p.x & 3u)];
    let lit = clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * look.ink.rgb + vec3<f32>(d);
    return floor(vec4<f32>(lit, look.ink.a) + vec4<f32>(0.5)) / 255.0;
}

// Canvas::ax and Canvas::ay: picture sides measured in the short side.
fn aspect_xy() -> vec2<f32> {
    let s = min(look.size.x, look.size.y);
    return look.size.xy / s;
}

// Canvas::px: one pixel in the square measure.
fn px_size() -> f32 {
    return 1.0 / min(look.size.x, look.size.y);
}

// Canvas::sq: centred coordinates whose short side runs from -0.5 to 0.5.
fn sq_of(uv: vec2<f32>) -> vec2<f32> {
    return (uv - vec2<f32>(0.5)) * aspect_xy();
}

// Canvas::border: distance to the nearest edge in the square measure.
fn border_of(uv: vec2<f32>) -> f32 {
    let a = aspect_xy();
    return min(min(uv.x, 1.0 - uv.x) * a.x, min(uv.y, 1.0 - uv.y) * a.y);
}

// Euclidean remainder matching Rust's `rem_euclid` for positive `m`.
fn euclid(x: f32, m: f32) -> f32 {
    return max(x - floor(x / m) * m, 0.0);
}

// Canvas::cover: one-pixel smooth edge coverage.
fn cover(inside: f32, px: f32) -> f32 {
    let t = clamp(inside / px + 0.5, 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// Matches lumap_sources::generator::hsv_to_rgb.
fn hsv_to_rgb(h: f32, s: f32, v: f32) -> vec3<f32> {
    let h6 = h * 6.0;
    let i = floor(h6);
    let f = h6 - i;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    let sector = (i32(i) % 6 + 6) % 6;
    if (sector == 0) { return vec3<f32>(v, t, p); }
    if (sector == 1) { return vec3<f32>(q, v, p); }
    if (sector == 2) { return vec3<f32>(p, v, t); }
    if (sector == 3) { return vec3<f32>(p, q, v); }
    if (sector == 4) { return vec3<f32>(t, p, v); }
    return vec3<f32>(v, p, q);
}
