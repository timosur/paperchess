# Tasks

Every section ends with `make check` passing. Every spec scenario has an automated test
task (or, in section 8, a `Manual:` check when no test can show it). Tests use recorded
messages for the board and `/usr/games/stockfish` for the engine (skipped with an explicit
message when missing).

## 1. Setup

- [ ] 1.1 Create the Rust backend crate (`backend/Cargo.toml`, `src/main.rs`, a `src/lib.rs`
  with a trivial passing unit test) with `shakmaty = "0.31"` and `libc = "1"`, and verify
  `cargo test` passes in the crate directory.
- [ ] 1.2 Add a minimal QML frontend (`frontend/Main.qml`) and verify `qmllint` passes on it.
- [ ] 1.3 Write the `Makefile` with `check` (cargo fmt --check, cargo clippy -- -D warnings,
  cargo test, qmllint, qmltestrunner, release cargo build for
  `armv7-unknown-linux-gnueabihf`) and `package` (a stub for now), and verify `make check`
  passes on the clean tree; add a `.github/workflows/check.yml` running `make check` on push
  and PR, and verify the workflow YAML is valid and runs `make check`.
- [ ] 1.4 Update `README.md` to describe what is now built (project layout, `make check`,
  `make package`) instead of only the idea, and verify `make check` still passes.

## 2. Rules and game

- [ ] 2.1 Implement the game state in the backend crate (position, side to move, move list
  in SAN, history of position hashes, half-move clock) using `shakmaty`; unit-test: start
  position legal moves count 20, illegal move rejected leaves state unchanged (spec
  `chess-game`: "Illegal move rejected"), castling preconditions (legal and each failing
  precondition illegal — "Castling is legal when allowed and illegal when not"), en passant
  ("En passant capture"), promotion choice and refusal before choice ("Promotion choice").
- [ ] 2.2 Implement game-end detection: checkmate, stalemate, insufficient material via
  `shakmaty`; threefold repetition via the recorded position hashes; 50-move via
  `halfmoves()`; unit-test each with a recorded move sequence and assert the exact status
  text (`Checkmate — you win.`, `Stalemate — draw.`, `Draw — threefold repetition.`,
  `Draw — 50-move rule.`, `Draw — insufficient material.`) — spec scenarios "Checkmate",
  "Stalemate", "Threefold repetition", "50-move rule", "Insufficient material".
- [ ] 2.3 Implement new game (colour, strength), take back (two plies), resign and flip;
  unit-test: take back restores position and shortens the list, take back with empty history
  changes nothing, resign sets the end state with `You resigned — Stockfish wins.`, flip does
  not change the game (spec scenarios "New game as White", "New game as Black", "Take back
  after the engine replied", "Take back is refused when there is nothing to take back",
  "Resign during a game", "Flip during a game").
- [ ] 2.4 Implement SAN move-list generation; unit-test: `1. e4 e5` after two moves, and the
  list survives take back (spec scenarios "Moves accumulate", "Move list after restore").
  Verify `make check` passes.

## 3. Stockfish

- [ ] 3.1 Implement the engine process wrapper: spawn, send `uci`/`isready`/`setoption
  name Hash value 16`/`Threads value 1`/`Skill Level value <n>`, `position fen <fen>`,
  `go movetime 3000`; test with `/usr/games/stockfish` (skip with an explicit message when
  missing): it answers `uciok`, returns a legal `bestmove` for the start position, and the
  skill levels map to the sent option values Gentle=2, Easy=6, Normal=11, Strong=16, Max=20
  (spec scenarios "Engine move is requested and played", "Choosing a weaker level").
- [ ] 3.2 Implement engine crash handling: when the process exits without `bestmove`, the
  state reports crashed with `Stockfish stopped. Tap to restart it.` and a restart re-asks
  for the same position; test by killing the engine process (spec scenarios "Engine crashes
  while thinking", "Restart after tap" via the crash→restart test).
- [ ] 3.3 Implement the 20-second hang watchdog: no `bestmove` within 20 s kills the process
  and reports the crashed state; test with a fake engine script that never answers (spec
  scenario "Engine hangs").
- [ ] 3.4 Implement engine-move validation and game-over cleanup: an illegal `bestmove` is
  refused and treated as failure; game end while thinking discards the reply and kills the
  engine; tests for both (spec scenarios "Illegal engine move is refused", "Game ends while
  the engine is thinking"). Verify `make check` passes.

## 4. Saved game

- [ ] 4.1 Implement save/restore: serialise position, turn, move history, colour, strength;
  write to a new file and rename over the old one; unit-test round-trip and that a
  write-then-rename leaves the old file intact when the write fails (spec scenarios "Save
  after the user's move", "Crash during saving").
- [ ] 4.2 Implement strict load-time validation: unknown version, truncated file or illegal
  position falls back to `save.prev` when present (`The saved game could not be read.
  Started the previous save.`) else a new game (`The saved game could not be read. Started a
  new game.`); unit-test truncated, corrupt and illegal-position saves (spec scenarios
  "Save file is truncated", "Save file contains an illegal position").
- [ ] 4.3 Wire restore-on-start into the app flow so a saved game continues with the same
  position, turn and move list; integration test: play moves, restore, assert identical state
  (spec scenarios "App closed mid-game", "App crashed mid-game", "Saved game without
  network" — the save path touches no network by construction; the test asserts no network
  call exists on the save path). Verify `make check` passes.

## 5. Touch screen

- [ ] 5.1 Implement the QML layout at 1404×1872: status line, 1404×1404 board (8×8 of
  175.5 px), button row (≥120×100 px targets), scrollable move list; qmltestrunner test
  asserts the geometry and that all areas are visible without page scrolling (spec scenarios
  "The layout fits 1404×1872 portrait", "Buttons are large enough").
- [ ] 5.2 Implement tap-to-move (select piece, tap destination, promotion picker with four
  ≥120 px targets, cancel by tapping outside); qmltestrunner tests: a legal tap-move plays
  and only affected squares are marked for redraw; promotion not played before choice;
  promotion cancelled leaves the pawn home (spec scenarios "A move by touch", "Promoting by
  touch", "Cancelling promotion").
- [ ] 5.3 Implement the status-line states and exact texts from the specs (thinking, engine
  crashed, board disconnected, board differs, game over, damaged save) and the new-game
  choices (`Play as White`, `Play as Black`, `Gentle`, `Easy`, `Normal`, `Strong`, `Max`);
  qmltestrunner tests assert each text appears in its state (spec scenarios "Waiting for the
  engine", "Engine crashed", "Board differs", "New game choices", "Game over" texts via the
  status tests).
- [ ] 5.4 Implement partial refresh marking: after a move only the changed squares, move list
  and status line are marked dirty; qmltestrunner test asserts the dirty set for a quiet
  move (2 squares) and a castle (4 squares) (spec scenarios "Refresh after a quiet move",
  "Refresh after castling", "Only changed areas refresh"). Verify `make check` passes.

## 6. Chessnut Air

- [ ] 6.1 Implement position decoding (report ID `01`, 32 bytes, squares h8…a1, values
  0–12) and LED encoding from the recorded messages in `docs/`; unit-test decode against
  the recorded position and encode of square a2 (spec scenarios "Position decode", "LED
  encode test").
- [ ] 6.2 Implement the move-recognition state machine: stable = same position in 3
  consecutive reports; cumulative diff against the last accepted position for simple moves,
  captures in either order, castling king- or rook-first, en passant; unit-test each from
  recorded report sequences (spec scenarios "Simple move on the board", "Capture with the
  captured piece lifted first", "Castling with the rook moved first", "Piece placed on a
  wrong square and corrected").
- [ ] 6.3 Implement board promotion: piece placed on the last rank decides; pawn still on
  the last rank at stability plays a queen and sets the status
  `Promoted to a queen — change it on the screen`; unit-test both (spec scenarios "Knight
  placed down", "Pawn left on the last rank").
- [ ] 6.4 Implement the USB role handling: write `gadget` to the role file on start, on
  disconnect and on close; `host` only on "Connect board"; the role path is a config value
  defaulting to the documented path; unit-test with a temporary file as the role path
  (spec scenarios "Start after a crash", "Board unplugged", "User connects the board",
  "Backend killed" — the last via the wrapper in section 7).
- [ ] 6.5 Implement the board/game mismatch state: unexplained stable position sets the
  status `Board and game do not match: <squares>. …` and never changes the game; a matching
  board clears it; unit-test (spec scenarios "Illegal position on the board", "User fixes the
  board by hand").
- [ ] 6.6 Implement Stockfish-move lights: light from/to squares via `0a 08` + 8 bytes when
  the engine move is played, clear when the board matches the post-move position;
  unit-test with a fake LED sink (spec scenarios "Lights stay until the reply is played",
  "Lights cleared on board change").
- [ ] 6.7 Implement connection lifecycle: send `21 01 00` and repeat until positions arrive,
  parse battery report `2a`, treat device errors as disconnect (write `gadget`, set the
  disconnected status); unit-test with a fake USB device from recorded streams (spec
  scenarios "Board is not connected…" path via "Board unplugged", and "Play with no board
  ever connected" — the game flow test runs with no board attached).
  Verify `make check` passes.

## 7. Package

- [ ] 7.1 Implement `make package`: build the backend for `armv7-unknown-linux-gnueabihf`
  (release), compile QML with `rcc` into `resources.rcc`, write `manifest.json`
  (`id`, `name` Paperchess, `loadsBackend: true`, `entry`, display fields), add `icon.png`,
  and place `backend/entry` (the wrapper from 7.2) plus the real backend binary; verify the
  produced folder contains exactly `manifest.json`, `icon.png`, `resources.rcc`,
  `backend/entry`, the backend binary, the Stockfish binary, the GPL-3.0 text and
  `stockfish/SOURCE` (spec scenarios "Package is complete", "Manifest names the app").
- [ ] 7.2 Write `backend/entry`: `/bin/sh` wrapper that writes `gadget` to the role file,
  runs the real backend with argv[1], and writes `gadget` again when the backend exits
  whatever the reason; verify with a shell test that runs the wrapper with a fake backend
  that panics and one that is killed, asserting the role file ends in `gadget` (spec
  scenarios "Wrapper covers a backend panic", "Wrapper covers a killed backend").
- [ ] 7.3 Add the Stockfish build to `make package`: fetch or cache the `sf_19` sources,
  build with `make build ARCH=armv7 CXX=arm-linux-gnueabihf-g++` (NNUE net embedded), copy
  the binary, the GPL-3.0 text and a `stockfish/SOURCE` file naming tag `sf_19`, its commit
  and the build command; verify the packaged binary is an ARMv7 ELF and `make check` passes
  (spec scenarios "Licence travels with the binary", "The package works offline" — the
  offline runtime scenario is the section 8 first-launch check).
- [ ] 7.4 Check whether `ghcr.io/toltec-dev/rust:v4.0` carries a C++ cross-compiler for the
  fallback release build (design decision 2, open question 2); record the result in
  `docs/` and adjust the `make package` docs if not. Verify by running the image (or
  documenting that it cannot be run here).

## 8. Manual checks

- [ ] 8.1 `Manual:` On the tablet, check `/proc/cpuinfo` for the NEON flag; if present,
  rebuild Stockfish with `ARCH=armv7-neon` and compare strength/speed (design decision 2).
- [ ] 8.2 `Manual:` Copy the package to a tablet, start it with no Wi-Fi: the app runs,
  Stockfish plays, nothing is downloaded (spec scenario "First launch without Wi-Fi").
- [ ] 8.3 `Manual:` Check the sandbox-built Stockfish binary starts on the tablet; if not,
  rebuild it in `ghcr.io/toltec-dev/rust:v4.0` (design decision 2, open question 2).
- [ ] 8.4 `Manual:` Measure the Stockfish process memory and the app's total use during a
  game (design decision 2 budget; escalate if out of the 1 GB budget).
- [ ] 8.5 `Manual:` With the board connected, light only square a2 and verify the LED
  byte/bit order matches the encoding fixed in 6.1 (design decision 5).
- [ ] 8.6 `Manual:` Play a full game on the board: moves recognised (including a capture
  where the captured piece is lifted first and a castle), Stockfish's reply lights stay
  until the user plays it; verify ghosting and refresh speed are acceptable (design
  decision 6).
- [ ] 8.7 `Manual:` Unplug the board mid-game: the status line reads `Board is not
  connected. Touch play works.` and touch play continues; the port is back in `gadget`
  (`cat` the role file).
- [ ] 8.8 `Manual:` Kill the backend with the board connected (`kill -9`), then check the
  role file reads `gadget` and the app restarts cleanly.
- [ ] 8.9 `Manual:` Put the tablet to sleep with the board connected and wake it: the game
  is intact and the board still works or reconnects (unknown per `docs/chessnut-air.md`).
- [ ] 8.10 `Manual:` Close the app while the port is in `host` and verify the role file
  reads `gadget` after restart.
- [ ] 8.11 `Manual:` Verify touch targets feel right at arm's length on the real screen and
  that partial refresh leaves no unacceptable ghosting (design decision 6).
