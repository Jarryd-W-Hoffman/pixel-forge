## The tileset, from Pixel Forge's tiles.png (24 tiles, 8 to a row, in the
## order of its slices), and how map characters name them.

const NAMES := [
	"grass_left", "grass", "grass_right", "dirt", "dirt_deep", "stone", "brick", "plank",
	"dirt_left", "dirt_right", "dirt_bottom", "moss_stone", "spikes", "ladder", "water_top", "water",
	"flowers", "bush", "mushroom", "crate", "chest", "torch", "lantern_post", "sign",
]
const CHARS := {
	"g": "grass", "L": "grass_left", "R": "grass_right", "d": "dirt", "D": "dirt_deep",
	"[": "dirt_left", "]": "dirt_right", "_": "dirt_bottom", "s": "stone", "m": "moss_stone",
	"#": "brick", "=": "plank", "^": "spikes", "H": "ladder", "~": "water_top", "w": "water",
	"f": "flowers", "b": "bush", "u": "mushroom", "c": "crate", "t": "sign", "T": "torch",
}
const SOLID := ["grass", "grass_left", "grass_right", "dirt", "dirt_deep", "dirt_left",
	"dirt_right", "dirt_bottom", "stone", "moss_stone", "brick", "crate"]
const PATH := "res://export/tiles/tiles.png"


static func coords(name: String) -> Vector2i:
	var i := NAMES.find(name)
	return Vector2i(i % 8, i / 8)


## A tile as a picture of its own.
static func texture(name: String) -> AtlasTexture:
	var a := AtlasTexture.new()
	a.atlas = load(PATH)
	a.region = Rect2(Vector2(coords(name) * 16), Vector2(16, 16))
	return a


## The TileSet: solid tiles collide on physics layer 1, planks only from above.
static func make() -> TileSet:
	var ts := TileSet.new()
	ts.tile_size = Vector2i(16, 16)
	ts.add_physics_layer()
	ts.set_physics_layer_collision_layer(0, 1)
	ts.set_physics_layer_collision_mask(0, 0)
	var src := TileSetAtlasSource.new()
	src.texture = load(PATH)
	src.texture_region_size = Vector2i(16, 16)
	ts.add_source(src, 0)
	for name in NAMES:
		var c := coords(name)
		src.create_tile(c)
		var data := src.get_tile_data(c, 0)
		var box := PackedVector2Array()
		if name in SOLID:
			box = PackedVector2Array([Vector2(-8, -8), Vector2(8, -8), Vector2(8, 8), Vector2(-8, 8)])
		elif name == "plank":
			box = PackedVector2Array([Vector2(-8, -8), Vector2(8, -8), Vector2(8, -3), Vector2(-8, -3)])
		if not box.is_empty():
			data.add_collision_polygon(0)
			data.set_collision_polygon_points(0, 0, box)
			if name == "plank":
				data.set_collision_polygon_one_way(0, 0, true)
	return ts
