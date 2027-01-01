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
10. **Opening detection**: the name and ECO code of the opening, and the move where the game leaves the book, from a compiled table of the Lichess `chess-openings` dataset (CC0) beside the existing catalogue.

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

- Backend: `analysis/` (`accuracy.rs`, new; `store.rs`: `alt`, version 2, limits; `marks.rs`: opponent classes; `run.rs`, the pass with two lines via the existing `Engine::analyse_lines`; `uci.rs` already reads them), `controller/analysis.rs` (the pass with two lines, fill-in search, debounce, explore branch, new commands and state fields), `openings.rs` or a new `eco.rs` with `data/eco.tsv`, `export/board.rs` (arrow styles, dashes, L) and `export/pdf.rs` (dash operator).
- Frontend: `GameScreen.qml` (viewer layout), new `EvalBar.qml`, `ReviewMoveList.qml`, `LinesPanel.qml`, `EvalGraph.qml`, `StatsRows.qml`, `ArrowLayer.qml` (styles, L, legend), `State.js` (sanitising), `Texts.js`, `Board.js` (dirty regions); pieces drawn again for 120 px squares.
- Data: `backend/data/eco.tsv` (from `lichess-org/chess-openings`, CC0) and a note in the README's credits.
- Tests: Rust for accuracy, classes, the two-line pass, the stored `alt`, limits, explore, the guard and the PDF arrows; QML for every region.

## Order relative to other changes

Build after `menu-navigation` (header, Back, `Previous` / `Next`), `game-screen-players` (`ScreenButton` icons) and `lichess-game-archive` (Lichess games in the archive). Task 1.1 reconciles the layout numbers and the words (`Back`, `Previous`, `Next`) with what is built. `menu-navigation`'s rule "modes are left before the screen" (its decision 3) gets two more modes from here (variation, explore); task 1.1 adds them to its `parent_of` table.

## Open questions

Each has a recommendation; none blocks planning.

1. **Source and size of the opening table.** The catalogue has 24 lines, too few to name most games. Recommendation: compile the ECO table of `lichess-org/chess-openings` (CC0, about 3,500 lines; about 150 KB as TSV), as the catalogue's own data was taken, keep the catalogue for the Openings screen, and do not add a crate. Needs network access to raw.githubusercontent.com once (task 1.2, by approval).
2. **Row height of the move list.** 66 px rows (10 visible) are below the 100 px touch rule of `game-screen`. Recommendation: keep 66 px with cells 150 px wide, because `Previous` / `Next` (120 px high) are the precise way and the list is for jumping; decide after the manual check (task 9.2). Fallback: 88 px rows, 6 visible.
3. **Constants of the accuracy formula.** The win-probability curve is already in the app. The per-move curve and the game-average details are taken from Lichess's public page (lichess.org/page/accuracy), which could not be fetched here. Recommendation: task 1.3 reads the page first and the constants in `design.md` are corrected to it; if the page lacks a detail (window size, weights), use the description and say "approximate" (already in the label).
4. **Explore while the full-game pass runs.** Two searches cannot share the engine. Recommendation: `Explore` and the fill-in are inactive while the pass runs (notice `Lines are shown when the analysis has finished or is stopped.`); lines of finished positions are shown; the user can tap `Stop`.
5. **Should the opponent's marks appear in the PDF pages?** Recommendation: no (out of scope); the pages keep the user's mistakes only.
6. **Version of the result file.** Recommendation: write version 2 only when a file holds at least one `alt`; read 1 and 2; a downgraded app ignores a version-2 file and analyses again (its own rule for an unknown version). Alternative: a separate `analysis/<id>.lines.json`, which keeps version 1 files unchanged and never makes an old app ignore anything, but needs a second file in the clean-up and the limits. Recommendation stays version 2 (one file, one atomic write) unless the board member prefers to keep downgrades safe.
7. **Graph scale.** Recommendation: the graph shows win probability of White (0–100 %), not centipawns, so that one huge swing does not flatten the rest; the bar uses the same scale.
8. **Two lines in the pass: time and size.** Recommendation (board decision: two variations): run the whole pass with `MultiPV 2`, about 1.3–2 × the engine time per position (bounded by the unchanged 2 s cap) and about +85 bytes per position in the file (both unverified, measured in task 9.3). Fall back to on-demand for every position only if the tablet shows the pass is too slow (`design.md` decision 6).
