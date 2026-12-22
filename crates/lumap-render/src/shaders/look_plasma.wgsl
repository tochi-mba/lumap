// Plasma: four waves added together. Mirrors GeneratorKind::Plasma in
// lumap_sources::generator::render_sized; `phases` is made by `plasma_phases` in gpu/looks.rs.

@fragment
fn fs_main(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = uv_of(at);
    let s = wave(uv.x * 8.0 + look.phases.x)
        + wave(uv.y * 6.0 + look.phases.y)
        + wave((uv.x + uv.y) * 5.0 + look.phases.z)
        + wave(length(uv) * 9.0 + look.phases.w);
    return ink_pixel(vec3<f32>(s * 0.125 + 0.5), at);
}
