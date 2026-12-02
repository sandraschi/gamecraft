//! Shared `GDScript` templates. One copy per game lives in that game's
//! `scripts/` dir so every depot folder opens standalone.

/// Root-attached runtime: spin, score, goal, checkpoints, kill, hints,
/// talk/door/key state, pong points, autofire bullet pool.
pub const RUNTIME: &str = r#"extends Node
## Shared GameCraft runtime (attached to the scene root).
@export var dialogue: Array[String] = []
@export var needs_key: bool = false
@export var autofire: bool = false
@export var fire_interval: float = 0.4
@export var bullet_speed: float = 14.0
@export var checkpoints_to_win: int = 0
@export var rings_to_win: int = 0
@export var points_to_win: int = 0
@export var bricks_to_win: int = 0

var score: int = 0
var talk_index: int = 0
var has_key: bool = false
var won: bool = false
var checkpoints: int = 0
var rings_passed: int = 0
var points_left: int = 0
var points_right: int = 0
var fire_clock: float = 0.0
var bullets: Array = []
var bullet_index: int = 0
var enemies_down: int = 0
var total_to_win: int = 0

func _ready() -> void:
    _bind_gamepad()
    _apply_overlay()
    for child in get_children():
        if child is Node3D and str(child.name).begins_with("Bullet"):
            bullets.append(child)

func _process(delta: float) -> void:
    for child in get_children():
        if child is Node3D and (child as Node3D).visible and str(child.name).begins_with("Coin"):
            (child as Node3D).rotate_y(delta * 2.0)
    if autofire and not won:
        fire_clock += delta
        if fire_clock >= fire_interval:
            fire_clock = 0.0
            fire_bullet()

func _bind_gamepad() -> void:
    # Built-in ui_* actions already cover movement on a pad, but ui_accept is
    # keys-only, so A would do nothing. Add the buttons rather than rewriting
    # project.godot for every game.
    _add_joy_button("ui_accept", JOY_BUTTON_A)
    _add_joy_button("ui_cancel", JOY_BUTTON_B)

func _add_joy_button(action: String, button: int) -> void:
    for existing in InputMap.action_get_events(action):
        if existing is InputEventJoypadButton and existing.button_index == button:
            return
    var event := InputEventJoypadButton.new()
    event.button_index = button
    InputMap.action_add_event(action, event)

func _unhandled_input(event: InputEvent) -> void:
    if event.is_action_pressed("ui_cancel"):
        get_tree().quit()

func _apply_overlay() -> void:
    # Optional per-game tuning written by the viewer (game dir + settings.json).
    # Multiplicative, so one schema fits every game; absent or unreadable means
    # defaults, never an error screen.
    var file := FileAccess.open("res://settings.json", FileAccess.READ)
    if file == null:
        return
    var data: Variant = JSON.parse_string(file.get_as_text())
    if typeof(data) != TYPE_DICTIONARY:
        return
    var player := get_node_or_null("%Player")
    if player == null:
        for child in get_children():
            if child is Node3D and str((child as Node3D).name) == "Player":
                player = child
                break
    if player == null:
        return
    if data.has("speed_mult"):
        _scale_if_present(player, "speed", float(data["speed_mult"]))
    if data.has("gravity_mult"):
        _scale_if_present(player, "gravity", float(data["gravity_mult"]))
    if data.has("jump_mult"):
        _scale_if_present(player, "jump_velocity", float(data["jump_mult"]))
    # The verifier and the demo button own autoplay through the environment.
    if data.has("autoplay") and OS.get_environment("GAMECRAFT_AUTOPLAY") == "":
        var wanted: bool = bool(data["autoplay"])
        _set_if_present(player, "autoplay", wanted)
        var auto := get_node_or_null("Autoplay")
        if auto != null:
            _set_if_present(auto, "enabled", wanted)

func _scale_if_present(node: Object, key: String, factor: float) -> void:
    for prop in node.get_property_list():
        if prop is Dictionary and str(prop.get("name")) == key:
            var base: float = float(node.get(key))
            node.set(key, base * factor)
            return

func _set_if_present(node: Object, key: String, value: Variant) -> void:
    for prop in node.get_property_list():
        if prop is Dictionary and str(prop.get("name")) == key:
            node.set(key, value)
            return

func add_score() -> void:
    score += 1

func on_brick_down() -> void:
    score += 1
    if bricks_to_win > 0 and score >= bricks_to_win and not won:
        won = true
        print("GameCraft: goal reached")

func _on_goal(body: Node3D) -> void:
    if body.has_method("is_player") and not won:
        won = true
        print("GameCraft: goal reached")

func _on_checkpoint(body: Node3D) -> void:
    if won:
        return
    if body.has_method("is_player"):
        checkpoints += 1
        print("GameCraft: checkpoint ", checkpoints)
        if checkpoints_to_win > 0 and checkpoints >= checkpoints_to_win:
            _on_goal(body)

func _on_ring(body: Node3D) -> void:
    if not body.has_method("is_player"):
        return
    rings_passed += 1
    print("GameCraft: ring ", rings_passed)
    if rings_to_win > 0 and rings_passed >= rings_to_win and not won:
        won = true
        print("GameCraft: goal reached")

func _on_kill(body: Node3D) -> void:
    if body.has_method("respawn"):
        body.respawn()

func _on_hint(body: Node3D) -> void:
    if body.has_method("do_jump"):
        body.do_jump()

func _on_talk(body: Node3D) -> void:
    if not body.has_method("is_player"):
        return
    if talk_index < dialogue.size():
        print("GameCraft NPC: ", dialogue[talk_index])
        talk_index += 1
        if talk_index >= dialogue.size():
            has_key = true
            print("GameCraft: received key")

func _on_door(body: Node3D) -> void:
    if body.has_method("is_player") and not won:
        if not needs_key or has_key:
            won = true
            print("GameCraft: door opened, win")
        else:
            print("GameCraft: the door needs a key")

func _on_point_left(_body: Node3D) -> void:
    on_point("left")

func _on_point_right(_body: Node3D) -> void:
    on_point("right")

func on_point(side: String) -> void:
    if side == "left":
        points_left += 1
    else:
        points_right += 1
    print("GameCraft: point ", side, " ", points_left, "-", points_right)
    if points_to_win > 0 and not won:
        if points_left >= points_to_win or points_right >= points_to_win:
            won = true
            print("GameCraft: goal reached")
    var ball := get_node_or_null("Ball")
    if ball != null and ball.has_method("serve"):
        if side == "left":
            ball.serve(-1.0)
        else:
            ball.serve(1.0)

func on_grid_win() -> void:
    if not won:
        won = true
        print("GameCraft: puzzle solved")

func on_enemy_down() -> void:
    enemies_down += 1
    if total_to_win > 0 and enemies_down >= total_to_win and not won:
        won = true
        print("GameCraft: all hostiles down, win")

func fire_bullet() -> void:
    if bullets.is_empty():
        return
    var player := get_node_or_null("%Player")
    var muzzle := Vector3.ZERO
    if player is Node3D:
        muzzle = (player as Node3D).global_position
    var target: Variant = nearest_enemy(muzzle)
    if target == null:
        return
    var bullet: Node3D = bullets[bullet_index % bullets.size()]
    bullet_index += 1
    var dir: Vector3 = (target as Vector3) - muzzle
    if dir.length() < 0.01:
        return
    dir = dir.normalized()
    if bullet.has_method("launch"):
        bullet.launch(muzzle + dir, dir * bullet_speed)

func nearest_enemy(from: Vector3) -> Variant:
    var best: Variant = null
    var best_d := 1e20
    for child in get_children():
        if child is Node3D and (child as Node3D).visible and str(child.name).begins_with("Enemy"):
            var d := from.distance_squared_to((child as Node3D).global_position)
            if d < best_d:
                best_d = d
                best = (child as Node3D).global_position
    return best
"#;

/// 2.5D platforming player: platform / runner / flap / drive modes.
pub const PLAYER: &str = r#"extends CharacterBody3D
## GameCraft shared player controller.
@export var mode: int = 0 # 0 platform, 1 runner, 2 flap, 3 drive
@export var speed: float = 4.0
@export var jump_velocity: float = 7.0
@export var gravity: float = 20.0
@export var steer_speed: float = 3.0
@export var climb_speed: float = 6.0
@export var turn_rate: float = 3.0
var hp: int = 3
var spawn_at: Vector3 = Vector3.ZERO

func _ready() -> void:
    spawn_at = global_position

func is_player() -> bool:
    return true

func do_jump() -> void:
    if is_on_floor() or mode == 2:
        velocity.y = jump_velocity

func take_hit(damage: int) -> void:
    hp -= damage
    if hp <= 0:
        respawn()

func respawn() -> void:
    global_position = spawn_at
    velocity = Vector3.ZERO
    hp = 3

func _physics_process(delta: float) -> void:
    if mode == 6:
        # Car: forward is local +X, steering rotates the body.
        var steer := Input.get_axis("ui_left", "ui_right")
        rotate_y(-steer * turn_rate * delta)
        velocity = global_transform.basis.x * speed
        velocity.y = 0.0
        move_and_slide()
        return
    if mode == 5:
        # Flight: constant forward speed, vertical rate follows the pitch input.
        velocity.x = speed
        var climb := Input.get_axis("ui_down", "ui_up")
        velocity.y = lerpf(velocity.y, climb * climb_speed, 2.5 * delta)
        move_and_slide()
        return
    if mode == 3:
        var steer := Input.get_axis("ui_left", "ui_right")
        if DisplayServer.get_name() == "headless":
            steer = 0.0
        velocity.x = speed
        velocity.z = steer * steer_speed
        if not is_on_floor():
            velocity.y -= gravity * delta
        else:
            velocity.y = -0.5
    elif mode == 2:
        velocity.x = speed
        velocity.z = 0.0
        if not is_on_floor():
            velocity.y -= gravity * delta
        else:
            velocity.y = -0.5
        if Input.is_action_just_pressed("ui_accept"):
            velocity.y = jump_velocity
    elif mode == 4:
        var sx := Input.get_axis("ui_left", "ui_right")
        var sz := Input.get_axis("ui_up", "ui_down")
        if DisplayServer.get_name() == "headless":
            sx = 0.0
            sz = 0.0
        velocity.x = sx * speed
        velocity.z = sz * speed
        if not is_on_floor():
            velocity.y -= gravity * delta
        else:
            velocity.y = -0.5
    else:
        var dir := 0.0
        if DisplayServer.get_name() == "headless" and mode == 1:
            dir = 1.0
        else:
            dir = Input.get_axis("ui_left", "ui_right")
        velocity.x = dir * speed
        velocity.z = 0.0
        if not is_on_floor():
            velocity.y -= gravity * delta
        elif Input.is_action_pressed("ui_accept"):
            # Held rather than edge-triggered: a jump requested on the frame the
            # body is still settling would otherwise be dropped forever. The body
            # leaves the floor immediately after jumping, so a hold cannot re-fire.
            velocity.y = jump_velocity
    move_and_slide()
    if global_position.y < -20.0:
        respawn()
"#;

/// Self-collecting coin: hides itself, credits the root runtime.
pub const COIN: &str = r#"extends Area3D
## GameCraft coin: touch to collect.
func _ready() -> void:
    body_entered.connect(_take)

func _take(body: Node3D) -> void:
    if body.has_method("is_player") and visible:
        hide()
        set_deferred("monitoring", false)
        var root := get_tree().current_scene
        if root != null and root.has_method("add_score"):
            root.add_score()
"#;

/// Constant-velocity ball with paddle kick (pong/breakout, XZ plane).
pub const BALL: &str = r#"extends CharacterBody3D
## GameCraft ball: bounces, kicks off paddles, serves from center.
@export var speed: float = 8.0
@export var mode: int = 0 # 0 pong (keep x side), 1 breakout (force -z)
var cool: int = 0
var dir: Vector3 = Vector3(1, 0, 0.3).normalized()
var sweep: float = 0.45

func _ready() -> void:
    if mode == 1:
        dir = Vector3(0.3, 0.0, -1.0).normalized()
    velocity = dir * speed

func serve(side: float) -> void:
    global_position = Vector3.ZERO
    var z := 0.3
    if mode == 1:
        z = -0.8
    dir = Vector3(side, 0.0, z).normalized()
    velocity = dir * speed

func _physics_process(delta: float) -> void:
    if cool > 0:
        cool -= 1
    if global_position.y < -7.0 or absf(global_position.x) > 30.0 or absf(global_position.z) > 30.0:
        global_position = Vector3(0, 0.5, 3.0)
        velocity = Vector3(0.3, 0.0, -1.0).normalized() * speed
    var hit := move_and_collide(velocity * delta)
    if hit:
        var normal := hit.get_normal()
        velocity = velocity.bounce(normal)
        var collider := hit.get_collider()
        if collider is Node3D and str((collider as Node3D).name).begins_with("Brick"):
            var brick := collider as Node3D
            brick.visible = false
            brick.process_mode = Node.PROCESS_MODE_DISABLED
            var brick_shape := brick.get_node_or_null("Shape")
            if brick_shape is CollisionShape3D:
                (brick_shape as CollisionShape3D).disabled = true
            var host := get_tree().current_scene
            if host != null and host.has_method("on_brick_down"):
                host.on_brick_down()
            sweep = -sweep
            velocity = Vector3(velocity.x + sweep, 0.0, velocity.z).normalized() * speed
        if cool == 0 and collider is Node3D and str((collider as Node3D).name).begins_with("Paddle"):
            speed += 0.4
            cool = 6
            var off: float = 0.0
            if mode == 0:
                var side := 1.0
                if velocity.x > 0.0:
                    side = -1.0
                off = clampf((global_position.z - (collider as Node3D).global_position.z) * 0.6, -0.7, 0.7)
                velocity = Vector3(side, 0.0, off).normalized() * speed
            else:
                off = clampf((global_position.x - (collider as Node3D).global_position.x) * 0.6, -0.7, 0.7)
                velocity = Vector3(off, 0.0, -1.0).normalized() * speed
"#;

/// Replays a verified trace inside the engine.
///
/// Two modes. `smart_jump` looks at the level (a downward probe ahead of the
/// player) and jumps at gaps, which survives the small integrator differences
/// between the Rust stepper and Godot. `jump_frames` replays exact frames, which
/// is what the mirrored sims used and is only safe when the engine matches.
pub const AUTOPLAY: &str = r#"extends Node3D
## GameCraft autoplay: plays the level through synthesized input.
@export var enabled: bool = false
@export var hold_action: String = "ui_right"
@export var jump_action: String = "ui_accept"
@export var smart_jump: bool = true
@export var probe_ahead: float = 1.0
@export var jump_frames: Array[int] = []
@export var flight: bool = false
@export var drive: bool = false
@export var flap: bool = false
@export var hover: float = 1.9
@export var ring_prefix: String = "Ring"

var tick: int = 0
var _player: Node3D = null
var _gates: Array = []
var _gate_index: int = 0

func _ready() -> void:
	# Off by default so Start Game hands the player the controls; the verifier
	# and the viewer's demo button set GAMECRAFT_AUTOPLAY=1.
	if OS.get_environment("GAMECRAFT_AUTOPLAY") == "1":
		enabled = true
	var root := get_parent()
	if root != null:
		_player = root.get_node_or_null("%Player")
		if _player == null:
			for child in root.get_children():
				if child is Node3D and str((child as Node3D).name) == "Player":
					_player = child
					break
		if flight or drive:
			for child in root.get_children():
				if child is Node3D and str(child.name).begins_with(ring_prefix):
					_gates.append(child)
			_gates.sort_custom(
				func(a, b): return (a as Node3D).global_position.x < (b as Node3D).global_position.x
			)

func _physics_process(_delta: float) -> void:
	if not enabled:
		return
	var root := get_parent()
	if root != null and "won" in root and root.won:
		_release_all()
		return
	if flight:
		_fly()
		return
	if drive:
		_drive()
		return
	if hold_action != "":
		Input.action_press(hold_action)
	var want_jump := false
	if smart_jump and _player != null and _player.is_on_floor():
		want_jump = gap_ahead()
	if not want_jump:
		want_jump = jump_frames.has(tick) or jump_frames.has(tick - 1)
	if want_jump:
		Input.action_press(jump_action)
	else:
		Input.action_release(jump_action)
	tick += 1

func _fly() -> void:
	if _player == null:
		return
	var target_y: float = _player.global_position.y
	if _gate_index < _gates.size():
		target_y = (_gates[_gate_index] as Node3D).global_position.y
	var error: float = target_y - _player.global_position.y
	if error > 0.15:
		Input.action_press("ui_up")
		Input.action_release("ui_down")
	elif error < -0.15:
		Input.action_press("ui_down")
		Input.action_release("ui_up")
	else:
		Input.action_release("ui_up")
		Input.action_release("ui_down")
	if _gate_index < _gates.size() and _player.global_position.x > (_gates[_gate_index] as Node3D).global_position.x + 1.0:
		_gate_index += 1

func _hover() -> void:
	if _player == null:
		return
	if _player.global_position.y < hover:
		# is_action_just_pressed only fires on a fresh press; holding the action
		# down permanently would flap exactly once and then fall forever.
		Input.action_release(jump_action)
		Input.action_press(jump_action)
	else:
		Input.action_release(jump_action)

func _drive() -> void:
	if _player == null or _gate_index >= _gates.size():
		return
	var target := (_gates[_gate_index] as Node3D).global_position
	var desired := atan2(-(target.z - _player.global_position.z), target.x - _player.global_position.x)
	var error := wrapf(desired - _player.rotation.y, -PI, PI)
	if error > 0.05:
		Input.action_press("ui_left")
		Input.action_release("ui_right")
	elif error < -0.05:
		Input.action_press("ui_right")
		Input.action_release("ui_left")
	else:
		Input.action_release("ui_left")
		Input.action_release("ui_right")
	if _player.global_position.distance_to(target) < 3.5:
		_gate_index += 1

func gap_ahead() -> bool:
	if _player == null:
		return false
	var space := get_world_3d().direct_space_state
	# Cast from just above the feet, far enough down to see the floor below a
	# raised platform. A short probe reports "gap" while standing high up and
	# jumps off the platform into the pit it was trying to avoid.
	var origin: Vector3 = _player.global_position + Vector3(probe_ahead, 0.1, 0.0)
	var query := PhysicsRayQueryParameters3D.create(origin, origin + Vector3(0.0, -3.5, 0.0))
	return space.intersect_ray(query).is_empty()

func _release_all() -> void:
	if hold_action != "":
		Input.action_release(hold_action)
	Input.action_release(jump_action)
	Input.action_release("ui_up")
	Input.action_release("ui_down")

func _exit_tree() -> void:
	_release_all()
"#;

/// Side-scroller camera: tracks the player on x, fixed height and distance.
///
/// A static pitched camera turned a 12:1 level into a strip at the bottom of the
/// screen; this keeps the player centred and the ground on screen.
pub const CAMERA_FOLLOW: &str = r#"extends Camera3D
## GameCraft follow camera (side view).
@export var target_path: NodePath = NodePath("../Player")
@export var height: float = 1.6
@export var smoothing: float = 8.0

var fixed_z: float = 0.0

func _ready() -> void:
	fixed_z = global_position.z
	rotation = Vector3.ZERO

func _process(delta: float) -> void:
	var target := get_node_or_null(target_path)
	if not (target is Node3D):
		return
	var spot: Vector3 = (target as Node3D).global_position
	var want := Vector3(spot.x, spot.y + height, fixed_z)
	global_position = global_position.lerp(want, clampf(smoothing * delta, 0.0, 1.0))
"#;

/// Axis tracker: AI paddle follow in headless, input control for players.
pub const TRACKER: &str = r#"extends StaticBody3D
## GameCraft tracker: follows a target on one axis (AI) or keys (player).
@export var axis: String = "x"
@export var target_path: NodePath = NodePath("../Ball")
@export var max_speed: float = 6.0
@export var home: float = 0.0

func _physics_process(delta: float) -> void:
    var pos := global_position
    var cur: float = pos.x if axis == "x" else pos.z
    var want := home
    if DisplayServer.get_name() == "headless":
        var target := get_node_or_null(target_path)
        if target is Node3D:
            var p: Vector3 = (target as Node3D).global_position
            want = p.x if axis == "x" else p.z
    else:
        var keys := Input.get_axis("ui_left", "ui_right")
        if axis != "x":
            keys = Input.get_axis("ui_up", "ui_down")
        want = cur + keys * max_speed * delta
    var step: float = clampf(want - cur, -max_speed * delta, max_speed * delta)
    if axis == "x":
        pos.x += step
    else:
        pos.z += step
    global_position = pos
"#;

/// Drifting enemy: seeks the player or marches a straight lane.
pub const ENEMY: &str = r#"extends CharacterBody3D
## GameCraft enemy: seek or lane march, takes hits, dies flat.
@export var mode: int = 0 # 0 seek player, 1 straight +x lane
@export var speed: float = 1.5
@export var hp: int = 2
@export var target_path: NodePath = NodePath("../Player")
var dead: bool = false

func take_hit(damage: int) -> void:
    if dead:
        return
    hp -= damage
    if hp <= 0:
        dead = true
        hide()
        get_node("Shape").set_deferred("disabled", true)
        var root := get_tree().current_scene
        if root != null and root.has_method("on_enemy_down"):
            root.on_enemy_down()

func _physics_process(delta: float) -> void:
    if dead:
        return
    var dir := Vector3.ZERO
    if mode == 0:
        var target := get_node_or_null(target_path)
        if target is Node3D:
            dir = (target as Node3D).global_position - global_position
            dir.y = 0.0
            if dir.length() > 0.05:
                dir = dir.normalized()
    else:
        dir = Vector3(1, 0, 0)
    velocity = dir * speed
    velocity.y = -1.0
    move_and_slide()
"#;

/// Tower: nearest-foe cooldown fire by name prefix.
pub const TOWER: &str = r#"extends Node3D
## GameCraft tower: fires at the nearest visible Enemy* in range.
@export var fire_range: float = 6.0
@export var cooldown: float = 0.8
@export var damage: int = 1
var clock: float = 0.0

func _physics_process(delta: float) -> void:
    clock += delta
    if clock < cooldown:
        return
    clock = 0.0
    var foe: Variant = nearest_foe()
    if foe != null:
        foe.take_hit(damage)

func nearest_foe() -> Variant:
    var root := get_parent()
    var best: Variant = null
    var best_d := fire_range * fire_range
    for child in root.get_children():
        if child is Node3D and (child as Node3D).visible and str(child.name).begins_with("Enemy"):
            if not child.has_method("take_hit"):
                continue
            var d := global_position.distance_squared_to((child as Node3D).global_position)
            if d < best_d:
                best_d = d
                best = child
    return best
"#;

/// Pooled bullet: launched by the runtime, parks on hit or exit.
pub const BULLET: &str = r#"extends Area3D
## GameCraft pooled bullet.
var vel: Vector3 = Vector3.ZERO
var damage: int = 1
var live: bool = false

func _ready() -> void:
    body_entered.connect(_strike)

func launch(from: Vector3, v: Vector3) -> void:
    global_position = from
    vel = v
    live = true
    show()

func _physics_process(delta: float) -> void:
    if not live:
        return
    global_position += vel * delta
    if absf(global_position.x) > 60.0 or absf(global_position.z) > 60.0 or global_position.y < -5.0:
        park()

func _strike(body: Node3D) -> void:
    if not live:
        return
    if body.has_method("take_hit"):
        body.take_hit(damage)
        park()

func park() -> void:
    live = false
    hide()
"#;

/// Grid walker: maze / sokoban / talk / chess-knight movement and rules.
pub const WALKER: &str = r#"extends Node3D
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
"#;

/// Sokoban level pack: builds each level from its text map at runtime.
pub const SOKO_PACK: &str = r##"extends Node3D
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
"##;
