//! Sound for the Bevy games (feature `audio`).
//!
//! The clips are synthesised at startup by [`crate::synth`], so there are no asset
//! files. Each game gets a small plugin: it builds its clips once, then every frame asks
//! the game's listener ([`crate::cues`]) what is new and plays one clip per cue. With no
//! sound device Bevy logs a warning and plays nothing; the games still run.

use crate::cues::{Cue, FlockEars, KodamaEars, MazeEars, NachtzugEars, RailEars, UhrwerkEars};
use crate::kodama::Valley;
use crate::maze::MazeRun;
use crate::murmuration::FlockWorld;
use crate::nachtzug::Dispatch;
use crate::railway::{Clockwork, RailWorld};
use crate::synth;
use crate::uhrwerk::{Climb, Happened};
use bevy::audio::Volume;
use bevy::prelude::*;
use gamecraft_sim::kodama::Season;
use std::collections::HashMap;

/// The synthesised clips of one game, by cue.
#[derive(Resource, Default)]
struct Clips(HashMap<Cue, Handle<AudioSource>>);

impl Clips {
    fn add(&mut self, assets: &mut Assets<AudioSource>, cue: Cue, samples: &[f32]) {
        let bytes = synth::wav_bytes(samples);
        self.0.insert(
            cue,
            assets.add(AudioSource {
                bytes: bytes.into(),
            }),
        );
    }

    fn play(&self, commands: &mut Commands, cue: Cue) {
        if let Some(clip) = self.0.get(&cue) {
            commands.spawn((
                AudioPlayer::new(clip.clone()),
                PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume(cue))),
            ));
        }
    }
}

/// The looping sound under a game.
#[derive(Component)]
struct Bed;

fn start_bed(
    commands: &mut Commands,
    assets: &mut Assets<AudioSource>,
    samples: &[f32],
    loudness: f32,
) {
    let bytes = synth::wav_bytes(samples).into();
    commands.spawn((
        Bed,
        AudioPlayer::new(assets.add(AudioSource { bytes })),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(loudness)),
    ));
}

/// F2 silences the game and brings the sound back.
#[derive(Resource, Default)]
struct Silenced(bool);

fn silence_key(keys: Option<Res<ButtonInput<KeyCode>>>, mut silenced: ResMut<Silenced>) {
    if keys.is_some_and(|k| k.just_pressed(KeyCode::F2)) {
        silenced.0 = !silenced.0;
    }
}

/// Every sound that starts or plays follows the switch.
fn apply_silence(silenced: Res<Silenced>, mut sinks: Query<&mut AudioSink>) {
    for mut sink in &mut sinks {
        if sink.is_muted() != silenced.0 {
            sink.toggle_mute();
        }
    }
}

fn add_silence_key(app: &mut App) {
    app.init_resource::<Silenced>()
        .add_systems(Update, (silence_key, apply_silence).chain());
}

/// Loudness of each cue relative to full scale.
fn volume(cue: Cue) -> f32 {
    match cue {
        // the clock ticks twice a second for minutes: it stays under everything else
        Cue::Tick | Cue::Tock => 0.22,
        Cue::Whistle => 0.3,
        Cue::Step => 0.35,
        Cue::Gong | Cue::Charm | Cue::Clack => 0.45,
        Cue::Screech | Cue::Unwind | Cue::Shrine => 0.5,
        Cue::Bump | Cue::Clutch | Cue::Bell => 0.6,
        Cue::Flare | Cue::Loss => 0.7,
        Cue::Win => 0.8,
    }
}

/// Footsteps, bumps and the win chime of the maze.
#[derive(Debug, Clone, Copy, Default)]
pub struct MazeAudioPlugin;

impl Plugin for MazeAudioPlugin {
    fn build(&self, app: &mut App) {
        add_silence_key(app);
        app.add_systems(Startup, load_maze)
            .add_systems(Update, react_maze);
    }
}

fn load_maze(mut commands: Commands, mut assets: ResMut<Assets<AudioSource>>) {
    let mut clips = Clips::default();
    clips.add(&mut assets, Cue::Step, &synth::blip());
    clips.add(&mut assets, Cue::Bump, &synth::bump());
    clips.add(&mut assets, Cue::Win, &synth::win_chime());
    commands.insert_resource(clips);
}

fn react_maze(
    run: Res<MazeRun>,
    clips: Option<Res<Clips>>,
    mut ears: Local<MazeEars>,
    mut commands: Commands,
) {
    let Some(clips) = clips else {
        return;
    };
    for cue in ears.listen(&run) {
        clips.play(&mut commands, cue);
    }
}

/// Evening wind under the flock, hawk cries, the flare and the result.
#[derive(Debug, Clone, Copy, Default)]
pub struct MurmurationAudioPlugin;

impl Plugin for MurmurationAudioPlugin {
    fn build(&self, app: &mut App) {
        add_silence_key(app);
        app.add_systems(Startup, load_murmuration)
            .add_systems(Update, react_murmuration);
    }
}

fn load_murmuration(mut commands: Commands, mut assets: ResMut<Assets<AudioSource>>) {
    let mut clips = Clips::default();
    clips.add(&mut assets, Cue::Screech, &synth::screech());
    clips.add(&mut assets, Cue::Flare, &synth::flare());
    clips.add(&mut assets, Cue::Win, &synth::win_chime());
    clips.add(&mut assets, Cue::Loss, &synth::loss_tone());
    commands.insert_resource(clips);
    start_bed(&mut commands, &mut assets, &synth::ambient(), 0.3);
}

fn react_murmuration(
    world: Res<FlockWorld>,
    clips: Option<Res<Clips>>,
    mut ears: Local<FlockEars>,
    mut commands: Commands,
) {
    let Some(clips) = clips else {
        return;
    };
    for cue in ears.listen(&world.0.stats(), world.0.flare_age) {
        clips.play(&mut commands, cue);
    }
}

/// The tower clock: tick and tock, clutches, the unwinding ratchet and a bell per floor.
#[derive(Debug, Clone, Copy, Default)]
pub struct UhrwerkAudioPlugin;

impl Plugin for UhrwerkAudioPlugin {
    fn build(&self, app: &mut App) {
        add_silence_key(app);
        app.add_systems(Startup, load_uhrwerk)
            .add_systems(Update, react_uhrwerk);
    }
}

fn load_uhrwerk(mut commands: Commands, mut assets: ResMut<Assets<AudioSource>>) {
    let mut clips = Clips::default();
    clips.add(&mut assets, Cue::Tick, &synth::tick(true));
    clips.add(&mut assets, Cue::Tock, &synth::tick(false));
    clips.add(&mut assets, Cue::Clutch, &synth::clutch());
    clips.add(&mut assets, Cue::Unwind, &synth::unwind());
    clips.add(&mut assets, Cue::Bell, &synth::tower_bell());
    clips.add(&mut assets, Cue::Win, &synth::win_chime());
    commands.insert_resource(clips);
}

fn react_uhrwerk(
    climb: Res<Climb>,
    happened: Res<Happened>,
    clips: Option<Res<Clips>>,
    mut ears: Local<UhrwerkEars>,
    mut commands: Commands,
) {
    let Some(clips) = clips else {
        return;
    };
    for cue in ears.listen(&climb, &happened) {
        clips.play(&mut commands, cue);
    }
}

/// The forest garden: a bed per season, a bowl per shrine, a string per charm.
#[derive(Debug, Clone, Copy, Default)]
pub struct KodamaAudioPlugin;

impl Plugin for KodamaAudioPlugin {
    fn build(&self, app: &mut App) {
        add_silence_key(app);
        app.add_systems(Startup, load_kodama)
            .add_systems(Update, (react_kodama, season_bed));
    }
}

fn load_kodama(mut commands: Commands, mut assets: ResMut<Assets<AudioSource>>) {
    let mut clips = Clips::default();
    clips.add(&mut assets, Cue::Charm, &synth::pluck());
    clips.add(&mut assets, Cue::Shrine, &synth::bowl());
    clips.add(&mut assets, Cue::Screech, &synth::screech());
    clips.add(&mut assets, Cue::Win, &synth::win_chime());
    clips.add(&mut assets, Cue::Loss, &synth::loss_tone());
    commands.insert_resource(clips);
}

fn react_kodama(
    valley: Res<Valley>,
    clips: Option<Res<Clips>>,
    mut ears: Local<KodamaEars>,
    mut commands: Commands,
) {
    let Some(clips) = clips else {
        return;
    };
    for cue in ears.listen(&valley) {
        clips.play(&mut commands, cue);
    }
}

fn season_bed(
    valley: Res<Valley>,
    beds: Query<Entity, With<Bed>>,
    mut playing: Local<Option<Season>>,
    mut assets: ResMut<Assets<AudioSource>>,
    mut commands: Commands,
) {
    let season = valley.garden.level.season;
    if *playing == Some(season) {
        return;
    }
    *playing = Some(season);
    for bed in &beds {
        commands.entity(bed).despawn();
    }
    let (samples, loudness) = match season {
        Season::Spring => (synth::stream(), 0.22),
        Season::Summer => (synth::crickets(), 0.16),
        Season::Autumn => (synth::ambient(), 0.3),
        Season::Winter => (synth::blizzard(), 0.28),
    };
    start_bed(&mut commands, &mut assets, &samples, loudness);
}

/// The night line: crickets, a whistle per departure, a gong per arrival.
#[derive(Debug, Clone, Copy, Default)]
pub struct NachtzugAudioPlugin;

impl Plugin for NachtzugAudioPlugin {
    fn build(&self, app: &mut App) {
        add_silence_key(app);
        app.add_systems(Startup, load_nachtzug)
            .add_systems(Update, react_nachtzug);
    }
}

fn load_nachtzug(mut commands: Commands, mut assets: ResMut<Assets<AudioSource>>) {
    let mut clips = Clips::default();
    clips.add(&mut assets, Cue::Clack, &synth::clack());
    clips.add(&mut assets, Cue::Whistle, &synth::whistle());
    clips.add(&mut assets, Cue::Gong, &synth::gong());
    clips.add(&mut assets, Cue::Win, &synth::win_chime());
    clips.add(&mut assets, Cue::Loss, &synth::loss_tone());
    commands.insert_resource(clips);
    start_bed(&mut commands, &mut assets, &synth::crickets(), 0.08);
}

fn react_nachtzug(
    dispatch: Res<Dispatch>,
    clips: Option<Res<Clips>>,
    mut ears: Local<NachtzugEars>,
    mut commands: Commands,
) {
    let Some(clips) = clips else {
        return;
    };
    for cue in ears.listen(&dispatch) {
        clips.play(&mut commands, cue);
    }
}

/// The toy railway: rolling wheels while the clock runs, whistles and station gongs.
#[derive(Debug, Clone, Copy, Default)]
pub struct RailwayAudioPlugin;

impl Plugin for RailwayAudioPlugin {
    fn build(&self, app: &mut App) {
        add_silence_key(app);
        app.add_systems(Startup, load_railway)
            .add_systems(Update, (react_railway, hold_wheels));
    }
}

fn load_railway(mut commands: Commands, mut assets: ResMut<Assets<AudioSource>>) {
    let mut clips = Clips::default();
    clips.add(&mut assets, Cue::Whistle, &synth::whistle());
    clips.add(&mut assets, Cue::Gong, &synth::gong());
    commands.insert_resource(clips);
    start_bed(&mut commands, &mut assets, &synth::rolling(), 0.25);
}

fn react_railway(
    world: Res<RailWorld>,
    time: Res<Time<Real>>,
    clips: Option<Res<Clips>>,
    mut ears: Local<RailEars>,
    mut commands: Commands,
) {
    let Some(clips) = clips else {
        return;
    };
    for cue in ears.listen(&world.0.stats, time.elapsed_secs()) {
        clips.play(&mut commands, cue);
    }
}

/// The wheels stop with the clock.
fn hold_wheels(clock: Res<Clockwork>, beds: Query<&AudioSink, With<Bed>>) {
    for sink in &beds {
        if clock.paused != sink.is_paused() {
            sink.toggle_playback();
        }
    }
}

/// Should the game stay silent? `--mute`, `GAMECRAFT_MUTE=1`, or a gate run
/// (`--exit-on-win`), so automated runs never blast the room.
#[must_use]
pub fn muted(args: &[String]) -> bool {
    args.iter().any(|a| a == "--mute" || a == "--exit-on-win")
        || std::env::var("GAMECRAFT_MUTE").is_ok_and(|v| v == "1")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::uhrwerk::Tower;
    use gamecraft_sim::rail::Rail;

    /// An app with assets but no sound card: players spawn, nothing is heard.
    fn deaf_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<AudioSource>();
        app
    }

    fn sounds(app: &mut App) -> (usize, usize) {
        let world = app.world_mut();
        let all = world.query::<&AudioPlayer>().iter(world).count();
        let beds = world.query::<&Bed>().iter(world).count();
        (all - beds, beds)
    }

    #[test]
    fn the_tower_clock_is_heard() {
        let mut app = deaf_app();
        let tower = Tower::standard();
        app.insert_resource(Climb::new(&tower, 0))
            .insert_resource(Happened::default())
            .add_plugins(UhrwerkAudioPlugin);
        app.update();
        assert_eq!(sounds(&mut app), (0, 0));
        app.world_mut().resource_mut::<Climb>().ticks = 1;
        app.update();
        assert_eq!(sounds(&mut app), (1, 0));
    }

    #[test]
    fn each_season_has_one_bed() {
        let mut app = deaf_app();
        app.insert_resource(Valley::new(0, Some(20)))
            .add_plugins(KodamaAudioPlugin);
        app.update();
        assert_eq!(sounds(&mut app), (0, 1));
        for valley in [5, 9, 15] {
            app.insert_resource(Valley::new(valley, Some(20)));
            app.update();
            assert_eq!(sounds(&mut app).1, 1, "valley {valley}");
        }
    }

    #[test]
    fn the_night_line_and_the_toy_railway_have_beds_and_cues() {
        let mut app = deaf_app();
        app.insert_resource(Dispatch::new(0, 0.25))
            .add_plugins(NachtzugAudioPlugin);
        app.update();
        app.world_mut().resource_mut::<Dispatch>().built.push(0);
        app.update();
        assert_eq!(sounds(&mut app), (1, 1));

        let rail = Rail::toy_default(crate::railway::TPS);
        assert!(rail.is_ok());
        if let Ok(rail) = rail {
            let mut app = deaf_app();
            app.insert_resource(RailWorld(rail))
                .insert_resource(Clockwork::default())
                .add_plugins(RailwayAudioPlugin);
            app.update();
            let mut world = app.world_mut().resource_mut::<RailWorld>();
            world.0.stats.departures += 1;
            app.update();
            assert_eq!(sounds(&mut app), (1, 1));
        }
    }
}
