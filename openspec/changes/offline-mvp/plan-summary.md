# Plan summary — offline-mvp

Planning artifacts for the offline MVP (Stockfish + touch + Chessnut Air on the reMarkable 2).
No code. Files: `proposal.md`, `design.md`, `specs/*/spec.md` (7 capabilities), `tasks.md`
(10 sections, 50 tasks: 37 automated, 13 `Manual:` in section 10). `design.md` holds the full
decision write-ups; this is the index. Revised after review rounds 1 and 2 (PAPER-3).

## Decisions (one line each: reason + source)

1. **Rules crate: `shakmaty` 0.31.0** — covers every rule we need (castling, en passant,
   promotion, checkmate, stalemate, insufficient material, FEN/SAN, `halfmoves()`) and its
   GPL-3.0-or-later licence fits this GPL-3.0 repo; `cozy-chess` (MIT, last release
   2024-04-05) is the documented fallback. Source:
   `https://crates.io/api/v1/crates/shakmaty` and `.../cozy-chess`, docs.rs `Position` trait
   (2026-12-28).
2. **Repetition and 50-move tracked by the app**, not the crate — `shakmaty` provides
   `zobrist_hash()` and `halfmoves()` but no repetition counter; the app keeps the hash list
   (threefold) and reads `halfmoves() >= 100` (50-move). Source: docs.rs `shakmaty 0.31.0`
   `Position` (no repetition method).
3. **Stockfish 19 (`sf_19`) cross-compiled with `ARCH=armv7`** — the release has no Linux
   armv7 asset (only android-armv7-neon, which needs Bionic), so `make build
   ARCH=armv7 CXX=arm-linux-gnueabihf-g++`; `armv7-neon` only after a `/proc/cpuinfo` check
   (10.1). Source: `https://api.github.com/repos/official-stockfish/Stockfish/releases/latest`,
   `src/Makefile` of tag `sf_19`, `.dark-factory/Containerfile`.
4. **One NNUE net, embedded at build time** — SF19 retired the secondary net; the single net
   `nn-1a298aa575a0.nnue` (~94 MiB) is `INCBIN`-ed by `src/nnue/network.cpp`, so the package
   ships only the binary. `media.githubusercontent.com:443` approved for this project
   2026-12-28. Source: `sf_19` release notes, `src/evaluate.h`,
   `https://api.github.com/repos/official-stockfish/networks/contents/nn-1a298aa575a0.nnue`
   (98,511,183 bytes).
5. **Engine memory set explicitly: `Hash` 16, `Threads` 1** — defaults are the same today but
   an explicit set survives future default changes on a 1 GB tablet. Source: `src/engine.cpp`
   of `sf_19`.
6. **Strength via `Skill Level` with five labels (Gentle 2, Easy 6, Normal 11, Strong 16,
   Max 20)** — the option exists (0–20) and Elo mapping (1320–3190) is internal; five labels
   are enough for an MVP. Source: `src/engine.cpp`, `src/search.h` (`struct Skill`) of `sf_19`.
7. **Engine watchdog, restart button and lifecycle** — SF19 self-exits on invalid input, so
   the app validates moves with `shakmaty`, kills a hung engine after 20 s, restarts only via
   one button (`Restart engine`, status `Stockfish stopped.`), spawns the engine with
   `PR_SET_PDEATHSIG` and kills it on every exit path — no engine survives the app. Source:
   `sf_19` release notes; review finding 13.
8. **Ship Stockfish under GPL-3.0 with a source offer** — neither Toltec nor Vellum packages
   Stockfish for the rM2 (only `chessmarkable`, a QTFB app), so we build and ship it with the
   licence text and `stockfish/SOURCE`. Source: listings of `toltec-dev/toltec` `package/`
   and `vellum-dev/vellum` `packages/` (2026-12-28); GPLv3 §6.
9. **AppLoad protocol implemented fresh in our crate with `libc`** — no crates.io crate
   implements it and `std` has no `SOCK_SEQPACKET`; the endpoint (task 1.5) enforces the
   8-byte header framing, the 10 MiB limit, system types −1/−2/−3 and socket-close handling,
   unit-tested over `socketpair(AF_UNIX, SOCK_SEQPACKET)` with garbage and oversized frames.
   Source: `github.com/asivery/rm-appload` (GPL-3.0) `src/protocol.h`, `src/management.cpp`,
   `src/library.cpp`, rust-backend example. We do not copy its code.
10. **Qt 6 on the AppLoad side, confirmed** — rm-appload builds with Qt 6 (`appload.pro`
    `QT += core gui qml quickcontrols2`; its CI installs `qt6-base-dev`, links
    `/usr/lib/qt6/libexec/rcc`), checked 2026-12-28. Whether our Qt 6 `resources.rcc` and
    `QtQuick` imports load in the installed AppLoad is **(unverified)** → task 9.1 + 10.2.
11. **USB role: layered recovery, the wrapper is the fallback** — AppLoad stops the wrapper
    itself and may SIGKILL it, so: the backend — on its **main thread, early in `main`,
    before any other thread starts** (the wrapper is a single-threaded shell, so the
    spawning-thread rule that governs the engine does not apply here) — sets
    `prctl(PR_SET_PDEATHSIG, SIGTERM)` and checks `getppid()` right after: a wrapper already
    gone triggers the exit path at once; SIGTERM/SIGHUP handlers (flag/self-pipe; exit runs
    in the main loop) run the same exit path — write `gadget`, kill the engine, save and exit
    — which also fires on socket close and message −1; the wrapper forwards SIGTERM, restores
    `gadget` on backend exit, and every start restores `gadget`. Only *how* AppLoad actually
    stops the process is **(unverified)** → Manual 10.10. Source: review findings N1/N2 and
    round-4 fixes; `docs/chessnut-air.md`.
12. **Board move recognition = stable-position diff state machine with two safety rules** —
    stable = identical position in 3 consecutive reports (~10/s); a position with one or two
    pieces removed and nothing else changed is a piece in the air and is never judged, so a
    held piece never triggers anything; the mismatch text waits one full second of unexplained reports, so no screen
    update happens mid-move. Cumulative diff vs the last accepted position matches a legal
    move (simple, capture either order, castle either piece first, en passant); board moves
    are not accepted while the engine thinks; the pending-lights state is expected, not a
    mismatch (`Make Stockfish's move on the board`); take back re-anchors and never replays.
    Source: `docs/chessnut-air.md`; review finding 11.
13. **Board promotion: piece placed down decides; pawn left on the last rank → queen** with
    an on-screen fix that replaces the last move and restarts the engine's search — blocking
    the game on a missing piece is worse than a reversible default. Source: design decision 5;
    open question 3.
14. **Serialisation: `serde` + `serde_json`** for frontend messages and the save file — QML
    parses JSON natively and a hand-written parser for untrusted JSON is far more than "a few
    lines"; save schema = `{version, colour, strength, startFen, moves}`, position rebuilt by
    replaying moves and validated with `shakmaty`; truncated/garbage/wrong-version/illegal/
    oversized input never panics. Source: crates.io (checked 2026-12-28); review finding 5.
15. **Save guarantee: rotate + fsync + rename + fsync(dir), outside the package folder** —
    `save` is rotated to `save.prev` before every save, then written temp → `fsync(file)` →
    rename → `fsync(dir)`; stored in `/home/root/.local/share/paperchess/` (created on first
    save, configurable for tests) so a reinstall or update cannot replace it. Rotation edge
    cases are specified and tested: a damaged `save` is never rotated into `save.prev`
    (deleted or overwritten after fallback); a crash between rotation and rename continues
    **silently** from `save.prev`; neither file (first start) starts a new game **silently**.
    Source: review findings 4, N4, N7.
16. **Board access: usbfs device behind a `BoardDevice` trait** — no `hidraw` on the tablet;
    `libc` ioctls find `2d80:8002` under `/dev/bus/usb`, detach `usbhid`, claim interface 0,
    interrupt transfers on 0x81/0x01, release and reattach; every error maps to "board
    disconnected"; lookup and error mapping unit-tested over a fake filesystem tree, real
    claim/read/release/reattach in 10.13. Source: `docs/chessnut-air-probe.sh`; review
    finding 3.
17. **Screen at 1404×1872 portrait**: ~130 px status area (two status lines and a 44 px notice strip), 1404×1404 board (175.5 px squares),
    ≥120×100 px button row, scrollable ~188 px move list; the QML tests assert the app's
    dirty set (a model), real refresh/ghosting stays `Manual:` (10.12). Source: `AGENTS.md`
    resolution; refresh mechanism unverified.
18. **Exact user-facing texts fixed in the specs** (waiting, `Stockfish stopped.` + `Restart
    engine`, board disconnected, `Connecting to the board…`, `Make Stockfish's move on the
    board`, board differs, all game-over texts, damaged save, promotion default, button
    labels, resign/new-game confirmations) so tests and the tablet build assert the same
    strings. Source: spec deltas `game-screen`, `chess-game`, `saved-game`, `chessnut-air`.

## "(unverified)" items and what settles them

| Item | Settled by |
| --- | --- |
| rM2 CPU NEON flag (`armv7` vs `armv7-neon`) | Manual 10.1 (`/proc/cpuinfo`) |
| Sandbox-built Stockfish starts on tablet glibc | Manual 10.3; fallback in `ghcr.io/toltec-dev/rust:v4.0`, image checked by task 9.1 |
| Stockfish size/memory on 1 GB tablet | Manuals 10.3–10.4 |
| Qt 6 `resources.rcc` + `QtQuick` imports load in installed AppLoad | Task 9.1 (rm-appload source read: Qt 6 confirmed) + Manual 10.2 |
| App close from AppLoad's UI restores `gadget` | Signal path automated (8.3); how AppLoad stops the process settled by Manual 10.10 |
| Backend may write the sysfs role file (probe ran as root) | Manual 10.11 |
| LED byte/bit order | Task 7.1 decode/encode test + Manual 10.5 (light a2 only) |
| Real partial refresh / ghosting on e-ink | Dirty-set model tested in 6.2; reality in Manual 10.12 |
| Sleep with board connected | Manual 10.9 |
| usbfs claim/read/release/reattach on real hardware | Task 8.1 fake-tree tests + Manual 10.13 |

## Open questions for the board member (none blocks the plan)

1. **Strength list** — five levels (Gentle 2 … Max 20) or a different count/labels?
   Recommendation: keep five; reversible, engine mapping settled.
2. **Release build path** — if the sandbox-built Stockfish binary does not start on the
   tablet (10.3), rebuild releases in `ghcr.io/toltec-dev/rust:v4.0`? Recommendation: yes;
   task 9.1 checks the image carries a C++ cross-compiler.
3. **Promotion default** — pawn left on the last rank becomes a queen, changeable on screen by
   replacing the last move and restarting the search, instead of blocking? Recommendation:
   queen default.
4. **Piece-in-the-air rule** — do not judge one or two pieces removed with nothing else changed,
   and delay the mismatch text one second (design decision 5)? Recommendation: yes; trades a
   slower mismatch report for a screen that never updates mid-move. If the answer is **no**:
   task 7.2 (drop the piece-count rule from the state machine) and task 7.3 (drop the
   one-second delay; judge after the 3-report window) change.
5. **Save rotation** — `save.prev` rotated on every save (design decision 7)? Recommendation:
   yes; the fallback is then exactly one save older, at one rename per move. If the answer is
   **no**: task 4.1 (no rotation in the save path), task 4.2 (no `save.prev` fallback and its
   silent-path scenarios) and the saved-game spec's "A previous save is kept" and "Missing
   save files start cleanly" requirements change.

## Coverage of review findings

**Round 1** (6 major, 8 minor — all resolved, confirmed by the reviewer): endpoint +
controller (1.5, 6.1), wrapper/kill gaps (design 4, packaging spec, 8.2–8.3, 9.3, 10.10),
usbfs layer (design 8, 8.1, 10.13), save guarantee (design 7, 4.1–4.3), serialisation
(design 7, 1.1, 4.2), coverage gaps (3.4, 1.4, 10.9, `Connecting to the board…`), Toltec
check first in section 9 (9.1), Qt version (design 2, 9.1, 10.2), `.cargo/config.toml` + CI
image (1.3, project-setup spec), take-back cases (chess-game spec, 2.3), board interplay
(chessnut-air spec, 7.3, 8.4), promotion correction (design 5, 5.2, 7.4), engine leak +
restart button (design 2/6, 3.1–3.2, engine spec), references fixed, sections split 5/6 and
7/8.

**Round 2** (2 major, 6 minor — all addressed here):

- N1 wrapper-SIGKILL gap → design 4 rewritten: backend `PR_SET_PDEATHSIG(SIGTERM)` +
  SIGTERM/SIGHUP handlers (flag/self-pipe, exit in the main loop) run the same exit path as
  socket close/−1; case now counts as covered, only *how* AppLoad stops the process is
  unverified (10.10); chessnut-air + packaging specs updated; test in 8.3. Round 4 tightened
  it: `getppid()` check right after the `prctl` (wrapper already gone → exit path at once)
  and the backend's own `prctl` moved to the main thread early in `main` — the
  spawning-thread rule applies to the engine only (design 2/4/9, 8.3).
- N2 no PDEATHSIG task / shell fake → prctl call + test added to 8.3; 9.3 builds the real
  backend binary for its test; the spawning-thread rule stated in design 2/9 and task 3.1
  (engine only; the backend's own `prctl` is a main-thread-early-in-`main` rule, decision 4).
- N3 forward dependencies → board dropped from 6.1, wired and tested in new 8.6; restore-on-
  start wiring moved from 4.3 to 6.1, 4.3 keeps library-level save-lifecycle tests.
- N4 save rotation edge cases → damaged `save` never rotated into `save.prev` (deleted or
  overwritten after fallback); crash between rotation and rename → silent continue from
  `save.prev`; first start (no files) → silent new game; all three in design 7, the
  saved-game spec and task 4.2.
- N5 sections 7/8 overlap → mismatch handling has a single owner (7.3, incl. connect-mid-
  game and engine-turn interlocks); lights-pending and take-back-clears-lights moved to 8.4
  (no dependency of 7.3 on lights); socket-close → `gadget` test lives in 8.3 only; 8.2 keeps
  start/disconnect role writes.
- N6 gate-failure test scope → `make test-gates` is a separate target CI runs in addition to
  `make check`; it calls the individual gate commands on a temporary copy, never `make check`
  recursively (tasks 1.3–1.4, project-setup spec).
- N7 save directory → created on first save (task 4.1, saved-game spec scenario); "created,
  writable, survives a reboot" added to Manual 10.2.
- N8 open questions 4/5 → the tasks that change on a "no" are named above.

## Validation

```
$ openspec validate offline-mvp --strict
Change 'offline-mvp' is valid
```
