//! The `sidescroller` archetype: 2D sprite jump-and-runs made from
//! `depot/templates/sidescroller` (Kenney art, hills, springs, moving platforms,
//! water with fish, bridges, enemies, checkpoints). Unlike the 3D archetypes the
//! forge does not build a scene here: the template's `GDScript` generates the level
//! at start from `level.json`, so the forge writes that file and copies the
//! template. The gate is headless Godot autoplay (`gamecraft-cli verify <slug>`),
//! which `gamecraft-cli new` runs straight after creating the game.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::create::{GameSpec, Theme};

/// Ground and backdrop sets the template has art for.
pub const THEMES: [&str; 5] = ["grass", "sand", "forest", "snow", "castle"];
/// Heroes the template has sprites for.
pub const HEROES: [&str; 3] = ["p1", "p2", "p3"];

/// Level parameters (only read when `archetype` is `"sidescroller"`).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct SideParams {
    /// One of [`THEMES`]; empty picks one from the title and the theme colours.
    pub theme: String,
    /// One of [`HEROES`].
    pub hero: String,
    /// Generator seed; 0 derives one from the slug.
    pub seed: u64,
    /// 1 (gentle) to 3 (hard).
    pub difficulty: u32,
    /// Acts, separated by checkpoint flags (1 to 5).
    pub acts: u32,
    /// Tiles per act (60 to 300).
    pub act_length: u32,
    /// The hero runs by itself; the player only jumps.
    pub autorun: bool,
}

impl Default for SideParams {
    fn default() -> Self {
        Self {
            theme: String::new(),
            hero: "p1".to_string(),
            seed: 0,
            difficulty: 2,
            acts: 3,
            act_length: 170,
            autorun: false,
        }
    }
}

/// Problems with a sidescroller spec, appended to `problems`.
pub fn check(spec: &GameSpec, problems: &mut Vec<String>) {
    let side = &spec.side;
    if !side.theme.is_empty() && !THEMES.contains(&side.theme.as_str()) {
        problems.push(format!(
            "side.theme '{}' is not one of {}",
            side.theme,
            THEMES.join(", ")
        ));
    }
    if !HEROES.contains(&side.hero.as_str()) {
        problems.push(format!("side.hero must be one of {}", HEROES.join(", ")));
    }
    if !(1..=3).contains(&side.difficulty) {
        problems.push("side.difficulty must be 1 to 3".to_string());
    }
    if !(1..=5).contains(&side.acts) {
        problems.push("side.acts must be 1 to 5".to_string());
    }
    if !(60..=300).contains(&side.act_length) {
        problems.push("side.act_length must be 60 to 300 tiles".to_string());
    }
}

/// Perceived brightness of a 0..1 colour.
fn luma(c: [f32; 3]) -> f32 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

/// The template theme for a spec: words in the title or slug first, then colours.
#[must_use]
pub fn pick_theme(spec: &GameSpec) -> &'static str {
    if let Some(theme) = THEMES.iter().find(|t| **t == spec.side.theme) {
        return theme;
    }
    let words = format!("{} {}", spec.title, spec.slug).to_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| words.contains(k));
    if has(&[
        "snow", "ice", "frost", "winter", "glacier", "alpine", "mountain",
    ]) {
        return "snow";
    }
    if has(&["desert", "sand", "dune", "oasis", "egypt", "sahara"]) {
        return "sand";
    }
    if has(&["castle", "dungeon", "keep", "fortress", "crypt", "stone"]) {
        return "castle";
    }
    if has(&[
        "forest", "wood", "night", "moon", "shroom", "mushroom", "dusk",
    ]) {
        return "forest";
    }
    colour_theme(&spec.theme)
}

/// Fallback when no word decides: a bright ground is snow, a dark sky is a night
/// forest, a yellow ground is sand, anything else a meadow.
fn colour_theme(theme: &Theme) -> &'static str {
    let ground = theme.ground;
    if luma(ground) > 0.8 {
        "snow"
    } else if luma(theme.sky_top) < 0.25 {
        "forest"
    } else if ground[0] > 0.7 && ground[1] > 0.55 && ground[2] < 0.5 {
        "sand"
    } else {
        "grass"
    }
}

/// Seed from the slug (FNV-1a), so the same spec always makes the same level.
fn slug_seed(slug: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in slug.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash % 100_000 + 1
}

/// Frame budget for the headless gate: about 13 frames a tile were measured, so
/// 25 leaves room for waiting on moving platforms and a fall or two.
#[must_use]
pub fn verify_frames(side: &SideParams) -> u64 {
    (u64::from(side.acts) * u64::from(side.act_length) + 60) * 25
}

/// The `level.json` the template reads.
#[must_use]
pub fn level_json(spec: &GameSpec) -> serde_json::Value {
    let side = &spec.side;
    let seed = if side.seed == 0 {
        slug_seed(spec.slug.as_str())
    } else {
        side.seed
    };
    json!({
        "title": spec.title,
        "theme": pick_theme(spec),
        "hero": side.hero,
        "seed": seed,
        "acts": side.acts,
        "act_length": side.act_length,
        "difficulty": side.difficulty,
        "autorun": side.autorun,
        "verify_frames": verify_frames(side),
    })
}

/// Copy `from` into `to` recursively, leaving out the template's own notes.
fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|err| format!("create {}: {err}", to.display()))?;
    let entries =
        std::fs::read_dir(from).map_err(|err| format!("read {}: {err}", from.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let target = to.join(&name);
        if path.is_dir() {
            copy_tree(&path, &target)?;
        } else if name != "README.md" && name != "level.json" {
            std::fs::copy(&path, &target)
                .map_err(|err| format!("copy {}: {err}", path.display()))?;
        }
    }
    Ok(())
}

/// Write the game under `<root>/depot/games/<slug>` from the sidescroller template.
///
/// # Errors
///
/// Returns a reason when the template is missing, the slug belongs to a forge
/// (non-2D) game, or a file cannot be written.
pub fn create(spec: &GameSpec, root: &Path) -> Result<String, String> {
    let template = root.join("depot").join("templates").join("sidescroller");
    if !template.join("project.godot").is_file() {
        return Err(format!(
            "the sidescroller template is missing at {}",
            template.display()
        ));
    }
    let dir = root.join("depot").join("games").join(spec.slug.as_str());
    if dir.join("main.tscn").is_file() && !dir.join("level.json").is_file() {
        return Err(format!(
            "depot/games/{} is a 3D forge game; pick another slug",
            spec.slug
        ));
    }
    copy_tree(&template, &dir)?;
    let level = level_json(spec);
    let theme = level["theme"].as_str().unwrap_or("grass").to_string();
    let level_text = serde_json::to_string_pretty(&level).map_err(|err| err.to_string())?;
    crate::write_text(&dir.join("level.json"), level_text.as_str())?;
    let project = std::fs::read_to_string(template.join("project.godot"))
        .map_err(|err| format!("read project.godot: {err}"))?
        .replace(
            "config/name=\"GameCraft Sidescroller\"",
            format!("config/name=\"{}\"", spec.title.replace('"', "'")).as_str(),
        );
    crate::write_text(&dir.join("project.godot"), project.as_str())?;
    let side = &spec.side;
    let seed = level["seed"].as_u64().unwrap_or(0);
    let readme = format!(
        "# {title}\n\nA GameCraft 2D jump-and-run generated by the forge from `spec.json` (archetype\n`sidescroller`): theme {theme}, seed {seed}, difficulty {diff}, {acts} acts of {len} tiles{auto}.\nThe level itself is built at start by `depot/templates/sidescroller` from `level.json`.\nRegenerate with `gamecraft-cli new --from-spec depot/games/{slug}/spec.json`.\n\nGate: headless Godot autoplay to `goal reached` within `verify_frames`; `gamecraft-cli verify {slug}`.\nArt: Kenney Platformer Art Complete Pack, CC0 (`art/LICENSE.txt`).\n",
        title = spec.title,
        diff = side.difficulty,
        acts = side.acts,
        len = side.act_length,
        auto = if side.autorun { ", autorun" } else { "" },
        slug = spec.slug,
    );
    crate::write_text(&dir.join("README.md"), readme.as_str())?;
    let controls = if side.autorun {
        "The hero runs by itself; Space, W, Up or pad A jumps (hold for higher)."
    } else {
        "A/D, arrows, d-pad or left stick run; Space, W, Up or pad A jumps (hold for higher)."
    };
    let sheet = format!(
        "# {title}: cheat sheet\n\n| What | Value |\n|---|---|\n| Controls | {controls} Esc/P/Start pauses, Q/Back quits while paused. M switches the sound off and on. |\n| Goal | Reach the exit door at the end of the last act. Three hearts; checkpoints restore you. |\n| Enemies | Stomp slimes, snails and flies from above; fish leap from the water, spikes always hurt. |\n| Furniture | Hills to walk over, springs to high ledges, moving platforms over wide pits, coin boxes. |\n| Level | Theme {theme}, seed {seed}, difficulty {diff}{auto} |\n| Gate | Headless Godot autoplay to `goal reached` within {frames} frames |\n",
        title = spec.title,
        diff = side.difficulty,
        auto = if side.autorun { ", autorun" } else { "" },
        frames = verify_frames(side),
    );
    crate::write_text(&dir.join("CHEATSHEET.md"), sheet.as_str())?;
    let spec_text = serde_json::to_string_pretty(spec).map_err(|err| err.to_string())?;
    crate::write_text(&dir.join("spec.json"), spec_text.as_str())?;
    Ok(format!(
        "{}: generated sidescroller ({theme}, seed {seed}, difficulty {}, {} acts); gate with `gamecraft-cli verify {}`",
        spec.slug, side.difficulty, side.acts, spec.slug
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(title: &str) -> GameSpec {
        GameSpec {
            slug: "test-run".to_string(),
            title: title.to_string(),
            archetype: "sidescroller".to_string(),
            ..GameSpec::default()
        }
    }

    #[test]
    fn theme_comes_from_words_then_colours() {
        assert_eq!(pick_theme(&spec("Frozen Glacier Dash")), "snow");
        assert_eq!(pick_theme(&spec("Dune Sprint")), "sand");
        assert_eq!(pick_theme(&spec("Haunted Castle")), "castle");
        assert_eq!(pick_theme(&spec("Moonlit Woods")), "forest");
        let mut night = spec("Run");
        night.theme.sky_top = [0.05, 0.05, 0.15];
        night.theme.ground = [0.2, 0.3, 0.2];
        assert_eq!(pick_theme(&night), "forest");
        let mut named = spec("Frozen Glacier");
        named.side.theme = "castle".to_string();
        assert_eq!(pick_theme(&named), "castle");
    }

    #[test]
    fn level_json_is_complete_and_seeded_from_the_slug() {
        let s = spec("Meadow Hop");
        let a = level_json(&s);
        assert_eq!(a, level_json(&s));
        assert!(a["seed"].as_u64().is_some_and(|seed| seed > 0));
        assert_eq!(a["verify_frames"].as_u64(), Some((3 * 170 + 60) * 25));
        assert_eq!(a["hero"], "p1");
    }

    #[test]
    fn bad_params_are_reported() {
        let mut s = spec("x");
        s.side.theme = "lava".to_string();
        s.side.hero = "p9".to_string();
        s.side.acts = 9;
        let mut problems = Vec::new();
        check(&s, &mut problems);
        assert_eq!(problems.len(), 3, "{problems:?}");
    }
}
