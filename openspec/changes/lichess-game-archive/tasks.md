# Tasks

Every section leaves `make check` passing (no warning). Tests use recorded `gameFull`/`gameState` fixtures (`backend/tests/fixtures/lichess/`), the local fake Lichess of `lichess-play`, the fake engine and temporary data directories; nothing needs the real Lichess or the tablet except section 7. Each task names the scenarios it covers (`capability: scenario`). Order: after `lichess-play`, `pdf-export` and `game-screen-players` are archived.

## 1. The entry (format and strict reading)

- [ ] 1.1 `archive`: version 2, `Source::Lichess`, the `lichess` object, `Reason::{Time, Drawn, Abandoned, Other}`, file id from the Lichess game id; version 1 stays as it is and is still written for Stockfish games. Tests: game-archive: The same game twice, Castling in either notation, An old archive file.
- [ ] 1.2 `decode` for version 2: name, ratings, game id, time control limits, shape per version, result that fits the reason where it can be checked. Tests: game-archive: Hostile names and ratings, Wrong shape for the version, Illegal moves and a false result, A huge file, No name is shown unclean.
- [ ] 1.3 `Summary` and the single loader carry `source`, opponent, ratings, rated, time control; the existing viewer test "a game is read from a file only" is repeated for a Lichess file. Tests: game-archive: The viewer never wakes the engine (loader part).
- [ ] 1.4 The archive write path keeps the 50-game limit, the atomic write and `.tmp` cleanup for both sources. Tests: game-archive: The 51st game, Signing out.

## 2. Storing a finished game

- [ ] 2.1 Map Lichess `status` and `winner` to result and reason (design D4), with no panic on any word or winner. Tests: game-archive: Every status is stored with a reason, An aborted game is not stored.
- [ ] 2.2 Write the entry from `LiveGame` in `play_end_check`, before the marker is deleted; not for fewer than two plies. Tests: game-archive: A finished game appears in Recent games, The offline save is untouched.
- [ ] 2.3 The same write when a game that ended while the app was closed is found again, and after a kill between the write and the marker. Tests: game-archive: The game ended while the app was closed, The app is killed between the end and the marker.
- [ ] 2.4 A failed write: release the marker, show `The game could not be added to Recent games.`, retry when the user leaves the finished game (`Done`; `Back` after `menu-navigation`). Tests: game-archive: The write fails.
- [ ] 2.5 No request, no name in any log line or request. Tests: game-archive: No name leaves the tablet.

## 3. Recent games and the viewer

- [ ] 3.1 Row texts for Lichess entries (first line per reason, second line with `Lichess`, opponent, rating, speed and time control), in `texts`. Tests: game-archive: Row texts, Result texts, Unknown rating and odd time control, Mixed list and paging.
- [ ] 3.2 Viewer: the opponent line and `lichess.org/<id>` as plain text, no link and no request. QML tests with `FakeBackend` and a real-backend message test, because the real backend makes new arrays per message (memory m38). Tests: game-archive: Open a Lichess game, The viewer never wakes the engine.
- [ ] 3.3 Layout at 1404×1872 with the longest name. Tests: game-archive: The longest line fits.

## 4. Analysis and puzzles

- [ ] 4.1 Guard tests (no production change expected): analysis refused with a just-ended game on screen, allowed after the game is left (`Done`; `Back` after `menu-navigation`). Tests: game-analysis: The game has just ended, After Done.
- [ ] 4.2 A game marker appearing (match, adoption, resume at start) stops a running analysis and puzzle making before the game goes on; a seek stops an analysis of a Lichess game. Tests: game-analysis: A Lichess game is found again during an analysis, A seek starts during an analysis of a Lichess game; local-puzzles: A Lichess game starts while puzzles are being made. Fix the guard if a test fails.
- [ ] 4.3 An analysed Lichess game is shown with no engine while a game is open; the analysis file holds no name; it leaves with its entry; a name change does not invalidate it. Tests: game-analysis: An analysed game is shown without the engine, The analysis file has no name, The game leaves the archive, A name edited in the entry.
- [ ] 4.4 Puzzles from a Lichess game: same rules, no name in `puzzles/mine.json`, puzzles stay when the game leaves. Tests: local-puzzles: A blunder in a Lichess game, Not while a Lichess game is open, No name in the puzzle file, The game leaves the archive.

## 5. Export

- [ ] 5.1 PGN headers for a Lichess entry (Event, Site, names, Elo, TimeControl, Termination), names re-cleaned at the writer; the PDF opponent line. Tests: export: PGN of a Lichess game, A hostile name in an old or edited file, The PDF names the opponent (render with the PDF checker and `hayro`, memory m36).
- [ ] 5.2 Export refused while a Lichess game is open; no connection without an upload set up. Tests: export: Not during a Lichess game, The export of a Lichess game is not sent anywhere by itself.

## 6. Documentation

- [ ] 6.1 `README.md`: Lichess games appear in `Recent games` and can be analysed after the finished game is left; names are kept on the tablet only; an export of such a game names the opponent. Only what is built.
- [ ] 6.2 `docs/`: the version-2 format next to the archive's, if the repository documents it.
- [ ] 6.3 Run `make check`; run `openspec validate lichess-game-archive --strict`.

## 7. Manual checks

- [ ] 7.1 Manual: play a short rated and a casual game on the reMarkable 2 to the end and leave the game (`Done`, or `Back` after `menu-navigation`, then `Games` → `Recent games`); both are in `Recent games` with `Lichess` and the opponent.
- [ ] 7.2 Manual: with the result still on screen, Analysis is not offered or refused; after leaving the game (`Done`; `Back` after `menu-navigation`) it runs and shows marks and arrows.
- [ ] 7.3 Manual: kill the app after the end and start it again; one entry only.
- [ ] 7.4 Manual: start a seek during an analysis; the analysis stops and no engine process remains.
- [ ] 7.5 Manual: export a Lichess game as PGN and import it on a phone (Lichess or a chess app); check names and result.
- [ ] 7.6 Manual: ghosting and list speed with 8 Lichess rows; the longest name fits.
