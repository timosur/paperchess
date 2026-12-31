# local-puzzles Specification

## Purpose

Chess puzzles that work fully offline: a bundled set from the Lichess puzzle database and puzzles made from the user's own mistakes found by the analysis. Moves are checked against a stored solution; no engine runs while a puzzle is solved.

## Requirements

### Requirement: A set of puzzles ships in the package and is valid

The package SHALL contain `puzzles/bundled.tsv` with 2,500 to 3,500 puzzles from the Lichess puzzle database (CC0), at most 600 KB, in ten rating buckets of 200 points from 600 to 2599 with at least 100 puzzles each. Every puzzle SHALL be valid: a legal FEN, legal solution moves in turn, an even number of moves, a rating of 0–4000, a safe id and only the listed themes; no FEN occurs twice.

#### Scenario: Every committed puzzle is valid

- **WHEN** the test reads `puzzles/bundled.tsv` and validates each puzzle with the app's own code
- **THEN** every puzzle passes, the ids and the FENs are unique, the buckets have at least 100 puzzles each, and the file is at most 600 KB

#### Scenario: The package holds the file

- **WHEN** `make package` has run
- **THEN** `dist/armv7/paperchess/puzzles/bundled.tsv` and `dist/aarch64/paperchess/puzzles/bundled.tsv` exist and are identical

#### Scenario: A puzzle that cannot be built

- **WHEN** the build tool reads a row whose second solution move is illegal
- **THEN** the row is dropped, counted in the tool's report, and not written

### Requirement: The puzzle file is read strictly

The app SHALL read the bundled file lazily at the first need, accept at most 2 MiB, 512 bytes per line and 20,000 lines, only ASCII, and a first line `#paperchess-puzzles 1 <count> <date>`. A line that does not parse SHALL be skipped. More than one line in twenty bad, a bad first line or an unreadable file SHALL make the source unavailable with `The puzzle file could not be read.` A puzzle that fails full validation when it is chosen SHALL be skipped and another chosen. Nothing SHALL panic.

#### Scenario: A damaged line

- **WHEN** one line of the file has four fields instead of five, a rating of `99999` or a move `e2e9`
- **THEN** that puzzle is never offered, the others work, and no message is shown

#### Scenario: A hostile file

- **WHEN** the file is 10 MB, or has a line of 1 MB, a byte above 127, or no header
- **THEN** the source is unavailable, `The puzzle file could not be read.` is shown on the `Puzzles` screen, `Start` is inactive for it, and the app keeps working

#### Scenario: The file is missing

- **WHEN** `puzzles/bundled.tsv` does not exist
- **THEN** the same message is shown, and `My mistakes` and the offline game are unaffected

#### Scenario: A puzzle that fails when chosen

- **WHEN** the chosen puzzle's first solution move is not legal in its position
- **THEN** it is not shown, another matching puzzle is shown, and no message is shown

### Requirement: A bundled puzzle starts after the opponent's first move

A bundled puzzle SHALL be shown in the position after the opponent's first move, with the user's side at the bottom, and the status SHALL name that move and the side to find the move for. The user SHALL play the side to move. The themes SHALL NOT be shown before the puzzle ends.

#### Scenario: A puzzle starts

- **WHEN** a fixture puzzle with FEN `rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2`, moves `g1f3 b8c6 f1b5 a7a6` and rating 600 is chosen
- **THEN** the board shows the position after `g1f3` with Black at the bottom, the status is `White played Nf3. Find the best move for Black.`, the info line is `Puzzle rating 600`, and no theme is shown

#### Scenario: White to find the move

- **WHEN** the opponent's first move was made by Black
- **THEN** White is at the bottom and the status ends `Find the best move for White.`

#### Scenario: The app closes mid-puzzle

- **WHEN** the app is closed during a puzzle and started again
- **THEN** the start menu is shown, no puzzle state was kept, and the result already recorded (below) is kept

### Requirement: Moves are checked against the solution and the replies are played

The user's move number *i* SHALL be correct if it equals solution move 2*i* as a chess move (so `e1g1` and `e1h1` are one castle) or if it checkmates. After a correct move that is not the last, the opponent's reply (solution move 2*i*+1) SHALL be played at once. After the last correct move the status SHALL be `Solved!`. A wrong move SHALL be taken back and the status SHALL be `Not the solution. Try again.` No engine SHALL be used.

#### Scenario: Solving by touch

- **WHEN** the solution is `c6f3 f4f3 b7f3` and the user plays `c6f3`
- **THEN** the status is `Correct. Keep going.`, the reply `f4f3` is on the board, and after `b7f3` the status is `Solved!`

#### Scenario: A wrong move

- **WHEN** the user plays a legal move that is not the solution and does not mate
- **THEN** the board shows the position before it again, the status is `Not the solution. Try again.`, and the puzzle can go on without limit

#### Scenario: Another mating move

- **WHEN** the user plays a move other than the solution's that gives checkmate
- **THEN** the status is `Solved!`

#### Scenario: Castling and promotion

- **WHEN** the solution has `e1g1` and the user castles, or has `e7e8q` and the user promotes to a queen
- **THEN** the move is correct; promoting to another piece is not

#### Scenario: Try again and next

- **WHEN** the user taps `Try again`, or `Next puzzle`
- **THEN** the same puzzle restarts from its start position (no new attempt is counted), or another puzzle is chosen

### Requirement: A hint shows the move in two steps

`Hint` SHALL mark, on the first tap, the square of the piece to move for the user's next move and say `Hint: move the piece on e2.`, and on the second tap SHALL show the move and say `Hint: e2 to e4.` The hint SHALL apply to the next move only and be reset after the user plays. `Hint` SHALL be inactive when the puzzle is solved.

#### Scenario: First and second step

- **WHEN** the next solution move is `e2e4` and the user taps `Hint` twice
- **THEN** after the first tap `e2` is marked and the status is `Hint: move the piece on e2.`, and after the second the status is `Hint: e2 to e4.`

#### Scenario: The hint resets

- **WHEN** the user has used a hint and plays the correct move, and a reply follows
- **THEN** no square is marked, and the next `Hint` starts at the first step for the next move

#### Scenario: Hints on the board

- **WHEN** a board is connected and the user taps `Hint`
- **THEN** the screen shows the hint and the board's lights are not used for it

### Requirement: The first attempt is recorded

The first attempt at a puzzle SHALL set its mark: solved (`s`) when it is completed with no wrong move and no second hint step, failed (`f`) at once on the first wrong move or the second hint step. `Try again`, leaving or closing SHALL change nothing. Each change SHALL be written atomically to `puzzles/progress.json`, and the counts SHALL come from the marks.

#### Scenario: Solved first time

- **WHEN** the user solves a puzzle with no wrong move and at most the first hint step
- **THEN** its mark is `s` and the count of solved puzzles rises by one

#### Scenario: A wrong move fails at once

- **WHEN** the user makes a wrong move and the app is closed at once
- **THEN** after the next start the puzzle's mark is `f`

#### Scenario: Retry does not repair the mark

- **WHEN** the user fails a puzzle, taps `Try again` and solves it
- **THEN** the mark stays `f`, and the status is `Solved!`

#### Scenario: Shown again later

- **WHEN** a failed puzzle is shown again by `Next puzzle` and solved with no wrong move
- **THEN** its mark becomes `s` and the failed count falls by one

#### Scenario: Left without trying

- **WHEN** the user taps `Back` before any move
- **THEN** the puzzle's mark is unchanged

#### Scenario: Progress cannot be written

- **WHEN** the progress file cannot be written
- **THEN** the status line shows `Your progress could not be saved.` and the puzzle goes on

#### Scenario: A damaged progress file

- **WHEN** `progress.json` is not valid, too large, has version 2, or an unknown field
- **THEN** it is renamed `progress.json.damaged` once, the counts start at zero, the notice is `Your puzzle progress could not be read. Started again.`, and nothing panics

### Requirement: The user chooses source, difficulty and theme

The `Puzzles` screen SHALL offer the sources `Puzzles` and `My mistakes`, the difficulties `Easy` (under 1000), `Medium` (1000–1599), `Hard` (1600–1999) and `Expert` (2000 and up), and the themes `Any`, `Mate in 1`, `Mate in 2`, `Fork`, `Pin`, `Back rank`, `Discovered attack`, `Endgame` and `Hanging piece`. One of each is always chosen (first visit: `Puzzles`, `Easy`, `Any`) and kept until the app closes. The count line SHALL read `312 puzzles · 41 solved · 7 failed`.

#### Scenario: Order of choice

- **WHEN** a puzzle is chosen
- **THEN** never tried ones come first, then failed, then solved; inside a class at random

#### Scenario: Choosing a band and theme

- **WHEN** the user chooses `Hard` and `Fork` and taps `Start`
- **THEN** the puzzle shown has a rating from 1600 to 1999 and the theme `Fork`

#### Scenario: Untried before tried

- **WHEN** a band has 3 puzzles of which 2 are marked and the user taps `Start`
- **THEN** the unmarked one is shown, and after it a failed one before the solved one

#### Scenario: Not the same puzzle twice in a row

- **WHEN** the user taps `Next puzzle` repeatedly in a band with 40 matching puzzles
- **THEN** no puzzle shown is among the 20 shown before it

#### Scenario: My mistakes ignores difficulty and theme

- **WHEN** the user chooses `My mistakes`
- **THEN** the difficulty and theme rows are grey with `Not used for My mistakes`, and puzzles come not-tried first (newest first), then failed, then solved

#### Scenario: Nothing matches

- **WHEN** no puzzle matches the choice
- **THEN** the count line reads `0 puzzles`, the notice is `No puzzles match. Choose another difficulty or theme.`, and `Start` is inactive

#### Scenario: Choices change only what they should

- **WHEN** the user taps another difficulty
- **THEN** only the difficulty buttons and the count line are redrawn, and the notice and `Start` keep their place

### Requirement: Mistakes from analysed games become puzzles

When an analysis is complete the app SHALL search the user's `Mistake` and `Blunder` positions again with two lines (`MultiPV 2`, depth 12, 2 s, full strength), at most 12 per game, largest drops first. A position becomes a puzzle only if the user's win percentage before the move was at least 35, it has two or more legal moves, the best move is not the one played, and the best line beats the second by at least 15 points. The solution is the best move alone.

#### Scenario: An only move becomes a puzzle

- **WHEN** a blunder at ply 6 has before = 62 %, the best move `h5f7` at 95 %, the second line at 58 %, and the user played `b1c3`
- **THEN** a puzzle with the FEN before ply 6 and solution `h5f7` is stored, and the notice reads `1 puzzle from this game.`

#### Scenario: Two good moves

- **WHEN** the best move is at 80 % and the second line at 74 %
- **THEN** no puzzle is made from that position

#### Scenario: The second line walks into a mate

- **WHEN** the second line loses to a forced mate and the best line does not
- **THEN** a puzzle is made even if the percentage gap is smaller than 15

#### Scenario: Already lost

- **WHEN** the win percentage before the mistake is 20 %
- **THEN** no puzzle is made

#### Scenario: The same position twice

- **WHEN** a second game reaches the same position with the same best move
- **THEN** no second puzzle is stored

#### Scenario: Stop

- **WHEN** the user taps `Stop` after 3 of 7 positions
- **THEN** the puzzles made so far are kept, the game is not recorded as processed, and `Analyse` on the complete result continues with the puzzle step

#### Scenario: Processed once

- **WHEN** a game that was processed is analysed again with an unchanged result, or the app restarts
- **THEN** no search is made and no puzzle is added

#### Scenario: Engine crash or hang while making puzzles

- **WHEN** the engine crashes or does not answer in 20 seconds during the second search
- **THEN** the status is `Stockfish stopped. Tap Analyse to try again.`, the puzzles already made are kept, and no position is lost

#### Scenario: Not while a Lichess game is open

- **WHEN** a Lichess game, seek or puzzle is open, or the Lichess lock marker exists
- **THEN** no engine process starts for puzzle making and no puzzle is made

### Requirement: Puzzles from mistakes are kept apart from games and analyses

Puzzles from mistakes SHALL be stored in `puzzles/mine.json` with the FEN before the mistake, the best and the played move, the previous move in SAN when known, the best line (at most 8 moves), the game id and the ply, and SHALL stay when the game or its analysis is removed. At most 200 SHALL be kept, written atomically, loaded strictly, a bad file renamed `mine.json.damaged`.

#### Scenario: The game leaves the archive

- **WHEN** a game with two puzzles drops out of the 50 newest games
- **THEN** the two puzzles are still offered under `My mistakes`

#### Scenario: Full

- **WHEN** 200 puzzles exist and a new one is made, and the oldest solved one is the 37th
- **THEN** the 37th is removed and the new one is stored

#### Scenario: A hostile file

- **WHEN** `mine.json` has a move that is illegal in its FEN, a FEN that is not a position, a `lastSan` of 100 characters, an unknown field or a size of 10 MB
- **THEN** the bad entry or file is skipped as above, nothing panics, and the offline game is unaffected

#### Scenario: Written atomically

- **WHEN** the app is killed in the middle of a write
- **THEN** the file is the old one or the new one, never half of each

### Requirement: A puzzle from a mistake starts before the mistake

A puzzle from a mistake SHALL be shown in the position before the user's mistake with the user's side at the bottom; the status SHALL be `Find the best move for White.` or, when the previous move is known, `Black played d5. Find the best move for White.` Only the stored best move, or any checkmate, SHALL be correct. After `Solved!` the info line SHALL show `From your game` and the stored line as `Line: Qxf7+ Kd8 Qf8#`.

#### Scenario: The best move

- **WHEN** the user plays the stored best move
- **THEN** the status is `Solved!` and the line is shown

#### Scenario: The move the user played in the game

- **WHEN** the user plays the move that was the mistake
- **THEN** the status is `Not the solution. Try again.`

#### Scenario: A good but different move

- **WHEN** the user plays a legal move that is neither the stored best move nor a checkmate
- **THEN** the status is `Not the solution. Try again.`, and the engine is not asked

### Requirement: Puzzles work on the screen and on the Chessnut Air

Puzzles SHALL work fully by touch and on a connected Chessnut Air: the board is compared with the puzzle's position, a board move is judged after 5 stable reports and 700 ms, and the opponent's reply is lit. A board that is missing, unplugged or shows another position SHALL change neither the puzzle nor the saved game.

#### Scenario: A move on the board

- **WHEN** the board is connected and the user plays the correct move and holds it for 0.7 s
- **THEN** the status is `Correct. Keep going.` and the reply is lit on the board

#### Scenario: A wrong move on the board

- **WHEN** the user makes a wrong puzzle move on the board
- **THEN** the puzzle is back at the position before it, the board shows a mismatch with the text above, a move made on the screen is still accepted, and the mark is `f`

#### Scenario: The board is unplugged

- **WHEN** the board is unplugged during a puzzle
- **THEN** the puzzle goes on by touch and nothing in the saved game changes

#### Scenario: Back from a puzzle

- **WHEN** the user taps `Back` and the board shows the puzzle's last position
- **THEN** the board is compared with the saved game, not the puzzle, and the saved game is not changed

### Requirement: A puzzle never touches the saved game or the USB port

Opening, solving or leaving a puzzle SHALL NOT read, write or change the saved game or the archive. A reply of Stockfish that is pending in the saved game SHALL still be played and saved while a puzzle is open. The USB port SHALL not be changed by a puzzle. `Back` SHALL leave a puzzle at any time and lead to `Puzzles`; `Back` there leads to the start menu.

#### Scenario: A game in progress

- **WHEN** a game with 26 half-moves is saved, and the user solves three puzzles and returns to the menu
- **THEN** `Continue` still names 26 half-moves and the saved game file is byte-identical

#### Scenario: Stockfish replies during a puzzle

- **WHEN** the user opens a puzzle while Stockfish is thinking
- **THEN** the reply is played and saved, the puzzle is unaffected, and `Continue` shows the game with the reply

#### Scenario: Leaving

- **WHEN** the user taps `Back` mid-puzzle, then `Back` on `Puzzles`
- **THEN** the start menu is shown, and the saved game is unchanged

### Requirement: Puzzles are not available during a Lichess game

While a Lichess seek, game or puzzle is open, or the Lichess lock marker exists, `Puzzles` on the start menu SHALL be inactive and say `Puzzles are not available while a Lichess game is open.`

#### Scenario: Lichess game open

- **WHEN** a Lichess game is open
- **THEN** `Puzzles` is inactive with that text, and no puzzle file is read and no engine is started for a puzzle

### Requirement: The screens fit the tablet and the finger

The `Puzzles` screen and the puzzle screen SHALL fit 1404×1872 without scrolling or overlap, every button SHALL be at least 120 px wide and 100 px tall, the chosen option of each group SHALL be white on black, and a tap SHALL redraw only what changes. The puzzle screen SHALL have the board at 1404 px, and `Hint`, `Try again`, `Next puzzle` and `Flip board` in one row.

#### Scenario: Layout of `Puzzles`

- **WHEN** `Puzzles` is rendered at 1404×1872 with a match, with none, and with the bundled file unavailable
- **THEN** all parts are visible, nothing overlaps, no text is cut off, and nothing moves between the three

#### Scenario: Layout of a puzzle

- **WHEN** a puzzle is rendered with a long status text and the longest theme line
- **THEN** the board, the button row, the info line and `Back` are visible, nothing overlaps and no text is cut off

#### Scenario: A hint redraws little

- **WHEN** the user taps `Hint`
- **THEN** only the marked squares and the status line are redrawn, not the whole board

### Requirement: Puzzles work offline and send nothing

The app SHALL need no network for any puzzle, SHALL make no network request for it, and SHALL report nothing to Lichess or anywhere else.

#### Scenario: No Wi-Fi

- **WHEN** the tablet has no Wi-Fi and the user solves a bundled puzzle and one from a mistake
- **THEN** both work and no connection is attempted
