extends Node2D
## The title screen: dusk hills drifting by, the hero at a campfire, the
## logo and the main menu.

const UI := preload("res://game/ui.gd")
const Tiles := preload("res://game/tiles.gd")
const Sheet := preload("res://game/sheet.gd")
const Options := preload("res://game/options.gd")

var _fire_light: PointLight2D
var _menu: VBoxContainer
var _ui: Control


func _ready() -> void:
	var drift := [["sky", 0.0], ["hills_far", -3.0], ["hills_near", -8.0]]
	for layer in drift:
		var p := Parallax2D.new()
		p.autoscroll = Vector2(layer[1], 0)
		if layer[1] != 0.0:
			p.repeat_size = Vector2(320, 0)
			p.repeat_times = 3
		var s := Sprite2D.new()
		s.texture = load("res://export/game/%s.png" % layer[0])
		s.centered = false
		p.add_child(s)
		add_child(p)
	# a strip of meadow to sit on
	var map := TileMapLayer.new()
	map.tile_set = Tiles.make()
	for x in 21:
		map.set_cell(Vector2i(x, 9), 0, Tiles.coords("grass"))
		map.set_cell(Vector2i(x, 10), 0, Tiles.coords("dirt"))
		map.set_cell(Vector2i(x, 11), 0, Tiles.coords("dirt_deep"))
	map.position = Vector2(0, -12)
	add_child(map)
	var hero := AnimatedSprite2D.new()
	hero.sprite_frames = Sheet.frames("hero")
	hero.play("idle")
	hero.position = Vector2(70, 124)
	add_child(hero)
	var fire := AnimatedSprite2D.new()
	fire.sprite_frames = Sheet.frames("campfire")
	fire.play("burn")
	fire.position = Vector2(96, 116)
	add_child(fire)
	var night := CanvasModulate.new()
	night.color = Color(0.7, 0.68, 0.85)
	add_child(night)
	_fire_light = PointLight2D.new()
	_fire_light.texture = Game.light_texture()
	_fire_light.color = Color("e8743b")
	_fire_light.texture_scale = 1.3
	_fire_light.position = Vector2(96, 122)
	add_child(_fire_light)

	var layer := CanvasLayer.new()
	add_child(layer)
	_ui = Control.new()
	_ui.theme = Game.theme
	_ui.set_anchors_preset(Control.PRESET_FULL_RECT)
	layer.add_child(_ui)
	_ui.add_child(UI.picture("res://export/game/logo.png", Vector2(40, 8)))
	_ui.add_child(UI.panel(Rect2(194, 72, 100, 86)))
	var buttons := [UI.button("NEW GAME", 76, Game.new_game)]
	var cont := UI.button("CONTINUE", 76, Game.continue_game)
	cont.disabled = not Game.has_save()
	buttons.append(cont)
	buttons.append(UI.button("OPTIONS", 76, _options))
	if OS.get_name() != "Web":
		buttons.append(UI.button("QUIT", 76, func() -> void: get_tree().quit()))
	_menu = UI.menu(buttons, Vector2(206, 80), 3)
	_ui.add_child(_menu)
	_ui.add_child(UI.label("MOVE: ARROWS  JUMP: Z  SWORD: X  BOW: C  PAUSE: ESC", UI.LILAC, Vector2(7, 168)))
	(buttons[1] if Game.has_save() else buttons[0]).grab_focus()
	if Game.demo:
		get_tree().create_timer(2.5).timeout.connect(Game.new_game)


func _process(_delta: float) -> void:
	_fire_light.energy = 0.9 + sin(Time.get_ticks_msec() / 70.0) * 0.08 + sin(Time.get_ticks_msec() / 23.0) * 0.04


func _options() -> void:
	var o := Options.new()
	o.closed.connect(func() -> void: _menu.get_child(2).grab_focus())
	_ui.add_child(o)
