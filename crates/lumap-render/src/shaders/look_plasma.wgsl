// Plasma: four waves mapped to a smooth cosine rainbow. Mirrors
// lumap_sources::generator::plasma_radar::plasma; `phases` is made by
// `plasma_phases` in gpu/looks.rs.

@fragment
fn fs_main(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = uv_of(at);
    let s = wave(uv.x * 8.0 + look.phases.x)
        + wave(uv.y * 6.0 + look.phases.y)
        + wave((uv.x + uv.y) * 5.0 + look.phases.z)
        + wave(length(uv) * 9.0 + look.phases.w);
    let angle = (s * 0.125 + 0.5) * TAU * 1.25;
    let quarter = TAU * 0.25;
    let third = TAU / 3.0;
    let rgb = vec3<f32>(
        wave(angle + quarter) * 0.45 + 0.50,
        wave(angle - third + quarter) * 0.45 + 0.50,
        wave(angle - 2.0 * third + quarter) * 0.45 + 0.50,
    );
    return ink_pixel(rgb, at);
}
