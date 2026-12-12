extends Area2D
## Something to collect: a coin, a gem, a flask of lantern oil or a bundle of arrows.

const Sheet := preload("res://game/sheet.gd")
const UI := preload("res://game/ui.gd")

var kind := "coin"
var _base := 0.0


func _ready() -> void:
	collision_layer = 0
	collision_mask = 2
	_base = position.y
	var shape := CollisionShape2D.new()
	var circle := CircleShape2D.new()
	circle.radius = 6
	shape.shape = circle
	add_child(shape)
	if kind == "coin":
		var s := AnimatedSprite2D.new()
		s.sprite_frames = Sheet.frames("coin")
		s.play("spin")
		add_child(s)
	else:
		var s := Sprite2D.new()
		# gem and potion (the oil flask) from the item icons
		var x: int = {"gem": 48, "oil": 80, "arrows": 144}[kind]
		s.texture = UI.icon("res://export/ui/items.png", Rect2(x, 0, 16, 16))
		add_child(s)
	body_entered.connect(_taken)


func _process(_delta: float) -> void:
	if kind != "coin":
		position.y = _base + roundf(sin(Time.get_ticks_msec() / 300.0) * 1.5)


func _taken(body: Node) -> void:
	if not body.has_method("hurt"):
		return
	match kind:
		"coin":
			Game.coins += 1
			Game.play("coin")
		"gem":
			Game.gems += 1
			Game.play("gem")
		"oil":
			Game.oil = minf(Game.oil + 40.0, Game.MAX_OIL)
			Game.play("oil")
		"arrows":
			Game.arrows = mini(Game.arrows + 3, Game.MAX_ARROWS)
			Game.play("arrows")
	set_deferred("monitoring", false)
	var t := create_tween()
	t.tween_property(self, "position:y", position.y - 10.0, 0.2)
	t.parallel().tween_property(self, "modulate:a", 0.0, 0.2)
	t.tween_callback(queue_free)
