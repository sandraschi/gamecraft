extends Node3D
## GameCraft Sokoban level pack.
##
## Every level is a text map (rows joined by "|"; # wall, space floor, $ crate,
## . target, * crate on target, @ player, + player on target, _ outside). The
## forge proved each level solvable with an optimal solver and baked that
## solution as the level's par and as its demo. Progress (unlocked levels, best
## scores) is saved to user://sokoban_pack.json, except in demo or gate runs.
@export var levels: PackedStringArray = PackedStringArray()
@export var names: PackedStringArray = PackedStringArray()
@export var par_moves: PackedInt32Array = PackedInt32Array()
@export var par_pushes: PackedInt32Array = PackedInt32Array()
@export var plans: PackedStringArray = PackedStringArray()
@export var autoplay: bool = false
@export var autoplay_interval: int = 3
@export var demo_interval: int = 12

const SAVE_PATH := "user://sokoban_pack.json"
const WOOD := Color(0.62, 0.40, 0.20)
const GOLD := Color(0.95, 0.75, 0.20)
const STEPS := [Vector2i(1, 0), Vector2i(-1, 0), Vector2i(0, 1), Vector2i(0, -1)]

var index: int = 0
var walls: Dictionary = {}
var targets: Dictionary = {}
var crates: Array = []
var crate_nodes: Array = []
var player: Vector2i = Vector2i.ZERO
var player_node: Node3D = null
var history: Array = []
var moves: int = 0
var pushes: int = 0
var solved: bool = false
var unlocked: int = 1
var best: Dictionary = {}
var _start: Dictionary = {}
var _level_root: Node3D = null
var _hud: Label = null
var _interval: int = 3
var _plan_index: int = 0
var _clock: int = 0
var _pause: int = 0
var _w: int = 0
var _h: int = 0
var _headless: bool = false
var _demo: bool = false

func _ready() -> void:
    _demo = OS.get_environment("GAMECRAFT_AUTOPLAY") == "1"
    autoplay = _demo
    _headless = DisplayServer.get_name() == "headless"
    _interval = autoplay_interval if _headless else maxi(demo_interval, 1)
    if not _demo:
        _load_progress()
    _make_hud()
    load_level(0 if _demo else min(unlocked - 1, levels.size() - 1))

func is_player() -> bool:
    return true

# ---------------------------------------------------------------- building

func _mat(color: Color) -> StandardMaterial3D:
    var m := StandardMaterial3D.new()
    m.albedo_color = color
    m.roughness = 0.85
    return m

func _mesh(mesh: Mesh, mat: Material, pos: Vector3) -> MeshInstance3D:
    var node := MeshInstance3D.new()
    node.mesh = mesh
    node.material_override = mat
    node.position = pos
    _level_root.add_child(node)
    return node

func load_level(i: int) -> void:
    if levels.is_empty():
        return
    index = clampi(i, 0, levels.size() - 1)
    if _level_root != null:
        _level_root.free()
    _level_root = Node3D.new()
    _level_root.name = "Level"
    add_child(_level_root)
    walls.clear()
    targets.clear()
    crates.clear()
    crate_nodes.clear()
    var rows: PackedStringArray = levels[index].split("|")
    _h = rows.size()
    _w = 0
    var tile := BoxMesh.new()
    tile.size = Vector3(1, 0.1, 1)
    var block := BoxMesh.new()
    block.size = Vector3(1, 1, 1)
    var pad := BoxMesh.new()
    pad.size = Vector3(0.8, 0.06, 0.8)
    var box := BoxMesh.new()
    box.size = Vector3(0.86, 0.86, 0.86)
    var floor_a := _mat(Color(0.58, 0.54, 0.46))
    var floor_b := _mat(Color(0.51, 0.47, 0.40))
    var stone := _mat(Color(0.40, 0.38, 0.42))
    var teal := _mat(Color(0.20, 0.78, 0.72))
    for z in range(_h):
        var row: String = rows[z]
        _w = maxi(_w, row.length())
        for x in range(row.length()):
            var ch: String = row[x]
            var c := Vector2i(x, z)
            if ch == "#":
                walls[c] = true
                _mesh(block, stone, Vector3(x, 0.5, z))
            elif ch != "_":
                _mesh(tile, floor_a if (x + z) % 2 == 0 else floor_b, Vector3(x, -0.05, z))
                if ch == "." or ch == "*" or ch == "+":
                    targets[c] = true
                    _mesh(pad, teal, Vector3(x, 0.03, z))
                if ch == "$" or ch == "*":
                    crates.append(c)
                if ch == "@" or ch == "+":
                    player = c
    for c in crates:
        crate_nodes.append(_mesh(box, _mat(WOOD), Vector3(c.x, 0.45, c.y)))
    var body := CapsuleMesh.new()
    body.radius = 0.3
    body.height = 0.8
    player_node = _mesh(body, _mat(Color(0.35, 0.59, 1.0)), Vector3(player.x, 0.45, player.y))
    moves = 0
    pushes = 0
    _start = _snapshot()
    history.clear()
    solved = false
    _plan_index = 0
    _clock = 0
    _pause = 0
    _frame_camera()
    _place()
    _refresh()

func _frame_camera() -> void:
    var cam := get_parent().get_node_or_null("Camera3D")
    if not (cam is Camera3D):
        return
    var span := float(maxi(_w, _h))
    var pitch := 0.98
    var dist := span * 0.85 + 2.0
    var cx := (float(_w) - 1.0) / 2.0
    var cz := (float(_h) - 1.0) / 2.0
    (cam as Camera3D).position = Vector3(cx, dist * sin(pitch), cz + dist * cos(pitch))
    (cam as Camera3D).rotation = Vector3(-pitch, 0, 0)

# ---------------------------------------------------------------- rules

func _snapshot() -> Dictionary:
    return {"p": player, "c": crates.duplicate(), "m": moves, "s": pushes}

func _restore(snap: Dictionary) -> void:
    player = snap["p"]
    crates = (snap["c"] as Array).duplicate()
    moves = int(snap["m"])
    pushes = int(snap["s"])
    solved = false
    _place()
    _refresh()

func try_step(d: Vector2i) -> void:
    if solved:
        return
    var to := player + d
    if walls.has(to) or to.x < 0 or to.y < 0 or to.x >= _w or to.y >= _h:
        return
    var k := crates.find(to)
    if k >= 0:
        var beyond := to + d
        if walls.has(beyond) or crates.has(beyond):
            return
        history.append(_snapshot())
        crates[k] = beyond
        pushes += 1
    else:
        history.append(_snapshot())
    player = to
    moves += 1
    _place()
    _check_solved()
    _refresh()

func undo() -> void:
    if history.is_empty():
        return
    _restore(history.pop_back())

func restart() -> void:
    history.clear()
    moves = 0
    pushes = 0
    _restore(_start)
    _plan_index = 0
    _clock = 0

func _place() -> void:
    if player_node != null:
        player_node.position = Vector3(player.x, 0.45, player.y)
    for i in range(crate_nodes.size()):
        var node: MeshInstance3D = crate_nodes[i]
        var c: Vector2i = crates[i]
        node.position = Vector3(c.x, 0.45, c.y)
        (node.material_override as StandardMaterial3D).albedo_color = GOLD if targets.has(c) else WOOD

func _check_solved() -> void:
    for c in crates:
        if not targets.has(c):
            return
    solved = true
    print("GameCraft: level %d solved in %d moves, %d pushes" % [index + 1, moves, pushes])
    if not _demo:
        unlocked = clampi(maxi(unlocked, index + 2), 1, levels.size())
        var key := str(index)
        var prev: Array = best.get(key, [])
        if prev.is_empty() or moves < int(prev[0]) or (moves == int(prev[0]) and pushes < int(prev[1])):
            best[key] = [moves, pushes]
        _save_progress()
    var host := get_tree().current_scene
    if host != null and host.has_method("on_grid_win"):
        host.on_grid_win()
    _pause = 0

func next_level() -> void:
    if index + 1 < levels.size() and (index + 1 < unlocked or solved or _demo):
        load_level(index + 1)

func previous_level() -> void:
    if index > 0:
        load_level(index - 1)

# ---------------------------------------------------------------- progress

func _load_progress() -> void:
    var file := FileAccess.open(SAVE_PATH, FileAccess.READ)
    if file == null:
        return
    var data: Variant = JSON.parse_string(file.get_as_text())
    if typeof(data) != TYPE_DICTIONARY:
        return
    unlocked = clampi(int(data.get("unlocked", 1)), 1, maxi(levels.size(), 1))
    var b: Variant = data.get("best", {})
    if typeof(b) == TYPE_DICTIONARY:
        best = b

func _save_progress() -> void:
    var file := FileAccess.open(SAVE_PATH, FileAccess.WRITE)
    if file == null:
        return
    file.store_string(JSON.stringify({"unlocked": unlocked, "best": best}))

# ---------------------------------------------------------------- HUD

func _make_hud() -> void:
    var layer := CanvasLayer.new()
    add_child(layer)
    var panel := PanelContainer.new()
    var style := StyleBoxFlat.new()
    style.bg_color = Color(0.03, 0.04, 0.07, 0.72)
    style.set_corner_radius_all(6)
    style.set_content_margin_all(10)
    panel.add_theme_stylebox_override("panel", style)
    panel.position = Vector2(12, 10)
    layer.add_child(panel)
    _hud = Label.new()
    _hud.add_theme_font_size_override("font_size", 20)
    _hud.add_theme_color_override("font_color", Color(1, 1, 1))
    panel.add_child(_hud)

func _refresh() -> void:
    if _hud == null:
        return
    var title := "Level %d / %d   %s" % [index + 1, levels.size(), names[index] if index < names.size() else ""]
    var par := "par %d moves, %d pushes" % [par_moves[index], par_pushes[index]] if index < par_moves.size() else ""
    var mine := ""
    var key := str(index)
    if best.has(key):
        var b: Array = best[key]
        mine = "   your best %d / %d" % [int(b[0]), int(b[1])]
    var status := "Moves %d   Pushes %d   (%s)%s" % [moves, pushes, par, mine]
    if solved:
        var verdict := "  Par beaten!" if index < par_moves.size() and moves < par_moves[index] else ("  Par matched." if index < par_moves.size() and moves == par_moves[index] else "")
        status = "Solved in %d moves, %d pushes.%s  Enter: next level" % [moves, pushes, verdict]
    var keys := "Arrows move   U undo   R restart   N / P next / previous level   Esc quit"
    if _demo:
        keys = "Demo: the optimal solution plays itself. Arrows take over."
    _hud.text = "%s\n%s\n%s" % [title, status, keys]

# ---------------------------------------------------------------- demo and input

func _physics_process(_delta: float) -> void:
    if not autoplay:
        return
    if solved:
        _pause += 1
        if _pause >= (1 if _headless else 90):
            if index + 1 < levels.size():
                load_level(index + 1)
            else:
                autoplay = false
        return
    if index >= plans.size():
        return
    var plan: String = plans[index]
    if _plan_index >= plan.length():
        return
    _clock += 1
    if _clock < _interval:
        return
    _clock = 0
    var code := int(plan[_plan_index])
    _plan_index += 1
    if code >= 0 and code < STEPS.size():
        try_step(STEPS[code])

func _take_over() -> void:
    autoplay = false

func _unhandled_input(event: InputEvent) -> void:
    if event is InputEventKey and event.pressed and not event.echo:
        var key: int = (event as InputEventKey).keycode
        match key:
            KEY_U, KEY_Z, KEY_BACKSPACE:
                _take_over()
                undo()
                return
            KEY_R:
                _take_over()
                restart()
                return
            KEY_N, KEY_PAGEDOWN:
                _take_over()
                next_level()
                return
            KEY_P, KEY_PAGEUP:
                _take_over()
                previous_level()
                return
            KEY_ENTER, KEY_KP_ENTER:
                if solved:
                    _take_over()
                    next_level()
                return
    if event is InputEventJoypadButton and event.pressed:
        var button: int = (event as InputEventJoypadButton).button_index
        match button:
            JOY_BUTTON_X:
                _take_over()
                undo()
                return
            JOY_BUTTON_Y:
                _take_over()
                restart()
                return
            JOY_BUTTON_LEFT_SHOULDER:
                _take_over()
                previous_level()
                return
            JOY_BUTTON_RIGHT_SHOULDER, JOY_BUTTON_A:
                if button == JOY_BUTTON_RIGHT_SHOULDER or solved:
                    _take_over()
                    next_level()
                return
    var d := Vector2i.ZERO
    if event.is_action_pressed("ui_left"):
        d = Vector2i(-1, 0)
    elif event.is_action_pressed("ui_right"):
        d = Vector2i(1, 0)
    elif event.is_action_pressed("ui_up"):
        d = Vector2i(0, -1)
    elif event.is_action_pressed("ui_down"):
        d = Vector2i(0, 1)
    if d != Vector2i.ZERO:
        _take_over()
        try_step(d)
