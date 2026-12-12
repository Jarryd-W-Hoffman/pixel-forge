extends Area2D
## A bat: loops in a figure of eight around where it started. Stomp it,
## cut it or shoot it; touch it any other way and it bites.

const Sheet := preload("res://game/sheet.gd")

var home: Vector2
var sprite: AnimatedSprite2D
var _t := randf() * TAU
var _dead := false
var frozen := false  # held still (for a staged picture)


func _ready() -> void:
	home = position
	add_to_group("enemies")
	collision_layer = 8  # so the sword and arrows find it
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
	if _dead or frozen:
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
		_die("stomp")
	else:
		body.hurt(1, global_position.x)


## Struck by the sword or an arrow: one is enough.
func hit(_damage: int, _from_x: float) -> void:
	if not _dead:
		_die("hit")


func _die(sound: String) -> void:
	_dead = true
	Game.play(sound)
	set_deferred("monitoring", false)
	sprite.modulate = Color(3, 3, 3)
	var t := create_tween()
	t.tween_property(self, "position:y", position.y + 40.0, 0.4)
	t.parallel().tween_property(self, "modulate:a", 0.0, 0.4)
	t.tween_callback(queue_free)
