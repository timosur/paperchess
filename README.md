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
- `backend/src/game.rs`: the game state, with no I/O: legal moves and promotion (via `shakmaty`), the end conditions (mate, stalemate, repetition, 50-move rule, insufficient material, the 1,000-ply move limit) with their status texts, new game, take back, resign, flip and the SAN move list. It models a pending or stopped engine; the process itself is in `engine.rs`.
- `backend/src/engine.rs`: the Stockfish process. It starts the engine so that it dies with the backend (`PR_SET_PDEATHSIG`), runs the UCI handshake (`Hash` 16, `Threads` 1, `Skill Level` for the five levels 2/6/11/16/20), asks for moves with `go movetime 3000` while a reader thread keeps the owner free, and recovers from a crash, a hang (no answer in 20 s) or an illegal answer by killing the process and marking the game "engine stopped" (`Stockfish stopped.`, `Restart engine`). The controller that wires it to the game and the frontend is not built yet.
- `backend/src/save.rs`: the saved game. One JSON file (`save`) in the data directory (`/home/root/.local/share/paperchess/`, a parameter in tests), written after every move through a temporary file, `fsync` and rename, with the previous save kept as `save.prev`. Loading is strict: a truncated, garbage, oversized (over 64 KiB), wrong-version or illegal file falls back to the backup or a new game with the status text, and never panics. The app does not call it yet.
- `frontend/`: the touch screen in QML, on one 1404×1872 screen: status line, board (tap a piece, tap where it goes; a picker for promotion), buttons (new game, take back, resign, flip, connect board, restart engine) with confirmations, and a move list. Pieces are Unicode glyphs (`Piece.qml`). It draws what the backend sends and holds no chess rules; `Backend.qml` is the only file that knows AppLoad. The backend side is not built yet, so on the tablet the screen shows the start position only. Tests (`frontend/tests/`) run with a stub of the AppLoad module.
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
