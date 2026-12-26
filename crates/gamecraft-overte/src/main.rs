//! `gamecraft-overte`: host Uhrwerk for the visitors of an Overte domain.

use clap::Parser;
use gamecraft_overte::scene::Scene;
use gamecraft_overte::server::Host;
use gamecraft_overte::session::Session;
use std::net::SocketAddr;
use std::path::PathBuf;

/// Host a floor of the clock tower for an Overte domain.
#[derive(Debug, Parser)]
struct Args {
    /// Address to listen on. Visitors on other machines need one they can reach.
    #[arg(long, default_value = "127.0.0.1:14122")]
    bind: SocketAddr,
    /// Floor to start on, 1 to 4 (the floors without clutches).
    #[arg(long, default_value_t = 1)]
    floor: usize,
    /// Seconds per tick when the clock runs.
    #[arg(long, default_value_t = 1.5)]
    pace: f32,
    /// Go on to the next floor after a finished one. The landings then change with the floor,
    /// so visitors can stand on the balcony only.
    #[arg(long)]
    climb: bool,
    /// Write the floor's models into this folder and exit.
    #[arg(long)]
    export: Option<PathBuf>,
}

fn run(args: &Args) -> Result<(), String> {
    let mut game = Session::new(args.floor.wrapping_sub(1), args.pace)?;
    game.climbs = args.climb;
    if let Some(dir) = &args.export {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        for (name, model) in Scene::new(game.floor(), game.climbs).models {
            let file = dir.join(format!("{name}.glb"));
            std::fs::write(&file, &model.bytes)
                .map_err(|e| format!("cannot write {}: {e}", file.display()))?;
            println!("{}", file.display());
        }
        return Ok(());
    }
    let host =
        Host::start(args.bind, game).map_err(|e| format!("cannot listen on {}: {e}", args.bind))?;
    println!("Uhrwerk is open: http://{}/world.json", host.addr());
    println!("Go to that address in Overte, or import it into a domain (docs/OVERTE.md).");
    loop {
        std::thread::park();
    }
}

fn main() {
    if let Err(why) = run(&Args::parse()) {
        eprintln!("{why}");
        std::process::exit(1);
    }
}
