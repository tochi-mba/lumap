// EdgeChase: bright head and fading tail chasing clockwise around the frame border. Mirrors
// lumap_sources::generator::looks::render (GeneratorKind::EdgeChase); `phases` is made by
// `edge_chase_phases` in gpu/looks.rs.

@fragment
fn fs_main(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = uv_of(at);
    let a = aspect_xy();
    let px = px_size();
    let top = uv.y * a.y;
    let bottom = (1.0 - uv.y) * a.y;
    let left = uv.x * a.x;
    let right = (1.0 - uv.x) * a.x;
    let edge = min(min(top, bottom), min(left, right));
    let track = cover(0.06 - edge, px);
    if (track <= 0.0) {
        return ink_pixel(vec3<f32>(0.0), at);
    }
    var along = 4.0 - uv.y;
    if (top <= edge) {
        along = uv.x;
    } else if (right <= edge) {
        along = 1.0 + uv.y;
    } else if (bottom <= edge) {
        along = 3.0 - uv.x;
    }
    let du = 1.0 / look.size.x;
    let dv = 1.0 / look.size.y;
    let soft = 2.0 * max(du, dv);
    let behind = euclid(look.phases.x - along, 4.0);
    let tail_lin = clamp(1.0 - behind / 1.2, 0.0, 1.0);
    let tail = tail_lin * tail_lin;
    let lead = clamp(1.0 - (4.0 - behind) / soft, 0.0, 1.0);
    let v = (0.08 + 0.92 * max(tail, lead)) * track;
    return ink_pixel(vec3<f32>(v), at);
}
