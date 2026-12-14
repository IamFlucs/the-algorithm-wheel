# La roue de l'algorithme

Roue League of Legends : tire 2 rôles au hasard et impose le champion ennemi de ta dernière ranked solo sur ce rôle.

## Pour les joueurs

**[Télécharger the-algorithm-wheel.exe](https://github.com/IamFlucs/the-algorithm-wheel/releases/latest/download/the-algorithm-wheel.exe)**
puis double-clique dessus. Rien à installer ni à configurer.

> Au premier lancement, Windows SmartScreen peut afficher « Windows a protégé votre ordinateur » (l'exe n'est
> pas signé) : clique sur « Informations complémentaires » puis « Exécuter quand même ».

- Une console s'ouvre, puis la roue apparaît dans sa propre fenêtre (Edge, Chrome, Brave ou Vivaldi en mode
  application, avec un profil séparé : ton navigateur habituel n'est pas touché).
- Elle attend que le client League soit lancé : dès que tu te connectes, elle reconnaît le compte ouvert sur
  le PC (rang, historique) via l'API locale du client. Si tu changes de compte, elle se recharge toute seule.
- **Fermer la console ferme la roue**, et fermer la roue ferme la console.
- Sans Edge/Chrome/Brave/Vivaldi, la page s'ouvre dans le navigateur par défaut (elle ne se fermera pas
  toute seule).

## Compiler

```powershell
cargo build --release
```

L'exécutable `target/release/the-algorithm-wheel.exe` contient tout (page web, runtime C) : c'est le seul
fichier à distribuer.

## Utilisation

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
| `WHEEL_PORT`       | port de la page (3000 par défaut, un port libre s'il est pris) |
| `WHEEL_NO_BROWSER` | ne pas ouvrir de fenêtre au démarrage                      |
| `LEAGUE_PATH`      | dossier d'installation de League (pour trouver le lockfile) si le client n'est pas dans `C:\Riot Games\League of Legends` |

## Structure

- `src/browser.rs` : fenêtre de la roue, fermée avec le processus (Job Object Windows).
- `src/lcu.rs` : détection du client (ligne de commande de `LeagueClientUx.exe`, sinon `lockfile`) et requêtes authentifiées.
- `src/wheel.rs` : équipe ennemie d'une partie, chaque champion placé sur son rôle.
- `src/main.rs` : serveur web (axum), état de connexion poussé à la page en temps réel (SSE).
- `web/` : la page (intégrée dans l'exécutable à la compilation).
