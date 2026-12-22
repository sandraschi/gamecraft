extends CharacterBody2D
## The runner: walk and run with momentum, coyote time, jump buffering, a jump
## that is lower when the button is let go early, hearts and a short blink of
## safety after a hit. Input comes from Input actions (keyboard and pad) or, when
## the bot drives, from `bot_*` fields.

signal hurt_taken
signal fell
signal jumped

const RUN := 380.0
const ACCEL := 2600.0
const AIR_ACCEL := 1700.0
const FRICTION := 3000.0
const GRAVITY := 2400.0
const JUMP := 1050.0
const SPRING := 1600.0
const MAX_FALL := 1400.0
const COYOTE := 0.10
const BUFFER := 0.12

var hearts := 3
var invulnerable := 0.0
var coyote := 0.0
var buffer := 0.0
var facing := 1.0
var bot := false
var bot_dir := 0.0
var bot_jump := false
var bot_jump_pressed := false
var autorun := false
var frozen := false
var sprite: AnimatedSprite2D

func _ready() -> void:
	sprite = $Sprite
	# walk the 45 degree hills: count them as floor, keep speed on them, stick to them going down
	floor_max_angle = deg_to_rad(50.0)
	floor_constant_speed = true
	floor_snap_length = 24.0

func input_dir() -> float:
	if bot:
		return bot_dir
	var d := Input.get_axis("move_left", "move_right")
	if autorun:
		d = maxf(d, 0.0) * 0.4 + 0.6
	return d

func jump_held() -> bool:
	return bot_jump if bot else Input.is_action_pressed("jump")

func jump_pressed() -> bool:
	if bot:
		var p := bot_jump_pressed
		bot_jump_pressed = false
		return p
	return Input.is_action_just_pressed("jump")

func spring() -> void:
	velocity.y = -SPRING
	coyote = 0.0

func bounce() -> void:
	velocity.y = -JUMP * 0.7

func hit(from_x: float) -> void:
	if invulnerable > 0.0 or frozen:
		return
	hearts -= 1
	invulnerable = 1.4
	velocity = Vector2(signf(global_position.x - from_x) * 360.0, -620.0)
	hurt_taken.emit()

func _physics_process(delta: float) -> void:
	if frozen:
		velocity = Vector2.ZERO
		return
	invulnerable = maxf(0.0, invulnerable - delta)
	var dir := input_dir()
	var target := dir * RUN
	var accel := ACCEL if is_on_floor() else AIR_ACCEL
	if absf(dir) < 0.05 and is_on_floor():
		accel = FRICTION
	velocity.x = move_toward(velocity.x, target, accel * delta)
	if is_on_floor():
		coyote = COYOTE
	else:
		coyote = maxf(0.0, coyote - delta)
	if jump_pressed():
		buffer = BUFFER
	else:
		buffer = maxf(0.0, buffer - delta)
	if buffer > 0.0 and coyote > 0.0:
		velocity.y = -JUMP
		buffer = 0.0
		coyote = 0.0
		jumped.emit()
	if velocity.y < 0.0 and not jump_held():
		velocity.y += GRAVITY * 1.6 * delta
	velocity.y = minf(velocity.y + GRAVITY * delta, MAX_FALL)
	move_and_slide()
	if absf(velocity.x) > 10.0:
		facing = signf(velocity.x)
	_animate()
	if global_position.y > 400.0:
		fell.emit()

func _animate() -> void:
	if sprite == null:
		return
	sprite.flip_h = facing < 0.0
	# on a 45 degree hill the capsule's round bottom rests off-centre: drop the feet onto the grass
	sprite.position.y = -29.0 if is_on_floor() and get_floor_normal().y > -0.95 else -38.0
	sprite.modulate.a = 0.45 if invulnerable > 0.0 and int(invulnerable * 12.0) % 2 == 0 else 1.0
	var anim := "stand"
	if not is_on_floor():
		anim = "jump"
	elif absf(velocity.x) > 30.0:
		anim = "walk"
	if invulnerable > 1.1:
		anim = "hurt"
	if sprite.animation != anim:
		sprite.play(anim)
	sprite.speed_scale = clampf(absf(velocity.x) / RUN, 0.5, 1.3) if anim == "walk" else 1.0
