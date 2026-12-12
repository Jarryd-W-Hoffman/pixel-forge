extends CharacterBody2D
## The hero: runs, jumps (higher while the button is held, with a moment's
## grace after leaving a ledge), stomps enemies, swings a sword, shoots a bow,
## and carries the lantern, whose light shrinks as its oil runs low.

const Sheet := preload("res://game/sheet.gd")
const Arrow := preload("res://game/arrow.gd")

const SPEED := 92.0
const ACCEL := 900.0
const FRICTION := 1100.0
const GRAVITY := 640.0
const JUMP := 262.0
const MAX_FALL := 320.0
const SWING := 0.28  # seconds a sword swing takes
const SWING_HITS := Vector2(0.04, 0.18)  # when in the swing the blade hurts
const DRAW := 0.3  # seconds between arrows

var level: Node  # the level, for hurting and respawning
var sprite: AnimatedSprite2D
var light: PointLight2D
var facing := 1
var _coyote := 0.0
var _buffer := 0.0
var _stunned := 0.0
var invulnerable := 0.0
var _swing := 0.0  # counts down through a swing
var _shot := 0.0  # counts down after loosing an arrow
var _struck: Array[Node] = []  # what this swing has already hit
var _blade: Area2D
var _slash: AnimatedSprite2D


func _ready() -> void:
	collision_layer = 2
	collision_mask = 1
	floor_snap_length = 3.0
	var shape := CollisionShape2D.new()
	var box := RectangleShape2D.new()
	box.size = Vector2(8, 13)
	shape.shape = box
	shape.position = Vector2(0, 1.5)
	add_child(shape)
	sprite = AnimatedSprite2D.new()
	sprite.sprite_frames = Sheet.frames("hero")
	sprite.play("idle")
	add_child(sprite)
	light = PointLight2D.new()
	light.texture = Game.light_texture()
	light.color = Color("ffd97a")
	light.position = Vector2(2, 0)
	add_child(light)
	# the sword's reach: a box in front, checked while the blade is moving
	_blade = Area2D.new()
	_blade.collision_layer = 0
	_blade.collision_mask = 4 | 8  # slimes, bats
	var reach := CollisionShape2D.new()
	var rbox := RectangleShape2D.new()
	rbox.size = Vector2(20, 18)
	reach.shape = rbox
	_blade.add_child(reach)
	add_child(_blade)
	_slash = AnimatedSprite2D.new()
	_slash.sprite_frames = Sheet.frames("slash")
	_slash.visible = false
	_slash.animation_finished.connect(func() -> void: _slash.visible = false)
	add_child(_slash)


func _physics_process(delta: float) -> void:
	var dir := Input.get_axis("left", "right")
	if _stunned > 0.0:
		_stunned -= delta
		dir = 0.0
	velocity.x = move_toward(velocity.x, dir * SPEED, (ACCEL if dir != 0.0 else FRICTION) * delta)
	velocity.y = minf(velocity.y + GRAVITY * delta, MAX_FALL)
	_coyote = 0.1 if is_on_floor() else _coyote - delta
	_buffer = 0.12 if Input.is_action_just_pressed("jump") else _buffer - delta
	if _buffer > 0.0 and _coyote > 0.0 and _stunned <= 0.0:
		velocity.y = -JUMP
		_buffer = 0.0
		_coyote = 0.0
		Game.play("jump")
	if Input.is_action_just_released("jump") and velocity.y < 0.0:
		velocity.y *= 0.5
	if Input.is_action_just_pressed("attack"):
		attack()
	if Input.is_action_just_pressed("shoot"):
		shoot()
	move_and_slide()
	# you face where you're going, except mid-swing
	if dir != 0.0 and _swing <= 0.0:
		facing = 1 if dir > 0.0 else -1
	_fight(delta)
	sprite.flip_h = facing < 0
	light.position.x = 2 * facing
	if invulnerable > 0.0:
		invulnerable -= delta
		sprite.visible = int(invulnerable * 16.0) % 2 == 0
	else:
		sprite.visible = true
	_animate()
	# the lantern's reach follows its oil
	var left := Game.oil / Game.MAX_OIL
	light.texture_scale = lerpf(0.55, 1.7, left) + sin(Time.get_ticks_msec() / 90.0) * 0.02
	light.energy = lerpf(0.7, 1.1, left)


func _animate() -> void:
	var anim := "idle"
	if _stunned > 0.0:
		anim = "hurt"
	elif _swing > 0.0:
		anim = "attack"
	elif _shot > 0.0:
		anim = "shoot"
	elif not is_on_floor():
		anim = "jump" if velocity.y < 0.0 else "fall"
	elif absf(velocity.x) > 8.0:
		anim = "run"
	if sprite.animation != anim:
		sprite.play(anim)


## Swing the sword: hits everything in front, once per swing.
func attack() -> void:
	if _swing > 0.0 or _stunned > 0.0:
		return
	_swing = SWING
	_shot = 0.0
	_struck.clear()
	sprite.play("attack")
	_slash.flip_h = facing < 0
	_slash.position = Vector2(10 * facing, 0)
	_slash.visible = true
	_slash.play("slash")
	Game.play("swing")


## Loose an arrow, if there's one left.
func shoot() -> void:
	if _shot > 0.0 or _swing > 0.0 or _stunned > 0.0:
		return
	if Game.arrows <= 0:
		Game.play("empty")
		_shot = 0.15
		return
	Game.arrows -= 1
	_shot = DRAW
	sprite.play("shoot")
	var a := Arrow.new()
	a.position = global_position + Vector2(8 * facing, 1)
	a.velocity = Vector2(facing, -0.05)
	get_parent().add_child(a)
	Game.play("bow")


func _fight(delta: float) -> void:
	_shot = maxf(_shot - delta, 0.0)
	if _swing <= 0.0:
		return
	_swing -= delta
	_blade.position = Vector2(12 * facing, 0)
	var t := SWING - _swing
	if t < SWING_HITS.x or t > SWING_HITS.y:
		return
	var targets: Array = _blade.get_overlapping_bodies() + _blade.get_overlapping_areas()
	for target in targets:
		if target.has_method("hit") and not target in _struck:
			_struck.append(target)
			target.hit(2, global_position.x)
			level.hitstop()


## Lose `amount` half-hearts and get knocked away from `from_x`.
func hurt(amount: int, from_x: float) -> void:
	if invulnerable > 0.0:
		return
	Game.hp -= amount
	invulnerable = 1.2
	_stunned = 0.3
	velocity = Vector2(signf(global_position.x - from_x + 0.01) * 120.0, -170.0)
	Game.play("hurt")
	level.shake(0.25)
	if Game.hp <= 0:
		level.lose("hearts")


## A stomp: spring off whatever was under foot.
func bounce() -> void:
	velocity.y = -JUMP * 0.75
	_coyote = 0.0


## True when coming down on top of something whose middle is at `y`.
func lands_on(y: float) -> bool:
	return velocity.y > 10.0 and global_position.y < y - 2.0
