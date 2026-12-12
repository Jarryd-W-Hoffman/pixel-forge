extends CharacterBody2D
## A slime: hops along, turning at walls and ledges. Stomp it; touch it
## from the side and it stings.

const Sheet := preload("res://game/sheet.gd")
const SPEED := 22.0

var dir := -1
var sprite: AnimatedSprite2D
var _ledge: RayCast2D
var _dead := false


func _ready() -> void:
	collision_layer = 4
	collision_mask = 1
	var shape := CollisionShape2D.new()
	var box := RectangleShape2D.new()
	box.size = Vector2(12, 8)
	shape.shape = box
	shape.position = Vector2(0, 4)
	add_child(shape)
	sprite = AnimatedSprite2D.new()
	sprite.sprite_frames = Sheet.frames("slime")
	sprite.play("idle")
	sprite.frame = randi() % 4
	add_child(sprite)
	_ledge = RayCast2D.new()
	_ledge.target_position = Vector2(0, 12)
	_ledge.collision_mask = 1
	add_child(_ledge)
	var area := Area2D.new()
	area.collision_layer = 0
	area.collision_mask = 2
	var touch := CollisionShape2D.new()
	var tbox := RectangleShape2D.new()
	tbox.size = Vector2(12, 9)
	touch.shape = tbox
	touch.position = Vector2(0, 3)
	area.add_child(touch)
	area.body_entered.connect(_touched)
	add_child(area)


func _physics_process(delta: float) -> void:
	if _dead:
		return
	velocity.y = minf(velocity.y + 640.0 * delta, 300.0)
	velocity.x = dir * SPEED
	_ledge.position = Vector2(dir * 7, 4)
	move_and_slide()
	if is_on_wall() or (is_on_floor() and not _ledge.is_colliding()):
		dir = -dir
	sprite.flip_h = dir > 0


func _touched(body: Node) -> void:
	if _dead or not body.has_method("hurt"):
		return
	if body.lands_on(global_position.y):
		body.bounce()
		squash()
	else:
		body.hurt(1, global_position.x)


func squash() -> void:
	_dead = true
	Game.play("stomp")
	sprite.play("hurt")
	var t := create_tween()
	t.tween_property(sprite, "scale", Vector2(1.4, 0.3), 0.15)
	t.tween_callback(queue_free)
