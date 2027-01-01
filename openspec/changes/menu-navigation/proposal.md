## Why

The start menu has one button per feature: `Continue`, `Recent games`, `Export`, `Screen` / `Chessnut Air`, the colour and strength choices, `Start`, `Openings`, `Puzzles` and `Play on Lichess`. It fills all 1872 px. `Export` had to be squeezed in beside `Recent games` (900 + 340 px) because no slot was free, and the next feature has nowhere to go.

The way back is different on every screen. Today the exits are `Menu`, `Back to menu`, `Back to list`, `Back`, `Close`, `Game`, `Recent games`, `Cancel` and `Done`. They sit at the top (Recent games, marked moves), at the bottom left (600 × 150), at y 1700 or 1730 (puzzles, 100 px high), in a row of buttons (game, viewer), or at a height that depends on whether the user is signed in. A user who wants to go back has to look for the button every time. `Back` also already means "one step earlier" in the archive viewer and the opening detail, and "leave" in the puzzle screens.

## What Changes

- **A grouped start menu.** The menu becomes a home screen with three group buttons and three sub-screens: `Play` (`Continue` / `Look at the last game`, `New game`, `Screen` / `Chessnut Air`), with Lichess inside `New game` (no `Play on Lichess` entry), `Practice` (`Puzzles`, `Openings`) and `Games` (`Recent games`, `Export`). Every screen has fixed slots: a button that cannot be used is drawn inactive in its place, and nothing moves.
- **Lichess is a choice inside `New game`.** The `New game` screen offers `Stockfish` (colour, the strengths, `Start`) or `Lichess` (the account line, `Sign in to Lichess` or `Find a game`, `Sign out`). The separate Lichess menu goes. Choosing Lichess sends nothing; the app stays offline until the user signs in or finds a game.
- **One header with one Back button.** A shared `Header.qml`, 148 px high, at the top of every screen including Home, with a shared `BackButton.qml` at its top left (x 24, y 4, 200 × 140 px, arrow icon above the label `Back`; not drawn on Home). The screen's title sits in the header; on the game screens the status and notice lines do. It replaces every exit button: `Menu`, `Back to menu`, `Back to list`, `Close`, `Recent games` (in the viewer), `Cancel` (sign-in), `Done`, `Export`'s and the puzzles' own `Back`.
- **The screens are laid out again for the header** (`design.md` decision 2). The game screen's board goes from 1296 px (`game-screen-players`; 1404 today) to 1280 px (squares 160), the puzzle board from 1404 to 1384 px; the other screens move down or lose their own title. The bottom-left exits go.
- **One rule for where Back goes.** Every screen has one named parent, kept in one table in the backend; the frontend sends one command `back`. The parent is where the screen is reached from in the menu tree. The two screens that are reachable from several places (export, sign-in) remember where they were opened from, as they do today.
- **A running Lichess game cannot be left by Back.** While a game or a seek request is open, `Back` is in the header but inactive (grey). It becomes active when the game is over and leads to `New game` with Lichess chosen (`Done` goes). This keeps the Lichess rules of `lichess-play` (no leaving by accident, no engine while a game is open).
- **Step buttons are renamed** `Previous` and `Next` (archive viewer, opening detail, look at earlier moves), because `Back` now means only "leave".
- **The game-over panel loses `Menu`**: `Back` does that. It keeps `Rematch`, `Look at the board` and `Export`.

Works offline? **Yes, completely.** Nothing here uses the network. The Lichess screens keep their rules; only their exit button changes.

## Out of scope

- Any code, QML or picture: this change is a plan. `game-screen-players`, `lichess-play`, `pdf-export` and `rmfakecloud-upload` are not edited.
- A `Home` button that jumps to the home screen from anywhere, a swipe gesture, a hardware-button binding, and a history list: Back goes one level only.
- Changing what the screens do (the archive, the puzzles, the opening list, the export formats, the Lichess flow) other than how they are left.
- A second way to leave the game screen without saving: the game is saved after every move, as today.
- A change to AppLoad's own close button.

## Capabilities

### New Capabilities

- `navigation`: the home screen and its tree (with New game), the one Back button (place, size, label, icon, states), the parent of each screen, the screens that remember where they were opened from, a running Lichess game, the step buttons' new names, and the refresh rule.

### Modified Capabilities

- `start-menu`: the menu is grouped (home, `Play`, `New game`, `Practice`, `Games`), with fixed slots, and Lichess is a choice inside `New game`; the `Menu` button of the game screen becomes `Back`.
- `game-screen`: the vertical layout with the header (board 1280 px), the button row without `Menu`; the game-over panel has no `Menu`.
- `game-archive`: the viewer's leave button is `Back`; the step buttons are `Previous` / `Next`.
- `opening-library`: the list and the detail are reached from `Practice` and left with `Back`; step buttons renamed.
- `local-puzzles`: the puzzle screens are reached from `Practice`.
- `game-analysis`: leaving the viewer is `Back`.

Capabilities that exist only in other open changes (`export`, `lichess-auth`, `lichess-seek`, `lichess-game` and the `start-menu` and `game-screen` deltas of `pdf-export` and `lichess-play`) are covered by scenarios in `navigation`, so this change does not depend on their archive order. See `design.md` decision 10.

## Impact

- Backend: `controller.rs` (a `Screen` parent table `parent()`, the command `back`, screens `Play`, `Practice`, `Games`, the state field `back`), `controller/export.rs`, `controller/seek.rs`, `controller/play.rs`, `controller/analysis.rs` (their exit handlers are called by `back` and stop being commands of the frontend).
- Frontend: new `Header.qml` and `BackButton.qml`; `MenuScreen.qml` split into `HomeScreen`, `PlayScreen`, `PracticeScreen`, `GamesScreen`; every screen loses its own exit button; `Main.qml`, `State.js`, `Texts.js`, `GameScreen.qml`, `GameOverPanel.qml`.
- Pictures: the icons `back`, `play`, `practice`, `games`, `previous`, `next`, drawn by `scripts/make-art.pl` (introduced by `game-screen-players`).
- Tests: a Rust table test over all screens, QML tests per screen; `README.md`.

## Order relative to other changes

Implement this change **last**: after `game-screen-players` (it brings `ScreenButton` icons, `scripts/make-art.pl` and the button row), after the archive of `lichess-play` and `pdf-export`, and after `rmfakecloud-upload` (it adds one more result area to the export screen, which this change does not touch). Task 1.1 reconciles the specs once these are archived.

## Decisions (board, 2027-01-01)

The board member accepted every recommendation except question 4.

1. **Sub-screens, not sections:** Home with `Play`, `Practice`, `Games` as sub-screens.
2. **`Continue` only on `Play`:** the game's parent is always `Play`; no `Continue` on Home.
3. **Groups:** `Play` (`Continue`, `New game` with Stockfish or Lichess), `Practice` (`Puzzles`, `Openings`), `Games` (`Recent games`, `Export`); Lichess is a choice inside `New game`, with no separate entry.
4. **Back is top left, in a header bar on every screen** (not bottom left, as recommended): one `Header.qml` of 148 px, Back at x 24, y 4, 200 × 140; the layouts are redone for it (`design.md` decision 2).
5. **A running Lichess game cannot be left:** Back is inactive until the game is over, then leads to `New game`.
6. **The step buttons are `Previous` and `Next`:** `Back` means only "leave".
7. **During a seek request** Back is inactive and `Cancel seek` stays as an action.
8. **A running Lichess game is continued by the resume at start**, as today; `Continue` stays the offline game unless leaving a running game is ever allowed.
9. **After a failed save** Back still goes to `Play`; the notice stays.
10. **Lichess is always visible in `New game`:** signed out it leads to sign-in and says `Needs Wi-Fi.`; choosing it sends nothing.

## Open questions

Each has a recommendation; none blocks planning.

1. **The viewer's layout.** `design.md` assumes that the archive viewer and the look at earlier moves share the game screen's regions (bars, board, strip, row), as they share `GameScreen.qml`. Recommendation: confirm in task 1.1 when `game-screen-players` is built; if the viewer has its own layout, its board stays as large as the table allows (1404 - 148 header - 152 row - strip).
2. **A smaller header for the menus.** The menus have room, so a 148 px header there is needed only for sameness. Recommendation: keep it the same height everywhere, as the board member asked.
