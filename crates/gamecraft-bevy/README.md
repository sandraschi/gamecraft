# `gamecraft-bevy` (L3 Bevy 0.20 Runtime)

Native Bevy 0.20 runtime for GameCraft simulations (`maze`, `murmuration`, `toy-railway`, `uhrwerk`, `kodama`, `nachtzug`).

Game logic plugins are separated from rendering (gated behind the `render` Cargo feature) so all gameplay systems run and verify headlessly in CI without a GPU. Use `cargo run --profile play` for responsive interactive builds.

The interactive games take a standard gamepad (`pad.rs`: stick and d-pad map to arrow keys, face buttons to each game's keys) and show an on-screen HUD (`hud.rs`; F1 hides the help bar). Uhrwerk, Kodama and Nachtzug add a level map with saved progress (`campaign.rs`, `map.rs`; M opens it).
