## Loads a lumap Stage Kit (stage.json, version 2) and sizes your game's picture to the room.
##
## Add it as a node, point `stage_json_path` at the exported stage.json, and give it the
## SubViewport your game renders into. Surfaces, masks, room features, the legibility map and
## the located controller are plain Dictionaries and Arrays (Godot's JSON reads nested arrays,
## so `corners` works as well as `corners_flat`). With "Auto-sync stage.json" on in lumap, the
## file is read again whenever lumap rewrites it.
class_name LumapStage
extends Node

signal kit_loaded(kit: Dictionary)

@export_file("*.json") var stage_json_path: String = "res://lumap/stage.json"
@export var stage_viewport: SubViewport
@export var reload_when_changed: bool = true

var kit: Dictionary = {}
var _loaded_mtime: int = 0
var _watch_left: float = 1.0


func _ready() -> void:
	load_stage_kit()


func _process(delta: float) -> void:
	if not reload_when_changed:
		return
	_watch_left -= delta
	if _watch_left > 0.0:
		return
	_watch_left = 1.0
	var path := ProjectSettings.globalize_path(stage_json_path)
	if FileAccess.file_exists(path) and FileAccess.get_modified_time(path) != _loaded_mtime:
		load_stage_kit()


## Reads stage.json and resizes `stage_viewport` to the stage canvas.
func load_stage_kit() -> void:
	var path := ProjectSettings.globalize_path(stage_json_path)
	if not FileAccess.file_exists(path):
		push_warning("LumapStage: %s not found; using 1920x1080" % path)
		kit = {"version": 2, "canvas_width": 1920, "canvas_height": 1080, "surfaces": []}
	else:
		var parsed = JSON.parse_string(FileAccess.get_file_as_string(path))
		if typeof(parsed) != TYPE_DICTIONARY:
			push_warning("LumapStage: %s is not a stage kit" % path)
			return
		kit = parsed
		_loaded_mtime = FileAccess.get_modified_time(path)
		if int(kit.get("version", 1)) < 2:
			push_warning("LumapStage: stage.json is version 1; export it again from lumap")
	if stage_viewport:
		stage_viewport.size = Vector2i(int(kit.get("canvas_width", 1920)), int(kit.get("canvas_height", 1080)))
	kit_loaded.emit(kit)


## Every surface whose id or role is `id_or_role`.
func surfaces(id_or_role: String = "") -> Array:
	var out: Array = []
	for s in kit.get("surfaces", []):
		if id_or_role == "" or s.get("id") == id_or_role or s.get("role") == id_or_role:
			out.append(s)
	return out


## Corner `i` (0 top-left, 1 top-right, 2 bottom-right, 3 bottom-left) of a surface, in
## stage pixels.
func corner_px(surface: Dictionary, i: int) -> Vector2:
	var flat: Array = surface.get("corners_flat", [])
	var size := Vector2(float(kit.get("canvas_width", 1920)), float(kit.get("canvas_height", 1080)))
	if flat.size() >= 8:
		return Vector2(flat[i * 2], flat[i * 2 + 1]) * size
	var c: Array = surface.get("corners", [[0, 0], [1, 0], [1, 1], [0, 1]])[i]
	return Vector2(c[0], c[1]) * size


## The surface outline as a PackedVector2Array in stage pixels (for Polygon2D or collisions).
func outline_px(surface: Dictionary) -> PackedVector2Array:
	var pts := PackedVector2Array()
	for i in 4:
		pts.append(corner_px(surface, i))
	return pts


## Where the controller was located, in stage pixels, or null when it never was.
func controller_px():
	var c: Dictionary = kit.get("controller", {})
	if not c.get("located", false):
		return null
	return Vector2(c.get("stage_x", 0.5) * float(kit.get("canvas_width", 1920)), c.get("stage_y", 0.5) * float(kit.get("canvas_height", 1080)))


## Puts the stage picture and one projector's baked maps on a material using
## lumap_baked_warp.gdshader. The maps are read as raw pixels, never imported, so the 16-bit
## warp stays exact. `output_id` "" takes the first projector.
func bind_baked_warp(material: ShaderMaterial, output_id: String = "") -> bool:
	var dir := ProjectSettings.globalize_path(stage_json_path).get_base_dir()
	var manifest = JSON.parse_string(FileAccess.get_file_as_string(dir.path_join("baked_warp.json")))
	if typeof(manifest) != TYPE_DICTIONARY:
		push_warning("LumapStage: baked_warp.json missing; export the kit with baked warps")
		return false
	for out in manifest.get("outputs", []):
		if output_id != "" and out.get("output_id") != output_id:
			continue
		var warp := Image.load_from_file(dir.path_join(out.get("warp_file")))
		var blend := Image.load_from_file(dir.path_join(out.get("blend_file")))
		if warp == null or blend == null:
			return false
		material.set_shader_parameter("warp_map", ImageTexture.create_from_image(warp))
		material.set_shader_parameter("blend_mask", ImageTexture.create_from_image(blend))
		if stage_viewport:
			material.set_shader_parameter("stage_frame", stage_viewport.get_texture())
		return true
	return false
