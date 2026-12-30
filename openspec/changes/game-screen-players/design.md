## Context

Observed in the repository (2026-12-30):

- `GameScreen.qml` stacks a header of 176 px (opponent line 46, status 86, notice 44), the board at 1404×1404 (squares 175 px), a button row of 150 px and a move list of 142 px: 1872 px, no spare pixel.
- `BoardView.qml` draws, per square, the border, the last-move frame, the check ring, the coordinates, the piece (`Piece.qml`, 170 px pictures shown at stored size) and, **above the piece**, the target: a 44 px black dot on an empty square, a 44 px ring (8 px border) on an occupied one.
- The `dirty` set (`Board.js`, `GameScreen.qml`) names squares, the move list, opponent, status and notice.
- The backend (`controller.rs`, `state()`) sends one flat state message; `game.rs` holds the rules (shakmaty). The frontend holds none.
- `lichess-play` (not implemented) plans, in its design decision 14, a game screen of: status 130, opponent bar 96, board 1296 (squares 162, x offset 54), own bar 96, info strip 104, buttons 150, with a 360×96 clock box at x 1020 in each bar and no avatar, captured pieces or move list.

Constraints from `AGENTS.md`: the frontend holds no chess rules; state from the backend is untrusted; the sandbox Qt has no SVG plugin (pieces are PNG); own art or GPL-3.0-compatible art with its origin noted; no network at runtime; what only the tablet shows is a manual check.

## Goals / Non-Goals

**Goals:** the bars, material and captured pieces from the backend; one layout shared by the offline and the Lichess game; icon buttons; target marks that never cover a piece; a dirty set that refreshes only what changed.

**Non-Goals:** see `proposal.md` (offline clock, Elo, network images, a new piece set).

## Decisions

### 1. Layout at 1404×1872 (pixel budget)

All y values in px, all regions 1404 wide unless stated.

```text
y    0– 130  status area: status line 86 (48 px, shrinks to 34), notice line 44 (28 px, italic)
y  130– 226  top bar 96
y  226–1522  board 1296×1296 at x 54 (squares 162)
y 1522–1618  bottom bar 96
y 1618–1722  strip 104: offline the move list; in Lichess games the info strip
y 1722–1872  button row 150, margin 24, gap 12
             total: 130 + 96 + 1296 + 96 + 104 + 150 = 1872
```

Why not the 1404 board: with it, status (130) + two bars (192) + buttons (150) leave 0 px for a move list, and the bars would have to shrink under the 100 px a touch target and a readable two-line bar need. The 1296 board is what `lichess-play` already plans, so one layout serves both. The cost: squares of 162 px instead of 175; `game-screen`'s "about 175 px" becomes "about 162 px", still well above any touch minimum.

The move list (offline) is the existing `MoveList` at 104 px (it was 142): the latest moves stay visible and it scrolls inside its own area. The opponent line is gone (decision 2); the first header line was 46 px, so the status area is 130 px as in `lichess-play`.

**Bar (96 px):**

```text
x  24– 96  avatar 72×72 (y +12), drawn in a 3 px black circle frame
x 112–1000 line 1 (y +6, 44 px high):  name 36 px bold, then 30 px rating text after a gap of 16 px
           line 2 (y +52, 40 px high): captured pieces, 36×36 pictures; the lead `+3` 30 px bold after them
x 1020–1380 clock box 360×96, only when `clock` is not empty (drawn with a 3 px border; white on black while it runs)
```

Elision: name and rating share line 1 and are elided with `…` at x 1000, or at 1380 when there is no clock box. Captured pieces of one kind overlap by 10 px (`26` px step), so the largest possible set (8 pawns, 2 knights, 2 bishops, 2 rooks, 1 queen = 15 pieces, sorted queen, rook, bishop, knight, pawn) is at most 15 × 26 + 10 = 400 px wide, plus `+39` at the most: it fits left of x 1000 on any state. No bar needs scrolling.

Touch: the bars are not buttons. Nothing happens when they are touched.

Empty, waiting and error states of the bars: before the first move both bars show the names, no pieces and no lead. While the engine is thinking, nothing changes in the bars (the status line says `Stockfish is thinking…`). After a crash (`Stockfish stopped.`) the bars stay as they were. An unknown or damaged `players` shows the bars with `Opponent` / `You`, the generic avatar, no pieces and no lead, never an error. A game that ended keeps its bars as they were.

### 2. The bars name the players; the opponent line goes

The spec requirement "The header always names the opponent" is removed: the top and bottom bars name both sides for the whole game, also after it ended, and the user's colour is shown by the board (the user's pieces are on the bar's side; the bars are not labelled with `White`/`Black`). `Stockfish · Strong · You play Black` remains in the menu's `Continue` button and the state's `opponent` field, which the menu uses; the game screen no longer draws it. The notice line and the status line are unchanged.

### 3. Who computes captured pieces and material: the backend

The frontend holds no chess rules, and a capture is a rule (en passant, a promoted piece that is captured). The backend replays the game's moves (the position it keeps already comes from them) and records the role of every piece captured, by the side that captured it. It is at most 1,100 plies per state message, which costs far less than the engine's search; it is computed with the state, not cached, so `Take back`, a restored save and a damaged save all show what the game on screen really is.

- `captured`: for each side, the pieces it has taken, as a text of FEN letters of the **captured** pieces (`"qpp"` for White having taken a black queen and two pawns), sorted queen, rook, bishop, knight, pawn. A captured promoted piece counts as the piece it had become.
- `lead`: the material of the side minus the material of the other side, counted from the pieces **on the board** (pawn 1, knight 3, bishop 3, rook 5, queen 9), and `0` for the side that is not ahead. A promotion therefore changes the lead without a capture. The bar shows `+N` only when `lead > 0`.

State message, new field `players` (always present, always complete; `State.js` supplies defaults):

```json
"players": {
  "white": { "name": "You", "kind": "person", "rating": "", "captured": "pp", "lead": 2, "clock": "", "clockRunning": false },
  "black": { "name": "Stockfish", "kind": "engine", "rating": "Strong", "captured": "", "lead": 0, "clock": "", "clockRunning": false }
}
```

- Keyed by colour, not by position: the frontend puts the colour that is at the bottom of the board (`orientation`) in the bottom bar. Flipping needs no message from the backend beyond `orientation`.
- `name` (the text of `texts.rs`): `Stockfish` / `You` offline; Lichess names come from `lichess-play`.
- `kind`: `engine` or `person`; anything else is drawn as `person`. It selects the avatar (decision 4).
- `rating`: text the backend sends, shown as is: the strength (`Gentle`, `Easy`, `Normal`, `Strong`, `Max`) for Stockfish today, a Lichess rating such as `1832`, or empty. A future `engine-elo` changes only this text in `texts.rs`. Wording of the Elo (`≈1800`) is that change's business.
- `clock`, `clockRunning`: owned by `lichess-play`. Offline they are `""` and `false`, so no clock box is drawn. The backend formats the text (`9:58`, `0:09.8`); the screen does no time arithmetic. `clockRunning` inverts the box.
- Sanitised in `State.js` (the whole message is untrusted): `name` ≤ 40 characters, `rating` ≤ 20, `kind` one of two values, `captured` must match `^[qrbnpQRBNP]{0,15}$` (anything else becomes empty), `lead` an integer 0–39, `clock` match `^[0-9:.]{0,10}$`, `clockRunning` only `true` counts. A missing or wrong `players` becomes the defaults above. A name that is wider than its space is elided, never overlapping the next element.

### 4. Avatars and icons: own art, drawn by a script

The sandbox Qt has no SVG plugin and fonts differ per tablet, so avatars and icons are PNG files, drawn by one new core-Perl script (`scripts/make-art.pl`, in the manner of `scripts/make-icon.pl`: supersampled shapes, `Compress::Zlib`, no dependency) and committed; `make check` does not run it. The files are our own work under the repository's GPL-3.0 licence, so no origin note is needed beyond the script itself; `docs/packaging.md` says how they are made.

- Avatars (72×72, black on white, in the circle frame): `avatar-engine` (a square head with two eyes, an antenna and a mouth line), `avatar-person` (a round head over shoulders). No letters, so no font and no script problem; the initial is not used. 
- Icons (56×56, black on transparent): `menu` (three bars), `takeback` (an arrow curving back), `resign` (a flag), `flip` (two arrows, up and down), `board` and `board-off` (a board of four squares with a plug line; the second is struck through), `restart` (a circular arrow), and, for `lichess-play`'s buttons, `abort` (a cross in a circle), `draw` (`½`), `done` (a check mark). Strokes at least 4 px wide, so they survive e-ink.
- Captured pieces (36×36): `small-<colour><piece>.png` for queen, rook, bishop, knight and pawn of both colours (ten files), rendered from the existing SVG sources in `assets/pieces/` with the command already in `docs/packaging.md` (`--output-width 36`). Drawn at stored size. The cburnett pieces at 36 px are small; whether they read on the tablet is a manual check, with the fallback of 40 px (a bar line of 40 px fits).

`ScreenButton.qml` gains `icon` (a file name, empty for none). The icon is centred over the label: icon at y 12, label in the lower 70 px (28 px font, two lines at most, `Disconnect board` wraps). A button with `chosen` set shows no icon (menus and dialogs have none). An inactive button draws its icon at 40 % opacity, as the label is grey.

### 5. Buttons below the board

Row: x margin 24, gap 12, y 1722, 150 px high; the buttons share the 1356 px equally, as today:

| Visible buttons | Width |
|---|---|
| `Menu`, `Take back`, `Resign`, `Flip board` | 330 |
| and `Connect board` / `Disconnect board` (tablets with the USB role file) | 265 |
| and `Restart engine` (only while the engine is stopped) | 216 |

Every width is at least 120 px and every button 150 px tall, which meets the touch rule (120×100). Labels are unchanged (`Menu`, `Take back`, `Resign`, `Flip board`, `Connect board`, `Disconnect board`, `Restart engine`), because tests and the user's habits depend on them and because icons alone are ambiguous. `Resign` keeps its dialog `Resign this game?` with `Resign` and `Cancel`, still over the screen (`ConfirmDialog`); `Start a new game?` in the menu is unchanged. In Lichess games `lichess-play`'s own in-place confirmation stays; only its buttons get icons (`resign`, `abort`, `draw`, `flip`, `board`, `done`).

Order: `Menu`, `Take back`, `Resign`, `Flip board`, `Connect board`, `Restart engine`, as today. The button order of Lichess games is that of `lichess-play`.

### 6. Move targets: never a dot over a piece

Today an occupied target gets a ring over the piece (and the user sees a dot over it). New rule, in `BoardView.qml`, decided from the position the board already has (`placement`), which needs no chess rule:

- **Empty target:** a black dot, 44 px, as today (`objectName: "target-dot"`), drawn above the square's marks, no piece below.
- **Occupied target (a capture):** four black right triangles in the square's four corners, legs 34 px (`target-corner-*`), drawn **under** the piece in the stacking order, and no dot, ring or any other item above the piece. The piece (`Piece.qml`) is drawn on top of everything of the square except the coordinates.
- En passant: the target square is empty, so it shows a dot; nothing covers a piece, so this is acceptable and needs no rule in the frontend.
- The selected square keeps its 10 px frame and the last-move its 5 px frame; the corner triangles differ from both in shape, and from the check ring too (a ring around the king). A piece that is a capture target and the checked king still shows the ring under the piece.
- Coordinates (file letter bottom right, rank number top left) sit in corners. On a capture-target square they are drawn on a 30×30 white chip so the black triangle does not swallow them.
- Pieces are rendered again at 140×140 px (task 3.3) so the 10 px selection frame stays visible and the pictures do not touch a 162 px square's border; `Piece.qml` keeps `Image.Pad` (stored size, no scaling).

Regression test (task 7.1): for every square of a position with captures available (a middle-game position and one with an en passant target), select a piece and assert that every square in `legalMoves` that holds a piece has no visible `target-dot` and no item above the `Piece` in z order other than the coordinates; and, to fail without the fix, that the old ring is gone. Written first against the current code to reproduce the report (it fails there), then green.

### 7. Refresh on e-ink

The bars change rarely, so they are marked, not redrawn on every state.

- Each bar has a signature: name, rating, kind, captured and lead; its clock box has its own signature: clock text and `clockRunning`. `Board.snapshot` includes both per colour; `Board.dirtySet` compares them and reports `bars: { top: bool, bottom: bool }` and `clocks: { top: bool, bottom: bool }` in screen position (derived from `orientation`).
- A quiet move: the two squares, the two squares of the move before, the move list and the status line, and **no bar**. A capture: the above plus the bar of the capturing side. A capture that changes the lead: also the bar of the other side (its `+N` goes). A promotion: the bar of the side whose lead changed.
- A clock tick (`lichess-play`): only `clocks` of the side that runs is set, and `bars` stays false: the box is an item of its own. Offline there is no tick.
- Flipping the board marks every square, both bars and both clocks once (the whole board moves). A change of screen is the full refresh `lichess-play` already accepts.
- The notice line, the status line and the buttons change as today. The buttons change only when the state of `Connect board` or `Restart engine` changes.
- Whether captured pieces ghost at 36 px, and whether the clock box's inversion does, are manual checks.

### 8. Flipped board

The bars follow the board, not the roles. With White at the bottom: bottom bar = White (normally the user), top = Black. After `Flip board` the colours swap, and so do the clocks. This is how other chess apps behave, keeps captured pieces next to the side that took them, and needs no rule in the frontend. The user's own bar can therefore be on top after a flip; the avatar and the name `You` still say whose it is. This differs from the word "opponent bar" in `lichess-play`; Open question 3.

### 9. Order relative to `lichess-play`

This change is implemented **after** `lichess-play`. Its geometry already matches; what each change owns:

| Subject | `lichess-play` | this change |
|---|---|---|
| Clock box geometry (360×96, x 1020), inverted when running | defines | keeps; adds the `players.*.clock` fields as the way the text arrives |
| Bar content | `<name> (1832)` text and a clock | name, rating, avatar, captured pieces, lead; layout of line 1 and 2 |
| Board 1296 px, status 130, strip 104, buttons 150 | defines for Lichess | adopts for the offline game too |
| Info strip | Lichess game | offline: the move list sits there |
| Buttons | 4 × 330, text only | icons; offline row of 4–6 |
| Resign / abort confirmation | in place | unchanged |

What clashes if the order were reversed or the two meet in review:

1. `lichess-play` ADDs the requirement `The Lichess game screen fits two clocks` to `game-screen`. When `lichess-play` is archived first, this change's delta needs one MODIFIED requirement for it (bar content, icons, flip) and the layout requirement then exists twice for two screens. Task 1.1 does this reconciliation before anything is built. If this change were archived first, `lichess-play`'s delta would ADD a requirement that overlaps ours.
2. `lichess-play` names the state fields for the clocks itself; Open question 2 settles the names.
3. `lichess-play` builds a Lichess game screen; Open question 1 recommends one shared component. If the two exist separately by then, task 4.1 merges them.
4. Wording: "opponent bar" (Open question 3); `<name> (1832)` becomes name `<name>`, rating `1832`.
5. Both change `GameScreen.qml` and `State.js` heavily: merge conflicts are expected, not independent edits. Neither change may be implemented in parallel with the other.

None of this edits `lichess-play`'s files; a person who owns it decides on the three questions.

## Risks / Trade-offs

- **Smaller board:** 162 px squares are a little harder to hit and the pieces smaller. Mitigation: Manual check of the touch targets on the tablet; the layout is the one `lichess-play` already accepted.
- **Pieces at 140 and 36 px** may look thin on e-ink. Mitigation: Manual check; the sizes are constants in one place.
- **Replaying all moves for every state** costs O(plies) per message (≤ 1,100). Acceptable; measured by a test with a 1,100-ply game that must stay far below the engine's move time (task 1.2).
- **Material lead from the board vs. captured list** can differ after a promotion (Open question 4).
- **The cause of the reported dot is unverified** (Open question 5); the regression test is written against the current code first.
- **Triangles may not read well at arm's length** on e-ink (Manual check; the fallback is a 6 px frame inset by 4 px for captures, changing only `BoardView.qml` and the scenario).
