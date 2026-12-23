//! Serveur de développement : la vraie logique derrière l'interface, dans un
//! navigateur. Jamais livré. Écoute seulement sur cette machine.
//!
//!   cargo run -p rendlargent-core --example serveur -- [--demo] [--date 2026-12-22]
//!       [--port 4178] [--partage DOSSIER]
//!
//! `--partage` remplace la boîte de dialogue : deux serveurs sur le même dossier
//! se comportent comme deux ordinateurs.
//!
//! puis `npm run dev` dans `ui/`. Les données sont dans un dossier temporaire.

use rendlargent_core::{api::Engine, demo, sync};
use std::sync::Mutex;
use tiny_http::{Header, Method, Response, Server};

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    let after = |k: &str| {
        argv.iter()
            .position(|a| a == k)
            .and_then(|i| argv.get(i + 1))
            .cloned()
    };
    let today = after("--date").and_then(|d| d.parse().ok());
    let port = after("--port").unwrap_or_else(|| "4178".into());
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut engine = Engine::open(dir.path(), today);
    let t = engine.today();
    if argv.iter().any(|a| a == "--demo") {
        // Base neuve : la démonstration crée ses propres mois.
        drop(engine);
        std::fs::remove_file(rendlargent_core::paths::database(dir.path())).expect("base neuve");
        let mut s =
            rendlargent_core::store::Store::open(&rendlargent_core::paths::database(dir.path()))
                .expect("base");
        demo::fill(&mut s, t).expect("démonstration");
        drop(s);
        engine = Engine::open(dir.path(), today);
    }
    let shared = after("--partage");
    let engine = Mutex::new(engine);
    let server = Server::http(format!("127.0.0.1:{port}")).expect("port libre");
    println!(
        "moteur prêt : http://127.0.0.1:{port} ({})",
        dir.path().display()
    );
    for mut rq in server.incoming_requests() {
        if *rq.method() != Method::Post {
            let _ = rq.respond(Response::empty(405));
            continue;
        }
        let cmd = rq.url().trim_start_matches("/api/").to_string();
        let mut body = String::new();
        let _ = rq.as_reader().read_to_string(&mut body);
        let args = serde_json::from_str(&body).unwrap_or_default();
        sync::cycle(&engine);
        let answer = if cmd == "pick_folder" {
            let mut e = engine.lock().expect("moteur");
            shared.iter().for_each(|d| e.set_picked(d.into()));
            Ok(shared.is_some().into())
        } else {
            engine.lock().expect("moteur").dispatch(&cmd, args)
        };
        sync::cycle(&engine);
        let (code, text) = match answer {
            Ok(v) => (200, v.to_string()),
            Err(e) => (400, serde_json::to_string(&e).unwrap_or_default()),
        };
        let json = Header::from_bytes("content-type", "application/json").expect("en-tête");
        let _ = rq.respond(
            Response::from_string(text)
                .with_status_code(code)
                .with_header(json),
        );
    }
}
