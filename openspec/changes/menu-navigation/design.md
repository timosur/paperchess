## Context

Observed in the repository at `origin/main` (50b596a, 2027-01-01):

- The backend's `Screen` enum has 14 values, sent as `screen` in the state message: `menu`, `recent`, `offline`, `review`, `marks`, `openings`, `opening`, `puzzles`, `localPuzzle`, `lichessMenu`, `signIn`, `seek`, `game`, `export`. The frontend (`Main.qml`) stacks one component per screen and shows the one the state names; an unknown name shows the menu.
- Each screen draws its own exit button, with its own label, place and size, and sends its own command (`menu`, `recent`, `marksClose`, `exportBack`, `puzzleBack`, `openings`, `lichessBack`, `signInCancel`, `seekBack`, `done`, `look` with `to: close`). The backend has a gate per screen that lets only that screen's commands through (`controller.rs`, around line 579–660).
- `MenuScreen.qml` (368 lines) places every button at a fixed y from 60 to 1856. `Export` sits beside `Recent games` (x 72–972 and 992–1332, y 410).
- Two screens are reachable from more than one place and already remember it: `Export` (`export.from`: menu, game, viewer or puzzle) and `SignIn` (`sign_in_from_game`, `sign_in_from_seek`).
- `Back` already exists as a label with two other meanings: one step earlier in the archive viewer (`Texts.stepBack`), the opening detail (`openingStepBack`) and the look at earlier moves; and "leave" in `Puzzles` and the puzzle (`puzzlesBack`), export (`exportBack`) and seek (`seekBack`).
- `game-screen-players` (open, being built) lays the game screen out as status 130, bar 96, board 1296, bar 96, strip 104, buttons 150 = 1872 px, with no spare pixel, and gives `ScreenButton` an `icon` and the repository `scripts/make-art.pl`. `lichess-play` (merged, not archived) has a Lichess game screen with the same bottom row at y 1722 and forbids leaving a running game.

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

Reading the table: the exits today are many controls with ten different labels (`Menu`, `Back to menu`, `Back to list`, `Back`, `Close`, `Game`, `Recent games`, `Cancel`, `Done`, and the game-over `Menu`) in at least six different places. Five of them are bottom left at x 24, y 1722, which is the place this change makes the rule.

## Decisions

### 1. Menu structure: a home screen and three sub-screens

The home screen has three group buttons and nothing else that moves:

```text
y   60– 160  notice line (the save, the archive and the board notices of today, same texts), 100 px
y  200– 500  Play      1260 × 300 at x 72: icon left, `Play` 56 px, one line below (32 px):
                        the saved game as `Continue` gives it today (`Stockfish · 1800 · You play White · Move 14`),
                        the result of a finished game, or `New game`
y  540– 840  Practice  1260 × 300: `Practice`, and the puzzle progress line (`312 puzzles · 41 solved`, or `Not tried yet`)
y  880–1180  Games     1260 × 300: `Games`, and `18 games` (`Recent games could not be read.` when that is so)
y 1180–1872  free: room for a fourth group; no Back button on this screen
```

**Play** (`Continue`, `New game` and the board choice; the rest of today's menu moved to `New game`):

```text
y   60– 160  notice line (board and keep-failed notices)
y  190– 390  Continue / Look at the last game, 1260 × 200; the slot stays empty when there is no game
y  410– 610  New game, 1260 × 200: `New game` and the line `Stockfish or Lichess`
y  660– 710  `Play on`
y  720– 860  Screen | Chessnut Air, 620 × 140 each (Chessnut Air only where the USB role file exists)
y  860–1722  free (room for more)
y 1722–1872  Back slot (x 24, 200 × 150)
```

**New game** (`newGame`): **Lichess belongs inside `New game`; there is no `Play on Lichess` on the home screen or on Play.** The screen has one choice, the opponent, and a panel under it:

```text
y   60– 160  notice line
y  190– 330  opponent: Stockfish | Lichess, 620 × 140 at x 72 and x 712, the chosen one white on black
y  370– 1030 the panel of the chosen opponent (same area for both, so nothing moves when the choice changes):

  Stockfish panel                                      Lichess panel
  y 370 `Colour`;  y 430–570 White|Black|Random        y 370–470 the account line: `Signed in as <name>`,
  y 600 `Strength`; y 660–800 six strengths, 200×140       `Not signed in. Needs Wi-Fi.` or `Your sign-in has expired.`
  y 810 the Elo note                                   y 490–650 the one action, 1260 × 160: `Sign in to Lichess`,
  y 870–1030 Start, 1260 × 160                             `Sign in again` or `Find a game`
                                                       y 670–770 a note: `Nothing is sent until you sign in.`
                                                           (signed out) or the reason `Find a game` is inactive
                                                       y 790–910 `Sign out`, 1260 × 120 (inactive unless signed in
                                                           and no seek or game is open; the rule of `lichess-play`)
y 1722–1872  Back slot
```

How the two show up and what they do:

- **Stockfish** is chosen when the screen opens (and `Colour` and `Strength` are preselected as today). `Start` begins the game and shows the game screen; with a game in progress the dialog `Start a new game?` asks first, as today. Nothing here touches the network.
- **Lichess** is always visible and tappable, signed in or not, online or not. **Choosing it sends nothing to the network** and changes no file: the panel only shows what the tablet already knows (the stored sign-in and name). The app therefore stays fully offline until the user taps `Sign in to Lichess` (which starts the sign-in of `lichess-auth`, Wi-Fi only) or, when signed in, `Find a game` (the seek screen of `lichess-seek`). Signed in: `Find a game` opens the seek screen as `lichess-play` built it. Signed out: `Find a game` is not shown and `Sign in to Lichess` is in its slot. Expired: `Sign in again`. When the tablet is offline, `Sign in to Lichess` opens the sign-in screen, which says so with its existing error text and `Try again`; the user is never blocked from the rest of the app. The panel says `Needs Wi-Fi.` in the account line while signed out, so the user knows before tapping. (The tablet cannot know whether Wi-Fi is on without trying, and trying would send something; so the note is a fixed text, not a test.)
- **The name** `Signed in as <name>` is the one `lichess-auth` stores. Fetching a name that is not yet known is the request `lichess-play` already makes when its menu opens; here it is made when the user chooses Lichess while signed in, never before, so an app that was never signed in stays silent.
- **`Sign out` and the account** live only in this panel. The old Lichess menu is removed (screen 14). `Sign out` keeps its rule: inactive while a seek or a game is open (those screens do not show New game anyway). It shows no question, as today.
- **A running Lichess game is continued where it is today**: at the start of the app a running game is resumed straight into the game screen (`lichess-play` decision 9), and Back there is inactive, so the user cannot be in Play or New game while a game runs. `Continue` on Play therefore stays the offline game. If the board member chooses to allow leaving a running game (Open question 5, option a), `Continue` would name it (`Lichess · <opponent> · Your move`) and `New game` would be inactive until it ends (Open question 8).
- The engine rule is unchanged: choosing Lichess on this screen does **not** stop the engine; entering the seek screen does (`lichess-play` decision 10).


**Practice**: `Puzzles` (1260 × 200 at y 190, with its progress or its `Puzzles are not available while a Lichess game is open.` line) and `Openings` (1260 × 200 at y 410). **Games**: `Recent games` (y 190, 1260 × 200, with the count line) and `Export` (y 410, 1260 × 200; inactive when there is no game to export, as `Export` is hidden today, so the slot does not move).

Why sub-screens and not sections: the new-game choices (colour, six strengths, Elo note, Start) need 660 px of the 1872 and the screen is full with them; sections would keep today's crowding, and a collapsed section needs a tap to open and a redraw of everything below it. Sub-screens cost one tap more and one more full-screen refresh, which every change of screen already has. The saved game is named on the home screen, so the user sees it without the extra tap. Slots are fixed: a button that cannot be used (no game, no USB role file, not signed in) is drawn inactive or its slot stays empty, as in the menu today (`start-menu`: "no part moves between the two").

Every button on Play, Practice and Games is at least 1260 × 200 (board choice 620 × 140) and every group button 300 px high; the touch rule (≥ 120 × 100) holds.

The word "the menu" in the main `start-menu` spec means the home screen, except for `Continue`, `Screen` / `Chessnut Air`, which are on Play, and the new-game choices, `Start` and everything about Lichess, which are on New game. The delta says so in one requirement instead of rewriting every scenario.

### 2. One Back button

One component `BackButton.qml`, **one instance in `Main.qml`** above all screens, not one per screen. So its position cannot differ between screens.

| Property | Value |
|---|---|
| Place | x 24, y 1722 (the bottom left; right edge 224) |
| Size | 200 × 150 (touch target ≥ 140 in both directions) |
| Look | `ScreenButton` of `game-screen-players`: black 3 px outline, the icon `back` (an arrow to the left, 56 × 56, strokes ≥ 4 px, drawn by `scripts/make-art.pl`) at y 12, the label `Back` below (34 px) |
| Label | always `Back`, never a screen-specific text |
| States | `none` (not drawn; only on Home), `active`, `inactive` (grey, as every inactive `ScreenButton`; a tap sends nothing) |
| Source | the state field `back` (decision 5) |

Why bottom left, not a header at the top: the layout of `game-screen-players` uses all 1872 px and a header of 100 px would take the board down to about 1170 px. Five screens (export, openings, opening, sign-in, seek) already have their exit at x 24, y 1722, so this is the least change. The bottom row is also where the game's own buttons are, so the user looks there anyway. Open question 4 offers the top left as an alternative; it changes the constants in one file (`BackButton.qml`) and the space each screen reserves.

**The rest of each screen makes room.** Every screen keeps x 24–224 × y 1722–1872 free. Rows of buttons in that band start at x 236 and share the width 1144 with a gap of 12 px: n buttons are each (1144 − 12 (n − 1)) / n px wide.

| Screen | Buttons beside Back | Each (n) |
|---|---|---|
| Game against Stockfish | `Take back`, `Resign`, `Flip board`, and `Connect board` / `Disconnect board` where there is a USB role file, and `Restart engine` while the engine is stopped (plus whatever `game-screen-players` leaves) | 3 → 373, 4 → 277, 5 → 219 |
| Look at earlier moves | `Start`, `Previous`, `Next`, `End`, `Flip board` | 5 → 219 |
| Archive viewer | `Start`, `Previous`, `Next`, `End`, `Flip board`, and up to two of `Mistakes`, `Analyse`/`Stop`, `Export` | 5–8 → 219–132 |
| Marked move | `List`, `Previous mark`, `Next mark`, `Previous`, `Next`, `Flip board` | 6 → 181 |
| Lichess game | `Resign` / `Abort`, `Offer draw`, `Flip board`, `Connect board` | 3–4 → 373–277 |
| Export, sign-in, seek, puzzles, openings | the screen's own actions (`Try again`, `Cancel seek`, the puzzle's `Hint`, `Try again`, `Next`, `Flip`, `Export`) stay where they are; the band above y 1722 is theirs; a button that is in the band moves right of x 236 | — |

The narrowest result, 132 px, meets the 120 px rule. The screens' own tests check it for the longest label. Exact geometry of the puzzle screen (its buttons are at y 1730, 100 px high today) is a task: it gives its actions the band above Back's row or the space right of x 236.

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

**The game's parent is always Play**, not Home: `Continue`, `Look at the last game`, `Start` and `Rematch` are all on Play, and there is no other way into the game. That is why Open question 2 recommends no `Continue` on Home. Going from the game through `Export` and back returns to the game (`export.from`), as today.

**Modes before screens.** Some screens have an inner mode that Back leaves first; the parent is used only when no mode is open:

1. the look at earlier moves (game, `look` mode) → the running game;
2. a marked move in the viewer → the viewer;
3. a running analysis in the viewer → stopped as with `Stop` (`game-analysis`), then the viewer's parent;
4. an open dialog or the promotion picker is modal: it covers Back and must be answered. If the promotion picker is open when Back is sent (a board move races the tap), the pending move is dropped, as `menu` does today (unverified: task 3.3 checks it first).

### 4. Special cases

**Game against Stockfish.** Back shows Play without a question. The game is unchanged and already saved (`saved-game`: saved after every move); a pending reply of Stockfish is still played and saved while Play is open; a connected board stays connected. This is what `Menu` does today. `Take back` and `Resign` keep their dialogs; Back never asks.

**Game-over panel.** The panel covers the board only. Back is visible below it and leads to Play, where `Look at the last game` names the result. The panel's own `Menu` button is removed; it keeps `Rematch`, `Look at the board` and, where there is something to export, `Export`. `Export` from the panel returns to the game; whether the panel is shown again on return is not specified today (unverified): the scenario asks for the same as after `Look at the board`, i.e. the panel does not reopen.

**Export.** Opened from Games, the game, the game-over panel, the viewer or a puzzle. Back returns to that screen exactly as it was (the game, the viewer's ply and the puzzle are untouched, as `export_back` does today). An export that is running when Back is tapped: the export is a short local file write, as today, and is finished before the next command is read (no change).

**Lichess: a running game.** Back is drawn in its place and inactive while a seek request or a game is open and its lock has not ended; the backend also ignores `back` then (tested). Reasons: `lichess-play` decision 10 blocks leaving so that the offline game cannot be used as an engine next to an open game and so that nobody leaves by accident; a user who leaves a game on Lichess loses on time. The ways out are in the screen and named: `Resign`, `Abort`, `Offer draw`, `Cancel seek`. When the game is over, cannot be played by the app (`Unsupported`) or its lock has ended, Back becomes active and leads to New game, with Lichess chosen; `Done` goes because Back does the same (`play_done`). Open question 5 offers the alternatives.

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
- The Back button is one item of its own. When `back` changes between `active` and `inactive` (the Lichess game ends, sign-in finishes the exchange) only its 200 × 150 rectangle is marked, not the screen. A screen change between two screens that both show Back draws Back again with the rest, as every item.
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
| `game-screen-players` | the game's button row (`Menu` is the first of four to six buttons of 330/265/216 px); `ScreenButton.icon`; `scripts/make-art.pl` | this change is built after it; the row becomes Back + the others (decision 2); `Menu` is replaced by Back here. If `game-screen-players` is built with `Menu` in its row, task 3.2 removes it. `back` is one more icon in `make-art.pl` |
| `lichess-play` | its Lichess menu (sign-in, `Play a game`, `Sign out`), `Done`, `Back`, `Back to menu` and the rule "Leaving is blocked" | the rule is kept; the exits are renamed; the Lichess menu goes and its three buttons move to the Lichess panel of New game (decision 1); its delta specs name `Done` and `Back to menu`, so archiving it first is needed and task 1.1 re-reads them |
| `pdf-export` | `Export` on the menu and `exportBack` | `Export` moves to Games; the screen's `Back` becomes the shared one |
| `rmfakecloud-upload` | the export screen's result area and a setup screen, if any | if it adds a screen, it gets a parent (Export) and Back; task 1.1 checks |

None of those files is edited here.

### 11. Games will hold Lichess games too

A separate change, `lichess-game-archive`, will keep and analyse Lichess games locally. Nothing here may contradict it, so the Games group is written without a word about the opponent: `Recent games` is "the games the app keeps", its count line says `18 games`, `Export` exports "the game" of the screen, and the viewer, the marked moves and the analysis are reached and left the same way whatever the game was (Recent games → viewer → marks; Back rules unchanged). This change does not decide how such a row is named, whether Lichess games share the 50-game list, or whether `Analyse` works on them; those are `lichess-game-archive`'s. If it archives a Lichess game only after the game is over, the parent of the Lichess game (New game) is not affected: the user reaches the archived game through Games, not through the Lichess screens.

## Risks / Trade-offs

- **More taps to start a game** (`Play`, `New game`, `Start`; three instead of one). Mitigation: the home screen names the saved game, `Continue` is one tap less, the choices are preselected, and `Rematch` on the game-over panel is one tap.
- **Bottom-left Back is far from the top of the screen**, where many apps put it. Mitigation: it is the same place on every screen (tested), five screens already use it; a manual check with the tablet in the hand (task 9.2) and Open question 4.
- **An inactive Back in a Lichess game may look like a fault.** Mitigation: the status and the game's own buttons say how to end the game; a manual check (task 9.3). If it confuses, option (a) of Open question 5 is the next step.
- **Removing wire commands** breaks any test or tool that uses them (`tst_*.qml`, `backend/tests`, QA scripts of earlier changes). Mitigation: task 3.4 lists them by `grep`; an old command is ignored with a line on stderr, never a panic.
- **Renaming `Back` / `Forward`** changes text in three specs and many tests. Mitigation: one task (5.1) with the grep; labels are constants in `Texts.js`.
- **Rows get narrower** (down to 132 px) on the busiest viewer. Mitigation: tested with the longest labels; the 120 px rule holds; touch on the tablet is a manual check.
