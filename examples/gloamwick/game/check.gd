extends Node
## Self-test, run headless:
##   godot --headless --path examples/gloamwick res://game/check.tscn
## Checks the level maps, opens every screen, and plays each level a little:
## running, stomping a slime, getting hurt, falling in water, collecting.
## Quits with status 1 if anything is wrong.

var failures := 0


func _ready() -> void:
	await _maps()
	for scene in ["res://game/title.tscn", "res://game/game_over.tscn", "res://game/end.tscn"]:
		await _opens(scene)
	for i in Game.LEVELS.size():
		await _plays(i)
	await _hazards()
	print("CHECK %s (%d failures)" % ["OK" if failures == 0 else "FAILED", failures])
	get_tree().quit(1 if failures > 0 else 0)


func ok(cond: bool, what: String) -> void:
	if not cond:
		failures += 1
		push_error("FAIL: " + what)
	else:
		print("ok   ", what)


func _maps() -> void:
	for l in Game.LEVELS:
		var rows: PackedStringArray = FileAccess.get_file_as_string(l["file"]).strip_edges(false, true).split("\n")
		ok(rows.size() == 12, "%s: 12 rows" % l["name"])
		var w := rows[0].length()
		var same := true
		for r in rows:
			same = same and r.length() == w
		ok(same, "%s: every row %d wide" % [l["name"], w])
		var text := "\n".join(rows)
		ok(text.count("@") == 1 and text.count("X") == 1, "%s: one start, one chest" % l["name"])
		ok(text.count("l") >= 2, "%s: lantern posts" % l["name"])


func _opens(path: String) -> void:
	var n: Node = load(path).instantiate()
	add_child(n)
	await _frames(5)
	ok(is_instance_valid(n), "opens " + path)
	n.queue_free()
	await _frames(1)


func _frames(n: int) -> void:
	for i in n:
		await get_tree().physics_frame


func _level(i: int) -> Node:
	Game.level = i
	Game.hp = Game.MAX_HP
	Game.oil = Game.MAX_OIL
	var lvl: Node = load("res://game/level.tscn").instantiate()
	add_child(lvl)
	return lvl


func _plays(i: int) -> void:
	var lvl := _level(i)
	await _frames(30)
	var p: CharacterBody2D = lvl.player
	ok(p.is_on_floor(), "level %d: the hero lands on the ground" % (i + 1))
	var x0 := p.global_position.x
	Input.action_press("right")
	await _frames(40)
	Input.action_release("right")
	ok(p.global_position.x > x0 + 30.0, "level %d: running right moves the hero (%d px)" % [i + 1, p.global_position.x - x0])
	Input.action_press("jump")
	await _frames(2)
	ok(p.velocity.y < -100.0, "level %d: jumping goes up" % (i + 1))
	Input.action_release("jump")
	await _frames(60)
	ok(Game.oil < Game.MAX_OIL, "level %d: the lantern burns oil" % (i + 1))
	lvl.queue_free()
	await _frames(2)


func _hazards() -> void:
	var lvl := _level(0)
	await _frames(20)
	var p: CharacterBody2D = lvl.player
	# a slime, stomped from above
	var slime: Node = preload("res://game/slime.gd").new()
	slime.position = p.position + Vector2(40, 0)
	lvl.add_child(slime)
	await _frames(20)
	p.global_position = slime.global_position + Vector2(0, -14)
	p.velocity = Vector2(0, 120)
	await _frames(6)
	ok(not is_instance_valid(slime) or slime._dead, "stomping a slime squashes it")
	ok(Game.hp == Game.MAX_HP, "and doesn't hurt")
	# a second slime, walked into
	var other: Node = preload("res://game/slime.gd").new()
	other.position = p.position + Vector2(30, 0)
	lvl.add_child(other)
	await _frames(10)
	p.invulnerable = 0.0
	p.global_position = other.global_position + Vector2(-6, 0)
	await _frames(4)
	ok(Game.hp == Game.MAX_HP - 1, "touching a slime from the side costs half a heart")
	# water: back to the lantern post, a heart lost
	p.invulnerable = 0.0
	var hp := Game.hp
	p.global_position = Vector2(13 * 16 + 8, 9 * 16 + 4)
	await _frames(4)
	ok(Game.hp == hp - 2, "falling in water costs a heart")
	ok(p.global_position.distance_to(lvl.checkpoint) < 20.0, "and puts you back at the checkpoint")
	# a coin
	var coins := Game.coins
	p.global_position = Vector2(13 * 16 + 8, 5 * 16 + 8)
	p.velocity = Vector2.ZERO
	await _frames(3)
	ok(Game.coins > coins, "touching a coin collects it")
	lvl.queue_free()
	await _frames(2)
