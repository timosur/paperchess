# Proposal

## Why

Paperchess is built only for the reMarkable 2. Vellum installs AppLoad on five tablets: reMarkable 1 and 2 (`armv7`), and Paper Pro, Paper Pro Move and Paper Pure (`aarch64`). Everything in the app except the USB board is plain QML and Rust, so only the build and one assumption about the screen keep it off the others. A Vellum package should offer it on all of them.

A reading of AppLoad's source (`asivery/rm-appload` at `df974a6`) also shows that the current manifest does not give the app the 1404×1872 it is drawn for. AppLoad scales a non-scaling app from a fixed content size to the screen. `aspectRatio: "original"` without a `width` makes that content size 1620×2160, so on the reMarkable 2 the 1404×1872 screen would fill only the top left of it, shrunk to 87 % **(unverified: not yet seen on the tablet)**.

## What Changes

- **The manifest states the app's size**: `"width": 1404` with `"aspectRatio": "original"`. AppLoad then gives the app 1404×1872 on every tablet and scales it to the screen: 1:1 on reMarkable 1, 2 and Paper Pure, ×1.15 on the Paper Pro, and ×0.68 on the Paper Pro Move, with an empty band below because that screen is narrower in shape. No QML layout changes, and the layouts that `start-menu` and `lichess-play` plan at 1404×1872 stay valid.
- **A second build for `aarch64`**: the backend for `aarch64-unknown-linux-gnu` and Stockfish with `ARCH=armv8`, both static like the `armv7` build. `make package` builds one AppLoad folder per CPU: `dist/armv7/paperchess/` and `dist/aarch64/paperchess/`. **BREAKING** for anyone who copies `dist/paperchess/`: the path changes.
- **`make check` compiles for both CPUs**, and the sandbox and CI image gain the `aarch64` cross compiler and Rust target.
- **The board only where it works**: the Chessnut Air is offered only when the tablet has the USB role file that the reMarkable 2 has. On other tablets the button to connect the board is not shown, the port is never written, and no USB message appears. Touch play is the same everywhere.

Works offline? **Yes, completely.** Nothing here uses the network.

Out of scope, deliberately:

- A layout made for the Paper Pro Move's narrower screen. It gets the same layout, smaller, with an empty band.
- The Chessnut Air on any tablet but the reMarkable 2. Whether the other tablets can switch their port to host is not known, and the Paper Pro family's Bluetooth is not used.
- Rotation and windowed mode.
- Colour on the Paper Pro family's screens.
- The Vellum package itself. It is a pull request to vellum-dev/vellum, written and opened by a person (`arch="aarch64 armv7"`). The checklist in `docs/packaging.md` is done before that.

## Capabilities

### New Capabilities

- `device-support`: which tablets the app runs on, how its screen fits each of them, and which build each gets.

### Modified Capabilities

- `packaging`: one AppLoad folder per CPU, and the manifest states the app's size.
- `project-setup`: `make check` compiles the backend for both CPUs, and the image has both cross compilers.
- `chessnut-air`: the board is offered only on a tablet whose USB port the app can switch; elsewhere the port is never touched.

## Impact

- `package/manifest.json` (one field).
- Build: `scripts/package.sh`, `scripts/package-test.sh`, `scripts/gates.sh`, `Makefile`, `.cargo/config.toml`, `.dark-factory/Containerfile` (`g++-aarch64-linux-gnu`, Rust target `aarch64-unknown-linux-gnu`), `.github/workflows/sandbox-image.yml` if it names the targets.
- Backend: the controller learns once at start whether the role file exists, and sends it to the frontend as the state field `boardAvailable`. `backend/entry` writes `gadget` only when the file exists.
- Frontend: `GameScreen.qml` hides the board button when `boardAvailable` is false; `State.js` cleans the field.
- Planning: whichever of `start-menu` and this change lands second applies the same rule to the menu's `Chessnut Air` choice.
- Docs: `README.md` (supported tablets, install path per CPU), `docs/packaging.md`, `AGENTS.md` (the fact "Only the reMarkable 2 is supported").
- No new dependency.
