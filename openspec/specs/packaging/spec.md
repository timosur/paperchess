# packaging Specification

## Purpose

The package that runs on the tablet: the AppLoad folder `make package` produces — manifest,
icon, compiled QML, the backend behind a `gadget`-restoring wrapper, and Stockfish with its
GPL-3.0 licence and source offer.

## Requirements

### Requirement: `make package` builds the AppLoad folder

`make package` SHALL produce one AppLoad folder per CPU, `dist/armv7/paperchess/` and
`dist/aarch64/paperchess/`, each with exactly the files AppLoad needs: `manifest.json`,
`icon.png`, `resources.rcc`, `backend/entry`, Stockfish with its licence files, and the bundled puzzles in `puzzles/`. Both
binaries SHALL be built for the folder's CPU (`armv7-unknown-linux-gnueabihf` or
`aarch64-unknown-linux-gnu`).

#### Scenario: Package is complete

- **WHEN** `make package` runs on a clean tree
- **THEN** each of the two folders contains `manifest.json`, `icon.png`, `resources.rcc`,
  `backend/entry`, the real backend binary, the Stockfish binary, `LICENSE`, `SOURCE`,
  `THIRD_PARTY.md`, `licenses/LGPL-2.1.txt`, `licenses/glibc-copyright.txt`, the Stockfish GPL-3.0 text and a `stockfish/SOURCE` file, `puzzles/bundled.tsv` and `puzzles/SOURCE`; both binaries are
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

### Requirement: `backend/entry` restores the `gadget` role

`backend/entry` SHALL be a wrapper that writes `gadget` to the USB role file at start, runs
the real backend with the socket path from argv[1], forwards SIGTERM to the backend, and
writes `gadget` again when the backend exits. Because AppLoad stops the wrapper itself, the
backend additionally exits by itself when its socket closes, and on the SIGTERM the kernel
sends it when its parent dies — writing `gadget` on that path; the start-time restore is the
fallback for whatever remains.

#### Scenario: Wrapper covers a backend panic

- **WHEN** the real backend panics
- **THEN** the wrapper's exit path runs and the port is back in `gadget`

#### Scenario: Wrapper covers a killed backend

- **WHEN** the real backend process is killed
- **THEN** the wrapper's exit path runs and the port is back in `gadget`

#### Scenario: Wrapper is killed

- **WHEN** the wrapper itself is killed (AppLoad's close path may stop that process)
- **THEN** the kernel sends the backend SIGTERM because its parent died, the backend's
  handler writes `gadget` and it exits, and the start-time restore covers whatever remains

### Requirement: Stockfish ships under its licence

The package SHALL include the Stockfish binary, an unmodified copy of the GPL-3.0 licence
text, and a `stockfish/SOURCE` file naming the exact Stockfish version (tag and commit), the
build command and how to obtain the corresponding source, satisfying the GPL's written-offer
requirement.

#### Scenario: Licence travels with the binary

- **WHEN** the package folder is inspected
- **THEN** the GPL-3.0 text and `stockfish/SOURCE` sit next to the Stockfish binary

### Requirement: The package works offline

Installing the package on a tablet SHALL require no network: everything the app needs at
runtime — QML, backend, engine and its embedded evaluation network — is inside the folder.

#### Scenario: First launch without Wi-Fi

- **WHEN** the package is copied onto a tablet with no Wi-Fi and started
- **THEN** the app runs and Stockfish plays, with nothing downloaded at runtime

### Requirement: The piece pictures ship with the app and their credit

The package SHALL contain the pictures of all twelve pieces inside `resources.rcc`, and `THIRD_PARTY.md` SHALL name their author, their origin and their licence.

#### Scenario: All pictures are in the package

- **WHEN** the package is built
- **THEN** `resources.rcc` holds the twelve piece pictures, and the package test fails if one is missing

#### Scenario: The credit travels with the package

- **WHEN** `THIRD_PARTY.md` in the package is read
- **THEN** it names Colin M.L. Burnett, the `cburnett` set, the address and commit it came from, and GPL-2.0-or-later

### Requirement: The opening data ships in the backend with its credit

The opening catalogue SHALL be inside the backend binary, and the package SHALL need no additional file for it. `THIRD_PARTY.md` in the package SHALL name the dataset the names, ECO codes and lines come from (the Lichess `chess-openings` dataset), its address, the commit used and its licence, and SHALL say that the texts on the ideas were written for this project and are GPL-3.0-or-later like the app.

#### Scenario: The credit travels with the package

- **WHEN** `THIRD_PARTY.md` in the package is read
- **THEN** it names `lichess-org/chess-openings`, the commit, its licence, and the statement about the texts

#### Scenario: No extra file

- **WHEN** the package folder is inspected after the catalogue is added
- **THEN** it contains the same files as before, and the package test passes without a new entry

#### Scenario: A missing credit

- **WHEN** `THIRD_PARTY.md` does not name the dataset or its licence
- **THEN** the package test fails and names the missing item

### Requirement: The bundled puzzles ship with their origin

The package SHALL contain `puzzles/bundled.tsv` and a `puzzles/SOURCE` file naming the Lichess puzzle database, its address, the date it was downloaded and its licence (CC0), and `THIRD_PARTY.md` SHALL name the same. The puzzles SHALL work without a network. The file SHALL NOT be changed by the build for one CPU or the other.

#### Scenario: The credit travels with the package

- **WHEN** `puzzles/SOURCE` and `THIRD_PARTY.md` in the package are read
- **THEN** both name the Lichess puzzle database, `https://database.lichess.org/#puzzles`, the download date and CC0

#### Scenario: A missing or empty puzzle file

- **WHEN** the package test finds `puzzles/bundled.tsv` missing or with no puzzle line
- **THEN** the test fails and names the file

#### Scenario: First launch without Wi-Fi

- **WHEN** the package is copied onto a tablet with no Wi-Fi and a bundled puzzle is started
- **THEN** it works with nothing downloaded at runtime
