# Paperchess

Chess app for reMarkable tablets, started from AppLoad: QML frontend, Rust backend, Stockfish as a separate process. The idea and its order (first version: offline Stockfish by touch and on a Chessnut Air; Lichess later) are in `README.md`; requirements per capability are in `openspec/specs/`. The first version is built and not yet tried on a tablet; see `README.md`.

## Facts to build on

- Five tablets are supported: the reMarkable 1 and 2 are 32-bit ARM (`armv7-unknown-linux-gnueabihf`); the Paper Pro, Paper Pro Move and Paper Pure are 64-bit ARM (`aarch64-unknown-linux-gnu`). The reMarkable 2 is 1404×1872, greyscale e-ink. The Chessnut Air protocol was tried on a reMarkable 2 (`docs/chessnut-air.md`); the app itself has not yet been tried on any tablet. The reMarkable 1 and 2 have no Bluetooth; Paperchess uses none. The Chessnut Air works only on the reMarkable 2.
- AppLoad apps live in `/home/root/xovi/exthome/appload/<name>/`: `manifest.json`, `icon.png`, `resources.rcc` (compiled QML) and `backend/entry`. The backend talks to the frontend over AppLoad's Unix socket (`SOCK_SEQPACKET`, Linux only).
- The Chessnut Air works over USB: connection, messages and open questions are in `docs/chessnut-air.md`. Read it before touching board code. There is no `hidraw` on the tablet.
- A release is built with the image `ghcr.io/toltec-dev/rust:v4.0`, as Vellum does. The Dark Factory sandbox has a newer glibc: a binary built there proves that the code compiles for the tablet, not that it starts on it.
- Lichess's Board API allows Rapid, Classical and Correspondence; Blitz only in direct challenges and against its AI.

## Checks

- `make check` runs everything CI runs: format, clippy, Rust tests, QML lint and tests, and a compile for the tablet. Any warning fails. It must pass before a change is done.
- Engine tests use `/usr/games/stockfish` in the sandbox. A test that skips because the engine is missing says so.
- Board code is tested with recorded messages; tests need no board.
- What only the tablet or the board can show (ghosting, touch, speed, lights) is a manual check. Never report it as verified.

## Rules

- **A saved game is never lost.** Save after every move, by writing a new file and renaming it.
- **The USB port always goes back to `gadget`**: when the board is disconnected, the app closes, and at the next start after a crash. This applies where the USB role file exists (only the reMarkable 2); without the file the port is never written. Switch it to `host` only when the user asks to connect the board.
- The game works fully by touch. A board that is missing, unplugged or shows a different position never loses or changes the game.
- **No engine help in a Lichess game.** The local engine must not run while one is open.
- The app works fully offline until the user signs in to Lichess. No telemetry. One exception besides Lichess: when the user has set up an upload to their own rmfakecloud server and switched it on, exporting sends that one document to that server, only when the user exports. Nothing else is sent anywhere except to lichess.org.
- The Lichess token and the rmfakecloud tokens stay in files only their owner can read, and out of logs and error messages.
- Untrusted: everything from Lichess and from the rmfakecloud server, saved game files, engine output, messages from the board. No panic on any of them.
- Do not copy code from `pengster02/remarkable-lichess`: it has no license. Code from elsewhere needs a GPL-3.0-compatible license and a note of its origin.
- Dependencies come from crates.io: the sandbox reaches no other registry, and git dependencies are not used.
- Prefer the simplest solution. No new dependency for a few lines of code.
- A bug fix gets a regression test that fails without the fix.
- `README.md` describes only what is built, apart from the section on the idea.

## Making a change

- New features: `/openspec-propose` → review the plan → `/implement-change <name>` on the Mac, or a Dark Factory task that names the change → try it on the tablet → merge.
- Small bug fix: branch, regression test, pull request.
- Typo, docs: commit directly.
- In Dark Factory, the Orchestrator's flow replaces `/implement-change`, which needs agents from the Mac.

Commit subjects: `<type>: <summary>` with `feat`, `fix`, `perf`, `docs`, `style`, `refactor`, `ci` or `chore`.

Pull requests and issues at vellum-dev/vellum are written and opened by a person, never by an agent, and commits there carry no AI co-author.
