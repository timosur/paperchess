## Context

Observed in the repository at `origin/main` (41fccc9, 2027-01-01):

- The analysis file (`analysis/<id>.json`, `backend/src/analysis/store.rs`) is version 1, at most 256 KiB, `deny_unknown_fields`, with `positions[i]` = the evaluation after `i` plies (`cp`, `mate` or `over`, from the side to move), plus `best` and `pv` (at most 8 UCI moves, all legal) for each position. Per-ply evaluations are therefore already stored; nothing new is needed for the move list, the bar, the graph and the accuracy.
- One full-game pass: `go depth 12 movetime 2000`, one line, full strength (`analysis/mod.rs`). `analysis/uci.rs` already reads `multipv` 1 to `lines` strictly and `engine.rs` can send `setoption name MultiPV value N`.
- `win_percent`, the three thresholds and `classify_move` are in `analysis/score.rs`; they are symmetric, but the controller classifies only the user's moves.
- The viewer is `GameScreen.qml` in archive mode; the arrows are drawn by `ArrowLayer.qml` from a `mark` object; the PDF arrow is `export/board.rs::draw_arrow` (straight, 12 pt shaft, 48 pt head, one grey level each; `Content` has no dash operator yet).
- `lichess_open()` (`controller/analysis.rs`) is the guard for the engine; `engine_allowed()` uses it.
- The opening catalogue (`openings.rs`, `data/openings.json`) has 24 entries; it is for the Openings screen and is too small to name most games.
- `menu-navigation` (planned): header 148 px with `Back` (x 24, y 4, 200 × 140), the title slot x 248–1380, `Previous` / `Next`, `parent_of`, and the rule that modes are left before the screen. The viewer there is assumed to share the game regions (board 1280, strip 100, row 152); this change gives the viewer its own layout. `game-screen-players` (PR #44) gives the game two player bars of 96 px and `ScreenButton` with icons.

Nothing below has been tried on a tablet. Times are estimates.

## Goals / Non-Goals

**Goals:** the ten points of `proposal.md`, on one screen, with little extra engine time, no new dependency, no change to a saved game or the archive.

**Non-Goals:** see `proposal.md`.

## Decisions

### 1. The viewer's layout (1404 × 1872)

The viewer is its own layout inside `GameScreen.qml` (mode `review`); the game and the look at earlier moves keep the layout of `menu-navigation`. All numbers are x, y, width × height in px.

**The board is 960 px** (squares 120) at x 60, y 156. Why not bigger: the column beside it needs 352 px (below), the bar 36 px and gaps; 1404 − 16 − 36 − 8 − 16 − 352 − 16 = 960. Why not the 1280 of the game: no room beside it. The cost against the game screen is 25 % of the board's width; the pieces are drawn again at 108 px (task 2.1; the 140 px pictures would be scaled down).

```text
x:    16  52 60                     1020 1036                 1388 1404
y 0   +---------------- header 148: Back (24,4,200x140), status 6-92, notice 96-140 ----------------+
y 156 | bar | board 960 x 960       | move list  352 x 528 (y 156-684, 8 rows of 66)                |
      | 36  | squares 120           | pager  ▲ ▼ 2 x 170 x 100 (y 692-792)                           |
      | x16 | x 60, y 156           | variations 352 x 316 (y 800-1116, 3 rows of 104)               |
y1116 +-----+-----------------------+---------------------------------------------------------------+
y1120 | eval number x 8-120 | legend x 124-520 | opening, two lines, x 530-1388        (y 1120-1184) |
y1190 | graph 1372 x 260, x 16 (y 1190-1450)                                                        |
y1458 | two stat rows 1372 x 64 (y 1458-1522, 1524-1588): side, name, accuracy, ?! ? ??             |
y1594 | row A, 120 high, 5 buttons of 264: Start | Previous | Next | End | Flip board               |
y1720 | row B, 152 high, 4 buttons of 333: Analyse/Stop/Mistakes | Explore | Export | (free)         |
y1872 +---------------------------------------------------------------------------------------------+
```

| Region | x, y | Size | Notes |
|---|---|---|---|
| Header | 0, 0 | 1404 × 148 | `menu-navigation`; the status line (48 px) shows `<names> · <result>`, the notice line (28 px) the analysis progress and the notices |
| Evaluation bar | 16, 156 | 36 × 960 | 3 px black frame; white part at the bottom when White is at the bottom; ticks at 25, 50 and 75 % (2 px) |
| Evaluation number | 8, 1120 | 112 × 32, 26 px bold | `+0.4`, `−1.2`, `#3`, `#−3`; clamped to `+10.0` / `−10.0` |
| Board | 60, 156 | 960 × 960 | as `BoardView`, arrows on top |
| Move list | 1036, 156 | 352 × 528 | 8 rows of 66; row = number (x 1036, 52 wide) + two cells of 150 |
| Pager | 1036, 692 | 2 × 170 × 100 | `Up` / `Down`, 12 px apart, scroll by 4 rows; drawn inactive at the ends |
| Variations | 1036, 800 | 352 × 316 | title row 0 px (none); 3 rows of 104, 4 px apart |
| Legend | 124, 1120 | 396 × 64 | shown only while arrows are shown |
| Opening | 530, 1120 | 858 × 64 | line 1 `C65 Berlin Defence` (28 px), line 2 `Out of book at 7. a4` (24 px), elided |
| Graph | 16, 1190 | 1372 × 260 | |
| Stat rows | 16, 1458 and 1524 | 1372 × 64 | |
| Row A | 24, 1594 | 5 × 264 × 120, 9 px apart | the step buttons and `Flip board` |
| Row B | 24, 1720 | 4 × 333 × 152, 8 px apart | `Analyse` / `Stop` / `Mistakes`, `Explore`, `Export`, and in a branch `Game` |

Sums: vertical 148 + 8 + 960 + 4 + 64 + 6 + 260 + 8 + 130 + 6 + 120 + 6 + 152 = 1872 (the gaps are the unnamed 4–8 px); horizontal 16 + 36 + 8 + 960 + 16 + 352 + 16 = 1404 (the bar is at x 16, the board at x 60). Every button is at least 264 × 120 and so over the 120 × 100 rule; the move rows (150 × 66) and the pager are the exceptions, discussed in Open question 2 and checked by hand (task 9.2).

**The player bars of `game-screen-players` are dropped in the viewer.** The two bars (2 × 96 px) would take the height of the graph and the stat rows, and the viewer has no clock and no capture to show. The names go to the header's status line (`Stockfish · Strong — You · 1–0`; a Lichess game: the opponent and the time control, as `lichess-game-archive` shows them) and the stat rows begin with the side and its name. The viewer does not draw the bars and does not read `players`; it reads the names the backend sends with the review state.

**`Flip board`** turns the board, the bar, the arrows, the bar's fill and the side of the first stat row (the side at the bottom comes last, as in the game). The move list and the graph do not turn.

**Refresh on e-ink.** Each region is one item, and only a changed one is marked:

| Event | Redrawn (and nothing else) |
|---|---|
| One step | the board's changed squares and the arrows' box; the bar (36 × 960) and the number; two list rows (the old and the new current one; the list scrolls only when the current row leaves the view, then the list area); the graph's marker (two strips 14 × 260, old and new position); the header's status; the variation area only when its content changes |
| The search for lines ends | the variation area (352 × 316), the bar and the number if they came from the lines, and the notice |
| A line is opened or explore starts | the board, the list area, the variation area, the buttons of row B |
| Analysis progress | the notice line only (as today); the graph and the stat rows when a batch of 10 positions is saved, not for each position |
| The pager | the list area only |

A graph tap redraws the marker and what a step redraws. No animation.

**Empty, waiting and error states.** No analysis: the bar is empty with a `–` number, the list shows the moves without evaluations, the graph area reads `Not analysed yet. Tap Analyse.`, the stat rows read `–`, the variation area reads `Tap a move to see the best lines.` once a search is possible. Partial analysis: values for the scored plies and `·` for the others, the graph stops at the last scored ply (dotted on to the end), accuracy `–`, and the notice `Analysis stopped at 40 of 81. Tap Analyse to go on.` Searching: the variation area reads `Thinking…`. Engine missing or failed: `Stockfish is not available.` in the variation area and the button inactive. Lichess open: the engine buttons are inactive and the notice reads `Not available while a Lichess game is open.`; stored values are still shown.

### 2. Arrows

| | Played move | Better move |
|---|---|---|
| Shaft | 8 px, **dashed** (22 px on, 14 px off), dark grey (level 0.35) | 14 px, **solid**, black |
| Head | 36 px long, 44 px wide, **hollow** (4 px outline, white inside) | 44 px long, 52 px wide, **filled** black |
| Halo | 3 px white under the shaft and the outline | 3 px white under the shaft and the head |
| Order | drawn first (below) | drawn last (above) |

How it reads on greyscale e-ink: the three differences (dashed or solid, hollow or filled, thin or thick) each survive conversion to pure black and white; the grey level is only a fourth, redundant difference (greys are dithered on the panel and can ghost, so nothing depends on it). The halo keeps a black arrow visible on the darker squares. Whether the dark-grey dashes are still legible on the panel is a manual check (task 9.1); the fallback is black dashes.

**The legend** (x 124, y 1120, 396 × 64): a 90 px sample of each arrow with the words `Played` and `Better`, 24 px. It is shown only while arrows are shown.

**Knight moves are an L.** For a move of (±1, ±2) or (±2, ±1) squares, the path goes from the centre of the start square two squares along the long side, then one square along the short side to the centre of the target square; the head sits on the last leg (120 px, longer than the head); the corner is mitered. The backend sends `kind: "knight"` with each arrow (it knows the piece); the frontend draws an L only when the squares really are a knight's distance apart, otherwise a straight arrow. A wrong `kind` never breaks drawing.

**The PDF uses the same two styles and the same L** on the 150 pt squares: best 20 pt solid black, head 64 pt filled; played 12 pt dashed `[30 20]` at 0.35 grey, head 48 pt hollow 6 pt outline; white halo 4 pt; same order. `export/pdf.rs` gets one operator (`d`, dash) and `export/board.rs::Arrow` gets `style` instead of `gray`. `export/check.rs` (the in-repo PDF checker) must accept the dash operator (task 3.2). The existing pages that draw a single arrow (the mistake page has two) change accordingly.

### 3. The evaluation bar, the number, the graph: one scale

All three use the win probability of White, `w = win_percent(score from White)` (the function in `score.rs`, which clamps at ±1000 cp). The bar's white part is `w` % of its height from the bottom (from the top when Black is at the bottom). A mate for White is 100 %, against White 0 %; the number reads `#3` / `#−3` (from White). A score beyond ±1000 cp shows as `+10.0` / `−10.0`. A position that is over: checkmate is 100 % or 0 % with `#0`'s text `1–0` / `0–1` in the number; a draw is 50 % and `0.0`. The same `w` is the graph's ordinate. Win probability rather than centipawns so that a single +15 does not flatten the game (Open question 7).

Scores are stored from the side to move; the backend converts them (ply `i` even: White to move, as stored; odd: negated) and sends White's `w` per ply as an integer 0–1000. The frontend does no chess.

### 4. The move list and the symbols

The backend sends a window: `review.list = { first, rows: [...] , total, current }` with at most 10 rows (8 shown plus two for scroll), one row per move number:

```json
{ "n": 12, "w": { "ply": 23, "san": "Qxf7", "mark": "??", "eval": "−4.1" },
           "b": { "ply": 24, "san": "Kxf7", "mark": "",   "eval": "−3.9" } }
```

`eval` is the evaluation after the move, from White, in the text of decision 3 (`+x.x` / `−x.x` with U+2212, `#3` / `#−3`); `·` when that ply is not scored. A row whose first move is Black's (a game from a position) shows `…` in the White cell. The current ply's cell is white on black; its symbol is bold (the symbol never depends on colour). The list scrolls by `listScroll {by: ±4}` or follows the current ply. Tap: `goto {ply}`; the row's number column does nothing. A hostile ply or `by` is refused with no change (as `marksOpen` is today).

**Symbols for both sides.** The rule of `score.rs` (drop of at least 5 / 10 / 15 points, the engine's own best move never marked) is applied to every ply, and the user's marks stay exactly as they are for the `Mistakes` list, the PDF and the puzzles. The move list and the counts use the class of every move. Counts: `?! 2  ? 1  ?? 0` per side. The drop for Black's move is taken from Black's side (the existing function already takes before and after from one side).

### 5. Accuracy

**Source.** The public description of Lichess's accuracy (https://lichess.org/page/accuracy). **That page could not be fetched while this plan was written, so the constants below are not verified against it**; task 1.3 reads it and corrects this section first. No code of lila, and none of `pengster02/remarkable-lichess`, is read. The win probability formula is the one already in `score.rs`.

Per move of one side, with `before` the win probability of that side in the position before its move and `after` in the position after it, both from the same side, `d = max(0, before − after)` (the same drop the marks use):

```text
accuracy(move) = 103.1668 · exp(−0.04354 · d) − 3.1669      (clamped to 0..100)
```

Game accuracy of a side: the mean of two means over that side's moves, as the page describes it: the **volatility-weighted mean** (each move weighted by the spread of the win probability of White in a window of plies around it, the window about a tenth of the game and between 2 and 8 plies, the weight between 0.5 and 12) and the **harmonic mean**. The window and the weight limits are the parts I remember least (unverified, task 1.3).

**How close.** The curve and the averaging are the published ones, so the formula is the same. The numbers will still differ from Lichess's, because Lichess takes its evaluations from a deeper server search on the same positions and this app's are at depth 12 for at most 2 s on a tablet. Expected difference: a few points, more in sharp games (an estimate, unverified; task 9.4 compares three games with their Lichess accuracy). The label reads `Accuracy ≈ 87 %`; the help text says it is approximate. Accuracy is shown only for a **complete** analysis; a side with no move shows `–`; the opening moves are not excluded (Lichess does not either, as far as the page says, unverified).

### 6. Best variations on demand (engine time)

**Recommendation:** keep the full-game pass as it is (depth 12, 2 s, one line) and compute the three best lines **only for the position the user is looking at**, when they stop on it, with the same engine, `setoption name MultiPV value 3`, `go depth 12 movetime 3000`, then `MultiPV` back to 1. The result is cached (decision 7).

| Approach | Extra engine time | Comment |
|---|---|---|
| Three lines in the full-game pass | about 2–3 × the pass: a 40-move game (81 positions) from 1–3 min to about 3–8 min (estimates) | Not chosen: long wait for data most positions never show; larger file |
| **On demand for the shown position** | **about 1.5–3 s per position looked at**, once; none for cached ones (estimate) | **Chosen** |
| On demand plus prefetch of the next ply | as above, but uses the engine while the user reads | Not chosen: battery and heat, no need |

All times are estimates for a reMarkable 2 (one Cortex-A9 core at about 1 GHz), not measured (task 9.3 measures them). The search for a position starts 600 ms after the user last changed the position (so stepping does not start one search per step), a change of position stops the running search with `stop`, and a search that was stopped stores nothing. While it runs the area says `Thinking…`; the result is shown once, when it finishes, so the e-ink is redrawn once.

**The engine and the guard.** The same `engine_allowed()` gate as the pass: no search unless `lichess_open()` is false and no seek, game, puzzle or lock marker exists; entering a seek or game kills the engine first (the existing path), leaving the viewer (`Back`) ends the search and the engine. The pass and the lines cannot run at once: while the pass runs the lines are not searched (Open question 4). A position that is over has no lines (`No moves. Checkmate.`); a position with fewer than 3 legal moves shows fewer lines.

**The lines are not the pass's `best`.** The first line of a three-line search can differ from the stored `best` (search noise and MultiPV). The arrows keep using the stored `best` and `pv`, so a mark never changes; the variation list shows what the search found, and the text says nothing about the difference.

### 7. What is stored

`analysis/<id>.json` gains one optional field:

```json
"lines": { "23": [ { "cp": 35, "pv": ["g1f3", "b8c6", "f1b5"] }, { "mate": 3, "pv": ["d1h5", "..."] } ] }
```

- Key = ply (a decimal string); value = 1 to 3 lines, each with exactly one of `cp` (±32 000) or `mate` (±999), as from the side to move, and `pv` of 1 to 8 UCI moves.
- **Version 2 is written only for a file that has `lines`**; a file without lines stays version 1. Both versions are read. Old version-1 files are read as before and are never rewritten only for this change. A version-1 app ignores a version-2 file, which is its own rule for an unknown version, and the analysis is made again (Open question 6).
- **Limits.** The file limit stays 256 KiB. At most 120 cached plies per file (the newest are kept, oldest dropped), 3 lines each, 8 moves each (about 150 bytes a line, at most about 55 KB). Reading a file: every ply key must be below `plies` + 1 and unique, every pv is replayed from the position at that ply and every move must be legal, `cp` and `mate` are range-checked, `multipv` ranks are checked in the engine reply (1 to 3, each once); a bad entry makes the whole file damaged, set aside once as `.damaged` (the existing rule), never a panic. An entry of the lines is dropped, not the file, only if it is over the limit of 120 (the oldest go).
- The cache is written with the same atomic write, after a finished search, not after every stop. A failed write shows `The analysis could not be saved.` and the lines stay in memory.
- **Not stored:** explore and variation positions (memory only, at most 80), the accuracy, the marks of the opponent, the graph and the opening (all worked out from `positions` and the game at each load; 1000 plies take well under a second: unverified, task 2.3).
- Engine output stays untrusted: the parser of `uci.rs` is reused as it is; a line with a bad move, a bound, a duplicate rank or an unknown key is dropped.

### 8. Variations and explore (one branch mechanism)

A **branch** is a temporary list of moves from an anchor position (the position on show when it was started), at most 80 plies, held in memory only. It has an origin, `line` or `explore`.

- **Tapping a variation** row (`lineOpen {i}`) opens a branch of origin `line` with the row's moves (up to 8 plies). The board shows the anchor; `Next` plays the first move of the line, `Previous` goes back to the anchor, `Start` / `End` go to the anchor / the end of the line. `Previous` and `Next` are drawn inactive at the ends. The move list area shows the branch (`Line 1 from 12. Nf3`, rows as in decision 4 with the evaluations of the lines' positions when known, `·` when not); the variation area shows the best lines of the position on show in the branch (on demand, as above). The header's notice says `Line: 12… Nc6 13. Bb5`. **The way back:** `Game` (row B, first button, 333 × 152, white on black while a branch is open) and `Back` in the header both close the branch and show the anchor position in the game; nothing of the game changed.
- **Explore** (`Explore`, row B): opens a branch of origin `explore` at the position on show (or, inside a line, at its current position, keeping the moves up to it). The board takes touch as in the game (select, destination, promotion picker), the legal moves come from the backend, and each move adds a ply to the branch (a move made in the middle of the branch cuts the later plies). Each new position is searched with the three-line search of decision 6 (the first line's value is the position's evaluation; the bar and number follow it). The backend is the only one that knows what is legal; the frontend draws and sends `exploreMove {from, to, promo}`. Hostile squares, promotion, a move when no branch is open, or the 81st ply are refused with no change. `Previous` / `Next` walk the branch; `Game` or `Back` end it and discard it.
- **Back** leaves a branch first (the modes rule of `menu-navigation` decision 3 and task 1.1). A running search is stopped.
- **The evaluation of a branch position** comes from its own search (shown as the bar and number; `·` while thinking). A branch position that was searched keeps its lines in memory for that branch only.
- **Not done:** the branch is not saved, exported, or written to the archive, and the analysis file is not touched by the branch (the lines of the game's own positions are cached, the branch's are not). Leaving the viewer, stepping the game while a branch is open (the list is the branch's, so the game's steps are not offered; `Game` must be tapped first) or the app closing drops it.
- **The Lichess guard:** `Explore` and the variation search are inactive, and a command that arrives anyway is refused with the notice of decision 1, while `lichess_open()` is true, a seek is open, a puzzle is open or the lock marker exists. Viewing stored evaluations, the bar, the list, the graph and the stored lines still works (they need no engine). A Lichess game that starts while a branch is open ends the search and the engine first, and the branch stays on screen without searching (the viewer is not reachable while a Lichess game runs under `menu-navigation`, so this is the marker-found-again case).

### 9. Opening detection

A compiled table `backend/data/eco.tsv` from `lichess-org/chess-openings` (CC0; the source already used for the catalogue, credited in the README): `ECO`, `name`, and the position as EPD. Loaded once on first use into a map from EPD to (ECO, name), limited to 4 000 rows, 400 KB, name 1 to 60 characters, ECO `[A-E][0-9][0-9]`; a bad row is skipped, a bad file gives no opening, never a panic. Transpositions are found because the lookup is by position, not by move text.

For a game from the standard start position: walk the plies from 0 to the end (at most 60), remember the **last ply whose position is in the table**; its ECO and name are the opening. The game **leaves the book** at the first ply after that one: `Out of book at 7. a4` (`…` for Black). If the game never leaves the table, `In book to the end.`; if ply 0 only matches, or no position matches, the line reads `Opening not recognised.`. A game from another start position shows nothing. The Openings screen keeps its catalogue; the table is a second, larger list and the catalogue is not changed.

Licence: the table is CC0 (the same dataset); the README credit names the dataset, address and commit (task 1.2). Getting the dataset needs network access once to raw.githubusercontent.com or the repository, which the sandbox does not have: task 1.2 asks for an approval, and a perl script (no Python in the sandbox) reduces it to the TSV; the table is committed, so the build needs no network.

### 10. Commands and state

New commands (all validated, each refused without a state change when wrong): `goto {ply}`, `graphTap {x}` (0–1000, as a fraction of the graph width; the backend maps it to a ply, so the frontend knows nothing of plies), `listScroll {by}`, `lineOpen {i}` (0–2), `exploreStart`, `exploreMove {from, to, promo}`, `branchStep {to}` (`previous`, `next`, `start`, `end`), `branchClose`. `step` stays for the game.

New state, under `review` (always present in the viewer, each field checked by `State.js`; bad ones are replaced by the empty value): `bar {w, text}`, `list`, `lines {state, items[{text, san[]}]}`, `graph {values[≤400], current, marks[≤400]}`, `stats {white, black}` (name, accuracy text, counts), `opening {line1, line2}`, `branch {origin, anchor, ply, plies}` or null, `arrows[{from, to, style, kind}]` (at most 2). The graph array is at most 400 integers: a longer game is reduced by taking one value per bucket of `ceil(plies / 400)` plies; a tap maps back to the bucket's first ply.

The game state message is not made larger: the review fields are sent only in the viewer, and the list as a window of 10 rows (a game of 1 000 plies is no larger than one of 40).

### 11. Very long, hostile and partial data

- A game of 1 000 plies (the archive's 64 KiB file limit bounds it): the list is a window; the graph has at most 400 values; the lines cache has at most 120 plies; the accuracy is computed in one pass and not per frame (it is cached in memory per opened game).
- A mate score: `mate` 0 for a mated side; the number shows `#0`'s result text; a mate over the bound is refused by the reader; `w` is 0 or 100.
- A hostile analysis file: the existing rules, plus the `lines` checks in decision 7.
- An analysis that is not finished: decision 1.
- An analysis made at another depth or for another game (digest): ignored as today, and the viewer shows the plain game with arrows, bar and list empty and the stat rows `–`; the lines and explore still work (they need no analysis).

### 12. Interplay with the other plans

- **`menu-navigation`:** uses its header, its `Back`, its `Previous` / `Next` labels and icons and its modes rule; the viewer's `Recent games` button does not exist, `Back` does its job and stops a running analysis and a search. `Mistakes` keeps its list and its `Back`.
- **`game-screen-players`:** uses `ScreenButton` with icons; drops the bars (decision 1).
- **`lichess-game-archive`:** a Lichess game opens in this viewer like any; the names in the header are the opponent's, cleaned by that change; no name is stored in the analysis file.
- **`lichess-play`:** the guard of decision 8.

## Risks / Trade-offs

- A 960 px board is 25 % narrower than the game's; the pieces and the squares are smaller to read. Accepted for the whole analysis on one screen; manual check 9.1.
- 66 px rows are small for a finger. The step buttons are the precise way; Open question 2.
- Accuracy will differ from Lichess by some points; the label says so.
- The ECO table adds about 150 KB to the binary and needs a one-off network approval to build; without it, the opening line says `Opening not recognised.` for games the catalogue does not know.
- A version-2 file makes an older app analyse again. Acceptable; Open question 6.
