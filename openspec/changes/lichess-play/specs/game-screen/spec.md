# Spec Delta

## Purpose

The Lichess screens on the 1404×1872 e-ink screen: menu, sign-in, seek, game and puzzle, with their layout, touch targets, refresh areas and texts. The layout and the exact texts are in `design.md`, decision 14.

## ADDED Requirements

### Requirement: The offline screen reaches Lichess with one button

The offline button row SHALL get a `Lichess` button (at least 120×100 px) that opens the Lichess menu. The menu SHALL show `Back to offline game` unless a seek, a game or a puzzle is open. The frontend SHALL show the screen named by the backend's `screen` field and nothing else decides it.

#### Scenario: The button row

- **WHEN** the offline screen is rendered at 1404×1872 with and without `Restart engine`
- **THEN** every button, `Lichess` included, is at least 120 px wide and 100 px tall and nothing overlaps

#### Scenario: A screen is chosen by the backend

- **WHEN** a state with `screen` `game` arrives, then one with `screen` `offline`
- **THEN** the game screen and then the offline screen are shown, and an unknown `screen` value shows the offline screen

### Requirement: The Lichess game screen fits two clocks

The game screen SHALL show, top to bottom at 1404×1872: the status area (130 px), the opponent bar (96 px) with name, rating and a 360×96 clock box, the board at 1296×1296 with 162 px squares, the own bar (96 px), the info strip (104 px) and the button row (150 px, four buttons of 330 px with 12 px gaps and 24 px margins), without overlap and without a move list.

#### Scenario: Layout

- **WHEN** the game screen is rendered at 1404×1872 with a state of a running game
- **THEN** the regions have the heights above, the board squares are 162 px, and every button is at least 120×100 px

#### Scenario: Only changed areas refresh

- **WHEN** only the running side's clock text changes between two states
- **THEN** the dirty set holds that clock box and nothing else; when a move arrives it holds the changed squares, the status line, the info strip and the clock boxes whose text changed

#### Scenario: The running clock is inverted

- **WHEN** it is Black's move
- **THEN** Black's clock box is drawn white on black and the other plain

### Requirement: Resign and abort confirm in place

In a Lichess game `Resign` and `Abort` SHALL replace the button row by `Yes, resign` / `Yes, abort` and `No` (672×150 px each) and show the question `Resign this game?` / `Abort this game?` in the info strip, without covering the board or the clocks.

#### Scenario: Resign confirm view

- **WHEN** the user taps `Resign`
- **THEN** the info strip shows `Resign this game?`, the row shows `Yes, resign` and `No`, the clocks keep running, and the dirty set holds only the info strip and the button row

#### Scenario: The game ends while asking

- **WHEN** the opponent resigns while the confirm view is open
- **THEN** the confirm view closes and the result is shown with `Done`

### Requirement: Sign-in, seek, menu and puzzle screens

The sign-in screen SHALL show the QR code (574×574 px with its quiet zone), both addresses, the steps, the hint and `Cancel`. The seek screen SHALL show five choice buttons of 1356×150 px. The puzzle screen SHALL show the board at 1404 px, the buttons `Next puzzle`, `Try again`, `Flip board`, `Connect board`, and `Back`. Every text SHALL be the one in the Lichess specs.

#### Scenario: The QR code

- **WHEN** the sign-in state carries a 33×33 matrix
- **THEN** the screen draws dark modules only as rectangles, 14 px per module, with a 4-module white margin, and the code is drawn once while the status changes

#### Scenario: The seek choices

- **WHEN** the seek screen is rendered
- **THEN** the choice `Casual` / `Rated` (two buttons of 672×120 px, `Casual` chosen), five buttons of 1356×150 px with the labels of `lichess-seek` and a `Back` button are visible, and while waiting only `Cancel seek` is

#### Scenario: Hostile state

- **WHEN** a state has a `lichess` object with wrong types, a 10,000-row QR matrix, a 5,000-character name or unknown phases
- **THEN** `State.js` replaces them with safe defaults and bounds (33 rows of 33 characters at most, 300-character texts) and the screen renders without errors

#### Scenario: Leaving is not offered while a game runs

- **WHEN** the state says a game is open
- **THEN** no `Back to offline game` or `Sign out` button is shown
