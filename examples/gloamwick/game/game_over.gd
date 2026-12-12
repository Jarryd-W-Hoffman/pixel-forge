extends Control
## Game over: the lantern has gone out (or the hearts have).

const UI := preload("res://game/ui.gd")


func _ready() -> void:
	set_anchors_preset(Control.PRESET_FULL_RECT)
	theme = Game.theme
	var bg := ColorRect.new()
	bg.color = Color("0f0b16")
	bg.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(bg)
	# the lantern, out, three times its size, smoke rising
	var lamp := TextureRect.new()
	lamp.texture = UI.icon("res://export/ui/items.png", Rect2(131, 2, 10, 12))
	lamp.position = Vector2(145, 14)
	lamp.scale = Vector2(3, 3)
	lamp.modulate = Color(0.35, 0.35, 0.45)
	add_child(lamp)
	for i in 6:
		var puff := ColorRect.new()
		puff.color = Color(0.43, 0.42, 0.49, 0.8 - i * 0.12)
		puff.size = Vector2(2, 2)
		puff.position = Vector2(159 + [0, 1, -1, -2, 0, 2][i], 10 - i * 3)
		add_child(puff)
	add_child(UI.picture("res://export/game/banners-game_over.png", Vector2(160 - 56, 58)))
	var why := "THE LANTERN FLICKERS OUT..." if Game.lost_to == "oil" else "YOUR LIGHT FADES..."
	add_child(UI.centred(why, UI.LILAC, 160, 84))
	add_child(UI.panel(Rect2(100, 98, 120, 34)))
	add_child(UI.label("COINS", UI.BARK, Vector2(110, 104)))
	add_child(UI.right(str(Game.coins), UI.BROWN, 212, 104))
	add_child(UI.label("LEVEL", UI.BARK, Vector2(110, 115)))
	add_child(UI.right(Game.LEVELS[Game.level]["name"].substr(0, 3), UI.BROWN, 212, 115))
	var retry := UI.button("RETRY", 60, Game.start_level)
	var title := UI.button("TITLE", 60, Game.to_title)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	row.position = Vector2(96, 144)
	row.add_child(retry)
	row.add_child(title)
	add_child(row)
	retry.grab_focus()
