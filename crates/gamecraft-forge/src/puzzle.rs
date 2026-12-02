//! Puzzle games: sokoban, maze, chessboard-move, and the talk archetype that a
//! `GameSpec` can still ask for (the built-in Talk & Key depot game was removed).
//!
//! All four run on the grid walker with BFS-verified traces.

use crate::model::{Forge, GameParts};
use crate::render::{Glyph, View};
use gamecraft_core::PropertyValue;
use gamecraft_sim as sim;

/// Lossless grid index to float (boards fit in `u16`).
fn cell_f(index: i32) -> f32 {
    f32::from(u16::try_from(index).unwrap_or(0))
}

/// Export helper shared by puzzle builders.
fn export_scene(forge: &Forge, slug: &str) -> Result<String, String> {
    let request = gamecraft_godot::ExportRequest {
        graph: &forge.graph,
        connections: forge.conns.as_slice(),
        uid: gamecraft_godot::deterministic_uid(
            format!("res://depot/games/{slug}/main.tscn").as_str(),
        ),
        format: 3,
        ext_resources: forge.ext.clone(),
        sub_resources: forge.sub.clone(),
    };
    gamecraft_godot::export::export_tscn(&request)
}

/// Commands log as newline-delimited JSON.
fn commands_json(forge: &Forge) -> String {
    forge
        .log
        .iter()
        .map(std::string::ToString::to_string)
        .collect::<Vec<String>>()
        .join("\n")
}

/// Checkerboard floor plus a downward camera.
fn board_base(
    forge: &mut Forge,
    root: gamecraft_core::NodeId,
    w: i32,
    h: i32,
    light: [f32; 3],
    dark: [f32; 3],
) -> Result<(), String> {
    for x in 0..w {
        for z in 0..h {
            let odd = (x + z) % 2 == 0;
            let color = if odd { light } else { dark };
            forge
                .deco_box(
                    format!("Tile{x}_{z}").as_str(),
                    Some(root),
                    [cell_f(x), -0.05, cell_f(z)],
                    [1.0, 0.1, 1.0],
                    color[0],
                    color[1],
                    color[2],
                )
                .map_err(|err| err.to_string())?;
        }
    }
    Ok(())
}

/// Walker avatar with a mode and grid exports.
/// Encode direction deltas as codes: 0=+x, 1=-x, 2=+z, 3=-z.
fn delta_codes(moves: &[(i32, i32)]) -> String {
    let codes: Vec<String> = moves
        .iter()
        .map(|(dx, dz)| {
            let code = if *dx > 0 {
                0
            } else if *dx < 0 {
                1
            } else if *dz > 0 {
                2
            } else {
                3
            };
            code.to_string()
        })
        .collect();
    codes.join(", ")
}

/// Encode knight hops as `(dx + 2) * 5 + (dz + 2)`, range 0..24.
fn knight_codes(moves: &[(i32, i32)]) -> String {
    moves
        .iter()
        .map(|(dx, dz)| ((dx + 2) * 5 + (dz + 2)).to_string())
        .collect::<Vec<String>>()
        .join(", ")
}

/// Encode a cell path as direction codes: 0=+x, 1=-x, 2=+z, 3=-z.
fn plan_codes(path: &[(i32, i32)]) -> String {
    let mut codes: Vec<String> = Vec::new();
    for pair in path.windows(2) {
        let dx = pair[1].0 - pair[0].0;
        let dz = pair[1].1 - pair[0].1;
        let code = if dx > 0 {
            0
        } else if dx < 0 {
            1
        } else if dz > 0 {
            2
        } else {
            3
        };
        codes.push(code.to_string());
    }
    codes.join(", ")
}

fn walker_node(
    forge: &mut Forge,
    root: gamecraft_core::NodeId,
    mode: &str,
    at: [f32; 3],
    w: i32,
    h: i32,
) -> Result<gamecraft_core::NodeId, String> {
    let id = forge
        .place("Player", "Node3D", Some(root), at)
        .map_err(|err| err.to_string())?;
    if let Some(node) = forge.graph.get_mut(id) {
        node.unique_name = true;
    }
    forge
        .set_prop(id, "script", Forge::ext_ref("2_walker"))
        .map_err(|err| err.to_string())?;
    forge
        .set_prop(id, "mode", PropertyValue::Str(mode.to_string()))
        .map_err(|err| err.to_string())?;
    forge
        .set_prop(id, "step_size", PropertyValue::Float(1.0))
        .map_err(|err| err.to_string())?;
    forge
        .set_prop(id, "grid_w", PropertyValue::Int(i64::from(w)))
        .map_err(|err| err.to_string())?;
    forge
        .set_prop(id, "grid_h", PropertyValue::Int(i64::from(h)))
        .map_err(|err| err.to_string())?;
    let mesh = forge.capsule_mesh("walker", 0.3, 0.8);
    let material = forge.material("walker", 0.35, 0.59, 1.0);
    forge
        .mesh_child("Mesh", id, mesh.as_str(), material.as_str())
        .map_err(|err| err.to_string())?;
    Ok(id)
}

/// Wall cell (solid, lint-clean).
fn wall_cell(
    forge: &mut Forge,
    root: gamecraft_core::NodeId,
    name: &str,
    x: i32,
    z: i32,
) -> Result<(), String> {
    forge
        .solid_box(
            name,
            "StaticBody3D",
            Some(root),
            [cell_f(x), 0.5, cell_f(z)],
            [1.0, 1.0, 1.0],
            0.3,
            0.3,
            0.35,
        )
        .map_err(|err| err.to_string())?;
    Ok(())
}

/// Target pad (flat marker).
fn target_pad(
    forge: &mut Forge,
    root: gamecraft_core::NodeId,
    name: &str,
    x: i32,
    z: i32,
) -> Result<(), String> {
    forge
        .deco_box(
            name,
            Some(root),
            [cell_f(x), 0.03, cell_f(z)],
            [0.9, 0.06, 0.9],
            0.31,
            0.78,
            0.75,
        )
        .map_err(|err| err.to_string())?;
    Ok(())
}

/// Interpolated frames along a cell path (4 sub-frames per step).
fn path_frames(path: &[(i32, i32)], color: u8) -> Vec<Vec<Glyph>> {
    let mut frames: Vec<Vec<Glyph>> = Vec::new();
    let mut prev = path.first().copied().unwrap_or((0, 0));
    frames.push(vec![Glyph {
        x: cell_f(prev.0),
        y: cell_f(prev.1),
        w: 0.6,
        h: 0.8,
        color,
        circle: false,
    }]);
    for cell in path.iter().skip(1) {
        for step in 1..=4_u16 {
            let t = f32::from(step) / 4.0;
            frames.push(vec![Glyph {
                x: cell_f(prev.0) + cell_f(cell.0 - prev.0) * t,
                y: cell_f(prev.1) + cell_f(cell.1 - prev.1) * t,
                w: 0.6,
                h: 0.8,
                color,
                circle: false,
            }]);
        }
        prev = *cell;
    }
    frames
}

// ---------------------------------------------------------------------------
// Maze
// ---------------------------------------------------------------------------

/// Build the maze depot game.
///
/// # Errors
///
/// Returns a message when the trace fails verification or a node is invalid.
pub fn build_maze() -> Result<GameParts, String> {
    build_maze_with(15, 15, 9, "maze", "GameCraft Maze")
}

/// Maze with caller-supplied size, seed, and name.
///
/// # Errors
///
/// Returns a message when the trace fails verification or a node is invalid.
pub fn build_maze_with(
    width: i32,
    height: i32,
    seed: u64,
    slug: &str,
    title: &str,
) -> Result<GameParts, String> {
    let goal = (width - 2, height - 2);
    let walls = sim::maze_walls(width, height, seed);
    let path = sim::bfs_path((1, 1), goal, walls.as_slice(), width, height)
        .ok_or_else(|| "maze has no path".to_string())?;
    if path.len() > 600 {
        return Err("maze path too long".to_string());
    }
    let mut forge = Forge::new();
    let root = forge
        .add_node("World", "Node3D", None)
        .map_err(|err| err.to_string())?;
    forge
        .set_prop(root, "script", Forge::ext_ref("1_runtime"))
        .map_err(|err| err.to_string())?;
    forge.ext_resource("Script", "res://scripts/gamecraft_runtime.gd", "1_runtime");
    forge.ext_resource("Script", "res://scripts/grid_walker.gd", "2_walker");
    let span = width.max(height);
    // Cell counts are tiny (<=25), so the int-to-float narrowing is exact.
    #[allow(clippy::cast_precision_loss)]
    let half = (span - 1) as f32 / 2.0;
    #[allow(clippy::cast_precision_loss)]
    let distance = span as f32 * 26.0 / 15.0;
    forge
        .top_camera("Camera3D", Some(root), [half, half], distance)
        .map_err(|err| err.to_string())?;
    board_base(
        &mut forge,
        root,
        width,
        height,
        [0.16, 0.18, 0.24],
        [0.12, 0.14, 0.2],
    )?;
    for (serial, (x, z)) in walls.into_iter().enumerate() {
        wall_cell(&mut forge, root, format!("Wall{serial}").as_str(), x, z)?;
    }
    let maze_walker = walker_node(&mut forge, root, "maze", [1.0, 0.5, 1.0], width, height)?;
    let maze_plan = plan_codes(path.as_slice());
    forge
        .set_prop(
            maze_walker,
            "autoplay",
            gamecraft_core::PropertyValue::Bool(true),
        )
        .map_err(|err| err.to_string())?;
    forge
        .set_prop(
            maze_walker,
            "autoplay_plan",
            gamecraft_core::PropertyValue::Raw(format!("[{maze_plan}]")),
        )
        .map_err(|err| err.to_string())?;
    #[allow(clippy::cast_precision_loss)]
    let goal_pos = [goal.0 as f32, 0.5, goal.1 as f32];
    forge
        .area_trigger("Goal", Some(root), goal_pos, [1.0, 2.0, 1.0])
        .map_err(|err| err.to_string())?;
    forge.connect("body_entered", "Goal", ".", "_on_goal");
    let frames = path_frames(path.as_slice(), 2);
    let used = frames.len();
    Ok(GameParts {
        slug: Box::leak(slug.to_string().into_boxed_str()),
        title: Box::leak(title.to_string().into_boxed_str()),
        controls: "Arrow keys move cell to cell. Find the gold exit.",
        win_text: "Reach the exit in the far corner.",
        seed: u32::try_from(seed).unwrap_or(9),
        scene_text: export_scene(&forge, slug)?,
        scripts: vec![
            ("gamecraft_runtime.gd", crate::scripts::RUNTIME),
            ("grid_walker.gd", crate::scripts::WALKER),
        ],
        trace_json: format!(
            "{{\"game\":\"{slug}\",\"win\":true,\"frames\":{used},\"steps\":{steps}}}",
            used = used,
            steps = path.len()
        ),
        commands_json: commands_json(&forge),
        statics: vec![],
        frames,
        view: View { x: -1.0, y: -1.0, w: 6.0, h: 6.0 },
        readme_body: "Discrete maze: BFS proves the exit reachable, trace walks it.\nThe 60s timer is the par; the trace finishes far inside it.\n".to_string(),
        summary: format!("{slug}: exit in {used} frames, lint clean"),
    })
}

// ---------------------------------------------------------------------------
// Sokoban
// ---------------------------------------------------------------------------

/// One hand-designed Sokoban level, drawn as text. Rows run along +z, columns
/// along +x. `#` wall, ` ` floor, `$` crate, `.` target, `*` crate already on a
/// target, `@` player, `+` player on a target, `_` outside the building
/// (nothing is drawn there). The forge refuses a level that is not walled in,
/// has a crate/target mismatch, or that the solver cannot finish.
struct SokoLevel {
    /// Depot folder name.
    slug: &'static str,
    /// Window and catalog title.
    title: &'static str,
    /// Reported seed (levels are hand-made; the seed only tags the build).
    seed: u32,
    /// The map.
    rows: &'static [&'static str],
}

/// A warehouse with a dividing wall: crates have to come round through a
/// single gap and a back corridor.
const WAREHOUSE: SokoLevel = SokoLevel {
    slug: "sokoban",
    title: "GameCraft Sokoban: Warehouse",
    seed: 10,
    rows: &[
        "##########",
        "#    #   #",
        "# $  #   #",
        "#  $   . #",
        "##  ##.  #",
        "#  $  .# #",
        "#@  #    #",
        "##########",
    ],
};

/// The vault: two rooms, a pillar block and a dead-end store room. Four crates.
const VAULT: SokoLevel = SokoLevel {
    slug: "sokoban-vault",
    title: "GameCraft Sokoban Vault",
    seed: 11,
    rows: &[
        "############",
        "#     #    #",
        "# $   #  . #",
        "#  #  $  . #",
        "## # ###   #",
        "#  $     ..#",
        "# @## $    #",
        "#   #  #####",
        "#      #____",
        "########____",
    ],
};

/// Time the solver gets per level (per strategy) when the forge builds a game.
const SOLVE_LIMIT: std::time::Duration = std::time::Duration::from_secs(60);

/// One level of the Sokoban pack: a name and its text map (same symbols as
/// [`SokoLevel`]).
pub struct PackLevel {
    /// Shown in the HUD and the level list.
    pub name: &'static str,
    /// The map.
    pub rows: &'static [&'static str],
    /// What the reference solution minimises: moves where the solver can prove
    /// that within the limit, pushes for the largest level.
    pub fewest: sim::Fewest,
}

/// The Sokoban level pack, ordered by the optimal push count (a fair proxy for
/// difficulty: 2, 7, 10, 10, 13, 15, 16, 23, 38, 64). All original designs; the
/// forge refuses the pack if any level is malformed or the solver cannot finish it.
pub const SOKO_PACK: [PackLevel; 10] = [
    PackLevel {
        name: "First Shift",
        rows: &[
            "#########",
            "#   .   #",
            "#   $   #",
            "#.$ @   #",
            "#   ##  #",
            "#########",
        ],
        fewest: sim::Fewest::Moves,
    },
    PackLevel {
        name: "Corner Office",
        rows: &[
            "_######__",
            "_#    #__",
            "##$## ###",
            "# .  .  #",
            "# $  #  #",
            "#   @####",
            "######___",
        ],
        fewest: sim::Fewest::Moves,
    },
    PackLevel {
        name: "Narrow Stair",
        rows: &[
            "__#####___",
            "###   #___",
            "#  $# ####",
            "#    .   #",
            "# $ #.## #",
            "#  @ $ . #",
            "##########",
        ],
        fewest: sim::Fewest::Moves,
    },
    PackLevel {
        name: "Pillar Hall",
        rows: &[
            "############",
            "#    ##    #",
            "# $  ..  $ #",
            "#  #    #  #",
            "#  # $$ #  #",
            "#  #    #  #",
            "#    ..    #",
            "#     @    #",
            "############",
        ],
        fewest: sim::Fewest::Moves,
    },
    PackLevel {
        name: "Loading Bay",
        rows: &[
            "##########",
            "#  #     #",
            "#  $  #  #",
            "## ## .. #",
            "#   $  # #",
            "# @ $  . #",
            "##########",
        ],
        fewest: sim::Fewest::Moves,
    },
    PackLevel {
        name: "Warehouse",
        rows: WAREHOUSE.rows,
        fewest: sim::Fewest::Moves,
    },
    PackLevel {
        name: "Twin Racks",
        rows: &[
            "###########",
            "#    #    #",
            "# $$ # .. #",
            "#    $    #",
            "###  #  ###",
            "__#  .  #__",
            "__#  @  #__",
            "__#######__",
        ],
        fewest: sim::Fewest::Moves,
    },
    PackLevel {
        name: "The Vault",
        rows: VAULT.rows,
        fewest: sim::Fewest::Moves,
    },
    PackLevel {
        name: "Switchback",
        rows: &[
            "#############",
            "#  @  #     #",
            "# $ $ # .   #",
            "#  #  #  #  #",
            "#  #     #. #",
            "## ### ### ##",
            "#   $   .   #",
            "#     #     #",
            "#############",
        ],
        fewest: sim::Fewest::Moves,
    },
    PackLevel {
        name: "Clearance",
        rows: &[
            "##############",
            "#      #     #",
            "# $$   #  .. #",
            "#   ##       #",
            "## ##  #     #",
            "#    $ ##  ###",
            "#  #   #  .  #",
            "# $#      .  #",
            "#    @   ##  #",
            "##############",
        ],
        fewest: sim::Fewest::Moves,
    },
];

/// A parsed level.
struct SokoMap {
    w: i32,
    h: i32,
    walls: Vec<(i32, i32)>,
    outside: Vec<(i32, i32)>,
    floor: Vec<(i32, i32)>,
    crates: Vec<(i32, i32)>,
    targets: Vec<(i32, i32)>,
    player: (i32, i32),
}

/// Parse and check a level: equal row widths, one player, as many crates as
/// targets, and floor that never touches the board edge or the outside.
fn parse_soko(rows: &[&str]) -> Result<SokoMap, String> {
    let w = rows.first().map_or(0, |r| r.len());
    if w == 0 || rows.iter().any(|r| r.len() != w) {
        return Err("sokoban map rows must be non-empty and of equal width".to_string());
    }
    let w = i32::try_from(w).map_err(|e| e.to_string())?;
    let h = i32::try_from(rows.len()).map_err(|e| e.to_string())?;
    let mut map = SokoMap {
        w,
        h,
        walls: Vec::new(),
        outside: Vec::new(),
        floor: Vec::new(),
        crates: Vec::new(),
        targets: Vec::new(),
        player: (-1, -1),
    };
    let mut players = 0;
    for (z, row) in (0..h).zip(rows.iter()) {
        for (x, ch) in (0..w).zip(row.chars()) {
            match ch {
                '#' => map.walls.push((x, z)),
                '_' => map.outside.push((x, z)),
                ' ' | '$' | '.' | '*' | '@' | '+' => {
                    map.floor.push((x, z));
                    if matches!(ch, '$' | '*') {
                        map.crates.push((x, z));
                    }
                    if matches!(ch, '.' | '*' | '+') {
                        map.targets.push((x, z));
                    }
                    if matches!(ch, '@' | '+') {
                        players += 1;
                        map.player = (x, z);
                    }
                }
                other => return Err(format!("unknown sokoban map character {other:?}")),
            }
        }
    }
    if players != 1 {
        return Err(format!(
            "sokoban map needs exactly one player, found {players}"
        ));
    }
    if map.crates.is_empty() || map.crates.len() != map.targets.len() {
        let (c, t) = (map.crates.len(), map.targets.len());
        return Err(format!("sokoban map has {c} crates and {t} targets"));
    }
    let leaks = map.floor.iter().any(|&(x, z)| {
        x == 0
            || z == 0
            || x == w - 1
            || z == h - 1
            || [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .any(|(dx, dz)| map.outside.contains(&(x + dx, z + dz)))
    });
    if leaks {
        return Err("sokoban map is not walled in".to_string());
    }
    Ok(map)
}

/// Walls that are not part of the outer shell: the architecture of the level.
fn inner_walls(map: &SokoMap) -> usize {
    map.walls
        .iter()
        .filter(|&&(x, z)| {
            x > 0
                && z > 0
                && x < map.w - 1
                && z < map.h - 1
                && [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .all(|(dx, dz)| !map.outside.contains(&(x + dx, z + dz)))
        })
        .count()
}

/// A shaded material: the sun and the walls' shadows only show on lit surfaces.
fn lit_material(forge: &mut Forge, id: &str, rgb: [f32; 3]) -> String {
    forge.sub.push((
        "StandardMaterial3D".to_string(),
        id.to_string(),
        vec![
            (
                "albedo_color".to_string(),
                format!("Color({}, {}, {}, 1)", rgb[0], rgb[1], rgb[2]),
            ),
            ("roughness".to_string(), "0.85".to_string()),
        ],
    ));
    id.to_string()
}

/// Lossless small int to float for coordinates.
fn small_f(n: i32) -> f32 {
    f32::from(i16::try_from(n).unwrap_or(0))
}

/// Floor tiles on every floor cell and solid wall blocks, sharing meshes and materials.
fn soko_room(forge: &mut Forge, root: gamecraft_core::NodeId, map: &SokoMap) -> Result<(), String> {
    // Floor: shared meshes and materials, one tile per floor cell only.
    let tile_mesh = forge.box_mesh("Tile", [1.0, 0.1, 1.0]);
    let tile_a = lit_material(forge, "TileA_lit", [0.58, 0.54, 0.46]);
    let tile_b = lit_material(forge, "TileB_lit", [0.51, 0.47, 0.40]);
    for &(x, z) in &map.floor {
        let id = forge
            .place(
                format!("Tile{x}_{z}").as_str(),
                "MeshInstance3D",
                Some(root),
                [small_f(x), -0.05, small_f(z)],
            )
            .map_err(|err| err.to_string())?;
        let material = if (x + z) % 2 == 0 { &tile_a } else { &tile_b };
        forge
            .set_prop(id, "mesh", Forge::sub_ref(tile_mesh.as_str()))
            .map_err(|err| err.to_string())?;
        forge
            .set_prop(id, "material_override", Forge::sub_ref(material.as_str()))
            .map_err(|err| err.to_string())?;
    }
    // Walls: solid, lint-clean bodies sharing one mesh, shape and material.
    let wall_mesh = forge.box_mesh("Wall", [1.0, 1.0, 1.0]);
    let wall_shape = forge.box_shape("Wall", [1.0, 1.0, 1.0]);
    let wall_mat = lit_material(forge, "Wall_lit", [0.40, 0.38, 0.42]);
    for (serial, &(x, z)) in map.walls.iter().enumerate() {
        let id = forge
            .place(
                format!("Wall{serial}").as_str(),
                "StaticBody3D",
                Some(root),
                [small_f(x), 0.5, small_f(z)],
            )
            .map_err(|err| err.to_string())?;
        forge
            .mesh_child("Mesh", id, wall_mesh.as_str(), wall_mat.as_str())
            .map_err(|err| err.to_string())?;
        forge
            .shape_child("Shape", id, wall_shape.as_str())
            .map_err(|err| err.to_string())?;
    }
    Ok(())
}

/// The Godot scene of one level: lit floor and walls, targets, crates, the walker
/// with the solver's plan as its demo.
fn soko_scene(map: &SokoMap, moves: &[(i32, i32)]) -> Result<Forge, String> {
    let mut forge = Forge::new();
    let root = forge
        .add_node("World", "Node3D", None)
        .map_err(|err| err.to_string())?;
    forge
        .set_prop(root, "script", Forge::ext_ref("1_runtime"))
        .map_err(|err| err.to_string())?;
    forge.ext_resource("Script", "res://scripts/gamecraft_runtime.gd", "1_runtime");
    forge.ext_resource("Script", "res://scripts/grid_walker.gd", "2_walker");
    forge
        .bg_color(root, 0.07, 0.08, 0.11)
        .map_err(|err| err.to_string())?;
    forge
        .sun(root, -0.95, 0.55, 1.15)
        .map_err(|err| err.to_string())?;
    // Three-quarter view from the south so walls read as walls, not squares.
    let span = small_f(map.w.max(map.h));
    let (cx, cz) = ((small_f(map.w) - 1.0) / 2.0, (small_f(map.h) - 1.0) / 2.0);
    let pitch = 0.98_f32;
    let dist = span * 0.85 + 2.0;
    forge
        .camera_look(
            "Camera3D",
            Some(root),
            [cx, dist * pitch.sin(), cz + dist * pitch.cos()],
            -pitch,
            50.0,
        )
        .map_err(|err| err.to_string())?;
    soko_room(&mut forge, root, map)?;
    for (index, &(x, z)) in map.targets.iter().enumerate() {
        target_pad(&mut forge, root, format!("Target{index}").as_str(), x, z)?;
    }
    // Crates: each its own material, so the walker can turn a crate gold on a target.
    let crate_mesh = forge.box_mesh("Crate", [0.86, 0.86, 0.86]);
    for (index, &(x, z)) in map.crates.iter().enumerate() {
        let name = format!("Crate{index}");
        let id = forge
            .place(
                name.as_str(),
                "Node3D",
                Some(root),
                [small_f(x), 0.45, small_f(z)],
            )
            .map_err(|err| err.to_string())?;
        let material = lit_material(
            &mut forge,
            format!("{name}_wood").as_str(),
            [0.62, 0.40, 0.20],
        );
        forge
            .mesh_child("Mesh", id, crate_mesh.as_str(), material.as_str())
            .map_err(|err| err.to_string())?;
    }
    let walker = walker_node(
        &mut forge,
        root,
        "soko",
        [small_f(map.player.0), 0.5, small_f(map.player.1)],
        map.w,
        map.h,
    )?;
    let plan = delta_codes(moves);
    forge
        .set_prop(
            walker,
            "autoplay_plan",
            gamecraft_core::PropertyValue::Raw(format!("[{plan}]")),
        )
        .map_err(|err| err.to_string())?;
    Ok(forge)
}

/// GIF frames, static glyphs (walls and targets) and the push count.
type SokoTrace = (Vec<Vec<Glyph>>, Vec<Glyph>, usize);

/// Replay the solver trace on the discrete model: GIF frames, wall and target
/// glyphs, and the push count. Refuses a trace that does not end solved.
fn soko_trace(map: &SokoMap, moves: &[(i32, i32)], slug: &str) -> Result<SokoTrace, String> {
    // Replay the solver trace on the discrete model for the GIF, counting pushes.
    let mut player = map.player;
    let mut crates = map.crates.clone();
    let mut frames: Vec<Vec<Glyph>> = vec![soko_frame(player, &crates)];
    let mut pushes = 0_usize;
    for step in moves {
        let stepped = (player.0 + step.0, player.1 + step.1);
        if let Some(slot) = crates.iter().position(|c| *c == stepped) {
            crates[slot] = (stepped.0 + step.0, stepped.1 + step.1);
            pushes += 1;
        }
        player = stepped;
        frames.push(soko_frame(player, &crates));
    }
    let mut solved = crates.clone();
    solved.sort_unstable();
    let mut goal = map.targets.clone();
    goal.sort_unstable();
    if solved != goal {
        return Err(format!("{slug}: solver trace does not end solved"));
    }
    let statics: Vec<Glyph> = map
        .walls
        .iter()
        .map(|&(x, z)| (x, z, 11, 1.0))
        .chain(map.targets.iter().map(|&(x, z)| (x, z, 12, 0.7)))
        .map(|(x, z, color, size)| Glyph {
            x: small_f(x),
            y: small_f(z),
            w: size,
            h: size,
            color,
            circle: false,
        })
        .collect();
    Ok((frames, statics, pushes))
}

/// Build one Sokoban level into a depot game.
fn build_soko(level: &SokoLevel) -> Result<GameParts, String> {
    let map = parse_soko(level.rows)?;
    let solved = sim::solve_sokoban_xsb(level.rows, sim::Fewest::Moves, SOLVE_LIMIT)
        .map_err(|e| format!("{}: {e}", level.slug))?;
    let moves = solved.moves;
    if moves.len() > 600 {
        let n = moves.len();
        return Err(format!(
            "{}: solution too long for the gate: {n}",
            level.slug
        ));
    }
    let forge = soko_scene(&map, moves.as_slice())?;
    let (frames, statics, pushes) = soko_trace(&map, moves.as_slice(), level.slug)?;
    let used = frames.len();
    let n = map.crates.len();
    let slug = level.slug;
    Ok(GameParts {
        slug,
        title: level.title,
        controls: "Arrows walk and push (one crate at a time, never pull). U undoes, R restarts.",
        win_text: "Every crate on a target; crates turn gold when they are home.",
        seed: level.seed,
        scene_text: export_scene(&forge, slug)?,
        scripts: vec![
            ("gamecraft_runtime.gd", crate::scripts::RUNTIME),
            ("grid_walker.gd", crate::scripts::WALKER),
        ],
        trace_json: format!(
            "{{\"game\":\"{slug}\",\"win\":true,\"frames\":{used},\"moves\":{},\"pushes\":{pushes}}}",
            moves.len()
        ),
        commands_json: commands_json(&forge),
        statics,
        frames,
        view: View {
            x: -1.0,
            y: -1.0,
            w: small_f(map.w) + 1.0,
            h: small_f(map.h) + 1.0,
        },
        readme_body: format!(
            "A hand-designed {}x{} level with {n} crates and {} interior wall blocks.\nBFS over (player, crates) proves it solvable; the shortest solution is\n{} moves and {pushes} pushes, and the GIF replays exactly that trace.\n",
            map.w,
            map.h,
            inner_walls(&map),
            moves.len()
        ),
        summary: format!("{slug}: solved in {} moves ({pushes} pushes), lint clean", moves.len()),
    })
}

/// Level shown in the depot GIF and thumbnail (index into [`SOKO_PACK`]).
const PACK_FEATURE: usize = 3;

/// One verified pack level: its parsed map and the optimal solution.
struct PackSolved {
    map: SokoMap,
    solution: sim::SokoSolution,
}

/// Solve and replay-check every pack level. The forge refuses the pack when any
/// level is malformed, unsolvable, or its solution does not replay to a solved board.
fn solve_pack() -> Result<Vec<PackSolved>, String> {
    let mut out = Vec::new();
    for level in &SOKO_PACK {
        let map = parse_soko(level.rows).map_err(|e| format!("{}: {e}", level.name))?;
        let solution = sim::solve_sokoban_xsb(level.rows, level.fewest, SOLVE_LIMIT)
            .map_err(|e| format!("{}: {e}", level.name))?;
        if solution.moves.len() > 1100 {
            let n = solution.moves.len();
            return Err(format!(
                "{}: {n} moves is too long for the gate",
                level.name
            ));
        }
        // Replays the moves on our own model and refuses a trace that ends unsolved.
        soko_trace(&map, solution.moves.as_slice(), level.name)?;
        out.push(PackSolved { map, solution });
    }
    Ok(out)
}

/// `PackedStringArray("a", "b")` for a scene file (pack strings hold no quotes).
fn packed_strings<I: IntoIterator<Item = String>>(items: I) -> PropertyValue {
    let body: Vec<String> = items.into_iter().map(|s| format!("\"{s}\"")).collect();
    PropertyValue::Raw(format!("PackedStringArray({})", body.join(", ")))
}

/// `PackedInt32Array(1, 2)` for a scene file.
fn packed_ints<I: IntoIterator<Item = usize>>(items: I) -> PropertyValue {
    let body: Vec<String> = items.into_iter().map(|n| n.to_string()).collect();
    PropertyValue::Raw(format!("PackedInt32Array({})", body.join(", ")))
}

/// The pack scene: environment, sun, a camera (re-framed per level by the script)
/// and the `Player` node carrying maps, names, pars and demo plans.
fn pack_scene(solved: &[PackSolved]) -> Result<Forge, String> {
    let mut forge = Forge::new();
    let root = forge
        .add_node("World", "Node3D", None)
        .map_err(|err| err.to_string())?;
    forge
        .set_prop(root, "script", Forge::ext_ref("1_runtime"))
        .map_err(|err| err.to_string())?;
    forge.ext_resource("Script", "res://scripts/gamecraft_runtime.gd", "1_runtime");
    forge.ext_resource("Script", "res://scripts/sokoban_pack.gd", "3_pack");
    forge
        .bg_color(root, 0.07, 0.08, 0.11)
        .map_err(|err| err.to_string())?;
    forge
        .sun(root, -0.95, 0.55, 1.15)
        .map_err(|err| err.to_string())?;
    // Placed for the first level; the script re-frames it for every level.
    let first = solved.first().map(|s| &s.map).ok_or("empty pack")?;
    let span = small_f(first.w.max(first.h));
    let (cx, cz) = (
        (small_f(first.w) - 1.0) / 2.0,
        (small_f(first.h) - 1.0) / 2.0,
    );
    let pitch = 0.98_f32;
    let dist = span * 0.85 + 2.0;
    forge
        .camera_look(
            "Camera3D",
            Some(root),
            [cx, dist * pitch.sin(), cz + dist * pitch.cos()],
            -pitch,
            50.0,
        )
        .map_err(|err| err.to_string())?;
    let pack = forge
        .place("Player", "Node3D", Some(root), [0.0, 0.0, 0.0])
        .map_err(|err| err.to_string())?;
    if let Some(node) = forge.graph.get_mut(pack) {
        node.unique_name = true;
    }
    let props = [
        ("script", Forge::ext_ref("3_pack")),
        (
            "levels",
            packed_strings(SOKO_PACK.iter().map(|l| l.rows.join("|"))),
        ),
        (
            "names",
            packed_strings(SOKO_PACK.iter().map(|l| l.name.to_string())),
        ),
        (
            "par_moves",
            packed_ints(solved.iter().map(|s| s.solution.moves.len())),
        ),
        (
            "par_pushes",
            packed_ints(solved.iter().map(|s| s.solution.pushes)),
        ),
        (
            "plans",
            packed_strings(
                solved
                    .iter()
                    .map(|s| delta_codes(s.solution.moves.as_slice()).replace(", ", "")),
            ),
        ),
    ];
    for (key, value) in props {
        forge
            .set_prop(pack, key, value)
            .map_err(|err| err.to_string())?;
    }
    Ok(forge)
}

/// The README table of levels with their pars.
fn pack_table(solved: &[PackSolved]) -> String {
    use std::fmt::Write as _;
    let mut table = String::from(
        "| # | Level | Size | Crates | Par moves | Par pushes | Optimal for |\n|---|---|---|---|---|---|---|\n",
    );
    for (i, (level, s)) in SOKO_PACK.iter().zip(solved).enumerate() {
        let fewest = match s.solution.fewest {
            sim::Fewest::Moves => "moves",
            sim::Fewest::Pushes => "pushes",
        };
        let _ = writeln!(
            table,
            "| {} | {} | {}x{} | {} | {} | {} | {fewest} |",
            i + 1,
            level.name,
            s.map.w,
            s.map.h,
            s.map.crates.len(),
            s.solution.moves.len(),
            s.solution.pushes,
        );
    }
    table
}

/// Build the sokoban depot game: the whole level pack in one scene. The level
/// geometry is built by `sokoban_pack.gd` from the text maps; the scene carries
/// the maps, the names, the par of each level and its optimal solution as demo.
///
/// # Errors
///
/// Returns a message when a level is malformed or unsolvable, or a node is invalid.
pub fn build_sokoban_pack() -> Result<GameParts, String> {
    let solved = solve_pack()?;
    let forge = pack_scene(&solved)?;
    let feature = solved.get(PACK_FEATURE).ok_or("feature level missing")?;
    let feature_name = SOKO_PACK.get(PACK_FEATURE).map_or("", |l| l.name);
    let (frames, statics, _) = soko_trace(
        &feature.map,
        feature.solution.moves.as_slice(),
        feature_name,
    )?;
    let used = frames.len();
    let total_moves: usize = solved.iter().map(|s| s.solution.moves.len()).sum();
    let total_pushes: usize = solved.iter().map(|s| s.solution.pushes).sum();
    let table = pack_table(&solved);
    let n = SOKO_PACK.len();
    Ok(GameParts {
        slug: "sokoban",
        title: "GameCraft Sokoban",
        controls: "Arrows walk and push (one crate at a time, never pull). U undo, R restart, N / P next or previous unlocked level, Enter after a solve. Pad: X undo, Y restart, LB / RB levels.",
        win_text: "Every crate on a target in all ten levels; solving a level unlocks the next, and your best moves and pushes are kept.",
        seed: 10,
        scene_text: export_scene(&forge, "sokoban")?,
        scripts: vec![
            ("gamecraft_runtime.gd", crate::scripts::RUNTIME),
            ("sokoban_pack.gd", crate::scripts::SOKO_PACK),
        ],
        trace_json: format!(
            "{{\"game\":\"sokoban\",\"win\":true,\"levels\":{n},\"frames\":{used},\"moves\":{total_moves},\"pushes\":{total_pushes}}}"
        ),
        commands_json: commands_json(&forge),
        statics,
        frames,
        view: View {
            x: -1.0,
            y: -1.0,
            w: small_f(feature.map.w) + 1.0,
            h: small_f(feature.map.h) + 1.0,
        },
        readme_body: format!(
            "A pack of {n} original levels, easiest first. Every level is solved at forge time\nby the `soukoban` crate (A* with deadlock detection); the solution is optimal for\nthe column below, replay-checked on our own model, and baked in as the level's\npar and its demo. The GIF shows level {} ({feature_name}).\n\n{table}",
            PACK_FEATURE + 1
        ),
        summary: format!(
            "sokoban: {n} levels solved optimally ({total_moves} moves, {total_pushes} pushes in all), lint clean"
        ),
    })
}

/// Build the sokoban-vault depot game (four crates, two rooms).
///
/// # Errors
///
/// Returns a message when the level is malformed or unsolvable, or a node is invalid.
pub fn build_sokoban_9x9() -> Result<GameParts, String> {
    build_soko(&VAULT)
}

/// One GIF frame: player plus crates.
fn soko_frame(player: (i32, i32), crates: &[(i32, i32)]) -> Vec<Glyph> {
    let mut out = vec![Glyph {
        x: cell_f(player.0),
        y: cell_f(player.1),
        w: 0.6,
        h: 0.8,
        color: 2,
        circle: false,
    }];
    for cell in crates {
        out.push(Glyph {
            x: cell_f(cell.0),
            y: cell_f(cell.1),
            w: 0.9,
            h: 0.9,
            color: 0,
            circle: false,
        });
    }
    out
}

// ---------------------------------------------------------------------------
// Talk + inventory + door
// ---------------------------------------------------------------------------

const TALK_LINES: [&str; 3] = [
    "Traveler! The door east eats keys.",
    "I dropped mine by the old well. Shame.",
    "Here, take my spare. The door will listen now.",
];

/// Talk-scene: NPC, key, door, triggers on a 5x5 board.
///
/// # Errors
///
/// Returns the bus error when a node cannot be placed.
fn talk_scene(route: &[(i32, i32)]) -> Result<Forge, String> {
    let mut forge = Forge::new();
    let root = forge
        .add_node("World", "Node3D", None)
        .map_err(|err| err.to_string())?;
    forge
        .set_prop(root, "script", Forge::ext_ref("1_runtime"))
        .map_err(|err| err.to_string())?;
    forge
        .set_prop(root, "needs_key", PropertyValue::Bool(true))
        .map_err(|err| err.to_string())?;
    let mut dialogue = "Array[String]([".to_string();
    dialogue.push_str(
        TALK_LINES
            .map(|line| format!("\"{line}\""))
            .join(", ")
            .as_str(),
    );
    dialogue.push_str("])");
    forge
        .set_prop(root, "dialogue", PropertyValue::Raw(dialogue))
        .map_err(|err| err.to_string())?;
    forge.ext_resource("Script", "res://scripts/gamecraft_runtime.gd", "1_runtime");
    forge.ext_resource("Script", "res://scripts/grid_walker.gd", "2_walker");
    forge
        .top_camera("Camera3D", Some(root), [3.0, 3.0], 14.0)
        .map_err(|err| err.to_string())?;
    board_base(
        &mut forge,
        root,
        5,
        5,
        [0.16, 0.2, 0.18],
        [0.12, 0.16, 0.14],
    )?;
    let talk_walker = walker_node(&mut forge, root, "talk", [0.0, 0.5, 0.0], 5, 5)?;
    // The route lists cells after the start, so prepend the origin or the
    // first move is silently dropped by the windows(2) pairing.
    let mut full_route: Vec<(i32, i32)> = vec![(0, 0)];
    full_route.extend_from_slice(route);
    let talk_plan = plan_codes(full_route.as_slice());
    forge
        .set_prop(
            talk_walker,
            "autoplay",
            gamecraft_core::PropertyValue::Bool(true),
        )
        .map_err(|err| err.to_string())?;
    forge
        .set_prop(
            talk_walker,
            "autoplay_plan",
            gamecraft_core::PropertyValue::Raw(format!("[{talk_plan}]")),
        )
        .map_err(|err| err.to_string())?;
    forge
        .deco_box(
            "NPC",
            Some(root),
            [3.0, 0.5, 3.0],
            [0.8, 1.0, 0.8],
            1.0,
            0.59,
            0.78,
        )
        .map_err(|err| err.to_string())?;
    forge
        .area_trigger("NPCTalk", Some(root), [3.0, 0.5, 3.0], [1.2, 2.0, 1.2])
        .map_err(|err| err.to_string())?;
    forge.connect("body_entered", "NPCTalk", ".", "_on_talk");
    forge
        .deco_box(
            "Key",
            Some(root),
            [3.0, 0.3, 4.0],
            [0.4, 0.2, 0.4],
            1.0,
            0.8,
            0.24,
        )
        .map_err(|err| err.to_string())?;
    forge
        .deco_box(
            "Door",
            Some(root),
            [4.0, 1.0, 4.0],
            [1.0, 2.0, 0.4],
            0.55,
            0.36,
            0.18,
        )
        .map_err(|err| err.to_string())?;
    forge
        .area_trigger("DoorIn", Some(root), [4.0, 0.5, 4.0], [1.2, 2.0, 1.2])
        .map_err(|err| err.to_string())?;
    forge.connect("body_entered", "DoorIn", ".", "_on_door");
    Ok(forge)
}

/// Scripted visit: walk to the NPC, bump it `visits` times in-out, then the door.
/// `visits = 3` reproduces the original hand-written 12-cell route exactly.
fn talk_route(visits: usize) -> Vec<(i32, i32)> {
    let mut route: Vec<(i32, i32)> = vec![(1, 0), (2, 0), (3, 0), (3, 1), (3, 2), (3, 3)];
    for _ in 1..visits {
        route.push((3, 2));
        route.push((3, 3));
    }
    route.push((4, 3));
    route.push((4, 4));
    route
}

/// Talk & key with a caller-supplied required number of NPC talks.
///
/// # Errors
///
/// Returns a message when the trace never unlocks the door.
pub fn build_talk_with(visits: usize, slug: &str, title: &str) -> Result<GameParts, String> {
    let route = talk_route(visits);
    let forge = talk_scene(route.as_slice())?;
    let mut talks = 0_usize;
    let mut has_key = false;
    let mut won = false;
    for cell in &route {
        if *cell == (3, 3) {
            talks += 1;
            if talks >= visits {
                has_key = true;
            }
        }
        if *cell == (4, 4) && has_key {
            won = true;
        }
    }
    if !won {
        return Err("talk trace never unlocked the door".to_string());
    }
    let frames = path_frames(&route, 2);
    let used = frames.len();
    Ok(GameParts {
        slug: Box::leak(slug.to_string().into_boxed_str()),
        title: Box::leak(title.to_string().into_boxed_str()),
        controls: "Arrows walk. Bump the NPC 3 times, then take the door.",
        win_text: Box::leak(format!("Talk to the keeper {visits} times, then open the door.").into_boxed_str()),
        seed: 11,
        scene_text: export_scene(&forge, slug)?,
        scripts: vec![
            ("gamecraft_runtime.gd", crate::scripts::RUNTIME),
            ("grid_walker.gd", crate::scripts::WALKER),
        ],
        trace_json: format!(
            "{{\"game\":\"{slug}\",\"win\":true,\"frames\":{used},\"talks\":{visits},\"route\":\"npc xN then door\"}}"
        ),
        commands_json: commands_json(&forge),
        statics: vec![],
        frames,
        view: View { x: -1.0, y: -1.0, w: 6.0, h: 6.0 },
        readme_body: "Talk -> key -> door state machine on the root script.\nDialogue and the key requirement are scene data, not code.\n".to_string(),
        summary: format!("{slug}: door opened in {used} frames, lint clean"),
    })
}

// ---------------------------------------------------------------------------
// Chessboard knight
// ---------------------------------------------------------------------------

/// All knight deltas, fixed order so generation is reproducible.
const KNIGHT_DELTAS: [(i32, i32); 8] = [
    (1, 2),
    (2, 1),
    (2, -1),
    (1, -2),
    (-1, -2),
    (-2, -1),
    (-2, 1),
    (-1, 2),
];

/// Seeded knight walk from (0,0) that never revisits a cell.
fn knight_walk(board: i32, hops: usize, seed: u64) -> Option<Vec<(i32, i32)>> {
    let mut at = (0_i32, 0_i32);
    let mut visited: Vec<(i32, i32)> = vec![(0, 0)];
    let mut moves: Vec<(i32, i32)> = Vec::new();
    let mut state = seed | 1;
    for _ in 0..hops {
        let options: Vec<(i32, i32)> = KNIGHT_DELTAS
            .iter()
            .map(|(dx, dy)| (at.0 + dx, at.1 + dy))
            .filter(|cell| {
                cell.0 >= 0
                    && cell.1 >= 0
                    && cell.0 < board
                    && cell.1 < board
                    && !visited.contains(cell)
            })
            .collect();
        if options.is_empty() {
            return None;
        }
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let bound = u64::try_from(options.len()).unwrap_or(1);
        let pick = usize::try_from((state >> 33) % bound).unwrap_or(0);
        let next = *options.get(pick)?;
        moves.push((next.0 - at.0, next.1 - at.1));
        visited.push(next);
        at = next;
    }
    Some(moves)
}

/// Target cells are the walk's landings, so a generated tour cannot miss one.
fn landings(moves: &[(i32, i32)], board: i32) -> Result<Vec<(i32, i32)>, String> {
    let mut at = (0_i32, 0_i32);
    let mut out: Vec<(i32, i32)> = Vec::with_capacity(moves.len());
    for step in moves {
        let dx = step.0.abs();
        let dy = step.1.abs();
        let legal = (dx == 1 && dy == 2) || (dx == 2 && dy == 1);
        at = (at.0 + step.0, at.1 + step.1);
        if !legal || at.0 < 0 || at.1 < 0 || at.0 >= board || at.1 >= board {
            return Err(format!("illegal knight hop at {at:?}"));
        }
        out.push(at);
    }
    Ok(out)
}

/// Build the chess-knight depot game.
///
/// # Errors
///
/// Returns a message when the trace fails verification or a node is invalid.
pub fn build_chess() -> Result<GameParts, String> {
    build_chess_impl(
        5,
        &[(1, 2), (1, 2), (2, -1), (-1, -2)],
        "chessboard-move",
        "Knight Tour",
        12,
    )
}

/// Chess with a caller-supplied board size, hop count, seed and name.
///
/// # Errors
///
/// Returns a message when no legal knight walk exists for the parameters.
pub fn build_chess_with(
    board: i32,
    hops: usize,
    seed: u64,
    slug: &str,
    title: &str,
) -> Result<GameParts, String> {
    let moves = knight_walk(board, hops, seed)
        .ok_or_else(|| format!("no legal knight walk of {hops} hops on a {board}x{board} board"))?;
    build_chess_impl(
        board,
        moves.as_slice(),
        slug,
        title,
        u32::try_from(seed).unwrap_or(12),
    )
}

/// Shared chess builder.
#[allow(clippy::cast_precision_loss, clippy::too_many_lines)]
fn build_chess_impl(
    board: i32,
    moves: &[(i32, i32)],
    slug: &str,
    title: &str,
    seed: u32,
) -> Result<GameParts, String> {
    let targets = landings(moves, board)?;
    let span_half = board as f32 / 2.0 + 0.5;
    let span_distance = board as f32 * 14.0 / 5.0;
    let mut forge = Forge::new();
    let root = forge
        .add_node("World", "Node3D", None)
        .map_err(|err| err.to_string())?;
    forge
        .set_prop(root, "script", Forge::ext_ref("1_runtime"))
        .map_err(|err| err.to_string())?;
    forge.ext_resource("Script", "res://scripts/gamecraft_runtime.gd", "1_runtime");
    forge.ext_resource("Script", "res://scripts/grid_walker.gd", "2_walker");
    forge
        .top_camera(
            "Camera3D",
            Some(root),
            [span_half, span_half],
            span_distance,
        )
        .map_err(|err| err.to_string())?;
    board_base(
        &mut forge,
        root,
        board,
        board,
        [0.75, 0.7, 0.62],
        [0.2, 0.22, 0.3],
    )?;
    let knight = walker_node(&mut forge, root, "chess", [0.0, 0.5, 0.0], board, board)?;
    let knight_plan = knight_codes(moves);
    forge
        .set_prop(
            knight,
            "autoplay",
            gamecraft_core::PropertyValue::Bool(true),
        )
        .map_err(|err| err.to_string())?;
    forge
        .set_prop(
            knight,
            "autoplay_plan",
            gamecraft_core::PropertyValue::Raw(format!("[{knight_plan}]")),
        )
        .map_err(|err| err.to_string())?;
    forge
        .deco_box(
            "Cursor",
            Some(knight),
            [0.0, -0.35, 0.0],
            [0.9, 0.1, 0.9],
            1.0,
            0.74,
            0.38,
        )
        .map_err(|err| err.to_string())?;
    for (index, target) in targets.iter().enumerate() {
        target_pad(
            &mut forge,
            root,
            format!("Target{index}").as_str(),
            target.0,
            target.1,
        )?;
    }
    // Frames: cursor glides to each hop are skipped; landings + holds.
    let mut at = (0_i32, 0_i32);
    let mut frames: Vec<Vec<Glyph>> = vec![vec![Glyph {
        x: 0.0,
        y: 0.0,
        w: 0.6,
        h: 0.8,
        color: 2,
        circle: false,
    }]];
    for step in moves {
        at = (at.0 + step.0, at.1 + step.1);
        for _ in 0..8 {
            frames.push(vec![Glyph {
                x: cell_f(at.0),
                y: cell_f(at.1),
                w: 0.6,
                h: 0.8,
                color: 2,
                circle: false,
            }]);
        }
    }
    let used = frames.len();
    Ok(GameParts {
        slug: Box::leak(slug.to_string().into_boxed_str()),
        title: Box::leak(title.to_string().into_boxed_str()),
        controls: "Arrows move the cursor, Space jumps the knight there.",
        win_text: Box::leak(format!("Land the knight on all {} targets, legally.", targets.len()).into_boxed_str()),
        seed,
        scene_text: export_scene(&forge, slug)?,
        scripts: vec![
            ("gamecraft_runtime.gd", crate::scripts::RUNTIME),
            ("grid_walker.gd", crate::scripts::WALKER),
        ],
        trace_json: format!(
            "{{\"game\":\"chessboard-move\",\"win\":true,\"frames\":{used},\"hops\":4,\"rule\":\"knight only\"}}"
        ),
        commands_json: commands_json(&forge),
        statics: vec![],
        frames,
        view: View { x: -1.0, y: -1.0, w: 6.0, h: 6.0 },
        readme_body: "Cursor/accept split: arrows aim, Space commits - and only\nknight moves land. The trace is verified hop by hop.\n".to_string(),
        summary: format!("{slug}: {} legal hops in {used} frames, lint clean", moves.len()),
    })
}

#[cfg(test)]
mod soko_tests {
    use super::*;

    #[test]
    fn levels_parse_and_have_real_architecture() {
        for level in [&WAREHOUSE, &VAULT] {
            let map = parse_soko(level.rows);
            assert!(map.is_ok(), "{}: {:?}", level.slug, map.err());
            if let Ok(map) = map {
                assert!(map.w >= 10 && map.h >= 8, "{} is too small", level.slug);
                assert!(
                    inner_walls(&map) >= 6,
                    "{} has no interior walls",
                    level.slug
                );
                assert!(map.crates.len() >= 3, "{} has too few crates", level.slug);
            }
        }
    }

    #[test]
    fn malformed_levels_are_refused() {
        assert!(
            parse_soko(&["#####", "#@$.", "#####"]).is_err(),
            "ragged rows"
        );
        assert!(
            parse_soko(&["#####", "#@$ #", "#####"]).is_err(),
            "no target"
        );
        assert!(
            parse_soko(&["#####", " @$. ", "#####"]).is_err(),
            "open sides"
        );
        assert!(
            parse_soko(&["#####", "#$$.#", "#####"]).is_err(),
            "no player"
        );
    }

    #[test]
    fn vault_builds_and_its_trace_ends_solved() {
        let built = build_sokoban_9x9();
        assert!(built.is_ok(), "{:?}", built.err());
    }

    #[test]
    fn pack_levels_parse_have_walls_and_unique_names() {
        let mut names = std::collections::HashSet::new();
        for level in &SOKO_PACK {
            assert!(names.insert(level.name), "{} appears twice", level.name);
            let map = parse_soko(level.rows);
            assert!(map.is_ok(), "{}: {:?}", level.name, map.err());
            if let Ok(map) = map {
                assert!(inner_walls(&map) >= 2, "{} has no inner walls", level.name);
            }
        }
    }

    #[test]
    #[ignore = "prints the pack's solver results; run with --release --ignored --nocapture"]
    fn probe_pack() {
        for level in &SOKO_PACK {
            let parsed =
                parse_soko(level.rows).map(|m| (m.w, m.h, m.crates.len(), inner_walls(&m)));
            let t0 = std::time::Instant::now();
            let solved = sim::solve_sokoban_xsb(level.rows, sim::Fewest::Moves, SOLVE_LIMIT);
            let summary = solved.map(|s| (s.moves.len(), s.pushes, s.fewest));
            println!(
                "{:14} {:?} {:?} {:?}",
                level.name,
                parsed,
                summary,
                t0.elapsed()
            );
        }
    }
}
