# game-analysis Specification

## Purpose

Offline analysis of a stored game: the local Stockfish scores every position, the user's inaccuracies, mistakes and blunders are marked, and the result is shown in the viewer with arrows and an evaluation bar. Nothing is sent anywhere.

## Requirements

### Requirement: A stored game can be analysed offline

The viewer of a stored game SHALL offer `Analyse`, which has the local Stockfish score every position of the game and then marks the user's inaccuracies, mistakes and blunders. It SHALL work for every game of the archive (games against Stockfish, unfinished games, and Lichess games once they are stored), needs no network and no account, and sends nothing anywhere. `Analyse` SHALL be drawn inactive, not hidden, for a game with no move.

#### Scenario: Analyse a finished game

- **WHEN** the user opens a game of 40 moves in the viewer and taps `Analyse`
- **THEN** the button reads `Stop`, the notice line shows `Analysing… 1 of 81 · …`, and each position of the game gets one search

#### Scenario: A game with no move

- **WHEN** the user opens a stored game that has no move
- **THEN** `Analyse` is inactive

#### Scenario: Engine missing

- **WHEN** the engine program cannot be found
- **THEN** `Analyse` is inactive and the notice reads `Stockfish is not available.`

#### Scenario: Offline

- **WHEN** the tablet has no network
- **THEN** analysis works the same and opens no network connection

### Requirement: No analysis while a Lichess game, seek or puzzle is open

The app SHALL NOT start, and SHALL NOT keep running, the engine for an analysis while a Lichess game, seek or puzzle is open or while the Lichess lock marker exists. Entering a seek, a Lichess game or a puzzle SHALL stop a running analysis and its engine first. A Lichess game that has ended and is stored SHALL be analysable when none of those is open.

#### Scenario: Lichess game open

- **WHEN** a locking Lichess marker exists and `analyse` arrives
- **THEN** no engine process is started, no `go` is logged, and the notice reads `Analysis is not available while a Lichess game is open.`

#### Scenario: A seek starts during an analysis

- **WHEN** an analysis is running and a seek is started
- **THEN** the analysis stops, the engine process is gone before the seek goes on, the scored positions are saved, and no `go` is logged until the seek and any game have ended

#### Scenario: A finished Lichess game

- **WHEN** a stored game with source `lichess` is opened while no Lichess game, seek or puzzle is open and `Analyse` is tapped
- **THEN** it is analysed like any other game

### Requirement: The method is fixed and the engine is not weakened

Each position that is not already decided by the rules SHALL be searched once with `go depth 12 movetime 2000`, one line of play, at the engine's full strength. A position with checkmate or stalemate or insufficient material SHALL NOT be searched and SHALL be given its value by the rules. Scores SHALL be kept from the side to move, as the engine sends them.

#### Scenario: Game ending in checkmate

- **WHEN** a game that ends in checkmate is analysed
- **THEN** the last position is stored as `over` `mate` without a search, and every other position has exactly one search

#### Scenario: Full strength after a weak game

- **WHEN** a game played against `Gentle` is analysed
- **THEN** the analysis engine uses `Skill Level` 20

### Requirement: Moves are classified by the drop in win probability

The app SHALL compute the user's win probability before each of the user's moves (best play) and after it, with `win% = 50 + 50 · (2 / (1 + e^(−0.00368208 · cp)) − 1)` on a centipawn value limited to ±1000 (a forced mate for the user is 100, against is 0). It SHALL mark the move `Inaccuracy` (`?!`) for a drop of at least 5 points, `Mistake` (`?`) for at least 10 and `Blunder` (`??`) for at least 15. A move equal to the engine's best move, and every move of the opponent, SHALL NOT be marked.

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

- **WHEN** the user's move equals the best move of the engine in that position
- **THEN** it is not marked, even if the two scores differ because of search noise

#### Scenario: Black as the user

- **WHEN** the user played Black
- **THEN** the same rules apply with the scores read from Black's side, and only Black's moves are marked

### Requirement: Progress is shown and the analysis can be stopped

While an analysis runs, the notice line of the viewer SHALL show `Analysing… <done> of <total> · about <time> left` (the time from the third finished position on) and the analysis button SHALL read `Stop`. The viewer SHALL go on answering touch, and only the notice line, not the board, SHALL be redrawn for progress.

#### Scenario: Touch during an analysis

- **WHEN** an analysis is running and the user taps `Forward`, `Flip board` or `Back`
- **THEN** the state answers without waiting for the engine and the progress goes on

#### Scenario: Progress redraws

- **WHEN** a position is finished
- **THEN** the state changes only in the progress fields and the frontend marks only the notice line for redraw

### Requirement: Stop keeps what is done

`Stop`, and leaving the viewer (`Recent games`, `Menu`), SHALL end the search at once, keep the finished positions and show `Analysis stopped at <done> of <total>. Tap Analyse to go on.`

#### Scenario: Stop after 40 positions

- **WHEN** the user taps `Stop` after 40 of 81 positions
- **THEN** the engine is told to stop, no position is half recorded, the file holds the 40 finished positions, the notice reads `Analysis stopped at 40 of 81. Tap Analyse to go on.`, and the button reads `Analyse`

#### Scenario: Leaving the viewer

- **WHEN** the user taps `Recent games` during an analysis
- **THEN** the analysis stops as with `Stop`, and no engine process remains

#### Scenario: Going on

- **WHEN** the user taps `Analyse` on a game with a partial result
- **THEN** the search goes on at the first missing position and the positions already done are not searched again

### Requirement: The result is kept and the game is analysed once

The app SHALL write the result to `analysis/<game id>.json` in the data directory, atomically (temporary file, sync, rename, sync of the directory), after every 10 finished positions and when the analysis ends, stops or fails. A complete result SHALL NOT be computed again; the button SHALL read `Mistakes`. A result whose game is no longer in the archive SHALL be removed. The analysis files SHALL NOT change the saved game or the archive.

#### Scenario: Analysed once

- **WHEN** a game was analysed completely and is opened again after a restart of the app
- **THEN** the marks are shown without any engine process, and the button reads `Mistakes`

#### Scenario: Written atomically

- **WHEN** the backend is killed in the middle of a write
- **THEN** the file is the previous version or absent, never half written, and a leftover `.tmp` is deleted at the next start

#### Scenario: A game that changed

- **WHEN** the game file of the same id has other moves than the digest in the result
- **THEN** the result marks nothing, and `Analyse` starts again from the first position and replaces the file

#### Scenario: Damaged or hostile file

- **WHEN** the file is truncated, 5 MB large, has an unknown field, version 2, a move that is not legal in its position or more positions than the game has
- **THEN** it is ignored without a panic, the viewer shows `Analyse`, and the saved game and the archive are unchanged

#### Scenario: The game leaves the archive

- **WHEN** the archive removes its oldest game
- **THEN** the analysis file of that game is removed at the next start

#### Scenario: The file cannot be written

- **WHEN** the disk is full or read-only
- **THEN** the notice shows `The analysis could not be saved.`, the analysis goes on and its marks can be shown, and the saved game is unchanged

### Requirement: A result is used only if it matches

A result SHALL be used only if its version, depth, time per position and a digest of the game's start position and moves match. A result that does not match SHALL be ignored and replaced by the next analysis; one that is damaged or too large SHALL be ignored and kept once as `<id>.json.damaged`. Neither SHALL mark any move.

#### Scenario: Stale or other settings

- **WHEN** the result was made with another depth than the app now uses
- **THEN** it marks nothing and `Analyse` starts again from the first position

### Requirement: The marked moves are listed and can be visited

The button `Mistakes` SHALL open a list of the user's marked moves, eight rows per page, in the order of the game. A row SHALL show the move number, move, symbol and class (`12. Qxf7??  Blunder`) and, below, what the user had and has (`You had +0.8, now −4.1 · better Nc3`). Tapping a row SHALL show that move, and `Previous` and `Next` SHALL go to the neighbouring marks. The list SHALL say `No mistakes found.` when the game has none.

#### Scenario: The list

- **WHEN** a game with 11 marked moves is opened in the list
- **THEN** page 1 has 8 rows, `Later` opens page 2 with 3 rows, `Page 2 of 2` is shown, and `Later` is drawn inactive on the last page

#### Scenario: Visit a mark

- **WHEN** the user taps the row `12. Qxf7??  Blunder`
- **THEN** the board shows the position before move 12, the status line reads `12. Qxf7?? — Blunder`, and `Previous` and `Next` go to the earlier and the later mark

#### Scenario: No marks

- **WHEN** the analysis found no inaccuracy, mistake or blunder
- **THEN** the button `Mistakes` opens a list that reads `No mistakes found.` with a `Game` button

#### Scenario: Marks in the move list

- **WHEN** the user's 12th move is a blunder
- **THEN** the move list shows `Qxf7??` in bold, and the move of the opponent next to it carries no symbol

### Requirement: Marked moves show in the move list

Marked moves SHALL show their symbol in the move list, in bold; the mark SHALL NOT depend on colour alone.

#### Scenario: Marks in the move list view

- **WHEN** the user's 12th move is a blunder
- **THEN** the move list shows `Qxf7??` in bold

### Requirement: The board shows the played move and the better move

At a marked move the viewer SHALL show the position before that move with two arrows: the played move as a thin hollow arrow and the better move as a thick solid arrow, distinguishable without colour. The arrows SHALL disappear when the user steps away from the marked position and return when the user comes back. The arrows SHALL NOT change the game, the archive or the engine.

#### Scenario: Arrows

- **WHEN** the user opens a blunder where `Qxf7` was played and `Nc3` was better
- **THEN** the board shows a hollow arrow from the queen's square to `f7` and a solid arrow from `b1` to `c3`, and the status line reads `12. Qxf7?? — Blunder`

#### Scenario: Black at the bottom

- **WHEN** the user played Black and the board is not flipped
- **THEN** the arrows are drawn on the board as it is shown

#### Scenario: Stepping away

- **WHEN** the user taps `Forward` at a marked move
- **THEN** the position after the played move is shown without arrows, and `Back` shows the arrows again

### Requirement: The evaluation is shown from the user's side

In Mistakes mode the notice line SHALL read `Better: <move> (<evaluation>). After your move: <evaluation>.` and an evaluation bar SHALL show the evaluation of the shown position for the user, with its number. Evaluations SHALL be written from the user's side whichever colour the user played: `+0.4`, `−5.2`, `Mate in 3`, `Mated in 3`.

#### Scenario: Numbers

- **WHEN** the user opens a blunder where `Nc3` was better
- **THEN** the notice reads `Better: Nc3 (+0.4). After your move: −5.2.`

#### Scenario: A mate score

- **WHEN** the better move leads to a forced mate in 3 for the user
- **THEN** the evaluation reads `Mate in 3` and the bar is full

#### Scenario: Black as the user

- **WHEN** the user played Black and Black is better by 0.4 pawns
- **THEN** the number reads `+0.4`

#### Scenario: The screen is a 1404×1872 layout

- **WHEN** the viewer is in Mistakes mode
- **THEN** the board is 1404×1404, the button row 150 px, the evaluation bar 36 px, the buttons are at least 200×150 px, and nothing overlaps

### Requirement: Unusable analysis never breaks the viewer

The viewer SHALL show the plain game, with `Analyse`, whenever the result is missing, stale or damaged, whenever the engine fails, and whenever the state it receives holds a mark that is not valid; marks SHALL be worked out only from legal moves of the stored game. A command with a hostile index, page or step SHALL be refused without a change of state.

#### Scenario: Hostile marks command

- **WHEN** `marksOpen` arrives with index −1, 9999 or `"x"`
- **THEN** the state is sent back unchanged and nothing panics

#### Scenario: A state with a bad mark

- **WHEN** the frontend receives a `mark` whose moves are not squares of the board
- **THEN** it draws the plain viewer without arrows

### Requirement: The result serves later puzzles

The result file SHALL hold, for every position of the game, the engine's best move and the first moves of its line, and the backend SHALL be able to give, for each marked move, the position before it, the move played and the better move, so a later change can turn the user's mistakes into puzzles. Nothing about puzzles SHALL be shown or stored by this change.

#### Scenario: Data for a puzzle

- **WHEN** a marked move is read from a complete result
- **THEN** it has the position before the move as a FEN, the played move and the best move in UCI, and the best move is legal in that FEN
