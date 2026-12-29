# project-setup Specification

## Purpose

The repository's build and check system: a single `make check` command that runs every gate
(formatting, lint, tests, tablet compile), the `make package` target it feeds, and the CI
workflow that runs `make check` on every push, so no change lands unverified.

## Requirements

### Requirement: `make check` runs every gate

`make check` SHALL run, in order: `cargo fmt --check`, `cargo clippy` with warnings denied
(`-D warnings`), the Rust test suite, `qmllint` over the QML sources, the QML test suite via
`qmltestrunner`, and a release compile of the backend for `armv7-unknown-linux-gnueabihf` and
for `aarch64-unknown-linux-gnu`.
Any warning or failure SHALL fail `make check` with a non-zero exit status.

#### Scenario: Everything passes

- **WHEN** the tree is clean and `make check` is run
- **THEN** every gate runs and the command exits 0

#### Scenario: A clippy warning fails the check

- **WHEN** the backend contains code that triggers a clippy warning
- **THEN** `make check` exits non-zero and names the warning in its output

#### Scenario: A QML lint error fails the check

- **WHEN** a QML file contains a `qmllint` error
- **THEN** `make check` exits non-zero and names the file and error

#### Scenario: The tablet compile is part of the check

- **WHEN** the backend does not compile for `armv7-unknown-linux-gnueabihf` or for
  `aarch64-unknown-linux-gnu`
- **THEN** `make check` exits non-zero, even if the native build and tests pass

### Requirement: Engine tests state when the engine is missing

Engine tests SHALL use `/usr/games/stockfish` when present, and any test that needs the engine
and skips because it is missing SHALL say so explicitly in the test output rather than pass
silently.

#### Scenario: Engine present

- **WHEN** `/usr/games/stockfish` exists and the engine tests run
- **THEN** the tests exercise a real engine and exit 0

#### Scenario: Engine missing

- **WHEN** `/usr/games/stockfish` does not exist
- **THEN** the engine-dependent tests report that they were skipped because the engine is
  missing, and the rest of the suite still runs

### Requirement: CI runs `make check`

The repository SHALL contain one CI workflow that checks out the code and runs `make check`
and `make test-gates` on pushes and pull requests to the default branch, in an image that
provides the same tools `make check` needs (the Dark Factory sandbox image, or an equivalent
with Rust 1.100 and its `armv7-unknown-linux-gnueabihf` and `aarch64-unknown-linux-gnu`
targets, `arm-linux-gnueabihf-gcc`, `aarch64-linux-gnu-gcc`, the Qt 6 tools, Stockfish and `openspec`).

#### Scenario: Workflow exists and runs the gate

- **WHEN** the workflow file is inspected
- **THEN** it runs `make check` and `make test-gates` in such an image and fails when either
  fails
