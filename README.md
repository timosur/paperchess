# Paperchess

Chess for the reMarkable 2: offline against Stockfish, later online on Lichess.

**Status: setup.** The build and check system and the AppLoad connection of the backend exist; there is no game yet. The idea below is what the app is meant to become.

## The idea

A calm chess board on e-ink that starts from the tablet's own app launcher and works without Wi-Fi or an account.

1. **First version: offline against Stockfish, on the screen or on a real board.** The real engine runs on the tablet. Choose colour and strength, take moves back, and continue a saved game later. Play by touch, or connect a Chessnut Air with a USB-C cable: move the pieces there, and the board's lights show Stockfish's reply.
2. **Later: online on Lichess.** The same game screen, played through the official [Board API](https://lichess.org/api#tag/Board): Rapid, Classical and Correspondence, plus games against Lichess's own computer. The local engine stays off during these games.

The Chessnut Air has been [tried on the tablet](docs/chessnut-air.md): it reads the position with nothing but the cable.

## What is built

- `backend/`: the Rust crate. For now it holds the AppLoad endpoint (`src/appload.rs`): it connects to the socket path AppLoad passes as argv[1], reads and writes AppLoad messages (8-byte header, then the contents), rejects malformed or oversized frames without panicking, and notices when the socket closes.
- `backend/src/game.rs`: the game state, with no I/O: legal moves and promotion (via `shakmaty`), the end conditions (mate, stalemate, repetition, 50-move rule, insufficient material) with their status texts, new game, take back, resign, flip and the SAN move list. It models a pending or stopped engine, but there is no engine process yet.
- `frontend/`: the QML frontend. `Main.qml` is a placeholder; tests are in `frontend/tests/`.
- `scripts/`: the gate commands (`gates.sh`) and the check of the gates themselves (`test-gates.sh`).
- `.github/workflows/check.yml`: CI runs `make check` and `make test-gates` in the Dark Factory sandbox image, built from `.dark-factory/Containerfile`.

### Commands

- `make check`: format, clippy (warnings fail), Rust tests, QML lint, QML tests and a release compile for the tablet (`armv7-unknown-linux-gnueabihf`). The tablet build takes a few minutes on a cold cache.
- `make test-gates`: copies the tree, injects a clippy warning, a QML lint error, code that only fails on the tablet target, and a hidden engine, and checks that each is caught. It does not run `make check`.
- `make package`: a stub that fails; the AppLoad package is not built yet.
- Engine tests use `/usr/games/stockfish`. Without it they print `SKIPPED: engine missing` (visible with `--nocapture`, which `make check` uses). `PAPERCHESS_NO_ENGINE=1` hides the engine.

## How it will work

An [AppLoad](https://github.com/asivery/rm-appload) app: a QML board, a Rust backend that knows the rules and saves the game, and Stockfish as a separate process. It will be packaged for [Vellum](https://github.com/vellum-dev/vellum), and can be copied onto a tablet without it.

Not planned: other tablets, accounts of its own, bullet games.

## License

[GPL-3.0](LICENSE). Not affiliated with reMarkable, Lichess, Stockfish or Chessnut.
