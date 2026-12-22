extends Node2D
## GameCraft sidescroller: builds a long level from level.json and runs it.
##
## Art is Kenney's Platformer Art Complete Pack (CC0, see art/LICENSE.txt), loaded
## straight from the PNG files so the project needs no import step. The level
## comes from gen.gd; this script turns its columns and pieces into tiles, bodies
## and areas, runs checkpoints, hearts, coins and the finish, draws the HUD, and
## drives the player when autoplay is on (GAMECRAFT_AUTOPLAY=1).

const Gen := preload("res://scripts/gen.gd")
const PlayerScript := preload("res://scripts/player.gd")
const Sfx := preload("res://scripts/sfx.gd")
const T := 70.0

const THEMES := {
	"grass": {"ground": "grass", "bg": "bg_grasslands", "sky": Color(0.55, 0.78, 0.95), "props": ["bush", "plant", "rock", "fence", "mushroomRed", "cactus"], "hills": true},
	"sand": {"ground": "sand", "bg": "bg_desert", "sky": Color(0.95, 0.85, 0.62), "props": ["cactus", "rock", "plant", "bush", "fenceBroken", "cactus"], "hills": true},
	"forest": {"ground": "grass", "bg": "bg_shroom", "sky": Color(0.1, 0.12, 0.28), "props": ["mushroomBrown", "mushroomRed", "plantPurple", "bush", "rock", "tochLit"], "hills": false, "night": true},
	"snow": {"ground": "snow", "bg": "bg_grasslands", "sky": Color(0.78, 0.86, 0.96), "props": ["pineSapling", "snowBallGround", "rock", "iglooAlt", "pineSaplingAlt", "snowhill"], "hills": true, "tint": Color(0.86, 0.92, 1.0)},
	"castle": {"ground": "castle", "bg": "bg_castle", "sky": Color(0.28, 0.24, 0.32), "props": ["tochLit", "window", "chain", "rock", "tochLit2", "fence"], "hills": false},
}

var cfg := {}
var theme := {}
var gen
var player: CharacterBody2D
var sfx: Sfx
var camera: Camera2D
var tex_cache := {}
var coins := 0
var coins_total := 0
var gems := 0
var stomps := 0
var deaths := 0
var act := 0
var respawn_at := Vector2.ZERO
var checkpoint_x := 0
var won := false
var started := false
var elapsed := 0.0
var autoplay := false
var paused := false
var hud := {}
var movers: Array = []
var enemies: Array = []
var bot_hold := 0.0
var bot_stuck := 0.0
var bot_best := 0.0
var bot_wait_mover := false
var card_time := 0.0

# ---------------------------------------------------------------- art

func tex(path: String) -> Texture2D:
	if tex_cache.has(path):
		return tex_cache[path]
	var img := Image.load_from_file(ProjectSettings.globalize_path("res://art/" + path + ".png"))
	var t: Texture2D = null
	if img != null and not img.is_empty():
		t = ImageTexture.create_from_image(img)
	tex_cache[path] = t
	return t

func sprite(path: String, pos: Vector2, parent: Node = self, centered := false) -> Sprite2D:
	var s := Sprite2D.new()
	s.texture = tex(path)
	s.centered = centered
	s.position = pos
	parent.add_child(s)
	return s

# ---------------------------------------------------------------- setup

func _ready() -> void:
	_bind_inputs()
	var f := FileAccess.open("res://level.json", FileAccess.READ)
	if f != null:
		var data: Variant = JSON.parse_string(f.get_as_text())
		if data is Dictionary:
			cfg = data
	theme = THEMES.get(str(cfg.get("theme", "grass")), THEMES["grass"])
	autoplay = OS.get_environment("GAMECRAFT_AUTOPLAY") == "1"
	gen = Gen.new()
	gen.build(cfg)
	RenderingServer.set_default_clear_color(theme["sky"])
	_background()
	_ground()
	for p in gen.pieces:
		_piece(p)
	_player()
	_hud()
	sfx = Sfx.new()
	add_child(sfx)
	if not Sfx.silent():
		sfx.start(str(cfg.get("theme", "grass")), int(cfg.get("seed", 1)))
		player.jumped.connect(sfx.play.bind("jump"))
		player.hurt_taken.connect(sfx.play.bind("hurt"))
	if theme.get("night", false):
		var cm := CanvasModulate.new()
		cm.color = Color(0.62, 0.64, 0.9)
		add_child(cm)
	elif theme.has("tint"):
		var cm := CanvasModulate.new()
		cm.color = theme["tint"]
		add_child(cm)
	_card("%s\nAct 1 of %d" % [str(cfg.get("title", "GameCraft Run")), gen.acts.size()], 2.5)
	var dump := OS.get_environment("GAMECRAFT_DUMP")
	if dump != "":
		var r := dump.split(",")
		var lo := int(r[0])
		var hi := int(r[1])
		print("heights ", gen.heights.slice(lo, hi))
		for pc in gen.pieces:
			if int(pc["x"]) >= lo and int(pc["x"]) < hi and str(pc["kind"]) != "coin" and str(pc["kind"]) != "prop":
				print("piece ", pc)
	print("GameCraft: level built, %d columns, %d coins, %d acts" % [gen.length, coins_total, gen.acts.size()])

func _bind_inputs() -> void:
	var keys := {
		"move_left": [KEY_LEFT, KEY_A], "move_right": [KEY_RIGHT, KEY_D],
		"jump": [KEY_SPACE, KEY_UP, KEY_W], "pause": [KEY_ESCAPE, KEY_P], "quit": [KEY_Q],
		"mute": [KEY_M],
	}
	var pads := {
		"move_left": [JOY_BUTTON_DPAD_LEFT], "move_right": [JOY_BUTTON_DPAD_RIGHT],
		"jump": [JOY_BUTTON_A, JOY_BUTTON_B], "pause": [JOY_BUTTON_START], "quit": [JOY_BUTTON_BACK],
		"mute": [],
	}
	for action in keys:
		if not InputMap.has_action(action):
			InputMap.add_action(action, 0.3)
		for code in keys[action]:
			var k := InputEventKey.new()
			k.physical_keycode = code
			InputMap.action_add_event(action, k)
		for b in pads[action]:
			var jb := InputEventJoypadButton.new()
			jb.button_index = b
			InputMap.action_add_event(action, jb)
	for pair in [["move_left", -1.0], ["move_right", 1.0]]:
		var m := InputEventJoypadMotion.new()
		m.axis = JOY_AXIS_LEFT_X
		m.axis_value = pair[1]
		InputMap.action_add_event(pair[0], m)
# ---------------------------------------------------------------- world

## Backdrop and clouds on their own canvas layers, scrolled by hand so they always
## fill the screen: the backdrop at an eighth of the camera's speed, clouds faster.
var backdrop: Array = []

func _background() -> void:
	var bg := tex(str(theme["bg"]))
	if bg != null:
		var layer := CanvasLayer.new()
		layer.layer = -10
		add_child(layer)
		var k := 760.0 / float(bg.get_height())
		var s := Sprite2D.new()
		s.texture = bg
		s.centered = false
		s.texture_repeat = CanvasItem.TEXTURE_REPEAT_ENABLED
		s.region_enabled = true
		s.region_rect = Rect2(0, 0, bg.get_width() * 8, bg.get_height())
		s.scale = Vector2(k, k)
		s.position = Vector2(0, -20)
		if theme.get("night", false):
			s.modulate = Color(0.3, 0.33, 0.55)
		layer.add_child(s)
		backdrop.append({"node": s, "factor": 0.12, "wrap": float(bg.get_width()) * k})
	var cl := CanvasLayer.new()
	cl.layer = -9
	add_child(cl)
	for i in 7:
		var c := sprite("cloud%d" % (1 + i % 3), Vector2(i * 260.0, 40.0 + float((i * 97) % 170)), cl)
		c.modulate = Color(1, 1, 1, 0.9 if not theme.get("night", false) else 0.2)
		backdrop.append({"node": c, "factor": 0.3, "wrap": 1820.0, "x0": i * 260.0})

func _scroll_backdrop() -> void:
	var cx := camera.get_screen_center_position().x
	for b in backdrop:
		var n: Node2D = b["node"]
		var w: float = b["wrap"]
		if b.has("x0"):
			n.position.x = fposmod(float(b["x0"]) - cx * float(b["factor"]), w) - 200.0
		else:
			n.position.x = -fposmod(cx * float(b["factor"]), w)
func _ground() -> void:
	var g := str(theme["ground"])
	var hs: Array[int] = gen.heights
	var x := 0
	while x < gen.length:
		var h: int = hs[x]
		if h == 0:
			x += 1
			continue
		if gen.slopes.has(x):
			_slope_column(x)
			x += 1
			continue
		var x0 := x
		while x < gen.length and hs[x] == h and not gen.slopes.has(x):
			x += 1
		# one body per run of equal height
		var body := StaticBody2D.new()
		var shape := CollisionShape2D.new()
		var rect := RectangleShape2D.new()
		rect.size = Vector2((x - x0) * T, h * T + 600.0)
		shape.shape = rect
		shape.position = Vector2((x0 + x) * T * 0.5, -h * T + rect.size.y * 0.5)
		body.add_child(shape)
		add_child(body)
		for c in range(x0, x):
			var left_open: bool = c == x0 and (c == 0 or hs[c - 1] < h)
			var right_open: bool = c == x - 1 and (c + 1 >= gen.length or hs[c + 1] < h)
			var top := g + "Mid"
			if left_open and right_open:
				top = g
			elif left_open:
				top = g + "Left"
			elif right_open:
				top = g + "Right"
			sprite(top, Vector2(c * T, -h * T))
			for r in range(-4, h - 1):
				sprite(g + "Center", Vector2(c * T, -(r + 1) * T))

## One 45 degree hill column: a sloped collider down to the ground's depth, the
## hill tile on top and its fill piece below, so the grass edge runs on unbroken.
func _slope_column(c: int) -> void:
	var g := str(theme["ground"])
	var h: int = gen.heights[c]
	var up: bool = int(gen.slopes[c]) > 0
	var x0 := c * T
	var x1 := (c + 1) * T
	var y_left := -(h - 1) * T if up else -h * T
	var y_right := -h * T if up else -(h - 1) * T
	var body := StaticBody2D.new()
	var shape := CollisionShape2D.new()
	var poly := ConvexPolygonShape2D.new()
	poly.points = PackedVector2Array([Vector2(x0, y_left), Vector2(x1, y_right), Vector2(x1, 600.0), Vector2(x0, 600.0)])
	shape.shape = poly
	body.add_child(shape)
	add_child(body)
	var side := "Left" if up else "Right"
	sprite(g + "Hill" + side, Vector2(x0, -h * T))
	if h > 1:
		sprite(g + "Hill" + side + "2", Vector2(x0, -(h - 1) * T))
	for r in range(-4, h - 2):
		sprite(g + "Center", Vector2(x0, -(r + 1) * T))

func _area(pos: Vector2, size: Vector2, on_enter: Callable) -> Area2D:
	var a := Area2D.new()
	var cs := CollisionShape2D.new()
	var r := RectangleShape2D.new()
	r.size = size
	cs.shape = r
	a.add_child(cs)
	a.position = pos
	if on_enter.is_valid():
		a.body_entered.connect(on_enter)
	add_child(a)
	return a

func _solid(pos: Vector2, size: Vector2, one_way := false) -> StaticBody2D:
	var b := StaticBody2D.new()
	var cs := CollisionShape2D.new()
	var r := RectangleShape2D.new()
	r.size = size
	cs.shape = r
	cs.one_way_collision = one_way
	cs.position = size * 0.5
	b.add_child(cs)
	b.position = pos
	add_child(b)
	return b

func _piece(p: Dictionary) -> void:
	var g := str(theme["ground"])
	var x := float(p["x"]) * T
	var y := -float(p.get("y", 0)) * T
	match str(p["kind"]):
		"coin":
			coins_total += 1
			var s := sprite("coinGold", Vector2(x + T * 0.5, y - T * 0.5), self, true)
			s.scale = Vector2(0.7, 0.7)
			var a := _area(Vector2(x + T * 0.5, y - T * 0.5), Vector2(40, 40), func(b): _coin(b, s))
			a.set_meta("sprite", s)
		"platform":
			var w := int(p["w"])
			for i in w:
				var nm := g + "HalfMid"
				if i == 0:
					nm = g + "HalfLeft"
				elif i == w - 1:
					nm = g + "HalfRight"
				sprite(nm, Vector2(x + i * T, y))
			_solid(Vector2(x, y), Vector2(w * T, 30), true)
		"bridge":
			var w := int(p["w"])
			for i in w:
				sprite("bridgeLogs", Vector2(x + i * T, y))
			_solid(Vector2(x, y), Vector2(w * T, 30))
		"mover":
			var body := AnimatableBody2D.new()
			body.sync_to_physics = true
			var cs := CollisionShape2D.new()
			var r := RectangleShape2D.new()
			r.size = Vector2(int(p["w"]) * T, 30)
			cs.shape = r
			cs.position = r.size * 0.5
			cs.one_way_collision = true
			body.add_child(cs)
			for i in int(p["w"]):
				sprite("stoneHalfMid" if i > 0 and i < int(p["w"]) - 1 else ("stoneHalfLeft" if i == 0 else "stoneHalfRight"), Vector2(i * T, 0), body)
			body.position = Vector2(x, y)
			add_child(body)
			movers.append({"body": body, "x0": x, "x1": x + (int(p["span"]) - int(p["w"])) * T, "y": y, "speed": 120.0})
		"spring":
			var s := sprite("springboardUp", Vector2(x, y - T))
			_area(Vector2(x + T * 0.5, y - 20), Vector2(50, 30), func(b): _spring(b, s))
		"spikes":
			sprite("spikes", Vector2(x, y - T))
			_area(Vector2(x + T * 0.5, y - 18), Vector2(56, 24), func(b): _hurt(b, x))
		"box":
			var s := sprite("boxCoinAlt", Vector2(x, y - T))
			_solid(Vector2(x, y - T), Vector2(T, T))
			var a := _area(Vector2(x + T * 0.5, y + 6), Vector2(50, 14), Callable())
			a.body_entered.connect(func(b): _bump(b, s, a))
		"water":
			var w := int(p["w"])
			for i in w:
				sprite("liquidWaterTop_mid", Vector2(x + i * T, y + T * 0.6))
				for r in 5:
					sprite("liquidWater", Vector2(x + i * T, y + T * (1.6 + r)))
		"fish":
			_enemy("fish", Vector2(x + T * 0.5, y + T), p)
		"slime", "snail", "fly":
			_enemy(str(p["kind"]), Vector2(x + T * 0.5, y - T * 0.3), p)
		"checkpoint":
			var s := sprite("flagRedHanging", Vector2(x, y - T))
			_area(Vector2(x + T * 0.5, y - T), Vector2(60, 200), func(b): _checkpoint(b, s, p))
		"exit":
			sprite("door_closedMid", Vector2(x, y - T))
			sprite("door_closedTop", Vector2(x, y - 2 * T))
			sprite("signExit", Vector2(x - T * 1.5, y - T))
			sprite("flagGreen", Vector2(x + T, y - T))
			_area(Vector2(x + T * 0.5, y - T), Vector2(70, 200), _finish)
		"prop":
			var props: Array = theme["props"]
			var nm := str(props[int(p["v"]) % props.size()])
			var t := tex(nm)
			if t != null:
				var s := sprite(nm, Vector2(x + (T - t.get_width()) * 0.5, y - t.get_height()))
				s.z_index = -1

func _enemy(kind: String, pos: Vector2, p: Dictionary) -> void:
	var a := Area2D.new()
	var cs := CollisionShape2D.new()
	var r := RectangleShape2D.new()
	r.size = Vector2(48, 30) if kind != "fly" else Vector2(56, 30)
	cs.shape = r
	a.add_child(cs)
	var s := AnimatedSprite2D.new()
	var frames := SpriteFrames.new()
	frames.add_animation("go")
	var names: Array = {"slime": ["slimeWalk1", "slimeWalk2"], "snail": ["snailWalk1", "snailWalk2"], "fly": ["flyFly1", "flyFly2"], "fish": ["fishSwim1", "fishSwim2"]}[kind]
	for n in names:
		frames.add_frame("go", tex(n))
	frames.set_animation_speed("go", 5.0)
	s.sprite_frames = frames
	s.play("go")
	s.position = Vector2(0, -6)
	a.add_child(s)
	a.position = pos
	add_child(a)
	var e := {"kind": kind, "area": a, "sprite": s, "alive": true, "home": pos, "dir": -1.0,
		"from": float(p.get("from", 0)) * T + T * 0.5, "to": float(p.get("to", 0)) * T + T * 0.5, "t": float(p["x"]) * 0.37}
	enemies.append(e)
	a.body_entered.connect(func(b): _touch_enemy(b, e))

func _player() -> void:
	player = CharacterBody2D.new()
	player.set_script(PlayerScript)
	var cs := CollisionShape2D.new()
	var cap := CapsuleShape2D.new()
	cap.radius = 22
	cap.height = 70
	cs.shape = cap
	cs.position = Vector2(0, -35)
	player.add_child(cs)
	var s := AnimatedSprite2D.new()
	s.name = "Sprite"
	var frames := SpriteFrames.new()
	var who := str(cfg.get("hero", "p1"))
	frames.add_animation("walk")
	for i in range(1, 12):
		frames.add_frame("walk", tex("player/%s_walk%02d" % [who, i]))
	frames.set_animation_speed("walk", 18.0)
	for a in ["stand", "jump", "hurt"]:
		frames.add_animation(a)
		frames.add_frame(a, tex("player/%s_%s" % [who, a]))
	s.sprite_frames = frames
	s.scale = Vector2(0.78, 0.78)
	s.position = Vector2(0, -38)
	player.add_child(s)
	player.position = Vector2(4 * T, -float(gen.heights[4]) * T - 2)
	respawn_at = player.position
	player.floor_snap_length = 12.0
	add_child(player)
	player.autorun = bool(cfg.get("autorun", false))
	player.bot = autoplay
	player.fell.connect(_fell)
	camera = Camera2D.new()
	camera.position_smoothing_enabled = true
	camera.position_smoothing_speed = 6.0
	camera.limit_left = 0
	camera.limit_right = int(gen.length * T)
	camera.limit_bottom = 260
	camera.zoom = Vector2(0.9, 0.9)
	add_child(camera)
	camera.make_current()

# ---------------------------------------------------------------- events

func _is_player(b: Node) -> bool:
	return b == player

func _coin(b: Node, s: Sprite2D) -> void:
	if not _is_player(b) or not s.visible:
		return
	s.visible = false
	coins += 1
	sfx.play("coin")

func _spring(b: Node, s: Sprite2D) -> void:
	if not _is_player(b):
		return
	player.spring()
	sfx.play("spring")
	s.texture = tex("springboardDown")
	get_tree().create_timer(0.3).timeout.connect(func(): s.texture = tex("springboardUp"))

func _hurt(b: Node, from_x: float) -> void:
	if _is_player(b):
		player.hit(from_x)
		if autoplay:
			print("GameCraft: spikes at column %d" % int(from_x / T))
		_check_hearts()

func _bump(b: Node, s: Sprite2D, a: Area2D) -> void:
	if not _is_player(b) or player.velocity.y > 50.0 or not a.monitoring:
		return
	a.set_deferred("monitoring", false)
	s.texture = tex("boxCoinAlt_disabled")
	coins += 2
	coins_total += 2
	sfx.play("box")

func _touch_enemy(b: Node, e: Dictionary) -> void:
	if not _is_player(b) or not e["alive"]:
		return
	var a: Area2D = e["area"]
	if player.velocity.y > 60.0 and player.global_position.y < a.global_position.y + 4.0 and e["kind"] != "fish":
		e["alive"] = false
		stomps += 1
		sfx.play("stomp")
		player.bounce()
		(e["sprite"] as AnimatedSprite2D).stop()
		(e["sprite"] as AnimatedSprite2D).modulate = Color(1, 1, 1, 0.5)
		a.set_deferred("monitoring", false)
		var tw := create_tween()
		tw.tween_property(a, "scale", Vector2(1.0, 0.2), 0.15)
		tw.tween_callback(a.queue_free)
	else:
		player.hit(a.global_position.x)
		if autoplay:
			print("GameCraft: hit by %s at column %d" % [e["kind"], int(a.global_position.x / T)])
		_check_hearts()

func _checkpoint(b: Node, s: Sprite2D, p: Dictionary) -> void:
	if not _is_player(b) or int(p["x"]) <= checkpoint_x:
		return
	checkpoint_x = int(p["x"])
	respawn_at = Vector2(float(p["x"]) * T + T * 0.5, -float(p["y"]) * T - 2)
	s.texture = tex("flagGreenHanging")
	sfx.play("flag")
	act = mini(act + 1, gen.acts.size() - 1)
	_card("Act %d of %d" % [act + 1, gen.acts.size()], 1.6)

func _check_hearts() -> void:
	if player.hearts <= 0:
		deaths += 1
		sfx.play("lose")
		_card("Out of hearts\nBack to the last flag", 1.6)
		_respawn()

func _fell() -> void:
	if autoplay:
		print("GameCraft: fell at column %d (x %.0f)" % [int(player.global_position.x / T), player.global_position.x])
	player.hearts -= 1
	sfx.play("lose")
	if player.hearts <= 0:
		deaths += 1
		_card("Out of hearts\nBack to the last flag", 1.6)
	_respawn()

func _respawn() -> void:
	if player.hearts <= 0:
		player.hearts = 3
	player.position = respawn_at
	player.velocity = Vector2.ZERO
	player.invulnerable = 1.0
	bot_best = respawn_at.x

func _finish(b: Node) -> void:
	if not _is_player(b) or won:
		return
	won = true
	player.frozen = true
	sfx.finish()
	var msg := "GameCraft: goal reached, %s in %.0f s, coins %d of %d, %d stomps, %d falls back to a flag" % [str(cfg.get("title", "run")), elapsed, coins, coins_total, stomps, deaths]
	print(msg)
	_card("Level complete!\nCoins %d of %d   Time %d s" % [coins, coins_total, int(elapsed)], 99.0)
	if autoplay:
		get_tree().create_timer(1.0).timeout.connect(func(): get_tree().quit())

# ---------------------------------------------------------------- loop

func _physics_process(delta: float) -> void:
	if paused:
		return
	if not won:
		elapsed += delta
	var t := elapsed
	for m in movers:
		var span: float = m["x1"] - m["x0"]
		var period := 2.0 * span / float(m["speed"]) + 2.0
		var k := fmod(t, period)
		var travel := span / float(m["speed"])
		var off := 0.0
		if k < 1.0:
			off = 0.0
		elif k < 1.0 + travel:
			off = (k - 1.0) * float(m["speed"])
		elif k < 2.0 + travel:
			off = span
		else:
			off = span - (k - 2.0 - travel) * float(m["speed"])
		(m["body"] as AnimatableBody2D).position = Vector2(float(m["x0"]) + off, float(m["y"]))
	for e in enemies:
		if not e["alive"]:
			continue
		var a: Area2D = e["area"]
		match str(e["kind"]):
			"slime", "snail":
				var sp := 70.0 if e["kind"] == "slime" else 40.0
				a.position.x += float(e["dir"]) * sp * delta
				if a.position.x < float(e["from"]):
					e["dir"] = 1.0
				elif a.position.x > float(e["to"]):
					e["dir"] = -1.0
				(e["sprite"] as AnimatedSprite2D).flip_h = float(e["dir"]) > 0.0
			"fly":
				e["t"] = float(e["t"]) + delta
				a.position = Vector2(e["home"]) + Vector2(sin(float(e["t"]) * 0.9) * 90.0, sin(float(e["t"]) * 2.1) * 25.0 - T * 2.7)
			"fish":
				e["t"] = float(e["t"]) + delta
				var ph := fmod(float(e["t"]), 3.2)
				var hgt := 0.0
				if ph < 1.0:
					hgt = sin(ph * PI) * 220.0
				a.position = Vector2(e["home"]) - Vector2(0, hgt)
	if autoplay and not won:
		_bot(delta)
		if Engine.get_physics_frames() % 600 == 0:
			print("GameCraft: t %d s, column %d of %d, hearts %d, falls %d, coins %d" % [int(elapsed), int(player.global_position.x / T), gen.length, player.hearts, deaths, coins])
	camera.position = player.position + Vector2(player.facing * 140.0 + player.velocity.x * 0.15, -120.0)
	_scroll_backdrop()
	_update_hud()

var shot_done := false

func _process(delta: float) -> void:
	var shot := OS.get_environment("GAMECRAFT_SHOT")
	if shot != "" and not shot_done and elapsed >= float(OS.get_environment("GAMECRAFT_SHOT_AT")):
		shot_done = true
		get_viewport().get_texture().get_image().save_png(shot)
		print("GameCraft: picture saved to ", shot)
		get_tree().quit()
	if Input.is_action_just_pressed("pause") and not autoplay:
		paused = not paused
		get_tree().paused = false
		player.frozen = paused or won
		_card("Paused\nEsc / P / Start to go on, Q / Back to quit" if paused else "", 99.0 if paused else 0.0)
	if paused and Input.is_action_just_pressed("quit"):
		get_tree().quit()
	if card_time > 0.0:
		card_time -= delta
		if card_time <= 0.0 and not paused and not won:
			(hud["card"] as Label).visible = false

# ---------------------------------------------------------------- bot

func _solid_top(col: int) -> int:
	if col < 0 or col >= gen.length:
		return 0
	var h: int = gen.heights[col]
	if h > 0:
		return h
	for p in gen.pieces:
		var k := str(p["kind"])
		if k == "platform" or k == "bridge":
			if col >= int(p["x"]) and col < int(p["x"]) + int(p["w"]):
				return int(p["y"])
	return 0

func _danger(col: int) -> bool:
	for p in gen.pieces:
		if int(p["x"]) == col and str(p["kind"]) == "spikes":
			return true
	return false

func _mover_at(col: int) -> Dictionary:
	for m in movers:
		var c0 := int(float(m["x0"]) / T)
		var c1 := int(float(m["x1"]) / T) + 2
		if col >= c0 - 1 and col <= c1:
			return m
	return {}

func _bot(delta: float) -> void:
	var px := player.global_position.x
	var col := int(floor(px / T))
	var within := px - col * T
	var here := _solid_top(col)
	var dir := 1.0
	var jump := false
	var on_floor := player.is_on_floor()
	# moving platform: wait at the edge, ride it, walk off at the far end
	var m := _mover_at(col + 1)
	if not m.is_empty() and on_floor:
		var body: AnimatableBody2D = m["body"]
		var plat_l := body.position.x
		var plat_r := plat_l + 2.0 * T
		var riding := px >= plat_l - 4.0 and px <= plat_r + 4.0 and absf(player.global_position.y - body.position.y) < 12.0
		if riding:
			dir = 0.0
			if plat_l >= float(m["x1"]) - 2.0:
				dir = 1.0
			elif px < plat_l + 30.0:
				dir = 0.4
			elif px > plat_r - 30.0:
				dir = -0.4
		elif px < float(m["x0"]):
			var edge := float(m["x0"])
			if px > edge - 30.0:
				dir = 0.0
				if plat_l <= float(m["x0"]) + 4.0:
					dir = 1.0
	else:
		if on_floor:
			var next := _solid_top(col + 1)
			var next2 := _solid_top(col + 2)
			var wall: bool = next > here and not gen.slopes.has(col + 1)
			var pit := next == 0 or next < here - 1
			var spikes := _danger(col + 1) or (_danger(col + 2) and within > 40.0)
			if (pit or spikes) and within > T - 26.0:
				jump = true
			# standing on the very edge of a platform over open air: go now
			if here == 0:
				jump = true
			if wall and within > T - 40.0:
				jump = true
			if next == 0 and next2 > 0 and next2 < here and within > T - 26.0:
				jump = true
			for e in enemies:
				if not e["alive"] or e["kind"] == "fly" or e["kind"] == "fish":
					continue
				var dx := (e["area"] as Area2D).global_position.x - px
				if dx > 20.0 and dx < 120.0:
					jump = true
			# a springboard right ahead: walk onto it
			for p in gen.pieces:
				if str(p["kind"]) == "spring" and int(p["x"]) == col + 1:
					jump = false
		# stuck against something: jump
		if px > bot_best + 2.0:
			bot_best = px
			bot_stuck = 0.0
		else:
			bot_stuck += delta
			if bot_stuck > 0.8 and on_floor:
				jump = true
				bot_stuck = 0.0
	var tr := OS.get_environment("GAMECRAFT_TRACE")
	if tr != "" and Engine.get_physics_frames() % 3 == 0:
		var rr := tr.split(",")
		if col >= int(rr[0]) and col <= int(rr[1]):
			print("trace col %d in %.0f y %.0f vx %.0f vy %.0f floor %s jump %s dir %.1f" % [col, within, player.global_position.y, player.velocity.x, player.velocity.y, on_floor, jump, dir])
	if jump:
		# size the jump to the gap: short hops between close platforms, full jumps otherwise
		var holes := 0
		while holes < 5 and _solid_top(col + 1 + holes) == 0:
			holes += 1
		var land := _solid_top(col + 1 + holes)
		bot_hold = 0.5
		if holes > 0 and holes <= 2 and land <= maxi(here, 1):
			bot_hold = 0.2
		elif holes > 0 and holes <= 2:
			bot_hold = 0.32
		player.bot_jump_pressed = true
	bot_hold = maxf(0.0, bot_hold - delta)
	player.bot_jump = bot_hold > 0.0
	player.bot_dir = dir

# ---------------------------------------------------------------- hud

func _hud() -> void:
	var layer := CanvasLayer.new()
	add_child(layer)
	var panel := HBoxContainer.new()
	panel.position = Vector2(20, 16)
	panel.add_theme_constant_override("separation", 10)
	layer.add_child(panel)
	var hearts := []
	for i in 3:
		var tr := TextureRect.new()
		tr.texture = tex("hud/hud_heartFull")
		tr.custom_minimum_size = Vector2(44, 40)
		tr.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		tr.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		panel.add_child(tr)
		hearts.append(tr)
	var coin := TextureRect.new()
	coin.texture = tex("hud/hud_coins")
	coin.custom_minimum_size = Vector2(40, 40)
	coin.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	coin.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	panel.add_child(coin)
	var info := Label.new()
	info.add_theme_font_size_override("font_size", 26)
	info.add_theme_color_override("font_color", Color.WHITE)
	info.add_theme_color_override("font_outline_color", Color.BLACK)
	info.add_theme_constant_override("outline_size", 6)
	panel.add_child(info)
	var bar_bg := ColorRect.new()
	bar_bg.color = Color(0, 0, 0, 0.45)
	bar_bg.position = Vector2(20, 66)
	bar_bg.size = Vector2(300, 10)
	layer.add_child(bar_bg)
	var bar := ColorRect.new()
	bar.color = Color(1.0, 0.82, 0.25)
	bar.position = Vector2(20, 66)
	bar.size = Vector2(0, 10)
	layer.add_child(bar)
	var help := Label.new()
	help.text = "Arrows / A D / stick: run    Space / W / A button: jump (hold for higher)    Esc / Start: pause    M: sound" if not autoplay else "Autoplay"
	help.add_theme_font_size_override("font_size", 18)
	help.add_theme_color_override("font_color", Color.WHITE)
	help.add_theme_color_override("font_outline_color", Color.BLACK)
	help.add_theme_constant_override("outline_size", 5)
	help.anchor_top = 1.0
	help.anchor_bottom = 1.0
	help.position = Vector2(20, -40)
	help.set_anchors_preset(Control.PRESET_BOTTOM_LEFT)
	help.offset_top = -40
	help.offset_left = 20
	layer.add_child(help)
	var card := Label.new()
	card.add_theme_font_size_override("font_size", 40)
	card.add_theme_color_override("font_color", Color.WHITE)
	card.add_theme_color_override("font_outline_color", Color(0, 0, 0))
	card.add_theme_constant_override("outline_size", 10)
	card.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	card.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	card.set_anchors_preset(Control.PRESET_FULL_RECT)
	card.visible = false
	layer.add_child(card)
	hud = {"hearts": hearts, "info": info, "bar": bar, "card": card}

func _card(text: String, secs: float) -> void:
	if hud.is_empty():
		return
	var c: Label = hud["card"]
	c.text = text
	c.visible = text != ""
	card_time = secs

func _update_hud() -> void:
	if hud.is_empty():
		return
	var hearts: Array = hud["hearts"]
	for i in hearts.size():
		(hearts[i] as TextureRect).texture = tex("hud/hud_heartFull" if i < player.hearts else "hud/hud_heartEmpty")
	(hud["info"] as Label).text = "%d / %d     Act %d of %d     %d s" % [coins, coins_total, act + 1, gen.acts.size(), int(elapsed)]
	(hud["bar"] as ColorRect).size.x = 300.0 * clampf(player.global_position.x / (gen.length * T), 0.0, 1.0)
