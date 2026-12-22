// What every look's shader starts with (docs/adr/0018-looks-drawn-by-the-graphics-card.md). A
// look's own file adds `fs_main`. It mirrors lumap_sources::generator::canvas: where a pixel's
// middle is, and how brightness becomes bytes. The processor's drawing is the specification.

struct Look {
    size: vec4<f32>,   // the picture's width and height in pixels; the rest unused
    ink: vec4<f32>,    // the tint's red, green and blue and its alpha, each times 255
    phases: vec4<f32>, // how far each of the look's motions has run, wrapped to 0..TAU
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
