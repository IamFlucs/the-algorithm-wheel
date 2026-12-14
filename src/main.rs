//! La roue de l'algorithme — serveur local (http://localhost:3000).
//!
//! Le serveur attend qu'un client League of Legends soit ouvert sur le PC, se connecte à son
//! API locale et sert la page de la roue. Aucune clé d'API Riot ni pseudo à configurer :
//! le compte utilisé est celui connecté dans le client.

mod browser;
mod lcu;
mod wheel;

use std::{convert::Infallible, sync::Arc, time::Duration};

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::{Html, IntoResponse, Response, sse::{Event, KeepAlive, Sse}},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::{Mutex, RwLock, watch};
use tokio_stream::{Stream, StreamExt, wrappers::WatchStream};

use lcu::{Lcu, Summoner};
use wheel::{Enemy, ROLES};

/// Parties demandées au client. Il renvoie tout ce qu'il garde (quelques semaines de jeu)
/// dans la limite de ce nombre ; il ignore `begIndex`, d'où une seule requête.
const HISTORY_SIZE: usize = 500;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "state", rename_all = "lowercase")]
enum Status {
    /// Aucun client League détecté.
    Waiting,
    /// Client détecté mais pas encore prêt (chargement, connexion du compte…).
    Connecting,
    Connected { summoner: Summoner },
}

#[derive(Default)]
struct RankedCache {
    puuid: String,
    /// (gameCreation, gameId) des ranked solo, de la plus récente à la plus ancienne.
    games: Vec<(i64, i64)>,
}

struct AppState {
    lcu: RwLock<Option<Arc<Lcu>>>,
    status: watch::Sender<Status>,
    ranked: Mutex<RankedCache>,
}

type Shared = Arc<AppState>;

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        // Lancé d'un double-clic : on laisse le temps de lire l'erreur avant que la console se ferme.
        eprintln!("\nErreur : {e:#}");
        eprintln!("Appuie sur Entrée pour fermer.");
        let _ = std::io::stdin().read_line(&mut String::new());
        std::process::exit(1);
    }
}

async fn run() -> anyhow::Result<()> {
    let state: Shared = Arc::new(AppState {
        lcu: RwLock::new(None),
        status: watch::Sender::new(Status::Waiting),
        ranked: Mutex::new(RankedCache::default()),
    });
    tokio::spawn(watch_client(state.clone()));

    let app = Router::new()
        .route("/", get(|| async { Html(include_str!("../web/index.html")) }))
        .route("/app.js", get(|| async { static_file("text/javascript", include_str!("../web/app.js")) }))
        .route("/favicon.ico", get(|| async {
            ([(header::CONTENT_TYPE, "image/x-icon")], include_bytes!("../assets/icon.ico").as_slice())
        }))
        .route("/style.css", get(|| async { static_file("text/css", include_str!("../web/style.css")) }))
        .route("/api/status", get(status))
        .route("/api/events", get(events))
        .route("/api/profile", get(profile))
        .route("/api/enemies", get(enemies))
        .route("/api/spin", post(spin))
        .route("/lcu/{*path}", get(lcu_asset))
        .with_state(state);

    let wanted: u16 = std::env::var("WHEEL_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(3000);
    // Port déjà pris (autre logiciel, roue déjà ouverte…) : on en prend un libre.
    let listener = match tokio::net::TcpListener::bind(("127.0.0.1", wanted)).await {
        Ok(l) => l,
        Err(_) => tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?,
    };
    let port = listener.local_addr()?.port();
    let url = format!("http://localhost:{port}/");

    println!("=========================================");
    println!("        LA ROUE DE L'ALGORITHME");
    println!("=========================================");
    println!("Page : {url}");
    println!("Fermer cette fenêtre ferme aussi la roue.\n");
    println!("En attente du client League of Legends…");

    if std::env::var_os("WHEEL_NO_BROWSER").is_none() {
        match browser::open_app_window(&url, port) {
            Some(mut window) => {
                // Le joueur ferme la fenêtre de la roue : on s'arrête aussi.
                std::thread::spawn(move || {
                    let _ = window.wait();
                    std::process::exit(0);
                });
            }
            None => {
                println!("(Edge, Chrome ou Brave introuvable : ouverture dans le navigateur par défaut.)");
                let _ = open::that(&url);
            }
        }
    }
    axum::serve(listener, app).await?;
    Ok(())
}

fn static_file(mime: &'static str, body: &'static str) -> Response {
    ([(header::CONTENT_TYPE, mime)], body).into_response()
}

/// Boucle de fond : détecte l'ouverture / la fermeture du client et le changement de compte.
async fn watch_client(state: Shared) {
    loop {
        let current = state.lcu.read().await.clone();
        let next = match current {
            None => match lcu::detect() {
                None => Status::Waiting,
                Some(creds) => match Lcu::new(creds) {
                    Ok(client) => {
                        let client = Arc::new(client);
                        *state.lcu.write().await = Some(client.clone());
                        summoner_status(&client).await
                    }
                    Err(e) => {
                        eprintln!("Client HTTP: {e}");
                        Status::Waiting
                    }
                },
            },
            Some(client) => {
                let s = summoner_status(&client).await;
                // Le client a été fermé ou relancé (nouveau port / mot de passe) ?
                if s == Status::Connecting && lcu::detect().as_ref() != Some(&client.creds) {
                    *state.lcu.write().await = None;
                    Status::Waiting
                } else {
                    s
                }
            }
        };
        state.status.send_if_modified(|old| {
            if *old == next {
                return false;
            }
            match &next {
                Status::Waiting => println!("Client League fermé — en attente…"),
                Status::Connecting => println!("Client League détecté, chargement…"),
                Status::Connected { summoner } => {
                    println!("Connecté au compte {}#{}", summoner.game_name, summoner.tag_line)
                }
            }
            *old = next;
            true
        });
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

async fn summoner_status(client: &Lcu) -> Status {
    match client.current_summoner().await {
        Ok(summoner) if !summoner.puuid.is_empty() => Status::Connected { summoner },
        _ => Status::Connecting,
    }
}

async fn status(State(state): State<Shared>) -> Json<Status> {
    Json(state.status.borrow().clone())
}

/// Server-Sent Events : la page est prévenue dès que le client s'ouvre, se ferme ou change de compte.
async fn events(State(state): State<Shared>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let stream = WatchStream::new(state.status.subscribe())
        .map(|s| Ok(Event::default().json_data(s).expect("statut sérialisable")));
    Sse::new(stream).keep_alive(KeepAlive::default())
}

type ApiResult = Result<Json<Value>, (StatusCode, String)>;

fn err(code: StatusCode, msg: impl ToString) -> (StatusCode, String) {
    (code, msg.to_string())
}

async fn connected(state: &AppState) -> Result<(Arc<Lcu>, Summoner), (StatusCode, String)> {
    let Status::Connected { summoner } = state.status.borrow().clone() else {
        return Err(err(StatusCode::SERVICE_UNAVAILABLE, "client League non connecté"));
    };
    let lcu = state.lcu.read().await.clone()
        .ok_or_else(|| err(StatusCode::SERVICE_UNAVAILABLE, "client League non connecté"))?;
    Ok((lcu, summoner))
}

async fn profile(State(state): State<Shared>) -> ApiResult {
    let (lcu, summoner) = connected(&state).await?;
    let stats = lcu.get("/lol-ranked/v1/current-ranked-stats").await.unwrap_or(Value::Null);
    let solo = &stats["queueMap"]["RANKED_SOLO_5x5"];
    let tier = solo["tier"].as_str().unwrap_or("");
    let rank = if tier.is_empty() || tier == "NONE" || tier == "UNRANKED" {
        Value::Null
    } else {
        json!({
            "tier": tier,
            "division": solo["division"].as_str().filter(|d| *d != "NA").unwrap_or(""),
            "leaguePoints": solo["leaguePoints"],
            "wins": solo["wins"],
            "losses": solo["losses"],
        })
    };
    Ok(Json(json!({ "summoner": summoner, "rank": rank })))
}

#[derive(Deserialize)]
struct EnemiesQuery {
    #[serde(default)]
    skip: usize,
}

/// Équipe ennemie de la n-ième dernière ranked solo (`skip=0` = la dernière).
async fn enemies(State(state): State<Shared>, Query(q): Query<EnemiesQuery>) -> ApiResult {
    let (lcu, summoner) = connected(&state).await?;
    let puuid = summoner.puuid.as_str();
    let bad_gateway = |e: anyhow::Error| err(StatusCode::BAD_GATEWAY, e);

    let mut cache = state.ranked.lock().await;
    // skip=0 = F5 : on relit l'historique pour prendre en compte une partie toute fraîche.
    if q.skip == 0 || cache.puuid != puuid {
        let history = lcu.match_history(puuid, HISTORY_SIZE).await.map_err(bad_gateway)?;
        let mut games: Vec<(i64, i64)> = history
            .iter()
            .filter(|g| wheel::is_ranked_solo(g))
            .filter_map(|g| Some((g["gameCreation"].as_i64().unwrap_or(0), g["gameId"].as_i64()?)))
            .collect();
        games.sort_by(|a, b| b.0.cmp(&a.0));
        *cache = RankedCache { puuid: puuid.to_string(), games };
    }

    // Une partie aux données incomplètes est sautée : on prend la suivante.
    for (index, &(creation, game_id)) in cache.games.iter().enumerate().skip(q.skip) {
        let game = lcu.game(game_id).await.map_err(bad_gateway)?;
        let Some(champions) = wheel::enemies_by_role(&game, puuid) else { continue };
        let mut list = Vec::with_capacity(5);
        for (role, id) in ROLES.iter().zip(champions) {
            list.push(Enemy { role, champion_id: id, name: lcu.champion_name(id).await });
        }
        return Ok(Json(json!({ "index": index, "gameCreation": creation, "enemies": list })));
    }
    Err(err(StatusCode::NOT_FOUND, "plus aucune partie ranked solo dans l'historique du client"))
}

/// Tirage côté serveur avec un générateur cryptographique : résultat imprévisible.
async fn spin() -> Json<Value> {
    let turns: u32 = rand::random_range(5..9);
    let offset: f64 = rand::random_range(0.0..360.0);
    Json(json!({ "degrees": f64::from(turns) * 360.0 + offset }))
}

/// Relais des images du client (icônes de champions…), qui exigent l'authentification LCU.
async fn lcu_asset(State(state): State<Shared>, Path(path): Path<String>) -> Response {
    if !path.starts_with("lol-game-data/assets/") || path.contains("..") {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Some(lcu) = state.lcu.read().await.clone() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let Ok(resp) = lcu.raw(&format!("/{path}")).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mime = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_string();
    match resp.bytes().await {
        Ok(bytes) => (
            [(header::CONTENT_TYPE, mime), (header::CACHE_CONTROL, "max-age=86400".to_string())],
            bytes,
        )
            .into_response(),
        Err(_) => StatusCode::BAD_GATEWAY.into_response(),
    }
}
