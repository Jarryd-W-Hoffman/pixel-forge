"""Builds the level maps in this folder: python3 make_levels.py

One character per 16×16 tile, 12 rows. Tiles: g grass, L/R grass edges,
d dirt, D deep dirt, [ ] dirt edges, _ dirt underside, s stone, m mossy
stone, # brick, = plank (stand on it from above), ^ spikes, ~ w water,
f flowers, b bush, u mushroom, c crate, t sign, T torch, H ladder.
Things: @ start, o coin, $ gem, * oil flask, a arrows, S slime, V bat,
l lantern post (checkpoint), X chest (the goal).
"""

H = 12


class Map:
    def __init__(self, w):
        self.w = w
        self.g = [["."] * w for _ in range(H)]

    def put(self, x, y, ch):
        self.g[y][x] = ch

    def ground(self, x0, x1, top, left=True, right=True, top_ch="g", fill="d", deep="D"):
        for x in range(x0, x1 + 1):
            self.g[top][x] = top_ch
            for y in range(top + 1, H):
                self.g[y][x] = fill if y < top + 3 else deep
        if left and top_ch == "g":
            self.g[top][x0] = "L"
            for y in range(top + 1, H):
                self.g[y][x0] = "["
        if right and top_ch == "g":
            self.g[top][x1] = "R"
            for y in range(top + 1, H):
                self.g[y][x1] = "]"

    def water(self, x0, x1, top):
        for x in range(x0, x1 + 1):
            self.g[top][x] = "~"
            for y in range(top + 1, H):
                self.g[y][x] = "w"

    def row(self, x0, x1, y, ch):
        for x in range(x0, x1 + 1):
            self.g[y][x] = ch

    def text(self):
        return "\n".join("".join(r) for r in self.g) + "\n"


# 1-1 Mossy Steps: water gaps, a spike patch, a raised meadow, planks
m = Map(76)
m.ground(0, 11, 8, left=False)
m.water(12, 14, 9)
m.ground(15, 26, 8)
m.row(18, 21, 5, "=")
m.row(23, 25, 7, "^")
m.ground(27, 40, 6)
m.put(33, 5, "c")
m.water(41, 44, 9)
m.ground(45, 55, 8)
m.water(56, 62, 9)
m.row(57, 58, 6, "=")
m.row(60, 61, 5, "=")
m.ground(63, 75, 8, right=False)
for x, y, ch in [
    (2, 7, "@"), (4, 7, "t"), (8, 7, "l"), (10, 7, "f"),
    (12, 6, "o"), (13, 5, "o"), (14, 6, "o"),
    (17, 7, "f"), (21, 7, "S"), (18, 4, "o"), (19, 4, "o"), (20, 4, "o"), (21, 4, "o"),
    (24, 5, "o"), (29, 5, "b"), (31, 5, "*"), (36, 3, "V"), (38, 5, "$"),
    (42, 6, "o"), (43, 6, "o"),
    (47, 7, "l"), (50, 7, "S"), (53, 7, "S"), (52, 4, "o"), (54, 7, "u"),
    (57, 5, "o"), (58, 5, "o"), (60, 4, "o"), (61, 4, "o"), (59, 2, "$"),
    (66, 7, "b"), (68, 7, "u"), (70, 7, "f"), (73, 7, "X"),
    # combat: arrows to pick up, and enemies the bow is for
    (6, 7, "a"), (35, 5, "a"), (52, 3, "V"), (64, 7, "a"), (13, 3, "V"),
    (19, 7, "S"), (67, 7, "S"),
]:
    m.put(x, y, ch)
open("1-mossy-steps.txt", "w").write(m.text())

# 1-2 Lantern Caves: stone, a spike pit, brick pillars, a high ledge, bats
c = Map(86)
c.row(0, 85, 0, "s")
for x in range(0, 86, 7):
    c.put(x, 1, "s")
c.ground(0, 9, 8, left=False, top_ch="m", fill="s", deep="s")
c.ground(10, 13, 11, top_ch="s", fill="s", deep="s")
c.row(10, 13, 10, "^")
c.ground(14, 22, 8, top_ch="m", fill="s", deep="s")
c.row(18, 18, 6, "#"); c.put(18, 7, "#")
c.water(23, 30, 9)
c.row(24, 26, 6, "="); c.row(28, 30, 6, "=")
c.ground(31, 40, 7, top_ch="m", fill="s", deep="s")
c.water(41, 44, 9)
c.ground(45, 52, 8, top_ch="m", fill="s", deep="s")
for i, x in enumerate([53, 54, 55]):
    for y in range(7 - i, H):
        c.put(x, y, "#")
c.ground(56, 64, 5, top_ch="m", fill="s", deep="s")
c.ground(65, 68, 11, top_ch="s", fill="s", deep="s")
c.row(65, 68, 10, "^")
c.ground(69, 85, 8, right=False, top_ch="m", fill="s", deep="s")
for x, y, ch in [
    (2, 7, "@"), (5, 7, "T"), (7, 7, "l"),
    (11, 6, "o"), (12, 6, "o"),
    (16, 7, "S"), (20, 4, "V"), (21, 7, "o"),
    (24, 5, "o"), (25, 5, "o"), (27, 3, "$"), (28, 5, "o"), (29, 5, "o"),
    (33, 6, "l"), (37, 6, "S"), (39, 6, "*"),
    (42, 6, "o"), (43, 6, "o"),
    (47, 7, "S"), (50, 7, "S"), (48, 4, "V"), (51, 3, "V"),
    (58, 4, "T"), (60, 4, "*"), (62, 4, "$"), (63, 2, "o"),
    (66, 8, "o"), (67, 8, "o"),
    (71, 7, "l"), (74, 7, "S"), (77, 3, "V"), (80, 7, "c"), (83, 7, "X"),
    # combat
    (9, 7, "a"), (12, 4, "V"), (35, 6, "S"), (52, 7, "a"), (61, 4, "S"),
    (69, 4, "V"), (76, 7, "a"), (79, 7, "S"),
]:
    c.put(x, y, ch)
open("2-lantern-caves.txt", "w").write(c.text())
