//! Scenery for the toy railway (feature `render`): the landscape mesh, trees, a
//! village with a church, the road and its stone bridge, a vineyard on the hill, fields,
//! and cars on the road.
//!
//! Everything is generated from the layout and a fixed seed, so every run builds the
//! same table. The shapes of trees, houses and the bridge are made in `scenery_mesh.rs`
//! and their places in `scenery_plan.rs`, both without a renderer; this file turns them
//! into Bevy meshes and adds the simpler props.

use crate::railway::Clockwork;
use crate::road::{ROAD_HALF, SHOULDER, STREET_Z};
use crate::scenery_mesh::{
    church, fi, house, road_surface, stone_bridge, tree, vine, HouseMesh, HouseSpec, Lcg, MeshData,
    Species,
};
use crate::scenery_plan::{
    lots, road_sections, side_street_sections, trees, Lot, TreeSite, CASTLE, CHURCH, PASTURE, TINTS,
};
use crate::terrain::{
    roll, water_distance, Terrain, BRIDGE_X, LINE_Z_LOWER, TABLE_X, TABLE_Z, VILLAGE, WATER_Y,
};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// Grid spacing of the landscape mesh, metres.
const STEP: f32 = 2.0;
/// Picks yellow plaster and a red-brown roof from the house palette.
const STATION_SEED: u32 = 19;

fn mat(color: Color, rough: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: color,
        perceptual_roughness: rough,
        ..default()
    }
}

fn lin(c: Vec3) -> [f32; 4] {
    let l = Color::srgb(c.x, c.y, c.z).to_linear();
    [l.red, l.green, l.blue, 1.0]
}

/// Hand plain vertex data to the renderer.
fn to_mesh(data: MeshData) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, data.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, data.normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, data.colors)
    .with_inserted_indices(Indices::U32(data.indices))
}

/// What grows and stands where; made once, used by the ground colours and the spawners.
pub struct Plan {
    lots: Vec<Lot>,
    trees: Vec<TreeSite>,
}

impl Plan {
    /// Lay out houses and trees on the shaped landscape.
    #[must_use]
    pub fn new(terrain: &Terrain) -> Self {
        let lots = lots(terrain);
        let trees = trees(terrain, &lots);
        Self { lots, trees }
    }
}

/// How deep in the woods each grid point lies, 0 to 1: forest floor is darker than
/// meadow, and a crown shades the grass around its trunk.
fn forest_floor(trees: &[TreeSite], nx: usize, nz: usize) -> Vec<f32> {
    let mut shade = vec![0.0_f32; nx * nz];
    for t in trees {
        let reach = t.reach() * 1.7 + 0.8;
        for iz in 0..nz {
            let dz = -TABLE_Z + STEP * fi(iz) - t.at.z;
            if dz.abs() > reach {
                continue;
            }
            for ix in 0..nx {
                let d = (-TABLE_X + STEP * fi(ix) - t.at.x).hypot(dz);
                if let Some(s) = shade.get_mut(iz * nx + ix) {
                    *s = (*s + 0.75 * (1.0 - d / reach).max(0.0)).min(1.0);
                }
            }
        }
    }
    shade
}

/// Colour of the ground: meadow tones, patchwork fields away from the line, rock on
/// steep slopes.
fn ground_color(x: f32, z: f32, height: f32, steep: f32, floor: f32) -> [f32; 4] {
    let wave = roll(x * 1.7 + 13.0, z * 1.3 - 7.0);
    // Fine mottling, so a meadow is not one flat green.
    let grain = 0.5 * (x * 1.9 + (z * 1.3).sin() * 2.0).sin() * (z * 2.3 + x * 0.6).cos();
    let mut col = Vec3::new(0.30, 0.44, 0.20)
        + Vec3::new(0.04, 0.045, 0.01) * wave
        + Vec3::new(0.035, 0.03, 0.012) * grain;
    if height > 5.5 {
        col = col.lerp(Vec3::new(0.36, 0.48, 0.22), 0.5);
    }
    let fields = (x.abs() > 152.0 || z < -98.0) && steep < 0.35;
    if fields {
        let wa = (x * 0.027 + z * 0.006).sin();
        let wb = (z * 0.033 - x * 0.007 + 1.0).sin();
        let furrow = 0.04 * (x * 1.3 + z * 0.2).sin();
        let field = match (wa > 0.0, wb > 0.0) {
            (true, true) => Vec3::new(0.78, 0.66, 0.30),
            (true, false) => Vec3::new(0.42, 0.29, 0.18),
            (false, true) => Vec3::new(0.40, 0.56, 0.24),
            (false, false) => Vec3::new(0.82, 0.76, 0.22),
        };
        col = field + Vec3::splat(furrow);
    }
    let in_village = x > VILLAGE.0 && x < VILLAGE.1 && z > VILLAGE.2 && z < VILLAGE.3;
    if in_village {
        col = col.lerp(Vec3::new(0.38, 0.52, 0.27), 0.5);
    }
    // Reeds and wet earth along the banks, forest floor under the crowns.
    let bank = (1.0 - (water_distance(x, z) - 1.5).max(0.0) / 3.0).clamp(0.0, 1.0);
    col = col.lerp(Vec3::new(0.36, 0.36, 0.22), bank * 0.75);
    col = col.lerp(Vec3::new(0.17, 0.23, 0.11), floor * 0.72);
    let rock = ((steep - 0.45) / 0.35).clamp(0.0, 1.0);
    lin(col.lerp(Vec3::new(0.47, 0.44, 0.40), rock))
}

/// The landscape as one mesh with per-vertex colour.
#[must_use]
pub fn terrain_mesh(t: &Terrain, plan: &Plan) -> Mesh {
    let mut nx = 0_usize;
    while -TABLE_X + STEP * fi(nx) <= TABLE_X + 1e-3 {
        nx += 1;
    }
    let mut nz = 0_usize;
    while -TABLE_Z + STEP * fi(nz) <= TABLE_Z + 1e-3 {
        nz += 1;
    }
    let at = |ix: usize, iz: usize| (-TABLE_X + STEP * fi(ix), -TABLE_Z + STEP * fi(iz));
    let mut heights = Vec::with_capacity(nx * nz);
    for iz in 0..nz {
        for ix in 0..nx {
            let (x, z) = at(ix, iz);
            heights.push(t.height(x, z));
        }
    }
    let height_at = |ix: usize, iz: usize| {
        heights
            .get(iz.min(nz - 1) * nx + ix.min(nx - 1))
            .copied()
            .unwrap_or(0.0)
    };
    let floor = forest_floor(&plan.trees, nx, nz);
    let mut positions = Vec::with_capacity(nx * nz);
    let mut normals = Vec::with_capacity(nx * nz);
    let mut colors = Vec::with_capacity(nx * nz);
    for iz in 0..nz {
        for ix in 0..nx {
            let (x, z) = at(ix, iz);
            let height = height_at(ix, iz);
            let dx = height_at(ix + 1, iz) - height_at(ix.saturating_sub(1), iz);
            let dz = height_at(ix, iz + 1) - height_at(ix, iz.saturating_sub(1));
            let normal = Vec3::new(-dx, 2.0 * STEP, -dz).normalize_or_zero();
            positions.push([x, height, z]);
            normals.push(normal.to_array());
            let floor = floor.get(iz * nx + ix).copied().unwrap_or(0.0);
            colors.push(ground_color(x, z, height, 1.0 - normal.y, floor));
        }
    }
    let mut indices = Vec::with_capacity((nx - 1) * (nz - 1) * 6);
    let id = |ix: usize, iz: usize| u32::try_from(iz * nx + ix).unwrap_or(0);
    for iz in 0..nz - 1 {
        for ix in 0..nx - 1 {
            let (i00, i10, i01, i11) = (
                id(ix, iz),
                id(ix + 1, iz),
                id(ix, iz + 1),
                id(ix + 1, iz + 1),
            );
            indices.extend_from_slice(&[i00, i01, i10, i10, i01, i11]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}

/// A unit gable roof: base 1 x 1 (x along the ridge, z across), height 1, flat-shaded.
#[must_use]
pub fn gable_mesh() -> Mesh {
    let (l, r, f, b) = (-0.5_f32, 0.5_f32, -0.5_f32, 0.5_f32);
    let top_f = [l, 1.0, 0.0];
    let top_r = [r, 1.0, 0.0];
    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut nor: Vec<[f32; 3]> = Vec::new();
    // Counter-clockwise seen from outside, so the faces survive back-face culling.
    let mut quad = |p: [[f32; 3]; 4], n: Vec3| {
        for k in [0, 2, 1, 0, 3, 2] {
            pos.push(p[k]);
            nor.push(n.to_array());
        }
    };
    // Front slope (towards -z) and back slope.
    quad(
        [[l, 0.0, f], [r, 0.0, f], top_r, top_f],
        Vec3::new(0.0, 0.5, -1.0).normalize(),
    );
    quad(
        [[r, 0.0, b], [l, 0.0, b], top_f, top_r],
        Vec3::new(0.0, 0.5, 1.0).normalize(),
    );
    // Gable ends.
    for (x, nx) in [(l, -1.0_f32), (r, 1.0)] {
        let tri = if nx < 0.0 {
            [[x, 0.0, f], [x, 0.0, b], [x, 1.0, 0.0]]
        } else {
            [[x, 0.0, b], [x, 0.0, f], [x, 1.0, 0.0]]
        };
        for p in tri {
            pos.push(p);
            nor.push([nx, 0.0, 0.0]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
}

/// The light a street lamp throws on the road; dark by day.
#[derive(Component, Debug, Clone, Copy)]
pub struct StreetGlow;

/// Shared handles for the scenery.
pub struct Kit {
    /// Lit at night.
    pub windows: Handle<StandardMaterial>,
    /// Street lamps and car headlights, lit at night.
    pub lamps: Handle<StandardMaterial>,
    /// Tail lights.
    pub tail: Handle<StandardMaterial>,
}

/// Trees, village, road, bridges, vineyard and cars.
pub fn spawn_scenery(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    terrain: &Terrain,
    plan: &Plan,
    kit: &Kit,
) {
    spawn_trees(commands, meshes, materials, &plan.trees);
    spawn_houses(commands, meshes, materials, terrain, &plan.lots, kit);
    spawn_village(commands, meshes, materials, terrain, kit);
    spawn_road(commands, meshes, materials, terrain);
    spawn_vineyard(commands, meshes, materials, terrain);
    spawn_cars(commands, meshes, materials, terrain, kit);
    spawn_water(commands, meshes, materials);
    spawn_bridge(commands, meshes, materials);
    spawn_castle(commands, meshes, materials, terrain);
    spawn_pasture(commands, meshes, materials, terrain);
}

/// One water plane under the whole table: the land hides it except where the river
/// and the lake are carved.
fn spawn_water(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(2.0 * TABLE_X, 0.05, 2.0 * TABLE_Z))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.10, 0.27, 0.30),
            perceptual_roughness: 0.05,
            reflectance: 0.9,
            ..default()
        })),
        Transform::from_xyz(0.0, WATER_Y, 0.0),
    ));
}

/// Plate-girder bridge where the lower line crosses the river, on stone abutments.
fn spawn_bridge(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let steel = materials.add(mat(Color::srgb(0.22, 0.28, 0.25), 0.55));
    let stone = materials.add(mat(Color::srgb(0.55, 0.52, 0.47), 0.95));
    let span = 15.0;
    let z = LINE_Z_LOWER;
    for side in [-1.0_f32, 1.0] {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(span, 1.7, 0.35))),
            MeshMaterial3d(steel.clone()),
            Transform::from_xyz(BRIDGE_X, 0.25, z + side * 2.05),
        ));
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(3.0, 3.6, 7.0))),
            MeshMaterial3d(stone.clone()),
            Transform::from_xyz(BRIDGE_X + side * (span / 2.0 + 1.0), -1.6, z),
        ));
    }
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(span, 0.5, 4.4))),
        MeshMaterial3d(steel.clone()),
        Transform::from_xyz(BRIDGE_X, -0.25, z),
    ));
    // Stiffeners along the girders.
    let rib = meshes.add(Cuboid::new(0.15, 1.6, 0.5));
    let mut x = BRIDGE_X - span / 2.0 + 1.0;
    while x < BRIDGE_X + span / 2.0 {
        for side in [-1.0_f32, 1.0] {
            commands.spawn((
                Mesh3d(rib.clone()),
                MeshMaterial3d(steel.clone()),
                Transform::from_xyz(x, 0.25, z + side * 2.3),
            ));
        }
        x += 1.6;
    }
}

/// A ruined castle: a keep, broken corner towers, walls with gaps.
fn spawn_castle(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    terrain: &Terrain,
) {
    let stone = materials.add(mat(Color::srgb(0.62, 0.59, 0.52), 0.95));
    let dark = materials.add(mat(Color::srgb(0.12, 0.11, 0.10), 0.9));
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let tower = meshes.add(Cylinder::new(1.0, 1.0));
    let (cx, cz) = CASTLE;
    let base = terrain.height(cx, cz) - 0.6;
    let (hw, hd) = (10.0_f32, 7.0_f32);
    let block = |commands: &mut Commands,
                 m: &Handle<Mesh>,
                 mt: &Handle<StandardMaterial>,
                 at: Vec3,
                 size: Vec3| {
        commands.spawn((
            Mesh3d(m.clone()),
            MeshMaterial3d(mt.clone()),
            Transform::from_translation(at).with_scale(size),
        ));
    };
    // Walls, each with a ruined gap: (centre x, centre z, length, along x).
    for (wx, wz, len, along_x, height) in [
        (cx - 3.0, cz - hd, 2.0 * hw - 8.0, true, 5.0),
        (cx + 2.0, cz + hd, 2.0 * hw - 6.0, true, 3.2),
        (cx - hw, cz, 2.0 * hd, false, 4.4),
        (cx + hw, cz + 1.5, 2.0 * hd - 5.0, false, 3.6),
    ] {
        let size = if along_x {
            Vec3::new(len, height, 1.2)
        } else {
            Vec3::new(1.2, height, len)
        };
        block(
            commands,
            &cube,
            &stone,
            Vec3::new(wx, base + height / 2.0, wz),
            size,
        );
    }
    for (k, (tx, tz)) in [(-hw, -hd), (hw, -hd), (-hw, hd), (hw, hd)]
        .iter()
        .enumerate()
    {
        let height = [10.0_f32, 6.5, 8.5, 4.0].get(k).copied().unwrap_or(6.0);
        block(
            commands,
            &tower,
            &stone,
            Vec3::new(cx + tx, base + height / 2.0, cz + tz),
            Vec3::new(2.4, height, 2.4),
        );
    }
    // The keep with crenellations and a dark doorway.
    let (kx, kz, kh) = (cx - 4.0, cz - 1.0, 14.0);
    block(
        commands,
        &cube,
        &stone,
        Vec3::new(kx, base + kh / 2.0, kz),
        Vec3::new(6.0, kh, 6.0),
    );
    for (mx, mz) in [
        (-2.5, -2.5),
        (0.0, -2.5),
        (2.5, -2.5),
        (-2.5, 2.5),
        (0.0, 2.5),
        (2.5, 2.5),
        (-2.5, 0.0),
        (2.5, 0.0),
    ] {
        block(
            commands,
            &cube,
            &stone,
            Vec3::new(kx + mx, base + kh + 0.5, kz + mz),
            Vec3::new(1.0, 1.0, 1.0),
        );
    }
    block(
        commands,
        &cube,
        &dark,
        Vec3::new(kx, base + 1.9, kz + 3.02),
        Vec3::new(1.4, 2.4, 0.06),
    );
}

/// A fenced pasture with a red barn and a herd of Fleckvieh cows.
#[allow(clippy::too_many_lines)]
fn spawn_pasture(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    terrain: &Terrain,
) {
    let wood = materials.add(mat(Color::srgb(0.42, 0.30, 0.20), 0.9));
    let white = materials.add(mat(Color::srgb(0.95, 0.93, 0.88), 0.85));
    let brown = materials.add(mat(Color::srgb(0.55, 0.28, 0.14), 0.85));
    let hoof = materials.add(mat(Color::srgb(0.15, 0.12, 0.10), 0.8));
    let barn_red = materials.add(mat(Color::srgb(0.55, 0.16, 0.12), 0.85));
    let roof_grey = materials.add(mat(Color::srgb(0.32, 0.32, 0.34), 0.7));
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let post = meshes.add(Cuboid::new(0.18, 1.4, 0.18));
    // Fence: posts every 3 m, two rails between neighbours.
    let (x0, x1, z0, z1) = PASTURE;
    let mut corners = Vec::new();
    let mut x = x0;
    while x < x1 {
        corners.push((x, z0));
        x += 3.0;
    }
    let mut z = z0;
    while z < z1 {
        corners.push((x1, z));
        z += 3.0;
    }
    let mut x = x1;
    while x > x0 {
        corners.push((x, z1));
        x -= 3.0;
    }
    let mut z = z1;
    while z > z0 {
        corners.push((x0, z));
        z -= 3.0;
    }
    let fence: Vec<Vec3> = corners
        .iter()
        .map(|&(px, pz)| Vec3::new(px, terrain.height(px, pz), pz))
        .collect();
    for (k, &p) in fence.iter().enumerate() {
        commands.spawn((
            Mesh3d(post.clone()),
            MeshMaterial3d(wood.clone()),
            Transform::from_translation(p + Vec3::Y * 0.7),
        ));
        let Some(&q) = fence.get((k + 1) % fence.len()) else {
            continue;
        };
        let mid = (p + q) / 2.0;
        let len = p.distance(q);
        if len < 0.1 || len > 5.0 {
            continue;
        }
        for h in [0.55_f32, 1.1] {
            commands.spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(wood.clone()),
                Transform::from_translation(mid + Vec3::Y * h)
                    .looking_to(q - p, Vec3::Y)
                    .with_scale(Vec3::new(0.08, 0.12, len)),
            ));
        }
    }
    // Barn in the north-west corner.
    let (bx, bz) = (x0 + 9.0, z1 - 7.0);
    let bg = terrain.height(bx, bz);
    commands.spawn((
        Mesh3d(cube.clone()),
        MeshMaterial3d(barn_red.clone()),
        Transform::from_xyz(bx, bg + 2.6, bz).with_scale(Vec3::new(12.0, 5.6, 8.0)),
    ));
    commands.spawn((
        Mesh3d(meshes.add(gable_mesh())),
        MeshMaterial3d(roof_grey),
        Transform::from_xyz(bx, bg + 5.4, bz).with_scale(Vec3::new(12.8, 3.6, 9.0)),
    ));
    // Cows.
    let mut rng = Lcg(1907);
    for _ in 0..16 {
        let cx = rng.range(x0 + 4.0, x1 - 4.0);
        let cz = rng.range(z0 + 3.0, z1 - 3.0);
        if (cx - bx).abs() < 8.0 && (cz - bz).abs() < 6.0 {
            continue;
        }
        let g = terrain.height(cx, cz);
        let yaw = rng.range(0.0, std::f32::consts::TAU);
        let parent = commands
            .spawn((
                Transform::from_xyz(cx, g, cz).with_rotation(Quat::from_rotation_y(yaw)),
                Visibility::default(),
            ))
            .id();
        let grazing = rng.next_bool();
        let parts = [
            (
                &white,
                Vec3::new(0.0, 1.15, 0.0),
                Vec3::new(0.95, 0.95, 2.1),
            ),
            (
                &brown,
                Vec3::new(0.0, 1.25, 0.45),
                Vec3::new(0.98, 0.7, 0.9),
            ),
            (
                &brown,
                Vec3::new(0.0, 1.35, -0.55),
                Vec3::new(0.98, 0.5, 0.6),
            ),
            (
                &white,
                if grazing {
                    Vec3::new(0.0, 0.75, -1.35)
                } else {
                    Vec3::new(0.0, 1.45, -1.3)
                },
                Vec3::new(0.5, 0.55, 0.75),
            ),
            (
                &hoof,
                Vec3::new(0.32, 0.35, -0.75),
                Vec3::new(0.2, 0.7, 0.2),
            ),
            (
                &hoof,
                Vec3::new(-0.32, 0.35, -0.75),
                Vec3::new(0.2, 0.7, 0.2),
            ),
            (&hoof, Vec3::new(0.32, 0.35, 0.75), Vec3::new(0.2, 0.7, 0.2)),
            (
                &hoof,
                Vec3::new(-0.32, 0.35, 0.75),
                Vec3::new(0.2, 0.7, 0.2),
            ),
        ];
        for (m, at, size) in parts {
            commands.spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(m.clone()),
                Transform::from_translation(at).with_scale(size),
                ChildOf(parent),
            ));
        }
    }
}

/// One entity per tree. A species has a few meshes and all share a few materials, so
/// Bevy draws the forest in batches.
fn spawn_trees(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    sites: &[TreeSite],
) {
    let tints: [(f32, f32, f32); TINTS] = [
        (1.0, 1.0, 1.0),
        (1.10, 1.02, 0.86),
        (0.84, 0.92, 0.92),
        (1.0, 1.10, 0.92),
    ];
    let bark_and_leaf = tints.map(|(r, g, b)| {
        materials.add(StandardMaterial {
            base_color: Color::linear_rgb(r, g, b),
            perceptual_roughness: 0.92,
            reflectance: 0.18,
            ..default()
        })
    });
    let mut variants = Species::ALL.map(|species| {
        let all: Vec<Handle<Mesh>> = (0..species.variants())
            .map(|k| meshes.add(to_mesh(tree(species, u32::try_from(k).unwrap_or(0)))))
            .collect();
        (species, all)
    });
    for site in sites {
        let Some(mesh) = variants
            .iter_mut()
            .find(|(s, _)| *s == site.species)
            .and_then(|(_, all)| all.get(site.variant))
        else {
            continue;
        };
        let Some(material) = bark_and_leaf.get(site.tint) else {
            continue;
        };
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(site.at)
                .with_rotation(
                    Quat::from_rotation_x(site.lean.0)
                        * Quat::from_rotation_z(site.lean.1)
                        * Quat::from_rotation_y(site.yaw),
                )
                .with_scale(Vec3::splat(site.scale)),
        ));
    }
}

/// Every house is its own mesh; the panes of lit rooms share the material that glows at
/// night.
fn spawn_houses(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    terrain: &Terrain,
    lots: &[Lot],
    kit: &Kit,
) {
    for lot in lots {
        let at = Transform::from_xyz(lot.x, terrain.height(lot.x, lot.z), lot.z)
            .with_rotation(Quat::from_rotation_y(lot.yaw));
        spawn_building(commands, meshes, materials, house(&lot.spec), at, kit);
    }
}

/// Walls, lit panes and dark panes of one building.
fn spawn_building(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    built: HouseMesh,
    at: Transform,
    kit: &Kit,
) {
    let painted = materials.add(mat(Color::WHITE, 0.85));
    let dark = materials.add(mat(Color::srgb(0.10, 0.12, 0.15), 0.15));
    for (data, material) in [
        (built.body, &painted),
        (built.lit, &kit.windows),
        (built.dark, &dark),
    ] {
        if data.triangles() > 0 {
            commands.spawn((
                Mesh3d(meshes.add(to_mesh(data))),
                MeshMaterial3d(material.clone()),
                at,
            ));
        }
    }
}

/// A station building: a long two-storey house in imperial yellow, its door towards
/// the platforms. `at` is the middle of its footprint, 34 m by 8 m.
pub fn spawn_station_house(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    windows: &Handle<StandardMaterial>,
    at: Vec3,
) {
    let kit = Kit {
        windows: windows.clone(),
        lamps: Handle::default(),
        tail: Handle::default(),
    };
    let spec = HouseSpec {
        width: 34.0,
        depth: 8.0,
        floors: 2,
        gable_front: false,
        seed: STATION_SEED,
    };
    let turned =
        Transform::from_translation(at).with_rotation(Quat::from_rotation_y(std::f32::consts::PI));
    spawn_building(commands, meshes, materials, house(&spec), turned, &kit);
}

/// The road across the table, the side street, and the stone bridge.
fn spawn_road(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    terrain: &Terrain,
) {
    let painted = materials.add(mat(Color::WHITE, 0.95));
    let [north, south] = side_street_sections(terrain);
    for (sections, seed) in [(road_sections(terrain), 5), (north, 6), (south, 7)] {
        commands.spawn((
            Mesh3d(meshes.add(to_mesh(road_surface(&sections, seed)))),
            MeshMaterial3d(painted.clone()),
            Transform::default(),
        ));
    }
    let (at, dir) = terrain.road.bridge_pose();
    commands.spawn((
        Mesh3d(meshes.add(to_mesh(stone_bridge(&terrain.road.bridge())))),
        MeshMaterial3d(painted),
        Transform::from_xyz(at.x, 0.0, at.z)
            .with_rotation(Quat::from_rotation_y((-dir.z).atan2(dir.x))),
    ));
}

#[allow(clippy::too_many_lines)]
fn spawn_village(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    terrain: &Terrain,
    kit: &Kit,
) {
    let (cx, cz) = CHURCH;
    let at = Transform::from_xyz(cx, terrain.height(cx, cz), cz);
    spawn_building(commands, meshes, materials, church(), at, kit);
    // Street lamps.
    let post = meshes.add(Cylinder::new(0.09, 4.5));
    let bulb = meshes.add(Sphere::new(0.32));
    let dark = materials.add(mat(Color::srgb(0.12, 0.12, 0.13), 0.6));
    let ground = terrain.height(0.0, STREET_Z);
    let mut x = -76.0_f32;
    while x < 62.0 {
        for side in [-1.0_f32, 1.0] {
            let z = STREET_Z + side * (ROAD_HALF + SHOULDER - 0.15);
            commands.spawn((
                Mesh3d(post.clone()),
                MeshMaterial3d(dark.clone()),
                Transform::from_xyz(x, ground + 2.25, z),
            ));
            commands.spawn((
                Mesh3d(bulb.clone()),
                MeshMaterial3d(kit.lamps.clone()),
                Transform::from_xyz(x, ground + 4.6, z),
            ));
            commands.spawn((
                StreetGlow,
                PointLight {
                    color: Color::srgb(1.0, 0.80, 0.52),
                    intensity: 0.0,
                    range: 17.0,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::from_xyz(x, ground + 4.1, z - side * 0.4),
            ));
        }
        x += 16.0;
    }
}

fn spawn_vineyard(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    terrain: &Terrain,
) {
    let kinds: Vec<Handle<Mesh>> = (0..3).map(|k| meshes.add(to_mesh(vine(k)))).collect();
    let green = materials.add(mat(Color::WHITE, 0.9));
    let mut rng = Lcg(1516);
    let mut z = 6.0_f32;
    while z < 21.0 {
        let mut x = -30.0_f32;
        while x <= 30.0 {
            if let Some(kind) = kinds.get(rng.pick(kinds.len())) {
                commands.spawn((
                    Mesh3d(kind.clone()),
                    MeshMaterial3d(green.clone()),
                    Transform::from_xyz(x, terrain.height(x, z), z)
                        .with_scale(Vec3::splat(rng.range(0.85, 1.12))),
                ));
            }
            x += 1.15;
        }
        z += 1.7;
    }
}

/// A car on the road: lane (1 eastbound, -1 westbound) and where it starts.
#[derive(Component, Debug, Clone, Copy)]
pub struct StreetCar {
    lane: f32,
    start: f32,
}

/// The road the cars drive on.
#[derive(Resource, Debug, Clone)]
pub struct CarRoad(pub crate::road::Road);

/// Metres per second in each direction. One speed per lane, so nobody drives through
/// the car in front.
const CAR_SPEED: (f32, f32) = (9.0, 8.0);

/// Seconds of street time; stops while the railway is paused.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct StreetClock(pub f32);

fn spawn_cars(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    terrain: &Terrain,
    kit: &Kit,
) {
    commands.insert_resource(CarRoad(terrain.road.clone()));
    let body = meshes.add(Cuboid::new(1.9, 0.9, 4.2));
    let cabin = meshes.add(Cuboid::new(1.7, 0.75, 2.2));
    let light = meshes.add(Cuboid::new(0.35, 0.2, 0.06));
    let glass = materials.add(mat(Color::srgb(0.10, 0.12, 0.16), 0.15));
    let paints = [
        (0.75, 0.10, 0.10),
        (0.12, 0.25, 0.60),
        (0.92, 0.92, 0.90),
        (0.15, 0.15, 0.16),
        (0.85, 0.65, 0.15),
        (0.20, 0.45, 0.30),
        (0.55, 0.55, 0.58),
    ];
    let mut rng = Lcg(77);
    let count = 2 * paints.len();
    let gap = terrain.road.length() / fi(paints.len());
    for (k, &(r, g, b)) in paints.iter().cycle().take(count).enumerate() {
        let paint = materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            metallic: 0.4,
            perceptual_roughness: 0.35,
            ..default()
        });
        let car = StreetCar {
            lane: if k % 2 == 0 { 1.0 } else { -1.0 },
            start: gap * (fi(k / 2) + rng.range(0.0, 0.7)),
        };
        let parent = commands
            .spawn((car, Transform::default(), Visibility::default()))
            .id();
        for (m, material, t) in [
            (&body, &paint, Transform::from_xyz(0.0, 0.62, 0.0)),
            (&cabin, &glass, Transform::from_xyz(0.0, 1.42, 0.3)),
            (&light, &kit.lamps, Transform::from_xyz(0.6, 0.72, -2.12)),
            (&light, &kit.lamps, Transform::from_xyz(-0.6, 0.72, -2.12)),
            (&light, &kit.tail, Transform::from_xyz(0.6, 0.72, 2.12)),
            (&light, &kit.tail, Transform::from_xyz(-0.6, 0.72, 2.12)),
        ] {
            commands.spawn((
                Mesh3d(m.clone()),
                MeshMaterial3d(material.clone()),
                t,
                ChildOf(parent),
            ));
        }
    }
}

/// Drive the cars along the road and over the bridge; at the table edge they start again.
pub fn drive_cars(
    time: Res<Time>,
    clock: Res<Clockwork>,
    road: Option<Res<CarRoad>>,
    mut street: ResMut<StreetClock>,
    mut cars: Query<(&StreetCar, &mut Transform)>,
) {
    if !clock.paused {
        let rate = f32::from(u16::try_from(clock.speed.min(64)).unwrap_or(1));
        street.0 = (street.0 + time.delta_secs() * rate) % 100_000.0;
    }
    let Some(road) = road else {
        return;
    };
    let span = road.0.length();
    for (car, mut t) in &mut cars {
        let speed = if car.lane > 0.0 {
            CAR_SPEED.0
        } else {
            CAR_SPEED.1
        };
        let along = (car.start + street.0 * speed) % span;
        let (at, dir) = road.0.at(if car.lane > 0.0 { along } else { span - along });
        // Keep right; the car's origin is on the asphalt.
        let ahead = dir * car.lane;
        let right = ahead.cross(Vec3::Y).normalize_or_zero();
        *t = Transform::from_translation(at + right * 1.55).looking_to(ahead, Vec3::Y);
    }
}
