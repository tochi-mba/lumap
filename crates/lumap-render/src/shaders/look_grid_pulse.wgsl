// GridPulse: pulsing grid lines on every eighth of the picture. Mirrors
// lumap_sources::generator::render_sized (GeneratorKind::GridPulse); `phases` is made by
// `grid_pulse_phases` in gpu/looks.rs.

@fragment
fn fs_main(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = uv_of(at);
    let du = 1.0 / look.size.x;
    let dv = 1.0 / look.size.y;
    let near_u = abs(euclid(uv.x * 8.0 + 0.5, 1.0) - 0.5) / 8.0;
    let near_v = abs(euclid(uv.y * 8.0 + 0.5, 1.0) - 0.5) / 8.0;
    let line = max(cover(du - near_u, du), cover(dv - near_v, dv));
    let v = (0.6 + 0.4 * look.phases.x) * line;
    return ink_pixel(vec3<f32>(v), at);
}
