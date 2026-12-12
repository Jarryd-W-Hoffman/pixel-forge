extends Node2D
## The end: the hero safe, lantern lit, and how the run went.

const UI := preload("res://game/ui.gd")
const Sheet := preload("res://game/sheet.gd")


func _ready() -> void:
	for name in ["sky", "hills_far", "hills_near"]:
		var s := Sprite2D.new()
		s.texture = load("res://export/game/%s.png" % name)
		s.centered = false
		add_child(s)
	var hero := AnimatedSprite2D.new()
	hero.sprite_frames = Sheet.frames("hero")
	hero.play("idle")
	hero.position = Vector2(160, 150)
	add_child(hero)
	var lamp := PointLight2D.new()
	lamp.texture = Game.light_texture()
	lamp.color = Color("ffd97a")
	lamp.texture_scale = 1.8
	lamp.position = Vector2(162, 150)
	add_child(lamp)
	var night := CanvasModulate.new()
	night.color = Color(0.55, 0.55, 0.72)
	add_child(night)
	var layer := CanvasLayer.new()
	add_child(layer)
	var ui := Control.new()
	ui.theme = Game.theme
	ui.set_anchors_preset(Control.PRESET_FULL_RECT)
	layer.add_child(ui)
	ui.add_child(UI.picture("res://export/game/banners-the_end.png", Vector2(160 - 44, 16)))
	ui.add_child(UI.centred("THE LANTERN STILL BURNS.", UI.ICE, 160, 40))
	ui.add_child(UI.panel(Rect2(100, 54, 120, 46)))
	ui.add_child(UI.label("COINS", UI.BARK, Vector2(110, 60)))
	ui.add_child(UI.right(str(Game.coins), UI.BROWN, 212, 60))
	ui.add_child(UI.label("GEMS", UI.BARK, Vector2(110, 71)))
	ui.add_child(UI.right("%d / %d" % [Game.gems, Game.total_gems()], UI.BROWN, 212, 71))
	ui.add_child(UI.label("TIME", UI.BARK, Vector2(110, 82)))
	ui.add_child(UI.right("%d:%02d" % [int(Game.time) / 60, int(Game.time) % 60], UI.BROWN, 212, 82))
	ui.add_child(UI.centred("THANKS FOR PLAYING", UI.CREAM, 160, 106))
	var b := UI.button("TITLE", 60, Game.to_title)
	b.position = Vector2(130, 120)
	ui.add_child(b)
	b.grab_focus()
	Game.play("clear")
