# Proposal

## Why

The repository holds only the idea (`README.md`), the Chessnut Air notes (`docs/chessnut-air.md`) and the spec workflow. Nothing is built. This change creates the first working version: a full game of chess against Stockfish on the reMarkable 2, played by touch or on a Chessnut Air connected over USB-C, with no network and no account. Everything after it (Lichess, clocks, analysis) builds on this.

## What Changes

- **Project setup**: a Rust backend crate and a QML frontend in this repository; a `Makefile` whose `make check` runs formatting, clippy (`-D warnings`), Rust tests, `qmllint`, QML tests and a compile for `armv7-unknown-linux-gnueabihf`; a CI workflow that runs `make check`.
- **Game**: all standard chess rules — castling, en passant, promotion choice, checkmate, stalemate, threefold repetition, the 50-move rule, insufficient material. New game with colour and strength, take back, resign, flip the board, move list.
- **Stockfish**: a separate process on the tablet with adjustable strength; the app stays usable while it thinks and recovers if it crashes or hangs.
- **Saved game**: saved after every move (temp file, sync, rename, sync directory, with a `save.prev` backup) in a data directory outside the package folder; continued after the app closes, the tablet sleeps or crashes; a damaged save file never panics and loses no more than necessary.
- **Chessnut Air**: connect and disconnect from the app; the USB port goes back to `gadget` on disconnect, app close and every start, and to `host` only when the user asks. The user's move is read from the board's stable positions; Stockfish's reply is shown on screen and on the board's lights until it is played on the board. If board and game differ, the app shows which squares are wrong and waits. Touch play always works, also with the cable pulled.
- **Packaging**: `make package` builds the AppLoad folder for the tablet (`manifest.json`, `icon.png`, `resources.rcc`, `backend/entry`, Stockfish and its licence).

Out of scope, deliberately:

- Lichess and any online play, accounts, telemetry.
- Clocks, analysis, PGN import/export.
- Other tablets, other boards, publishing on Vellum.

The change works fully offline: no part of it needs Wi-Fi or an account, from the first launch to the last move.

## Capabilities

### New Capabilities

- `project-setup`: the repository's build and check system — `make check`, `make package` targets it feeds, and the CI workflow that runs `make check`.
- `chess-game`: the rules and the game state — legal moves, game end, new game, take back, resign, flip, move list.
- `engine`: the Stockfish process — starting it, asking for a move at a chosen strength, staying usable while it thinks, recovering from a crash or a hang.
- `saved-game`: saving and restoring the game — save after every move, continue after close, sleep or crash, survive a damaged save file.
- `game-screen`: the touch interface on the 1404×1872 e-ink screen — layout, touch targets, which areas refresh, and the empty, waiting and error states with their exact texts.
- `chessnut-air`: the physical board over USB-C — connect/disconnect, the USB role rules, move recognition from stable positions, showing Stockfish's move with lights, and what happens when board and game differ.
- `packaging`: the AppLoad folder — its files, the Stockfish binary with its GPL-3.0 licence and source offer, and the `gadget`-reset wrapper around `backend/entry`.

### Modified Capabilities

None: `openspec/specs/` is empty; this change introduces every capability.

## Impact

- New code: a Rust backend crate (rules, save, engine process, board protocol, AppLoad endpoint), a QML frontend, `Makefile`, one CI workflow file.
- New dependencies from crates.io: `shakmaty` (rules), `libc` (the AppLoad `SOCK_SEQPACKET` socket, which `std` does not expose, and the usbfs ioctls for the board), `serde` + `serde_json` (frontend messages and the save file, which QML parses natively). No git dependencies.
- External program: Stockfish 19 (`sf_19`), cross-compiled for `armv7` and shipped inside the package under GPL-3.0 with a source offer.
- The AppLoad runtime on the tablet (GPL-3.0) is used but not modified; our side of its protocol is implemented fresh in our crate.
- `README.md` is updated to describe what is built.