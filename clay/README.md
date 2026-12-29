# GameCraft - Claymation Track (`clay/`)

Stop-motion clay games built on the vendored [fournarin/claymation](https://github.com/fournarin/claymation) kit (v1.7.0, MIT) and local Three.js (`web/node_modules/three`).

Every game in `clay/games/<slug>/` uses real sculpted plasticine materials (`clay()`, `critter()`, `claySet()`, `Clock({ fps: 12 })`, `boil()`, `squash()`) and implements the standard `window.__gamecraft` verification contract (`ready`, `state()`, `autoplay()`, `step(n)`, `render()`, `selfTest()`).

## Running and verifying

```powershell
just clay-verify                   # headless Chrome + SwiftShader gate for all clay games
node clay/scripts/verify.mjs clay-meadow   # verify a single game
cd web; bun run serve              # serves /clay/games/<slug>/ on http://127.0.0.1:11258/
```

Results are written to `clay/games/<slug>/verify.json`, `thumb.png`, and `shots/*.png` in the exact same shape as `web/` and `pixel/`, so the Rust catalog (`crates/gamecraft-mcp/src/catalog.rs`) reads them uniformly.
