extends RefCounted
## Sidescroller level generator: deterministic from the seed in level.json.
##
## The level is a row of columns (one per tile). Each column has a ground height
## in tiles (0 means a pit) and the generator places pieces on top: floating
## platforms, moving platforms, springs, spikes, boxes, enemies, coins, props.
## Every piece is sized to what the player can always clear: a jump rises about
## three tiles and carries about four and a half at run speed, so gaps are at most
## three tiles and steps at most two; hills are 45 degree slopes the player simply walks.
## The autoplay bot reads the same pieces.

const TILE := 70.0

var rng := RandomNumberGenerator.new()
var heights: Array[int] = []        # ground height per column, 0 = pit
var pieces: Array[Dictionary] = []  # {kind, x, y, ...} in tile units
var acts: Array[int] = []           # first column of each act
var length := 0
var slopes := {}                   # column -> 1 (rises to the right) or -1 (falls); its height is the high side

func build(cfg: Dictionary) -> void:
	rng.seed = int(cfg.get("seed", 7))
	var act_len: int = int(cfg.get("act_length", 180))
	var act_count: int = int(cfg.get("acts", 3))
	var diff: int = int(cfg.get("difficulty", 2))
	var h := 3
	_flat(14, h)
	for a in act_count:
		acts.append(heights.size())
		if a > 0:
			_flat(6, h)
			pieces.append({"kind": "checkpoint", "x": heights.size() - 3, "y": h})
		var end := heights.size() + act_len
		while heights.size() < end:
			h = _chunk(h, a, diff)
		_flat(4, h)
	_flat(12, h)
	pieces.append({"kind": "exit", "x": heights.size() - 6, "y": h})
	length = heights.size()
	_decorate()

func _flat(n: int, h: int) -> void:
	for i in n:
		heights.append(h)

func _pick(weights: Dictionary) -> String:
	var total := 0.0
	for k in weights:
		total += float(weights[k])
	var r := rng.randf() * total
	for k in weights:
		r -= float(weights[k])
		if r <= 0.0:
			return k
	return weights.keys()[0]

## One stretch of level; returns the ground height it ends on.
func _chunk(h: int, act: int, diff: int) -> int:
	var hard := act + diff
	var kind := _pick({
		"run": 3, "step": 3, "gap": 3, "hop": 2 + act, "spikes": 1 + act,
		"slime": 2, "snail": 1 + act, "fly": act, "boxes": 2, "spring": 1 + act,
		"mover": act, "water": 1, "bridge": 2, "stairs": 2,
	})
	var x := heights.size()
	match kind:
		"run":
			var n := rng.randi_range(5, 9)
			_flat(n, h)
			_coin_row(x + 1, h + 1, n - 2)
		"step":
			var nh := clampi(h + rng.randi_range(-2, 2), 2, 6)
			if nh == h:
				nh = clampi(h + 1, 2, 6)
			_flat(rng.randi_range(4, 7), nh)
			h = nh
		"gap":
			var w := rng.randi_range(2, 2 + mini(hard, 3) / 2)
			_pit(w)
			_coin_arc(x, h + 2, w)
			_flat(rng.randi_range(4, 6), h)
		"hop":
			# floating platforms over a wide pit
			var steps := rng.randi_range(2, 3)
			_flat(2, h)
			var px := heights.size()
			var y := h + 1
			for s in steps:
				_pit(2)
				var w := rng.randi_range(2, 3)
				_pit(w)
				pieces.append({"kind": "platform", "x": heights.size() - w, "y": y, "w": w})
				pieces.append({"kind": "coin", "x": heights.size() - w + w / 2, "y": y + 1})
				y = clampi(y + rng.randi_range(-1, 1), h, h + 2)
			_pit(2)
			pieces.append({"kind": "hop", "x": px})
			_flat(rng.randi_range(4, 6), h)
		"spikes":
			_flat(2, h)
			var w := rng.randi_range(1, 2)
			for i in w:
				pieces.append({"kind": "spikes", "x": heights.size(), "y": h})
				heights.append(h)
			_flat(4, h)
		"slime", "snail":
			var n := rng.randi_range(7, 10)
			_flat(n, h)
			pieces.append({"kind": kind, "x": x + 2, "y": h, "from": x + 1, "to": x + n - 2})
		"fly":
			var n := rng.randi_range(7, 9)
			_flat(n, h)
			pieces.append({"kind": "fly", "x": x + n / 2, "y": h + 3})
			_coin_row(x + 1, h + 1, 2)
		"boxes":
			var n := rng.randi_range(6, 8)
			_flat(n, h)
			for i in rng.randi_range(1, 3):
				pieces.append({"kind": "box", "x": x + 2 + i, "y": h + 3})
		"spring":
			# a ledge two to three tiles above, reached from a springboard
			_flat(3, h)
			pieces.append({"kind": "spring", "x": heights.size() - 1, "y": h})
			var nh := mini(h + 3, 7)
			_flat(rng.randi_range(5, 7), nh)
			_coin_row(heights.size() - 4, nh + 1, 3)
			h = nh
		"mover":
			_flat(2, h)
			var w := rng.randi_range(5, 7)
			var px := heights.size()
			_pit(w)
			pieces.append({"kind": "mover", "x": px, "y": h, "span": w, "w": 2})
			_flat(rng.randi_range(4, 6), h)
		"water":
			_flat(2, h)
			var w := rng.randi_range(2, 3)
			var px := heights.size()
			for i in w:
				heights.append(0)
			pieces.append({"kind": "water", "x": px, "y": h, "w": w})
			pieces.append({"kind": "fish", "x": px + w / 2, "y": h})
			_flat(4, h)
		"bridge":
			_flat(2, h)
			var w := rng.randi_range(4, 6)
			var px := heights.size()
			_pit(w)
			pieces.append({"kind": "bridge", "x": px, "y": h, "w": w})
			_coin_row(px, h + 1, w)
			_flat(3, h)
		"stairs":
			# a hill of 45 degree slopes: walked up and down, never jumped
			var up := mini(rng.randi_range(2, 3), 7 - h)
			if up <= 0:
				_flat(3, h)
			else:
				_flat(1, h)
				for i in up:
					slopes[heights.size()] = 1
					heights.append(h + i + 1)
				h += up
				var top := rng.randi_range(3, 5)
				_coin_row(heights.size(), h + 1, top)
				_flat(top, h)
				for i in up:
					slopes[heights.size()] = -1
					heights.append(h - i)
				h -= up
				_flat(1, h)
	return h

func _pit(w: int) -> void:
	for i in w:
		heights.append(0)

func _coin_row(x: int, y: int, n: int) -> void:
	for i in n:
		pieces.append({"kind": "coin", "x": x + i, "y": y})

func _coin_arc(x: int, y: int, w: int) -> void:
	for i in w:
		pieces.append({"kind": "coin", "x": x + i, "y": y + (1 if i > 0 and i < w - 1 else 0)})

## Props on flat ground: bushes, rocks, plants, fences, signs.
func _decorate() -> void:
	var taken := {}
	for p in pieces:
		taken[int(p["x"])] = true
	for x in range(2, length - 2):
		if heights[x] == 0 or slopes.has(x) or heights[x - 1] != heights[x] or heights[x + 1] != heights[x] or taken.has(x):
			continue
		if rng.randf() < 0.22:
			pieces.append({"kind": "prop", "x": x, "y": heights[x], "v": rng.randi_range(0, 7)})
			taken[x] = true

## Highest ground or piece top at a column (for the bot and spawning).
func top_at(x: int) -> int:
	if x < 0 or x >= length:
		return 0
	return heights[x]
