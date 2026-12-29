// Radar: round dish with range rings, rim border, crosshair axes, 12 ticks, sweep, and 3 blips.
// Mirrors lumap_sources::generator::plasma_radar::radar; `phases` is made by `radar_phases` in
// gpu/looks.rs: (sweep angle, echo0, echo1, echo2).

const RADAR_BLIP_0: vec2<f32> = vec2<f32>(0.22, -0.14);
const RADAR_BLIP_1: vec2<f32> = vec2<f32>(-0.30, 0.18);
const RADAR_BLIP_2: vec2<f32> = vec2<f32>(0.11, 0.32);

@fragment
fn fs_main(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = uv_of(at);
    let p = sq_of(uv);
    let px = px_size();
    let r = length(p);
    let dish = cover(0.5 - r, px);
    if (dish <= 0.0) {
        return ink_pixel(vec3<f32>(0.0), at);
    }
    let ring_half = max(0.004, 0.75 * px);
    let axis_half = max(0.003, 0.65 * px);
    let blip_r = max(0.018, 2.0 * px);

    let raw_angle = select(atan2(p.y, p.x), 0.0, p.x == 0.0 && p.y == 0.0);
    let angle = euclid(raw_angle, TAU);
    let behind = euclid(look.phases.x - angle, TAU) / TAU;
    let inv = 1.0 - behind;
    let ahead = TAU * inv * r;
    let lead = clamp(1.0 - ahead / px, 0.0, 1.0);
    let trail = clamp(inv * inv * inv * 0.72 + lead * 0.90, 0.0, 0.95);

    let from_ring = abs(euclid(r * 10.0 + 0.5, 1.0) - 0.5) / 10.0;
    let ring = 0.25 * cover(ring_half - from_ring, px);
    let rim = 0.55 * cover(ring_half * 1.4 - abs(0.494 - r), px);
    let axis = 0.20 * cover(axis_half - min(abs(p.x), abs(p.y)), px);

    var tick = 0.0;
    if (r > 0.458 && r < 0.496) {
        let sector = euclid(angle * 12.0 / TAU + 0.5, 1.0) - 0.5;
        let arc = abs(sector) * TAU / 12.0 * r;
        tick = 0.42 * cover(axis_half - arc, px);
    }

    let b0 = cover(blip_r - length(p - RADAR_BLIP_0), px) * (0.18 + 0.80 * look.phases.y);
    let b1 = cover(blip_r - length(p - RADAR_BLIP_1), px) * (0.18 + 0.80 * look.phases.z);
    let b2 = cover(blip_r - length(p - RADAR_BLIP_2), px) * (0.18 + 0.80 * look.phases.w);
    let blip = max(max(b0, b1), b2);

    let v = clamp(max(trail + ring + axis + tick + rim, blip), 0.0, 1.0) * dish;
    return ink_pixel(vec3<f32>(v), at);
}
