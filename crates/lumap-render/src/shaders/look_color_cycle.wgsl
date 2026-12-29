// ColorCycle: smooth rainbow band drifting across the surface. Mirrors
// lumap_sources::generator::render_sized (GeneratorKind::ColorCycle); `phases` is made by
// `color_cycle_phases` in gpu/looks.rs.

@fragment
fn fs_main(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = uv_of(at);
    let h = euclid(uv.x + look.phases.x, 1.0);
    return ink_pixel(hsv_to_rgb(h, 1.0, 1.0), at);
}
