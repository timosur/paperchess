# Design

## Context

The repository has no code yet (see `README.md`: "Status: idea"). The constraints come from
`AGENTS.md`: reMarkable 2 only (`armv7-unknown-linux-gnueabihf`, 1404×1872 greyscale e-ink,
1 GB RAM), AppLoad packaging under `/home/root/xovi/exthome/appload/<name>/`,
`make check` as the single gate, GPL-3.0 project, crates.io-only dependencies, and the board
rules (never lose a saved game, USB port back to `gadget`, touch play always works).
The Chessnut Air facts are in `docs/chessnut-air.md` and `docs/chessnut-air-probe.sh`.
See `proposal.md` for motivation and the specs for required behaviour.

Checked on 2026-12-28 against the sources named in each decision below. Items that could not
be checked from the sandbox are marked **(unverified)**; each one gets a verifying task or a
`Manual:` check in `tasks.md` (task numbers refer to `tasks.md`).

## Goals / Non-Goals

**Goals:**

- One Rust backend crate owning rules, game state, saving, the engine process, the board
  protocol and the AppLoad endpoint; one QML frontend; Stockfish as a third process.
- Everything testable in the sandbox: rules and game logic in Rust tests, board protocol from
  recorded messages, engine against `/usr/games/stockfish`, QML with `qmltestrunner`,
  compiles for the tablet in `make check`.
- A package folder that can be copied onto a tablet and started by AppLoad.

**Non-Goals:**

- No Lichess, clocks, analysis or PGN (proposal).
- No support for tablets or boards other than reMarkable 2 + Chessnut Air.
- No Vellum publishing in this change; `make package` only produces the folder.
- No tuning of Stockfish strength curves or engine search; we only set UCI options.

## Decisions

### 1. Chess rules crate: `shakmaty`

Checked on crates.io (2026-12-28):

- `shakmaty` **0.31.0**, published 2026-12-25, licence **GPL-3.0-or-later**, author
  Niklas Fiekas (the Lichess author), repository `github.com/niklasf/shakmaty`, MSRV 1.97
  (sandbox has Rust 1.100.1 — fine).
  Source: `https://crates.io/api/v1/crates/shakmaty`.
- `cozy-chess` **0.3.4**, published 2024-04-05 (over two years old), licence **MIT**,
  a move-generation library; game-end handling beyond check/stalemate is left to the app.
  Source: `https://crates.io/api/v1/crates/cozy-chess`.

Rule coverage of `shakmaty` (docs.rs, `shakmaty 0.31.0`, trait `Position`):
castling (`castling_moves`, `Castles`), en passant (`ep_square`, `legal_ep_square`), promotion
(`promotion_moves`, `Move::Normal.promotion`), checkmate (`is_checkmate`), stalemate
(`is_stalemate`), insufficient material (`is_insufficient_material`), and `halfmoves()`
(half-move clock for the 50-move rule). `Position` equality/hash follow FIDE repetition rules
(ignoring half-move and full-move counters), and `zobrist_hash()` is provided — but **counting**
repetitions is not done by the crate.

**Decision: `shakmaty` 0.31, default features.** The repository is already GPL-3.0 (`LICENSE`),
so GPL-3.0-or-later is compatible; `cozy-chess` (MIT) is the fallback if the licence ever becomes
a problem, at the cost of an unmaintained dependency and more app code.

**Who tracks repetition and the 50-move rule: the app.** The game state keeps the list of past
position hashes (`zobrist_hash` per ply) and reads `halfmoves()`; threefold = hash seen 3 times,
50-move = `halfmoves() >= 100` with no capture/pawn move (already what `halfmoves()` counts).
Both are plain Rust code with unit tests in section 2 of `tasks.md`.

### 2. Stockfish for 32-bit ARM: build Stockfish 19 from source, `ARCH=armv7`

Checked on 2026-12-28:

- Latest release: **Stockfish 19**, tag `sf_19`, published 2026-09-05.
  Source: `https://api.github.com/repos/official-stockfish/Stockfish/releases/latest`.
- The release assets contain **no Linux armv7 binary** (only `linux-x86-64`, `linux-arm64`,
  `linux-riscv64`, `android-armv7-neon`, macOS, Windows — same source). The Android binary is
  built against Bionic and does not run on the tablet's glibc. **We must cross-compile.**
- The Makefile supports `ARCH=armv7` and `ARCH=armv7-neon`
  (`src/Makefile` sections 2.1–2.2 of tag `sf_19`: `armv7` → `arch=armv7 bits=32 prefetch=yes`;
  `armv7-neon` adds `popcnt` and `neon`). The reMarkable 2 CPU (Cortex-A9) NEON flag is
  **(unverified)**; `make package` first builds plain `armv7`, and Manual check 10.1 reads
  `/proc/cpuinfo`. `armv7-neon` is only switched on after that check.
- Cross-compiler: the sandbox provides `arm-linux-gnueabihf-g++`
  (`.dark-factory/Containerfile`), so `make package` builds Stockfish with
  `make build ARCH=armv7 CXX=arm-linux-gnueabihf-g++`. Whether that binary **starts** on the
  tablet is **(unverified)** — `AGENTS.md` says the sandbox glibc is newer than the tablet's.
  Fallback: rebuild in `ghcr.io/toltec-dev/rust:v4.0` (the image Vellum's chessmarkable uses,
  with `/opt/x-tools/switch-arm.sh` — source:
  `vellum-dev/vellum` `packages/chessmarkable/VELBUILD`); whether that image carries a C++
  cross-compiler is **(unverified)** and checked first by task 9.1. Settled by Manual check
  10.3 "the Stockfish binary starts on the tablet".
- **NNUE network: one network, embedded.** Stockfish 19 uses the SFNNv16 architecture and
  retired the secondary (small) net — "The secondary neural network … has been retired"
  (release notes of `sf_19`). The default net is `nn-1a298aa575a0.nnue`
  (`src/evaluate.h` of `sf_19`), about 94 MiB
  (`https://api.github.com/repos/official-stockfish/networks/contents/nn-1a298aa575a0.nnue`,
  size 98,511,183 bytes). `scripts/net.sh` downloads it at build time and
  `src/nnue/network.cpp` embeds it into the binary with `INCBIN` for non-universal builds —
  so **no separate network file ships**; the package only carries the binary. Build-time
  download needs network access; `media.githubusercontent.com:443` was approved for this
  project on 2026-12-28 (instance scope). If the fetch host is blocked, request access then.
- Binary size and memory on the tablet: **(unverified)** (net ~94 MiB embedded plus transposition
  table) → Manual checks 10.3–10.4.
- **Memory budget:** start the engine with `setoption name Hash value 16` (MB) and
  `Threads value 1` explicitly. `Hash` defaults to 16 and `Threads` to 1
  (`src/engine.cpp` of `sf_19`), but the design sets both explicitly so a future default change
  cannot blow the 1 GB budget. Expected resident use ≈ net (~94 MiB) + Hash + search stacks;
  plausibly fine on 1 GB, settled by Manual check 10.4.
- **Strength:** `Skill Level` (0–20, default 20) and `UCI_LimitStrength`/`UCI_Elo`
  (1320–3190) exist (`src/engine.cpp` of `sf_19`); Elo is mapped onto skill internally
  (`src/search.h`, `struct Skill`: "Skill 0 .. 19 now covers CCRL Blitz Elo from 1320 to 3190").
  We use `Skill Level` only. The user picks from five labelled levels:
  **Gentle (2), Easy (6), Normal (11), Strong (16), Max (20)** — sent as
  `setoption name Skill Level value <n>`.
- **Moves:** `position fen <fen>` + `go movetime 3000`; the app treats 3000 ms as the normal
  ceiling and kills the process if no `bestmove` arrives within 20 s (hang watchdog). Stockfish
  19 terminates itself on invalid input ("info string CRITICAL ERROR" then exit — release notes),
  so the app validates every move with `shakmaty` before sending it.
- **Engine lifecycle:** the engine child is spawned with `PR_SET_PDEATHSIG` (SIGKILL) so it
  dies with the backend on every backend exit path, and the backend kills it explicitly on
  clean shutdown and game end. No Stockfish process survives the app. `PR_SET_PDEATHSIG`
  fires when the **thread that spawned the child exits**, so the engine is spawned from the
  long-lived main/controller thread (decision 9), never from a short-lived helper.
- **Licence:** Stockfish is GPL-3.0-or-later (`src/Makefile` header of `sf_19`), compatible with
  this GPL-3.0 repository. The package ships the `stockfish` binary, a copy of the GPL-3.0 text
  and a `stockfish/SOURCE` file naming the exact source (tag `sf_19`, its commit) and build
  command — the written offer GPLv3 §6 requires.
- **Existing packaging:** neither Toltec nor Vellum packages Stockfish for the rM2. Checked
  2026-12-28 by listing `toltec-dev/toltec` `package/` and `vellum-dev/vellum` `packages/`:
  chess games present are `chessmarkable` (both), no `stockfish` entry. So we build it.
- **Qt on the tablet side:** AppLoad itself is built with **Qt 6** (checked 2026-12-28:
  `asivery/rm-appload` `appload.pro` has `QT += core gui qml quickcontrols2`; its CI installs
  `qt6-base-dev` and links `/usr/lib/qt6/libexec/rcc`). Whether a Qt 6 `resources.rcc` and the
  `QtQuick` imports our QML uses load inside the installed AppLoad runtime is
  **(unverified)**; verified first by task 9.1 (read rm-appload's source for its Qt version and
  its `resources.qrc` handling) and by Manual check 10.2 (first launch on the tablet).

### 3. AppLoad protocol: implement it in our crate with `std` + `libc`

Source read on 2026-12-28: `github.com/asivery/rm-appload` (master), licence **GPL-3.0**
(repo sidebar), which is compatible with this project; we re-implement the documented protocol,
we do not copy its code.

Facts from the source:

- AppLoad starts `backend/entry` with working directory = app root and **argv[1] = the socket
  path** `/tmp/<appId>.sock`; it removes `LD_PRELOAD` from the environment
  (`src/library.cpp`, `LoadedApplication::startAppBackend`).
- AppLoad creates an `AF_UNIX`, `SOCK_SEQPACKET` listening socket at that path, accepts one
  connection and unlinks the path (`src/management.cpp`, `_listeningThread`).
- Framing: an 8-byte header `struct { int type; int messageLength; }` (`src/protocol.h`) sent
  as one sequ packet, then the UTF-8 contents as a second sequ packet
  (`src/management.cpp` `sendMessageTo`; the Rust example client does the mirror image,
  `backends/appload-clients/rust-backend/src/lib.rs`). Max message 10 MiB
  (`MAX_MESSAGE_LENGTH`). System message types: `-1` terminate, `-2` new coordinator,
  `-3` lost coordinator (`src/protocol.h`).
- Frontend QML API: `import net.asivery.AppLoad 1.0`; an `AppLoad { applicationID: … }`
  endpoint with `onMessageReceived: (type, contents)` and `sendMessage(type, contents)`;
  `terminate()` kills the backend (README, `src/main.cpp`, `examples/appload/full/ui/example.qml`).
  The root QML file must define `signal close` and `function unloading()` (README).
- `manifest.json` fields: `id`, `name`, `loadsBackend`, `entry`, `canHaveMultipleFrontends`,
  `supportsScaling`, `aspectRatio`, `width` (README "Applications' format").

**Decision:** implement the protocol in our crate. `std::os::unix::net` has no
`SOCK_SEQPACKET` (only stream and datagram), so we use the `libc` crate (crates.io,
MIT/Apache-2.0) for `socket`/`connect`/`send`/`recv`, about 80 lines. A crates.io search for
"appload" (2026-12-28) found no AppLoad-protocol crate; generic seqpacket crates (`uds`,
`tokio-seqpacket`) exist but the framing here is AppLoad's own and small — the project rule
"no new dependency for a few lines of code" wins.

**Dependency version:** `libc = "0.2"`. crates.io has only `1.0.0-alpha.*` releases of libc, so
`"1"` does not resolve; 0.2 is the stable line.

**Empty and large messages** (rm-appload master, read 2026-12-29 as a reference only; no code
copied):

- AppLoad always sends the contents packet, also when it is empty: `sendMessageTo` sends the
  header, then `send(sock, bytes.constData(), bytes.length(), 0)` with length 0, an empty
  datagram (`src/management.cpp` lines 41–53).
- AppLoad does **not** expect a second packet for a length-0 message from the backend: its
  reader reads the header (`management.cpp` 184–187; a read of 0 ends the connection), and only
  reads contents `if(header.messageLength > 0)` (192–197). So our `send` sends no empty second
  packet, as the rust example client does (`backends/appload-clients/rust-backend/src/lib.rs`
  193–203); an empty packet from us would be read as a header and drop the connection.
- On `SOCK_SEQPACKET` `recv` returns 0 both for an empty packet and for end of stream. Our
  `recv` skips empty packets where a header is expected and tells a close apart with `poll`
  (`POLLHUP`).
- Large messages: AppLoad reads with one `read` into a 10 MiB buffer (`management.cpp` 169,
  193) and sends with one `send` per packet, ignoring a short or failed contents `send` after
  the header went out (50–53). A seqpacket packet cannot exceed the socket send buffer (about
  200 KiB by default), so a larger message fails with `EMSGSIZE` and leaves the peer out of
  sync. Our `send` therefore refuses a message over the limit or over the send buffer up front
  (`Error::TooLong`, nothing sent), and the 10 MiB limit applies to sending as well. App
  messages are a few KiB (state JSON), far below this.

The endpoint owns the connection: it enforces the 10 MiB limit on inbound frames, drops
malformed ones (bad header, wrong packet count, non-UTF-8 contents) without panicking,
handles the system types (`-1` → save and exit; `-2`/`-3` → log and continue), and reports
socket close to the controller (decision 4). It is unit-tested with a
`socketpair(AF_UNIX, SOCK_SEQPACKET)` peer: valid round-trips, garbage headers, oversized
frames, and the close path. Task 1.5 builds it in section 1 so every later section can use it.

Message types used by the app (chosen by us, stable within the app), contents serialised with
serde_json (decision 7): `1` = command from frontend, `2` = state to frontend, `3` = engine/board
events to frontend.

### 4. USB port back to `gadget`: backend self-exit + a wrapper that forwards and restores

The problem (found in review): AppLoad starts `backend/entry` through QProcess, so **the
wrapper is the process AppLoad stops on close**, and a SIGKILL of the wrapper runs no trap and
would orphan the backend — possibly with the port still in `host`. The design therefore does
not rely on the wrapper alone:

1. **The backend exits by itself.** When its socket closes (AppLoad gone), message `-1`
   (terminate) arrives, or it receives SIGTERM/SIGHUP, it runs the same exit path: write
   `gadget` to the role file, kill the engine, save and exit. The signal handlers only set a
   flag (or write to a self-pipe); the exit runs in the main loop, so the whole path is
   testable. The role file path is a config value (default
   `/sys/devices/soc0/soc/30800000.aips-bus/30b20000.usb/ci_hdrc.0/role`, from
   `docs/chessnut-air.md`), set to a temporary file in tests — the "socket closed → gadget
   written" path is unit-tested (task 8.3).
2. **The backend sets `prctl(PR_SET_PDEATHSIG, SIGTERM)`** on itself at startup, so if the
   wrapper dies for any reason — including a SIGKILL from AppLoad, which runs no trap — the
   kernel delivers SIGTERM to the backend, and the handler above writes `gadget` before the
   backend exits. The wrapper is a single-threaded shell, so the "spawning thread" rule that
   governs the *engine* (decision 2) does not apply here: the backend calls `prctl` on its
   **main thread, early in `main`, before it starts any other thread**. Right after the
   `prctl` it checks `getppid()`: if the original parent is already gone (the wrapper died
   before the call), it runs the exit path at once instead of waiting for a signal that will
   never come.
3. **`backend/entry`** is a `/bin/sh` wrapper (AppLoad execs it via QProcess, so a shebang
   script works) that writes `gadget` to the role file at **every start** (covers "next start
   after a crash" whatever happened before; the path and the reset-on-restart fact are from
   `docs/chessnut-air.md`), runs the real binary `backend/paperchess "$@"`, forwards
   SIGTERM to it (the trap is installed before the backend starts, so a SIGTERM that comes first
   still ends at `gadget`), waits, and writes `gadget` again when the backend exits (covers a backend
   panic or a kill of the backend). It is the fallback, not the primary path.

Coverage: panic ✔ (wrapper exit path), backend killed ✔ (wrapper exit path), app close ✔ —
whether AppLoad SIGTERMs or SIGKILLs the wrapper, the backend's PDEATHSIG (SIGTERM) + signal
handler write `gadget`; what remains **(unverified)** is *how* AppLoad actually stops the
process (which signal, wrapper or child) → Manual check 10.10. Disconnect ✔ (backend writes
`gadget`), next start ✔ (wrapper, as fallback). What happens when the **tablet sleeps with the
board connected** is unknown → Manual check 10.9. Whether the AppLoad-started backend may write
the sysfs role file (the probe ran as root over ssh) is **(unverified)** → Manual check 10.11.

### 5. Move recognition on the board: a diff-against-accepted-position state machine

Inputs: position reports `01` at ~10 per second, 32 bytes, two squares per byte, squares run
h8…a1, values 0–12 (`docs/chessnut-air.md`). One reading can briefly miss a piece ("One reading
briefly missed a rook"), so:

- **Stable** = the same decoded position in **3 consecutive reports** (≈300 ms at 10/s).
- **A piece in the air is not judged.** A position that is the last accepted position with one
  or two pieces removed and nothing else changed (nothing added, moved or replaced) is a piece,
  or two, in the hand (a capture with both pieces lifted, en passant, a castle with king and
  rook in hand): it is never judged, however long it lasts, and no mismatch text is shown, so
  there is no screen update mid-move. Every other position that no legal move explains (also
  one with other piece counts, as after a take back or when the board is connected mid-game)
  is a mismatch after the delay below: one second.
- The machine diffs each judged position against the **last accepted position** (not the
  previous report), so intermediate reports never lose information:
  - **Simple move**: one piece changed square → one legal move → play it.
  - **Capture**: the captured piece may vanish before or after the mover lands (or in the same
    report); the machine buffers "piece removed from square X" within the current move window
    and accepts when removed+landed equals a legal capture.
  - **Castling**: king first or rook first, in one or two reports; accepted when the cumulative
    diff matches a legal castling move.
  - **En passant**: diagonal pawn move plus the vanished pawn on the passed square → matches
    the legal en-passant move.
  - **Promotion**: the piece **put down on the last rank decides** the promotion piece. If a
    **pawn still rests** on the last rank when the position goes stable, the app defaults to
    **queen** and the status line says "Promoted to a queen — change it on the screen"; the
    promotion picker on screen replaces the last move with the chosen promotion and restarts
    the engine's search from the corrected position. (Decision; reversible; kept as an open
    question for the board member.)
  - **A castle half made.** A rook set down on its castling square (f1 or d1, the king still home,
    the castle legal) is also a legal rook move, so it is held for 30 reports (about three
    seconds) and then played as a rook move. A castle in progress is also held for 30 reports
    without a mismatch when, for some legal castle, each of its four squares (king from and to,
    rook from and to) is empty, holds its original piece or holds its post-castle piece, and
    everything else is as in the game: a king or a rook may be in the hand while the other is
    set down. Then the castle is played when it is whole, or the position becomes a mismatch
    after the hold.
  - **Wrong square first, then corrected**: only the cumulative diff is judged, so a piece set
    down illegally and then moved on produces one legal move from the accepted position.
  - **Illegal / unexplainable position** (several pieces moved, no legal move explains the
    diff): the app shows the wrong squares and waits (see `game-screen` texts). It never
    changes the game from the board in this state. The mismatch text appears only after the
    unexplained position has been reported **continuously for one second** (≈10 reports), not
    after the 3-report stability window, so transient readings and pieces in the air never
    flash the screen.
- **Stockfish's move**: when the engine's move is played in the game, the app lights the from
  and to squares (`0a 08` + 8 LED bytes) and keeps them lit **until the board position matches
  the post-move position**; then it clears them. While the lights are pending, the board
  showing the pre-move position is the **expected** state — not a mismatch — and the status
  line reads `Make Stockfish's move on the board`. A board move is not accepted while the
  engine is thinking (the game waits for the reply). The LED byte/bit order is
  **(unverified)** (`docs/chessnut-air.md`, "Not known yet" — the tested pattern looks
  symmetric); the decode/encode unit test (task 7.1) fixes the encoding and Manual check 10.5
  lights **a2 only** to confirm it.

As built (tasks 8.4–8.6): when the engine's move is played and a board is connected, the
recognizer is told to expect it (`expect_engine_move`): the board showing the position before
it is expected (status `Make Stockfish's move on the board`, `boardWait` `"makeMove"`), no board
move is read, the position after it ends the wait and the lights go out, any other position is a
mismatch against the position to reach (a castle with a piece in the hand is held, as for the
user). A move played on the screen, a take back, a new game, a resignation or a corrected
promotion puts the lights out and re-anchors the recognizer on the game; the board then shows a
mismatch until it is moved to match. A device error, also when writing the lights, is a
disconnect. The positions the board reports are read in the controller's loop on the same
thread, at most 64 per look.

Re-anchoring (`Recognizer::reanchor`): after a take back, the engine's reply or a new game, and
at the start (board just connected), the accepted position is the game's and the board must match
it once before any board move is read; until then a board that shows another position is a
mismatch, even one a legal move would explain. This is what keeps the old position from being
replayed after a take back. A pawn left on the last rank is accepted as it stands (the pawn), so
it does not become a mismatch: for the comparison with the game, a pawn on the last rank of
its colour (white on the eighth, black on the first) matches the game's queen on the squares
where the recognizer played a queen by default, also after `reanchor`. Nowhere else does a pawn
match another piece: a white pawn on c1 where the game has a bishop is a difference. The squares
are forgotten on a new game, a take back and a promotion correction. They are not saved: after a
restart the recognizer is anchored on the game again and a pawn left on the last rank is a
mismatch until it is corrected, which is acceptable.

Connection handling from the doc: send `21 01 00` (start positions) and repeat it until
positions arrive; parse battery `2a` when it arrives; on disconnect, close the device, write
`gadget`, and keep touch play working. Connecting mid-game adopts the board's position only
when it matches the game; a differing position shows the mismatch text and leaves the game
untouched. A take back with the board connected clears the lights and re-anchors the accepted
position to the restored game position; if the physical board still shows the old position,
the mismatch handling applies — the old position is never replayed.

### 6. Screen at 1404×1872: layout, touch targets, refresh, states

Portrait, full screen:

```text
┌────────────────────────────┐  y=0
│ status line (~130 px)      │  two lines of text and a notice strip
├────────────────────────────┤
│ board 1404×1404            │  8×8 squares of ~175 px
│ (square = 1404/8)          │
├────────────────────────────┤
│ buttons row (~150 px)      │  New game · Take back · Resign · Flip · Connect board
├────────────────────────────┤
│ move list (~190 px, scroll)│  two columns of move pairs, auto-scrolls
└────────────────────────────┘  y=1872
```

- Touch targets: board squares ~175 px; every button at least 120 px wide and 100 px tall;
  the promotion picker shows four ≥120 px targets. All well above a fingertip.
- **Refresh**: after a move, redraw only the two (or four, with capture/castling) changed
  squares, the move list and the status line; never touch the other 60+ squares. On e-ink this
  limits ghosting and refresh time. The QML tests assert the app's **dirty set** (which
  elements are marked for redraw) — that is a model-level assertion; how the AppLoad/xovi
  runtime actually exposes partial refresh (chessmarkable sets
  `QTFB_SHIM_RESPECT_APP_REFRESH_MODES`/`…FULL_REFRESH_REQUESTS` env vars, source: Vellum
  `external.manifest.armv7.json`) is **(unverified)** for our app; the real refresh, ghosting
  and speed are Manual check 10.12.
- Greyscale only; pieces are drawn as filled/hollow shapes plus a letter, so they survive
  greyscale and ghosting.
- Exact user-facing texts (also written into the specs):
  - Waiting: `Stockfish is thinking…`
  - Engine crashed: `Stockfish stopped.` (status line) plus a `Restart engine` button — one
    unambiguous restart control.
  - Board disconnected: `Board is not connected. Touch play works.`
  - Board connecting: `Connecting to the board…`
  - Waiting for the user's board move (lights pending): `Make Stockfish's move on the board`
  - Board differs: `Board and game do not match: e4, d5. Move the pieces to match, or play on the screen.`
  - Game over: `Checkmate — you win.` / `Checkmate — Stockfish wins.` / `Stalemate — draw.` /
    `Draw — threefold repetition.` / `Draw — 50-move rule.` /
    `Draw — insufficient material.` / `You resigned — Stockfish wins.`
  - Damaged save: `The saved game could not be read. Started the previous save.` (or
    `…Started a new game.` when no usable backup exists)
  - Promotion default: `Promoted to a queen — change it on the screen`
  - Buttons: `New game`, `Take back`, `Resign`, `Flip board`, `Connect board`,
    `Disconnect board`, `Restart engine`; new-game choices: `Play as White`, `Play as Black`,
    and the five strength labels from decision 2.
  - Confirmations: resign — `Resign this game?` with `Resign` / `Cancel`; new game mid-game —
    `Start a new game? The current game will be lost.` with `New game` / `Cancel`.

### 7. Serialisation: `serde` + `serde_json` for messages and the save file

**Decision:** use `serde` + `serde_json` (crates.io; MIT/Apache-2.0) for both the frontend
messages and the save file. Reasons: QML parses JSON natively (`JSON.parse`), the save file is
untrusted input and a hand-written parser for it would be far more than "a few lines of code"
(the AGENTS.md rule), and serde derives keep the schema and its validation in one place.
Versions checked 2026-12-28 on crates.io: `serde` 1.x, `serde_json` 1.x (both actively
maintained).

**Save schema** (JSON, one file `save`, backup `save.prev`, at
`/home/root/.local/share/paperchess/` on the tablet — outside the AppLoad package folder,
which a reinstall or update replaces; the path is a config value set to a temporary directory
in tests):

```json
{
  "version": 1,
  "colour": "white",
  "strength": 11,
  "startFen": "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
  "moves": ["e4", "e5", "Nf3"],
  "resigned": false
}
```

`resigned` is optional (default `false`; written by the app, absent in files without it): resigning
is not a move, so without the field a resigned game would come back playable after a restart.
A file that says `resigned` for a game that is over already is inconsistent and damaged. Unknown
other fields are damage as well. `moves` are in SAN, as the move list shows them, and `strength`
must be one of the five levels (2, 6, 11, 16, 20).

The position is **not stored**: it is rebuilt by replaying `moves` from `startFen` with
`shakmaty`, and the replay doubles as validation — an illegal move, an unknown version,
non-UTF-8 garbage, truncation or an oversized file (> 64 KiB) makes the save "damaged" and
triggers the documented fallback, never a panic. Saving rotates: the current `save` is renamed
to `save.prev` before the new `save` is written (temp file → `fsync(file)` → rename →
`fsync(dir)`), so a damaged current save always has the state one save earlier to fall back
to. Rotation on every save is deliberate: it costs one rename and guarantees the "previous
save" is exactly one save older, with no separate policy.

Implementation note: `save.tmp` is written and synced before the rotation, so a failing write
leaves `save` in place and the window with no `save` is one rename long; the effects are the
same as in the order above.

Three edge cases of the rotation are specified and tested (task 4.2):

- **A damaged `save` is never rotated into `save.prev`.** After a fallback to `save.prev`,
  the damaged `save` is moved to `save.damaged` (one slot, overwritten by the next damaged
  file; nothing is ever deleted: "a saved game is never lost", and a file of a newer version
  is also kept), so the good older save survives the fallback and the next save cannot rotate
  it over `save.prev`. A `save` that is only **unreadable** (permissions, I/O error, a
  directory) is not touched; the next save does not rotate it either and, when it cannot be
  set aside, fails with an error that keeps `save.prev`. When `save` is missing, a complete
  `save.tmp` (a save that was synced but not renamed) is the newest state and wins over
  `save.prev`.
- **A crash between the rotation and the new rename** leaves `save.prev` and no `save`. The
  app continues **silently from `save.prev`** — no message; the user loses at most the move
  since the last rotation, which is exactly the "crash during saving" guarantee.
- **Neither file exists** (first start) — the app starts a new game **silently**, with no
  message.

**Message payloads**: the schema is in decision 9. Contents are JSON.

Inbound frames over 10 MiB, malformed JSON or unknown commands are logged and ignored — the
endpoint never panics on untrusted input (AGENTS.md).

### 8. Board access: a usbfs device behind a trait

`docs/chessnut-air-probe.sh` proves the board works over **usbfs** (there is no `hidraw` on
the tablet): open `/dev/bus/usb/BBB/DDD` for the device `2d80:8002`, detach the kernel
`usbhid` driver, claim interface 0, and do interrupt transfers on endpoint `0x81` (in) and
`0x01` (out).

**Decision:** implement a `BoardDevice` trait (`open`, `read_position`, `write_leds`,
`close`) with one usbfs implementation using `libc` ioctls — `USBDEVFS_CONNECTINFO`/sysfs
scan to find `2d80:8002` under `/dev/bus/usb`, `USBDEVFS_DISCONNECT` (or `USBDEVFS_IOCTL`
with the HID disconnect) to detach `usbhid`, `USBDEVFS_CLAIMINTERFACE` for interface 0,
`USBDEVFS_SUBMITURB`/`REAPURB` for the interrupt transfers — and a fake implementation in
tests driven by the recorded streams in `docs/`. **Every error from any usbfs operation maps
to "board disconnected"**: the game continues by touch, `gadget` is restored, and the user can
reconnect (spec `chessnut-air`). Unit tests cover what works without hardware: device lookup
over a fake devfs/sysfs tree, and the error→disconnect mapping for each failing step
(task 8.1). Claim, read, release and reattach on real hardware are Manual check 10.13.

As built: the trait is `poll_fd`, `write`, `read_report`, `close` (the controller owns the game
logic, the device only moves bytes). Reads and writes are both URBs, reaped with
`REAPURBNDELAY`, so the loop never blocks; `POLLOUT` on the usbfs descriptor means a transfer
completed. `USBDEVFS_BULK` is not used because it blocks.

### 9. Controller: one loop wiring game, engine, save and UI

The backend runs a single controller loop: it owns the game state, asks the engine (whose
stdout is read on its own thread/reader, so a running search never blocks commands), reads
the board device, and exchanges JSON messages with the frontend over the AppLoad endpoint
(decisions 3 and 7). Every frontend command is answered while a search runs — the engine's
reader thread delivers `bestmove` asynchronously into the loop. The controller thread is the
long-lived thread that spawns the engine (decision 2); the backend's own `PR_SET_PDEATHSIG`
is set on the main thread early in `main`, before any thread starts (decision 4). An
integration test drives the whole backend through the endpoint with the real
`/usr/games/stockfish` (skip-with-message when missing): new game, move, engine reply, take
back, resign, restore (task 6.1); the board is wired and tested with a fake device in task
8.6.

**Message schema** (frontend ↔ backend; contents JSON, types from decision 3). The frontend
holds no chess rules and no status texts: it draws what the state message says.

- Type `1`, command (frontend → backend), one object with a `cmd` field:
  `{"cmd":"state"}` (send the state now; sent once at start) ·
  `{"cmd":"move","from":"e2","to":"e4","promotion":"q"}` (`promotion` only for a promotion) ·
  `{"cmd":"promote","piece":"n"}` (replace the promotion of the last move; `q r b n`) ·
  `{"cmd":"newGame","colour":"white"|"black","strength":2|6|11|16|20}` ·
  `{"cmd":"takeBack"}` · `{"cmd":"resign"}` · `{"cmd":"flip"}` · `{"cmd":"restartEngine"}` ·
  `{"cmd":"connectBoard"}` · `{"cmd":"disconnectBoard"}`.
- Type `2`, state (backend → frontend), one flat object, always complete. The frontend
  cleans it on arrival (`frontend/State.js`: right types, known enum values only, bounded
  lists, anything else replaced by a safe default):
  `fen` (string) · `orientation` (`"white"|"black"`, the side at the bottom) ·
  `turn` (`"white"|"black"`, who is to move; **reserved**, the frontend does not use it) ·
  `userColour` (the colour of the picker pieces) ·
  `legalMoves` (UCI, **castling as the king's two-square move** such as `e1g1`, **promotion with a
  lower-case letter, one entry per promotion piece** such as `e7e8q`, `e7e8r`, `e7e8b`, `e7e8n`;
  only the user's moves, only on the user's turn while the game is playing, otherwise `[]`) ·
  `moves` (SAN list) ·
  `lastMove` (`{"from","to"}` or `null`; **not drawn**: a last-move highlight would redraw four
  squares after a quiet move instead of the two that changed. This is a deliberate e-ink
  trade-off (2 redraws, not 4), and the spec does not ask for a highlight; it can be added
  later with its own dirty-set rule) ·
  `status` (the whole status-line text, shown as is) ·
  `notice` (string, may be empty: the save-failure text while saves fail. It is **not** part of
  `status`: the frontend shows it on a second line under the status, in the 130 px status area
  (the status keeps its two lines; the notice takes a 44 px strip under them), so a failed save
  is visible together with any status such as a game-over text; a USB-port failure is a notice
  too, and both are joined as `<save>  ·  <usb>`) ·
  `engine` (`"idle"|"thinking"|"stopped"`) · `board` (`"disconnected"|"connecting"|"connected"`) ·
  `boardWait` (`"none"|"makeMove"|"mismatch"`: the engine's move waits to be made on the board, or
  the board shows what the game does not) and `mismatchSquares` (square names, at most 8 as
  the recognizer lists them; `[]` unless `boardWait` is `"mismatch"`) — used since task 8.6; the
  frontend does not draw them, the status text says it ·
  `battery` (`{"percent","charging"}` of the board, or `null`; **reserved**, the frontend does not
  use it) ·
  `gameInProgress` (bool: true when the game's status is `Playing` **and** either at least one
  ply was played or the engine is thinking or starting — a fresh game as Black, with the engine
  about to move, is in progress; a fresh game as White is not) ·
  `promotionCorrection` (`{"square","piece"}` or `null`; set while the board's promotion to a
  queen can still be changed on the screen).
- **After every command the backend sends a full state, refused commands included** (an illegal
  or stale move, a malformed command, a command in the wrong state). A refused command changes
  nothing and may set a short `notice`, or none. The frontend never moves a piece on its own:
  it waits for the state. A move computed from stale `legalMoves` is refused by the backend,
  which checks every move against the game.
- **The dirty set** (decision 6, task 6.2) is **computed by the frontend** from two consecutive
  state messages: the squares whose piece changed (a diff of the two FENs; all 64 when the
  board is flipped), and whether the move list and the status line changed. The backend sends no
  dirty field.
- Status priority, chosen by the backend (task 6.1): game-over text, engine stopped, the
  damaged-save text, promotion default text, board mismatch, "Make Stockfish's move on the
  board", thinking, "The USB port could not be switched." (a failed `host` write),
  connecting, "Your move — on the board or on the screen." (a board connected and in sync, the
  user's turn), empty (a board connected, nothing to say), not connected. Every text is a
  constant of the backend's `texts` module, which tests compare with the spec strings.
- Type `3`, event: sent since task 8.6, after the state they belong to, the move before the
  `gameOver` it ends, `gameOver` once per game; the state carries
  everything and the frontend ignores them. `boardMoved` (a move read from the board),
  `engineMoved` (the engine's move played), `gameOver` (the game ended). The shapes: `{"event":"engineMoved","move":"e5"}` ·
  `{"event":"boardMoved","move":"e4"}` · `{"event":"gameOver","text":"Checkmate — you win."}`.

The frontend ignores messages of other types and bodies that are not a JSON object. The
backend logs and ignores malformed or unknown commands (decision 3).

## Risks / Trade-offs

- [Sandbox-built binaries may not start on the tablet's older glibc] → Manual checks 10.3;
  fallback build in `ghcr.io/toltec-dev/rust:v4.0` (decision 2, checked by task 9.1).
- [Stockfish binary is large (net ~94 MiB embedded)] → Manual size check 10.4; if the tablet
  cannot take it, escalate to the board member (smaller/older engine is a scope decision).
- [`shakmaty` is GPL-3.0-or-later] → the project is already GPL-3.0; `cozy-chess` (MIT) is the
  documented fallback.
- [LED byte/bit order guessed] → decode/encode test from recorded messages (task 7.1) +
  `Manual:` single-square light check 10.5 before any board lights ship as "correct".
- [Build-time NNUE download may be network-blocked] → `make package` fetches once and caches;
  `media.githubusercontent.com:443` is approved for this project; if another host is needed,
  request access per the sandbox rules.
- [AppLoad protocol details could differ on the installed AppLoad version] → the backend treats
  any unexpected socket close as "frontend gone", saves, writes `gadget` and exits cleanly;
  protocol facts above come from the current master of rm-appload.
- [Qt 6 `resources.rcc` / `QtQuick` imports may not load in the installed AppLoad] →
  **(unverified)**; task 9.1 reads rm-appload's build for its Qt version (Qt 6 confirmed in
  its own build), Manual check 10.2 settles it on the tablet.
- [A held piece or transient reading could flash the screen] → piece-count rule and the
  one-second mismatch delay (decision 5); tested in tasks 7.2–7.3, felt on the tablet in 10.6.

## Open Questions

For the board member (with recommendations; none blocks the plan):

1. **Strength list**: five levels (Gentle 2, Easy 6, Normal 11, Strong 16, Max 20) as above —
   or a different count/labels? Reversible; the engine mapping is settled.
2. **Release build path**: if the sandbox-built Stockfish binary does not start on the tablet
   (Manual check 10.3), rebuild it in `ghcr.io/toltec-dev/rust:v4.0` for releases —
   recommended; task 9.1 checks whether that image carries a C++ cross-compiler.
   Result of 9.1 (`docs/packaging.md`): the image cannot be run in the sandbox and its
   Dockerfile could not be read, so whether it has a C++ cross-compiler is **(unverified)**. The
   Stockfish binary and the backend are both linked statically (`EXTRALDFLAGS=-static`; `crt-static` in
   the package build only) so that neither depends on the tablet's libc (they still have to start
   there: Manual 10.2 and 10.3). The package carries the licence notices that static linking
   requires (`THIRD_PARTY.md`).
3. **Promotion default**: pawn left on the last rank becomes a queen, changeable on screen by
   replacing the last move and restarting the engine's search (decision 5) — recommended over
   blocking until the user places a piece.
4. **Piece-in-the-air rule**: one or two pieces removed and nothing else changed are not
   judged; every other unexplained position is a mismatch after one second (decision 5) — recommended;
   it trades a slower mismatch report for a screen that never updates mid-move.
5. **Save rotation**: `save.prev` is rotated on every save (decision 7) — recommended; it
   guarantees the fallback is exactly one save older at the cost of one rename per move.
