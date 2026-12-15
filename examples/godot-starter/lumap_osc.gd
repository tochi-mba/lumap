## lumap's OSC both ways for Godot 4, with no add-ons.
##
## Listens on `listen_port` (lumap's Vision OSC port, 9001 by default) for what the room camera
## and the phone remote's gamepad send, and sends rumble and light-bar commands to lumap's own
## OSC port (9000 by default; turn OSC Listen on in lumap).
##
## /game/lightbar sets the controller light only while the game runs: lumap's Room Lamp
## settings are never changed, and "release" (sent on exit) hands the light back to the room.
class_name LumapOsc
extends Node

signal zone_changed(zone_id: String, value: float)
## A light and a hand where they are on the stage, 0..1 from the top left. `seen` is false once
## when it is gone.
signal stage_point(position: Vector2, seen: bool)
signal stage_hand(position: Vector2, pinching: bool, seen: bool)
## Every controller in a player's seat in lumap, by seat from 1.
signal player_here(seat: int, here: bool)
signal player_colour(seat: int, colour: Color)
signal player_moved(seat: int, stick: Vector2)
signal player_pressed(seat: int, down: bool)
## The same light and hand in the camera's own picture, which is not the stage.
signal point_moved(position: Vector2, strength: float)
signal hand_moved(position: Vector2, pinching: float)
signal gamepad_steer(value: float)
signal gamepad_pointer(value: float)
signal gamepad_launch
signal gamepad_restart

@export var listen_port: int = 9001
@export var lumap_host: String = "127.0.0.1"
@export var lumap_port: int = 9000

var _in := PacketPeerUDP.new()
var _out := PacketPeerUDP.new()


func _ready() -> void:
	var err := _in.bind(listen_port, "127.0.0.1")
	if err != OK:
		push_warning("LumapOsc: cannot listen on port %d (is lumap listening there too?)" % listen_port)
	_out.set_dest_address(lumap_host, lumap_port)


func _exit_tree() -> void:
	rumble("stop")
	lightbar("release")
	_in.close()
	_out.close()


func _process(_delta: float) -> void:
	while _in.get_available_packet_count() > 0:
		var msg := _parse(_in.get_packet())
		if msg.is_empty():
			continue
		var addr: String = msg[0]
		var args: Array = msg[1]
		if addr.begins_with("/lumap/zone/") and args.size() >= 1:
			zone_changed.emit(addr.substr(12), float(args[0]))
		elif addr == "/lumap/hello":
			_send("/game/hello", "godot")
		elif addr == "/lumap/stage/point/0" and args.size() >= 4:
			stage_point.emit(Vector2(args[0], args[1]), args[3] > 0.5)
		elif addr == "/lumap/stage/hand/0" and args.size() >= 4:
			stage_hand.emit(Vector2(args[0], args[1]), args[2] > 0.5, args[3] > 0.5)
		elif addr.begins_with("/lumap/player/") and args.size() >= 1:
			_hear_player(addr, args)
		elif addr == "/lumap/point/0" and args.size() >= 3:
			point_moved.emit(Vector2(args[0], args[1]), float(args[2]))
		elif addr == "/lumap/hand/0" and args.size() >= 3:
			hand_moved.emit(Vector2(args[0], args[1]), float(args[2]))
		elif addr == "/lumap/gamepad/steer" and args.size() >= 1:
			gamepad_steer.emit(clampf(args[0], -1.0, 1.0))
		elif addr == "/lumap/gamepad/pointer" and args.size() >= 1:
			gamepad_pointer.emit(clampf(args[0], 0.0, 1.0))
		elif addr == "/lumap/gamepad/launch":
			gamepad_launch.emit()
		elif addr == "/lumap/gamepad/restart":
			gamepad_restart.emit()


func _hear_player(addr: String, args: Array) -> void:
	var parts := addr.split("/")
	if parts.size() != 5 or not parts[3].is_valid_int():
		return
	var seat := parts[3].to_int()
	match parts[4]:
		"here":
			player_here.emit(seat, args[0] > 0.5)
		"press":
			player_pressed.emit(seat, args[0] > 0.5)
		"move":
			if args.size() >= 2:
				player_moved.emit(seat, Vector2(args[0], args[1]))
		"colour":
			if args.size() >= 3:
				player_colour.emit(seat, Color(args[0], args[1], args[2]))


## Rumble: a preset ("tap", "brick", "portal", "door", "heavy", "heartbeat", "max", "stop"),
## "left,right,ms[,hz]", or "clip:<name>".
func rumble(spec: String) -> void:
	_send("/game/rumble", spec)


## Light bar: a colour name, "#RRGGBB", "r,g,b[,on,off]", "black", or "release".
func lightbar(spec: String) -> void:
	_send("/game/lightbar", spec)


func _send(address: String, text: String) -> void:
	var buf := PackedByteArray()
	buf.append_array(_pad(address.to_utf8_buffer()))
	buf.append_array(_pad(",s".to_utf8_buffer()))
	buf.append_array(_pad(text.to_utf8_buffer()))
	_out.put_packet(buf)


static func _pad(bytes: PackedByteArray) -> PackedByteArray:
	var out := bytes.duplicate()
	out.append(0)
	while out.size() % 4 != 0:
		out.append(0)
	return out


static func _read_string(data: PackedByteArray, at: int) -> Array:
	var end := at
	while end < data.size() and data[end] != 0:
		end += 1
	if end >= data.size():
		return []
	var text := data.slice(at, end).get_string_from_utf8()
	return [text, (end + 1 + 3) & ~3]


## [address, args] of one OSC message, or [] when it is not one lumap sends.
static func _parse(data: PackedByteArray) -> Array:
	var a := _read_string(data, 0)
	if a.is_empty():
		return []
	var t := _read_string(data, a[1])
	if t.is_empty() or not String(t[0]).begins_with(","):
		return []
	var at: int = t[1]
	var args: Array = []
	for tag in String(t[0]).substr(1):
		if tag == "f" and at + 4 <= data.size():
			var be := data.slice(at, at + 4)
			be.reverse()
			args.append(be.decode_float(0))
			at += 4
		else:
			return []
	return [a[0], args]
