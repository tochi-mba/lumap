// Scan: horizontal then vertical sweeping bar with fading trail. Mirrors
// lumap_sources::generator::looks::render (GeneratorKind::Scan); `phases` is made by
// `scan_phases` in gpu/looks.rs.

fn sweep_bar(coord: f32, pos: f32) -> f32 {
    let b = clamp(1.0 - abs(coord - pos) / 0.06, 0.0, 1.0);
    let trail = select(0.0, clamp(1.0 - (pos - coord) / 0.35, 0.0, 1.0) * 0.25, coord < pos);
    return b * b + trail;
}

@fragment
fn fs_main(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = uv_of(at);
    let v = max(sweep_bar(uv.x, look.phases.x), sweep_bar(uv.y, look.phases.y));
    return ink_pixel(vec3<f32>(v), at);
}
