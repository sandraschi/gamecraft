extends Node
## Sound for the sidescroller: every effect and the tune are computed here when the
## level starts, so the project carries no audio files. The tune comes from the
## level's seed and theme. Silent in headless runs and with GAMECRAFT_MUTE=1; M
## switches the sound off and on.

const RATE := 22050
const TUNE_RATE := 11025

## Per theme: semitones of the scale, root note in Hz, seconds per half beat, and how
## fast a note dies away (snow rings like bells, the castle is dry).
const TUNES := {
	"grass": {"scale": [0, 2, 4, 7, 9], "root": 261.63, "step": 0.21, "decay": 6.0},
	"sand": {"scale": [0, 1, 4, 5, 7, 8], "root": 220.0, "step": 0.2, "decay": 7.0},
	"forest": {"scale": [0, 3, 5, 7, 10], "root": 196.0, "step": 0.27, "decay": 4.0},
	"snow": {"scale": [0, 2, 4, 7, 9], "root": 392.0, "step": 0.25, "decay": 3.2},
	"castle": {"scale": [0, 2, 3, 5, 7, 8, 11], "root": 174.61, "step": 0.23, "decay": 8.0},
}

const LOUDNESS := {
	"jump": -14.0, "coin": -12.0, "stomp": -8.0, "hurt": -8.0, "spring": -10.0,
	"box": -9.0, "flag": -9.0, "finish": -6.0, "lose": -8.0,
}

var players := {}
var tune: AudioStreamPlayer
var coin_streak := 0
var coin_at := -10.0

static func silent() -> bool:
	return DisplayServer.get_name() == "headless" or OS.get_environment("GAMECRAFT_MUTE") == "1"

func start(theme: String, level_seed: int) -> void:
	for clip in LOUDNESS:
		var p := AudioStreamPlayer.new()
		p.stream = wav(effect(clip), RATE, false)
		p.volume_db = LOUDNESS[clip]
		p.max_polyphony = 4
		add_child(p)
		players[clip] = p
	tune = AudioStreamPlayer.new()
	tune.stream = wav(melody(theme, level_seed), TUNE_RATE, true)
	tune.volume_db = -20.0
	add_child(tune)
	tune.play()

func play(clip: String) -> void:
	if not players.has(clip):
		return
	var p: AudioStreamPlayer = players[clip]
	if clip == "coin":
		# coins taken in a row climb the scale
		var now := Time.get_ticks_msec() / 1000.0
		coin_streak = mini(coin_streak + 1, 12) if now - coin_at < 0.7 else 0
		coin_at = now
		p.pitch_scale = pow(2.0, coin_streak / 12.0)
	p.play()

## The level is over: the tune makes room for the fanfare.
func finish() -> void:
	if tune != null:
		tune.stop()
	play("finish")

func _process(_delta: float) -> void:
	if Input.is_action_just_pressed("mute"):
		var bus := AudioServer.get_bus_index("Master")
		AudioServer.set_bus_mute(bus, not AudioServer.is_bus_mute(bus))

# ---------------------------------------------------------------- synthesis

## Pack samples as 16-bit audio, the loudest one at 0.8.
static func wav(samples: PackedFloat32Array, rate: int, looped: bool) -> AudioStreamWAV:
	var peak := 0.0001
	for v in samples:
		peak = maxf(peak, absf(v))
	var bytes := PackedByteArray()
	bytes.resize(samples.size() * 2)
	for i in samples.size():
		bytes.encode_s16(i * 2, int(samples[i] / peak * 0.8 * 32767.0))
	var s := AudioStreamWAV.new()
	s.format = AudioStreamWAV.FORMAT_16_BITS
	s.mix_rate = rate
	s.data = bytes
	if looped:
		s.loop_mode = AudioStreamWAV.LOOP_FORWARD
		s.loop_end = samples.size()
	return s

static func blank(seconds: float, rate := RATE) -> PackedFloat32Array:
	var a := PackedFloat32Array()
	a.resize(int(seconds * rate))
	return a

## A tone sliding from `f0` to `f1` with a little of the octave in it.
static func slide(a: PackedFloat32Array, at: float, seconds: float, f0: float, f1: float, decay: float, loud := 1.0) -> void:
	var first := int(at * RATE)
	var n := mini(int(seconds * RATE), a.size() - first)
	var phase := 0.0
	for i in n:
		var k := float(i) / n
		phase += TAU * lerpf(f0, f1, k) / RATE
		var env := minf(1.0, i / 60.0) * exp(-decay * k) * (1.0 - k)
		a[first + i] += loud * env * (sin(phase) + 0.3 * sin(2.0 * phase))

static func puff(a: PackedFloat32Array, seconds: float, loud: float) -> void:
	var rng := RandomNumberGenerator.new()
	rng.seed = 7
	var low := 0.0
	var n := mini(int(seconds * RATE), a.size())
	for i in n:
		low += 0.2 * (rng.randf_range(-1.0, 1.0) - low)
		a[i] += loud * low * (1.0 - float(i) / n)

static func effect(clip: String) -> PackedFloat32Array:
	var a: PackedFloat32Array
	match clip:
		"jump":
			a = blank(0.16)
			slide(a, 0.0, 0.16, 300.0, 620.0, 1.0)
		"coin":
			a = blank(0.32)
			slide(a, 0.0, 0.08, 987.8, 987.8, 0.5)
			slide(a, 0.07, 0.25, 1318.5, 1318.5, 3.0)
		"stomp":
			a = blank(0.2)
			slide(a, 0.0, 0.2, 260.0, 70.0, 2.0)
			puff(a, 0.09, 1.2)
		"hurt":
			a = blank(0.35)
			slide(a, 0.0, 0.16, 440.0, 330.0, 1.0)
			slide(a, 0.13, 0.22, 330.0, 180.0, 1.5)
		"spring":
			a = blank(0.4)
			for i in 5:
				slide(a, i * 0.055, 0.12, 240.0 + i * 90.0, 420.0 + i * 120.0, 1.5, 1.0 - i * 0.12)
		"box":
			a = blank(0.3)
			slide(a, 0.0, 0.08, 190.0, 130.0, 1.0, 1.2)
			slide(a, 0.06, 0.24, 1174.7, 1174.7, 3.0, 0.8)
		"flag":
			a = blank(0.7)
			var up := [523.25, 659.25, 783.99]
			for i in 3:
				slide(a, i * 0.1, 0.45, up[i], up[i], 3.0)
		"finish":
			a = blank(1.9)
			var fan := [523.25, 523.25, 523.25, 659.25, 783.99, 1046.5]
			var when := [0.0, 0.14, 0.28, 0.42, 0.58, 0.78]
			for i in 6:
				slide(a, when[i], 1.1 if i == 5 else 0.3, fan[i], fan[i], 2.0)
			slide(a, 0.78, 1.1, 659.25, 659.25, 2.0, 0.6)
		_:
			a = blank(0.9)
			var down := [392.0, 329.63, 261.63]
			for i in 3:
				slide(a, i * 0.2, 0.45, down[i], down[i] * 0.97, 2.0)
	return a

## Sixteen bars of eight half beats, form A A B A: a melody that walks the theme's
## scale over a bass on the root, fourth and fifth. Notes ringing past the end wrap to
## the start, so the loop has no seam.
static func melody(theme: String, level_seed: int) -> PackedFloat32Array:
	var t: Dictionary = TUNES.get(theme, TUNES["grass"])
	var scale: Array = t["scale"]
	var step := float(t["step"])
	var rng := RandomNumberGenerator.new()
	rng.seed = level_seed * 7919 + theme.length()
	var parts := [phrase(rng, scale.size()), phrase(rng, scale.size())]
	var a := blank(step * 128.0, TUNE_RATE)
	var roots := [0, 0, 5, 7]
	for quarter in 4:
		var part: Array = parts[1 if quarter == 2 else 0]
		for i in 32:
			var at := (quarter * 32 + i) * step
			var degree: int = part[i]
			if degree >= 0:
				var semi: int = int(scale[degree % scale.size()]) + 12 * int(degree / float(scale.size()))
				note(a, at, float(t["root"]) * pow(2.0, semi / 12.0), float(t["decay"]), 1.0)
			if i % 4 == 0:
				var root: int = roots[int(i / 8.0)]
				var low := float(t["root"]) * pow(2.0, (root - (24 if float(t["root"]) > 300.0 else 12)) / 12.0)
				note(a, at, low, 3.5, 0.9)
	return a

## Four bars as scale degrees, -1 for a rest; it ends on the root.
static func phrase(rng: RandomNumberGenerator, size: int) -> Array:
	var out := []
	var d := size
	for i in 32:
		if i >= 28:
			out.append(size if i == 28 else -1)
		elif i % 2 == 1 and rng.randf() < 0.55:
			out.append(-1)
		else:
			d = clampi(d + rng.randi_range(-2, 2), 0, size * 2 - 1)
			out.append(d)
	return out

static func note(a: PackedFloat32Array, at: float, freq: float, decay: float, loud: float) -> void:
	var first := int(at * TUNE_RATE)
	var n := int(minf(1.2, 5.0 / decay) * TUNE_RATE)
	var w := TAU * freq / TUNE_RATE
	var size := a.size()
	for i in n:
		var env := minf(1.0, i / 50.0) * exp(-decay * i / TUNE_RATE)
		a[(first + i) % size] += loud * env * (sin(w * i) + 0.25 * sin(2.0 * w * i))
