# Design

## Context

See `proposal.md` for why. What was read to plan this, and what it says:

- **AppLoad** (`asivery/rm-appload` at `df974a6d641f37492df04013c53df2e5d6403488`, the commit `docs/packaging.md` already uses). `src/library.cpp` `parseAspectRatioAndWidth`: `aspectRatio: "original"` means 0.75, and its default width is 1620. A numeric `width` replaces that default. `resources/qml/appload.qml` sets the app's content size to `width × width / aspectRatio`. With `supportsScaling: false`, `resources/qml/window.qml` loads the root QML in a `Loader` of that size, centred, with a uniform `Scale` of `min(window width / content width, window height / content height)`. A `Loader` with a set size resizes its item, so `Main.qml`'s own `width: 1404` is overridden. `src/qtfb/common.h` names the screens: reMarkable 2 1404×1872, Paper Pro 1620×2160, Paper Pro Move 954×1696, Paper Pure 1404×1872.
- **Vellum** (`vellum-dev/vellum` at `e84555b`). `scripts/generate-metadata.sh` maps `armv7` to rm1 and rm2, and `aarch64` to rmpp, rmppm, rmppmove and rmppure. The `appload` package is built for both. `chessmarkable` builds a Rust app in `ghcr.io/toltec-dev/rust:v4.0` with `. /opt/x-tools/switch-aarch64.sh` or `switch-arm.sh` per `$CARCH`.
- **Paperchess today.** The layout is fixed at 1404×1872 (`GameScreen.qml`: status 130, board 1404, buttons 150, move list 188). The USB role path is the reMarkable 2's, in `usb_role.rs` and `backend/entry`. The button row divides its width by the number of visible buttons, as `Restart engine` already does.

The reMarkable 1's screen is not in `common.h`. That it is 1404×1872 is from memory **(unverified)**, and so is whether AppLoad runs there at all, though Vellum ships it for `armv7` without excluding rm1.

## Goals / Non-Goals

Goals: one QML source, two builds, no device detection in the app.

Non-goals: a layout per screen, telling the tablets apart at runtime, the board on any tablet but the reMarkable 2.

## Decisions

### 1. AppLoad scales; the app keeps its 1404×1872 layout

`manifest.json` gets `"width": 1404`. With `"aspectRatio": "original"` (0.75) the content is 1404×1872 on every tablet, and AppLoad scales it:

| Tablet | Screen | Scale | Board on screen | Left over |
|---|---|---|---|---|
| reMarkable 1, 2, Paper Pure | 1404×1872 | 1 | 1404 px | none |
| Paper Pro | 1620×2160 | 1.154 | 1620 px | none |
| Paper Pro Move | 954×1696 | 0.679 | 954 px | 425 px, split above and below |

Alternatives:
- `supportsScaling: true`, with the layout computed from the window size. Every pixel position in `GameScreen.qml`, in `start-menu`'s design and in `lichess-play`'s design would become a formula, and the tests would run per size. This is the right step only if the Move gets its own layout. It doesn't now.
- `aspectRatio: "auto"`, so the content takes the screen's size. That is the same work as above.
- Keeping `"original"` without a `width`. The content would be 1620×2160 and the 1404×1872 layout would fill only part of it. This is probably today's bug on the reMarkable 2 (Manual 4.1).

What the scale means for the rules in force:
- The "about 175 px" squares and "at least 100 px" buttons of `game-screen` count in the app's 1404×1872 coordinates. On the Move that is about 119 px per square and 102 px for the 150 px button row. The Move's screen has about 264 ppi to the reMarkable 2's 226 (from memory, **unverified**), so a square is about 11 mm across, against 20 mm. That is small but tappable (Manual 4.4).
- "A picture SHALL be shown at its stored size, without scaling" still holds inside the app. AppLoad's scale applies to the whole window. Whether the pieces stay sharp at ×1.15 and ×0.68 is Manual 4.3.
- The partial refresh is computed in app coordinates and is not affected. The real refresh behaviour on each screen is a manual check.

### 2. Two CPUs, one script

`scripts/package.sh <arch>` takes `armv7` or `aarch64` and writes `dist/<arch>/paperchess/`. `make package` runs it for both. Per arch, three values change and nothing else:

| | `armv7` | `aarch64` |
|---|---|---|
| Rust target | `armv7-unknown-linux-gnueabihf` | `aarch64-unknown-linux-gnu` |
| C/C++ cross compiler | `arm-linux-gnueabihf-g++` | `aarch64-linux-gnu-g++` |
| Stockfish `ARCH` | `armv7` | `armv8` |

`ARCH=armv8` is Stockfish's baseline for 64-bit ARM, with NEON and without `dotprod`. Which Cortex cores the Paper Pro family has is not checked here **(unverified)**, so the baseline is the one that runs on all of them. A faster `armv8-dotprod` build waits until a tablet shows it is supported. Both binaries stay static.

The Stockfish sources are shared in `build/cache/`. The built engine is already cached by its build command, so each arch has its own cache entry. `scripts/package-test.sh` takes the arch and checks the ELF class and machine: 32-bit ARM EABI5 hard-float, or 64-bit AArch64.

`make check` gets a gate `aarch64` after `armv7`. `.cargo/config.toml` gets the linker `aarch64-linux-gnu-gcc`. The Containerfile installs `g++-aarch64-linux-gnu` and adds the Rust target. The sandbox image is built by `sandbox-image.yml`, which has to run before CI can pass. That ordering is task 1.1.

Alternative: one folder with both backends and a shell switch in `backend/entry`. One package would fit every tablet, but it doubles the download and has to tell the CPUs apart at runtime. Vellum already builds per arch.

### 3. The board where the role file exists

The controller checks once at start whether the role file exists (`Path::exists`). `PAPERCHESS_USB_ROLE` keeps overriding the path, so tests can point it at a missing file. If the file is missing:

- `BoardLink` is not created to write anything. Start, close and the retry of `gadget` write nothing.
- `connectBoard` is ignored and the state stays `board: "disconnected"`.
- The state carries `"boardAvailable": false`. `State.js` cleans it: anything but `true` is `false`.
- `GameScreen.qml` hides the `button-board` and gives it width 0. The row's divisor counts it only when it shows, as for `Restart engine`.
- `backend/entry` writes `gadget` only `if [ -e "$role" ]`, at start and at the end, and says nothing otherwise.

A role file that exists but cannot be written behaves as today: `The USB port could not be switched.`

Why the file and not the tablet's model: the file is exactly what the app needs to switch the port. A model check would need a second list to keep up to date. The cost: a future tablet whose role file has this path but works differently would be offered the board. No such tablet is known.

### 4. The screen

- **1404×1872 layout:** with the board button there, nothing changes. Without it, the row has `New game`, `Take back`, `Resign` and `Flip`, each 351 px wide and 150 px tall, and five buttons of 280.8 px when `Restart engine` shows. The other areas keep their positions.
- **Touch targets:** unchanged in app coordinates. Scale per tablet is in decision 1.
- **Refresh:** unchanged. `boardAvailable` is constant for a run, so it never marks anything for redraw after the first state.
- **Empty state:** before the first state the button is hidden, because the cleaned default is `false`. On a reMarkable 2 it appears with the first state.
- **Waiting and error states:** unchanged, and none can show without the role file.

### 5. `start-menu`

`start-menu` replaces the board button with a `Chessnut Air` choice in the menu. Whichever change is applied second hides that choice when `boardAvailable` is false, with the same test. Neither change's spec contradicts the other.

## Risks / Trade-offs

- [The Move wastes a quarter of its screen] → Accepted for now. A Move layout is a later change on top of `supportsScaling: true`.
- [The reMarkable 1, the Paper Pro family and AppLoad there were never tried] → Section 4 has a manual check per tablet. Until those pass, the README calls them untested, and a Vellum package can exclude a tablet with `!rm1` and the like.
- [A layout bug on the reMarkable 2 since the first version (decision 1)] → The manifest fix lands in section 1, and Manual 4.1 confirms it.
- [The sandbox image must be rebuilt before `make check` passes in CI] → Task 1.1 changes the image first. The `aarch64` gate says which tool is missing.
- [Stockfish `armv8` is slower than it could be] → Measure on a Paper Pro (Manual 4.5) before choosing another `ARCH`.

## Migration Plan

`dist/paperchess/` becomes `dist/armv7/paperchess/`. A reMarkable 2 that already has the app gets the new folder copied over the old one, as before. The app folder name on the tablet stays `paperchess`, and the save file is untouched. Rollback: copy the old folder back.

## Open Questions

- Which cores the Paper Pro family has, and whether `armv8-dotprod` runs there. This changes only Stockfish's speed, not the specs.
