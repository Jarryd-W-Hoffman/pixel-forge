extends Area2D
## A lantern post: dark until you reach it. Touch it to light it, fill your
## lantern and make it where you come back to.

const Tiles := preload("res://game/tiles.gd")

signal reached(post: Node)

var lit := false
var sprite: Sprite2D
var light: PointLight2D


func _ready() -> void:
	collision_layer = 0
	collision_mask = 2
	var shape := CollisionShape2D.new()
	var box := RectangleShape2D.new()
	box.size = Vector2(12, 16)
	shape.shape = box
	add_child(shape)
	sprite = Sprite2D.new()
	sprite.texture = Tiles.texture("lantern_post")
	sprite.modulate = Color(0.4, 0.4, 0.5)
	add_child(sprite)
	light = PointLight2D.new()
	light.texture = Game.light_texture()
	light.color = Color("f4c542")
	light.texture_scale = 1.1
	light.position = Vector2(0, -3)
	light.enabled = false
	add_child(light)
	body_entered.connect(_touched)


func _process(_delta: float) -> void:
	if lit:
		light.energy = 0.9 + sin(Time.get_ticks_msec() / 130.0) * 0.06


func _touched(body: Node) -> void:
	if not body.has_method("hurt"):
		return
	if not lit:
		lit = true
		sprite.modulate = Color.WHITE
		light.enabled = true
		Game.play("light")
	elif Game.oil < Game.MAX_OIL - 1.0:
		Game.play("oil")
	Game.oil = Game.MAX_OIL
	reached.emit(self)
