extends Area2D
## The chest at the end of a level.

const Tiles := preload("res://game/tiles.gd")

signal opened


func _ready() -> void:
	collision_layer = 0
	collision_mask = 2
	var shape := CollisionShape2D.new()
	var box := RectangleShape2D.new()
	box.size = Vector2(14, 14)
	shape.shape = box
	add_child(shape)
	var s := Sprite2D.new()
	s.texture = Tiles.texture("chest")
	add_child(s)
	var glint := PointLight2D.new()
	glint.texture = Game.light_texture()
	glint.color = Color("f4c542")
	glint.texture_scale = 0.6
	glint.energy = 0.6
	add_child(glint)
	body_entered.connect(func(body: Node) -> void:
		if body.has_method("hurt"):
			set_deferred("monitoring", false)
			opened.emit())
