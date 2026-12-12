extends Control
## The options panel, over whatever opened it: music and sound volume,
## full screen and screen shake. Saved as you change them.

const UI := preload("res://game/ui.gd")

signal closed


func _ready() -> void:
	set_anchors_preset(Control.PRESET_FULL_RECT)
	var dim := ColorRect.new()
	dim.color = Color(0.06, 0.04, 0.09, 0.5)
	dim.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(dim)
	add_child(UI.panel(Rect2(64, 20, 192, 140)))
	add_child(UI.picture("res://export/game/banners-options.png", Vector2(160 - 44, 28)))
	var music := _slider("MUSIC", 56, Game.music_volume, func(v: float) -> void: Game.music_volume = v)
	var sound := _slider("SOUND", 72, Game.sound_volume, func(v: float) -> void:
		Game.sound_volume = v
		Game.play("coin"))
	var full := _check("FULL SCREEN", 92, Game.fullscreen, func(on: bool) -> void: Game.fullscreen = on)
	var shake := _check("SCREEN SHAKE", 108, Game.shake, func(on: bool) -> void: Game.shake = on)
	var back := UI.button("BACK", 64, close)
	back.position = Vector2(128, 134)
	add_child(back)
	music.grab_focus()
	# up and down go through everything in order
	var order: Array[Control] = [music, sound, full, shake, back]
	for i in order.size():
		order[i].focus_neighbor_bottom = order[(i + 1) % order.size()].get_path()
		order[i].focus_neighbor_top = order[(i - 1 + order.size()) % order.size()].get_path()


func _slider(text: String, y: int, value: float, set_value: Callable) -> HSlider:
	add_child(UI.label(text, UI.BARK, Vector2(82, y - 3)))
	var s := HSlider.new()
	s.min_value = 0.0
	s.max_value = 1.0
	s.step = 0.05
	s.value = value
	s.position = Vector2(140, y)
	s.size = Vector2(96, 8)
	s.value_changed.connect(func(v: float) -> void:
		set_value.call(v)
		Game.apply_settings()
		Game.save_settings())
	add_child(s)
	return s


func _check(text: String, y: int, on: bool, set_value: Callable) -> CheckBox:
	var c := CheckBox.new()
	c.text = text
	c.button_pressed = on
	c.position = Vector2(80, y)
	c.toggled.connect(func(v: bool) -> void:
		set_value.call(v)
		Game.play("select")
		Game.apply_settings()
		Game.save_settings())
	add_child(c)
	return c


func close() -> void:
	closed.emit()
	queue_free()


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("ui_cancel") or event.is_action_pressed("pause"):
		get_viewport().set_input_as_handled()
		close()
