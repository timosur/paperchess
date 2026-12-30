# chess-game Specification

## Purpose

The chess game itself: correct standard rules for every position and move, and the game
operations around it — new game with colour and strength, take back, resign, flip the board
and the move list.

## Requirements

### Requirement: Legal moves follow the standard rules

The game SHALL accept exactly the legal moves of standard chess, including castling (with its
preconditions: king and rook unmoved, no squares attacked, not in check), en passant, and
promotion with a choice of queen, rook, bishop or knight. Illegal moves SHALL be rejected
without changing the game.

#### Scenario: Castling is legal when allowed and illegal when not

- **WHEN** the king and rook have not moved, the squares between them are empty and the king
  is not in, does not pass through, and does not land on an attacked square, the player
  castles
- **THEN** the move is played, moving the king two squares and the rook to the other side
- **WHEN** any precondition fails and the player tries the same castling move
- **THEN** the move is rejected and the position is unchanged

#### Scenario: En passant capture

- **WHEN** an enemy pawn has just moved two squares and lands beside one of the player's pawns,
  and the player captures en passant
- **THEN** the move is played and the passed pawn is removed from the board

#### Scenario: Promotion choice

- **WHEN** the player moves a pawn to the last rank and chooses a promotion piece
- **THEN** the pawn is replaced by the chosen piece of queen, rook, bishop or knight
- **WHEN** the player has not chosen a promotion piece yet
- **THEN** the move is not played and no other piece may be substituted silently

#### Scenario: Illegal move rejected

- **WHEN** the player tries to move a piece in a way the rules forbid (for example into check
  or off its movement pattern)
- **THEN** the move is rejected, the position is unchanged, and the status line stays as it was

### Requirement: Game end conditions are detected

The game SHALL end and be reported when checkmate, stalemate, threefold repetition (the same
position with the same side to move and the same possible moves occurring three times), the
50-move rule (100 half-moves without capture or pawn move), insufficient material, or the
move limit of 1,000 plies (so that every game can be saved and restored) occurs.

#### Scenario: Checkmate

- **WHEN** the side to move is in check and has no legal move
- **THEN** the game ends and the status line reads `Checkmate — you win.` or
  `Checkmate — Stockfish wins.` depending on who was mated

#### Scenario: Stalemate

- **WHEN** the side to move has no legal move and is not in check
- **THEN** the game ends and the status line reads `Stalemate — draw.`

#### Scenario: Threefold repetition

- **WHEN** the same position occurs for the third time with the same side to move and the same
  possible moves
- **THEN** the game ends and the status line reads `Draw — threefold repetition.`

#### Scenario: 50-move rule

- **WHEN** 100 half-moves pass without a capture or a pawn move and no other end condition
  holds
- **THEN** the game ends and the status line reads `Draw — 50-move rule.`

#### Scenario: Insufficient material

- **WHEN** neither side has any possible sequence of legal moves to win (for example king
  against king, or king and bishop against king)
- **THEN** the game ends and the status line reads `Draw — insufficient material.`

#### Scenario: Move limit reached

- **WHEN** the game reaches 1,000 plies without another end condition
- **THEN** the game ends, the status line reads `Draw — move limit.`, no move is accepted and
  the engine is not asked for one; take back makes the game playable again

### Requirement: New game with colour and strength

Starting a new game SHALL ask for the player's colour (white or black) and the engine strength,
and SHALL reset the board, the move list and the saved game.

#### Scenario: New game as Black

- **WHEN** the user starts a new game, chooses `Play as Black` and a strength, and confirms
- **THEN** the board shows Black at the bottom, the move list is empty, and Stockfish plays the
  first move

#### Scenario: New game as White

- **WHEN** the user starts a new game, chooses `Play as White` and a strength, and confirms
- **THEN** the board shows White at the bottom, the move list is empty, and the user moves first

### Requirement: Take back undoes one full move

Take back SHALL undo the player's last move and Stockfish's reply to it, restoring the position
to before the player's move. It SHALL also work after the game ended on the user's move, while
the engine is thinking (the pending reply is then discarded), when only the engine's first move
exists (the user plays Black), and after an engine crash. It SHALL be refused after a resignation.

#### Scenario: Take back after the engine replied

- **WHEN** the user taps `Take back` after having moved and Stockfish having replied
- **THEN** the position is the one before the user's last move, the move list loses the two
  plies, and the saved game reflects the restored position

#### Scenario: Take back is refused when there is nothing to take back

- **WHEN** the user taps `Take back` before any move has been played
- **THEN** nothing changes and the status line stays as it was

#### Scenario: Take back after the game ended on the user's move

- **WHEN** the user's last move ended the game (checkmate or a draw the user delivered) and the
  user taps `Take back`
- **THEN** the position before the user's move is restored, the game is playable again, and the
  status line no longer shows the end text

#### Scenario: Take back while the engine is thinking

- **WHEN** the user taps `Take back` while Stockfish is computing its reply
- **THEN** the pending reply is discarded, the position is the one before the user's last move,
  and no engine move is played afterwards

#### Scenario: Take back as Black with only the engine's first move

- **WHEN** the user plays Black, Stockfish has played the first move, and the user taps
  `Take back`
- **THEN** Stockfish's first move is undone, the position is the start position, and Stockfish
  plays again

#### Scenario: Take back after an engine crash

- **WHEN** the engine crashed and the user taps `Take back` instead of restarting it
- **THEN** the position is restored to before the user's last move and the engine stays stopped
  with the `Restart engine` button available

#### Scenario: Take back after resigning is refused

- **WHEN** the user resigned and taps `Take back`
- **THEN** nothing changes: the resignation stands, the status line still reads
  `You resigned — Stockfish wins.`, and no move is removed

### Requirement: Resign ends the game

Resigning SHALL end the game immediately as a loss for the player, after a confirmation dialog
with the labels fixed in the `game-screen` spec.

#### Scenario: Resign during a game

- **WHEN** the user taps `Resign` and confirms
- **THEN** the game ends, the status line reads `You resigned — Stockfish wins.`, and no
  further moves are accepted

### Requirement: The board can be flipped

Flipping SHALL swap the board orientation (and the side at the bottom) without changing the
game.

#### Scenario: Flip during a game

- **WHEN** the user taps `Flip board` mid-game
- **THEN** the board is shown from the other side, the move list is unchanged, and the next
  move is played normally

### Requirement: The move list shows the game so far

The move list SHALL show every move played in the game in standard algebraic notation,
numbered, and SHALL stay readable after take back, flip and restore from a saved game.

#### Scenario: Moves accumulate

- **WHEN** White plays e4 and Stockfish replies e5
- **THEN** the move list shows `1. e4 e5`

#### Scenario: Move list after restore

- **WHEN** a saved game is restored
- **THEN** the move list shows exactly the moves of that game

### Requirement: Earlier positions of the running game can be looked at without changing it

The app SHALL let the user look at the position after any earlier move of the running game, and the start position, without changing the game: no move is played, taken back or undone, the turn, the clocks of a Lichess game, the pending engine reply and the saved game stay as they are, and nothing about looking is saved. The position shown SHALL be worked out from the game's moves by the backend. A request for a position outside the game SHALL be ignored.

#### Scenario: The game is unchanged by looking

- **WHEN** the user steps back five moves and returns
- **THEN** the move list, the position, the turn and the save file are exactly what they were

#### Scenario: Looking at the start position

- **WHEN** the user looks at move 0
- **THEN** the standard starting position is shown with no last-move mark

#### Scenario: A position outside the game

- **WHEN** a command asks for move 99 in a game of 31 plies, or a negative number, or a text
- **THEN** nothing changes and the app does not panic

#### Scenario: A reply arrives while looking

- **WHEN** the engine's move is played while the user looks at move 12
- **THEN** the game contains the move, it is saved, and the position shown is still that of move 12

#### Scenario: A Lichess game

- **WHEN** a Lichess game is open and the user looks at an earlier move
- **THEN** the position of that move is shown, the game and its clocks go on, and no local engine runs
