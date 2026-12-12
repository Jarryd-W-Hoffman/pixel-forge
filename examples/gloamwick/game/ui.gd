## The look of Gloamwick's menus, from Pixel Forge's UI kit: a theme for
## buttons, sliders and checkboxes, and helpers that make panels and text.

const BARK := Color("4a2c22")
const BROWN := Color("7a4a2e")
const CREAM := Color("fbeaa0")
const GOLD := Color("f4c542")
const ICE := Color("9fd3f0")
const LILAC := Color("a77fc2")
const WHITE := Color("f4f1ea")
const INK := Color("1a1423")


static func make_theme(font: Font) -> Theme:
	var t := Theme.new()
	t.default_font = font
	t.default_font_size = 10
	var files := {"normal": "normal", "hover": "hover", "pressed": "pressed", "focus": "hover", "disabled": "normal"}
	for state in files:
		t.set_stylebox(state, "Button", _button_box(files[state]))
	t.set_color("font_color", "Button", BARK)
	t.set_color("font_hover_color", "Button", BARK)
	t.set_color("font_focus_color", "Button", BARK)
	t.set_color("font_pressed_color", "Button", BARK)
	t.set_color("font_hover_pressed_color", "Button", BARK)
	t.set_color("font_disabled_color", "Button", Color(BARK, 0.4))
	# checkboxes: the kit's boxes, text in bark
	t.set_icon("checked", "CheckBox", load("res://export/ui/ui_kit-checkbox_on.png"))
	t.set_icon("unchecked", "CheckBox", load("res://export/ui/ui_kit-checkbox_off.png"))
	for state in ["normal", "hover", "pressed", "focus", "hover_pressed"]:
		t.set_stylebox(state, "CheckBox", _focus_box() if state == "focus" else StyleBoxEmpty.new())
	for c in ["font_color", "font_hover_color", "font_focus_color", "font_pressed_color", "font_hover_pressed_color"]:
		t.set_color(c, "CheckBox", BARK)
	t.set_constant("h_separation", "CheckBox", 6)
	# sliders: the kit's track, fill and knob
	t.set_stylebox("slider", "HSlider", _texture_box("res://export/ui/ui_kit-slider_empty.png", 1))
	t.set_stylebox("grabber_area", "HSlider", _texture_box("res://export/ui/ui_kit-slider_full.png", 1))
	t.set_stylebox("grabber_area_highlight", "HSlider", _texture_box("res://export/ui/ui_kit-slider_full.png", 1))
	t.set_stylebox("focus", "HSlider", _focus_box())
	var knob: Texture2D = load("res://export/ui/ui_kit-slider_knob.png")
	t.set_icon("grabber", "HSlider", knob)
	t.set_icon("grabber_highlight", "HSlider", knob)
	t.set_color("font_color", "Label", WHITE)
	return t


static func _button_box(state: String) -> StyleBoxTexture:
	var sb := StyleBoxTexture.new()
	sb.texture = load("res://export/ui/ui_kit-button_%s.png" % state)
	sb.texture_margin_left = 3
	sb.texture_margin_right = 3
	sb.texture_margin_top = 3
	sb.texture_margin_bottom = 4
	sb.content_margin_left = 6
	sb.content_margin_right = 6
	sb.content_margin_top = 2 if state != "pressed" else 3
	sb.content_margin_bottom = 4 if state != "pressed" else 3
	return sb


static func _texture_box(path: String, margin: int) -> StyleBoxTexture:
	var sb := StyleBoxTexture.new()
	sb.texture = load(path)
	sb.texture_margin_left = margin
	sb.texture_margin_right = margin
	sb.texture_margin_top = margin
	sb.texture_margin_bottom = margin
	return sb


static func _focus_box() -> StyleBoxFlat:
	var sb := StyleBoxFlat.new()
	sb.draw_center = false
	sb.border_color = GOLD
	sb.set_border_width_all(1)
	sb.set_expand_margin_all(2)
	return sb


## The kit's wooden-framed parchment panel, any size.
static func panel(rect: Rect2) -> NinePatchRect:
	var p := NinePatchRect.new()
	p.texture = load("res://export/ui/ui_kit-panel_9slice.png")
	p.patch_margin_left = 6
	p.patch_margin_right = 6
	p.patch_margin_top = 6
	p.patch_margin_bottom = 6
	p.position = rect.position
	p.size = rect.size
	return p


static func label(text: String, colour: Color, pos: Vector2, scale := 1) -> Label:
	var l := Label.new()
	l.text = text
	l.add_theme_color_override("font_color", colour)
	l.position = pos
	l.scale = Vector2(scale, scale)
	return l


## A label centred on x.
static func centred(text: String, colour: Color, cx: float, y: float) -> Label:
	var l := label(text, colour, Vector2.ZERO)
	l.position = Vector2(cx - text.length() * 3, y)
	return l


## A label whose right edge is at x (the font is 6 px a character).
static func right(text: String, colour: Color, x: float, y: float) -> Label:
	return label(text, colour, Vector2(x - text.length() * 6, y))


static func button(text: String, width: int, on_press: Callable) -> Button:
	var b := Button.new()
	b.text = text
	b.custom_minimum_size = Vector2(width, 15)
	b.focus_mode = Control.FOCUS_ALL
	b.pressed.connect(func() -> void:
		Game.play("confirm")
		on_press.call())
	b.focus_entered.connect(func() -> void: Game.play("select"))
	b.mouse_entered.connect(b.grab_focus)
	return b


## A column of buttons that the arrow keys and a gamepad move through.
static func menu(buttons: Array, pos: Vector2, gap := 4) -> VBoxContainer:
	var v := VBoxContainer.new()
	v.position = pos
	v.add_theme_constant_override("separation", gap)
	for b in buttons:
		v.add_child(b)
	return v


static func picture(path: String, pos: Vector2) -> TextureRect:
	var r := TextureRect.new()
	r.texture = load(path)
	r.position = pos
	return r


## A region of a picture (an icon from a sheet).
static func icon(path: String, region: Rect2) -> AtlasTexture:
	var a := AtlasTexture.new()
	a.atlas = load(path)
	a.region = region
	return a
