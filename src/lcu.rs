//! Connexion au client League of Legends (LCU = League Client Update).
//!
//! Le client expose une API REST locale en HTTPS sur 127.0.0.1, protégée par un mot de passe
//! qui change à chaque lancement. On les récupère comme les outils de la communauté
//! (lcu-driver, league-connect…) :
//!   1. la ligne de commande du processus `LeagueClientUx.exe`
//!      (`--app-port=…` et `--remoting-auth-token=…`) ;
//!   2. à défaut, le fichier `lockfile` du dossier d'installation
//!      (`LeagueClient:pid:port:password:https`).

use std::{collections::HashMap, path::PathBuf, time::Duration};

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

const PROCESS_NAMES: [&str; 2] = ["LeagueClientUx.exe", "LeagueClientUx"];
const DEFAULT_INSTALL_DIRS: [&str; 2] = [
    r"C:\Riot Games\League of Legends",
    "/Applications/League of Legends.app/Contents/LoL",
];

#[derive(Debug, Clone, PartialEq)]
pub struct Credentials {
    pub port: u16,
    pub password: String,
}

/// Cherche un client League ouvert. `None` = pas (encore) de client.
pub fn detect() -> Option<Credentials> {
    let mut sys = System::new().ok()?;
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_cmd(UpdateKind::Always)
            .with_exe(UpdateKind::Always),
    );

    let mut install_dirs: Vec<PathBuf> = Vec::new();
    for process in sys.processes().values() {
        let name = process.name().to_string_lossy();
        if !PROCESS_NAMES.iter().any(|n| name.eq_ignore_ascii_case(n)) {
            continue;
        }
        let args: Vec<String> = process
            .cmd()
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        if let Some(creds) = from_args(&args) {
            return Some(creds);
        }
        // Ligne de commande illisible (client lancé en admin…) : on tente le lockfile.
        if let Some(dir) = arg_value(&args, "--install-directory=") {
            install_dirs.push(dir.into());
        }
        if let Some(dir) = process.exe().and_then(|p| p.parent()) {
            install_dirs.push(dir.to_path_buf());
        }
        if let Ok(dir) = std::env::var("LEAGUE_PATH") {
            install_dirs.push(dir.into());
        }
        install_dirs.extend(DEFAULT_INSTALL_DIRS.iter().map(PathBuf::from));
    }

    install_dirs.iter().find_map(|dir| {
        let content = std::fs::read_to_string(dir.join("lockfile")).ok()?;
        parse_lockfile(&content)
    })
}

fn arg_value<'a>(args: &'a [String], prefix: &str) -> Option<&'a str> {
    args.iter()
        .find_map(|a| a.trim_matches('"').strip_prefix(prefix))
}

fn from_args(args: &[String]) -> Option<Credentials> {
    let port = arg_value(args, "--app-port=")?.parse().ok()?;
    let password = arg_value(args, "--remoting-auth-token=")?.to_string();
    Some(Credentials { port, password })
}

fn parse_lockfile(content: &str) -> Option<Credentials> {
    let parts: Vec<&str> = content.trim().split(':').collect();
    if parts.len() < 5 {
        return None;
    }
    Some(Credentials {
        port: parts[2].parse().ok()?,
        password: parts[3].to_string(),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Summoner {
    pub puuid: String,
    #[serde(default)]
    pub game_name: String,
    #[serde(default)]
    pub tag_line: String,
    #[serde(default)]
    pub display_name: String,
}

/// Client HTTP authentifié vers l'API locale du client League.
pub struct Lcu {
    pub creds: Credentials,
    http: reqwest::Client,
    champions: tokio::sync::OnceCell<HashMap<i64, String>>,
}

impl Lcu {
    pub fn new(creds: Credentials) -> Result<Self> {
        let http = reqwest::Client::builder()
            // Le LCU utilise un certificat auto-signé par Riot, uniquement sur 127.0.0.1.
            .danger_accept_invalid_certs(true)
            .timeout(Duration::from_secs(10))
            .build()?;
        Ok(Self {
            creds,
            http,
            champions: tokio::sync::OnceCell::new(),
        })
    }

    fn url(&self, path: &str) -> String {
        format!("https://127.0.0.1:{}{}", self.creds.port, path)
    }

    pub async fn raw(&self, path: &str) -> Result<reqwest::Response> {
        let resp = self
            .http
            .get(self.url(path))
            .basic_auth("riot", Some(&self.creds.password))
            .send()
            .await?;
        if !resp.status().is_success() {
            bail!("LCU {path} -> {}", resp.status());
        }
        Ok(resp)
    }

    pub async fn get(&self, path: &str) -> Result<Value> {
        Ok(self.raw(path).await?.json().await?)
    }

    pub async fn current_summoner(&self) -> Result<Summoner> {
        let v = self.get("/lol-summoner/v1/current-summoner").await?;
        Ok(serde_json::from_value(v)?)
    }

    pub async fn champion_name(&self, id: i64) -> String {
        let map = self
            .champions
            .get_or_init(|| async {
                let Ok(list) = self.get("/lol-game-data/assets/v1/champion-summary.json").await else {
                    return HashMap::new();
                };
                list.as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|c| Some((c["id"].as_i64()?, c["name"].as_str()?.to_string())))
                    .collect()
            })
            .await;
        map.get(&id).cloned().unwrap_or_else(|| format!("#{id}"))
    }

    /// Historique de parties gardé par le client, du plus récent au plus ancien.
    pub async fn match_history(&self, puuid: &str, max: usize) -> Result<Vec<Value>> {
        let v = self
            .get(&format!(
                "/lol-match-history/v1/products/lol/{puuid}/matches?begIndex=0&endIndex={max}"
            ))
            .await?;
        v["games"]["games"]
            .as_array()
            .cloned()
            .ok_or_else(|| anyhow!("historique illisible"))
    }

    pub async fn game(&self, game_id: i64) -> Result<Value> {
        self.get(&format!("/lol-match-history/v1/games/{game_id}"))
            .await
            .context("détail de partie")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cmdline() {
        let args: Vec<String> = [
            "LeagueClientUx.exe",
            "--riotclient-auth-token=xyz",
            "--app-port=54321",
            "\"--remoting-auth-token=abcDEF_123\"",
        ]
        .map(String::from)
        .into();
        assert_eq!(
            from_args(&args),
            Some(Credentials { port: 54321, password: "abcDEF_123".into() })
        );
    }

    #[test]
    fn parses_lockfile() {
        assert_eq!(
            parse_lockfile("LeagueClient:1234:61000:s3cr3t:https\n"),
            Some(Credentials { port: 61000, password: "s3cr3t".into() })
        );
        assert_eq!(parse_lockfile("garbage"), None);
    }
}
