//! Logique « métier » : trouver l'équipe ennemie d'une partie et placer chaque champion sur son rôle.

use serde::Serialize;
use serde_json::Value;

/// Ordre fixe des rôles sur la roue : top > jgl > mid > adc > supp.
pub const ROLES: [&str; 5] = ["Top", "Jungle", "Middle", "Bottom", "Support"];
pub const RANKED_SOLO_QUEUE: i64 = 420;
const SMITE: i64 = 11;
/// En dessous, c'est un remake : on ignore la partie.
const MIN_DURATION_SECS: i64 = 300;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Enemy {
    pub role: &'static str,
    pub champion_id: i64,
    pub name: String,
}

/// Une partie de l'historique est-elle une ranked solo/duo jouée jusqu'au bout ?
pub fn is_ranked_solo(game: &Value) -> bool {
    game["queueId"].as_i64() == Some(RANKED_SOLO_QUEUE)
        && game["gameDuration"].as_i64().unwrap_or(i64::MAX) >= MIN_DURATION_SECS
}

/// Les 5 champions ennemis (championId) dans l'ordre de `ROLES`.
pub fn enemies_by_role(game: &Value, my_puuid: &str) -> Option<[i64; 5]> {
    let my_pid = game["participantIdentities"]
        .as_array()?
        .iter()
        .find(|p| p["player"]["puuid"].as_str() == Some(my_puuid))?["participantId"]
        .as_i64()?;
    let participants = game["participants"].as_array()?;
    let my_team = participants
        .iter()
        .find(|p| p["participantId"].as_i64() == Some(my_pid))?["teamId"]
        .as_i64()?;
    let enemies: Vec<&Value> = participants
        .iter()
        .filter(|p| p["teamId"].as_i64() != Some(my_team))
        .collect();
    assign_roles(&enemies)
}

/// Les rôles annoncés peuvent être faux ou vides ("NONE") : on score chaque joueur pour chaque
/// rôle, puis on garde la meilleure répartition parmi les 120 permutations possibles
/// (chaque rôle reçoit exactement un champion).
fn assign_roles(enemies: &[&Value]) -> Option<[i64; 5]> {
    if enemies.len() != 5 {
        return None;
    }
    let scores: Vec<[i32; 5]> = enemies.iter().map(|p| role_scores(p)).collect();
    let mut best = ([0usize, 1, 2, 3, 4], i32::MIN);
    permute(&mut [0, 1, 2, 3, 4], 0, &mut |perm| {
        // perm[role] = index du joueur
        let s: i32 = (0..5).map(|role| scores[perm[role]][role]).sum();
        if s > best.1 {
            best = (*perm, s);
        }
    });
    let mut out = [0i64; 5];
    for (role, &player) in best.0.iter().enumerate() {
        out[role] = enemies[player]["championId"].as_i64()?;
    }
    Some(out)
}

fn role_scores(p: &Value) -> [i32; 5] {
    let lane = p["timeline"]["lane"].as_str().unwrap_or("");
    let role = p["timeline"]["role"].as_str().unwrap_or("");
    let has_smite =
        p["spell1Id"].as_i64() == Some(SMITE) || p["spell2Id"].as_i64() == Some(SMITE);

    let mut s = [0; 5];
    match lane {
        "TOP" => s[0] += 10,
        "JUNGLE" => s[1] += 10,
        "MIDDLE" | "MID" => s[2] += 10,
        "BOTTOM" | "BOT" => {
            s[3] += 5;
            s[4] += 5;
        }
        _ => {}
    }
    match role {
        "DUO_CARRY" | "CARRY" => s[3] += 8,
        "DUO_SUPPORT" | "SUPPORT" => s[4] += 8,
        _ => {}
    }
    if has_smite {
        s[1] += 20;
    }
    s
}

fn permute(arr: &mut [usize; 5], k: usize, f: &mut impl FnMut(&[usize; 5])) {
    if k == arr.len() {
        f(arr);
        return;
    }
    for i in k..arr.len() {
        arr.swap(k, i);
        permute(arr, k + 1, f);
        arr.swap(k, i);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn player(pid: i64, team: i64, champ: i64, lane: &str, role: &str, smite: bool) -> Value {
        json!({
            "participantId": pid, "teamId": team, "championId": champ,
            "spell1Id": 4, "spell2Id": if smite { 11 } else { 14 },
            "timeline": { "lane": lane, "role": role }
        })
    }

    fn game(enemies: Vec<Value>) -> Value {
        let mut participants = vec![player(1, 100, 1, "TOP", "SOLO", false)];
        participants.extend(enemies);
        json!({
            "queueId": 420, "gameDuration": 1800,
            "participantIdentities": [
                { "participantId": 1, "player": { "puuid": "me" } },
                { "participantId": 6, "player": { "puuid": "x" } }
            ],
            "participants": participants
        })
    }

    #[test]
    fn assigns_clean_lanes() {
        let g = game(vec![
            player(6, 200, 555, "BOTTOM", "DUO_SUPPORT", false),
            player(7, 200, 134, "MIDDLE", "SOLO", false),
            player(8, 200, 233, "JUNGLE", "NONE", true),
            player(9, 200, 222, "BOTTOM", "DUO_CARRY", false),
            player(10, 200, 122, "TOP", "SOLO", false),
        ]);
        assert_eq!(enemies_by_role(&g, "me"), Some([122, 233, 134, 222, 555]));
    }

    #[test]
    fn fills_unknown_lanes_and_uses_smite() {
        let g = game(vec![
            player(6, 200, 10, "NONE", "NONE", true), // smite -> jungle
            player(7, 200, 20, "TOP", "SOLO", false),
            player(8, 200, 30, "MIDDLE", "SOLO", false),
            player(9, 200, 40, "BOTTOM", "DUO_CARRY", false),
            player(10, 200, 50, "NONE", "NONE", false), // dernier rôle libre -> support
        ]);
        assert_eq!(enemies_by_role(&g, "me"), Some([20, 10, 30, 40, 50]));
    }

    #[test]
    fn ranked_filter() {
        assert!(is_ranked_solo(&json!({"queueId": 420, "gameDuration": 1500})));
        assert!(!is_ranked_solo(&json!({"queueId": 420, "gameDuration": 200})));
        assert!(!is_ranked_solo(&json!({"queueId": 440, "gameDuration": 1500})));
    }
}
