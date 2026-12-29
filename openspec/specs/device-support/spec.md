# device-support Specification

## Purpose

Which reMarkable tablets the app runs on, which build each gets, and how the app's 1404×1872
layout fits each screen.

## Requirements

### Requirement: The app runs on every tablet Vellum supports

The app SHALL run on the reMarkable 1, reMarkable 2, Paper Pro, Paper Pro Move and Paper Pure. Each tablet SHALL get the build for its CPU: `armv7` for reMarkable 1 and 2, `aarch64` for the Paper Pro family. Playing against Stockfish by touch, the saved game and every screen SHALL work the same on all of them.

#### Scenario: A game on a Paper Pro

- **WHEN** the `aarch64` package is installed on a Paper Pro and the app is started without Wi-Fi
- **THEN** the game screen appears, a touch move is played, Stockfish replies, and the game is saved

#### Scenario: A game on a reMarkable 1

- **WHEN** the `armv7` package is installed on a reMarkable 1 and the app is started
- **THEN** the game is playable by touch exactly as on a reMarkable 2

#### Scenario: The wrong build

- **WHEN** the `armv7` backend is started on an `aarch64` tablet, or the other way round
- **THEN** this is not supported; each package names its CPU in its folder (`dist/armv7/`, `dist/aarch64/`) so it is not installed on the wrong tablet

### Requirement: The app is drawn at 1404×1872 and fitted to each screen

The app SHALL be laid out in a 1404×1872 portrait area on every tablet, and SHALL leave scaling it to the screen to AppLoad. Its proportions SHALL be kept: on a screen of another shape the area is shrunk to fit and centred, and the rest stays empty. Touch SHALL hit what is drawn under the finger at every scale.

#### Scenario: Same shape as the layout

- **WHEN** the app runs on a reMarkable 1, reMarkable 2 or Paper Pure (1404×1872), or a Paper Pro (1620×2160)
- **THEN** the layout fills the whole screen, at scale 1 or about 1.15

#### Scenario: Paper Pro Move

- **WHEN** the app runs on a Paper Pro Move (954×1696)
- **THEN** the whole layout is visible at about 0.68 of its size, the board is 954 px wide, and the band left over stays empty

#### Scenario: A tap after scaling

- **WHEN** the user taps a piece and then its target square on a tablet where the layout is scaled
- **THEN** the move is played as at scale 1, and no neighbouring square is hit instead
