# Vendored: pixelcore

| | |
|---|---|
| Upstream | https://github.com/xikhar/pixelcore |
| Commit | `d6ed15e` (`v0.2.0`, tag `v0.2.0`) |
| License | MIT (see `LICENSE`, copied verbatim) |
| Copied | `skills/pixelcore/assets/engine/` -> `assets/engine/`, `skills/pixelcore/scripts/` -> `scripts/`, `skills/pixelcore/assets/pages/` -> `assets/pages/`, `skills/pixelcore/assets/starter/` -> `assets/starter/` |
| Not copied | `assets/gallery/` (10.3 MB of renders), `references/` (~160k words of guidance), `SKILL.md` |
| Size | 185 files, 4.41 MB |

The `assets/` level is load-bearing: upstream's own scripts resolve the engine at `../../assets/engine/...`
(`scripts/lib/plan.mjs`, `region.mjs`, and `new-project`'s starter copy). Flattening the tree silently breaks
`round`, `refkit` and `shot` - it did here once, before the layout was restored.

## Why vendored

A pixel game is ~200 KB of code and 3 MB of engine. Depending on a machine-local `~/.claude/skills/pixelcore` would
break every clone and every CI run, and this repo's own AGENTS.md forbids machine-local paths in runtime code. A git
submodule would add a network step and submodule hygiene to a repo whose gates are deliberately offline.

## Local deviations

- **No em dashes.** On 2026-12-23 every em dash in the copies became a hyphen (fleet rule), so they are no longer
  byte-identical to upstream. Where `scripts/round.mjs` matches the character, it is written as `\u2014`. An update
  brings the dashes back: replace them again and run `node --check` on every script.

Nothing else differs in the engine or the scripts. Two things live outside them instead:

- **Chrome discovery.** Upstream `scripts/harness.mjs` `findChrome()` knows only macOS and Linux paths, so on Windows
  it reports "Chrome/Chromium not found" even with Chrome installed (`%ProgramFiles%\Google\Chrome\Application\chrome.exe`
  is not on `PATH`). `pixel/scripts/verify.mjs` resolves the binary itself and passes `chromePath` to the harness.
  Worth reporting upstream; patching the vendored copy would silently diverge.
- **Gate.** `pixel/scripts/verify.mjs` is ours (the GameCraft contract, `verify.json`, thumbnails). Upstream's own
  gate for a game is `round.mjs` + `shot.mjs --strict` + `record.mjs --check`, which stay usable as the look loop.

## Updating

1. `git clone --depth 1 https://github.com/xikhar/pixelcore` and note the new commit.
2. Re-copy `assets/engine`, `scripts`, `assets/pages` (drop `scripts/selftest/` if upstream still ships it).
3. Read upstream `CHANGELOG.md` for upgrade notes. A project that pinned an older engine keeps it until its own copy
   is replaced; here every game imports this single copy, so an engine change is one diff for all of them.
4. Run `just pixel-verify`. Look at the screenshots before believing the pass.
5. Update the table above.

## Known Windows findings (2026-12-11, first vendoring)

- `findChrome()` has no Windows candidates (worked around in our gate, see above).
- `harness.mjs` inspects a running Chrome's command line with `ps -p <pid> -o command=` (macOS/Linux only); on Windows
  that call fails and is swallowed by `catch { /* gone */ }`, so the stale-process sweep cannot verify Chrome.
- The engine's `composite` program fails to link on the hardware ANGLE/D3D11 path here (RTX 4090), with an empty
  program log; SwiftShader compiles and renders it correctly. Gate default is `PX_GPU=swiftshader`.
