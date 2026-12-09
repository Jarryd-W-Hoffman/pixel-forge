extends Node
## Pixel Forge live preview.
##
## While the game runs (debug builds only), it connects to Pixel Forge on
## this computer. A moment after you change a sprite there, the new art
## appears here, without restarting: the animation that's playing keeps
## playing.
##
## Sprites are found by what they show:
## - an AnimatedSprite2D or AnimatedSprite3D using the SpriteFrames (.tres)
##   a Godot sync target writes;
## - a Sprite2D, Sprite3D or TextureRect using a synced PNG (the first
##   frame) or sprite sheet;
## - any of those with the metadata "pixel_forge" set to the sprite's name
##   (its .pxf file's name, without .pxf).
## For anything else, use `updated` or `frames_for()`.
##
## Pixel Forge must have Live link on (File > Sync to game).

## A sprite arrived: its name, its animations, and the whole sheet.
signal updated(sprite_name: String, frames: SpriteFrames, sheet: Texture2D)

const DEFAULT_PORT := 47110
## The port Pixel Forge listens on. PIXEL_FORGE_LIVE_PORT overrides it.
var port := DEFAULT_PORT
## Whether Pixel Forge is connected now.
var connected := false

var _peer: StreamPeerTCP
var _buffer := PackedByteArray()
var _retry := 0.0
## name -> the latest message's info and sheet image
var _latest := {}
## name -> SpriteFrames at 1x
var _frames := {}


func _ready() -> void:
	if not OS.is_debug_build():
		set_process(false)
		return
	process_mode = Node.PROCESS_MODE_ALWAYS
	var env := OS.get_environment("PIXEL_FORGE_LIVE_PORT")
	if env.is_valid_int():
		port = env.to_int()
	get_tree().node_added.connect(_on_node_added)


## The latest animations of a sprite, by name, or null if none arrived.
func frames_for(sprite_name: String) -> SpriteFrames:
	return _frames.get(sprite_name)


func _process(delta: float) -> void:
	if _peer == null:
		_retry -= delta
		if _retry > 0.0:
			return
		_retry = 1.0
		_peer = StreamPeerTCP.new()
		if _peer.connect_to_host("127.0.0.1", port) != OK:
			_peer = null
			return
	_peer.poll()
	match _peer.get_status():
		StreamPeerTCP.STATUS_CONNECTING:
			pass
		StreamPeerTCP.STATUS_CONNECTED:
			if not connected:
				connected = true
				print("Pixel Forge live preview: connected")
			var n := _peer.get_available_bytes()
			if n > 0:
				var got := _peer.get_partial_data(n)
				if got[0] == OK:
					_buffer.append_array(got[1])
			while _peer != null and _read_message():
				pass
		_:
			_drop()


func _drop() -> void:
	if connected:
		print("Pixel Forge live preview: disconnected")
	connected = false
	_peer = null
	_buffer.clear()


func _u32(at: int) -> int:
	return (_buffer[at] << 24) | (_buffer[at + 1] << 16) | (_buffer[at + 2] << 8) | _buffer[at + 3]


## Take one whole message off the buffer, if there is one.
func _read_message() -> bool:
	if _buffer.size() < 8:
		return false
	if _buffer.slice(0, 4).get_string_from_ascii() != "PFL1":
		push_warning("Pixel Forge live preview: not a Pixel Forge message")
		_peer.disconnect_from_host()
		_drop()
		return false
	var n := _u32(4)
	if _buffer.size() < 12 + n:
		return false
	var p := _u32(8 + n)
	if _buffer.size() < 12 + n + p:
		return false
	var info = JSON.parse_string(_buffer.slice(8, 8 + n).get_string_from_utf8())
	var png := _buffer.slice(12 + n, 12 + n + p)
	_buffer = _buffer.slice(12 + n + p)
	if info is Dictionary:
		_apply(info, png)
	return true


func _apply(info: Dictionary, png: PackedByteArray) -> void:
	var image := Image.new()
	if image.load_png_from_buffer(png) != OK:
		push_warning("Pixel Forge live preview: couldn't read the sheet")
		return
	var sprite_name: String = info.get("name", "")
	var built := {}
	_latest[sprite_name] = {"info": info, "image": image, "built": built}
	var one := _built(info, image, 1, built)
	_frames[sprite_name] = one.frames
	for node in get_tree().root.find_children("*", "", true, false):
		_swap(node, info, image, built)
	updated.emit(sprite_name, one.frames, one.sheet)


## The sprite's textures and animations at `scale`, made once per message.
func _built(info: Dictionary, image: Image, scale: int, built: Dictionary) -> Dictionary:
	if built.has(scale):
		return built[scale]
	var img := image
	if scale > 1:
		img = image.duplicate()
		img.resize(image.get_width() * scale, image.get_height() * scale, Image.INTERPOLATE_NEAREST)
	var sheet := ImageTexture.create_from_image(img)
	var w := int(info.width) * scale
	var h := int(info.height) * scale
	var textures := []
	for f in info.frames:
		var at := AtlasTexture.new()
		at.atlas = sheet
		at.region = Rect2(int(f.x) * scale, int(f.y) * scale, w, h)
		textures.append(at)
	var frames := SpriteFrames.new()
	var has_default := false
	for a in info.animations:
		var anim := StringName(a.name)
		if anim == &"default":
			has_default = true
		elif not frames.has_animation(anim):
			frames.add_animation(anim)
		frames.set_animation_speed(anim, 1.0)
		frames.set_animation_loop(anim, true)
		for i in a.frames:
			frames.add_frame(anim, textures[int(i)], float(info.frames[int(i)].duration))
	if not has_default and frames.has_animation(&"default"):
		frames.remove_animation(&"default")
	var first := ImageTexture.create_from_image(img.get_region(Rect2i(textures[0].region)))
	for t in [frames, sheet, first]:
		t.set_meta("pixel_forge", info.name)
		t.set_meta("pixel_forge_scale", scale)
	sheet.set_meta("pixel_forge_kind", "sheet")
	first.set_meta("pixel_forge_kind", "png")
	built[scale] = {"frames": frames, "sheet": sheet, "first": first}
	return built[scale]


## Which of the sprite's targets `res` is: its kind and scale, or {}.
func _target(info: Dictionary, res: Resource) -> Dictionary:
	if res == null:
		return {}
	if res.get_meta("pixel_forge", "") == info.name:
		return {"kind": res.get_meta("pixel_forge_kind", ""), "scale": res.get_meta("pixel_forge_scale", 1)}
	if res.resource_path == "":
		return {}
	for t in info.get("targets", []):
		if t.res == res.resource_path:
			return {"kind": t.kind, "scale": int(t.scale)}
		if t.has("sheet") and t.sheet == res.resource_path:
			return {"kind": "sheet", "scale": int(t.scale)}
	return {}


func _swap(node: Node, info: Dictionary, image: Image, built: Dictionary) -> void:
	var named: bool = node.get_meta("pixel_forge", "") == info.name
	if node is AnimatedSprite2D or node is AnimatedSprite3D:
		var t := _target(info, node.sprite_frames)
		if t.is_empty() and not named:
			return
		var made := _built(info, image, t.get("scale", 1), built)
		var anim: StringName = node.animation
		var frame: int = node.frame
		var progress: float = node.frame_progress
		var playing: bool = node.is_playing()
		node.sprite_frames = made.frames
		if not made.frames.has_animation(anim):
			anim = made.frames.get_animation_names()[0]
			frame = 0
		node.animation = anim
		if playing:
			node.play(anim)
		node.set_frame_and_progress(mini(frame, made.frames.get_frame_count(anim) - 1), progress)
	elif node is Sprite2D or node is Sprite3D or node is TextureRect:
		var t := _target(info, node.texture)
		if t.is_empty() and not named:
			return
		var made := _built(info, image, t.get("scale", 1), built)
		node.texture = made.sheet if t.get("kind", "png") == "sheet" else made.first


## Sprites that appear later (a new enemy, the next level) get the new art too.
func _on_node_added(node: Node) -> void:
	if _latest.is_empty():
		return
	if node is AnimatedSprite2D or node is AnimatedSprite3D or node is Sprite2D or node is Sprite3D or node is TextureRect:
		_swap_later.call_deferred(node)


func _swap_later(node: Node) -> void:
	if not is_instance_valid(node):
		return
	for sprite_name in _latest:
		var l: Dictionary = _latest[sprite_name]
		_swap(node, l.info, l.image, l.built)
