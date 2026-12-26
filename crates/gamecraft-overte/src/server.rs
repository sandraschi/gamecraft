//! The host: one HTTP and WebSocket endpoint, one shared [`Session`].
//!
//! `GET /world.json` is the scene file to import or open, `/world.js` its script; `/model/*.glb`,
//! `/sound/*.wav` and `/sky.png` are what they load, `/play` is the game socket. Visitors can only point at a cell or press one
//! of a few buttons; anything else they send is dropped.

use crate::scene::{file_name, Scene};
use crate::session::{Event, Session};
use glam::{Quat, Vec3};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tungstenite::protocol::WebSocketConfig;

const WORLD_JS: &str = include_str!("../assets/world.js");
const SOUNDS: [(&str, &[u8]); 5] = [
    ("tick", include_bytes!("../../../docs/sounds/tick.wav")),
    ("tock", include_bytes!("../../../docs/sounds/tock.wav")),
    ("unwind", include_bytes!("../../../docs/sounds/unwind.wav")),
    (
        "tower_bell",
        include_bytes!("../../../docs/sounds/tower_bell.wav"),
    ),
    (
        "win_chime",
        include_bytes!("../../../docs/sounds/win_chime.wav"),
    ),
];
/// Visitors at once.
const MAX_VISITORS: usize = 32;
/// Connections at once, visitors and downloads together.
const MAX_CONNECTIONS: usize = 128;

/// The game and everyone connected to it.
struct Hall {
    game: Session,
    scene: Scene,
    facing: Quat,
    visitors: Vec<(u64, Sender<String>)>,
    next: u64,
    files: HashMap<String, Arc<Vec<u8>>>,
}

impl Hall {
    fn new(game: Session) -> Self {
        let scene = Scene::new(game.floor(), game.climbs);
        let mut hall = Self {
            scene,
            game,
            facing: Quat::IDENTITY,
            visitors: Vec::new(),
            next: 0,
            files: HashMap::new(),
        };
        hall.keep_files();
        hall
    }

    fn keep_files(&mut self) {
        // older floors stay available: a client may still be loading them
        for (name, model) in &self.scene.models {
            self.files
                .entry(file_name(name, model))
                .or_insert_with(|| Arc::new(model.bytes.clone()));
        }
    }

    fn state(&self, event: Event) -> Value {
        let g = &self.game;
        let poses = |s| -> Vec<Value> {
            self.scene
                .poses(g.floor(), s, self.facing)
                .into_iter()
                .map(|p| p.map_or(Value::Null, crate::scene::Pose::json))
                .collect()
        };
        let sounds: &[&str] = match event {
            Event::Tick if g.ticks.is_multiple_of(2) => &["tick"],
            Event::Tick => &["tock"],
            Event::Unwound => &["unwind"],
            Event::Won => &["tower_bell", "win_chime"],
            Event::Quiet => &[],
        };
        let hint = if g.done() {
            format!("Done in {} ticks. The clock starts again soon.", g.ticks)
        } else if event == Event::Unwound {
            "The clock unwound a tick. Look before you step.".to_string()
        } else if g.running {
            "The clock runs. Point where to step next.".to_string()
        } else {
            "Point at a landing to step, at the apprentice to wait.".to_string()
        };
        let speed = if g.running {
            (g.pace * 800.0).min(700.0)
        } else {
            500.0
        };
        json!({
            "type": "state",
            "from": poses(&g.prev),
            "to": poses(&g.now),
            "ms": speed,
            "panel": format!("Uhrwerk, floor {}: {}\nTick {}   Par {}\n{hint}\nReach the golden stair.",
                g.index + 1, g.floor().name, g.ticks, g.par),
            "sounds": sounds,
            "sound_at": [0.0, 2.0, 0.0],
            // for tests and tools; the client does not use these
            "tick": g.ticks, "floor": g.index + 1, "at": [g.now.x, g.now.y],
            "running": g.running, "done": g.done(),
        })
    }

    fn tell(&mut self, message: &Value) {
        let text = message.to_string();
        self.visitors
            .retain(|(_, tx)| tx.send(text.clone()).is_ok());
    }

    fn happened(&mut self, event: Event, floor_before: usize) {
        if self.game.index != floor_before {
            self.scene = Scene::new(self.game.floor(), self.game.climbs);
            self.keep_files();
            self.facing = Quat::IDENTITY;
            let scene = self.scene.json(self.game.floor());
            self.tell(&scene);
        }
        let step = Vec3::new(
            f32::from(i16::try_from(self.game.now.x - self.game.prev.x).unwrap_or(0)),
            0.0,
            f32::from(i16::try_from(self.game.now.y - self.game.prev.y).unwrap_or(0)),
        );
        if event == Event::Tick && step.length_squared() > 0.0 {
            self.facing = Quat::from_rotation_y(step.x.atan2(step.z));
        }
        let state = self.state(event);
        self.tell(&state);
    }

    fn message(&mut self, text: &str) {
        let Ok(m) = serde_json::from_str::<Value>(text) else {
            return;
        };
        let floor = self.game.index;
        let event = match (m["type"].as_str(), m["name"].as_str()) {
            (Some("cell"), _) => {
                let axis = |k: &str| m[k].as_i64().and_then(|v| i32::try_from(v).ok());
                match (axis("x"), axis("y")) {
                    (Some(x), Some(y)) if x.abs() < 1000 && y.abs() < 1000 => self.game.point(x, y),
                    _ => None,
                }
            }
            (Some("button"), Some("wait")) => {
                let at = self.game.now;
                self.game.point(at.x, at.y)
            }
            (Some("button"), Some("clock")) => Some(self.game.toggle()),
            (Some("button"), Some("back")) => self.game.wind_back(),
            (Some("button"), Some("restart")) => Some(self.game.restart()),
            _ => None,
        };
        if let Some(event) = event {
            self.happened(event, floor);
        }
    }
}

/// A running host.
#[derive(Clone)]
pub struct Host {
    hall: Arc<Mutex<Hall>>,
    addr: SocketAddr,
    sky: Arc<Vec<u8>>,
    busy: Arc<std::sync::atomic::AtomicUsize>,
}

fn lock(hall: &Mutex<Hall>) -> MutexGuard<'_, Hall> {
    hall.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Host {
    /// Listen and run the game in background threads.
    ///
    /// # Errors
    ///
    /// Returns the reason when the address cannot be bound.
    pub fn start(bind: SocketAddr, game: Session) -> std::io::Result<Self> {
        let listener = TcpListener::bind(bind)?;
        let host = Self {
            hall: Arc::new(Mutex::new(Hall::new(game))),
            addr: listener.local_addr()?,
            sky: Arc::new(crate::sky::png()),
            busy: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
        };
        let clock = host.clone();
        std::thread::spawn(move || clock.run_clock());
        let door = host.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                use std::sync::atomic::Ordering::SeqCst;
                if door.busy.fetch_add(1, SeqCst) >= MAX_CONNECTIONS {
                    door.busy.fetch_sub(1, SeqCst);
                    continue;
                }
                let one = door.clone();
                std::thread::spawn(move || {
                    one.answer(stream);
                    one.busy.fetch_sub(1, SeqCst);
                });
            }
        });
        Ok(host)
    }

    /// Where it listens.
    #[must_use]
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    fn run_clock(&self) {
        let mut last = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(10));
            let dt = last.elapsed().as_secs_f32();
            last = Instant::now();
            let mut hall = lock(&self.hall);
            let floor = hall.game.index;
            if let Some(event) = hall.game.advance(dt) {
                hall.happened(event, floor);
            }
        }
    }

    fn answer(&self, mut stream: TcpStream) {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(20)));
        let Some(head) = peek_head(&stream) else {
            return;
        };
        let mut lines = head.split("\r\n");
        let mut first = lines.next().unwrap_or("").split_whitespace();
        let method = first.next().unwrap_or("");
        let path = first
            .next()
            .and_then(|t| t.split('?').next())
            .unwrap_or("/");
        let header = |name: &str| {
            head.split("\r\n")
                .skip(1)
                .filter_map(|l| l.split_once(':'))
                .find(|(k, _)| k.trim().eq_ignore_ascii_case(name))
                .map(|(_, v)| v.trim().to_string())
        };
        if path == "/play" && header("upgrade").is_some_and(|v| v.eq_ignore_ascii_case("websocket"))
        {
            self.play(stream);
            return;
        }
        let mut sink = vec![0_u8; head.len()];
        let _ = stream.read_exact(&mut sink);
        if method != "GET" && method != "HEAD" {
            respond(&mut stream, 405, "text/plain", b"GET only", false);
            return;
        }
        let whole = method == "GET";
        let host = header("host").filter(|h| {
            // it ends up inside a script: nothing but a plain host and port may pass
            h.chars()
                .all(|c| c.is_ascii_alphanumeric() || ".-:[]".contains(c))
        });
        let host = host.unwrap_or_else(|| self.addr.to_string());
        match path {
            "/world.json" => {
                let world = lock(&self.hall).scene.world(&host).to_string();
                respond(
                    &mut stream,
                    200,
                    "application/json",
                    world.as_bytes(),
                    whole,
                );
            }
            "/world.js" => {
                let js = WORLD_JS.replace("GAMECRAFT_HOST", &host);
                respond(
                    &mut stream,
                    200,
                    "application/javascript",
                    js.as_bytes(),
                    whole,
                );
            }
            "/sky.png" => respond(&mut stream, 200, "image/png", &self.sky, whole),
            "/health" => respond(
                &mut stream,
                200,
                "application/json",
                b"{\"ok\":true}",
                whole,
            ),
            _ => {
                let model = path
                    .strip_prefix("/model/")
                    .and_then(|n| lock(&self.hall).files.get(n).cloned());
                let sound = path
                    .strip_prefix("/sound/")
                    .and_then(|n| n.strip_suffix(".wav"))
                    .and_then(|n| SOUNDS.iter().find(|(name, _)| *name == n));
                if let Some(bytes) = model {
                    respond(&mut stream, 200, "model/gltf-binary", &bytes, whole);
                } else if let Some((_, bytes)) = sound {
                    respond(&mut stream, 200, "audio/wav", bytes, whole);
                } else {
                    respond(&mut stream, 404, "text/plain", b"not found", whole);
                }
            }
        }
    }

    fn play(&self, stream: TcpStream) {
        let config = WebSocketConfig::default()
            .max_message_size(Some(4096))
            .max_frame_size(Some(4096));
        let Ok(mut ws) = tungstenite::accept_with_config(stream, Some(config)) else {
            return;
        };
        let _ = ws
            .get_mut()
            .set_read_timeout(Some(Duration::from_millis(15)));
        let (tx, rx): (Sender<String>, Receiver<String>) = channel();
        let me = {
            let mut hall = lock(&self.hall);
            if hall.visitors.len() >= MAX_VISITORS {
                return;
            }
            let _ = tx.send(hall.scene.json(hall.game.floor()).to_string());
            let _ = tx.send(hall.state(Event::Quiet).to_string());
            hall.next += 1;
            let me = hall.next;
            hall.visitors.push((me, tx));
            println!("visitor {me} is in, {} here", hall.visitors.len());
            me
        };
        'talk: loop {
            while let Ok(text) = rx.try_recv() {
                if ws.send(tungstenite::Message::text(text)).is_err() {
                    break 'talk;
                }
            }
            match ws.read() {
                Ok(m) if m.is_close() => break,
                Ok(m) => {
                    if let Ok(text) = m.to_text() {
                        lock(&self.hall).message(text);
                    }
                }
                Err(tungstenite::Error::Io(e))
                    if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(_) => break,
            }
        }
        let mut hall = lock(&self.hall);
        hall.visitors.retain(|(id, _)| *id != me);
        println!("visitor {me} left, {} here", hall.visitors.len());
    }
}

/// Read, without consuming, up to the end of the request head.
fn peek_head(stream: &TcpStream) -> Option<String> {
    let mut buf = vec![0_u8; 8192];
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        let n = stream.peek(&mut buf).ok()?;
        if n == 0 {
            return None;
        }
        if let Some(at) = buf[..n].windows(4).position(|w| w == b"\r\n\r\n") {
            return std::str::from_utf8(&buf[..at + 4]).ok().map(str::to_string);
        }
        if n == buf.len() || Instant::now() >= end {
            return None;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn respond(stream: &mut TcpStream, status: u16, kind: &str, body: &[u8], whole: bool) {
    let reason = match status {
        200 => "OK",
        405 => "Method Not Allowed",
        _ => "Not Found",
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n",
        body.len()
    );
    if whole {
        let _ = stream.write_all(body);
    }
    let _ = stream.flush();
}

#[cfg(test)]
mod tests {
    use super::*;
    use gamecraft_sim::clockwork::{solve, Action, Rules};

    fn host() -> Option<Host> {
        let game = Session::new(0, 0.3).ok()?;
        Host::start(SocketAddr::from(([127, 0, 0, 1], 0)), game).ok()
    }

    fn get(host: &Host, request: &str) -> Vec<u8> {
        let mut out = Vec::new();
        if let Ok(mut s) = TcpStream::connect(host.addr()) {
            let _ = s.write_all(request.as_bytes());
            let _ = s.read_to_end(&mut out);
        }
        out
    }

    #[test]
    fn a_visitor_loads_the_world_and_climbs_the_floor() {
        let Some(host) = host() else {
            unreachable!("no host");
        };
        let address = format!("ws://{}/play", host.addr());
        let Ok((mut ws, _)) = tungstenite::connect(address) else {
            unreachable!("no socket");
        };
        let mut read = |want: &str| -> Value {
            loop {
                let text = ws.read().map_or_default(|m| m.to_string());
                let v: Value = serde_json::from_str(&text).unwrap_or_default();
                assert!(!v.is_null(), "socket closed while waiting for {want}");
                if v["type"] == want {
                    return v;
                }
            }
        };
        let scene = read("scene");
        let first = read("state");
        assert_eq!(first["tick"], 0);
        for model in scene["models"].as_object().into_iter().flatten() {
            let file = model.1["file"].as_str().unwrap_or("");
            let reply = get(
                &host,
                &format!("GET /model/{file} HTTP/1.1\r\nHost: x\r\n\r\n"),
            );
            assert!(reply.starts_with(b"HTTP/1.1 200"), "{file}");
            assert!(reply.windows(4).any(|w| w == b"glTF"), "{file}");
        }
        let game = lock(&host.hall).game.clone();
        let (mut x, mut y) = (game.now.x, game.now.y);
        let answer = solve(game.floor(), Rules::default()).unwrap_or_default();
        let mut last = first;
        let Ok((mut other, _)) = tungstenite::connect(format!("ws://{}/play", host.addr())) else {
            unreachable!("no second socket");
        };
        for a in answer {
            if let Action::Step(dx, dy) = a {
                x += dx;
                y += dy;
            }
            // the second visitor points, the first one sees it
            let _ = other.send(tungstenite::Message::text(
                json!({ "type": "cell", "x": x, "y": y }).to_string(),
            ));
            last = read("state");
            assert_eq!(last["at"], json!([x, y]));
        }
        assert_eq!(last["done"], true);
        assert_eq!(last["sounds"], json!(["tower_bell", "win_chime"]));
    }

    #[test]
    fn the_script_gets_the_address_it_was_asked_for_and_nothing_else() {
        let Some(host) = host() else {
            unreachable!("no host");
        };
        let ask = |name: &str| {
            String::from_utf8_lossy(&get(
                &host,
                &format!("GET /world.js HTTP/1.1\r\nHost: {name}\r\n\r\n"),
            ))
            .into_owned()
        };
        assert!(ask("goliath:14122").contains("var HOST = \"goliath:14122\""));
        let bad = ask("x\"; Window.alert(1); \"");
        assert!(!bad.contains("alert"));
        assert!(bad.contains(&format!("var HOST = \"{}\"", host.addr())));
        let world = get(
            &host,
            "GET /world.json HTTP/1.1\r\nHost: goliath:14122\r\n\r\n",
        );
        let world = String::from_utf8_lossy(&world).into_owned();
        assert!(world.contains("http://goliath:14122/world.js\""));
        assert!(world.contains("http://goliath:14122/model/shaft-"));
        assert!(get(&host, "GET /model/../x HTTP/1.1\r\n\r\n").starts_with(b"HTTP/1.1 404"));
        assert!(get(&host, "POST /world.js HTTP/1.1\r\n\r\n").starts_with(b"HTTP/1.1 405"));
    }

    #[test]
    fn nonsense_from_a_visitor_changes_nothing() {
        let Ok(game) = Session::new(0, 1.0) else {
            unreachable!("no floor");
        };
        let mut hall = Hall::new(game);
        let before = hall.game.now;
        for text in [
            "",
            "[]",
            "{}",
            "{\"type\":\"cell\"}",
            "{\"type\":\"cell\",\"x\":1e99,\"y\":0}",
            "{\"type\":\"cell\",\"x\":2147483647,\"y\":-2147483648}",
            "{\"type\":\"button\",\"name\":\"format c:\"}",
        ] {
            hall.message(text);
        }
        assert_eq!((hall.game.now, hall.game.ticks), (before, 0));
        // and a real button does what it says
        hall.message("{\"type\":\"button\",\"name\":\"wait\"}");
        assert_eq!(hall.game.ticks, 1);
        hall.message("{\"type\":\"button\",\"name\":\"back\"}");
        assert_eq!((hall.game.now, hall.game.ticks), (before, 0));
    }
}
