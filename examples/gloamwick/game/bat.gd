extends Area2D
## A bat: loops in a figure of eight around where it started. Stomp it;
## touch it any other way and it bites.

const Sheet := preload("res://game/sheet.gd")

var home: Vector2
var sprite: AnimatedSprite2D
var _t := randf() * TAU
var _dead := false


func _ready() -> void:
	home = position
	collision_layer = 0
	collision_mask = 2
	var shape := CollisionShape2D.new()
	var box := RectangleShape2D.new()
	box.size = Vector2(10, 7)
	shape.shape = box
	add_child(shape)
	sprite = AnimatedSprite2D.new()
	sprite.sprite_frames = Sheet.frames("bat")
	sprite.play("fly")
	add_child(sprite)
	body_entered.connect(_touched)


func _physics_process(delta: float) -> void:
	if _dead:
		return
	_t += delta
	var before := position.x
	position = home + Vector2(sin(_t * 0.9) * 36.0, sin(_t * 1.8) * 10.0)
	sprite.flip_h = position.x < before


func _touched(body: Node) -> void:
	if _dead or not body.has_method("hurt"):
		return
	if body.lands_on(global_position.y):
		body.bounce()
		_dead = true
		Game.play("stomp")
		var t := create_tween()
		t.tween_property(self, "position:y", position.y + 40.0, 0.4)
		t.parallel().tween_property(self, "modulate:a", 0.0, 0.4)
		t.tween_callback(queue_free)
	else:
		body.hurt(1, global_position.x)
