extends Area2D
## An arrow from the hero's bow. It flies a little downward, hurts the first
## enemy it meets, and sticks where it hits a wall, where you can pick it up again.

const Sheet := preload("res://game/sheet.gd")
const SPEED := 240.0
const DROP := 110.0  # gravity on the arrow, per second²

var velocity := Vector2.ZERO
var frozen := false  # held still (for a staged picture)
var stuck := false
var _age := 0.0
var _shape: CollisionShape2D


func _ready() -> void:
	add_to_group("arrows")
	collision_layer = 0
	collision_mask = 1 | 4 | 8  # tiles, slimes, bats
	_shape = CollisionShape2D.new()
	var box := RectangleShape2D.new()
	box.size = Vector2(6, 2)
	_shape.shape = box
	_shape.position = Vector2(3, 0)
	add_child(_shape)
	var s := AnimatedSprite2D.new()
	s.sprite_frames = Sheet.frames("arrow")
	s.play("fly")
	s.offset = Vector2(-2, 0)
	add_child(s)
	if velocity != Vector2.ZERO and not frozen:
		velocity = velocity.normalized() * SPEED
	rotation = velocity.angle()
	body_entered.connect(_hit_body)
	area_entered.connect(_hit_area)


func _physics_process(delta: float) -> void:
	_age += delta
	if stuck:
		# collectable once it has settled (not the instant it lands at your feet)
		if _age > 0.5:
			for body in get_overlapping_bodies():
				if body.has_method("hurt"):
					Game.arrows = mini(Game.arrows + 1, Game.MAX_ARROWS)
					Game.play("arrows")
					queue_free()
					return
		if _age > 8.0:
			modulate.a = maxf(0.0, 1.0 - (_age - 8.0))
			if _age > 9.0:
				queue_free()
		return
	if frozen:
		return
	velocity.y += DROP * delta
	position += velocity * delta
	rotation = velocity.angle()
	if _age > 3.0:
		queue_free()


func _hit_body(body: Node) -> void:
	if stuck:
		return
	if body.has_method("hit"):
		body.hit(1, global_position.x - velocity.x)
		queue_free()
	elif body is TileMapLayer:
		_stick()


func _hit_area(area: Node) -> void:
	if not stuck and area.has_method("hit"):
		area.hit(1, global_position.x - velocity.x)
		queue_free()


## Into the wall: stay there, and let the hero collect it.
func _stick() -> void:
	stuck = true
	_age = 0.0
	position += velocity.normalized() * 3.0
	Game.play("thunk")
	# the tip is in the wall: reach for it by the shaft, which sticks out
	var grab := RectangleShape2D.new()
	grab.size = Vector2(16, 12)
	_shape.set_deferred("shape", grab)
	_shape.set_deferred("position", Vector2(-8, 0))
	set_deferred("collision_mask", 2)
