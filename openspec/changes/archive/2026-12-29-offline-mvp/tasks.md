# Tasks

Every section ends with `make check` passing. Every spec scenario has a task with an automated
test below, or — when no test can show it — a numbered `Manual:` check in section 10 (listed
per task). Tests use recorded messages for the board and `/usr/games/stockfish` for the engine
(skipped with an explicit message when missing).

## 1. Setup

- [x] 1.1 Create the Rust backend crate (`backend/Cargo.toml`, `src/main.rs`, `src/lib.rs`
  with a trivial passing unit test) with `shakmaty = "0.31"`, `libc = "0.2"` (crates.io has only `1.0.0-alpha.*` releases of libc),
  `serde = { version = "1", features = ["derive"] }` and `serde_json = "1"`, and verify
  `cargo test` passes in the crate directory.
- [x] 1.2 Add a minimal QML frontend (`frontend/Main.qml`) and verify `qmllint` passes on it.
- [x] 1.3 Write the `Makefile` with `check` (cargo fmt --check, cargo clippy -- -D warnings,
  cargo test, qmllint, qmltestrunner, release cargo build for
  `armv7-unknown-linux-gnueabihf`), `test-gates` (see 1.4) and `package` (a stub for now);
  add `.cargo/config.toml` setting the linker `arm-linux-gnueabihf-gcc` for
  `armv7-unknown-linux-gnueabihf`; add `.github/workflows/check.yml` running `make check` and
  `make test-gates` on push and PR **in the Dark Factory sandbox image or an equivalent that
  provides the same tools** (Rust 1.100, `arm-linux-gnueabihf-gcc`, Qt 6 tools, Stockfish,
  openspec — see `.dark-factory/Containerfile`); verify `make check` passes on the clean tree
  and the workflow YAML is valid.
- [x] 1.4 Add the `make test-gates` target — a **separate target that CI runs in addition to
  `make check`** (not part of `make check`, to keep `make check` fast and non-recursive): it
  copies the tree to a temporary directory and calls the **individual gate commands** on the
  copy (clippy, qmllint, the armv7 build, the test runner) — never `make check` recursively —
  with (a) a clippy warning, (b) a `qmllint` error, (c) code that compiles for the host but
  not for `armv7-unknown-linux-gnueabihf`, and (d) the engine hidden from the tests (an env
  override the engine tests honour) injected one at a time; each injected fault must make the
  corresponding gate exit non-zero and name it, and the engine run must print its explicit
  "engine missing" skip message (spec `project-setup`: "A clippy warning fails the check",
  "A QML lint error fails the check", "The tablet compile is part of the check", "Engine
  missing"). Verify `make test-gates` fails on each injected fault and passes on the clean
  tree.
- [x] 1.5 Implement the AppLoad endpoint in the backend crate: connect to the socket path from
  argv[1], 8-byte header framing (`int type; int messageLength`), 10 MiB inbound limit,
  malformed-frame rejection without panic, system types `-1` (terminate), `-2`/`-3` (log and
  continue), and socket-close notification; unit-test with a
  `socketpair(AF_UNIX, SOCK_SEQPACKET)` peer: valid round-trips, garbage headers, oversized
  frames, wrong packet sequence, close detection. (Design decision 3; no spec scenario of its
  own — it is the transport for `game-screen` and `chessnut-air` scenarios tested in sections
  5–8.)
- [x] 1.6 Update `README.md` to describe what is now built (project layout, `make check`,
  `make package`) instead of only the idea, and verify `make check` still passes.

## 2. Rules and game

- [x] 2.1 Implement the game state in the backend crate (position, side to move, move list
  in SAN, history of position hashes, half-move clock) using `shakmaty`; unit-test: start
  position legal moves count 20, illegal move rejected leaves state unchanged (spec
  `chess-game`: "Illegal move rejected"), castling preconditions (legal and each failing
  precondition illegal — "Castling is legal when allowed and illegal when not"), en passant
  ("En passant capture"), promotion choice and refusal before choice ("Promotion choice").
- [x] 2.2 Implement game-end detection: checkmate, stalemate, insufficient material via
  `shakmaty`; threefold repetition via the recorded position hashes; 50-move via
  `halfmoves()`; unit-test each with a recorded move sequence and assert the exact status
  text (`Checkmate — you win.`, `Checkmate — Stockfish wins.`, `Stalemate — draw.`,
  `Draw — threefold repetition.`, `Draw — 50-move rule.`, `Draw — insufficient material.`,
  `Draw — move limit.` at 1,000 plies) — spec scenarios "Checkmate", "Stalemate", "Threefold
  repetition", "50-move rule", "Insufficient material", "Move limit reached".
- [x] 2.3 Implement new game (colour, strength), take back (two plies), resign and flip;
  unit-test: take back restores position and shortens the list; take back with empty history
  changes nothing; take back after the game ended on the user's move restores playability and
  clears the end text; take back while the engine is thinking discards the pending reply (the
  state accepts the command and drops the in-flight move); take back as Black with only the
  engine's first move undoes it and lets the engine move again; take back after an engine
  crash restores the position and leaves the engine stopped; take back after resigning is
  refused and changes nothing (the resignation stands); resign sets the end state with
  `You resigned — Stockfish wins.`; flip does not change the game (spec scenarios "New game as
  White", "New game as Black", "Take back after the engine replied", "Take back is refused
  when there is nothing to take back", "Take back after the game ended on the user's move",
  "Take back while the engine is thinking", "Take back as Black with only the engine's first
  move", "Take back after an engine crash", "Take back after resigning is refused", "Resign
  during a game", "Flip during a game").
- [x] 2.4 Implement SAN move-list generation; unit-test: `1. e4 e5` after two moves, and the
  list survives take back (spec scenarios "Moves accumulate", "Move list after restore").
  Verify `make check` passes.

## 3. Stockfish

- [x] 3.1 Implement the engine process wrapper: spawn with `PR_SET_PDEATHSIG` (so no engine
  survives the backend) **from the long-lived main/controller thread** — `PR_SET_PDEATHSIG`
  fires when the spawning *thread* exits, so a short-lived helper would kill the engine at
  once (design decisions 2 and 9) — send `uci`/`isready`/`setoption name Hash value 16`/
  `Threads value 1`/`Skill Level value <n>`, `position fen <fen>`, `go movetime 3000`; test
  with `/usr/games/stockfish` (skip with an explicit message when missing): it answers
  `uciok`, returns a legal `bestmove` for the start position, the skill levels map to the
  sent option values Gentle=2, Easy=6, Normal=11, Strong=16, Max=20, and killing the backend
  parent kills the engine (spec scenarios "Engine move is requested and played", "Choosing a
  weaker level", "Backend killed" of `engine`).
- [x] 3.2 Implement engine crash handling: when the process exits without `bestmove`, the
  state reports crashed — status `Stockfish stopped.` plus a `Restart engine` button — and
  the restart command re-asks for the same position; test by killing the engine process
  (spec scenarios "Engine crashes while thinking", "Engine hangs" restart path).
- [x] 3.3 Implement the 20-second hang watchdog: no `bestmove` within 20 s kills the process
  and reports the crashed state; test with a fake engine script that never answers (spec
  scenario "Engine hangs").
- [x] 3.4 Implement engine-move validation and game-over cleanup: an illegal `bestmove` is
  refused and treated as failure; game end while thinking discards the reply and kills the
  engine; the engine's stdout is read on its own thread so game commands are answered while a
  search runs — test that a state request is answered while a search is in flight (spec
  scenarios "Illegal engine move is refused", "Game ends while the engine is thinking",
  "Commands are answered during search", "Touch during thinking" — the UI half is tested in
  5.3). Verify `make check` passes.

## 4. Saved game

- [x] 4.1 Implement the save format and atomic write per design decision 7: JSON with
  `version`, `colour`, `strength`, `startFen`, `moves`; save = create the data directory if
  missing, rotate current `save` to `save.prev`, write temp file, `fsync(file)`, rename over
  `save`, `fsync(dir)`; the location is a config value defaulting to
  `/home/root/.local/share/paperchess/` (outside the AppLoad package folder), set to a
  temporary directory in tests; unit-test round-trip, rotation on every save, directory
  creation on first save, and that a failed write leaves the old file intact (spec scenarios
  "Save after the user's move", "Crash during saving", "Rotation happens on every save",
  "Directory is created on first save").
- [x] 4.2 Implement strict load-time validation: replay `moves` from `startFen` with
  `shakmaty`; damaged = unknown version, truncated, garbage, oversized (> 64 KiB) or an
  illegal move; fallback to `save.prev` when present and usable
  (`The saved game could not be read. Started the previous save.`) else a new game
  (`The saved game could not be read. Started a new game.`); after a fallback the damaged
  `save` is set aside as `save.damaged` so `save.prev` survives; only `save.prev` present →
  continue from it silently; neither file → new game silently; unit-test truncated, garbage,
  wrong-version, illegal-move and oversized saves feeding the loader directly — none may
  panic — the fallback when `save` is damaged or empty but `save.prev` exists, that the
  fallback does not destroy `save.prev`, and both silent paths (spec scenarios "Save file is
  truncated", "Save file contains an illegal move", "Save file has an unknown version or is
  oversized", "Fallback does not destroy the backup", "Only the backup exists", "First
  start").
  Verify `make check` passes. (Wiring restore-on-start into the app flow is task 6.1, once
  the controller exists.)
- [x] 4.3 Library-level integration test of the save lifecycle (no app wiring yet): play a
  recorded move sequence, save, load, assert identical position, turn and move list; assert
  the save path performs no network call; assert the data directory is outside the package
  folder by configuration (spec scenarios "App closed mid-game", "App crashed mid-game",
  "Move list after restore" — library level; the real close/crash flows are tested in 6.1
  and `Manual:` 10.10, "Tablet slept mid-game" — the save file holds the last state, real
  sleep is `Manual:` 10.9, "Saved game without network", "Saved game survives a package
  update" — path test). Verify `make check` passes.

## 5. Touch screen: layout and input

- [x] 5.1 Implement the QML layout at 1404×1872: status line, 1404×1404 board (8×8 of
  175.5 px), button row (≥120×100 px targets), scrollable move list; qmltestrunner test
  asserts the geometry and that all areas are visible without page scrolling (spec scenarios
  "The layout fits 1404×1872 portrait", "Buttons are large enough").
- [x] 5.2 Implement tap-to-move (select piece, tap destination, promotion picker with four
  ≥120 px targets, cancel by tapping outside), the promotion-correction path (changing a
  queen-default promotion sends a `promote` command that replaces the last move and restarts
  the engine's search), and the confirmation dialogs (`Resign this game?` with `Resign` /
  `Cancel`; `Start a new game? The current game will be lost.` with `New game` / `Cancel`);
  qmltestrunner tests: a legal tap-move plays; promotion not played before choice; promotion
  cancelled leaves the pawn home; the corrections and confirmations behave as specified
  (spec scenarios "A move by touch", "Promoting by touch", "Cancelling promotion",
  "Correcting the promotion on screen", "Resign confirmation", "New game confirmation").
- [x] 5.3 Implement the status-line states and the texts from the specs (thinking, engine
  stopped + `Restart engine` button, board disconnected, connecting, make-your-move, board
  differs, game over, damaged save) and the new-game choices (`Play as White`, `Play as
  Black`, `Gentle`, `Easy`, `Normal`, `Strong`, `Max`); qmltestrunner tests inject a state and assert the status line shows its text as
  sent (the frontend shows `status` as is; that the backend's texts equal the spec strings is
  checked by the Rust `texts` tests of 6.1), and the new-game labels and strengths (spec scenarios "Waiting for the engine", "Engine crashed", "Board
  disconnected", "Board connecting", "Waiting for the user's board move", "Board differs",
  "Game over texts", "Damaged save texts", "New game choices").

## 6. Touch screen: controller wiring and refresh marking

- [x] 6.1 Implement the backend controller loop (design decision 9): it owns the game state,
  answers frontend commands over the AppLoad endpoint (types 1/2/3, JSON per design decision
  7) while engine searches run, saves after every game-changing command, and pushes state and
  events; it wires restore-on-start (the 4.2/4.3 loader) so a saved game continues with the
  same position, turn and move list. No board yet (that is 8.6). Integration test driving the
  backend through the endpoint with the real engine (skip-with-message when missing): new
  game → move → engine reply → take back → resign → restore, with a state request answered
  mid-search (spec scenarios "Touch during thinking", "Commands are answered during search",
  "Illegal move rejected" end-to-end, "Moves accumulate" end-to-end, "App closed mid-game",
  "App crashed mid-game" — through the endpoint).
- [x] 6.2 Implement the frontend dirty-set marking: after a move only the changed squares,
  the move list and the status line are marked for redraw; qmltestrunner test asserts the
  dirty set for a quiet move (2 squares) and a castle (4 squares). This tests the app's
  refresh model, not the runtime's real partial refresh — that stays `Manual:` 10.12 (spec
  scenarios "Refresh after a quiet move", "Refresh after castling", "Only changed areas
  refresh" — model level). Verify `make check` passes.

## 7. Chessnut Air: protocol and move recognition

- [x] 7.1 Implement position decoding (report ID `01`, 32 bytes, squares h8…a1, values
  0–12) and LED encoding from the recorded messages in `docs/`; unit-test decode against
  the recorded position and encode of square a2 (spec scenarios "Position decode", "LED
  encode test").
- [x] 7.2 Implement the move-recognition state machine: stable = same position in 3
  consecutive reports; a position with one or two pieces removed and nothing else changed is a
  piece in the air and is not judged (every other unexplained position is a mismatch after one
  second); cumulative diff
  against the last accepted position for simple moves, captures in either order, castling
  king- or rook-first, en passant; unit-test each from recorded report sequences, including a
  piece held in the air (no move, no mismatch text) (spec scenarios "Simple move on the
  board", "Capture with the captured piece lifted first", "Castling with the rook moved
  first", "Piece placed on a wrong square and corrected", "Piece held above the board").
- [x] 7.3 Implement the mismatch handling as its single owner: the mismatch state, the
  one-second delay (an unexplained position reported continuously for ≈10 reports before the
  text appears), the status text `Board and game do not match: <squares>. …`, the
  connect-mid-game rule (a board position differing without a legal explanation shows the
  mismatch and never changes the game), board moves not accepted while the engine thinks, and
  take back re-anchoring the accepted position so the old board position is never replayed.
  Unit-test all of it (spec scenarios "Mismatch waits a second", "Illegal position on the
  board", "User fixes the board by hand", "Connect mid-game with a different position",
  "Board move while the engine thinks", "Take back with the board connected" — the re-anchor
  half; the lights halves are 8.4). The backend caps the list of
  mismatch squares it sends (the frontend keeps at most 64; the text shows the first few).
- [x] 7.4 Implement board promotion: piece placed on the last rank decides; pawn still on
  the last rank at stability plays a queen and sets the status
  `Promoted to a queen — change it on the screen`; correcting it on screen replaces the last
  move and restarts the engine's search; unit-test all three (spec scenarios "Knight placed
  down", "Pawn left on the last rank", "Correcting the promotion on screen" — backend half).
  Verify `make check` passes.

## 8. Chessnut Air: device and lifecycle

- [x] 8.1 Implement the usbfs device layer behind a `BoardDevice` trait (design decision 8):
  find `2d80:8002` under `/dev/bus/usb` (sysfs scan or `USBDEVFS_CONNECTINFO`), detach
  `usbhid` (`USBDEVFS_DISCONNECT` or `USBDEVFS_IOCTL`), claim interface 0, interrupt
  transfers on endpoints `0x81`/`0x01` via `USBDEVFS_SUBMITURB`/`REAPURB`, release and
  reattach on close; unit-test device lookup over a fake devfs/sysfs tree and the error →
  "board disconnected" mapping for each failing step; real claim/read/release/reattach is
  `Manual:` 10.13 (spec scenario "Device errors map to disconnect" — mapping half).
- [x] 8.2 Implement the USB role handling: write `gadget` to the role file on start and on
  disconnect; `host` only on "Connect board" (status `Connecting to the board…` until the
  board answers); the role path and the save directory are config values defaulting to the
  documented paths; unit-test with a temporary role file: start writes `gadget`, disconnect
  writes `gadget` (spec scenarios "Start after a crash", "Board unplugged", "User connects
  the board" — status text; the exit paths are 8.3, the wrapper 9.3 and the real AppLoad
  close `Manual:` 10.10).
- [x] 8.3 Implement the backend exit path and its signals: early in `main`, **on the main
  thread before any other thread starts**, set `prctl(PR_SET_PDEATHSIG, SIGTERM)` (the
  wrapper is a single-threaded shell, so the spawning-thread rule of 3.1 does not apply here)
  and immediately check `getppid()` — if the original parent is already gone, run the exit
  path at once; install SIGTERM/SIGHUP handlers that only set a flag (or write to a
  self-pipe), with the exit run in the main loop — write `gadget`, kill the engine, save,
  exit; the same path runs on socket close and on message `-1`. Tests: SIGTERM to the backend
  writes `gadget` to the fake role file and leaves no engine process; parent gone before the
  `prctl` → the exit path runs; socket-close and `-1` each trigger the same path; no orphan
  and no engine leak on any of them (spec scenarios "Backend killed", "App closed from the
  AppLoad UI", "Wrapper is killed" — the signal half of packaging).
- [x] 8.4 Implement Stockfish-move lights and the pending-state interlocks: light from/to
  squares via `0a 08` + 8 bytes when the engine move is played, clear when the board matches
  the post-move position; while the lights are pending the old board position is expected,
  not a mismatch, and the status reads `Make Stockfish's move on the board`; a take back
  clears the lights (the re-anchor half is 7.3). Unit-test with a fake LED sink and recorded
  report streams (spec scenarios "Lights stay until the reply is played", "Lights cleared on
  board change", "Old position with lights is not a mismatch", "Take back with the board
  connected" — the lights half).
- [x] 8.5 Implement the connection lifecycle: send `21 01 00` and repeat until positions
  arrive, parse battery report `2a`, treat any device error as disconnect (write `gadget`,
  set the disconnected status); unit-test with a fake device from recorded streams (spec
  scenarios "Board is not connected…" path via "Board unplugged").
- [x] 8.6 Wire the board into the controller: connect the `BoardDevice` (8.1) and the
  recognition state machine (sections 7.2–7.4) to the controller loop — accepted board moves
  go to the game, events go to the frontend; integration test through the endpoint with a
  fake device driven by recorded streams: connect → board move accepted → engine reply →
  lights → board move clears them (spec scenarios "Simple move on the board" end-to-end,
  "Play with no board ever connected" — the 6.1 flow runs with no board attached).
  Verify `make check` passes.

## 9. Package

- [x] 9.1 Verify the build prerequisites before wiring them up: read `asivery/rm-appload`
  source for its Qt version (Qt 6 confirmed 2026-12-28: `appload.pro`, CI installs
  `qt6-base-dev`, links `/usr/lib/qt6/libexec/rcc`) and how it handles `resources.qrc`;
  check whether `ghcr.io/toltec-dev/rust:v4.0` carries a C++ cross-compiler for the fallback
  Stockfish build (design decision 2, open question 2); record both results in `docs/` and
  note that whether a Qt 6 `resources.rcc` and `QtQuick` imports load in the installed
  AppLoad is **(unverified)** until `Manual:` 10.2. Verify by running the image or, if it
  cannot run here, documenting why.
- [x] 9.2 Implement `make package`: build the backend for `armv7-unknown-linux-gnueabihf`
  (release), compile QML with `rcc` into `resources.rcc`, write `manifest.json`
  (`id`, `name` Paperchess, `loadsBackend: true`, `entry`, display fields), add `icon.png`,
  and place `backend/entry` (the wrapper from 9.3) plus the real backend binary; verify the
  produced folder contains exactly `manifest.json`, `icon.png`, `resources.rcc`,
  `backend/entry`, the backend binary, the Stockfish binary, the repo `LICENSE`, `SOURCE`,
  `THIRD_PARTY.md`, `licenses/LGPL-2.1.txt`, `licenses/glibc-copyright.txt`, the Stockfish GPL-3.0 text and `stockfish/SOURCE` (spec scenarios "Package is complete", "Manifest names the app").
  `resources.rcc` must **not** include `frontend/tests/`: the test stub has the real AppLoad
  module's name (`net.asivery.AppLoad`) and would shadow it. The `applicationID` in
  `frontend/Backend.qml` (`paperchess`) must equal the `id` in `manifest.json`; the package test
  checks both.
- [x] 9.3 Write `backend/entry`: `/bin/sh` wrapper that writes `gadget` to the role file,
  runs the real backend with argv[1], forwards SIGTERM to it, and writes `gadget` again when
  the backend exits; verify with a shell test that builds the **real backend binary** for the
  host (a shell fake cannot set `PR_SET_PDEATHSIG`) and runs the wrapper with it: a backend
  that panics and one that is killed both end with the role file in `gadget`, and killing the
  wrapper delivers SIGTERM to the backend, which runs its exit path (8.3) — role file in
  `gadget`, no orphan (spec scenarios "Wrapper covers a backend panic", "Wrapper covers a
  killed backend", "Wrapper is killed" — the real AppLoad close is `Manual:` 10.10).
- [x] 9.4 Add the Stockfish build to `make package`: fetch or cache the `sf_19` sources,
  build with `make build ARCH=armv7 CXX=arm-linux-gnueabihf-g++` (NNUE net embedded), copy
  the binary, the GPL-3.0 text and a `stockfish/SOURCE` file naming tag `sf_19`, its commit
  and the build command; verify the packaged binary is an ARMv7 ELF and `make check` passes
  (spec scenarios "Licence travels with the binary", "The package works offline" — the
  offline runtime scenario is `Manual:` 10.2).
- [x] 9.5 Update `README.md` to describe what is built as a whole: the game and its rules,
  Stockfish as the opponent, the saved game (location, backup, atomic save), the touch screen
  and the Chessnut Air board support, and how to build and install the package; verify
  `make check` still passes and every claim matches the code.

## 10. Manual checks

- [ ] 10.1 `Manual:` On the tablet, check `/proc/cpuinfo` for the NEON flag; if present,
  rebuild Stockfish with `ARCH=armv7-neon` and compare strength/speed (design decision 2).
- [ ] 10.2 `Manual:` Copy the package to a tablet, start it with no Wi-Fi: the app runs,
  Stockfish plays, nothing is downloaded, the Qt 6 `resources.rcc` and `QtQuick` imports
  load in the installed AppLoad, and `/home/root/.local/share/paperchess/` is created on the
  first save, is writable, and survives a reboot (the game is restored after it) (spec
  scenarios "First launch without Wi-Fi", "Directory is created on first save"; settles the
  unverified Qt items of design decision 2).
- [ ] 10.3 `Manual:` Check the sandbox-built Stockfish binary starts on the tablet; if not,
  rebuild it in `ghcr.io/toltec-dev/rust:v4.0` (design decision 2, open question 2, task
  9.1).
- [ ] 10.4 `Manual:` Measure the Stockfish process memory and the app's total use during a
  game (design decision 2 budget; escalate if out of the 1 GB budget).
  Also time the engine start on the tablet: the startup timeout of 10 s (`startup_timeout`,
  loading the NNUE network) is **unverified** on the tablet; if the first `readyok` takes
  longer than that, raise it.
- [ ] 10.5 `Manual:` With the board connected, light only square a2 and verify the LED
  byte/bit order matches the encoding fixed in task 7.1 (design decision 5).
- [ ] 10.6 `Manual:` Play a full game on the board: moves recognised (including a capture
  where the captured piece is lifted first and a castle), Stockfish's reply lights stay
  until the user plays it, a held piece causes no screen update and no false mismatch;
  verify ghosting and refresh speed are acceptable (design decisions 5–6).
- [ ] 10.7 `Manual:` Unplug the board mid-game: the status line reads `Board is not
  connected. Touch play works.` and touch play continues; the port is back in `gadget`
  (`cat` the role file).
- [ ] 10.8 `Manual:` Kill the backend with the board connected (`kill -9`), then check the
  role file reads `gadget` and the app restarts cleanly.
- [ ] 10.9 `Manual:` Put the tablet to sleep with the board connected and wake it: the game
  is intact, the save file holds the last state, and the board still works or reconnects
  (unknown per `docs/chessnut-air.md`; spec scenario "Tablet slept mid-game").
- [ ] 10.10 `Manual:` Close the app from AppLoad's own UI while the board is in `host`
  (`Connect board` first): the role file reads `gadget` afterwards, and note **how** AppLoad
  stops the process (which signal, wrapper or child) — the design covers SIGTERM and SIGKILL
  alike via PDEATHSIG + the signal handler (design decision 4); this settles the one
  remaining unverified part.
  Also check that the backend, started by AppLoad's wrapper, **stays up**: if `PDEATHSIG` or
  the `getppid` check misjudge the parent, the symptom is that the app opens and closes at
  once, with `gadget` written and no window.
- [ ] 10.11 `Manual:` Check that the AppLoad-started backend can write the sysfs role file
  (the probe ran as root over ssh); if not, escalate (design decision 4).
- [ ] 10.12 `Manual:` Verify touch targets feel right at arm's length on the real screen and
  that the app's partial-refresh dirty set (task 6.2) produces no unacceptable ghosting or
  full-screen flashes (design decision 6). Also verify that the
  tablet's font draws the chess glyphs of `Piece.qml` legibly at 135 px; if not, artwork with
  a GPL-3.0-compatible licence becomes an open question.
- [ ] 10.13 `Manual:` On the tablet with the board connected: claim the interface, read a
  position stream, release, re-attach and read again — verifying the usbfs sequence of
  design decision 8 end to end.
