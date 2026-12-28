# Spec Delta

## Purpose

The touch interface on the 1404×1872 e-ink screen: the layout, the touch targets, which areas
refresh after a change, and the exact texts of the empty, waiting and error states — so the
game works fully by touch and stays calm and readable on e-ink.

## ADDED Requirements

### Requirement: The game is playable fully by touch

Every action — moving a piece, promotion choice, new game with colour and strength, take back,
resign, flip, connect or disconnect the board — SHALL be reachable by touch alone, with touch
targets of at least 100 px in both directions for buttons and about 175 px for board squares.

#### Scenario: A move by touch

- **WHEN** the user taps a piece and then an empty or capturable square it can legally move to
- **THEN** the piece moves there, and only the changed squares, the move list and the status
  line refresh

#### Scenario: Buttons are large enough

- **WHEN** the layout is inspected
- **THEN** every button is at least 120 px wide and 100 px tall, and board squares are about
  175 px

### Requirement: The layout fits 1404×1872 portrait

The screen SHALL show, top to bottom: a one-line status area, the 1404×1404 board, a row of
buttons, and the scrollable move list, all within 1404×1872 without overlap.

#### Scenario: Full layout on the tablet resolution

- **WHEN** the frontend is rendered at 1404×1872
- **THEN** status, board, buttons and move list are all visible without scrolling the page,
  and the move list scrolls inside its own area

### Requirement: Only changed areas refresh

After a move or any other change, the app SHALL redraw only the areas that changed — the
affected board squares, the move list and the status line — and SHALL NOT redraw the whole
screen for a single move.

#### Scenario: Refresh after a quiet move

- **WHEN** the user plays a simple move with no capture
- **THEN** exactly the two squares of the move, the move list and the status line are marked
  for redraw, and no other square is

#### Scenario: Refresh after castling

- **WHEN** the user castles
- **THEN** the four affected squares are redrawn and no other square is

### Requirement: The status line shows the waiting state

While the engine is computing, the status line SHALL read `Stockfish is thinking…`.

#### Scenario: Waiting for the engine

- **WHEN** the engine has been asked for its move and has not returned
- **THEN** the status line reads `Stockfish is thinking…`

### Requirement: The status line shows error and end states with exact texts

The app SHALL report every error and end state on the status line, with the exact texts
fixed in the scenarios below, and SHALL NOT use any other wording for them.

#### Scenario: Engine crashed

- **WHEN** the engine process dies
- **THEN** the status line reads `Stockfish stopped. Tap to restart it.`

#### Scenario: Board disconnected

- **WHEN** the board disconnects or was never connected
- **THEN** the status line reads `Board is not connected. Touch play works.`

#### Scenario: Board differs

- **WHEN** the connected board's position cannot be explained as the next legal move
- **THEN** the status line lists the squares that differ and tells the user to match them or
  play on the screen, for example
  `Board and game do not match: e4, d5. Move the pieces to match, or play on the screen.`

#### Scenario: Game over texts

- **WHEN** a game ends
- **THEN** the status line reads exactly one of `Checkmate — you win.`,
  `Checkmate — Stockfish wins.`, `Stalemate — draw.`, `Draw — threefold repetition.`,
  `Draw — 50-move rule.`, `Draw — insufficient material.`, `You resigned — Stockfish wins.`

#### Scenario: Damaged save texts

- **WHEN** a damaged save file is handled at start
- **THEN** the status line reads `The saved game could not be read. Started the previous
  save.` or `The saved game could not be read. Started a new game.`, matching whether a
  previous save was restored

### Requirement: Promotion is chosen on screen

When a pawn reaches the last rank by touch, the app SHALL show four choices — queen, rook,
bishop, knight — as touch targets, and SHALL NOT play the move before the choice is made.

#### Scenario: Promoting by touch

- **WHEN** the user moves a pawn to the last rank
- **THEN** four piece choices appear, and tapping one plays the move with that piece

#### Scenario: Cancelling promotion

- **WHEN** the promotion choices are open and the user taps outside them
- **THEN** the move is not played and the pawn stays on its original square

### Requirement: The empty and fresh states are explicit

Before the first move the app SHALL show the starting position with an empty move list, and
starting a new game SHALL ask for colour and strength with the labels `Play as White`,
`Play as Black` and the five strength names.

#### Scenario: New game choices

- **WHEN** the user taps `New game`
- **THEN** the choices `Play as White`, `Play as Black`, `Gentle`, `Easy`, `Normal`, `Strong`
  and `Max` are shown as touch targets, and nothing changes until one of each is chosen