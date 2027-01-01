## Why

The analysis of an archived game (`game-analysis`) marks the user's mistakes and shows two arrows and a thin bar, but it answers few questions a player asks after a game: how good was each move (by how much), where did the game turn, how accurate was each side, what was the better line, what would have happened if I had played something else, and which opening was it. This change turns the viewer into an analysis screen for these questions, on the 1404×1872 greyscale screen, and keeps the engine time low by computing the extra lines only for the position the user is looking at.

## What Changes

1. **Arrows that can be told apart on greyscale**: the played move is a thin dashed dark-grey arrow with a hollow head, the better move a thick solid black arrow with a filled head, each with a white halo, and a small legend under the board. **A knight move is drawn as an L** (two squares along the long side, then one square). The PDF mistake pages use the same styles and the same L.
2. **A vertical evaluation bar** beside the board (36 × 960 px), white at the bottom when White is at the bottom, it follows `Flip board`, mate fills it, values are clamped (±10.0 pawns in the number, the bar follows the win probability), and the number sits under the bar.
3. **A move list beside the board**: one row per move number with White's and Black's move, each with its evaluation (`+0.4`, `−1.2`, `#3`, `#−3`). The current move is highlighted, a tap on a move jumps to it.
4. **The two best variations** of each position (board decision: two, not three), below the move list, each with its evaluation and its first moves in SAN. The full-game pass now searches every position with two lines (`MultiPV 2`, the search the puzzle step already uses) and stores the second line per ply, so stepping through an analysed game needs no engine run. Old analyses, games without analysis and explore positions get them by an on-demand search of the shown position.
5. **An evaluation graph** of the whole game, under the board; a tap on it jumps to that move.
6. **The symbols `?!`, `?`, `??`** at the moves of **both** sides and a count of each per side. (Until now only the user's moves were marked; the user's list `Mistakes`, the puzzles and the PDF pages stay as they are.)
7. **Accuracy in % per player**, worked out from the public description of Lichess's accuracy. No code of lila or of `pengster02/remarkable-lichess` is read or copied. It is labelled approximate.
8. **A variation can be stepped through on the board** with `Previous` / `Next`, and `Game` (and `Back`) lead back to the game.
9. **Explore**: the user plays own moves from the position shown, and Stockfish evaluates each position. Offline only, never while a Lichess game, seek or puzzle is open. Explore is a temporary branch: the saved game, the archive and the analysis file never change because of it.
10. **Opening detection**: the name (with ECO code) of the longest line of the existing opening library (the 24 openings of `opening-library`) that the game follows, transpositions included, and the move where the game leaves that line. A game that follows no library opening, or follows several equally far, reads `Opening not in the library`.

The viewer gets its own layout (design decision 1): it keeps the 148 px header of `menu-navigation` with Back, the `Previous` / `Next` buttons and two rows of buttons; it drops the player bars of `game-screen-players` and its board is 960 px, not 1280.

Works offline? **Yes, completely.** Nothing here uses the network. The engine runs only when the user looks at a position, explores, or starts the analysis, and never while a Lichess game, seek or puzzle is open.

## Out of scope

- Any code, QML or change to `README.md` in this PR; it is the plan only.
- Changes to the files of other changes (`menu-navigation`, `game-screen-players`, `lichess-game-archive`, `lichess-play`), or to `openspec/specs/` (the delta here is applied when this change is archived).
- Lichess's own computer analysis, the explorer, opening statistics, engine lines while a Lichess game is open, a deeper or longer search than today's full-game pass (it gains only the second line), and printing the accuracy, graph or variations in the PDF (only the arrow style changes there).
- Saving explore branches or variations, and notes or comments on moves.
- Player bars with captured pieces in the viewer (dropped; names are in the header).
- A different search for the full-game pass (depth 12, 2 s, one line stays).
- Puzzles from the opponent's mistakes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `game-analysis`: arrows (styles, knight L, legend); evaluation bar; move list with evaluations and symbols for both sides; the two best variations per position (second line stored in the result file, fill-in on demand); graph; accuracy; variation stepping; explore; opening detection; the viewer layout; the result file's version 2 (optional `alt` per position) and its limits.
- `export`: the arrows on the PDF mistake pages use the same two styles and the knight L.

## Impact

- Backend: `analysis/` (`accuracy.rs`, new; `store.rs`: `alt`, version 2, limits; `marks.rs`: opponent classes; `run.rs`, the pass with two lines via the existing `Engine::analyse_lines`; `uci.rs` already reads them), `controller/analysis.rs` (the pass with two lines, fill-in search, debounce, explore branch, new commands and state fields), `openings.rs` (`detect`, from the existing library), `export/board.rs` (arrow styles, dashes, L) and `export/pdf.rs` (dash operator).
- Frontend: `GameScreen.qml` (viewer layout), new `EvalBar.qml`, `ReviewMoveList.qml`, `LinesPanel.qml`, `EvalGraph.qml`, `StatsRows.qml`, `ArrowLayer.qml` (styles, L, legend), `State.js` (sanitising), `Texts.js`, `Board.js` (dirty regions); pieces drawn again for 120 px squares.
- Tests: Rust for accuracy, classes, the two-line pass, the stored `alt`, limits, explore, the guard and the PDF arrows; QML for every region.

## Order relative to other changes

Build after `menu-navigation` (header, Back, `Previous` / `Next`), `game-screen-players` (`ScreenButton` icons) and `lichess-game-archive` (Lichess games in the archive). Task 1.1 reconciles the layout numbers and the words (`Back`, `Previous`, `Next`) with what is built. `menu-navigation`'s rule "modes are left before the screen" (its decision 3) gets two more modes from here (variation, explore); task 1.1 adds them to its `parent_of` table.

## Decisions (board, 2027-01-01)

The board member accepted every recommendation, with one change to the first.

1. **Opening detection uses only the 24 openings of the existing library:** no `eco.tsv`, no download, no network approval; a game that follows no library opening (or several equally far) reads `Opening not in the library` (`design.md` decision 9).
2. **Move-list rows are 66 px** (10 visible, cells 150 px wide); `Previous` / `Next` are the precise way; 88 px rows (6 visible) only if the manual check 9.2 shows too many wrong taps.
3. **Accuracy constants:** the public Lichess page is read first (task 1.3) and the constants in `design.md` decision 5 are corrected to it; the label stays `≈`.
4. **Explore and the fill-in search are inactive while the full-game pass runs** (notice `Lines are shown when the analysis has finished or is stopped.`); stored lines of finished positions are shown.
5. **The PDF mistake pages keep the user's mistakes only;** the opponent's marks are not printed.
6. **The result file is version 2 only when it holds at least one `alt`;** versions 1 and 2 are read; a downgraded app ignores a version-2 file and analyses again.
7. **The graph and the bar use the win probability of White** (0–100 %), not centipawns.
8. **The full-game pass searches two lines per position** (`MultiPV 2`) and stores the second line as `alt`; on-demand search is only a fill-in (`design.md` decision 6); fall back to on-demand for every position only if the tablet shows the pass is too slow.
9. **Two variations per position, not three** (earlier board decision, 2027-01-01).

## Open questions

None. Every question of the first plan is decided above; what only the tablet can answer (row height, speed, legibility of the grey dashes, accuracy against Lichess) is in the manual section of `tasks.md`.
