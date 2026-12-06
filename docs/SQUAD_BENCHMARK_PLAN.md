# Squad Tactics Agent Benchmark - Full Buildout Plan

**Date:** 2026-11-28
**Status:** Planned (Phase 1 standalone prototype in `D:\Dev\repos\squad-bench-proto`)
**Target Repo:** `D:\Dev\repos\gamecraft`
**Fleet Mirror:** `D:\Dev\repos\mcp-central-docs\projects\gamecraft\SQUAD_BENCHMARK_PLAN.md`

---

## 1. Objective

Build a deterministic, human-constrained 3v3 tactical squad simulation and autonomous bot-engineering benchmark inspired by long-horizon agent evals (e.g., unattended multi-hour coding + simulation loops).

Instead of an LLM playing frame-by-frame, the evaluated agent acts as an autonomous engineer:
- Designs and iterates on a programmatic bot controller for a 3-person squad.
- Operates under a strict wall-clock and/or token budget, deciding how to split time between reasoning, coding, and running CPU-bound simulation batches.
- Must win through tactics, smooth motor control, and decentralized radio coordination rather than aimbot twitch reflexes.

---

## 2. Core Simulation Constraints (Non-Negotiable)

1. **Egocentric Perception ("Through the Eyes")**
   - No global map state or omniscient enemy coordinates.
   - Each soldier receives a 110-degree forward FOV raycast scan (walls + visible entities with range/bearing noise) plus coarse directional audio cues for nearby gunfire.
   - **Human reaction latency:** 200 ms (4 ticks at 20 Hz) perception-to-action delay.
2. **Human-Constrained Actuation & Jitter Penalty**
   - Bounded turn rate (180 deg/s), angular acceleration cap, and movement inertia.
   - **Jitter penalty:** High-frequency reversals in aim or strafe commands accumulate a jitter score that widens weapon spread ("aim bloom") and reduces hit probability.
   - Weapon mechanics: 12-round magazine, 0.25 s fire cadence, 1.5 s reload, recoil kick, and friendly fire enabled.
3. **Strict Decentralization & Limited Radio**
   - Each of the 3 squad members runs in an isolated controller instance with zero shared memory.
   - Inter-agent coordination is only permitted over a simulated radio: max 1 packet per 1.0 s per soldier, max 64 bytes per packet, 150 ms delivery latency, broadcast to living teammates.
4. **Deterministic & CPU-Fast**
   - Fixed 20 Hz timestep (60 s max match = 1,200 ticks), deterministic PRNG seeded per match.
   - Headless batch execution must run at least 100 matches/sec in Rust (Phase 2) so agents can gather statistically meaningful win rates without waiting on heavy 3D rendering.

---

## 3. Phased Buildout Plan

### Phase 1 - Standalone Prototype (`D:\Dev\repos\squad-bench-proto`)
- **Goal:** Validate physics, jitter penalties, radio constraints, map layouts, and baseline opponent AI with zero risk to `gamecraft` during the Craft Fleet freeze.
- **Stack:** Pure Python standard library (`uv run python`), zero external dependencies.
- **Deliverables:**
  - `sim.py`: 2D arena, AABB cover, FOV raycasting, reaction delay buffer, jitter/bloom physics, radio queue, deterministic seeding.
  - `bots.py`: `BaselineRedBot` (opponent), `NaiveBlueBot` (floor), `TacticalBlueBot` (reference proof that radio + smooth aim + flanking wins).
  - `run_eval.py`: Headless batch evaluator emitting compact JSON telemetry (~300 tokens) + optional `trace.json` replay dump.
- **Exit Criteria:** `TacticalBlueBot` demonstrably outperforms `NaiveBlueBot` against `BaselineRedBot` across 50+ seeds, with lower jitter penalty and active radio usage.

### Phase 2 - Pure-Rust Core in `crates/gamecraft-sim`
- **Goal:** Port the validated Phase 1 physics and protocol into `gamecraft-sim` (L1 crate, zero `unsafe`, `wasm32` compatible, `clippy::pedantic` clean).
- **Modules:**
  - `crates/gamecraft-sim/src/squad/world.rs`: Arena geometry, cover AABBs, deterministic PRNG.
  - `crates/gamecraft-sim/src/squad/physics.rs`: Inertia, turn-rate clamp, jitter accumulator, recoil, raycast shots.
  - `crates/gamecraft-sim/src/squad/perception.rs`: FOV raycasts, occlusion, 4-tick lag ring buffer, gunfire audio cues.
  - `crates/gamecraft-sim/src/squad/radio.rs`: Rate-limited, 64-byte, 3-tick latency radio bus.
  - `crates/gamecraft-sim/src/squad/trace.rs`: Frame-by-frame `trace.json` exporter compatible with `gamecraft-replay`.
- **Exit Criteria:** Bit-for-bit deterministic replay across runs; >= 200 matches/sec on Goliath (Ryzen 9 5900X); 100% pass on `just check` and `just check-wasm`.

### Phase 3 - Isolated Bot Runner & Subprocess / WASM Sandbox
- **Goal:** Guarantee that candidate bots cannot cheat via shared memory or process state.
- **Execution Modes:**
  - **Subprocess JSONL (default for rapid LLM iteration):** 3 separate OS processes (Python/JS/Rust binary) communicating over stdin/stdout with per-tick timeout enforcement (e.g., 10 ms/tick) and Windows Job Object cleanup (`proc_guard`).
  - **WASM sandbox (optional high-speed mode):** 3 isolated `wasmtime` instances per match for near-native speed with zero IPC overhead.
- **CLI Entry Point (`apps/gamecraft-cli`):**
  - `gamecraft-cli squad-eval --bot <cmd> --matches 50 --seed 42 --summary-json --trace out/trace.json`

### Phase 4 - Desktop Replay Viewer in `apps/gamecraft-desktop`
- **Goal:** Visual inspection of matches using the existing `egui`/`wgpu` viewport and trace scrubber.
- **Overlays:**
  - Top-down / 2.5D arena with cover blocks, soldier positions, FOV cones, aim vectors, and tracer lines.
  - Live radio ticker showing timestamped 64-byte radio packets sent between squadmates.
  - Per-soldier telemetry panel (HP, ammo, jitter bloom, damage dealt, reaction lag).

### Phase 5 - Bounded Agent Eval Harness & Token-Budget Guardrails
- **Goal:** Run unattended agent benchmarks (local Ollama/LM Studio on RTX 4090 or cloud models) without burning weekly token quotas.
- **Controls:**
  - Configurable horizon: **Quick (20 min / 12 turns)**, **Standard (60 min / 30 turns)**, **Full (5 hr / 120 turns)**.
  - Hard token ceiling and wall-clock circuit breaker in the harness.
  - Compact telemetry contract: sim returns <= 500 tokens of structured metrics per batch (win rate, damage, friendly fire, jitter, radio stats, failure taxonomy) so context stays lean.
  - Local-first testing: validate harness and prompts against local Goliath models (`gemma4`, `qwen`) at zero cloud cost before running cloud frontier comparisons.

---

## 4. Risk & Mitigation

| Risk | Mitigation |
|---|---|
| Weekly cloud token exhaustion on 5-hr runs | Default to 20-30 min bounded runs; test harness locally on RTX 4090 first; enforce hard token caps |
| Bots cheating via shared memory/files | Phase 3 runs 3 isolated processes/WASM sandboxes with read-only workspace and no shared state |
| Sim output bloating agent context | Emit compact JSON summary only; store full `trace.json` on disk for human/desktop inspection |
| Craft Fleet feature freeze | Keep Phase 1 completely standalone in `D:\Dev\repos\squad-bench-proto` until Phase 4 freeze lifts or explicit sign-off |
