# Spec Delta

## Purpose

Solving Lichess puzzles by touch or on the board. The moves are checked against the puzzle's
solution; no engine is involved.

## ADDED Requirements

### Requirement: A puzzle is fetched on request and validated

`Puzzles` and `Next puzzle` SHALL send `GET /api/puzzle/next?difficulty=normal` with the token. The puzzle SHALL be
used only if its FEN is a legal position, its solution has 1 to 60 moves, every solution move is
legal in turn from the FEN, the rating is 0–4000 and the id matches `[A-Za-z0-9]{1,12}`. The user plays the side to move in the FEN, and the
local engine SHALL NOT run.

#### Scenario: A puzzle starts

- **WHEN** the fake server answers with the puzzle `ceUYj` (FEN `2k3r1/1b2bp2/ppq1p2p/8/5Q2/1NP2N1P/PP3PP1/3R2K1 b - - 0 1`, solution `c6f3 f4f3 b7f3`, rating 1544)
- **THEN** the board shows that position with Black at the bottom, the status is `Find the best move for Black.`,
  the info line is `Puzzle rating 1544`, the themes are not shown, and the engine process does not exist

#### Scenario: The fetch fails

- **WHEN** the request cannot connect, times out or answers `500`
- **THEN** the status is `Could not get a puzzle. Check the connection.` and the previous puzzle, if any, stays on the board

#### Scenario: An unusable puzzle

- **WHEN** the solution's second move is illegal, or the FEN is not a position
- **THEN** the status is `Lichess sent a puzzle the app cannot use. Try another.` and nothing is played

#### Scenario: Not signed in, token revoked, rate limited

- **WHEN** the request answers `401` or `429`
- **THEN** the status is `Your Lichess sign-in is no longer valid.` with `Sign in again`, or `Lichess asked the app to wait. Trying again in about 1 min.`

### Requirement: Moves are checked against the solution and the replies are played

The user's move number *i* SHALL be correct if it equals solution move 2*i* as a chess move (so `e1g1` and `e1h1` are the same
castle) or if it checkmates. After a correct move that is not the last, the opponent's reply
(solution move 2*i*+1) SHALL be played at once. After the last correct move the status SHALL be `Solved!`.
A wrong move SHALL be taken back and the status SHALL be `Not the solution. Try again.`

#### Scenario: Solving by touch

- **WHEN** the user plays `c6f3`
- **THEN** the status is `Correct. Keep going.`, the reply `f4f3` is on the board, and the user plays `b7f3` to see `Solved!`

#### Scenario: A wrong move

- **WHEN** the user plays a legal move that is not `c6f3` and does not mate
- **THEN** the board shows the starting position again, the status is `Not the solution. Try again.`, and `Try again` and `Next puzzle` are shown

#### Scenario: Another mating move

- **WHEN** the user plays a move other than the solution's that gives checkmate
- **THEN** the status is `Solved!`

#### Scenario: Castling in the solution

- **WHEN** the solution has `e1g1` and the user castles
- **THEN** the move is correct

#### Scenario: A wrong move on the board

- **WHEN** the board is connected and the user makes a wrong puzzle move on it
- **THEN** the puzzle position is the one before that move, the board is a mismatch, no further move is read from the board, the status is `Not the solution. Move the pieces back to match, then try again.`, a move made on the screen is still accepted, and tapping `Try again` restarts the puzzle

#### Scenario: A puzzle seen recently

- **WHEN** `GET /api/puzzle/next` returns an id that is among the last 50 shown
- **THEN** the app asks once more, at most twice per tap, and uses the second answer

#### Scenario: Try again and next

- **WHEN** the user taps `Try again`, or `Next puzzle`
- **THEN** the same puzzle restarts from its FEN, or a new request is sent

#### Scenario: The app closes mid-puzzle

- **WHEN** the app is closed during a puzzle and started again
- **THEN** the offline game screen is shown, no puzzle state was saved, and the engine may run

### Requirement: Puzzles hold nothing that can be lost

`Back` (command `puzzleBack`) SHALL leave a puzzle at any time and lead to the Lichess menu. Nothing SHALL be reported to Lichess.

#### Scenario: Leaving

- **WHEN** the user taps `Back` mid-puzzle
- **THEN** the Lichess menu is shown, the offline game is unchanged and no request was sent
