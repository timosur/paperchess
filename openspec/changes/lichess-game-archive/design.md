## Context

Built and merged: `game-archive` (entries `games/<16 hex>.json`, version 1, `Source::Stockfish`, strict `decode`, 50 games, 64 KiB), `game-analysis` (`analysis/<id>.json`, guard `lichess_open()` = `lichess_mode()` = a lock marker exists or the screen is Seek or Game), `local-puzzles` (`puzzles/mine.json`), `lichess-play` (`LiveGame` holds the moves, players and status; `play_end_check` deletes the marker when the game is over; the screen stays on the result until `Done`, which `menu-navigation` replaces by `Back`). `pdf-export` exports an archived game. Lichess data is untrusted (`AGENTS.md`); `lichess/wire.rs` already cleans names (`clean_name`), ratings and ids, and `Status` maps every status word.

## Decisions

**D1. One entry per Lichess game, version 2, written when the game ends.** `play_end_check` (the game became over) builds an `Entry` from `LiveGame` and writes it before the marker is deleted, with the same atomic write as today. Moves are replayed through `shakmaty` and written as standard UCI (castling as the king's two squares), whatever notation the stream used. The same happens when a game that ended while the app was closed is found again (resume) and when the app restarts between the end and the write (the marker still exists, the stream says the game is over). *Why:* the end is the only moment the data is certain; no request is needed, so it works offline and sends nothing.

**D2. File id and idempotence.** The file id is 16 hex characters derived from the Lichess game id (FNV-1a 64 of `lichess:<id>`, written as hex), so `is_game_id` and the name check still hold and a second write of the same game replaces the first (the archive already handles "archived twice"). The Lichess id is also in the file. *Why:* a resume after a crash between end and marker deletion cannot create two entries.

**D3. Format.** Version 1 files stay as they are and are written as before for Stockfish games. Version 2 adds `source: "lichess"` and an object:

```json
{"version":2,"id":"<16 hex>","source":"lichess","colour":"white","startFen":"…","moves":["e2e4"],
 "result":"black","reason":"time","endedAt":1767225600,
 "lichess":{"gameId":"abcd1234","opponent":"Bob","opponentRating":1832,"ownRating":1710,
            "rated":true,"initialSecs":600,"incrementSecs":5}}
```

`strength` is absent in version 2 (it is required in version 1 for Stockfish). `deny_unknown_fields` stays; version 1 with `source` `lichess` or with a `lichess` object is damaged. Version 2 with `source` `stockfish` is damaged (Stockfish games keep version 1). `Reason` gets `time`, `drawn`, `abandoned`, `other`. Old files need no migration; the version number is the only switch, so no field is optional-by-guess.

**D4. Mapping of Lichess's status** (the same table feeds the game screen's result text): `mate`→`checkmate`; `resign`→`resigned` (the winner says who); `stalemate`→`stalemate`; `draw`→`drawn` (agreement, repetition or fifty moves by claim: the status does not say which); `insufficientMaterialClaim`→`insufficient`; `outoftime`→`time`; `timeout`→`abandoned` (a player left); `cheat`, `unknownFinish`, `variantEnd`, unknown words→`other`. `aborted` and `noStart` (and any end with fewer than two plies) are not stored. A `winner` that is missing for a decisive status, or `draw` with a winner, makes the game `other` with the result from the position if it is decided, else `Draw`.

**D5. Strict reading.** `decode` checks a version-2 entry again, although the app wrote it: name `[A-Za-z0-9_-]`, 2 to 30 bytes, rating 0..=4000 or absent, game id 8 letters and digits, `initialSecs` ≤ 10800, `incrementSecs` ≤ 180, at most 1000 plies, and the result fits the reason where the position can tell (`checkmate`, `stalemate`, `insufficient` are checked against the last position; `resigned`, `time`, `drawn`, `abandoned`, `other` cannot be; they are accepted with any result that fits the reason: `drawn` only with `draw`, the others with a win or a draw as the status allows). A bad file is skipped and kept, never deleted; the file limit (64 KiB), entry limit (200), strange names and `.damaged` rename are unchanged. *Why:* the file may have been edited or come from a damaged disk.

**D6. The loader stays one function** (`archive::decode`/`read_entry`). `Summary` gains `source`, `opponent`, `opponent_rating`, `rated`, `time_control` (`Option` for version 1). The list, viewer, analysis, puzzles and export read through it and branch on `source`, never on missing fields.

**D7. Recent games and the viewer.** Row line 1 is the result for the user (`You won — checkmate`, `You lost on time`, `You won — Bob resigned`, `You resigned`, `Draw`, `Draw — stalemate`, `You won — Bob left`, `You lost — you left`, `You won`/`You lost` for `other`); line 2 for Lichess is `Lichess · Bob (1832) · Rapid 10+5 · You played White · 31 moves · 30 Dec`. The text `Lichess` is the marker (no colour, no icon). A missing rating leaves out the brackets; the speed name (`Bullet`, `Blitz`, `Rapid`, `Classical`) is computed from `initialSecs + 40 × incrementSecs` as Lichess does, and a value out of those limits shows only `10+5`. The viewer's status line stays `Move 12 of 31`; a line above the moves reads `Lichess · Bob (1832) · rated` and `lichess.org/abcd1234` as plain text (no link, no request). Layout: the rows and buttons keep their 1404×1872 sizes (rows ≥ 120×100 px, eight per page); the longest second line (30-character name) is checked to fit in one line with ellipsis at the end, never wrapping. Refresh: unchanged (paging and stepping mark only changed items); the new texts are in the rows, so no new refresh areas. Empty, waiting and error states are the existing ones.

**D8. Analysis.** `lichess_open()` is reused unchanged. Two consequences are made explicit and tested: (a) after the result is shown, the screen is still the game screen, so `lichess_mode()` is true and no analysis starts until the user leaves the game (`Done`; with `menu-navigation` `Back`, which leads to New game, and the rule is the same: the game counts as open until it is left); (b) a game or seek that starts, is adopted, or is resumed at start while an analysis runs goes through the same stop path as a seek today (analysis stops and saves, engine process gone before the game goes on, no `go` logged afterwards). The analysis and puzzle making use the entry's start position and moves only; they never see a name. `analysis/<id>.json` digests the start position and moves, so it is valid for either source. The analysis of a Lichess game is removed with its entry, as now ("A result whose game is no longer in the archive SHALL be removed").

**D9. Puzzles from mistakes.** Unchanged logic: they use the user's colour and the analysed positions. A puzzle stores FEN, moves, game id and ply, and no name; so `puzzles/mine.json` needs no change and stays when the game leaves the archive. Puzzle making is guarded like the analysis. Only what is said: the puzzle's source line shows `From your game` for both sources (no opponent).

**D10. Export.** The PGN for a Lichess game: `Event "Lichess Rapid 10+5 rated"` (`casual`), `Site "https://lichess.org/<id>"`, `White`/`Black` the opponent's cleaned name and `You`, `WhiteElo`/`BlackElo` when known, `TimeControl "600+5"`, `Termination` from the reason. The names are re-cleaned when written (no `"` or `\`), and the PDF header shows the same opponent line as the viewer. Export is user-initiated; with an rmfakecloud upload set up, the user's export sends that one document, which now may hold a Lichess opponent's public username: the user exports their own game, so no new rule is needed, but the README says so. Export stays blocked while a Lichess game is open (already built).

**D11. Failure at the end of the game.** If the write fails, the marker is still released (or offline play would stay locked), the notice reads `The game could not be added to Recent games.`, the entry is kept in memory and tried once more when the user leaves the finished game (`Done`; with `menu-navigation` `Back`); if it fails again the game stays on lichess.org only, and the offline saved game is unchanged (the offline save is never touched by a Lichess game). Nothing panics.

**D12. Privacy.** Names and ratings live only in `games/<id>.json`. Logs hold no name, no token and no game id beyond what `lichess-play` already logs. No request is added. The token is not in the entry.

## Risks

- A Lichess status word the app does not know becomes `other`; acceptable.
- `draw` hides its cause; the row says `Draw`.
- A name list of 50 strangers stays on the tablet; board decision O4 keeps them on sign-out.
- `pdf-export` must be archived first; if its PGN code differs from this text, task 5 adapts, and the scenarios hold.

## Fit with `menu-navigation` (PR #43)

This plan was written against the built screens. `menu-navigation` changes these places, and the building order decides which text applies:

- `Done` after a finished game becomes `Back` (its handler `play_done` stays); the user lands on New game with Lichess chosen, not on the Lichess menu, which is removed. Here: D8, D11, the scenarios with `Done` and tasks 2.4, 4.1, 6.1, 7.1, 7.2 carry a note.
- `Recent games` is reached through the `Games` group of the home screen, not from a flat menu. The archive viewer and list keep their content; only the way in changes (tasks 7.1).
- The rule of this plan is unchanged: while the game screen is on, even on the result, the game counts as open, and the write happens at the end of the game, not at leaving; so it does not depend on which button leaves.
- The archive spec of `menu-navigation` changes exits of the list and viewer; the texts added here (rows, opponent line) do not touch them.
