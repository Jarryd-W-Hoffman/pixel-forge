extends Node2D
## A level: built from its text map (see levels/make_levels.py), lit only
## by your lantern and the posts you've reached, with the HUD, pause menu
## and level-clear panel over it.

const UI := preload("res://game/ui.gd")
const Tiles := preload("res://game/tiles.gd")
const Player := preload("res://game/player.gd")
const Slime := preload("res://game/slime.gd")
const Bat := preload("res://game/bat.gd")
const Pickup := preload("res://game/pickup.gd")
const Post := preload("res://game/post.gd")
const Goal := preload("res://game/goal.gd")
const Hud := preload("res://game/hud.gd")
const Options := preload("res://game/options.gd")

const OIL_PER_SECOND := 1.8

var rows: PackedStringArray
var size_px: Vector2
var player: CharacterBody2D
var camera: Camera2D
var checkpoint: Vector2
var hud: CanvasLayer
var overlay: CanvasLayer
var done := false
var _pause_menu: VBoxContainer
var _shake := 0.0
var _since_fall := 9.0  # a splash touches several water tiles: count it once
var _demo_t := 0.0
var _demo_shot := 0.0
var _demo_foe: Node2D = null
var _demo_hold := 0.0  # how long it has stood fighting this one


func _ready() -> void:
	var info: Dictionary = Game.LEVELS[Game.level]
	rows = FileAccess.get_file_as_string(info["file"]).strip_edges(false, true).split("\n")
	var width := 0
	for r in rows:
		width = maxi(width, r.length())
	size_px = Vector2(width * 16, rows.size() * 16)
	_background()
	_build(width)
	var dark: float = info["dark"]
	var night := CanvasModulate.new()
	night.color = Color(dark, dark, minf(dark + 0.18, 1.0))
	add_child(night)
	camera = Camera2D.new()
	camera.limit_left = 0
	camera.limit_top = 0
	camera.limit_right = int(size_px.x)
	camera.limit_bottom = int(size_px.y)
	camera.position_smoothing_enabled = true
	camera.position_smoothing_speed = 8.0
	player.add_child(camera)
	hud = Hud.new()
	hud.level_name = info["name"]
	add_child(hud)
	if Game.level == 0:
		_tip("X: SWORD    C: BOW (MIND YOUR ARROWS)")
	overlay = CanvasLayer.new()
	overlay.layer = 10
	overlay.process_mode = Node.PROCESS_MODE_ALWAYS
	add_child(overlay)


## A line of help along the bottom that fades after a few seconds.
func _tip(text: String) -> void:
	var layer := CanvasLayer.new()
	layer.layer = 4
	add_child(layer)
	var l := UI.centred(text, UI.CREAM, 160, 166)
	l.theme = Game.theme
	layer.add_child(l)
	var t := create_tween()
	t.tween_interval(5.0)
	t.tween_property(l, "modulate:a", 0.0, 1.0)
	t.tween_callback(layer.queue_free)


func _background() -> void:
	# sky fixed to the screen; far and near hills drift slower than the ground
	for layer in [["sky", 0.0], ["hills_far", 0.15], ["hills_near", 0.35]]:
		var p := Parallax2D.new()
		p.scroll_scale = Vector2(layer[1], 0.0)
		if layer[1] > 0.0:
			p.repeat_size = Vector2(320, 0)
			p.repeat_times = 3
		var s := Sprite2D.new()
		s.texture = load("res://export/game/%s.png" % layer[0])
		s.centered = false
		p.add_child(s)
		add_child(p)


func _build(width: int) -> void:
	var map := TileMapLayer.new()
	map.tile_set = Tiles.make()
	add_child(map)
	var things := Node2D.new()
	for y in rows.size():
		for x in width:
			var ch := rows[y][x] if x < rows[y].length() else "."
			var at := Vector2(x * 16 + 8, y * 16 + 8)
			if Tiles.CHARS.has(ch):
				map.set_cell(Vector2i(x, y), 0, Tiles.coords(Tiles.CHARS[ch]))
				if ch == "^":
					_hazard(at + Vector2(0, 4), Vector2(14, 7), "spikes")
				elif ch == "~" or ch == "w":
					_hazard(at + Vector2(0, 3), Vector2(16, 10), "water")
				continue
			match ch:
				"@":
					player = Player.new()
					player.level = self
					player.position = at
					checkpoint = at
				"o", "$", "*", "a":
					var p := Pickup.new()
					p.kind = {"o": "coin", "$": "gem", "*": "oil", "a": "arrows"}[ch]
					p.position = at
					things.add_child(p)
				"S":
					var s := Slime.new()
					s.position = at
					things.add_child(s)
				"V":
					var b := Bat.new()
					b.position = at
					things.add_child(b)
				"l":
					var post := Post.new()
					post.position = at
					post.reached.connect(func(p: Node) -> void: checkpoint = p.position)
					things.add_child(post)
				"X":
					var g := Goal.new()
					g.position = at
					g.opened.connect(_clear)
					things.add_child(g)
	add_child(things)
	add_child(player)


func _hazard(at: Vector2, size: Vector2, kind: String) -> void:
	var a := Area2D.new()
	a.collision_layer = 0
	a.collision_mask = 2
	a.position = at
	var shape := CollisionShape2D.new()
	var box := RectangleShape2D.new()
	box.size = size
	shape.shape = box
	a.add_child(shape)
	a.body_entered.connect(func(body: Node) -> void:
		if body != player or done:
			return
		if kind == "spikes":
			player.hurt(1, player.global_position.x - player.velocity.x)
			player.velocity.y = -200.0
		else:
			Game.play("splash")
			_fell())
	add_child(a)


func _physics_process(delta: float) -> void:
	if done:
		return
	if Game.demo:
		_autopilot(delta)
	Game.time += delta
	_since_fall += delta
	Game.oil -= OIL_PER_SECOND * delta
	if Game.oil <= 0.0:
		Game.oil = 0.0
		lose("oil")
		return
	if player.global_position.y > size_px.y + 24.0:
		_fell()
	if _shake > 0.0:
		_shake -= delta
		camera.offset = Vector2(randf_range(-2, 2), randf_range(-2, 2)).round() if Game.shake else Vector2.ZERO
	else:
		camera.offset = Vector2.ZERO


## Into water or off the bottom: lose a heart, back to the last lantern post.
func _fell() -> void:
	if _since_fall < 0.5:
		return
	_since_fall = 0.0
	Game.hp -= 2
	shake(0.3)
	if Game.hp <= 0:
		lose("hearts")
		return
	Game.play("hurt")
	player.global_position = checkpoint
	player.velocity = Vector2.ZERO
	player.invulnerable = 1.2


func shake(seconds: float) -> void:
	_shake = seconds


## A blow lands: everything stops for a moment, so it feels solid.
func hitstop() -> void:
	shake(0.08)
	if not Game.hitstop:
		return
	Engine.time_scale = 0.05
	await get_tree().create_timer(0.06, true, false, true).timeout
	Engine.time_scale = 1.0


func _exit_tree() -> void:
	Engine.time_scale = 1.0


func lose(why: String) -> void:
	if done:
		return
	done = true
	Game.play("lose")
	player.set_physics_process(false)
	var t := create_tween()
	t.tween_property(player.light, "energy", 0.0, 0.8)
	t.tween_callback(func() -> void: Game.lose(why))


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("pause") and not done:
		_pause(not get_tree().paused)
		get_viewport().set_input_as_handled()


func _pause(on: bool) -> void:
	get_tree().paused = on
	for c in overlay.get_children():
		c.queue_free()
	if not on:
		return
	var root := Control.new()
	root.theme = Game.theme
	root.set_anchors_preset(Control.PRESET_FULL_RECT)
	overlay.add_child(root)
	var dim := ColorRect.new()
	dim.color = Color(0.06, 0.04, 0.09, 0.6)
	dim.set_anchors_preset(Control.PRESET_FULL_RECT)
	root.add_child(dim)
	root.add_child(UI.panel(Rect2(98, 30, 124, 120)))
	root.add_child(UI.picture("res://export/game/banners-paused.png", Vector2(160 - 38, 38)))
	var m := UI.menu([
		UI.button("RESUME", 88, func() -> void: _pause(false)),
		UI.button("OPTIONS", 88, func() -> void: _options(root)),
		UI.button("RESTART LEVEL", 88, func() -> void: Game.start_level()),
		UI.button("QUIT TO TITLE", 88, func() -> void: Game.to_title()),
	], Vector2(116, 66))
	root.add_child(m)
	_pause_menu = m
	m.get_child(0).grab_focus()


func _options(root: Control) -> void:
	var o := Options.new()
	o.closed.connect(func() -> void: _pause_menu.get_child(1).grab_focus())
	root.add_child(o)


## The chest: a panel with how it went, then on to the next level.
func _clear() -> void:
	done = true
	Game.play("clear")
	player.set_physics_process(false)
	player.sprite.play("idle")
	var root := Control.new()
	root.theme = Game.theme
	root.set_anchors_preset(Control.PRESET_FULL_RECT)
	overlay.add_child(root)
	root.add_child(UI.panel(Rect2(90, 40, 140, 100)))
	root.add_child(UI.picture("res://export/game/banners-level_clear.png", Vector2(160 - 75, 26)))
	root.add_child(UI.label("COINS", UI.BARK, Vector2(104, 56)))
	root.add_child(UI.right(str(Game.coins), UI.BROWN, 220, 56))
	root.add_child(UI.label("GEMS", UI.BARK, Vector2(104, 68)))
	root.add_child(UI.right(str(Game.gems), UI.BROWN, 220, 68))
	root.add_child(UI.label("OIL LEFT", UI.BARK, Vector2(104, 80)))
	root.add_child(UI.right("%d%%" % int(Game.oil), UI.BROWN, 220, 80))
	root.add_child(UI.label("TIME", UI.BARK, Vector2(104, 92)))
	root.add_child(UI.right("%d:%02d" % [int(Game.time) / 60, int(Game.time) % 60], UI.BROWN, 220, 92))
	var last := Game.level == Game.LEVELS.size() - 1
	var b := UI.button("FINISH" if last else "NEXT LEVEL", 80, Game.next_level)
	var m := UI.menu([b], Vector2(120, 114))
	root.add_child(m)
	b.grab_focus()
	if Game.demo:
		get_tree().create_timer(2.0).timeout.connect(Game.next_level)


## GLOAMWICK_DEMO=1: plays itself (for recording the README's clip). It runs
## right, jumps gaps and walls, and stops to fight what's in its way: an arrow
## while something is in line further off, the sword once it's close.
func _autopilot(delta: float) -> void:
	_demo_t += delta
	var foe: Node2D = null
	for e in get_tree().get_nodes_in_group("enemies"):
		if e._dead:
			continue
		var d: Vector2 = e.global_position - player.global_position
		# only what it can hit: level with it (the bow) or within the sword's reach
		var in_line := d.x > 0.0 and d.x < 110.0 and absf(d.y) < 9.0
		var in_reach := d.x > -4.0 and d.x < 26.0 and absf(d.y) < 18.0
		if (in_line or in_reach) and (foe == null or d.x < foe.global_position.x - player.global_position.x):
			foe = e
	if foe != _demo_foe:
		_demo_foe = foe
		_demo_hold = 0.0
	var fighting := foe != null and player.is_on_floor() and _demo_hold < 2.5
	if fighting:
		_demo_hold += delta
		var d: Vector2 = foe.global_position - player.global_position
		if d.x < 26.0 and absf(d.y) < 18.0:
			player.attack()
		elif absf(d.y) < 9.0 and Game.arrows > 0 and _demo_t - _demo_shot > 0.7:
			_demo_shot = _demo_t
			player.shoot()
	var go_right := _demo_t > 0.6 and not fighting
	if go_right and not Input.is_action_pressed("right"):
		Input.action_press("right")
	elif not go_right and Input.is_action_pressed("right"):
		Input.action_release("right")
	if fighting:
		if Input.is_action_pressed("jump"):
			Input.action_release("jump")
		return
	# swing at anything met on the move
	if foe != null and foe.global_position.x - player.global_position.x < 24.0:
		player.attack()
	var ahead := player.global_position + Vector2(18, 0)
	var cell := Vector2i(ahead / 16.0)
	var under := Vector2i((player.global_position + Vector2(14, 14)) / 16.0)
	var wants_jump := false
	if player.is_on_floor():
		var row: String = rows[clampi(under.y, 0, rows.size() - 1)]
		var below := row[clampi(under.x, 0, row.length() - 1)] if under.x < row.length() else "."
		var front: String = rows[clampi(cell.y, 0, rows.size() - 1)]
		var block := front[clampi(cell.x, 0, front.length() - 1)] if cell.x < front.length() else "."
		wants_jump = below in [".", "~", "w"] or block in ["g", "L", "R", "c", "#", "m", "s", "[", "^"]
	if wants_jump and not Input.is_action_pressed("jump"):
		Input.action_press("jump")
	elif not wants_jump and Input.is_action_pressed("jump") and player.velocity.y > 40.0:
		Input.action_release("jump")
