## Why

A game played on Lichess in Paperchess (`lichess-play`) leaves nothing on the tablet once `Done` is tapped: it is not in `Recent games`, cannot be stepped through, and cannot be analysed. The archive (`game-archive`), the analysis (`game-analysis`), the puzzles from mistakes (`local-puzzles`) and the export (`pdf-export`) were built so that a Lichess game could join them later: the archive spec says a later source adds optional fields under a new version, and the analysis spec already says a stored game with source `lichess` is analysable once no Lichess game is open. This change stores a finished Lichess game as an archive entry and makes the rest work for it, without weakening the rule that the local engine never runs while a Lichess game is open.

## What Changes

- **A Lichess game is stored when it ends**, from the moves the app already holds (`LiveGame`), with no extra request to Lichess. The entry is a new archive version (2, with `source: "lichess"` and a `lichess` object: game id, opponent name and rating, own rating, time control, rated flag). Stockfish games keep writing version 1; existing files are read as before, nothing is migrated.
- **Which games:** games that ended with at least two plies. An aborted game (`aborted`, `noStart`) is not stored (open question O2).
- **Result and reason** come from Lichess's `status` and `winner`: new reasons `time`, `drawn`, `abandoned` and `other` beside `checkmate`, `stalemate`, `insufficient` and `resigned`.
- **Recent games** marks a Lichess row with the text `Lichess` and shows the opponent instead of `Stockfish`; the viewer shows the opponent, the time control and the game id as text (`lichess.org/abcd1234`, not a link).
- **Strict reading of untrusted data:** a Lichess entry is checked again at load: cleaned name (`[A-Za-z0-9_-]`, 2 to 30 characters), rating 0 to 4000, game id of 8 letters and digits, time control limits, size limit, and moves replayed; a bad file is skipped like any damaged file. Same atomic write, same 50-game limit (shared with Stockfish games), same 64 KiB file limit.
- **Analysis, puzzles from mistakes and export work for a Lichess game** through the same loader, with the existing guard (`lichess_open()`). A game that has just ended is analysable only after `Done`, when no Lichess seek, game or marker is open. A Lichess game or seek that starts during an analysis stops it first (already built for seeks; this change adds the test for a game that is found again at start or adopted).
- **Export:** the PGN of a Lichess game carries the real names, ratings, `Site` (`https://lichess.org/<id>`), `Event`, `TimeControl` and `Termination`; the PDF shows the opponent line. This depends on `pdf-export` being merged and archived first.
- **Privacy:** names and ratings are stored in `games/<id>.json` only; nothing new is sent anywhere, no request is made for the PGN. An analysis file or puzzle never holds a name.

Works offline? **Yes, completely.** Storing, listing, viewing, analysing, making puzzles and exporting need no network and no account. Only the game itself (`lichess-play`) uses the network.

## Out of scope

- Importing older games of the account from Lichess (open question O1; recommended as a later change).
- Fetching the PGN, the clock times or Lichess's computer analysis from the server.
- Any engine help during a Lichess game, analysis of a running game, or puzzles during one.
- Lichess puzzles (dropped by board decision), other variants, games not played in Paperchess.
- Changes to `lichess-play`, `menu-navigation` or `game-screen-players`, or to `openspec/specs/`.
- Deleting archive entries by hand (the archive has no such function; entries leave by the 50-game limit).
- Code, QML and README changes: this PR is the plan only.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `game-archive`: storing a finished Lichess game, the version-2 entry, strict reading, row and viewer texts, the end-of-game write and its failure, old files.
- `game-analysis`: analysis of a Lichess game only once none is open; a game that starts or resumes during an analysis; removal of the analysis with the entry.
- `local-puzzles`: puzzles from mistakes in a Lichess game, with no name kept.
- `export`: names, ratings and site of a Lichess game in the PGN and PDF (added to `pdf-export`'s capability; needs it archived first).

## Impact

- `backend/src/archive` (entry, version 2, decode checks, summary), `backend/src/controller/play.rs` (write at the end of a game and at resume of an ended game), `controller/analysis.rs` (guard tests only), `backend/src/export` (headers, opponent line), `backend/src/texts`, the list and viewer QML (marker, opponent, id text), tests with recorded `gameFull`/`gameState` fixtures already in `backend/tests/fixtures/lichess/`.
- No new dependency, no new config key, no new network request.
- Order: after `lichess-play`, `pdf-export` and `game-screen-players` are archived (their specs are the base). `menu-navigation` only moves buttons; the list and viewer keep their ids.

## Open questions

- **O1 Import of older games.** `GET https://lichess.org/api/games/user/{username}` (NDJSON, `max`, `moves=true`) could fill the archive from the account. It needs the network, Lichess allows one such stream at a time and asks clients to wait a minute after a `429`, the archive holds only 50 games, and it stores other people's names for games not played here. (API details unverified; verify before building.) **Recommendation: not in this change.** Keep the entry format ready (an entry is idempotent by Lichess game id) and propose `lichess-import` later, manual (a button), at most 50 games, through the existing gate and backoff, only when signed in.
- **O2 Aborted games.** **Recommendation: not stored.** They have at most one ply per side, nothing to analyse, and would push real games out of the 50. `noStart` and `aborted` both count.
- **O3 Share of the 50 games.** **Recommendation: one shared limit**, oldest first by end time, as now. A separate limit adds a setting without a need.
- **O4 Sign out.** **Recommendation: keep the stored Lichess games on sign-out.** They are the user's local record and are removed by the 50-game limit; signing out removes only the token. If the board member prefers, a later `Delete Lichess games` button is small.
- **O5 Write failure at the end of the game.** The marker must still be released, or offline play stays locked. **Recommendation:** release, show `The game could not be added to Recent games.`, and try once more at `Done`; after that the game remains only on lichess.org (which holds it).
- **O6 Unrated games.** **Recommendation: store rated and casual games alike**, with the flag shown in the viewer.
