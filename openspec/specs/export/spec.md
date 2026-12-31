# export Specification

## Purpose

The app writes a position, a game or a puzzle as a PDF, and a game as a PGN, into its own `export/` folder in the data directory, offline, so that the user can annotate them on the tablet or read them on a computer. It never writes into the tablet library folder and sends nothing anywhere.

## Requirements

### Requirement: A position, a game or a puzzle is exported as a PDF

The app SHALL write a PDF of the current position, game, archived game or puzzle into `export/` of the data directory, on a 1404×1872 pt page, in black and grey only, with the standard Helvetica fonts and the app's own piece pictures, with no network and no new dependency. A game shows title, players, date, board, result and move list; a position shows board, FEN and side to move; a puzzle keeps its solution on a second page.

#### Scenario: Export of a finished game

- **WHEN** the user exports a game lost as White that ended `Checkmate — Stockfish wins.` after 31 moves
- **THEN** a PDF exists in `export/` whose first page shows the board with White at the bottom, the text `Checkmate — Stockfish wins.` and the first moves, and whose page count matches the move list

#### Scenario: A long game continues on more pages

- **WHEN** a game of 200 half-moves is exported
- **THEN** the move list takes a part of the first page plus two more pages, every move appears once and in order, and every page has the footer `Paperchess · page N of M`

#### Scenario: The position after a chosen move

- **WHEN** the user exports `Position as PDF` while move 14 is shown
- **THEN** the PDF has one page with that position, its FEN and the side to move, and no move list

#### Scenario: Marked mistakes

- **WHEN** the game has a stored `game-analysis` result with marked moves
- **THEN** one page per marked move (at most 20, largest drops first) follows the move list; a game without such a result gets none

#### Scenario: The file is a valid PDF

- **WHEN** a generated PDF is checked
- **THEN** the checker (a minimal in-repo parser in the tests, and `qpdf --check` where `qpdf` exists) finds the header, a consistent xref table, a page tree whose count matches, and every page's content stream

### Requirement: A game is also exported as PGN

The app SHALL write a game as one PGN file, with the seven standard tags, the real result, a `[FEN]` and `[SetUp "1"]` tag when the start position is not the standard one, SAN movetext wrapped at 80 characters, ASCII only. A position or a puzzle SHALL not have a PGN.

#### Scenario: PGN of a game

- **WHEN** the user exports `Game as PGN` for a game won by Black
- **THEN** the file has `[Result "0-1"]`, the moves as `1. e4 e5 2. Nf3 …`, no line longer than 80 characters, and replaying it in a PGN reader gives the same final position as the app

#### Scenario: A game still in progress

- **WHEN** a game in progress is exported
- **THEN** the result is `*` and the PDF says `Game in progress`

### Requirement: Files are named safely and never overwritten

Export files SHALL be named `<kind>-<yyyy-mm-dd>-<hhmm>-<slug>.<ext>` (kind `game`, `position` or `puzzle`), lower-case ASCII `[a-z0-9-]`, at most 80 characters, dates in UTC. An existing name SHALL get a counter (`-2`, `-3`). The PDF and PGN of one game SHALL share the stem. The export folder SHALL hold at most 200 files and the app SHALL never delete an export.

#### Scenario: Two exports in the same minute

- **WHEN** the user exports the same game twice within a minute
- **THEN** the second file ends with `-2` and the first is unchanged

#### Scenario: The folder is full

- **WHEN** `export/` already holds 200 files and the user exports
- **THEN** nothing is written and the result area shows `The export folder is full. Remove files from /home/root/.local/share/paperchess/export/ and try again.`

### Requirement: Export is written atomically and never touches the game

The app SHALL build the file in memory, write it to a temporary file in `export/`, `fsync` it, rename it, and `fsync` the folder. A failed export SHALL leave the saved game, the archive, the engine and a connected board unchanged. A PDF over 2 MiB or a game over 1000 half-moves SHALL be refused or cut as stated below, never written damaged. The app SHALL never write into the xochitl library folder (`/home/root/.local/share/remarkable/xochitl/`) and never restart xochitl.

#### Scenario: The app is closed during an export

- **WHEN** the backend is killed between writing the temporary file and the rename
- **THEN** no file with a final name is damaged, the saved game is as before, and the next export removes the leftover temporary file

#### Scenario: The disk is full or read-only

- **WHEN** the file cannot be written
- **THEN** the result area shows `The file could not be written.`, no partial file remains with a final name, and the game goes on unchanged

#### Scenario: A game that is too long

- **WHEN** a game with 1500 half-moves is exported as PDF
- **THEN** the PDF shows the first 1000 half-moves and the page note `Only the first 1000 half-moves are shown.`; and if the result would exceed 2 MiB the export fails with `This game is too long to export.` and writes nothing

#### Scenario: Nothing is written to the library folder

- **WHEN** any export runs
- **THEN** no file is created, changed or removed under `/home/root/.local/share/remarkable/` (a test with a data directory path check and a directory-watching fake root)

### Requirement: The user is told where the file is and how to import it

After a successful export the result area SHALL show the full path and, the first time in a session, how to read the file on the tablet: `To read it on the tablet: turn on the USB web interface in Settings, connect the cable, open http://10.11.99.1 on a computer and drop the file there.` and `Or copy it from the folder above with a computer.`

#### Scenario: Success message

- **WHEN** a game PDF is saved
- **THEN** the result area shows `Saved: /home/root/.local/share/paperchess/export/game-2026-12-30-1412-stockfish-1800.pdf` and the import hint

### Requirement: Export is possible from the places the user finds a game

The export screen SHALL open from `Export` on the start menu and on the game-over panel, and from the archive viewer and the puzzle screen where they exist. It SHALL offer `Game as PDF`, `Game as PGN` and `Position as PDF`, fit 1404×1872 with buttons at least 140 px high, have a `Back` button at all times, and refresh only its result area. A running Lichess game, seek or puzzle SHALL not offer it.

#### Scenario: From the start menu

- **WHEN** a game exists and the user taps `Export` in the menu
- **THEN** the export screen opens with the subject line `Game against Stockfish · 1800 · Move 14` and the three buttons

#### Scenario: Back leaves everything as it was

- **WHEN** the user taps `Back` on the export screen, with or without an export done
- **THEN** the menu or panel it came from is shown and the game, the saved file and the board connection are unchanged

#### Scenario: The engine and the board

- **WHEN** the export screen is open during a game with Stockfish thinking
- **THEN** the reply is still played and saved, and no move is read from a connected board until the screen is closed and the board matches the game

#### Scenario: Not during a Lichess game

- **WHEN** a Lichess game is running
- **THEN** the `Export` button is not shown and the export commands are refused
