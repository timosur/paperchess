## MODIFIED Requirements

### Requirement: Stop keeps what is done

`Stop`, and leaving the viewer (`Back`), SHALL end the search at once, keep the finished positions and show `Analysis stopped at <done> of <total>. Tap Analyse to go on.`

#### Scenario: Stop after 40 positions

- **WHEN** the user taps `Stop` after 40 of 81 positions
- **THEN** the engine is told to stop, no position is half recorded, the file holds the 40 finished positions, the notice reads `Analysis stopped at 40 of 81. Tap Analyse to go on.`, and the button reads `Analyse`

#### Scenario: Leaving the viewer

- **WHEN** the user taps `Back` in the viewer during an analysis
- **THEN** the analysis stops as with `Stop`, no engine process remains, and Recent games is shown

#### Scenario: Going on

- **WHEN** the user taps `Analyse` on a game with a partial result
- **THEN** the search goes on at the first missing position and the positions already done are not searched again
### Requirement: Progress is shown and the analysis can be stopped

While an analysis runs, the notice line of the viewer SHALL show `Analysing… <done> of <total> · about <time> left` (the time from the third finished position on) and the analysis button SHALL read `Stop`. The viewer SHALL go on answering touch, and only the notice line, not the board, SHALL be redrawn for progress.

#### Scenario: Touch during an analysis

- **WHEN** an analysis is running and the user taps `Next`, `Flip board` or `Back`
- **THEN** the state answers without waiting for the engine and the progress goes on

#### Scenario: Progress redraws

- **WHEN** a position is finished
- **THEN** the state changes only in the progress fields and the frontend marks only the notice line for redraw

### Requirement: The board shows the played move and the better move

At a marked move the viewer SHALL show the position before that move with two arrows: the played move as a thin hollow arrow and the better move as a thick solid arrow, distinguishable without colour. The arrows SHALL disappear when the user steps away from the marked position and return when the user comes back. The arrows SHALL NOT change the game, the archive or the engine.

#### Scenario: Arrows

- **WHEN** the user opens a blunder where `Qxf7` was played and `Nc3` was better
- **THEN** the board shows a hollow arrow from the queen's square to `f7` and a solid arrow from `b1` to `c3`, and the status line reads `12. Qxf7?? — Blunder`

#### Scenario: Black at the bottom

- **WHEN** the user played Black and the board is not flipped
- **THEN** the arrows are drawn on the board as it is shown

#### Scenario: Stepping away

- **WHEN** the user taps `Next` at a marked move
- **THEN** the position after the played move is shown without arrows, and `Back` shows the arrows again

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
