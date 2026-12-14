// lumap baked warp for Godot 4 (canvas_item). Put it on a full-screen TextureRect (or ColorRect)
// in the window that goes to the projector; LumapStage.bind_baked_warp() sets the three
// textures: the stage picture (your game's SubViewport) and this projector's maps from lumap's
// Complete Game Kit. Godot and the PNGs both put (0, 0) at the top-left, so nothing is flipped.
shader_type canvas_item;

uniform sampler2D stage_frame : filter_linear, repeat_disable;
// Never filtered: each pixel holds a 16-bit position split over two bytes.
uniform sampler2D warp_map : filter_nearest, repeat_disable;
uniform sampler2D blend_mask : filter_linear, repeat_disable;

void fragment() {
	vec4 enc = texture(warp_map, UV);
	float mask = texture(blend_mask, UV).r;
	if (mask <= 0.001) {
		COLOR = vec4(0.0, 0.0, 0.0, 1.0);
	} else {
		float u = (enc.r * 65280.0 + enc.g * 255.0) / 65535.0;
		float v = (enc.b * 65280.0 + enc.a * 255.0) / 65535.0;
		vec3 col = texture(stage_frame, clamp(vec2(u, v), 0.0, 1.0)).rgb;
		COLOR = vec4(col * mask, 1.0);
	}
}
