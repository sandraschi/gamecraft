//! Game controllers for every `GameCraft` Bevy game (feature `render`).
//!
//! Rather than teach each game a second input path, this plugin reads connected
//! gamepads and presses the matching keys in Bevy's own keyboard state, so every
//! keyboard control a game already has works on a pad unchanged. Each game passes a
//! [`PadMap`]: which button stands for which key, and which keys the left stick
//! and the d-pad press. Directions can repeat while held (for games that move a
//! step at a time). Only keys the pad itself pressed are ever released, so the pad
//! and the keyboard can be used together.

use bevy::input::gamepad::{Gamepad, GamepadButton};
use bevy::input::InputSystems;
use bevy::prelude::*;
use std::collections::HashMap;

/// Stick deflection that counts as a direction.
pub const DEADZONE: f32 = 0.45;

/// Where the pad presses its keys, for systems that must read them after.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PadSet;

/// How a game's controls sit on a pad.
#[derive(Resource, Debug, Clone)]
pub struct PadMap {
    /// Button to key.
    pub buttons: Vec<(GamepadButton, KeyCode)>,
    /// Keys for up, down, left and right (left stick and d-pad).
    pub dirs: Option<[KeyCode; 4]>,
    /// Re-press a held direction: first delay and then interval, in seconds.
    /// `None` holds the key down (for games that read held keys).
    pub repeat: Option<(f32, f32)>,
}

impl PadMap {
    /// Arrows on the stick and d-pad, and these buttons.
    #[must_use]
    pub fn arrows(buttons: &[(GamepadButton, KeyCode)], repeat: bool) -> Self {
        Self {
            buttons: buttons.to_vec(),
            dirs: Some([
                KeyCode::ArrowUp,
                KeyCode::ArrowDown,
                KeyCode::ArrowLeft,
                KeyCode::ArrowRight,
            ]),
            repeat: repeat.then_some((0.35, 0.14)),
        }
    }
}

/// Keys the pad is holding, and for how long.
#[derive(Resource, Debug, Default)]
struct Held(HashMap<KeyCode, f32>);

/// Reads gamepads into the keyboard state.
#[derive(Debug, Clone)]
pub struct PadPlugin(pub PadMap);

impl Plugin for PadPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.0.clone())
            .init_resource::<Held>()
            .add_systems(PreUpdate, bridge.in_set(PadSet).after(InputSystems));
    }
}

/// The keys a pad wants down right now.
#[must_use]
pub fn wanted(map: &PadMap, pad: &Gamepad) -> Vec<KeyCode> {
    let mut out = Vec::new();
    for &(b, k) in &map.buttons {
        if pad.pressed(b) && !out.contains(&k) {
            out.push(k);
        }
    }
    if let Some([up, down, left, right]) = map.dirs {
        let s = pad.left_stick();
        let dir = [
            (s.y > DEADZONE || pad.pressed(GamepadButton::DPadUp), up),
            (
                s.y < -DEADZONE || pad.pressed(GamepadButton::DPadDown),
                down,
            ),
            (
                s.x < -DEADZONE || pad.pressed(GamepadButton::DPadLeft),
                left,
            ),
            (
                s.x > DEADZONE || pad.pressed(GamepadButton::DPadRight),
                right,
            ),
        ];
        for (on, k) in dir {
            if on && !out.contains(&k) {
                out.push(k);
            }
        }
    }
    out
}

#[allow(
    clippy::needless_pass_by_value,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn bridge(
    time: Res<Time>,
    map: Res<PadMap>,
    pads: Query<&Gamepad>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut held: ResMut<Held>,
) {
    let mut want: Vec<KeyCode> = Vec::new();
    for pad in &pads {
        for k in wanted(&map, pad) {
            if !want.contains(&k) {
                want.push(k);
            }
        }
    }
    let dirs = map.dirs.unwrap_or([KeyCode::F24; 4]);
    let dt = time.delta_secs();
    let gone: Vec<KeyCode> = held
        .0
        .keys()
        .copied()
        .filter(|k| !want.contains(k))
        .collect();
    for k in gone {
        held.0.remove(&k);
        keys.release(k);
    }
    for k in want {
        match held.0.get_mut(&k) {
            None => {
                held.0.insert(k, 0.0);
                keys.press(k);
            }
            Some(t) => {
                let before = *t;
                *t += dt;
                if let (Some((first, every)), true) = (map.repeat, dirs.contains(&k)) {
                    let steps = |x: f32| {
                        if x < first {
                            0
                        } else {
                            ((x - first) / every) as u32 + 1
                        }
                    };
                    if steps(*t) > steps(before) {
                        // a fresh press, so just_pressed fires again
                        keys.release(k);
                        keys.press(k);
                    }
                }
            }
        }
    }
}
