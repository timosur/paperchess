# Design

## Context

Facts from the repository: the backend is std-only Rust with files written by temp file + rename (`save.rs`); the data directory is `PAPERCHESS_DATA_DIR`, on the tablet `/home/root/.local/share/paperchess/`; the piece pictures are the cburnett SVGs in `assets/pieces/` (GPL-2.0-or-later, credited in `THIRD_PARTY.md`); `game.rs` has `fen()` and a SAN move list. The screens are 1404×1872 (reMarkable 1 and 2) and 1620×2160 (Paper Pro family); both are 3:4.

Facts from research (artifact `pdf-export-findings.md` of PAPER-20, read as data and re-checked against the repository): writing into the library folder of xochitl is the riskiest route (undocumented format, a restart kills the AppLoad app), so the export writes only into the app's own folder. The upload to an rmfakecloud server is a later change (`rmfakecloud-upload`); this design does not describe it.

## Goals / Non-Goals

**Goals:** one PDF of the position, game or puzzle, readable and annotatable on e-ink; a PGN for other programs; a clear message of where the file is and what to do.

**Non-Goals:** see `proposal.md` (no write into xochitl, no sending anywhere).

## Decisions

### 1. Hand-written PDF, no new dependency

A board is 64 squares, up to 32 pieces and some text. The writer produces PDF 1.4 by hand: header, objects, one `Pages` tree, a classic xref table, trailer. Fonts: the base-14 `Helvetica` and `Helvetica-Bold` (no embedding; move lists use ASCII only, with `x`, `+`, `#`, `=`; the figurine pieces are drawn, not typed). Content streams are uncompressed (no `flate` crate; a game is 10–40 KB). The writer is a small module with its own unit tests; it never reads untrusted PDF input.

Pieces are vector paths converted **once** from `assets/pieces/*.svg` into Rust constants (`export/pieces.rs`: path commands `M L C Z` with coordinates in the 45×45 box of the SVGs, plus fill/stroke flags per path). A test converts the SVGs again at build time (a small `build`-free test reading the files) and compares, so the constants cannot drift from the credited pictures. The pieces keep the cburnett licence; `THIRD_PARTY.md` already credits them and gets one line saying they also appear in exports. If a path uses an SVG feature the converter does not support (arcs, transforms), the converter fails and the task stops, rather than drawing a wrong piece. Rejected: `printpdf` (heavy), rendering from QML (no PDF writer in AppLoad's Qt, unverified), a raster PNG in the PDF (large, blurry when annotated).

### 2. Page layout

Page size **1404×1872 pt** on every tablet. The reMarkable 1 and 2 show it 1:1 per pixel; the Paper Pro family has the same 3:4 ratio, so xochitl should scale it to the page without bars (unverified: `Manual:` 11.2).

Coordinates in pt, origin bottom-left in the file, described here from the top:

- **Page 1 of a game.** Margin 102. Title (Helvetica-Bold 44 pt) at y 100: `Paperchess game` for the current game or the archive's title. Line 2 (28 pt): `White: You · Black: Stockfish (1800)` and the date (UTC, `2026-12-30`). Board: 8×150 = **1200 pt** square at x 102, y 220–1420, light squares white, dark squares grey 0.78 (readable in greyscale and printable), 3 pt black frame, coordinates `a`–`h` and `1`–`8` in 24 pt outside the frame; the orientation is the one on the screen (it follows `Flip board`); the last move is marked with a 6 pt black frame inside the two squares. Below the board (y 1480): result line (36 pt bold), e.g. `Checkmate — Stockfish wins.` (the text of the game's status, taken from the same function as the screen), then the first moves of the list.
- **Move list.** Two columns of `12. Nf3 Nc6` lines at 30 pt, line height 40, from y 1540 to 1780 on page 1 (6 lines per column), then full pages of 2 columns × 40 lines = 80 numbered moves (160 plies) per page, starting at y 150. Very long games take more pages. Footer on every page (20 pt grey): `Paperchess · page 2 of 3`.
- **Mistake pages** (only when a `game-analysis` result is stored for the game; absent otherwise): after the move list, one page per marked move (limit 20, the largest drops first): the position before the move, played move and better move as arrows, the mark (`Mistake`, `Blunder`) and the evaluation text of `game-analysis`. A game without analysis has none.
- **Position** (`export position`): one page, the board as above, a title `Position after move 14` and the FEN in 24 pt below, the side to move. No move list.
- **Puzzle**: one page: the board, `Puzzle — White to move`, the FEN, its source (`Lichess puzzle <id>` or `From your game`), and on a second page the solution in SAN (so the first page can be annotated without seeing it).
- Everything is drawn in black and grey only (e-ink is greyscale); line widths ≥ 2 pt so thin lines survive scaling.

### 3. File names and the folder

`export/<kind>-<yyyy-mm-dd>-<hhmm>-<slug>.<ext>`, UTC like `game-archive` (the tablet's clock without Wi-Fi is unverified; see that change), ASCII lower case, `[a-z0-9-]` only, at most 80 characters, with kind `game`, `position` or `puzzle`, and an optional slug from the opponent (`stockfish-1800`). A name that exists gets `-2`, `-3`, … (never overwritten). The PDF and PGN of one game share the stem. The names contain no user-typed text and no input from outside, so nothing in them needs escaping.

The folder is created on first export with mode 0755; files get 0644 (the PDF is meant to be copied away; tokens are not here).

### 4. Size limits and atomic writing

- A game exports at most 1000 plies (a longer one is cut at 1000 with the page note `Only the first 1000 half-moves are shown.`; the PGN has the full list up to the saved game's own limit). A PDF is at most 2 MiB: the generator computes the page count first and fails with `This game is too long to export.` before writing if over. A game of 100 plies is about 25 KB.
- The folder holds at most **200 files**; the 201st export fails with `The export folder is full. Remove files from /home/root/.local/share/paperchess/export/ and try again.` The app never deletes the user's exports.
- Atomic write: the full bytes are built in memory, written to `export/.<name>.tmp`, `fsync`ed, renamed to the final name, and the folder is `fsync`ed. A crash leaves at worst a `.tmp` file; temp files older than the app start are removed at the next export (only names starting with `.` and ending `.tmp`). The same helper as `save.rs`'s if it exists (task 1.1 reuses it rather than writing a second one).
- Free space is not checked; a failed write reports `The file could not be written.` and leaves the game untouched. Export never touches the saved game, the archive or the engine.

### 5. PGN

One game per file, standard seven-tag roster, ASCII, `\n` line ends, movetext wrapped at 80 characters:

```text
[Event "Paperchess game"]
[Site "Paperchess"]
[Date "2026.12.30"]
[Round "-"]
[White "You"]
[Black "Stockfish (1800)"]
[Result "0-1"]
```

Added only when they apply: `[FEN]` and `[SetUp "1"]` for a game with a start position other than the standard one, `[Termination "Checkmate"|"Resignation"|…]`. `Result` is `1-0`, `0-1`, `1/2-1/2` or `*` for a game in progress. Moves are SAN from the move list, no comments (marks from `game-analysis` are not written; they are not part of the played game). Names come from the app's own fixed strings; they contain no `"` or `\`, and any such character in a future name is replaced by a space. A PGN is offered only for a game, not for a position or a puzzle.

### 6. Where Export is and what the user is told

The game screen's button row is full (`Menu`, `Take back`, `Resign`, `Flip`, board and engine buttons), and `game-archive` and `game-analysis` add more, so the entry points are:

- **Start menu:** `Export` (1260×140, below the game description, shown when a game exists, opens the export screen for that game).
- **Game-over panel:** a fourth button `Export` beside `Rematch`, `Look at the board` and `Menu`.
- **Archive viewer** and **puzzle screen**: an `Export` button each, added in section 5 of `tasks.md`.

**Export screen** (`export`, 1404×1872): title `Export` (56 px, y 140–240); the subject line (`Game against Stockfish · 1800 · Move 14`); buttons 1260×140 at x 72: `Game as PDF` (y 330), `Game as PGN` (y 500), `Position as PDF` (y 670; the position after the move shown), and a `Back` button (y 1650). For a puzzle: `Puzzle as PDF`. The result area (y 1000–1600, 40 px text) shows one of: empty; `Working…`; the success text; an error. A tap on an export button refreshes only the result area. Touch targets ≥ 140 px high. Tapping an export button again after success writes a new numbered file; it never overwrites.

**Success text:** `Saved: /home/root/.local/share/paperchess/export/game-2026-12-30-1412-stockfish-1800.pdf` then `To read it on the tablet: turn on the USB web interface in Settings, connect the cable, open http://10.11.99.1 on a computer and drop the file there.` and `Or copy it from the folder above with a computer.` (the second line is shown only the first time per session, to keep the area calm).

Error states: see each decision. Nothing blocks the game: the export screen has a `Back` always; the game is not changed; the engine neither starts nor stops; a connected board stays connected and its positions are not read while the screen is open (as for the menu).

## Risks / Trade-offs

- The PDF may look wrong on the Paper Pro (scaling) or the pieces may be too thin: mitigated by line widths and `Manual:` 11.2.

## Migration

None: new folder and files; no existing file changes.
