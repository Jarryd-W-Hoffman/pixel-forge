extends Node
## Gloamwick's shared state (autoloaded as `Game`): the run in progress,
## settings, sounds and music, and the UI's look.

const UI := preload("res://game/ui.gd")

const LEVELS := [
	{"file": "res://game/levels/1-mossy-steps.txt", "name": "1-1 MOSSY STEPS", "dark": 0.5},
	{"file": "res://game/levels/2-lantern-caves.txt", "name": "1-2 LANTERN CAVES", "dark": 0.3},
]
const SETTINGS := "user://settings.cfg"
const SAVE := "user://save.cfg"
const MAX_HP := 6  # three hearts, in halves
const MAX_OIL := 100.0
const MAX_ARROWS := 9
const START_ARROWS := 3

# the run
var level := 0
var coins := 0
var gems := 0
var hp := MAX_HP
var oil := MAX_OIL
var arrows := START_ARROWS
var level_arrows := START_ARROWS  # what a retry gives back
var hitstop := true  # the brief freeze when a blow lands (off in the self-test)
var time := 0.0
var lost_to := ""  # what ended the run: "oil" or "hearts"

# settings
var music_volume := 0.6
var sound_volume := 0.8
var shake := true
var fullscreen := false

var font: Font
var theme: Theme  # every screen's UI root uses it (themes don't pass through CanvasLayers)
var sounds := {}
var _voices: Array[AudioStreamPlayer] = []
var _music: AudioStreamPlayer
var demo := OS.get_environment("GLOAMWICK_DEMO") != ""


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	_inputs()
	font = load("res://export/game/font.fnt")
	theme = UI.make_theme(font)
	get_tree().root.theme = theme
	_load_settings()
	_make_sounds()
	for i in 8:
		var p := AudioStreamPlayer.new()
		add_child(p)
		_voices.append(p)
	_music = AudioStreamPlayer.new()
	_music.stream = _make_music()
	add_child(_music)
	apply_settings()
	_music.play()
	_screenshot()


## GLOAMWICK_SHOT=out.png [GLOAMWICK_SCENE=level1|level2|combat|pause|game_over|end]
## [GLOAMWICK_AT=seconds]: show that screen, save a picture of it, quit.
## For the README's pictures.
func _screenshot() -> void:
	var out := OS.get_environment("GLOAMWICK_SHOT")
	if out == "":
		return
	var scene := OS.get_environment("GLOAMWICK_SCENE")
	match scene:
		"level1", "level2", "pause":
			level = 1 if scene == "level2" else 0
			coins = 7
			gems = 1
			level_arrows = 5
			start_level.call_deferred()
		"combat":
			coins = 9
			level_arrows = 4
			start_level.call_deferred()
		"game_over":
			lost_to = "oil"
			coins = 12
			get_tree().change_scene_to_file.call_deferred("res://game/game_over.tscn")
		"end":
			coins = 41
			gems = 3
			time = 312.0
			get_tree().change_scene_to_file.call_deferred("res://game/end.tscn")
	var at := float(OS.get_environment("GLOAMWICK_AT")) if OS.get_environment("GLOAMWICK_AT") != "" else 1.5
	await get_tree().create_timer(at).timeout
	if scene == "combat":
		await _stage_combat()
		await get_tree().create_timer(0.08).timeout
	if scene == "pause":
		var e := InputEventAction.new()
		e.action = "pause"
		e.pressed = true
		Input.parse_input_event(e)
		await get_tree().create_timer(0.3).timeout
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png(out)
	get_tree().quit()


# --- the run ---------------------------------------------------------------

func new_game() -> void:
	level = 0
	coins = 0
	gems = 0
	time = 0.0
	level_arrows = START_ARROWS
	start_level()


func start_level() -> void:
	reset_level()
	get_tree().paused = false
	get_tree().change_scene_to_file("res://game/level.tscn")


## Full hearts, oil and the arrows the level began with.
func reset_level() -> void:
	hp = MAX_HP
	oil = MAX_OIL
	arrows = level_arrows
	lost_to = ""


func continue_game() -> void:
	var save := ConfigFile.new()
	save.load(SAVE)
	level = clampi(save.get_value("run", "level", 0), 0, LEVELS.size() - 1)
	coins = save.get_value("run", "coins", 0)
	gems = save.get_value("run", "gems", 0)
	time = save.get_value("run", "time", 0.0)
	level_arrows = save.get_value("run", "arrows", START_ARROWS)
	start_level()


## How many gems there are to find, in every level.
func total_gems() -> int:
	var n := 0
	for l in LEVELS:
		n += FileAccess.get_file_as_string(l["file"]).count("$")
	return n


func has_save() -> bool:
	return FileAccess.file_exists(SAVE)


## Called when a level is cleared: on to the next, or the end.
func next_level() -> void:
	print("cleared %s in %.1f s" % [LEVELS[level]["name"], time])
	level += 1
	level_arrows = arrows
	if level >= LEVELS.size():
		DirAccess.remove_absolute(SAVE)
		get_tree().change_scene_to_file("res://game/end.tscn")
		return
	var save := ConfigFile.new()
	save.set_value("run", "level", level)
	save.set_value("run", "coins", coins)
	save.set_value("run", "gems", gems)
	save.set_value("run", "time", time)
	save.set_value("run", "arrows", arrows)
	save.save(SAVE)
	start_level()


func lose(why: String) -> void:
	print("lost %s to %s" % [LEVELS[level]["name"], why])
	lost_to = why
	get_tree().paused = false
	get_tree().change_scene_to_file("res://game/game_over.tscn")


func to_title() -> void:
	get_tree().paused = false
	get_tree().change_scene_to_file("res://game/title.tscn")


# --- settings ----------------------------------------------------------------

func _load_settings() -> void:
	var cfg := ConfigFile.new()
	if cfg.load(SETTINGS) != OK:
		return
	music_volume = cfg.get_value("audio", "music", music_volume)
	sound_volume = cfg.get_value("audio", "sound", sound_volume)
	shake = cfg.get_value("video", "shake", shake)
	fullscreen = cfg.get_value("video", "fullscreen", fullscreen)


func save_settings() -> void:
	var cfg := ConfigFile.new()
	cfg.set_value("audio", "music", music_volume)
	cfg.set_value("audio", "sound", sound_volume)
	cfg.set_value("video", "shake", shake)
	cfg.set_value("video", "fullscreen", fullscreen)
	cfg.save(SETTINGS)


func apply_settings() -> void:
	_music.volume_db = linear_to_db(maxf(music_volume * 0.5, 0.0001))
	for v in _voices:
		v.volume_db = linear_to_db(maxf(sound_volume, 0.0001))
	if not demo and DisplayServer.get_name() != "headless":
		var mode := DisplayServer.WINDOW_MODE_FULLSCREEN if fullscreen else DisplayServer.WINDOW_MODE_WINDOWED
		if DisplayServer.window_get_mode() != mode:
			DisplayServer.window_set_mode(mode)


# --- input -----------------------------------------------------------------------

func _inputs() -> void:
	_action("left", [KEY_LEFT, KEY_A], [JOY_BUTTON_DPAD_LEFT], -1)
	_action("right", [KEY_RIGHT, KEY_D], [JOY_BUTTON_DPAD_RIGHT], 1)
	_action("jump", [KEY_SPACE, KEY_Z, KEY_W, KEY_UP], [JOY_BUTTON_A])
	_action("attack", [KEY_X, KEY_J], [JOY_BUTTON_X])
	_action("shoot", [KEY_C, KEY_K], [JOY_BUTTON_Y])
	_action("pause", [KEY_ESCAPE, KEY_P], [JOY_BUTTON_START])


func _action(name: String, keys: Array, buttons: Array, axis := 0) -> void:
	if not InputMap.has_action(name):
		InputMap.add_action(name, 0.4)
	for k in keys:
		var e := InputEventKey.new()
		e.physical_keycode = k
		InputMap.action_add_event(name, e)
	for b in buttons:
		var j := InputEventJoypadButton.new()
		j.button_index = b
		InputMap.action_add_event(name, j)
	if axis != 0:
		var m := InputEventJoypadMotion.new()
		m.axis = JOY_AXIS_LEFT_X
		m.axis_value = axis
		InputMap.action_add_event(name, m)


# --- sound: made here, no audio files ----------------------------------------------

func play(name: String, pitch := 1.0) -> void:
	if not sounds.has(name):
		return
	for v in _voices:
		if not v.playing:
			v.stream = sounds[name]
			v.pitch_scale = pitch
			v.play()
			return


func _make_sounds() -> void:
	sounds = {
		"jump": _tone([[260.0, 520.0, 0.12]], "square", 0.22),
		"coin": _tone([[988.0, 988.0, 0.06], [1319.0, 1319.0, 0.14]], "square", 0.18),
		"gem": _tone([[784.0, 784.0, 0.06], [988.0, 988.0, 0.06], [1568.0, 1568.0, 0.2]], "square", 0.18),
		"stomp": _tone([[300.0, 90.0, 0.12]], "square", 0.3),
		"hurt": _tone([[400.0, 120.0, 0.25]], "noise", 0.35),
		"splash": _tone([[900.0, 200.0, 0.35]], "noise", 0.3),
		"oil": _tone([[330.0, 660.0, 0.18]], "sine", 0.4),
		"light": _tone([[523.0, 523.0, 0.08], [659.0, 659.0, 0.08], [784.0, 784.0, 0.08], [1047.0, 1047.0, 0.25]], "square", 0.16),
		"swing": _tone([[1400.0, 300.0, 0.1]], "noise", 0.22),
		"hit": _tone([[220.0, 60.0, 0.1]], "square", 0.32),
		"bow": _tone([[180.0, 150.0, 0.14]], "sine", 0.5),
		"thunk": _tone([[160.0, 80.0, 0.06]], "noise", 0.3),
		"empty": _tone([[120.0, 120.0, 0.04]], "square", 0.12),
		"arrows": _tone([[440.0, 440.0, 0.05], [660.0, 660.0, 0.05], [880.0, 880.0, 0.1]], "sine", 0.4),
		"select": _tone([[660.0, 660.0, 0.05]], "square", 0.15),
		"confirm": _tone([[660.0, 660.0, 0.05], [990.0, 990.0, 0.09]], "square", 0.15),
		"clear": _tone([[523.0, 523.0, 0.12], [659.0, 659.0, 0.12], [784.0, 784.0, 0.12], [1047.0, 1047.0, 0.12], [784.0, 784.0, 0.1], [1047.0, 1047.0, 0.4]], "square", 0.16),
		"lose": _tone([[392.0, 392.0, 0.2], [330.0, 330.0, 0.2], [262.0, 262.0, 0.2], [196.0, 160.0, 0.6]], "square", 0.16),
	}


## A sound from notes [from Hz, to Hz, seconds], each fading out.
func _tone(notes: Array, wave: String, vol: float) -> AudioStreamWAV:
	var rate := 22050
	var data := PackedByteArray()
	var seed := 12345
	var phase := 0.0
	for note in notes:
		var n := int(rate * note[2])
		var start := data.size()
		data.resize(start + n * 2)
		for i in n:
			var t := float(i) / n
			phase += lerpf(note[0], note[1], t) / rate
			var s := 0.0
			match wave:
				"square":
					s = 1.0 if fmod(phase, 1.0) < 0.5 else -1.0
				"noise":
					seed = (seed * 1103515245 + 12345) & 0x7fffffff
					s = float(seed % 2000) / 1000.0 - 1.0
				_:
					s = sin(phase * TAU)
			var env := (1.0 - t) * minf(1.0, i / 60.0)
			data.encode_s16(start + i * 2, int(clampf(s * env * vol, -1.0, 1.0) * 32767.0))
	var w := AudioStreamWAV.new()
	w.format = AudioStreamWAV.FORMAT_16_BITS
	w.mix_rate = rate
	w.data = data
	return w


## A quiet music-box loop in A minor, made note by note.
func _make_music() -> AudioStreamWAV:
	var rate := 22050
	var beat := 0.36
	var tune := [69, 72, 76, 74, 72, 69, 67, 69, 72, 76, 79, 76, 74, 72, 74, -1,
		69, 72, 76, 74, 72, 69, 64, 67, 69, 72, 71, 67, 69, -1, -1, -1]
	var bass := [45, 45, 41, 41, 43, 43, 40, 40]
	var n := int(rate * beat * tune.size())
	var data := PackedByteArray()
	data.resize(n * 2)
	for i in n:
		var t := float(i) / rate
		var step := int(t / beat)
		var in_note := fmod(t, beat) / beat
		var s := 0.0
		if tune[step] > 0:
			var f := 440.0 * pow(2.0, (tune[step] - 69) / 12.0)
			s += sin(TAU * f * t) * exp(-in_note * 3.0) * 0.5
			s += sin(TAU * f * 2.0 * t) * exp(-in_note * 6.0) * 0.12
		var b: int = bass[(step / 4) % bass.size()]
		var fb := 440.0 * pow(2.0, (b - 69) / 12.0)
		var in_bar := fmod(t, beat * 4.0) / (beat * 4.0)
		s += sin(TAU * fb * t) * exp(-in_bar * 2.0) * 0.25
		data.encode_s16(i * 2, int(clampf(s * 0.5, -1.0, 1.0) * 32767.0))
	var w := AudioStreamWAV.new()
	w.format = AudioStreamWAV.FORMAT_16_BITS
	w.mix_rate = rate
	w.data = data
	w.loop_mode = AudioStreamWAV.LOOP_FORWARD
	w.loop_end = n
	return w


## For the README's combat picture: a slash on a slime, an arrow at a bat.
func _stage_combat() -> void:
	var lvl := get_tree().current_scene
	var p: CharacterBody2D = lvl.player
	var slime: Node2D = preload("res://game/slime.gd").new()
	slime.position = p.position + Vector2(20, 0)
	slime.dir = 1
	lvl.add_child(slime)
	var bat: Node2D = preload("res://game/bat.gd").new()
	bat.position = p.position + Vector2(150, -30)
	bat.frozen = true
	lvl.add_child(bat)
	var arrow: Node2D = preload("res://game/arrow.gd").new()
	arrow.position = p.position + Vector2(104, -30)
	arrow.velocity = Vector2(1, 0)
	arrow.frozen = true
	lvl.add_child(arrow)
	await get_tree().create_timer(0.3).timeout
	p.attack()


## The round, soft light every lamp in the game uses.
func light_texture() -> Texture2D:
	var g := Gradient.new()
	g.set_color(0, Color(1, 1, 1, 1))
	g.set_color(1, Color(1, 1, 1, 0))
	g.add_point(0.55, Color(1, 1, 1, 0.45))
	var t := GradientTexture2D.new()
	t.gradient = g
	t.fill = GradientTexture2D.FILL_RADIAL
	t.fill_from = Vector2(0.5, 0.5)
	t.fill_to = Vector2(1.0, 0.5)
	t.width = 128
	t.height = 128
	return t
