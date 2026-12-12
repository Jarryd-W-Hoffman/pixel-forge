extends CanvasLayer
## Hearts, the lantern's oil, coins, gems, arrows and the level's name.

const UI := preload("res://game/ui.gd")
const ITEMS := "res://export/ui/items.png"

var level_name := ""
var _hearts: Array[TextureRect] = []
var _oil: ColorRect
var _coins: Label
var _gems: Label
var _arrows: Label
var _full := UI.icon(ITEMS, Rect2(3, 4, 10, 9))
var _half := UI.icon(ITEMS, Rect2(19, 4, 10, 9))
var _empty := UI.icon(ITEMS, Rect2(35, 4, 10, 9))


var _root: Control


func _ready() -> void:
	layer = 5
	_root = Control.new()
	_root.theme = Game.theme
	_root.set_anchors_preset(Control.PRESET_FULL_RECT)
	_root.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_root)
	_plate(Rect2(2, 2, 58, 28))
	_plate(Rect2(258, 2, 60, 39))
	for i in 3:
		var h := TextureRect.new()
		h.position = Vector2(6 + i * 11, 6)
		_root.add_child(h)
		_hearts.append(h)
	var lamp := TextureRect.new()
	lamp.texture = UI.icon(ITEMS, Rect2(131, 2, 10, 12))
	lamp.position = Vector2(5, 16)
	_root.add_child(lamp)
	var track := ColorRect.new()
	track.color = Color("1a1423")
	track.position = Vector2(17, 19)
	track.size = Vector2(39, 6)
	_root.add_child(track)
	_oil = ColorRect.new()
	_oil.position = Vector2(18, 20)
	_oil.size = Vector2(37, 4)
	_root.add_child(_oil)
	var coin := TextureRect.new()
	coin.texture = UI.icon("res://export/sprites/coin.png", Rect2(0, 0, 12, 12))
	coin.position = Vector2(262, 4)
	_root.add_child(coin)
	_coins = UI.label("", UI.WHITE, Vector2(278, 6))
	_root.add_child(_coins)
	var gem := TextureRect.new()
	gem.texture = UI.icon(ITEMS, Rect2(51, 4, 10, 8))
	gem.position = Vector2(263, 18)
	_root.add_child(gem)
	_gems = UI.label("", UI.WHITE, Vector2(278, 17))
	_root.add_child(_gems)
	var quiver := TextureRect.new()
	quiver.texture = UI.icon(ITEMS, Rect2(146, 3, 13, 9))
	quiver.position = Vector2(261, 29)
	_root.add_child(quiver)
	_arrows = UI.label("", UI.WHITE, Vector2(278, 28))
	_root.add_child(_arrows)
	_root.add_child(UI.centred(level_name, UI.CREAM, 160, 6))


func _plate(r: Rect2) -> void:
	var p := Panel.new()
	var sb := StyleBoxFlat.new()
	sb.bg_color = Color(0.06, 0.04, 0.09, 0.78)
	sb.border_color = Color("1a1423")
	sb.set_border_width_all(1)
	p.add_theme_stylebox_override("panel", sb)
	p.position = r.position
	p.size = r.size
	_root.add_child(p)


func _process(_delta: float) -> void:
	for i in 3:
		var left := Game.hp - i * 2
		_hearts[i].texture = _full if left >= 2 else (_half if left == 1 else _empty)
	var share := Game.oil / Game.MAX_OIL
	_oil.size.x = roundf(37.0 * share)
	var low := share < 0.25 and int(Time.get_ticks_msec() / 250) % 2 == 0
	_oil.color = Color("c33a3a") if low else Color("f4c542")
	_coins.text = "X %d" % Game.coins
	_gems.text = "X %d" % Game.gems
	_arrows.text = "X %d" % Game.arrows
	_arrows.add_theme_color_override("font_color", UI.WHITE if Game.arrows > 0 else Color("c33a3a"))
