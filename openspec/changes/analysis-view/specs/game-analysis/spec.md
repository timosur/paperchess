## MODIFIED Requirements

### Requirement: The method is fixed and the engine is not weakened

Each position that is not already decided by the rules SHALL be searched once with `go depth 12 movetime 2000`, **two lines** of play, at the engine's full strength. A position with checkmate or stalemate or insufficient material SHALL NOT be searched and SHALL be given its value by the rules. Scores SHALL be kept from the side to move, as the engine sends them; the first line is the position's evaluation and the second line only the variation shown.

#### Scenario: Game ending in checkmate

- **WHEN** a game that ends in checkmate is analysed
- **THEN** the last position is stored as `over` `mate` without a search, and every other position has exactly one search (with two lines)

#### Scenario: Full strength after a weak game

- **WHEN** a game played against `Gentle` is analysed
- **THEN** the analysis engine uses `Skill Level` 20

#### Scenario: The second line does not change the marks

- **WHEN** a position is searched with two lines
- **THEN** its evaluation, best move and marks are worked out from the first line only

### Requirement: Moves are classified by the drop in win probability

The app SHALL compute the win probability of the side that moves before and after each move (`win% = 50 + 50 · (2 / (1 + e^(−0.00368208 · cp)) − 1)`, cp limited to ±1000, mate 100 or 0) and classify a drop of at least 5 points as `Inaccuracy` (`?!`), 10 as `Mistake` (`?`), 15 as `Blunder` (`??`). The engine's best move is never classified. Both sides are classified for the move list; `Mistakes`, puzzles and PDF use the user's moves only.

#### Scenario: Thresholds

- **WHEN** the user's position is equal (0 cp) and the move leads to about −60, −120 or −180 centipawns for the user
- **THEN** the move is an `Inaccuracy`, a `Mistake` or a `Blunder`, in that order, and a loss of 20 centipawns is not marked

#### Scenario: A won position

- **WHEN** the user is at +900 and the move leaves +700
- **THEN** the move is not marked (the drop is below 5 points (3.6))

#### Scenario: Walking into a mate

- **WHEN** the move leaves the user mated in 2 from a position that was equal
- **THEN** the move is a `Blunder`

#### Scenario: The engine's own move

- **WHEN** a move equals the best move of the engine in that position
- **THEN** it is not marked, even if the two scores differ because of search noise

#### Scenario: Black as the user

- **WHEN** the user played Black
- **THEN** the same rules apply with the scores read from Black's side, and the user's list `Mistakes` holds only Black's moves

#### Scenario: The opponent's mistake is shown, not listed

- **WHEN** the opponent's 12th move is a blunder
- **THEN** the move list shows its symbol `??` in bold and the opponent's blunder count is 1, while `Mistakes`, its page count and the puzzles are unchanged

### Requirement: The board shows the played move and the better move

At a marked move the viewer SHALL show the position before it with the played move as a thin dashed dark-grey arrow with a hollow head and the better move as a thick solid black arrow with a filled head, each with a white halo, so they differ without colour. A knight move SHALL be an L, and a legend `Played` / `Better` SHALL show while arrows show. The arrows SHALL vanish when the user steps away and SHALL NOT change the game, archive or engine.

#### Scenario: Arrows

- **WHEN** the user opens a blunder where `Qxf7` was played and `Nc3` was better
- **THEN** the board shows a dashed hollow-headed arrow from the queen's square to `f7` and a solid filled-headed arrow that is an L from `b1` (two squares up to `b3`, then one to `c3`), the legend shows both samples, and the status line reads `12. Qxf7?? — Blunder`

#### Scenario: Distinguishable in black and white

- **WHEN** the two arrows are drawn and the screen is reduced to pure black and white
- **THEN** the played arrow still has gaps in its shaft and an unfilled head, and the better arrow has a continuous shaft, a filled head and a shaft at least 1.5 times as thick

#### Scenario: A knight's L

- **WHEN** the played move is `Ng1–f3`
- **THEN** its arrow runs from `g1` to `g2`'s centre line and turns to end in `f3`, with the head on the last leg (one square long), and the same happens with the board flipped

#### Scenario: A state that lies about the knight

- **WHEN** the frontend receives an arrow with `kind: "knight"` between two squares that are a rook's distance apart, or an unknown `kind` or `style`
- **THEN** it draws a straight arrow (or none for an unknown `style`) and does not fail

#### Scenario: Black at the bottom

- **WHEN** the user played Black and the board is not flipped
- **THEN** the arrows are drawn on the board as it is shown

#### Scenario: Stepping away

- **WHEN** the user taps `Next` at a marked move
- **THEN** the position after the played move is shown without arrows and without the legend, and `Previous` shows the arrows again

### Requirement: The evaluation is shown from the user's side

In Mistakes mode the notice line SHALL read `Better: <move> (<evaluation>). After your move: <evaluation>.` with evaluations written from the user's side whichever colour the user played: `+0.4`, `−5.2`, `Mate in 3`, `Mated in 3`. The evaluation bar and number of the viewer are defined by the requirement on the bar (from White's side).

#### Scenario: Numbers

- **WHEN** the user opens a blunder where `Nc3` was better
- **THEN** the notice reads `Better: Nc3 (+0.4). After your move: −5.2.`

#### Scenario: A mate score

- **WHEN** the better move leads to a forced mate in 3 for the user
- **THEN** the notice shows `Mate in 3`

#### Scenario: Black as the user

- **WHEN** the user played Black and Black is better by 0.4 pawns
- **THEN** the number in the notice reads `+0.4`

#### Scenario: The screen is a 1404×1872 layout

- **WHEN** the viewer is in Mistakes mode
- **THEN** it uses the layout of the requirement "The viewer has its own layout on 1404×1872" (board 960 × 960, bar 36 px wide, buttons at least 264 × 120), and nothing overlaps

### Requirement: A result is used only if it matches

A result SHALL be used only if its version is 1 or 2, its depth, time per position and a digest of the game's start position and moves match. A result that does not match SHALL be ignored and replaced by the next analysis; one that is damaged or too large SHALL be ignored and kept once as `<id>.json.damaged`. Neither SHALL mark any move.

#### Scenario: Stale or other settings

- **WHEN** the result was made with another depth than the app now uses
- **THEN** it marks nothing and `Analyse` starts again from the first position

#### Scenario: Version 3

- **WHEN** the file says version 3
- **THEN** it is ignored without a panic and `Analyse` is offered

#### Scenario: An old file

- **WHEN** a version-1 file written before this change is opened
- **THEN** it is read as before: marks, list evaluations, bar, graph and accuracy show, the variation area is filled in on demand, and the file is not rewritten until a second line is stored

## ADDED Requirements

### Requirement: The viewer has its own layout on 1404×1872

The viewer SHALL lay out, below the 148 px header: the board 960 × 960 at x 60, y 156; the bar 36 × 960 at x 16; at x 1036, 352 wide, the move list (y 156, 660), pager (y 824) and variations (y 932, 184); the number, legend and opening (y 1120); the graph (y 1190, 1372 × 260); two stat rows (y 1458, 1524); button rows at y 1594 (5 × 264 × 120) and y 1720 (152). Nothing SHALL overlap, and no player bars SHALL be drawn. Regions SHALL be redrawn separately.

#### Scenario: The regions

- **WHEN** the viewer shows an analysed game of 40 moves
- **THEN** the board is 960 × 960 at (60, 156), the bar is 36 × 960 at (16, 156), the list 352 × 660 at (1036, 156), the variations 352 × 184 at (1036, 932), the graph 1372 × 260 at (16, 1190), the two button rows at y 1594 and y 1720, nothing overlaps and nothing lies below y 1872

#### Scenario: The longest texts

- **WHEN** the names are 30 characters long, the opening name 60 characters and the list holds `Qxf7??` with `−10.0`
- **THEN** the texts are elided or shrunk, not cut off, and no region grows

#### Scenario: One step redraws little

- **WHEN** the user taps `Next`
- **THEN** only the changed squares and arrows, the bar and its number, the two list rows, the two strips of the graph's marker and the status line are marked for redraw

#### Scenario: No player bars

- **WHEN** the viewer is shown
- **THEN** no player bar, avatar or captured piece is drawn, and the header's status line names both sides and the result

### Requirement: A vertical evaluation bar follows the board

The bar SHALL show the win probability of White of the position on show, white at the bottom when White is at the bottom and reversed when the board is flipped, with its number below it: `+0.4`, `−1.2`, clamped to `+10.0` and `−10.0`, and `#3` / `#−3` for a forced mate for White / Black. A mate SHALL fill the bar; a drawn game over position SHALL show the middle and `0.0`; a checkmate SHALL show a full bar and `1–0` or `0–1`. A position with no evaluation SHALL show an empty bar and `–`.

#### Scenario: White is better

- **WHEN** the position is +2.0 for White and White is at the bottom
- **THEN** the white part is about 68 % of the bar's height from the bottom and the number reads `+2.0`

#### Scenario: The board is flipped

- **WHEN** the user taps `Flip board`
- **THEN** the white part is measured from the top, the number is unchanged, and only the bar and the board are redrawn

#### Scenario: Mate

- **WHEN** the position is a forced mate in 3 for Black
- **THEN** the bar is fully black and the number reads `#−3`

#### Scenario: A huge value

- **WHEN** the stored score is +32 000 cp
- **THEN** the number reads `+10.0` and the bar is at the win probability of +1000 cp (not beyond)

#### Scenario: No evaluation

- **WHEN** the game has no analysis or this ply has no score
- **THEN** the bar is empty, the number reads `–`, and nothing else in the viewer changes

### Requirement: The move list shows each move with its evaluation and symbol

The move list SHALL show one row per move number: White's and Black's move in SAN, each with its evaluation after it (`+0.4`, `−1.2`, `#3`, `#−3`, `·` if not scored) and its symbol in bold. The current move SHALL be highlighted and a tap on a move SHALL show the position after it. Ten rows SHALL be visible, scrolled by a pager; the backend SHALL send a window of twelve rows only.

#### Scenario: A row

- **WHEN** move 12 is `Qxf7` (a blunder, evaluation after it −4.1) and `Kxf7` (−3.9)
- **THEN** the row reads `12.  Qxf7?? −4.1  Kxf7 −3.9` with `Qxf7??` in bold

#### Scenario: Jump to a move

- **WHEN** the user taps the Black cell of row 20
- **THEN** the board shows the position after Black's 20th move, that cell is highlighted, the bar, graph marker and variations follow, and the game is not changed

#### Scenario: A hostile command

- **WHEN** `goto` arrives with ply −1, 99999 or `"x"`, or `listScroll` with a value of 1000
- **THEN** the state is sent back unchanged and nothing panics

#### Scenario: A game that starts with Black's move

- **WHEN** the game was begun from a position with Black to move
- **THEN** the first row shows `…` in White's cell and Black's move in the second

#### Scenario: A very long game

- **WHEN** the game has 1 000 plies
- **THEN** each state holds at most twelve list rows, the list scrolls to the tapped ply from the graph, and the state message stays about as large as for a short game

### Requirement: The two best variations of the position on show are shown

The viewer SHALL show below the move list the two best lines of the position on show, each with its evaluation and up to five SAN moves. For a position of the analysis they SHALL come from the result file with no engine run. Where no second line is stored (an old or stopped analysis, no analysis, a branch) they SHALL be searched on demand with two lines, 600 ms after the user stops on it, never while the full-game pass runs.

#### Scenario: Two lines from the file

- **WHEN** the user steps to any position of a game that was analysed with this version
- **THEN** the area shows two rows at once, each with an evaluation (`+0.4`) and moves (`Nf3 Nc6 Bb5 a6 Ba4`), and no engine process is started and no `go` is logged

#### Scenario: An old analysis

- **WHEN** the user steps to a position of a version-1 analysis that has no second line
- **THEN** after 600 ms the area reads `Thinking…`, one search with `MultiPV 2` runs, the second line is stored in the file, `MultiPV` is set back to 1, and stepping back to that position later needs no engine

#### Scenario: Stepping quickly

- **WHEN** the user taps `Next` five times within one second in an old analysis
- **THEN** only one search is started, for the last position, and the earlier positions get none

#### Scenario: Cached after a restart

- **WHEN** the user opens the game again after a restart of the app
- **THEN** the stored lines show at once, and no engine process is started

#### Scenario: During the full-game pass

- **WHEN** the full-game pass is running and the user steps to a position it has not finished
- **THEN** no search is started and the area reads `Lines are shown when the analysis has finished or is stopped.`; a finished position shows its stored lines

#### Scenario: Fewer than two moves

- **WHEN** the position has one legal move
- **THEN** one row is shown, and for a checkmate or stalemate the area reads `No moves.`

#### Scenario: Engine missing or failing

- **WHEN** the engine cannot be started, or dies during a fill-in search
- **THEN** the area reads `Stockfish is not available.`, the game, the analysis file and every other region are unchanged, and stored lines are still shown

#### Scenario: A Lichess game is open

- **WHEN** a locking Lichess marker exists, or a seek, a game or a puzzle is open
- **THEN** no engine process is started, no `go` is logged, the area shows stored lines only, and the notice reads `Not available while a Lichess game is open.`

#### Scenario: A seek starts during a search

- **WHEN** a fill-in search is running and a seek is started
- **THEN** the search stops, the engine process is gone before the seek goes on, and nothing half-finished is stored

### Requirement: The full-game pass searches two lines and stores the second

The full-game pass SHALL search each undecided position with two lines (`MultiPV 2`, `go depth 12 movetime 2000`) and store the second line as `alt` of that position: `cp` or `mate` and 1 to 6 legal UCI moves, the first different from the best move. A file with an `alt` SHALL be version 2, otherwise 1; both are read. The 256 KiB limit stays; if exceeded, the `alt` of the last plies are left out. Explore positions are not stored.

#### Scenario: Two lines for every position

- **WHEN** a game of 40 moves is analysed
- **THEN** each of the 81 positions that is not over is searched once with `setoption name MultiPV value 2` and the file is version 2 with an `alt` for every position that has a second legal move, and the notice progress reads `Analysing… n of 81 · …` as before

#### Scenario: No second line

- **WHEN** a position has only one legal move, is over, or the engine gave no exact second line at the depth of the first
- **THEN** that position has no `alt`, the analysis goes on, and the viewer fills it in on demand

#### Scenario: The size

- **WHEN** a game of 1 000 plies is analysed
- **THEN** the file is below 256 KiB, and if it would not be, the `alt` of the last plies are left out and the first lines are all kept

#### Scenario: Going on with an old partial file

- **WHEN** a version-1 file with 40 positions is continued
- **THEN** the 40 old positions stay without `alt` and the new ones get theirs, and the file is then version 2

#### Scenario: Hostile second line

- **WHEN** a file has an `alt` with an illegal move, a first move equal to `best`, seven moves, a `cp` of 99 999 999, both `cp` and `mate`, an unknown field, or an `alt` on an over position
- **THEN** the file is ignored and kept once as `.damaged`, the viewer shows the plain game with `Analyse`, nothing panics, and the saved game and the archive are unchanged

#### Scenario: Hostile engine output

- **WHEN** the engine sends a second line with an unknown `multipv`, a duplicate rank, a move that is not legal, or a score bound
- **THEN** that line is dropped, the first line is used as before, and nothing panics

#### Scenario: The file cannot be written

- **WHEN** the disk is full or read-only after a fill-in
- **THEN** the notice reads `The analysis could not be saved.`, the lines stay shown, and the saved game is unchanged

#### Scenario: Time

- **WHEN** a game of 40 moves is analysed on a reMarkable 2
- **THEN** the pass takes about 1 to 2.5 minutes, at most 81 × 2 s (an unverified estimate, measured by a manual check)

### Requirement: The game is shown as a graph and a tap jumps to a move

The viewer SHALL draw the win probability of White per scored ply as a line with a 50 % axis, a marker at the current ply and marks for classified moves. A tap SHALL show the position at that place. The graph SHALL hold at most 400 values and only its marker strips SHALL be redrawn on a step. Without analysis it SHALL read `Not analysed yet. Tap Analyse.`

#### Scenario: Tap the graph

- **WHEN** the user taps the graph at 50 % of its width in a game of 80 plies
- **THEN** the board shows the position after ply 40, the move list and the bar follow, and the marker is there

#### Scenario: Tap on a long game

- **WHEN** the game has 1 000 plies and the user taps at 25 %
- **THEN** the position after ply 250 (within the bucket's first ply) is shown

#### Scenario: A mate in the game

- **WHEN** the game ends in checkmate of Black
- **THEN** the line ends at 100 % and the last value is not outside the graph

#### Scenario: Partial analysis

- **WHEN** 40 of 81 positions are scored
- **THEN** the line ends at ply 39, the rest of the axis is dotted, and a tap after it shows that position with the bar empty

#### Scenario: Hostile tap

- **WHEN** `graphTap` arrives with −5, 1001 or `"x"`
- **THEN** nothing changes and nothing panics

### Requirement: Accuracy is shown per player, approximately, as Lichess describes it

For a complete analysis the viewer SHALL show each side's accuracy in per cent from the public description of Lichess's accuracy: per move `103.1668 · exp(−0.04354 · drop) − 3.1669` (0–100), per game the mean of the volatility-weighted and the harmonic mean. The label SHALL read `Accuracy ≈ 87 %`, and the counts `?! 2  ? 1  ?? 0`. No code of lila or of `pengster02/remarkable-lichess` SHALL be used.

#### Scenario: A perfect game

- **WHEN** every move of a side is the engine's best move
- **THEN** its accuracy is 100 % (or the clamp), and its counts are `?! 0  ? 0  ?? 0`

#### Scenario: One blunder

- **WHEN** a side drops 30 points of win probability in one move and plays the rest without a drop
- **THEN** that move's accuracy is about 25 % and the side's accuracy is lower than 100 % and higher than 0 %

#### Scenario: Incomplete analysis

- **WHEN** the analysis stopped at 40 of 81 positions
- **THEN** both accuracies read `–`, the counts are given for the scored moves, and the notice says where it stopped

#### Scenario: A side with no move

- **WHEN** the game has one ply
- **THEN** Black's accuracy reads `–` and nothing panics

#### Scenario: Mate scores

- **WHEN** a move walks into a forced mate from an equal position
- **THEN** its drop is 50 points, its accuracy is near 0 and the counts include one `??`

### Requirement: A variation is stepped through on the board

Tapping a variation SHALL open it as a branch at the position on show: the board shows that position, `Next` plays the first move of the line, `Previous` goes back, `Start` and `End` go to its ends, and each button is inactive where it cannot go. The move list area SHALL show the branch with its name (`Line 1 from 12. Nf3`). The button `Game` and `Back` SHALL close the branch and show the position it started from; the game, the archive and the analysis file SHALL NOT change.

#### Scenario: Step through a line

- **WHEN** the user taps the first variation `Nf3 Nc6 Bb5 a6` at move 12
- **THEN** the board shows the position before `Nf3`, `Next` shows `Nf3`, then `Nc6`, and `Previous` goes back, with the notice `Line: 12. Nf3 Nc6`

#### Scenario: The ends

- **WHEN** the branch is at its start or at its last move
- **THEN** `Previous` (or `Next`) is drawn inactive and a tap does nothing

#### Scenario: The way back

- **WHEN** the user taps `Game`
- **THEN** the game's position at the start of the branch is shown, the branch is gone, and `Back` from there goes to `Recent games`

#### Scenario: Back inside a branch

- **WHEN** the user taps `Back` in a branch
- **THEN** the branch is closed and the viewer stays on the game

#### Scenario: A hostile command

- **WHEN** `lineOpen` arrives with index 2, −1 or `"x"`, or `branchStep` with an unknown `to`
- **THEN** nothing changes and nothing panics

### Requirement: The user can explore own moves offline

`Explore` SHALL open a branch at the position on show in which the user plays legal moves, each position evaluated by the local engine with two lines. The branch SHALL hold at most 80 plies, live in memory only, and be dropped by `Game`, `Back`, leaving the viewer or closing the app. The game, archive and analysis file SHALL NOT change. `Explore` SHALL be inactive and the engine off while a Lichess game, seek or puzzle is open, the lock marker exists, or the full-game pass runs.

#### Scenario: Own moves

- **WHEN** the user taps `Explore` at move 12 and plays `Nc3` and then, after the reply, `e4`
- **THEN** the board shows each move, the list area shows the branch, the bar and the number follow each evaluation, and the variations show the two best lines of the new position

#### Scenario: Nothing is saved

- **WHEN** the user explores six moves and taps `Game`
- **THEN** the game's position is shown, and the game file, the archive and the analysis file are byte-identical to before

#### Scenario: An illegal move

- **WHEN** `exploreMove` arrives with squares that are no legal move, a promotion to a king, or a move with no branch open
- **THEN** the move is refused with no change and nothing panics

#### Scenario: The limit

- **WHEN** the branch holds 80 plies and another move is made
- **THEN** the move is refused and the notice reads `The branch is full. Tap Game to go back.`

#### Scenario: A Lichess game is open

- **WHEN** a locking Lichess marker exists or a seek is open
- **THEN** `Explore` is inactive, `exploreStart` is refused, no engine process is started, and the notice reads `Not available while a Lichess game is open.`

#### Scenario: A seek starts in a branch

- **WHEN** an explore search is running and a seek is started
- **THEN** the search and the engine stop at once, the branch stays on the screen with no new evaluation, and no `go` is logged until the seek and any game have ended

#### Scenario: The engine fails

- **WHEN** the engine dies during an explore search
- **THEN** the notice reads `Stockfish is not available.`, the board keeps the branch, and the user can go on with `Previous`, `Next` and `Game`

### Requirement: The opening is named and the end of the book is shown

For a game from the standard start position the viewer SHALL show the ECO code and name of the longest line of the opening library (the 24 openings of `opening-library`) that the game follows, transpositions included, and the move where the game leaves it (`Out of book at 6. a6`). It SHALL name an opening only if no other entry is followed as far, or the game plays its whole line; otherwise it SHALL read `Opening not in the library`.

#### Scenario: A known opening

- **WHEN** a game begins `1. e4 e5 2. Nf3 Nc6 3. Bb5 a6`
- **THEN** line 1 reads `C60 Ruy Lopez` and line 2 reads `Out of book at 3… a6`

#### Scenario: The whole line is played and the game goes on

- **WHEN** a game begins `1. d4 Nf6 2. c4 e6 3. Nc3 Bb4 4. Qc2`
- **THEN** line 1 reads `E20 Nimzo-Indian Defense` and line 2 reads `Out of book at 4. Qc2`

#### Scenario: A transposition

- **WHEN** a game begins `1. c4 d5 2. d4` (the position of the line `1. d4 d5 2. c4`)
- **THEN** line 1 reads `D06 Queen's Gambit` (the Declined and Slav lines share three plies but are not played in full), and line 2 reads `In book to the end.`

#### Scenario: Still in book

- **WHEN** the game ends inside the line of a library opening or with its last move
- **THEN** line 2 reads `In book to the end.`

#### Scenario: A game that is in no library opening

- **WHEN** the first move is `1. a4`
- **THEN** line 1 reads `Opening not in the library`, line 2 is empty, and nothing else in the viewer changes

#### Scenario: Several openings equally near

- **WHEN** a game begins `1. e4 a6`, or `1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 e6`
- **THEN** no opening is named (line 1 reads `Opening not in the library`), because several library lines follow the game equally far and none is played in full

#### Scenario: Another start position

- **WHEN** the game starts from a FEN that is not the standard position
- **THEN** no opening line is shown

#### Scenario: The library cannot be loaded

- **WHEN** the library has no entries (a damaged data file)
- **THEN** line 1 reads `Opening not in the library`, nothing panics, and the rest of the viewer works

### Requirement: A game without analysis, or with a partial one, still opens

The viewer SHALL open any archived game, including a Lichess game once stored, with or without analysis. Without analysis it SHALL show the board, the move list without evaluations, the bar empty with `–`, the graph area with `Not analysed yet. Tap Analyse.`, the stat rows with `–`, and the opening. `Explore` and the variations SHALL work without an analysis when the engine is allowed.

#### Scenario: No analysis

- **WHEN** the user opens a game that was never analysed
- **THEN** the viewer shows the regions above, `Analyse` is offered, and `Explore` and the variations work

#### Scenario: A stored Lichess game

- **WHEN** a stored game with source `lichess` is opened when no Lichess game, seek or puzzle is open
- **THEN** it is shown like any other, the header names the opponent, and nothing of the analysis file holds a name

#### Scenario: A game that changed

- **WHEN** the game file of the same id has other moves than the digest in the result
- **THEN** the result marks nothing, the list, bar, graph, stats and arrows show no evaluation, and the lines and explore work

## REMOVED Requirements

### Requirement: Marked moves show in the move list

**Reason**: the move list with evaluations and symbols for both sides (requirement "The move list shows each move with its evaluation and symbol") says this and more.

**Migration**: the scenario "Marks in the move list view" is covered by "A row" there.
