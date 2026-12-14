# The Algorithm Wheel

A League of Legends challenge wheel: it draws 2 random roles and makes you play, on each one, the champion
your opponent played in your last ranked solo game.

![The wheel after two spins: Middle → Syndra, Jungle → Kha'Zix](assets/screenshot.jpg)

The app connects to the League client running on your PC by itself: no Riot API key, no summoner name,
no region to set. The interface is in French (*La roue de l'algorithme*).

## For players

**[Download the-algorithm-wheel.exe](https://github.com/IamFlucs/the-algorithm-wheel/releases/latest/download/the-algorithm-wheel.exe)**
and double-click it. Nothing to install or configure.

> On first launch, Windows SmartScreen may show "Windows protected your PC" (the exe is not signed):
> click "More info", then "Run anyway".

- A console opens, then the wheel shows up in its own window (Edge, Chrome, Brave or Vivaldi in app mode,
  with a separate profile: your usual browser is left alone).
- It waits for the League client. As soon as you log in, it recognizes the account open on the PC (rank,
  match history) through the client's local API. If you switch accounts, it reloads by itself.
- **Closing the console closes the wheel**, and closing the wheel closes the console.
- Without Edge/Chrome/Brave/Vivaldi, the page opens in the default browser (and won't close by itself).

![Waiting for the League client](assets/waiting.jpg)

## How it works

- **Tourner la roue** (spin the wheel): the draw happens server-side with a cryptographic RNG. The role it
  lands on is greyed out; landing on a greyed-out slot does nothing. After 2 roles, spinning has no effect.
- **Mon champion est ban** (my champion is banned): replaces both champions with those of the previous
  ranked game, on the same roles. Can be used again as long as there are games left.
- **F5**: resets everything and re-reads the client data.

Games come from the history the client keeps (a few weeks of play, all modes). Only ranked solo/duo games
longer than 5 minutes count. If there are none, the wheel shows "?".

## Build

```powershell
cargo build --release
```

`target/release/the-algorithm-wheel.exe` contains everything (web page, C runtime, icon): it is the only file
to distribute.

## Settings

| Variable           | Purpose                                                                  |
|--------------------|--------------------------------------------------------------------------|
| `WHEEL_PORT`       | page port (3000 by default; a free port is used if it is taken)          |
| `WHEEL_NO_BROWSER` | don't open a window on startup                                           |
| `LEAGUE_PATH`      | League install folder (to find the lockfile) if the client is not in `C:\Riot Games\League of Legends` |

## Layout

- `src/browser.rs`: the wheel window, closed together with the process (Windows Job Object).
- `src/lcu.rs`: client detection (`LeagueClientUx.exe` command line, else `lockfile`) and authenticated requests.
- `src/wheel.rs`: a game's enemy team, each champion put on its role.
- `src/main.rs`: web server (axum); connection status pushed to the page in real time (SSE).
- `web/`: the page (embedded into the executable at build time).
