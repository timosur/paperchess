## Why

The start menu has one button per feature: `Continue`, `Recent games`, `Export`, `Screen` / `Chessnut Air`, the colour and strength choices, `Start`, `Openings`, `Puzzles` and `Play on Lichess`. It fills all 1872 px. `Export` had to be squeezed in beside `Recent games` (900 + 340 px) because no slot was free, and the next feature has nowhere to go.

The way back is different on every screen. Today the exits are `Menu`, `Back to menu`, `Back to list`, `Back`, `Close`, `Game`, `Recent games`, `Cancel` and `Done`. They sit at the top (Recent games, marked moves), at the bottom left (600 × 150), at y 1700 or 1730 (puzzles, 100 px high), in a row of buttons (game, viewer), or at a height that depends on whether the user is signed in. A user who wants to go back has to look for the button every time. `Back` also already means "one step earlier" in the archive viewer and the opening detail, and "leave" in the puzzle screens.

## What Changes

- **A grouped start menu.** The menu becomes a home screen with three group buttons and three sub-screens: `Play` (`Continue` / `Look at the last game`, `New game`, `Screen` / `Chessnut Air`), with Lichess inside `New game` (no `Play on Lichess` entry), `Practice` (`Puzzles`, `Openings`) and `Games` (`Recent games`, `Export`). Every screen has fixed slots: a button that cannot be used is drawn inactive in its place, and nothing moves.
- **Lichess is a choice inside `New game`.** The `New game` screen offers `Stockfish` (colour, the strengths, `Start`) or `Lichess` (the account line, `Sign in to Lichess` or `Find a game`, `Sign out`). The separate Lichess menu goes. Choosing Lichess sends nothing; the app stays offline until the user signs in or finds a game.
- **One Back button.** A shared component `BackButton.qml` at the same place on every screen except the home screen: bottom left, x 24, y 1722, 200 × 150 px, arrow icon above the label `Back`. It replaces every exit button: `Menu`, `Back to menu`, `Back to list`, `Close`, `Recent games` (in the viewer), `Cancel` (sign-in), `Done`, `Export`'s and the puzzles' own `Back`.
- **One rule for where Back goes.** Every screen has one named parent, kept in one table in the backend; the frontend sends one command `back`. The parent is where the screen is reached from in the menu tree. The two screens that are reachable from several places (export, sign-in) remember where they were opened from, as they do today.
- **A running Lichess game cannot be left by Back.** While a game or a seek request is open, `Back` is in its place but inactive (grey). It becomes active when the game is over and leads to `New game` with Lichess chosen (`Done` goes). This keeps the Lichess rules of `lichess-play` (no leaving by accident, no engine while a game is open).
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
- `game-screen`: the button row starts with the Back slot; the game-over panel has no `Menu`.
- `game-archive`: the viewer's leave button is `Back`; the step buttons are `Previous` / `Next`.
- `opening-library`: the list and the detail are reached from `Practice` and left with `Back`; step buttons renamed.
- `local-puzzles`: the puzzle screens are reached from `Practice`.
- `game-analysis`: leaving the viewer is `Back`.

Capabilities that exist only in other open changes (`export`, `lichess-auth`, `lichess-seek`, `lichess-game` and the `start-menu` and `game-screen` deltas of `pdf-export` and `lichess-play`) are covered by scenarios in `navigation`, so this change does not depend on their archive order. See `design.md` decision 10.

## Impact

- Backend: `controller.rs` (a `Screen` parent table `parent()`, the command `back`, screens `Play`, `Practice`, `Games`, the state field `back`), `controller/export.rs`, `controller/seek.rs`, `controller/play.rs`, `controller/analysis.rs` (their exit handlers are called by `back` and stop being commands of the frontend).
- Frontend: new `BackButton.qml`; `MenuScreen.qml` split into `HomeScreen`, `PlayScreen`, `PracticeScreen`, `GamesScreen`; every screen loses its own exit button; `Main.qml`, `State.js`, `Texts.js`, `GameScreen.qml`, `GameOverPanel.qml`.
- Pictures: the icons `back`, `play`, `practice`, `games`, `previous`, `next`, drawn by `scripts/make-art.pl` (introduced by `game-screen-players`).
- Tests: a Rust table test over all screens, QML tests per screen; `README.md`.

## Order relative to other changes

Implement this change **last**: after `game-screen-players` (it brings `ScreenButton` icons, `scripts/make-art.pl` and the button row), after the archive of `lichess-play` and `pdf-export`, and after `rmfakecloud-upload` (it adds one more result area to the export screen, which this change does not touch). Task 1.1 reconciles the specs once these are archived.

## Open questions

Each has a recommendation; none blocks planning.

1. **Sub-screens or sections?** Recommendation: sub-screens. The current menu already uses all 1872 px, and the new-game choices alone need about 900 px. Sections on one screen would make the home screen as crowded as today. The cost is one more tap (`Play`, then `Start`); `Play` shows the saved game in its label, so the user sees what is there before opening it.
2. **Where is `Continue`?** The request groups it under `Play`. Recommendation: only on `Play`, so that the parent of the game screen is always `Play` and Back is predictable. Option: also a `Continue` shortcut on the home screen; then the game's parent would depend on how it was opened, which the one-parent rule forbids.
3. **Groups.** Recommendation: `Play` (`Continue`, `New game` with Stockfish or Lichess), `Practice` (`Puzzles`, `Openings`), `Games` (`Recent games`, `Export`). `Export` on `Games` exports the saved game, as today. Option: `Lichess` as a fourth group on the home screen. Not recommended: the board member wants Lichess inside `New game`, and it is a way to start a game.
4. **Where is Back?** Recommendation: bottom left (x 24, y 1722, 200 × 150). Reasons: five screens already have their exit there; the game screen has no spare pixel for a header (the layout of `game-screen-players` adds up to 1872 exactly); it is where the thumb of a hand that holds the tablet at the lower left edge rests. Option: top left in a header bar, which costs 100–130 px on every screen and would shrink the board to about 1170 px. A decision for the person who holds the tablet.
5. **Back in a running Lichess game.** Recommendation: inactive (grey, in its place) until the game ends; `Resign` / `Abort` / `Offer draw` are the ways out, as `lichess-play` decides. Options: (a) Back asks `Leave the game? It goes on and your clock runs.` and shows Play with the game still running; this needs Play to work beside a running game (`Continue` names it, `New game` is inactive), changes `lichess-play`'s rule "Leaving is blocked" and the engine-off rule, and a user who taps `Continue` needs a way back (Open question 8); (b) Back resigns after a confirmation: not recommended, because Back would lose a game.
6. **Rename the step buttons?** Recommendation: yes, `Previous` / `Next` with arrow icons, so that `Back` means one thing. Option: keep `Back` / `Forward` and call the new button `Leave`; but the request asks for the label `Back`.
7. **Back during a seek request.** While `Cancel seek` is shown (a request is open), Back is inactive and `Cancel seek` stays as an action with its own label. Recommendation: keep it, because cancelling ends a request on a server and is not navigation. Option: make Back cancel the seek.
8. **Where a running Lichess game is continued.** Today a running game is resumed straight into the game screen at start, and Back there is inactive, so `Continue` never has to name it; it stays the offline game. Recommendation: keep it so. Only if Open question 5 option (a) (leave a running game) is chosen does `Continue` name the Lichess game and `New game` become inactive until it ends.
9. **Back on the game over panel with an unsaved last move** (`The game could not be saved.`). Recommendation: Back still goes to `Play`; the game stays in memory and the notice stays, as the menu does today.
10. **Lichess when signed out or offline.** Recommendation: Lichess is always visible and tappable in `New game`; signed out it leads to sign-in and says `Needs Wi-Fi.`, and choosing it sends nothing. Option: hide Lichess until the user turned it on in a setting; not recommended, because the user would not find it.
