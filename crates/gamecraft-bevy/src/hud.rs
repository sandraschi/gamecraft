//! On-screen text for the `GameCraft` Bevy games (feature `render`).
//!
//! Games write a [`Hud`] resource every frame or when something changes; this
//! plugin shows it: a panel at the top left (title and status lines), a help line
//! along the bottom, and a card in the middle for level briefings and results.
//! H (or the pad's Select button, which games map to H) hides and shows the help.

use bevy::prelude::*;
use bevy::text::FontSize;

/// What the screen should say.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Hud {
    /// Big line at the top left: game, level.
    pub title: String,
    /// Smaller lines under it: clock, score, what is happening.
    pub status: String,
    /// Controls, along the bottom.
    pub help: String,
    /// A card in the middle (briefing, result), or none.
    pub card: Option<String>,
}

/// Shows the [`Hud`].
#[derive(Debug, Clone, Copy, Default)]
pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hud>()
            .insert_resource(HelpShown(true))
            .add_systems(Startup, spawn)
            .add_systems(Update, (toggle_help, show).chain());
    }
}

#[derive(Resource, Debug)]
struct HelpShown(bool);
#[derive(Component, Debug)]
struct TitleText;
#[derive(Component, Debug)]
struct StatusText;
#[derive(Component, Debug)]
struct HelpText;
#[derive(Component, Debug)]
struct HelpBar;
#[derive(Component, Debug)]
struct CardText;
#[derive(Component, Debug)]
struct CardBox;

const INK: Color = Color::srgb(0.97, 0.95, 0.9);
const DIM: Color = Color::srgb(0.85, 0.85, 0.8);
const PANEL: Color = Color::srgba(0.02, 0.02, 0.05, 0.72);

fn spawn(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(14.0),
                top: Val::Px(14.0),
                padding: UiRect::axes(Val::Px(14.0), Val::Px(10.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                max_width: Val::Percent(60.0),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(PANEL),
        ))
        .with_children(|p| {
            p.spawn((
                TitleText,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(24.0),
                    ..default()
                },
                TextColor(INK),
            ));
            p.spawn((
                StatusText,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(17.0),
                    ..default()
                },
                TextColor(DIM),
            ));
        });
    commands
        .spawn((
            HelpBar,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(14.0),
                right: Val::Px(14.0),
                bottom: Val::Px(12.0),
                padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(PANEL),
        ))
        .with_children(|p| {
            p.spawn((
                HelpText,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(DIM),
            ));
        });
    commands
        .spawn((Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            top: Val::Percent(36.0),
            justify_content: JustifyContent::Center,
            ..default()
        },))
        .with_children(|p| {
            p.spawn((
                CardBox,
                Node {
                    padding: UiRect::axes(Val::Px(28.0), Val::Px(18.0)),
                    max_width: Val::Percent(70.0),
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.02, 0.02, 0.06, 0.82)),
                Visibility::Hidden,
            ))
            .with_children(|c| {
                c.spawn((
                    CardText,
                    Text::new(""),
                    TextFont {
                        font_size: FontSize::Px(26.0),
                        ..default()
                    },
                    TextColor(INK),
                    TextLayout::justify(Justify::Center),
                ));
            });
        });
}

fn toggle_help(keys: Res<ButtonInput<KeyCode>>, mut shown: ResMut<HelpShown>) {
    if keys.just_pressed(KeyCode::F1) {
        shown.0 = !shown.0;
    }
}

#[allow(clippy::type_complexity, clippy::needless_pass_by_value)]
fn show(
    hud: Res<Hud>,
    shown: Res<HelpShown>,
    campaign: Option<Res<crate::campaign::Campaign>>,
    map: Option<Res<crate::map::MapState>>,
    mut texts: ParamSet<(
        Query<&mut Text, With<TitleText>>,
        Query<&mut Text, With<StatusText>>,
        Query<&mut Text, With<HelpText>>,
        Query<&mut Text, With<CardText>>,
    )>,
    mut bar: Query<&mut Visibility, (With<HelpBar>, Without<CardBox>)>,
    mut card: Query<&mut Visibility, (With<CardBox>, Without<HelpBar>)>,
) {
    let map_changed = map.as_ref().is_some_and(DetectChanges::is_changed);
    if !hud.is_changed() && !shown.is_changed() && !map_changed {
        return;
    }
    let set = |t: &mut Text, s: &str| {
        if t.0 != s {
            s.clone_into(&mut t.0);
        }
    };
    for mut t in &mut texts.p0() {
        set(&mut t, &hud.title);
    }
    for mut t in &mut texts.p1() {
        set(&mut t, &hud.status);
    }
    for mut t in &mut texts.p2() {
        let map_hint = if campaign.is_some() {
            "M map   |   "
        } else {
            ""
        };
        set(
            &mut t,
            &format!("{}   |   {map_hint}F1 hides this", hud.help),
        );
    }
    for mut t in &mut texts.p3() {
        set(&mut t, hud.card.as_deref().unwrap_or(""));
    }
    for mut v in &mut bar {
        *v = if shown.0 && !hud.help.is_empty() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    for mut v in &mut card {
        // the level map covers the screen: no card on top of it
        *v = if hud.card.is_some() && !map.as_ref().is_some_and(|m| m.open) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}
