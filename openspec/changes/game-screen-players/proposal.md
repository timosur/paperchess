## Why

The game screen says who the opponent is in one text line and nothing else about the two sides. A player sees neither what was captured nor who is ahead, and the later Lichess game (`lichess-play`) needs a place for a rating and a clock beside each side. The button row is five or six text-only boxes in one row that fill the width whatever they hold. And the user reports that on a square where a piece can be captured a dot lies over the piece, which makes the piece hard to read.

This change gives the game screen one layout that serves the game against Stockfish now and the Lichess game later: a bar above and a bar below the board for the two sides, a row of buttons with icons, and target marks that never cover a piece.

## What Changes

- **Player bars** above and below the board. The bar above belongs to the side whose pieces are at the top of the board, the bar below to the side at the bottom, so `Flip board` swaps them. Each bar shows a drawn avatar, the name, a rating text when there is one, the pieces that side has captured and, for the side ahead, the material lead (`+3`). Against Stockfish the opponent bar shows `Stockfish` and its strength (`Strong`) as text the backend sends; a later Elo number (change `engine-elo`) needs no change in the screen. The user's bar shows `You`, with no rating offline.
- **Avatars** are drawn by the app (a robot for Stockfish, a generic figure for people). Lichess's API has no profile pictures, and nothing is loaded from a network.
- **A clock box in each bar** at a fixed place, shown only when the backend sends a clock text. Offline games send none, so no clock is drawn. `lichess-play` defines the clocks; this change defines where they sit so that the two fit.
- **The backend computes the captured pieces and the material lead** and sends them in the state message (`players`). The frontend holds no chess rules.
- **One layout for 1404×1872**: status area 130, bar 96, board 1296, bar 96, strip 104 (the move list offline, the info strip in Lichess games), buttons 150. This is the layout `lichess-play` already plans for its game; the offline screen adopts it. The board shrinks from 1404 to 1296 px (squares 162 px instead of 175), so the pieces are drawn again at a smaller size.
- **The opponent line goes**: the bars name the players. `Stockfish · Strong · You play Black` stays in the menu's `Continue` button.
- **Buttons with icons**: `Menu`, `Take back`, `Resign`, `Flip board`, `Connect board` / `Disconnect board` and `Restart engine` each get an own-drawn icon above the label, in a row whose buttons all have the same size. Confirmations stay as they are.
- **Target marks that keep the piece readable**: an empty target keeps its dot; a square where a piece can be captured gets four triangles in its corners, drawn under the piece, and never a dot or ring over it. A regression test fails if a dot is drawn on an occupied target square.

Works offline? **Yes, completely.** Nothing here uses the network; the avatars, icons and piece pictures are files of the app.

## Out of scope

- An offline clock, an Elo or rating for the user, Elo numbers for Stockfish (change `engine-elo`; the bar only shows the text it is sent).
- Profile pictures from Lichess or any network image; letters as avatars (fonts differ between tablets).
- Showing the user's own Lichess rating beyond the text `lichess-play` sends; titles, flags, online dots.
- Changes to `lichess-play`'s files (see Open questions), to `README.md` before the change is built, or to `openspec/specs/`.
- A new piece set; only the size of the pictures changes.
- Captured pieces of a game that is not shown (the menu's `Continue` line stays as it is).

## Capabilities

### New Capabilities

None. The screen already has its capability.

### Modified Capabilities

- `game-screen`: the layout and its pixel budget, the player bars (avatar, name, rating, captured pieces, material, clock slot), what is refreshed, the button row with icons, the marks of move targets, the board and piece size, and the removal of the opponent line.

## Impact

- Backend: `game.rs` (captured pieces and material from the move history), `controller.rs` (`players` in the state message), `texts.rs` (names, the strength text as rating).
- Frontend: `GameScreen.qml` (layout), new `PlayerBar.qml`, `ScreenButton.qml` (icon), `BoardView.qml` (size, target marks), `State.js` (sanitising `players`), `Board.js` (dirty set), `Texts.js`, `MoveList.qml` (height).
- Pictures: new icons and avatars drawn by a script of the repository, small captured-piece pictures rendered from the existing SVG sources, and the twelve board pieces rendered again at 140 px.
- Tests: QML tests for the layout, bars, dirty set, buttons and marks; Rust tests for captures and material; `README.md` and `docs/packaging.md`.

## Order relative to `lichess-play`

`lichess-play` is not yet implemented. This change is implemented after it: that way the Lichess game screen already exists with its two clock boxes and this change adds the bars' content, the icons and the marks to both screens in one step, instead of `lichess-play` building bars that are rebuilt a week later. If this change is built first, `lichess-play` takes over the bars, the `players` message and the button row from here. `design.md` (decision 9) lists what clashes.

## Open questions

Each has a recommendation; none blocks planning.

1. **Is `lichess-play`'s game screen the same QML component as the offline game screen?** Recommendation: yes, one `GameScreen` that reads `players`, a strip and a button list from the state. Its design decision 14 already uses the same geometry. Needs a note in `lichess-play`'s `design.md` (decision 14) and `tasks.md` section 6 (the screen); not edited here.
2. **Name of the clock fields.** `lichess-play` does not yet say how the clock text reaches the screen. Recommendation: `players.<colour>.clock` (text such as `9:58`, formatted by the backend) and `players.<colour>.clockRunning`, as defined here; `lichess-play` should use these names instead of its own.
3. **`Flip board` and the bars in Lichess games.** `lichess-play` calls the top bar "opponent bar". Recommendation: the bars follow the board (a flipped board puts the user's bar and clock on top), as here. `lichess-play`'s text and scenarios (`The running clock is inverted`, `Layout`) need the word "opponent bar" changed to "top bar".
4. **Captured pieces and promotion.** A promoted queen that is later captured counts as a queen. The lead is counted from the pieces on the board (a promotion changes it), so the lead can differ from the captured list by the promotion's gain. Recommendation: accept, as Lichess does; say so in the README.
5. **The cause of the reported dot.** The code draws a ring (an 8 px frame, 44 px across) over a capturable piece, which may be what the user calls a dot (unverified). Recommendation: task 7.1 reproduces it in a test first; the new marks replace both anyway.
6. **Corner triangles or a frame for capture targets.** Triangles do not look like the 5 px last-move frame or the 10 px selection frame, and leave the piece free. A ring at the square's edge would be closer to what other apps do but gets confused with those frames. Recommendation: triangles; the tablet shows (Manual) whether they read at arm's length.
7. **Piece size on 162 px squares.** The 170 px pictures no longer fit a 162 px square, and the 10 px selection frame needs a free border. Recommendation: render again at 140 px (task 3.3) and look at them on the tablet; if they look too small, 148 px with a 7 px selection frame is the fallback, which changes the selected-square scenario.
