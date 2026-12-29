# game-screen Specification

## Purpose

The touch interface on the 1404×1872 e-ink screen: the layout, the touch targets, which areas
refresh after a change, and the exact texts of the empty, waiting and error states — so the
game works fully by touch and stays calm and readable on e-ink.

## Requirements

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

After a move or any other change, the app SHALL mark only the areas that changed for redraw —
the affected board squares, the move list and the status line — and SHALL NOT redraw the whole
screen for a single move.

#### Scenario: Refresh after a quiet move

- **WHEN** the user plays a simple move with no capture
- **THEN** exactly the two squares of the move, the move list and the status line are marked
  for redraw, and no other square is

#### Scenario: Refresh after castling

- **WHEN** the user castles
- **THEN** the four affected squares are marked for redraw and no other square is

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
- **THEN** the status line reads `Stockfish stopped.` and a `Restart engine` button appears

#### Scenario: Board disconnected

- **WHEN** the board disconnects or was never connected
- **THEN** the status line reads `Board is not connected. Touch play works.`

#### Scenario: Board connecting

- **WHEN** the user has asked to connect the board and the board has not answered yet
- **THEN** the status line reads `Connecting to the board…`

#### Scenario: Waiting for the user's board move

- **WHEN** Stockfish's move has been played, the lights are on, and the board still shows the
  old position
- **THEN** the status line reads `Make Stockfish's move on the board`

#### Scenario: Board differs

- **WHEN** the connected board's position cannot be explained as the next legal move and has
  been unexplained for one second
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

### Requirement: Destructive actions ask for confirmation

`Resign` and `New game` while a game is in progress SHALL show a confirmation dialog before
changing anything, with the labels fixed below.

#### Scenario: Resign confirmation

- **WHEN** the user taps `Resign`
- **THEN** a dialog asks `Resign this game?` with buttons `Resign` and `Cancel`, and the game
  changes only on `Resign`

#### Scenario: New game confirmation

- **WHEN** the user taps `New game` while a game is in progress
- **THEN** a dialog asks `Start a new game? The current game will be lost.` with buttons
  `New game` and `Cancel`, and nothing changes on `Cancel`

### Requirement: Pieces are drawn from the app's own pictures

The app SHALL draw every chess piece, on the board and in the promotion choices, from a picture that is part of the app. The look of a piece SHALL NOT depend on the fonts of the tablet or on a network.

#### Scenario: Every piece has its picture

- **WHEN** a position with all twelve kinds of piece is shown
- **THEN** each piece is drawn with its own picture, and no two kinds share one

#### Scenario: Promotion choices use the same pictures

- **WHEN** the promotion choices open for White or for Black
- **THEN** queen, rook, bishop and knight appear in that colour, with the same pictures as on the board

#### Scenario: Nothing to draw

- **WHEN** a square is empty, or the position received is damaged
- **THEN** the squares without a valid piece stay empty and no error mark or placeholder is shown

### Requirement: Pieces are readable in greyscale

White pieces SHALL be filled white with a black outline, and black pieces SHALL be mainly black, on light and dark squares alike. A picture SHALL be shown at its stored size, without scaling, and SHALL leave the border of its square free.

#### Scenario: White and black pieces on both square colours

- **WHEN** any piece stands on a light or a dark square
- **THEN** of the piece itself, without the square around it, at least a third is white if it is White's, and at least 60% is black if it is Black's

#### Scenario: The selected square stays visible

- **WHEN** the user taps a piece that can move
- **THEN** the 10 px selection border is visible on all four sides and the piece does not cover it
