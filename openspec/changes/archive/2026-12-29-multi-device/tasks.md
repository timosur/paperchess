# Tasks

Names in backticks after a capability are spec scenarios. Every section leaves `make check` passing.

## 1. A second CPU in the check

- [x] 1.1 `.dark-factory/Containerfile`: install `g++-aarch64-linux-gnu`, add the Rust target `aarch64-unknown-linux-gnu` and set `CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc`. Check whether `.github/workflows/sandbox-image.yml` needs to change, and rebuild the image. Verify: in the new image, `aarch64-linux-gnu-gcc --version` and `rustup target list --installed` name the new target.
- [x] 1.2 `.cargo/config.toml`: linker for `aarch64-unknown-linux-gnu`. `scripts/gates.sh`: gate `aarch64`, a release build for that target. `Makefile`: `check` runs it after `armv7`. `scripts/test-gates.sh`: a fault that only the `aarch64` build catches, such as a `compile_error!` under `#[cfg(target_arch = "aarch64")]`, fails `make check`. Tests: `project-setup: The tablet compile is part of the check`, `Everything passes`.
- [x] 1.3 `AGENTS.md` and `.dark-factory/Containerfile`'s comment: the tablets and both CPUs replace "Only the reMarkable 2 is supported". Verify with `grep -rn "Only the reMarkable 2"`, which finds nothing. Test: `project-setup: Workflow exists and runs the gate` (the image named in the workflow carries both targets).

## 2. One package per CPU, and the app's size

- [x] 2.1 `package/manifest.json`: `"width": 1404`. `scripts/package-test.sh --sources` asserts `supportsScaling: false`, `aspectRatio: "original"` and `width: 1404`. Test: `packaging: Manifest names the app`.
- [x] 2.2 QML test `frontend/tests/tst_fit.qml`: a fake of AppLoad's window (design decision 1: a `Loader` of 1404×1872, centred, with `Scale` of `min(w/1404, h/1872)`) loads `Main.qml` in windows of 1404×1872, 1620×2160 and 954×1696. It asserts that the board's mapped rectangle covers the full width for the first two, and 954×954 with the left-over band empty for the third. It taps e2 then e4 through the scaled item and asserts the `move` command, at each size. Tests: `device-support: Same shape as the layout`, `Paper Pro Move`, `A tap after scaling`. Comment in the test: the fake follows `rm-appload` `df974a6` `window.qml`.
- [x] 2.3 `scripts/package.sh <armv7|aarch64>`, writing `dist/<arch>/paperchess/`. Per arch: Rust target, cross compiler, Stockfish `ARCH` (design decision 2). The build lines in `SOURCE` and `stockfish/SOURCE` name the arch. `make package` runs both. Verify: `make package` builds both folders, and a second run downloads and rebuilds nothing.
- [x] 2.4 `scripts/package-test.sh <folder> <arch>`: the file list for both, the ELF check per arch (32-bit ARM EABI5 hard-float, or 64-bit AArch64, static, no interpreter), and every file except the binaries and the `SOURCE` files identical between the two folders. Tests: `packaging: Package is complete`, `The two folders differ only in their binaries`, `A binary for the wrong CPU` (an `armv7` binary copied into the `aarch64` folder fails and is named), `device-support: The wrong build`.
- [x] 2.5 `docs/packaging.md`: both folders, the table of decision 2, `ARCH=armv8` and why, and the AppLoad reading of decision 1 with its commit. `README.md`: the supported tablets (reMarkable 2 tried; the others untested until section 4), which folder goes on which tablet, and the install path `/home/root/xovi/exthome/appload/paperchess/` for both. Verify that every path in them exists after `make package`.

## 3. The board only where the port can switch

- [x] 3.1 Backend: at start the controller checks whether the role file exists. Without it no role is written at start, on close or on retry, `connectBoard` is ignored, and the state carries `boardAvailable`. Tests in `backend/tests/controller_flow.rs` with `PAPERCHESS_USB_ROLE` set to a path that does not exist: `chessnut-air: A tablet without the role file` (no file created, empty notice, `boardAvailable: false`), `A command to connect anyway`, `Closing and crashing without the role file` (SIGTERM and a closed socket). With the file: `A reMarkable 2` (`boardAvailable: true`), and the existing board tests still pass.
- [x] 3.2 `backend/entry`: write `gadget` only when the role file exists, at start and at the end, with no message otherwise. `scripts/test-entry.sh`: the panic, kill and SIGTERM cases with a missing role file end with no file created and nothing on stderr about the USB port. Test: `chessnut-air: Closing and crashing without the role file` (wrapper half).
- [x] 3.3 Frontend: `State.js` cleans `boardAvailable` (only `true` is true). `GameScreen.qml` hides `button-board` and the row divides by the visible buttons. `FakeBackend.qml` and `Helpers.js` get the field. Tests: `chessnut-air: A state without the field`, `A tablet without the role file` (four buttons of 351 px, five of 280.8 px with `Restart engine`), `A reMarkable 2` (five buttons, as before); `game-screen: Buttons are large enough` in both cases.
- [x] 3.4 `README.md`: the Chessnut Air works only on the reMarkable 2, and other tablets show no board button. Verify that it names the button as `Texts.js` does.

## 4. Manual checks

- [ ] 4.1 Manual: reMarkable 2, before and after the manifest change. Before, see whether the layout fills only the top left of the screen. After, the layout fills the screen at scale 1. Note the result in `docs/packaging.md`.
- [ ] 4.2 Manual: on a reMarkable 1, Paper Pro, Paper Pro Move and Paper Pure (whichever are at hand), install the matching folder, start the app without Wi-Fi, play a touch move, let Stockfish reply, close and reopen, and confirm the game is back and no board button shows (`device-support: A game on a Paper Pro`, `A game on a reMarkable 1`). Record which tablets were tried in `README.md`. A tablet that was not tried stays "untested".
- [ ] 4.3 Manual: the pieces are sharp enough at ×1.15 (Paper Pro) and ×0.68 (Move).
- [ ] 4.4 Manual: on the Move, the squares and buttons can be hit with a finger without hitting a neighbour.
- [ ] 4.5 Manual: on a Paper Pro, how long Stockfish takes per move at `Max`, compared with the reMarkable 2. Also whether `/proc/cpuinfo` shows `asimddp`, which decides whether `armv8-dotprod` is worth a later change.
- [ ] 4.6 Manual: reMarkable 2, the board still connects, shows lights and goes back to `gadget` on close, as in the archived change's section 10.

## Workflow follow-up

- The Vellum package (`arch="aarch64 armv7"`, one `VELBUILD`, `image="ghcr.io/toltec-dev/rust:v4.0"` with `switch-aarch64.sh` and `switch-arm.sh` as `chessmarkable` uses them) is written and opened at vellum-dev/vellum by a person, after the checklist in `docs/packaging.md`.
