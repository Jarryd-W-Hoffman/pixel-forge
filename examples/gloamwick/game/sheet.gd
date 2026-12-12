## Animations from a Pixel Forge sprite sheet and its JSON (Aseprite's
## format): one animation per tag, with each frame's own duration.

const LOOPING := ["idle", "run", "fly", "spin", "burn"]


static func frames(name: String) -> SpriteFrames:
	var tex: Texture2D = load("res://export/sprites/%s.png" % name)
	var data: Dictionary = JSON.parse_string(FileAccess.get_file_as_string("res://export/sprites/%s.json" % name))
	var all: Array = data["frames"]
	var sf := SpriteFrames.new()
	sf.remove_animation("default")
	for tag in data["meta"]["frameTags"]:
		var anim: String = tag["name"]
		sf.add_animation(anim)
		sf.set_animation_speed(anim, 10.0)  # one unit = 100 ms
		sf.set_animation_loop(anim, anim in LOOPING)
		for i in range(int(tag["from"]), int(tag["to"]) + 1):
			var f: Dictionary = all[i]["frame"]
			var a := AtlasTexture.new()
			a.atlas = tex
			a.region = Rect2(f["x"], f["y"], f["w"], f["h"])
			sf.add_frame(anim, a, float(all[i]["duration"]) / 100.0)
	return sf
