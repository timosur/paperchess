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
`Manual:` check in `tasks.md`.

## Goals / Non-Goals

**Goals:**

- One Rust backend crate owning rules, game state, saving, the engine process and the board
  protocol; one QML frontend; Stockfish as a third process.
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
  **(unverified)**; task 3 first builds plain `armv7`, and the Manual check reads
  `/proc/cpuinfo`. `armv7-neon` is only switched on after that check.
- Cross-compiler: the sandbox provides `arm-linux-gnueabihf-g++`
  (`.dark-factory/Containerfile`), so `make package` builds Stockfish with
  `make build ARCH=armv7 CXX=arm-linux-gnueabihf-g++`. Whether that binary **starts** on the
  tablet is **(unverified)** — `AGENTS.md` says the sandbox glibc is newer than the tablet's.
  Fallback: rebuild in `ghcr.io/toltec-dev/rust:v4.0` (the image Vellum's chessmarkable uses,
  with `/opt/x-tools/switch-arm.sh` — source:
  `vellum-dev/vellum` `packages/chessmarkable/VELBUILD`); whether that image carries a C++
  cross-compiler is **(unverified)** and task 7 checks it. Settled by the Manual check "the
  Stockfish binary starts on the tablet".
- **NNUE network: one network, embedded.** Stockfish 19 uses the SFNNv16 architecture and
  retired the secondary (small) net — "The secondary neural network … has been retired"
  (release notes of `sf_19`). The default net is `nn-1a298aa575a0.nnue`
  (`src/evaluate.h` of `sf_19`), about 94 MiB
  (`https://api.github.com/repos/official-stockfish/networks/contents/nn-1a298aa575a0.nnue`,
  size 98,511,183 bytes). `scripts/net.sh` downloads it at build time and
  `src/nnue/network.cpp` embeds it into the binary with `INCBIN` for non-universal builds —
  so **no separate network file ships**; the package only carries the binary. Build-time
  download needs network access to `tests.stockfishchess.org` / `github.com`; if the sandbox
  blocks it, request access then.
- Binary size and memory on the tablet: **(unverified)** (net ~94 MiB embedded plus transposition
  table) → Manual checks.
- **Memory budget:** start the engine with `setoption name Hash value 16` (MB) and
  `Threads value 1` explicitly. `Hash` defaults to 16 and `Threads` to 1
  (`src/engine.cpp` of `sf_19`), but the design sets both explicitly so a future default change
  cannot blow the 1 GB budget. Expected resident use ≈ net (~94 MiB) + Hash + search stacks;
  plausibly fine on 1 GB, settled by the Manual memory check.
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
- **Licence:** Stockfish is GPL-3.0-or-later (`src/Makefile` header of `sf_19`), compatible with
  this GPL-3.0 repository. The package ships the `stockfish` binary, a copy of the GPL-3.0 text
  and a `stockfish/SOURCE` file naming the exact source (tag `sf_19`, its commit) and build
  command — the written offer GPLv3 §6 requires.
- **Existing packaging:** neither Toltec nor Vellum packages Stockfish for the rM2. Checked
  2026-12-28 by listing `toltec-dev/toltec` `package/` and `vellum-dev/vellum` `packages/`:
  chess games present are `chessmarkable` (both), no `stockfish` entry. So we build it.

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

Message types used by the app (chosen by us, stable within the app): `1` = command from
frontend, `2` = state to frontend, `3` = engine/board events to frontend, and we handle the
system types `-1`/`-2` from AppLoad.

### 4. USB port back to `gadget`: a shell wrapper around `backend/entry`

`backend/entry` is a `/bin/sh` script (AppLoad execs it via `QProcess`, so a shebang script
works) that:

1. writes `gadget` to `/sys/devices/soc0/soc/30800000.aips-bus/30b20000.usb/ci_hdrc.0/role`
   at **every start** (covers "next start after a crash"; the path and the reset-on-restart
   fact are from `docs/chessnut-air.md`),
2. runs the real binary `backend/paperchess-backend "$@"` and waits for it,
3. writes `gadget` again when the child exits — for **any** exit reason: normal close, panic,
   or `SIGKILL` of the child (the wrapper survives the child's death and its `wait` returns).

Runtime additions in the backend: write `gadget` when the board disconnects, and when the
frontend calls `terminate()`/the app closes (AppLoad kills the backend, the wrapper's exit
path runs). Switching to `host` happens only when the user taps "Connect board".

Coverage: panic ✔, child killed ✔, app close ✔, disconnect ✔, next start ✔.
Not covered: the wrapper itself being killed, and the tablet powering off — a restart resets
the role to `gadget` per `docs/chessnut-air.md` ("Writing `gadget` switches back, and so does
a restart"). What happens when the **tablet sleeps with the board connected** is unknown →
`Manual:` check. Whether the AppLoad-started backend may write the sysfs role file (the probe
ran as root over ssh) is **(unverified)** → `Manual:` check.

### 5. Move recognition on the board: a diff-against-accepted-position state machine

Inputs: position reports `01` at ~10 per second, 32 bytes, two squares per byte, squares run
h8…a1, values 0–12 (`docs/chessnut-air.md`). One reading can briefly miss a piece ("One reading
briefly missed a rook"), so:

- **Stable** = the same decoded position in **3 consecutive reports** (≈300 ms at 10/s).
- The machine diffs each stable position against the **last accepted position** (not the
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
    **queen** and the status line says "Promoted to a queen — change it on the screen", where
    the promotion picker lets the user correct it. (Decision; reversible.)
  - **Wrong square first, then corrected**: only the cumulative diff is judged, so a piece set
    down illegally and then moved on produces one legal move from the accepted position.
  - **Illegal / unexplainable position** (several pieces moved, no legal move explains the
    diff): the app shows the wrong squares and waits (see `game-screen` texts). It never
    changes the game from the board in this state.
- **Stockfish's move**: when the engine's move is played in the game, the app lights the from
  and to squares (`0a 08` + 8 LED bytes) and keeps them lit **until the board position matches
  the post-move position**; then it clears them. The LED byte/bit order is **(unverified)**
  (`docs/chessnut-air.md`, "Not known yet" — the tested pattern looks symmetric); the first
  task of the Chessnut section is a decode/encode unit test against the recorded messages plus
  a `Manual:` check that lights **a2 only**.

Connection handling from the doc: send `21 01 00` (start positions) and repeat it until
positions arrive; parse battery `2a` when it arrives; on disconnect, close the device, write
`gadget`, and keep touch play working.

### 6. Screen at 1404×1872: layout, touch targets, refresh, states

Portrait, full screen:

```text
┌────────────────────────────┐  y=0
│ status line (~90 px)       │  one line of text, exact texts below
├────────────────────────────┤
│ board 1404×1404            │  8×8 squares of ~175 px
│ (square = 1404/8)          │
├────────────────────────────┤
│ buttons row (~150 px)      │  New game · Take back · Resign · Flip · Connect board
├────────────────────────────┤
│ move list (~230 px, scroll)│  two columns of move pairs, auto-scrolls
└────────────────────────────┘  y=1872
```

- Touch targets: board squares ~175 px; every button at least 120 px wide and 100 px tall;
  the promotion picker shows four ≥120 px targets. All well above a fingertip.
- **Refresh**: after a move, redraw only the two (or four, with capture/castling) changed
  squares, the move list and the status line; never touch the other 60+ squares. On e-ink this
  limits ghosting and refresh time. How the AppLoad/xovi runtime exposes partial refresh
  (chessmarkable sets `QTFB_SHIM_RESPECT_APP_REFRESH_MODES`/`…FULL_REFRESH_REQUESTS` env vars,
  source: Vellum `external.manifest.armv7.json`) is **(unverified)** for our app; ghosting and
  refresh speed are `Manual:` checks.
- Greyscale only; pieces are drawn as filled/hollow shapes plus a letter, so they survive
  greyscale and ghosting.
- Exact user-facing texts (also written into the specs):
  - Waiting: `Stockfish is thinking…`
  - Engine crashed: `Stockfish stopped. Tap to restart it.`
  - Board disconnected: `Board is not connected. Touch play works.`
  - Board differs: `Board and game do not match: e4, d5. Move the pieces to match, or play on the screen.`
  - Game over: `Checkmate — you win.` / `Checkmate — Stockfish wins.` / `Stalemate — draw.` /
    `Draw — threefold repetition.` / `Draw — 50-move rule.` /
    `Draw — insufficient material.` / `You resigned — Stockfish wins.`
  - Damaged save: `The saved game could not be read. Started the previous save.` (or
    `…Started a new game.` when no usable backup exists)
  - Buttons: `New game`, `Take back`, `Resign`, `Flip board`, `Connect board`,
    `Disconnect board`; new-game choices: `Play as White`, `Play as Black`, and the five
    strength labels from decision 2.

## Risks / Trade-offs

- [Sandbox-built binaries may not start on the tablet's older glibc] → Manual check in
  section 8; fallback build in `ghcr.io/toltec-dev/rust:v4.0` (decision 2).
- [Stockfish binary is large (net ~94 MiB embedded)] → Manual size check; if the tablet cannot
  take it, escalate to the board member (smaller/older engine is a scope decision).
- [`shakmaty` is GPL-3.0-or-later] → the project is already GPL-3.0; `cozy-chess` (MIT) is the
  documented fallback.
- [LED byte/bit order guessed] → decode/encode test from recorded messages + `Manual:` single-
  square light check before any board lights ship as "correct".
- [Build-time NNUE download may be network-blocked in CI] → `make package` fetches once and
  caches; if blocked, request access per the sandbox rules.
- [AppLoad protocol details could differ on the installed AppLoad version] → the backend treats
  any unexpected socket close as "frontend gone" and exits cleanly; protocol facts above come
  from the current master of rm-appload.

## Open Questions

For the board member (with recommendations; none blocks the plan):

1. **Strength list**: five levels (Gentle 2, Easy 6, Normal 11, Strong 16, Max 20) as above —
   or a different count/labels? Reversible; the engine mapping is settled.
2. **Release build path**: if the sandbox-built Stockfish binary does not start on the tablet
   (Manual check), rebuild it in `ghcr.io/toltec-dev/rust:v4.0` for releases — recommended;
   needs that image to carry a C++ cross-compiler (task 7 verifies).
3. **Promotion default**: pawn left on the last rank becomes a queen with an on-screen way to
   change it — recommended over blocking until the user places a piece.