//! The level map (feature `render`): M, or a pad button the game maps to M,
//! opens an overlay with one row per chapter and a tile per level - gold at or
//! under par, green cleared, blue open, grey locked. Arrows (or the d-pad) move,
//! Enter plays the level, Esc or M closes; Shift+Enter also opens a locked level.
//! While the map is open it takes the keyboard and mouse, so the game under it
//! does not react to the same presses.

use bevy::input::InputSystems;
use bevy::prelude::*;
use bevy::text::FontSize;

use crate::campaign::{Campaign, Jump};

/// Is the map up, and which level the cursor is on.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct MapState {
    /// Shown.
    pub open: bool,
    /// Level index under the cursor.
    pub cursor: usize,
}

/// Shows the map for a game that inserted a [`Campaign`].
#[derive(Debug, Clone, Copy, Default)]
pub struct MapPlugin;

impl Plugin for MapPlugin {
    fn build(&self, app: &mut App) {
        // GAMECRAFT_MAP_SHOT=<png>: open the map at start, save a picture and quit (docs, checks)
        if let Some(path) = std::env::var_os("GAMECRAFT_MAP_SHOT") {
            app.insert_resource(MapState {
                open: true,
                cursor: 0,
            })
            .insert_resource(MapShot {
                path: path.to_string_lossy().into_owned(),
                t: 0.0,
                taken: false,
            })
            .add_systems(Update, map_shot);
        }
        app.init_resource::<MapState>()
            .init_resource::<Jump>()
            .add_systems(
                PreUpdate,
                input.after(InputSystems).after(crate::pad::PadSet),
            )
            .add_systems(Update, draw);
    }
}

#[derive(Component, Debug)]
struct MapRoot;

#[derive(Resource, Debug)]
struct MapShot {
    path: String,
    t: f32,
    taken: bool,
}

fn map_shot(
    mut commands: Commands,
    time: Res<Time>,
    mut shot: ResMut<MapShot>,
    mut exit: MessageWriter<AppExit>,
) {
    shot.t += time.delta_secs();
    if shot.t > 2.0 && !shot.taken {
        shot.taken = true;
        commands
            .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
            .observe(bevy::render::view::screenshot::save_to_disk(
                shot.path.clone(),
            ));
    }
    if shot.t > 4.0 {
        exit.write(AppExit::Success);
    }
}

const GOLD: Color = Color::srgb(0.86, 0.66, 0.16);
const CLEARED: Color = Color::srgb(0.2, 0.56, 0.32);
const OPEN: Color = Color::srgb(0.2, 0.32, 0.55);
const LOCKED: Color = Color::srgb(0.16, 0.16, 0.19);
const INK: Color = Color::srgb(0.97, 0.95, 0.9);
const DIM: Color = Color::srgb(0.72, 0.72, 0.7);

/// Where the cursor sits: (row, column) in the chapter grid.
fn locate(rows: &[(String, Vec<usize>)], cursor: usize) -> (usize, usize) {
    for (r, (_, list)) in rows.iter().enumerate() {
        if let Some(k) = list.iter().position(|&i| i == cursor) {
            return (r, k);
        }
    }
    (0, 0)
}

/// Move the cursor by one step on the grid; returns the new level index.
#[must_use]
pub fn step(campaign: &Campaign, cursor: usize, dx: i32, dy: i32) -> usize {
    let rows = campaign.chapters();
    if rows.is_empty() {
        return 0;
    }
    let last = campaign.levels.len().saturating_sub(1);
    if dy == 0 {
        return match dx.cmp(&0) {
            std::cmp::Ordering::Less => cursor.saturating_sub(1),
            std::cmp::Ordering::Greater => (cursor + 1).min(last),
            std::cmp::Ordering::Equal => cursor,
        };
    }
    let (r, k) = locate(&rows, cursor);
    let r = if dy < 0 {
        r.saturating_sub(1)
    } else {
        (r + 1).min(rows.len() - 1)
    };
    let row_levels = &rows[r].1;
    row_levels[k.min(row_levels.len() - 1)]
}

#[allow(clippy::needless_pass_by_value)]
fn input(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut state: ResMut<MapState>,
    campaign: Option<Res<Campaign>>,
    mut jump: ResMut<Jump>,
) {
    let Some(c) = campaign else { return };
    if keys.just_pressed(KeyCode::KeyM) {
        state.open = !state.open;
        if state.open {
            state.cursor = c.current;
        }
        keys.reset_all();
        mouse.reset_all();
        return;
    }
    if !state.open {
        return;
    }
    let pressed = |k: &[KeyCode]| k.iter().any(|k| keys.just_pressed(*k));
    let mut cursor = state.cursor;
    if pressed(&[KeyCode::ArrowLeft, KeyCode::KeyA]) {
        cursor = step(&c, cursor, -1, 0);
    }
    if pressed(&[KeyCode::ArrowRight, KeyCode::KeyD]) {
        cursor = step(&c, cursor, 1, 0);
    }
    if pressed(&[KeyCode::ArrowUp, KeyCode::KeyW]) {
        cursor = step(&c, cursor, 0, -1);
    }
    if pressed(&[KeyCode::ArrowDown, KeyCode::KeyS]) {
        cursor = step(&c, cursor, 0, 1);
    }
    state.cursor = cursor;
    // pads reach these through each game's button mapping
    let play = pressed(&[
        KeyCode::Enter,
        KeyCode::NumpadEnter,
        KeyCode::Space,
        KeyCode::Digit1,
    ]);
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    if play && (c.open(cursor) || shift) {
        jump.0 = Some(cursor);
        state.open = false;
    }
    if pressed(&[KeyCode::Escape, KeyCode::Backspace, KeyCode::KeyX]) {
        state.open = false;
    }
    keys.reset_all();
    mouse.reset_all();
}

fn text(s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(s),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
    )
}

#[allow(clippy::needless_pass_by_value)]
fn draw(
    mut commands: Commands,
    state: Res<MapState>,
    campaign: Option<Res<Campaign>>,
    roots: Query<Entity, With<MapRoot>>,
) {
    let Some(c) = campaign else { return };
    if !state.is_changed() && !c.is_changed() {
        return;
    }
    for e in &roots {
        commands.entity(e).despawn();
    }
    if !state.open {
        return;
    }
    let rows = c.chapters();
    commands
        .spawn((
            MapRoot,
            GlobalZIndex(20),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(12.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.01, 0.01, 0.04, 0.86)),
        ))
        .with_children(|root| {
            root.spawn(text(
                format!("{}  -  {} of {} cleared", c.title, c.cleared(), c.levels.len()),
                30.0,
                INK,
            ));
            for (chapter, list) in &rows {
                root.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        Node {
                            width: Val::Px(230.0),
                            ..default()
                        },
                        children![text(chapter.clone(), 19.0, DIM)],
                    ));
                    for &i in list {
                        let fill = match c.best.get(&i) {
                            Some(b) if b.par.is_some_and(|p| b.score <= p) => GOLD,
                            Some(_) => CLEARED,
                            None if c.open(i) => OPEN,
                            None => LOCKED,
                        };
                        let edge = if i == state.cursor {
                            INK
                        } else if i == c.current {
                            DIM
                        } else {
                            Color::NONE
                        };
                        let label = if c.open(i) { INK } else { DIM };
                        row.spawn((
                            Node {
                                width: Val::Px(46.0),
                                height: Val::Px(46.0),
                                border: UiRect::all(Val::Px(3.0)),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                border_radius: BorderRadius::all(Val::Px(7.0)),
                                ..default()
                            },
                            BackgroundColor(fill),
                            BorderColor::all(edge),
                            children![text(format!("{}", i + 1), 18.0, label)],
                        ));
                    }
                });
            }
            root.spawn(text(c.describe(state.cursor), 21.0, INK));
            root.spawn(text(
                "arrows move   |   Enter plays   |   Esc or M closes   |   Shift+Enter opens a locked level",
                16.0,
                DIM,
            ));
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::LevelInfo;

    fn campaign() -> Campaign {
        let chapters = ["A", "A", "A", "B", "B", "C"];
        Campaign::new(
            "t",
            "T",
            "s",
            chapters
                .iter()
                .map(|c| LevelInfo {
                    name: String::new(),
                    chapter: (*c).to_string(),
                })
                .collect(),
        )
    }

    #[test]
    fn the_cursor_walks_the_grid() {
        let c = campaign();
        assert_eq!(step(&c, 0, -1, 0), 0);
        assert_eq!(step(&c, 2, 1, 0), 3);
        assert_eq!(step(&c, 5, 1, 0), 5);
        // down from the third tile of A lands on the last tile of B
        assert_eq!(step(&c, 2, 0, 1), 4);
        assert_eq!(step(&c, 4, 0, 1), 5);
        assert_eq!(step(&c, 3, 0, -1), 0);
        assert_eq!(step(&c, 0, 0, -1), 0);
    }
}
