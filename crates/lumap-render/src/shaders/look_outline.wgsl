// Outline: breathing soft border frame. Mirrors lumap_sources::generator::looks::render
// (GeneratorKind::Outline); `phases` is made by `outline_phases` in gpu/looks.rs.

@fragment
fn fs_main(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = uv_of(at);
    let soft = max(0.015, px_size());
    let v = clamp((look.phases.x - border_of(uv)) / soft, 0.0, 1.0);
    return ink_pixel(vec3<f32>(v), at);
}
