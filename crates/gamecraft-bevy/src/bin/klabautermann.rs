//! `gamecraft-klabautermann`: let the clumsy playtester loose on the Bevy games, no window.
//!
//! ```text
//! cargo run --profile play -p gamecraft-bevy --features render --bin gamecraft-klabautermann
//!     --game NAME      uhrwerk, kodama or nachtzug (default: all three)
//!     --level N        only this level (default: every level)
//!     --persona NAME   masher, leaner, impatient or dreamer (default: all four)
//!     --seeds N        runs per level and persona, seeds 1 to N (default 1)
//!     --seed N         only this seed
//!     --seconds N      seconds of clumsiness per run (default 60)
//!     --jobs N         runs at a time (default: half the cores)
//!     --report FILE    write the report there too (Markdown)
//! ```
//!
//! Exits with 1 when something is wrong. Every finding comes with the command that shows
//! the run in the game's own window.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Mutex;

use gamecraft_bevy::klabautermann::{describe, run, Game, Persona, Presses, Session, Verdict};

fn arg<T: std::str::FromStr>(args: &[String], name: &str) -> Option<T> {
    let i = args.iter().position(|a| a == name)?;
    match args.get(i + 1).map(|v| v.parse()) {
        Some(Ok(v)) => Some(v),
        _ => refuse(&format!("{name} needs a usable value")),
    }
}

fn refuse(why: &str) -> ! {
    eprintln!("{why}");
    std::process::exit(2);
}

fn sessions(args: &[String]) -> Vec<Session> {
    let games = match arg::<String>(args, "--game") {
        Some(n) => vec![Game::parse(&n).unwrap_or_else(|| refuse("--game: no such game"))],
        None => Game::ALL.to_vec(),
    };
    let personas = match arg::<String>(args, "--persona") {
        Some(n) => vec![Persona::parse(&n).unwrap_or_else(|| refuse("--persona: no such persona"))],
        None => Persona::ALL.to_vec(),
    };
    let seeds = match arg::<u64>(args, "--seed") {
        Some(s) => s..=s,
        None => 1..=arg(args, "--seeds").unwrap_or(1),
    };
    let only: Option<usize> = arg(args, "--level");
    let seconds = arg(args, "--seconds").unwrap_or(60);
    let mut out = Vec::new();
    for &game in &games {
        for level in (0..game.levels()).filter(|l| only.is_none_or(|o| o == l + 1)) {
            for &persona in &personas {
                for seed in seeds.clone() {
                    out.push(Session {
                        game,
                        level,
                        persona,
                        seed,
                        seconds,
                    });
                }
            }
        }
    }
    out
}

/// One run; a crash is a finding, not the end of the test.
fn attempt(s: Session) -> Verdict {
    let dir = std::env::temp_dir().join(format!(
        "klabautermann-{}-{}-{}-{}-{}",
        std::process::id(),
        s.game.name(),
        s.level,
        s.persona.name(),
        s.seed
    ));
    let progress = dir.clone();
    let verdict = std::thread::spawn(move || run(s, Some(progress)))
        .join()
        .unwrap_or_else(|_| Verdict {
            trouble: vec![("the game crashed (panic message above)".to_string(), 0)],
            ..Verdict::default()
        });
    let _ = std::fs::remove_dir_all(dir);
    verdict
}

fn report(runs: &[(Session, Verdict)]) -> String {
    let mut out = String::from("# Klabautermann's report\n\n");
    let bad = runs.iter().filter(|(_, v)| !v.trouble.is_empty()).count();
    let _ = writeln!(
        out,
        "{} runs, {bad} with trouble. In {} the level could still be won afterwards.\n",
        runs.len(),
        runs.iter().filter(|(_, v)| v.rescued).count()
    );
    for game in Game::ALL {
        let mine: Vec<&(Session, Verdict)> = runs.iter().filter(|(s, _)| s.game == game).collect();
        if mine.is_empty() {
            continue;
        }
        let _ = writeln!(out, "## {}, {} runs\n", game.name(), mine.len());
        let mut trouble: BTreeMap<&str, Vec<&Session>> = BTreeMap::new();
        for (s, v) in &mine {
            for (what, _) in &v.trouble {
                trouble.entry(what).or_default().push(s);
            }
        }
        if trouble.is_empty() {
            out.push_str("No trouble.\n");
        }
        for (what, who) in &trouble {
            let _ = writeln!(out, "- **{what}** ({} of {} runs)", who.len(), mine.len());
            if let Some(s) = who.first() {
                let _ = writeln!(out, "  - watch it: `{}`", s.watch_command());
            }
        }
        let ends: Vec<(usize, usize)> = mine
            .iter()
            .filter_map(|(s, v)| v.dead_end.map(|n| (s.level + 1, n)))
            .collect();
        if !ends.is_empty() {
            let _ = writeln!(
                out,
                "\nDead ends (the way out is Backspace), as started level: ticks to wind back: {}",
                ends.iter()
                    .map(|(l, n)| format!("{l}: {n}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        let mut keys: BTreeMap<&str, Presses> = BTreeMap::new();
        for (_, v) in &mine {
            for (k, p) in &v.presses {
                let sum = keys.entry(k).or_default();
                sum.all += p.all;
                sum.quiet += p.quiet;
            }
        }
        out.push_str("\nKeys the help line offers, and how often pressing one did nothing:\n\n");
        out.push_str("| Key | Presses | Nothing happened |\n|---|---|---|\n");
        for (k, p) in keys {
            let _ = writeln!(out, "| {k} | {} | {} |", p.all, p.quiet);
        }
        out.push('\n');
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let todo = sessions(&args);
    if todo.is_empty() {
        refuse("nothing to play: is --level in range?");
    }
    let cores = std::thread::available_parallelism().map_or(2, std::num::NonZero::get);
    let jobs = arg(&args, "--jobs")
        .unwrap_or(cores / 2)
        .clamp(1, todo.len());
    let queue = Mutex::new(todo.into_iter());
    let done = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..jobs {
            scope.spawn(|| loop {
                let next = queue.lock().ok().and_then(|mut q| q.next());
                let Some(s) = next else { return };
                let v = attempt(s);
                if let Ok(mut d) = done.lock() {
                    d.push((s, v));
                }
            });
        }
    });
    let mut runs = done.into_inner().unwrap_or_default();
    runs.sort_by_key(|(s, _)| *s);
    if runs.len() <= 12 {
        for (s, v) in &runs {
            println!("{}", describe(s, v));
        }
    }
    let text = report(&runs);
    println!("{text}");
    if let Some(path) = arg::<String>(&args, "--report") {
        if let Err(e) = std::fs::write(&path, &text) {
            refuse(&format!("cannot write {path}: {e}"));
        }
    }
    if runs.iter().any(|(_, v)| !v.trouble.is_empty()) {
        std::process::exit(1);
    }
}
