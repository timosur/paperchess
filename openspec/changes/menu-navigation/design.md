## Context

Observed in the repository at `origin/main` (50b596a, 2027-01-01):

- The backend's `Screen` enum has 14 values, sent as `screen` in the state message: `menu`, `recent`, `offline`, `review`, `marks`, `openings`, `opening`, `puzzles`, `localPuzzle`, `lichessMenu`, `signIn`, `seek`, `game`, `export`. The frontend (`Main.qml`) stacks one component per screen and shows the one the state names; an unknown name shows the menu.
- Each screen draws its own exit button, with its own label, place and size, and sends its own command (`menu`, `recent`, `marksClose`, `exportBack`, `puzzleBack`, `openings`, `lichessBack`, `signInCancel`, `seekBack`, `done`, `look` with `to: close`). The backend has a gate per screen that lets only that screen's commands through (`controller.rs`, around line 579–660).
- `MenuScreen.qml` (368 lines) places every button at a fixed y from 60 to 1856. `Export` sits beside `Recent games` (x 72–972 and 992–1332, y 410).
- Two screens are reachable from more than one place and already remember it: `Export` (`export.from`: menu, game, viewer or puzzle) and `SignIn` (`sign_in_from_game`, `sign_in_from_seek`).
- `Back` already exists as a label with two other meanings: one step earlier in the archive viewer (`Texts.stepBack`), the opening detail (`openingStepBack`) and the look at earlier moves; and "leave" in `Puzzles` and the puzzle (`puzzlesBack`), export (`exportBack`) and seek (`seekBack`).
- `game-screen-players` (open, being built) lays the game screen out as status 130, bar 96, board 1296, bar 96, strip 104, buttons 150 = 1872 px, with no spare pixel (so a header needs a new layout: decision 2), and gives `ScreenButton` an `icon` and the repository `scripts/make-art.pl`. `lichess-play` (merged, not archived) has a Lichess game screen with the same bottom row at y 1722 and forbids leaving a running game.

Constraints from `AGENTS.md` that this change keeps: a saved game is never lost; the frontend holds no rules and state from the backend is untrusted; no engine in a Lichess game; the game works fully by touch; e-ink redraws stay small; what only the tablet shows is a manual check.

## Goals / Non-Goals

**Goals:** a start menu that has room for more features; one Back button that the user finds without looking; a Back rule that is one table, tested for every screen.

**Non-Goals:** see `proposal.md` (no code, no Home button, no history list, no change to what the screens do).

## Inventory of screens

"Today" is the code at `origin/main`; positions are x, y and width × height in px. "After" is this change. `Home` is the start menu of today, reduced to three groups (decision 1).

| # | Screen (`screen` value) | Reached from | Left today by | Today it returns to | After: Back returns to |
|---|---|---|---|---|---|
| 1 | Home (`menu`) | app start; every Back chain | nothing (AppLoad closes the app) | — | no Back button |
| 2 | Play (`play`, new) | Home | — | — | Home |
| 2a | New game (`setup`, new; the command `newGame` that starts a game is unchanged): the choice Stockfish or Lichess | `New game` on Play | — | — | Play |
| 3 | Practice (`practice`, new) | Home | — | — | Home |
| 4 | Games (`games`, new) | Home | — | — | Home |
| 5 | Game against Stockfish (`offline`) | `Continue`, `Look at the last game`, `Start`, `Rematch` (all on Play after this change) | `Menu` in the button row, width 1404 / 5–7 × 150, left; command `menu` | menu | Play |
| 5a | … game-over panel (over screen 5) | the game ends while screen 5 is shown | `Menu` in the panel, 220 × 140, right of `Look at the board`; command `menu` | menu | Play (Back in the button row; the panel's `Menu` goes) |
| 5b | … look at earlier moves (mode of screen 5) | `Moves` | `Close`, first of six buttons, 234 × 150; `look` `to: close` | the running game | the running game (screen 5) |
| 5c | … `Start a new game?` and `Resign this game?` dialogs | `Start`, `Resign` | `Cancel` of the dialog, a choice of the dialog | the screen below | unchanged: a dialog is answered, not left; Back is covered by it |
| 6 | Recent games (`recent`) | `Recent games` on the menu | `Menu`, 72, top (`navTop`), 400 × 150; command `menu` | menu | Games |
| 7 | Archive viewer (`review`) | a row of screen 6 | `Recent games`, first of 7–9 step buttons, 155–200 × 150, row at y 1296+; command `recent` (stops an analysis) | screen 6, same page | Recent games (same page; an analysis is stopped) |
| 7a | … marked move (mode, `mistakesMode`) | `Mistakes` or a row of screen 8 | `Close`, 200 × 150; command `marksClose` | screen 7 | the viewer (screen 7) |
| 8 | Marked moves (`marks`) | `List` in the viewer | `Game`, 72, top, 400 × 150; command `marksClose` | screen 7 | the viewer (screen 7) |
| 9 | Export (`export`) | `Export` on the menu, in the game, in the game-over panel, in the viewer, in a puzzle | `Back`, 24, 1722, 600 × 150; command `exportBack` | where it was opened from (`export.from`) | where it was opened from: Games, the game, the viewer or the puzzle |
| 10 | Openings list (`openings`) | `Openings` on the menu | `Back to menu`, 24, 1722, 600 × 150; command `menu` | menu | Practice |
| 11 | Opening detail (`opening`) | a row of screen 10 | `Back to list`, 24, 1722, 600 × 150; command `openings` | screen 10 | Openings list |
| 12 | Puzzle choices (`puzzles`) | `Puzzles` on the menu | `Back`, 48, 1700, 500 × 100; command `menu` | menu | Practice |
| 13 | Puzzle (`localPuzzle`) | `Start` on screen 12, `Next` | `Back`, 880, 1730, 240 × 100; command `puzzleBack` | screen 12 | Puzzle choices |
| 14 | Lichess menu (`lichessMenu`; gone after this change: its sign-in, `Play a game` and `Sign out` move into the Lichess choice of the New game screen, screen 2a) | `Play on Lichess` on the menu | `Back to menu`, 24, y 530 (signed out) or 730 (signed in), 1356 × 160; command `lichessBack` | menu | New game (2a) |
| 15 | Sign in (`signIn`) | `Sign in to Lichess` (screen 2a), `Sign in again` (screen 2a, screen 16 or a running game) | `Cancel`, 24, 1722, 600 × 150, inactive while the token is exchanged; command `signInCancel` | the Lichess menu, screen 16, or the running game | New game (2a), screen 16, or the running game; inactive while the token is exchanged |
| 16 | Seek, choosing (`seek`) | `Find a game` (screen 2a; `Play a game` on the old Lichess menu) | `Back`, 24, 1722, 600 × 150, only where no request was sent (`info.back`); command `seekBack` | screen 14 | New game (2a) |
| 16a | Seek, waiting | a seek request is open | `Cancel seek`, 24, 600, 1356 × 150; command `seekCancel` (an action, not navigation) | the choices of screen 16 | `Cancel seek` stays; Back is inactive |
| 17 | Lichess game, running (`game`) | a match from screen 16, or a resume at start | none on purpose: `Resign`, `Abort`, `Offer draw` end the game; `lichess-play` decision 10 blocks leaving | — | Back inactive |
| 17a | Lichess game, over or not playable or lock ended | the game ends | `Done`, 24, 1722, 1356 × 150; command `done` | screen 14 | New game (2a) |
| 17b | … `Resign` / `Abort` question in place | `Resign`, `Abort` | `No`, 708, 1722, 672 × 150 (a choice, not navigation) | screen 17 | unchanged |

Other exits that are not navigation and stay: `Cancel` in the two dialogs of offline play, `Cancel` in the unsaved-game dialog (`keepFailed`), `Cancel seek`, `No` in the Lichess question, `Stop` of an analysis.

Reading the table: the exits today are many controls with ten different labels (`Menu`, `Back to menu`, `Back to list`, `Back`, `Close`, `Game`, `Recent games`, `Cancel`, `Done`, and the game-over `Menu`) in at least six different places. Five of them are bottom left at x 24, y 1722; the others are at the top, in a row or in the middle. This change replaces all of them by the Back button in the header (decision 2).

## Decisions

### 1. Menu structure: a home screen and three sub-screens

All menu screens have the header of decision 2 (y 0–148) and their content below it. The home screen has three group buttons and nothing else that moves:

```text
y    0– 148  header: title `Paperchess` (no Back button)
y  156– 226  notice line (the save, the archive and the board notices of today, same texts), 70 px
y  250– 550  Play      1260 × 300 at x 72: icon left, `Play` 56 px, one line below (32 px):
                        the saved game as `Continue` gives it today (`Stockfish · 1800 · You play White · Move 14`),
                        the result of a finished game, or `New game`
y  590– 890  Practice  1260 × 300: `Practice`, and the puzzle progress line (`312 puzzles · 41 solved`, or `Not tried yet`)
y  930–1230  Games     1260 × 300: `Games`, and `18 games` (`Recent games could not be read.` when that is so)
y 1230–1872  free: room for a fourth group
```

**Play** (`Continue`, `New game` and the board choice; the rest of today's menu moved to `New game`):

```text
y    0– 148  header: `Play`, Back
y  156– 226  notice line (board and keep-failed notices)
y  240– 440  Continue / Look at the last game, 1260 × 200; the slot stays empty when there is no game
y  460– 660  New game, 1260 × 200: `New game` and the line `Stockfish or Lichess`
y  710– 760  `Play on`
y  770– 910  Screen | Chessnut Air, 620 × 140 each (Chessnut Air only where the USB role file exists)
y  910–1872  free (room for more)
```

**New game** (`setup`; the command `newGame` that starts a game is unchanged). **Lichess belongs inside `New game`; there is no `Play on Lichess` on the home screen or on Play.** The screen has one choice, the opponent, and a panel under it:

```text
y    0– 148  header: `New game`, Back
y  156– 226  notice line
y  236– 376  opponent: Stockfish | Lichess, 620 × 140 at x 72 and x 712, the chosen one white on black
y  416–1076  the panel of the chosen opponent (same area for both, so nothing moves when the choice changes):

  Stockfish panel                                      Lichess panel
  y  416 `Colour`;  y 476–616 White|Black|Random       y 416–516 the account line: `Signed in as <name>`,
  y  646 `Strength`; y 706–846 six strengths, 200×140      `Not signed in. Needs Wi-Fi.` or `Your sign-in has expired.`
  y  856 the Elo note                                  y 536–696 the one action, 1260 × 160: `Sign in to Lichess`,
  y  916–1076 Start, 1260 × 160                            `Sign in again` or `Find a game`
                                                       y 716–816 a note: `Nothing is sent until you sign in.`
                                                           (signed out) or the reason `Find a game` is inactive
                                                       y 836–956 `Sign out`, 1260 × 120 (inactive unless signed in
                                                           and no seek or game is open; the rule of `lichess-play`)
y 1076–1872  free
```


How the two show up and what they do:

- **Stockfish** is chosen when the screen opens (and `Colour` and `Strength` are preselected as today). `Start` begins the game and shows the game screen; with a game in progress the dialog `Start a new game?` asks first, as today. Nothing here touches the network.
- **Lichess** is always visible and tappable, signed in or not, online or not. **Choosing it sends nothing to the network** and changes no file: the panel only shows what the tablet already knows (the stored sign-in and name). The app therefore stays fully offline until the user taps `Sign in to Lichess` (which starts the sign-in of `lichess-auth`, Wi-Fi only) or, when signed in, `Find a game` (the seek screen of `lichess-seek`). Signed in: `Find a game` opens the seek screen as `lichess-play` built it. Signed out: `Find a game` is not shown and `Sign in to Lichess` is in its slot. Expired: `Sign in again`. When the tablet is offline, `Sign in to Lichess` opens the sign-in screen, which says so with its existing error text and `Try again`; the user is never blocked from the rest of the app. The panel says `Needs Wi-Fi.` in the account line while signed out, so the user knows before tapping. (The tablet cannot know whether Wi-Fi is on without trying, and trying would send something; so the note is a fixed text, not a test.)
- **The name** `Signed in as <name>` is the one `lichess-auth` stores. Fetching a name that is not yet known is the request `lichess-play` already makes when its menu opens; here it is made when the user chooses Lichess while signed in, never before, so an app that was never signed in stays silent.
- **`Sign out` and the account** live only in this panel. The old Lichess menu is removed (screen 14). `Sign out` keeps its rule: inactive while a seek or a game is open (those screens do not show New game anyway). It shows no question, as today.
- **A running Lichess game is continued where it is today**: at the start of the app a running game is resumed straight into the game screen (`lichess-play` decision 9), and Back there is inactive, so the user cannot be in Play or New game while a game runs. `Continue` on Play therefore stays the offline game. If the board member chooses to allow leaving a running game (board decision 5, option a), `Continue` would name it (`Lichess · <opponent> · Your move`) and `New game` would be inactive until it ends (board decision 8).
- The engine rule is unchanged: choosing Lichess on this screen does **not** stop the engine; entering the seek screen does (`lichess-play` decision 10).


**Practice**: `Puzzles` (1260 × 200 at y 240, with its progress or its `Puzzles are not available while a Lichess game is open.` line) and `Openings` (1260 × 200 at y 460). **Games**: `Recent games` (y 240, 1260 × 200, with the count line) and `Export` (y 460, 1260 × 200; inactive when there is no game to export, as `Export` is hidden today, so the slot does not move).

Why sub-screens and not sections: the new-game choices (colour, six strengths, Elo note, Start) need 660 px of the 1872 and, with the header, the old menu screen would be over full; sections would keep today's crowding, and a collapsed section needs a tap to open and a redraw of everything below it. Sub-screens cost one tap more and one more full-screen refresh, which every change of screen already has. The saved game is named on the home screen, so the user sees it without the extra tap. Slots are fixed: a button that cannot be used (no game, no USB role file, not signed in) is drawn inactive or its slot stays empty, as in the menu today (`start-menu`: "no part moves between the two").

Every button on Play, Practice and Games is at least 1260 × 200 (board choice 620 × 140) and every group button 300 px high; the touch rule (≥ 120 × 100) holds.

The word "the menu" in the main `start-menu` spec means the home screen, except for `Continue`, `Screen` / `Chessnut Air`, which are on Play, and the new-game choices, `Start` and everything about Lichess, which are on New game. The delta says so in one requirement instead of rewriting every scenario.


### 2. One header with one Back button (board decision: top left)

One component `Header.qml` with the Back button inside it, **one instance of each in `Main.qml`** above all screens, not one per screen. So neither can differ between screens.

| Property | Value |
|---|---|
| Header | x 0, y 0, 1404 × 148, white, a 3 px black line at y 145–148 (the bottom edge), the same on every screen including Home |
| Back | x 24, y 4, **200 × 140** (touch target ≥ 140 in both directions), inside the header |
| Look of Back | `ScreenButton` of `game-screen-players`: black 3 px outline, the icon `back` (an arrow to the left, 56 × 56, strokes ≥ 4 px, drawn by `scripts/make-art.pl`) at y 12, the label `Back` below (34 px) |
| Label | always `Back`, never a screen-specific text |
| Title slot | x 248, y 0, 1132 × 144: the screen's title (56 px, one line, elided), or on the game screens the status and notice lines (below) |
| States of Back | `none` (not drawn; only on Home), `active`, `inactive` (grey, a tap sends nothing) |
| Source | the state field `back` (decision 5) |

**Home has the header and no Back button.** Its slot x 24–224 stays empty and the title `Paperchess` starts at x 248 like every other title. An inactive Back on Home was considered and rejected: a grey `Back` says "there is somewhere to go", and a user who taps it learns nothing. An empty slot moves nothing, because nothing else ever sits in it.

**The title.** Every screen puts its title in the title slot: `Paperchess`, `Play`, `New game`, `Practice`, `Games`, `Recent games`, `Marked moves`, `Export`, `Openings`, an opening's name (56 px) with its ECO line under it (34 px), `Puzzles`. The screen's own title element (for example `recentTitle`, `exportTitle`, `openingName`) goes. The screens of a game (game, viewer, Lichess game, puzzle) have no title: their status line (48 px, shrinking to 34) and notice line (28 px, italic) sit in the title slot at y 6–92 and y 96–140. They were 86 + 44 px at the top of the screen before, so the header costs those screens only 18 px.

**Width of the status line shrinks from 1404 to 1132 px** (x 248–1380). The longest texts (`game-screen`: mismatch text with eight squares, two notices, 40-character names) are tested again at this width (task 3.3); if one does not fit, it shrinks to the 34 px minimum and is then elided, as today.

**Why a header at the top left, and what it costs.** The board member decided: Back is top left, where users look for it, and the header makes the place the same on every screen. The cost is 148 px of vertical space on every screen; the table below shows where it is paid.

**Every screen makes room.** x 0–1404 × y 0–148 belongs to the header and nothing else of any screen is drawn there. The bottom-left exits (`Back to menu`, `Back to list`, `Back`, `Cancel`, `Done`, at x 24, y 1722) and the top rows of Recent games and the marked moves (`Menu`, `Game`) are removed (decision 6).

**Vertical layout of each crowded screen** (1404×1872; all y and heights in px):

| Screen | Before (today / after `game-screen-players`) | After this change |
|---|---|---|
| Game against Stockfish | today: header 176, board **1404** (squares 175), buttons 150, move list 142. `game-screen-players`: status 130, bar 96, board **1296** (162), bar 96, strip 104, buttons 150 = 1872 | header 148 (holds the status and notice), top bar 96 (y 148–244), board **1280** (squares **160**, x 62, y 244–1524), bottom bar 96 (1524–1620), strip 100 (1620–1720, the move list), buttons 152 (1720–1872). Sum 148 + 96 + 1280 + 96 + 100 + 152 = 1872 |
| Look at earlier moves, archive viewer, marked move (modes of the game screen; verified: they share `GameScreen.qml` and its regions) | today: board 1404; the viewer row 7–9 buttons of 155–200 px | as the game: header 148, bars 96, board 1280, strip 100, row 152. Buttons beside no Back, so the row shares 1356 px: look 5 × 261, viewer 5–8 buttons 261–159 (`Start`, `Previous`, `Next`, `End`, `Flip board`, and up to `Mistakes`, `Analyse` / `Stop`, `Export`), marked move 6 × 216 |
| Lichess game | `lichess-play`: status 130, bar 96, board 1296, bar 96, info strip 104, buttons 150 | the same regions as the game: header 148, bar 96, board 1280, bar 96, strip 100, buttons 152. The draw-offer row replaces the strip (y 1620–1720); `Resign` / `Abort`, `Offer draw`, `Flip board`, `Connect board` share 1356 px: 3 × 444 or 4 × 330; the in-place question `Yes` / `No` 672 each at y 1720 |
| Puzzle | status 130, board **1404**, row 150 (four buttons), then the info line (y 1696, 84), the counts (y 1784, 60), `Export` (1140, 1730) and `Back` | header 148 (status in it), board **1384** (squares 173, x 10, y 148–1532), row 150 (1532–1682, four buttons of 351), info line y 1692 (84), counts y 1780 (60), `Export` at x 1140, y 1722, 240 × 100. `Back` is gone. Band 1682–1872 as before (190) |
| Seek | status 130, title 100, line 50, choices 120, controls from y 450, `Cancel seek` y 600, `Back` y 1722 | header 148 (status in it); title y 148 and everything under it +18 px (line 248, choices 308, controls 468 + 170 × n, `Cancel seek` y 618); `Back` at the bottom goes |
| Recent games, marked moves | title y 20, page line 112, 8 rows of 150 from y 176, pager row at y 1400 (`Menu`, `Newer`, `Older`), notice | title in the header; page line y 156–206; 8 rows of 150 from y 216 (to 1416); pager row y 1440 with `Newer` and `Older` 672 × 150 each; notice y 1610 |
| Opening detail | name 10–100, subtitle 100–150, board 1080 at y 160, line y 1250, steps y 1350, idea 1510–1712, `Back to list` 1722 | name and ECO line in the header; the board stays 1080 at y 160 (it starts 12 px below the header); nothing below moves; `Back to list` goes |
| Openings list | title y 40, sides y 150, list from y 310 (14 rows of 100, to 1710), `Back to menu` y 1722 | title in the header; sides y 164–304; list from y 324 (to 1724) |
| Puzzle choices | title y 20, source 140 … `Start` 1060, notice 1220 | title in the header; everything under it +20 px (source heading y 160, `Start` y 1080, notice y 1240) |
| Export | title 40, subject 140, choices 240–790, result area 830–1650, `Back` 1722 | title in the header; subject y 160; the rest unchanged; `Back` goes |
| Sign-in | status 130, title 100, steps 230–368, note 380, QR 520, Wi-Fi 1120–1254, hint 1440–1620, `Cancel` and `Try again` y 1722 | status in the header; everything under it +18 px; `Try again` alone at x 24, y 1722, 1356 × 150; `Cancel` goes |

**The board is as large as it can be with the move list and both bars kept.** On the game screen it shrinks from today's 1404 px to 1296 px (`game-screen-players`) to **1280 px** with this change: −16 px (−1.2 %) against `game-screen-players`, squares 162 → 160 px. It cannot grow further without losing a region: board 1296 would need 16 px more, which the header (+18 over the status area it absorbs) does not leave; dropping the strip (100 px) would give 1376 px but loses the move list, which `game-screen-players` keeps. The pieces (140 px pictures for 162 px squares) stay as they are; the 10 px selection frame still fits a 160 px square (task 3.3 checks). The puzzle board shrinks from 1404 to 1384 px (−20, squares 175 → 173).

**The rest of each screen makes room.** Rows of buttons now use the whole 1356 px width, as they did before the Back slot was planned.

### 2a. Why the header stays 148 px

Touch: Back 200 × 140 is above the 140 px target the board member asked for. Height: 148 = the 130 px status area of the game plus 18 px, so the game loses as little as possible; a header of 140 (Back 132 tall) would break the 140 px target; one of 160 would shrink the board to 1272 (squares 159) for no gain. The 3 px line under the header keeps the game's status text from looking like part of the board.

### 3. Back rule: an explicit parent per screen, not a stack

**Decision: each screen has one named parent, in one function `Controller::parent_of(screen) -> Option<Screen>`; two screens look their parent up from where they were opened.** Not a history stack.

Why: (a) the tree is shallow (Home > Play > New game > Seek > Game is the deepest, five screens) and every screen has one natural parent; (b) a stack grows with loops (viewer → export → back → export …) and has to be kept consistent with screens the backend itself closes (a game ends, a token expires, the lock ends, the app restarts); a parent table cannot drift; (c) after a restart the app shows the home screen or the resumed Lichess game, so there is no stack to restore; (d) the table is testable as data: every screen's chain ends in Home within 6 steps, without a loop.

| Screen | Parent |
|---|---|
| Home | none |
| Play, Practice, Games | Home |
| New game | Play |
| Game against Stockfish | Play |
| Recent games | Games |
| Archive viewer | Recent games |
| Marked moves | Archive viewer |
| Openings list | Practice |
| Opening detail | Openings list |
| Puzzle choices | Practice |
| Puzzle | Puzzle choices |
| Seek | New game |
| Lichess game | New game (only once over) |
| Export | `export.from`: Games, the game, the viewer or the puzzle; Games if unknown |
| Sign in | the screen it was opened from: New game, Seek, or the resumed Lichess game |

**The game's parent is always Play**, not Home: `Continue`, `Look at the last game`, `Start` and `Rematch` are all on Play, and there is no other way into the game. That is why board decision 2 recommends no `Continue` on Home. Going from the game through `Export` and back returns to the game (`export.from`), as today.

**Modes before screens.** Some screens have an inner mode that Back leaves first; the parent is used only when no mode is open:

1. the look at earlier moves (game, `look` mode) → the running game;
2. a marked move in the viewer → the viewer;
3. a running analysis in the viewer → stopped as with `Stop` (`game-analysis`), then the viewer's parent;
4. an open dialog or the promotion picker is modal: it covers Back and must be answered. If the promotion picker is open when Back is sent (a board move races the tap), the game — with the pending promotion correction — is kept as it is and saved, exactly as `back` from the game screen does (verified in `back()`: the screen changes, the game does not).

### 4. Special cases

**Game against Stockfish.** Back shows Play without a question. The game is unchanged and already saved (`saved-game`: saved after every move); a pending reply of Stockfish is still played and saved while Play is open; a connected board stays connected. This is what `Menu` does today. `Take back` and `Resign` keep their dialogs; Back never asks.

**Game-over panel.** The panel covers the board only. Back is visible below it and leads to Play, where `Look at the last game` names the result. The panel's own `Menu` button is removed; it keeps `Rematch`, `Look at the board` and, where there is something to export, `Export`. `Export` from the panel returns to the game and the panel is shown again on return (verified in `GameScreen.qml`: `panelWasOpen`).

**Export.** Opened from Games, the game, the game-over panel, the viewer or a puzzle. Back returns to that screen exactly as it was (the game, the viewer's ply and the puzzle are untouched, as `export_back` does today). An export that is running when Back is tapped: the export is a short local file write, as today, and is finished before the next command is read (no change).

**Lichess: a running game.** Back is drawn in its place and inactive while a seek request or a game is open and its lock has not ended; the backend also ignores `back` then (tested). Reasons: `lichess-play` decision 10 blocks leaving so that the offline game cannot be used as an engine next to an open game and so that nobody leaves by accident; a user who leaves a game on Lichess loses on time. The ways out are in the screen and named: `Resign`, `Abort`, `Offer draw`, `Cancel seek`. When the game is over, cannot be played by the app (`Unsupported`) or its lock has ended, Back becomes active and leads to New game, with Lichess chosen; `Done` goes because Back does the same (`play_done`). board decision 5 offers the alternatives.

**Seek.** Choosing (no request sent): Back → New game, with Lichess still chosen. Waiting for a match: `Cancel seek` is an action with its own label and stays; Back is inactive.

**Sign in.** Back is `Cancel` under its new name: it closes the listener and returns to where sign-in was opened from; inactive while the token is exchanged; `Try again` stays.

**Archive and analysis.** Back in the viewer stops a running analysis at once and keeps what is done (`game-analysis`), then shows Recent games on the page the game was on.

### 5. One command `back`, one state field

The frontend sends `{ "cmd": "back" }` from the Back button and from nowhere else. The backend's handler `back()`:

1. if the screen is Home, or `back` is `inactive` → nothing, and a line on stderr;
2. if a mode is open (decision 3) → leave the mode;
3. else call the existing handler of the screen (`leave_seek`, `sign_in_cancel`, `export_back`, `puzzle_back`, `play_done`, `leave_review`, `marks` close …), then set the screen to `parent_of(screen)`.

The handlers stay as functions and keep their own tests; the wire commands `menu`, `recent` (as an exit), `marksClose`, `exportBack`, `puzzleBack`, `lichessBack`, `seekBack`, `signInCancel`, `done` and `look {to: close}` are removed from the protocol, so no screen can have its own exit. `marksClose` is also sent from `Mistakes` closing in the viewer; that is `back` there. `recent`, `openings`, `setup` (Play → New game), `lichess` (choosing Lichess on New game), `puzzles`, `signIn`, `play`, `exportOpen` and `look {to: back}` remain as commands that go **down** the tree. The per-screen command gates in `controller.rs` (line 579–660) each add `back`.

State message, one new field, always present:

```json
"back": "none" | "active" | "inactive"
```

`State.js` accepts these three; for any other value the screen is treated as `active` unless the screen is Home or unknown, so the user is never stuck by a damaged message. The backend computes it from the screen and the modes (table in decision 3; Lichess rule in decision 4). The frontend holds no tree and no rule.

Testability: a Rust table test `back_leads_to_the_parent` walks every `Screen` and asserts the parent, that `back` from a screen gives `parent_of(screen)` (or the mode), and that the chain from every screen reaches Home in at most 6 steps. One test per special case (engine off and Lichess lock kept after Back, saved game file byte-identical after Back from the game, export's origin, sign-in's origin, an analysis stopped).

### 6. Screen-specific exit buttons: replaced, not kept

Replaced by Back (their controls and objects are deleted; tests for them are rewritten): `Menu` (game, Recent games, game-over panel), `Back to menu` (openings, Lichess menu), `Back to list`, `Close` (look, marked move), `Game` (marked list), `Recent games` (viewer), `Cancel` (sign-in), `Done`, the `Back` of export, seek, puzzle choices and puzzle.

Kept, because they are actions and not navigation: `Cancel seek`, `Resign`, `Abort`, the dialogs' `Cancel`, `No`, `Stop`, and the game-over panel's `Rematch`, `Look at the board`, `Export`.

Keeping `Menu` on the game as a second way was considered: two buttons with the same effect would break "one button", so no.

### 7. The step buttons are renamed

In the archive viewer, the opening detail and the look at earlier moves, `Back` / `Forward` become `Previous` / `Next`, with the arrows `previous` and `next`. `Start` and `End` stay. Otherwise the same word would mean "one move earlier" and "leave" on the same screen. `game-archive`, `opening-library` and `game-screen` (look at earlier moves) are modified for this. The puzzle's `Next` (next puzzle) is a different screen and keeps its label. `Texts.stepBack`, `Texts.openingStepBack` become `Previous`.

### 8. Refresh on e-ink

- A change of screen is a full-screen refresh, as today. Going down or up the tree adds no extra refresh. Home, Play, Practice and Games are plain screens with no animation.
- The Back button is one item of its own. When `back` changes between `active` and `inactive` (the Lichess game ends, sign-in finishes the exchange) only its 200 × 140 rectangle is marked, not the screen. A screen change between two screens that both show Back draws Back again with the rest, as every item.
- A tap on a group button or on Back redraws nothing by itself; the new screen does (no transition).
- Ghosting of the icon `back` at the same place on every screen is a manual check; because the button is in the same place, a full refresh on navigation leaves no stale copy.

### 9. Empty, waiting and error states

- **Before the first state:** Home with its buttons inactive and no Back, as `start-menu` says now.
- **Unknown `screen`:** Home, without Back.
- **`back` missing or wrong type** on a known screen other than Home: drawn active (decision 5).
- **The backend ignores `back`** where it does not apply (Home, an inactive Back, a hostile or stale command): no change, no panic, a line on stderr. A second `back` arriving before the state of the first is handled on the new screen: two quick taps on Back go up two levels at most, and Home stops it.
- **The engine crashes, the board is unplugged, the saved game is damaged, the archive is unreadable, the network is lost:** Back works as without it; none of these blocks a way out except a running Lichess game (decision 4), which has `Resign`, `Abort`, `Cancel seek` or the end of the game, and the lock limit.
- **The app is closed or the tablet sleeps on any screen:** as today; the next start shows Home (or the resumed Lichess game). No screen is restored except a resumed Lichess game, whose Back is inactive until it ends.
- **A Lichess token that expires in a running game:** the game screen's `Sign in again` opens sign-in; its Back returns to the running game (inactive there, as before).

### 10. Other open changes

This change modifies only `openspec/specs/` capabilities. The screens of `export`, `lichess-auth`, `lichess-seek` and `lichess-game` exist in main specs only after `pdf-export` and `lichess-play` are archived; their exit scenarios are therefore in the new capability `navigation`, which does not depend on them. What each other change owns:

| Change | What clashes | Resolution |
|---|---|---|
| `game-screen-players` | the whole vertical layout of the game screen (status 130, bar 96, board 1296, bar 96, strip 104, buttons 150 = 1872) and the button row (`Menu` is the first of four to six buttons of 330/265/216 px); `ScreenButton.icon`; `scripts/make-art.pl` | this change is built after it and re-lays the screen out (decision 2: header 148 holding the status and notice lines, board 1280, strip 100, buttons 152); `Menu` is removed from the row, so the row has three to five buttons of 444/330/261 px. If `game-screen-players` is built with `Menu` in its row, task 3.2 removes it. `back` is one more icon in `make-art.pl` |
| `lichess-play` | its Lichess menu (sign-in, `Play a game`, `Sign out`), `Done`, `Back`, `Back to menu` and the rule "Leaving is blocked" | the rule is kept; the exits are renamed; the Lichess menu goes and its three buttons move to the Lichess panel of New game (decision 1); its delta specs name `Done` and `Back to menu`, so archiving it first is needed and task 1.1 re-reads them |
| `pdf-export` | `Export` on the menu and `exportBack` | `Export` moves to Games; the screen's `Back` becomes the shared one |
| `rmfakecloud-upload` | the export screen's result area and a setup screen, if any | if it adds a screen, it gets a parent (Export) and Back; task 1.1 checks |

None of those files is edited here.

### 11. Games will hold Lichess games too

A separate change, `lichess-game-archive`, will keep and analyse Lichess games locally. Nothing here may contradict it, so the Games group is written without a word about the opponent: `Recent games` is "the games the app keeps", its count line says `18 games`, `Export` exports "the game" of the screen, and the viewer, the marked moves and the analysis are reached and left the same way whatever the game was (Recent games → viewer → marks; Back rules unchanged). This change does not decide how such a row is named, whether Lichess games share the 50-game list, or whether `Analyse` works on them; those are `lichess-game-archive`'s. If it archives a Lichess game only after the game is over, the parent of the Lichess game (New game) is not affected: the user reaches the archived game through Games, not through the Lichess screens.

## Risks / Trade-offs

- **More taps to start a game** (`Play`, `New game`, `Start`; three instead of one). Mitigation: the home screen names the saved game, `Continue` is one tap less, the choices are preselected, and `Rematch` on the game-over panel is one tap.
- **The header costs 148 px on every screen.** Mitigation: the game screens put their status and notice lines into it, so they lose only 18 px and the board 16 px (1296 → 1280); the table in decision 2 gives the numbers for each crowded screen and the layout tests check them (task 3.3). The status line is 19 % narrower (1132 px); tested with the longest texts.
- **An inactive Back in a Lichess game may look like a fault.** Mitigation: the status and the game's own buttons say how to end the game; a manual check (task 9.3). If it confuses, option (a) of board decision 5 is the next step.
- **Removing wire commands** breaks any test or tool that uses them (`tst_*.qml`, `backend/tests`, QA scripts of earlier changes). Mitigation: task 3.4 lists them by `grep`; an old command is ignored with a line on stderr, never a panic.
- **Renaming `Back` / `Forward`** changes text in three specs and many tests. Mitigation: one task (5.1) with the grep; labels are constants in `Texts.js`.
- **The viewer row** has up to eight buttons of 159 px. Mitigation: tested with the longest labels; the 120 px rule holds; touch on the tablet is a manual check. **A thumb at the top left** is far from the buttons at the bottom; the user moves a hand between the board and Back. A manual check (task 9.2).
