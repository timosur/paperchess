# Design

## Context

See `proposal.md` for the motivation. What shapes the approach:

- The backend owns the screen and sends one complete state message after each command; the frontend holds no chess rules (`start-menu` design, decisions 1 and 2). `controller.rs` has `Screen { Menu, Offline }`; the menu is the first screen.
- `BoardView.qml` draws a position from a `fen`, with `orientation`, `marks` and pieces; its `squareSize` is `width / 8`, so it can be drawn smaller than 1404 px. It also takes touches (`selected`, `legalMoves`); in the catalogue it gets no legal moves, so a tap on a square does nothing.
- `shakmaty` 0.31 is already a dependency and does the move rules, SAN and FEN. `serde_json` is a dependency.
- `AGENTS.md` binds this change: offline, no telemetry, licences GPL-3.0-compatible with a note of origin, no new dependency for a few lines, untrusted data never panics, `README.md` describes only what is built.
- Nothing was downloaded or fetched in planning. What is said below about the dataset is from knowledge, marked **(unverified)**; task 0.1 verifies it first.

## Goals / Non-Goals

**Goals:** a small, good catalogue; one position at a time, readable on e-ink; stepping with two buttons; every move in the data legal and checked by a test; the saved game, the engine and the board unaffected.

**Non-Goals:** see `proposal.md` (all ECO lines, search, playing the opening, evaluation, online data).

## Decisions

### 1. Content source and licence

Names, ECO codes and move lines come from the Lichess `chess-openings` dataset (`github.com/lichess-org/chess-openings`): files `a.tsv` to `e.tsv` with the columns `eco`, `name`, `pgn` and later also `uci` and `epd`. Its README says it is released under CC0 (public domain dedication) **(unverified)**; CC0 data may be used under GPL-3.0, and we still credit it. Facts that follow from this:

- Task 0.1 reads the licence file and the README of the dataset at a named commit, and writes the commit and the licence into `THIRD_PARTY.md`. If the licence is not CC0 or another GPL-3.0-compatible licence, stop and ask the board member. Downloading needs the network host of the dataset (`github.com` / `raw.githubusercontent.com`); ask for approval with `request_approval`, one host, with the reason. The downloaded files are read once, never shipped, and not committed (only the chosen rows are copied into our JSON).
- The dataset's names and lines are copied only for the chosen entries. We do not copy text from Wikipedia, books, courses or other sites, and we do not paraphrase them closely.

**The explanatory texts** are original: about 45 words (hard limit 300 characters, because of the layout in decision 5), plain English, saying the idea of the opening: which centre or structure it aims for, what each side usually does next, one thing to watch for. They carry no claim of statistics, no engine evaluation, no player names or quotes. Who writes them: the implementing agent, from its own knowledge, in its own words; the board member reads every text before the change is merged (task 5.4, a manual check, because no test can show that a text is original or correct). A source for every claim is not required; a claim the writer is not sure of is left out.

**Verified 2026-12-30 (task 0.1).** Repository `lichess-org/chess-openings` at commit
`468fab651fdf9d85683f1536b60a90c069b45c32` (branch `master`, read via the GitHub API and
`raw.githubusercontent.com`; the TSV files `a.tsv` to `e.tsv` were downloaded into `/tmp`, read as
data and not committed). The repository has no separate licence file; `COPYING.txt` is the full
text of the **CC0 1.0 Universal** public domain dedication, and the README's "Copyright" section
says the data set is in the public domain as a collection of facts and, insofar as that qualifies
for copyright, is released under CC0. CC0 is GPL-3.0-compatible. The dataset layout is as
described above: columns `eco`, `name`, `pgn` in `a.tsv` to `e.tsv`. `THIRD_PARTY.md` (task 4.1)
names the dataset, this commit and the CC0 licence, and states that the idea texts were written
for this project.

### 2. How many openings, and which

A curated list of **12 per side, 24 in all**, limit 14 per side (the layout of decision 5). "For White" means: the opening is chosen by White. "For Black" means: Black's reply or defence. Candidates (names as the dataset spells them; the dataset decides the exact name, ECO and line, and task 1.2 picks the entry whose line is the defining line of the name):

- **For White:** Italian Game, Ruy Lopez, Scotch Game, Vienna Game, King's Gambit, Bishop's Opening, Queen's Gambit, London System, Catalan Opening, English Opening, Réti Opening, Four Knights Game.
- **For Black:** Sicilian Defense (Najdorf), Sicilian Defense (Dragon), French Defense, Caro-Kann Defense, Scandinavian Defense, Pirc Defense, Alekhine's Defense, Petrov's Defense, Queen's Gambit Declined, Slav Defense, King's Indian Defense, Nimzo-Indian Defense.

Why not all lines: nobody reads 3,000 rows on a tablet, and each text must be written and read by a person. The chosen list is a recommendation; swapping a name before implementation costs nothing.

### 3. Where the data lives

One file `backend/data/openings.json`, compiled into the backend with `include_str!` and parsed once, lazily, when the catalogue is first opened. Not a data file in the AppLoad folder: the package stays as it is (`manifest.json`, `icon.png`, `resources.rcc`, `backend/entry`, binaries), the package test needs no new file, and a missing file on the tablet cannot happen. Not Rust source either: JSON keeps the texts out of code and is easy for a person to review.

An entry:

```json
{ "id": "italian-game", "side": "white", "name": "Italian Game", "eco": "C50",
  "san": ["e4", "e5", "Nf3", "Nc6", "Bc4"], "idea": "…" }
```

`id` is a lowercase `a-z0-9-` slug and unique. `san` is the line from the start position, 1 to 24 half-moves. Positions are computed by playing the moves with `shakmaty` at load. A wrong line therefore cannot get to the tablet, because of the test of decision 4; if it did anyway (it cannot, as the file is compiled in), the entry is left out of the list and the rest works: no panic, no `unwrap`.

### 4. Validation at test time

A Rust test loads the compiled file and checks, for every entry: `id` unique and well formed; `side` is `white` or `black`; `name` 1 to 60 characters, no control characters; `eco` matches `[A-E][0-9][0-9]`; every move parses and is legal in turn; the line has 1 to 24 half-moves; `idea` is 40 to 300 characters, has no `http`, no `©` and no line break; at most 14 entries per side and at least 1 per side; no two entries share a name. The same checks run on the real file and on bad inputs (a table of broken entries, each rejected with its own message). The test uses the same loader as the app, so a file that fails the test also fails to load in the app (entry skipped). No network in any test.

### 5. Screens at 1404×1872

All screens are portrait full screen, text in black on white, selected option white on black, buttons at least 120 px wide and 100 px tall. A change of screen refreshes the whole screen once; inside a screen only the areas named below change.

**Start menu.** `Openings`, 1260×140 at x 72, at y 1490, below `Start` (y 1300–1460 on the menu as built, with `Recent games` and the shifted layout of `game-archive` and `engine-elo`). `lichess-play` planned `Play on Lichess` at y 1450–1610, which now collides with `Start` (y 1300–1460) and with this button; whichever change merges second must move its button so that none overlaps. `start-menu` has no content below `Start`, so both fit. It sends `openings`.

**Opening list** (`openings`): title `Openings` (56 px, y 40–130); two buttons `For White` and `For Black` (x 72 and x 712, 620×140, y 150–290), the chosen one white on black; the list y 310–1710: up to 14 rows of 100 px at x 72, 1260 wide, each `Name` on the left and the ECO code at the right edge (36 px). No scrolling and no gaps changing between tabs: the list area has a fixed height. Below, y 1722–1872: `Back to menu` (x 24, 600×150). A tap on a row sends `openOpening` with its id. Empty state: `No openings could be loaded.` in the list area (only if all entries were left out). Refresh: the two tab buttons and the list area on a tab change.

**Opening detail** (`opening`):

| y | Content |
|---|---|
| 0–150 | name (56 px, one line, shrinks to fit) and under it `C50 · For White` (34 px) |
| 160–1240 | board, 1080×1080 at x 162, squares 135 px; orientation: White at the bottom for `For White`, Black at the bottom for `For Black`; the last move marked as in the game |
| 1250–1340 | the line as text, `1. e4 e5 2. Nf3 Nc6 3. Bc4`, the current move white on black, at most two lines of 40 px, 1260 wide; `Start position` before the first move |
| 1350–1500 | `Back` (x 72), `Forward` (x 492), `Start` (x 912), each 420×150 |
| 1510–1712 | the idea text, 32 px, at most 5 lines |
| 1722–1872 | `Back to list` (x 24, 600×150) |

The board is smaller than on the game screen because header, controls and text must fit in 1872 px; a square of 135 px is still large for a piece picture. A step refreshes only the changed squares, the two squares of the previous mark, the line text and the three step buttons; nothing else. `Back` and `Start` are drawn grey and do nothing at the start position, `Forward` at the end of the line (the last ply). On the end of the line the line text ends with `· End of the line`.

### 6. State and commands

Backend: `Screen { Menu, Offline, Openings, Opening }`. The state message gains `openings` (list of `{id, name, eco, side}`, only on the list screen, else `[]`), `openingsSide` (`"white"` or `"black"`, default `"white"`, kept when going back to the list), and `opening` (`null` or `{id, name, eco, side, san, ply, fen, mark, idea}`; `san` is the whole line as text parts with `ply` the number of half-moves shown). The backend computes `fen` and `mark`; the frontend only draws. `State.js` cleans every new field (an unknown `screen` stays the menu).

Commands: `openings` (menu → list, from `Menu` only); `openingsSide` (`white` or `black`; anything else is ignored); `openOpening` (an id; unknown or malformed ids are ignored); `openingPly` (a whole number, clamped to 0..length; anything else is ignored); `menu` (existing, back to the menu from the list); `openings` again from the detail returns to the list. The ply is state in the backend, not saved: the app starts on the menu, and a restart forgets the opening screen.

### 7. Independence from the game, engine and board

The catalogue is a screen like the menu. It does not change the saved game or write any file. A pending Stockfish reply is still played and saved while the catalogue is open (as in the menu, `start-menu`). A connected board stays connected; board moves are ignored while the catalogue is open, as in the menu, and the lights are not used. `Continue` in the menu shows the game exactly as left. Nothing in the catalogue opens a socket or a thread. When a Lichess game is running (`lichess-play`) the menu button is not reachable; that change's rules for the screen apply.

### 8. "Play this opening against Stockfish": not in scope

Recommended as a follow-up. A game from the end position needs the saved game to start from a position or a move list (the save format of `saved-game` only knows a game from the start, to be checked there), a question before the game in progress is lost (the dialog of `start-menu`), a choice of colour (the user should be on the side of the opening), and a first Stockfish move when the line ends on the user's turn. That is a change of `saved-game`, `chess-game` and `start-menu`, with its own tests; mixing it in would double this change. The detail screen leaves a free area for a later button (the row y 1722–1872 has room for a second button at x 648).

### 9. Why the backend owns the ply

Stepping could be done in the frontend by indexing an array of positions. It is not, because the frontend holds no chess rules and the state message stays the single source of what is shown, so a test of the controller covers every scenario without QML. The cost is one local socket message per step, which is negligible next to the e-ink refresh.

### Logging (review note O7)

The catalogue logs a rejected command to stderr only (`eprintln!`, as the other commands do), and a catalogue entry left out at load is counted by the loader but not logged: the app has no logging facility today. A real log would be a change of its own; not done here.

## Risks / Trade-offs

- **The dataset is not CC0, or its lines differ from what is remembered.** Mitigation: task 0.1 gates everything; the names and lines are checked, not assumed.
- **A text is wrong or too close to a source.** Mitigation: original writing, a short length, no claims of statistics, human read before merge (task 5.4). Not testable; stated as manual.
- **135 px squares are small for the piece pictures.** The pictures are drawn at 175 px on the game screen. Mitigation: manual check 5.2; the board width is one constant if the tablet shows it is too small.
- **Both `start-menu` changes add a button.** Mitigation: decision 5 names the position in both cases; both only ADD requirements.

## Verification notes (task 0.2)

Checked in the code on this branch before implementing (2026-12-30):

- `BoardView.qml` derives everything from its `width` (`squareSize = width / 8`, every edge is
  `Math.round(n * width / 8)`), so it draws correctly at 1080 px (squares of 135 px exactly).
- `BoardView.qml` knows no chess rules: with `legalMoves` empty, `targetsFrom` is empty for every
  square, so a tap only clears or keeps `selected` and never emits `moveChosen` or
  `promotionNeeded`. In the catalogue it is given no legal moves, as decision 1 says.
- `Controller::poll_board_inner` returns early on `Screen::Menu` (board positions are no move
  there; covered by the tests in `controller/tests.rs`, "the board while the menu is open"), and
  `Controller::board_move` only plays a move the game accepts. Board moves are therefore ignored
  on the menu, and the same rule extends to the catalogue screens of design 6.

No fix to the design was needed.

## Migration Plan

None: no save format, no data migration. The change can be reverted by removing the button and the module.

## Open Questions

See `proposal.md`, "Open questions".
