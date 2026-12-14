# La roue de l'algorithme

Roue League of Legends : tire 2 rôles au hasard et impose le champion ennemi de ta dernière ranked solo sur ce rôle.

## Lancer

```powershell
cargo run --release
```

La page s'ouvre sur http://localhost:3000. Elle attend que le client League soit lancé : dès que tu te
connectes, elle reconnaît le compte ouvert sur le PC (rang, historique) via l'API locale du client (LCU).
Aucune clé d'API, aucun pseudo ni région à configurer. Si tu changes de compte, la page se recharge toute seule.

- **Tourner la roue** : tirage aléatoire côté serveur (générateur cryptographique). Le champion tiré se grise ;
  retomber sur une case grisée ne fait rien. Après 2 rôles, la roue n'a plus d'effet.
- **Mon champion est ban** : remplace les 2 champions par ceux de la ranked précédente, sur les mêmes rôles.
  Réutilisable tant qu'il reste des parties.
- **F5** : remet tout à zéro et relit les données du client.

## Historique utilisé

Les parties viennent de l'historique gardé par le client (plusieurs semaines de jeu, tous modes confondus).
Seules les ranked solo/duo de plus de 5 minutes comptent. Si aucune n'y figure, la roue affiche des « ? ».

## Réglages

| Variable           | Rôle                                                       |
|--------------------|------------------------------------------------------------|
| `WHEEL_PORT`       | port de la page (3000 par défaut)                          |
| `WHEEL_NO_BROWSER` | ne pas ouvrir le navigateur au démarrage                   |
| `LEAGUE_PATH`      | dossier d'installation de League (pour trouver le lockfile) si le client n'est pas dans `C:\Riot Games\League of Legends` |

## Structure

- `src/lcu.rs` : détection du client (ligne de commande de `LeagueClientUx.exe`, sinon `lockfile`) et requêtes authentifiées.
- `src/wheel.rs` : équipe ennemie d'une partie, chaque champion placé sur son rôle.
- `src/main.rs` : serveur web (axum), état de connexion poussé à la page en temps réel (SSE).
- `web/` : la page (intégrée dans l'exécutable à la compilation).
