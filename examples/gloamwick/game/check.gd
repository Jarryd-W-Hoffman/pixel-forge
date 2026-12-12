extends Node
## Self-test, run headless:
##   godot --headless --path examples/gloamwick res://game/check.tscn
## Checks the level maps, opens every screen, and plays each level a little:
## running, stomping a slime, getting hurt, falling in water, collecting,
## and fighting: the sword, the bow, ammo and picking arrows back up.
## Quits with status 1 if anything is wrong.

var failures := 0


func _ready() -> void:
	Game.hitstop = false
	await _maps()
	for scene in ["res://game/title.tscn", "res://game/game_over.tscn", "res://game/end.tscn"]:
		await _opens(scene)
	for i in Game.LEVELS.size():
		await _plays(i)
	await _hazards()
	await _combat()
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
	await _frames(20)  # sink through the water tiles below
	ok(Game.hp == hp - 2, "falling in water costs one heart, however many water tiles you touch")
	ok(p.global_position.distance_to(lvl.checkpoint) < 20.0, "and puts you back at the checkpoint")
	# a coin
	var coins := Game.coins
	p.global_position = Vector2(13 * 16 + 8, 5 * 16 + 8)
	p.velocity = Vector2.ZERO
	await _frames(3)
	ok(Game.coins > coins, "touching a coin collects it")
	lvl.queue_free()
	await _frames(2)


func _combat() -> void:
	var lvl := _level(0)
	await _frames(20)
	var p: CharacterBody2D = lvl.player
	p.facing = 1
	# the sword: one swing cuts a slime in front
	var slime: Node = preload("res://game/slime.gd").new()
	slime.position = p.position + Vector2(14, 0)
	lvl.add_child(slime)
	await _frames(3)
	p.attack()
	await _frames(14)
	ok(not is_instance_valid(slime) or slime._dead, "one sword swing cuts down a slime")
	ok(Game.hp == Game.MAX_HP, "and the hero isn't hurt")
	await _frames(12)
	# a slime takes two arrows
	var tough: Node = preload("res://game/slime.gd").new()
	tough.position = p.position + Vector2(60, 0)
	lvl.add_child(tough)
	await _frames(2)
	tough.hit(1, p.position.x)
	ok(not tough._dead, "one arrow only knocks a slime back")
	tough.hit(1, p.position.x)
	ok(tough._dead, "a second finishes it")
	# the bow: an arrow costs one, flies, and fells a bat
	Game.arrows = 2
	var bat: Node = preload("res://game/bat.gd").new()
	bat.position = p.position + Vector2(70, 1)
	bat.frozen = true
	lvl.add_child(bat)
	await _frames(3)
	p.shoot()
	ok(Game.arrows == 1, "shooting uses an arrow")
	ok(get_tree().get_nodes_in_group("arrows").size() == 1, "and an arrow flies")
	await _frames(30)
	ok(not is_instance_valid(bat) or bat._dead, "an arrow fells a bat")
	# no arrows, no shot
	await _frames(20)
	Game.arrows = 0
	var before := get_tree().get_nodes_in_group("arrows").size()
	p.shoot()
	await _frames(2)
	ok(Game.arrows == 0 and get_tree().get_nodes_in_group("arrows").size() == before, "with no arrows the bow does nothing")
	# into a wall: the arrow sticks, and can be picked up again
	await _frames(20)
	Game.arrows = 1
	p.global_position = Vector2(26 * 16 + 4, 7 * 16 + 8)  # just short of the meadow wall, past the spikes
	p.velocity = Vector2.ZERO
	await _frames(10)
	p.shoot()
	await _frames(20)
	var stuck := get_tree().get_nodes_in_group("arrows").filter(func(a: Node) -> bool: return a.stuck)
	ok(stuck.size() == 1, "an arrow sticks in a wall")
	if stuck.size() == 1:
		p.global_position = stuck[0].global_position + Vector2(-6, 0)
		await _frames(30)
		ok(Game.arrows == 1, "and walking into it picks it up")
	# a bundle on the map gives three, up to the most you can carry
	Game.arrows = Game.MAX_ARROWS - 1
	var bundle: Node = preload("res://game/pickup.gd").new()
	bundle.kind = "arrows"
	bundle.position = p.position
	lvl.add_child(bundle)
	await _frames(4)
	ok(Game.arrows == Game.MAX_ARROWS, "a bundle of arrows fills the quiver, up to %d" % Game.MAX_ARROWS)
	lvl.queue_free()
	await _frames(2)
	# a retry gives back the arrows the level started with
	Game.level_arrows = 4
	Game.arrows = 0
	Game.reset_level()
	ok(Game.arrows == 4, "retrying a level gives back its starting arrows")
