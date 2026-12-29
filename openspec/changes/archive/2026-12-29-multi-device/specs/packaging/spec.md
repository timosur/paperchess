# Spec Delta

## MODIFIED Requirements

### Requirement: `make package` builds the AppLoad folder

`make package` SHALL produce one AppLoad folder per CPU, `dist/armv7/paperchess/` and
`dist/aarch64/paperchess/`, each with exactly the files AppLoad needs: `manifest.json`,
`icon.png`, `resources.rcc`, `backend/entry`, and Stockfish with its licence files. Both
binaries SHALL be built for the folder's CPU (`armv7-unknown-linux-gnueabihf` or
`aarch64-unknown-linux-gnu`).

#### Scenario: Package is complete

- **WHEN** `make package` runs on a clean tree
- **THEN** each of the two folders contains `manifest.json`, `icon.png`, `resources.rcc`,
  `backend/entry`, the real backend binary, the Stockfish binary, `LICENSE`, `SOURCE`,
  `THIRD_PARTY.md`, `licenses/LGPL-2.1.txt`, `licenses/glibc-copyright.txt`, the Stockfish GPL-3.0 text and a `stockfish/SOURCE` file; both binaries are
  statically linked, 32-bit ARM hard-float ELF files in `armv7` and 64-bit ARM (AArch64) ELF files in `aarch64`

#### Scenario: The two folders differ only in their binaries

- **WHEN** the two folders are compared
- **THEN** every file is identical except the two binaries and the build lines of `SOURCE`
  and `stockfish/SOURCE`

#### Scenario: A binary for the wrong CPU

- **WHEN** a binary in one of the folders is built for the other CPU
- **THEN** the package test fails and names the file

#### Scenario: Manifest names the app

- **WHEN** the produced `manifest.json` is read
- **THEN** it declares a unique `id`, the name `Paperchess`, `loadsBackend: true`, the
  frontend entry point, `supportsScaling: false`, `aspectRatio: "original"` and `width: 1404`
