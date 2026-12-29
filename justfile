set windows-shell := ["powershell.exe", "-NoProfile", "-Command"]

# GameCraft automation (Pure-Rust ArtCraft pattern).
# Every recipe prefixes cargo via USERPROFILE so NSSM / IDE shells work
# even when .cargo/bin is not on the inherited PATH.

default:
    @just --list

# Naked-PC bootstrap: provision cargo, Godot 4.4, Node, bun, wasm target (idempotent)
bootstrap:
    powershell -NoProfile -File scripts/bootstrap.ps1

# Bootstrap dry run: report what would be installed, change nothing
bootstrap-check:
    powershell -NoProfile -File scripts/bootstrap.ps1 -Check

# Strict ArtCraft lint gate across all workspace members
check:
    $env:Path = "$env:USERPROFILE\\.cargo\\bin;$env:Path"; cargo clippy --workspace --all-targets --all-features -- -D warnings

# Unit + integration tests
test:
    $env:Path = "$env:USERPROFILE\\.cargo\\bin;$env:Path"; cargo test --workspace

# Formatting gate
fmt-check:
    $env:Path = "$env:USERPROFILE\\.cargo\\bin;$env:Path"; cargo fmt --all --check

# wasm portability probe for gamecraft-core (no wgpu/egui/godot deps allowed)
check-wasm:
    $env:Path = "$env:USERPROFILE\\.cargo\\bin;$env:Path"; cargo check -p gamecraft-core --target wasm32-unknown-unknown

# Run the MCP server locally over stdio (logs on stderr, JSON-RPC on stdout)
run-mcp:
    $env:Path = "$env:USERPROFILE\\.cargo\\bin;$env:Path"; $env:RUST_LOG = "debug"; cargo run -p gamecraft-mcp

# CLI smoke: lint the bundled sample scene
run-cli:
    $env:Path = "$env:USERPROFILE\\.cargo\\bin;$env:Path"; cargo run -p gamecraft-cli -- lint --scene apps/gamecraft-cli/sample.tscn

# Full static gate: clippy + fmt check + wasm probe (spec: just check)
check-all:
    $env:Path = "$env:USERPROFILE\\.cargo\\bin;$env:Path"; cargo check --workspace --all-targets
    $env:Path = "$env:USERPROFILE\\.cargo\\bin;$env:Path"; cargo fmt --all -- --check
    $env:Path = "$env:USERPROFILE\\.cargo\\bin;$env:Path"; cargo clippy --workspace --all-targets --all-features -- -D warnings -D clippy::pedantic

# Spec compat: strict clippy with pedantic
clippy:
    $env:Path = "$env:USERPROFILE\\.cargo\\bin;$env:Path"; cargo clippy --workspace --all-targets --all-features -- -D warnings -D clippy::pedantic

# Spec compat: format codebase
fmt:
    $env:Path = "$env:USERPROFILE\\.cargo\\bin;$env:Path"; cargo fmt --all

# Launch desktop viewer (debug)
run-desktop:
    $env:Path = "$env:USERPROFILE\\.cargo\\bin;$env:Path"; cargo run --bin gamecraft-desktop

# Headless verification against sample Godot scenes (spec: smoke-godot)
smoke-godot:
    $env:Path = "$env:USERPROFILE\\.cargo\\bin;$env:Path"; cargo test -p gamecraft-godot --test scene_parsing_smoke -- --nocapture
    $env:Path = "$env:USERPROFILE\\.cargo\\bin;$env:Path"; cargo run -p gamecraft-cli -- lint --scene tests/fixtures/sample_3d_world.tscn

# Production build (CLI + MCP + desktop binaries)
build-release:
    $env:Path = "$env:USERPROFILE\\.cargo\\bin;$env:Path"; cargo build --release --workspace

# Regenerate the 15-game depot (deterministic: same bytes every run)
forge:
    $env:Path = "$env:USERPROFILE\\.cargo\\bin;$env:Path"; cargo run -p gamecraft-cli -- forge --all --out .

# Gate: every depot scene must lint clean (all 15, not three samples)
depot-lint:
    pwsh -NoProfile -Command "$env:Path = ""$env:USERPROFILE\.cargo\bin;$env:Path""; $fail=0; Get-ChildItem depot/games/*/main.tscn | ForEach-Object { $r = cargo run -q -p gamecraft-cli -- lint --scene $_.FullName 2>&1 | Out-String; if ($r -match '"findings":\s*\[\s*\]') { Write-Host ""$($_.Directory.Name): clean"" } else { $fail++; Write-Host ""$($_.Directory.Name): FINDINGS"" } }; if ($fail -gt 0) { exit 1 }"

# Gate: all 15 depot projects must boot in Godot with zero ERROR/WARNING lines
depot-godot:
    pwsh -NoProfile -Command "$g=(Get-Command godot).Source; Get-ChildItem depot/games | ForEach-Object { $o = & $g --headless --path $_.FullName --quit-after 240 2>&1 | Out-String; $bad = ($o -split \"`n\" | Where-Object { $_ -match 'ERROR|WARNING|Parse Error' }); if ($bad) { Write-Host \"$($_.Name): $bad\" } else { Write-Host \"$($_.Name): clean\" } }"

# Gate: every depot game must PRINT the win marker in Godot, not merely boot.
# depot-godot proves a scene loads; this proves it can be won. They are different
# claims and only this one is what "verified" means. Frame budget is 3600 (~60 s
# of simulated play at 60 fps), which is generous for the current run lengths.
verify-depot:
    pwsh -NoProfile -File scripts/verify-depot.ps1

# Godot asset import pass. Required once after forging any game that ships
# generated textures or models: headless --import is broken in 4.4 (progress
# dialog errors, no .import files), an editor pass works.
godot-import:
    pwsh -NoProfile -Command "$g=(Get-Command godot).Source; Get-ChildItem depot/games | ForEach-Object { & $g --editor --path $_.FullName --quit-after 120 | Out-Null }; Write-Host 'imports written'"

# three.js web family: serve the arcade on 11258
web-serve:
    $env:Path = "$env:USERPROFILE\.bun\bin;$env:Path"; Set-Location web; bun run serve

# three.js web family gate: headless boot + self-play win + screenshots (Node 24)
web-verify:
    $env:Path = "$env:USERPROFILE\.bun\bin;$env:Path"; Set-Location web; node scripts/verify.ts

# pixel art family (pixelcore engine): serve the tree on a free ephemeral port (prints the URL; no registry claim)
pixel-serve:
    Set-Location pixel; node vendor/pixelcore/scripts/serve.mjs --port 0

# pixel art family gate: headless boot + self-play win + screenshots + selfTest (Node 22+, no npm deps)
pixel-verify:
    Set-Location pixel; node scripts/verify.mjs

# claymation family gate: headless boot + self-play win + screenshots + selfTest (Node 22+, vendored claymation)
clay-verify:
    Set-Location clay; node scripts/verify.mjs

# PWA gate: manifests + icons, service worker precache, every game boots offline
web-pwa:
    $env:Path = "$env:USERPROFILE\\.bun\\bin;$env:Path"; Set-Location web; node scripts/pwa-check.ts

# OBJ gate: export every depot scene to Wavefront, validate indices + MTL linkage.
# sokoban is mesh-free by design (grid spawned at runtime in GDScript), so its
# empty export SKIPs instead of failing; anything else empty is a real failure.
obj-gate:
    $env:Path = "$env:USERPROFILE\\.cargo\\bin;$env:Path"; cargo run -q -p gamecraft-cli -- gltf --obj-out target/obj; if ($LASTEXITCODE) { exit 1 }; pwsh -NoProfile -File scripts/verify-obj.ps1 target/obj -AllowEmpty sokoban; if ($LASTEXITCODE) { exit 1 }

# glTF gate: export every depot scene, Khronos-validate (0 errors), render each in three.js
gltf-gate:
    $env:Path = "$env:USERPROFILE\\.cargo\\bin;$env:USERPROFILE\\.bun\\bin;$env:Path"; cargo run -q -p gamecraft-cli -- gltf --depot-out target/gltf; if ($LASTEXITCODE) { exit 1 }; Set-Location web; node --no-deprecation scripts/gltf-validate.ts ../target/gltf; if ($LASTEXITCODE) { exit 1 }; node --no-deprecation scripts/gltf-shot.ts ../target/gltf/shots (Get-ChildItem ../target/gltf/*.glb | ForEach-Object FullName)

# Bevy gate: headless logic tests (autoplay wins on the shortest path), then the real
# windowed build plays itself to the win marker and saves target/bevy/maze.png
bevy-gate:
    $env:Path = "$env:USERPROFILE\\.cargo\\bin;$env:Path"; cargo test -q -p gamecraft-bevy; if ($LASTEXITCODE) { exit 1 }; cargo build -q -p gamecraft-bevy --features render --bin gamecraft-bevy-maze; if ($LASTEXITCODE) { exit 1 }; New-Item -ItemType Directory -Force target/bevy | Out-Null; $out = & ./target/debug/gamecraft-bevy-maze.exe --autoplay --exit-on-win --screenshot target/bevy/maze.png 2>$null | Out-String; Write-Host $out.Trim(); if ($out -notmatch 'goal reached' -or -not (Test-Path target/bevy/maze.png)) { Write-Host 'bevy maze: no win marker or no screenshot'; exit 1 }; pwsh -NoProfile -File scripts/png-border-clean.ps1 target/bevy/maze.png; if ($LASTEXITCODE) { exit 1 }; $win = (($out -split '\r?\n') | Where-Object { $_ -match 'goal reached' } | Select-Object -First 1); pwsh -NoProfile -File scripts/bevy-record.ps1 maze $win; Write-Host 'bevy maze: PASS'

# Murmuration gate: headless tests (autoplay settles the flock, nobody steering loses), then the real
# windowed build (profile play: Bevy at opt-level 3) flies 20 000 boids to the roost on autopilot,
# saves a mid-flight screenshot and checks the flock is actually in frame.
murmuration-gate:
    $env:Path = "$env:USERPROFILE\\.cargo\\bin;$env:Path"; cargo test -q -p gamecraft-bevy murmuration; if ($LASTEXITCODE) { exit 1 }; cargo build -q --profile play -p gamecraft-bevy --features render --bin gamecraft-bevy-murmuration; if ($LASTEXITCODE) { exit 1 }; New-Item -ItemType Directory -Force target/bevy | Out-Null; $out = & ./target/play/gamecraft-bevy-murmuration.exe --autoplay --exit-on-win --screenshot target/bevy/murmuration.png --shot-tick 1500 2>$null | Out-String; Write-Host $out.Trim(); if ($out -notmatch 'roost reached' -or -not (Test-Path target/bevy/murmuration.png)) { Write-Host 'murmuration: no win marker or no screenshot'; exit 1 }; pwsh -NoProfile -File scripts/png-flock-visible.ps1 target/bevy/murmuration.png -Min 8000; if ($LASTEXITCODE) { exit 1 }; $win = (($out -split '\r?\n') | Where-Object { $_ -match 'roost reached' } | Select-Object -First 1); pwsh -NoProfile -File scripts/bevy-record.ps1 murmuration $win; Write-Host 'murmuration: PASS'

# Every Bevy game gate.
# Toy railway gate: sim tests (a day safe and on time, bad timetable held at red, steep helix refused),
# Bevy logic tests, then the real windowed build proves a whole day at 60 Hz, tours the table from the
# tilt-shift overview down to the platform (day and night) and saves the shots in target/bevy/railway.
railway-gate:
    $env:Path = "$env:USERPROFILE\\.cargo\\bin;$env:Path"; cargo test -q -p gamecraft-sim rail; if ($LASTEXITCODE) { exit 1 }; cargo test -q -p gamecraft-bevy railway; if ($LASTEXITCODE) { exit 1 }; cargo build -q --profile play -p gamecraft-bevy --features render --bin gamecraft-bevy-railway; if ($LASTEXITCODE) { exit 1 }; New-Item -ItemType Directory -Force target/bevy/railway | Out-Null; $out = & ./target/play/gamecraft-bevy-railway.exe --gate --tour target/bevy/railway 2>$null | Out-String; Write-Host $out.Trim(); if ($out -notmatch 'safe and on time' -or $out -notmatch 'fps average' -or -not (Test-Path target/bevy/railway/3-platform-day.png)) { Write-Host 'railway: no win marker, or the tour did not finish (window closed?)'; exit 1 }; $win = [regex]::Match($out, 'GameCraft: railway ran safe and on time[^\r\n]*').Value; pwsh -NoProfile -File scripts/bevy-record.ps1 toy-railway $win; Write-Host 'railway: PASS'

bevy-gates: bevy-gate murmuration-gate railway-gate

# The clumsy playtester plays every level of Uhrwerk, Kodama and Nachtzug badly, without a window,
# and writes target/bevy/klabautermann.md (docs/KLABAUTERMANN.md). More runs: just klabautermann --seeds 5
klabautermann *ARGS:
    $env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"; New-Item -ItemType Directory -Force target/bevy | Out-Null; cargo run -q --profile play -p gamecraft-bevy --features render --bin gamecraft-klabautermann -- --report target/bevy/klabautermann.md {{ARGS}}

# Re-record the committed example replays in docs/replays (after an intended rules change).
replays:
    powershell -NoProfile -File scripts/replays.ps1

# Fail if any committed replay no longer matches a fresh simulation.
replays-check:
    powershell -NoProfile -File scripts/replays.ps1 -Check

# Re-render every Bevy sound effect to docs/sounds (WAV, spectrogram PNG, REPORT.md).
sounds:
    cargo run -q -p gamecraft-bevy --bin gamecraft-synth-dump

# Fail if docs/sounds no longer matches the synth formulas.
sounds-check:
    cargo run -q -p gamecraft-bevy --bin gamecraft-synth-dump -- --check

# Headless check: app and CLI smoke from scripts/craft.config.psd1 (throwaway database).
smoke:
    powershell -NoProfile -ExecutionPolicy Bypass -File start.ps1 -Smoke

# Build and stage dist/ (plain exes, installer, launcher zip, SHA256SUMS). Nothing is published.
release-dry:
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts/release.ps1

# Same, then tag, push the tag and upload to GitHub (clean, pushed trunk required).
release:
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts/release.ps1 -Publish

# Rebuild docs/dashboard.html (kanban + grouped game links) from the games on disk
dashboard:
    bun scripts/build-dashboard.mjs
