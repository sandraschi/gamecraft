extends Node3D
## GameCraft grid walker: discrete moves, crate pushes, knight legality.
##
## Autoplay is off unless asked for: GAMECRAFT_AUTOPLAY=1 (the gate and the
## viewer's demo button) or the game settings' autoplay switch. Play hands the
## player the controls. The demo plays at demo_interval frames per move on a
## screen and at autoplay_interval when headless (the gate's frame budget).
@export var mode: String = "maze" # maze | soko | talk | chess
@export var step_size: float = 1.0
@export var grid_w: int = 8
@export var grid_h: int = 8
var visited: Array = []
var cursor: Vector2i = Vector2i(0, 0)
@export var autoplay: bool = false
@export var autoplay_plan: Array[int] = []
@export var autoplay_interval: int = 3
@export var demo_interval: int = 15
var _plan_index: int = 0
var _plan_clock: int = 0
var _interval: int = 3

# Sokoban bookkeeping: crates in scene order, the start position, the undo
# history (player cell plus every crate cell before each move), counters.
var _crates: Array = []
var _start: Dictionary = {}
var _history: Array = []
var _moves: int = 0
var _pushes: int = 0
var _solved: bool = false
var _hud: Label = null
const WOOD := Color(0.62, 0.40, 0.20)
const GOLD := Color(0.95, 0.75, 0.20)

func _ready() -> void:
    autoplay = OS.get_environment("GAMECRAFT_AUTOPLAY") == "1"
    _interval = autoplay_interval
    if DisplayServer.get_name() != "headless":
        _interval = max(demo_interval, 1)
    cursor = cell()
    if mode == "chess":
        draw_cursor()
    if mode == "soko":
        for child in get_parent().get_children():
            if child is Node3D and str(child.name).begins_with("Crate"):
                _crates.append(child)
        _start = _snapshot()
        _make_hud()
        _refresh()

func draw_cursor() -> void:
    var marker := get_node_or_null("Cursor")
    if marker is Node3D:
        (marker as Node3D).global_position = cell_pos(cursor) + Vector3(0, -0.35, 0)

func cell() -> Vector2i:
    return Vector2i(int(round(global_position.x / step_size)), int(round(global_position.z / step_size)))

func cell_pos(c: Vector2i) -> Vector3:
    return Vector3(float(c.x) * step_size, 0.5, float(c.y) * step_size)

func crate_at(c: Vector2i) -> Node3D:
    for child in get_parent().get_children():
        if child is Node3D and (child as Node3D).visible and str(child.name).begins_with("Crate"):
            if cell_of(child as Node3D) == c:
                return child as Node3D
    return null

func cell_of(node: Node3D) -> Vector2i:
    return Vector2i(int(round(node.global_position.x / step_size)), int(round(node.global_position.z / step_size)))

func is_wall(c: Vector2i) -> bool:
    if c.x < 0 or c.y < 0 or c.x >= grid_w or c.y >= grid_h:
        return true
    for child in get_parent().get_children():
        if child is Node3D and str(child.name).begins_with("Wall") and cell_of(child as Node3D) == c:
            return true
    return false

func try_step(d: Vector2i) -> void:
    var to: Vector2i = cell() + d
    if mode == "chess":
        to = cursor + d
        if to.x < 0 or to.y < 0 or to.x >= grid_w or to.y >= grid_h:
            return
        cursor = to
        draw_cursor()
        return
    if is_wall(to):
        return
    if mode == "soko":
        if _solved:
            return
        var crate := crate_at(to)
        if crate != null:
            var beyond: Vector2i = to + d
            if is_wall(beyond) or crate_at(beyond) != null:
                return
            _history.append(_snapshot())
            crate.global_position = Vector3(float(beyond.x) * step_size, 0.45, float(beyond.y) * step_size)
            _pushes += 1
        else:
            _history.append(_snapshot())
        _moves += 1
        global_position = cell_pos(to)
        _refresh()
        check_soko_win()
        return
    global_position = cell_pos(to)
    _check_reach()

func _snapshot() -> Dictionary:
    var cells: Array = []
    for crate in _crates:
        cells.append(cell_of(crate as Node3D))
    return {"player": cell(), "crates": cells, "moves": _moves, "pushes": _pushes}

func _restore(snap: Dictionary) -> void:
    global_position = cell_pos(snap["player"])
    var cells: Array = snap["crates"]
    for i in range(_crates.size()):
        var c: Vector2i = cells[i]
        (_crates[i] as Node3D).global_position = Vector3(float(c.x) * step_size, 0.45, float(c.y) * step_size)
    _moves = int(snap["moves"])
    _pushes = int(snap["pushes"])
    _solved = false
    _refresh()

func undo() -> void:
    if mode != "soko" or _history.is_empty():
        return
    _restore(_history.pop_back())

func restart() -> void:
    if mode != "soko" or _start.is_empty():
        return
    _history.clear()
    _restore(_start)
    _plan_index = 0
    _plan_clock = 0

func _on_target(c: Vector2i) -> bool:
    for child in get_parent().get_children():
        if child is Node3D and str(child.name).begins_with("Target") and cell_of(child as Node3D) == c:
            return true
    return false

func _refresh() -> void:
    var placed := 0
    for crate in _crates:
        var home := _on_target(cell_of(crate as Node3D))
        if home:
            placed += 1
        var mesh := (crate as Node3D).get_node_or_null("Mesh")
        if mesh is MeshInstance3D:
            var mat: Variant = (mesh as MeshInstance3D).material_override
            if mat is StandardMaterial3D:
                (mat as StandardMaterial3D).albedo_color = GOLD if home else WOOD
    if _hud != null:
        var head := "Solved in %d moves, %d pushes.  R plays again." % [_moves, _pushes] if _solved else "Crates home %d / %d" % [placed, _crates.size()]
        _hud.text = "%s\nMoves %d   Pushes %d\nArrows move   U undo   R restart   Esc quit" % [head, _moves, _pushes]

func _make_hud() -> void:
    var layer := CanvasLayer.new()
    add_child(layer)
    # A dark panel behind the text keeps it readable over walls and crates.
    var panel := PanelContainer.new()
    var box := StyleBoxFlat.new()
    box.bg_color = Color(0.03, 0.04, 0.07, 0.72)
    box.set_corner_radius_all(6)
    box.set_content_margin_all(10)
    panel.add_theme_stylebox_override("panel", box)
    panel.position = Vector2(12, 10)
    layer.add_child(panel)
    _hud = Label.new()
    _hud.add_theme_font_size_override("font_size", 22)
    _hud.add_theme_color_override("font_color", Color(1, 1, 1))
    _hud.add_theme_color_override("font_outline_color", Color(0, 0, 0))
    _hud.add_theme_constant_override("outline_size", 4)
    panel.add_child(_hud)

func is_player() -> bool:
    return true

func _check_reach() -> void:
    var here := cell()
    var host := get_tree().current_scene
    if host == null:
        return
    for child in get_parent().get_children():
        if not (child is Node3D):
            continue
        var name_text := str((child as Node3D).name)
        if cell_of(child as Node3D) != here:
            continue
        if name_text.begins_with("Goal"):
            if host.has_method("on_grid_win"):
                host.on_grid_win()
            return
        if name_text.begins_with("Npc") or name_text.begins_with("NPCTalk"):
            if host.has_method("_on_talk"):
                host.call("_on_talk", self)
            return
        if name_text.begins_with("Door"):
            if host.has_method("_on_door"):
                host.call("_on_door", self)
            return

func _physics_process(_delta: float) -> void:
    if not autoplay or _plan_index >= autoplay_plan.size():
        return
    _plan_clock += 1
    if _plan_clock < _interval:
        return
    _plan_clock = 0
    var code: int = autoplay_plan[_plan_index]
    _plan_index += 1
    if mode == "chess":
        var hop_x: int = int(floor(code / 5.0)) - 2
        var hop_z: int = code % 5 - 2
        knight_to(cursor + Vector2i(hop_x, hop_z))
        return
    match code:
        0:
            try_step(Vector2i(1, 0))
        1:
            try_step(Vector2i(-1, 0))
        2:
            try_step(Vector2i(0, 1))
        3:
            try_step(Vector2i(0, -1))

func knight_to(to: Vector2i) -> void:
    var from := cell()
    var dx: int = abs(to.x - from.x)
    var dy: int = abs(to.y - from.y)
    var legal := (dx == 1 and dy == 2) or (dx == 2 and dy == 1)
    if not legal:
        print("GameCraft: illegal knight move")
        return
    if is_wall(to):
        return
    global_position = cell_pos(to)
    cursor = to
    draw_cursor()
    if not visited.has(to):
        visited.append(to)
    check_chess_win()

func check_soko_win() -> void:
    for child in get_parent().get_children():
        if child is Node3D and str(child.name).begins_with("Target"):
            if crate_at(cell_of(child as Node3D)) == null:
                return
    _solved = true
    _refresh()
    var root := get_tree().current_scene
    if root != null and root.has_method("on_grid_win"):
        root.on_grid_win()

func check_chess_win() -> void:
    var need := 0
    var total := 0
    for child in get_parent().get_children():
        if child is Node3D and str(child.name).begins_with("Target"):
            total += 1
            if visited.has(cell_of(child as Node3D)):
                need += 1
    if total > 0 and need >= total:
        var root := get_tree().current_scene
        if root != null and root.has_method("on_grid_win"):
            root.on_grid_win()

func _unhandled_input(event: InputEvent) -> void:
    if mode == "soko":
        if event is InputEventKey and event.pressed and not event.echo:
            var key: int = (event as InputEventKey).keycode
            if key == KEY_U or key == KEY_Z or key == KEY_BACKSPACE:
                autoplay = false
                undo()
                return
            if key == KEY_R:
                autoplay = false
                restart()
                return
        if event is InputEventJoypadButton and event.pressed:
            var button: int = (event as InputEventJoypadButton).button_index
            if button == JOY_BUTTON_X:
                autoplay = false
                undo()
                return
            if button == JOY_BUTTON_Y:
                autoplay = false
                restart()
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
        autoplay = false
        try_step(d)
    if mode == "chess" and event.is_action_pressed("ui_accept"):
        knight_to(cursor)
