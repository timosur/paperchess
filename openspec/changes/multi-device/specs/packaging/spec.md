# Spec Delta

## MODIFIED Requirements

### Requirement: `make package` builds the AppLoad folder

`make package` SHALL produce one AppLoad folder per CPU, `dist/armv7/paperchess/` and
`dist/aarch64/paperchess/`, each containing exactly the files AppLoad needs:
`manifest.json` (with `id`, `name`, `loadsBackend: true`, `entry` and the display fields),
`icon.png`, `resources.rcc` (compiled from the QML sources with `rcc`), `backend/entry`, and
the Stockfish binary with its licence files. The backend and Stockfish SHALL be built for
`armv7-unknown-linux-gnueabihf` in the first folder and for `aarch64-unknown-linux-gnu` in the
second. Everything but the two binaries and the build lines in the `SOURCE` files SHALL be the same in both.

#### Scenario: Package is complete

- **WHEN** `make package` runs on a clean tree
- **THEN** each of the two folders contains `manifest.json`, `icon.png`, `resources.rcc`,
  `backend/entry`, the real backend binary, the Stockfish binary, `LICENSE`, `SOURCE`,
  `THIRD_PARTY.md`, `licenses/LGPL-2.1.txt`, `licenses/glibc-copyright.txt`, the Stockfish GPL-3.0 text and a `stockfish/SOURCE` file; both binaries are
  statically linked, 32-bit ARM hard-float ELF files in `armv7` and 64-bit ARM (AArch64) ELF files in `aarch64`

#### Scenario: A binary for the wrong CPU

- **WHEN** a binary in one of the folders is built for the other CPU
- **THEN** the package test fails and names the file

#### Scenario: Manifest names the app

- **WHEN** the produced `manifest.json` is read
- **THEN** it declares a unique `id`, the name `Paperchess`, `loadsBackend: true`, the
  frontend entry point, `supportsScaling: false`, `aspectRatio: "original"` and `width: 1404`
