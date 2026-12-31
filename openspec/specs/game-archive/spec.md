# game-archive Specification

## Purpose

A list of finished and abandoned games to look back at on the tablet: each game is kept in the archive, shown in Recent games, and can be stepped through move by move in a viewer.

## Requirements

### Requirement: Every game that was played is kept

The app SHALL write each game that ends, and each game left behind by a new game after at least one move (`Not finished`), to its own file `games/<id>.json` in the data directory, atomically: temporary file, sync, rename, sync of the directory. The file SHALL hold the start position, every move in UCI notation, the user's colour, the strength, the result, the reason and the end time. No network or account is needed.

#### Scenario: A game ends by checkmate

- **WHEN** the user's move gives checkmate
- **THEN** `games/<id>.json` exists with the full move list, `result` of the user's colour, `reason` `checkmate` and `endedAt`, and it is written before the app is ready for the next input

#### Scenario: Resignation

- **WHEN** the user resigns and confirms
- **THEN** the game is archived with the engine's colour as the result and the reason `resigned`

#### Scenario: New game over a game in progress

- **WHEN** the user confirms `New game` with 12 moves played
- **THEN** the old game is archived as `unfinished` with reason `left` before the save is replaced by the new game

#### Scenario: New game with no move played

- **WHEN** the user confirms a new game and the old game has no move
- **THEN** nothing is archived

#### Scenario: New game over a finished game, and rematch

- **WHEN** the user starts a new game or taps `Rematch` after a game ended
- **THEN** no second entry is written, because the game was archived when it ended

#### Scenario: The same game is archived twice

- **WHEN** a game is taken back after its end and ends again with another result, or the app crashes after the entry was written and before the save was replaced, and the game is archived again
- **THEN** one entry exists for that game, with the newest result

#### Scenario: Crash while writing

- **WHEN** the app or the tablet dies while an entry is being written
- **THEN** no half-written `<id>.json` exists, a left-over `<id>.json.tmp` is deleted at the next start and never loaded, and the other games are unchanged

#### Scenario: The data directory has no games folder

- **WHEN** the first game ends
- **THEN** the folder `games/` is created and the entry lands in it

### Requirement: A failed archive write never loses the game or stops play

When an entry cannot be written, a game that just ended SHALL stay in the saved game and the game SHALL go on; the notice line SHALL read `The game could not be added to Recent games.`. A new game started over a game that cannot be archived SHALL ask `Start without keeping the old game?` with `New game` and `Cancel` before the old game is replaced.

#### Scenario: The game ends and the disk is full

- **WHEN** a game ends and the entry cannot be written
- **THEN** the status line shows the result, the notice line reads `The game could not be added to Recent games.`, and the saved game still holds the finished game

#### Scenario: New game and the old game cannot be kept

- **WHEN** the user confirms `New game` and the old game's entry cannot be written
- **THEN** the dialog `Start without keeping the old game?` is shown, the saved game is unchanged until `New game` is tapped, and `Cancel` leaves everything as it was

### Requirement: Only the newest games are kept

The archive SHALL keep at most 50 games. After a successful write, the oldest games (by end time, then id) beyond the 50th SHALL be removed. The game just written SHALL never be removed. A failing removal SHALL be ignored.

#### Scenario: The 51st game

- **WHEN** 50 games are archived and another game ends
- **THEN** the new game is listed first and the oldest game's file is gone, and 50 games remain

#### Scenario: A clock that went backwards

- **WHEN** the tablet's clock is earlier than the end time of all stored games and a game ends with the archive full
- **THEN** the new game is kept, and the game with the oldest end time is removed

#### Scenario: Removal fails

- **WHEN** the oldest game's file cannot be removed
- **THEN** the new game is kept, play goes on, and the next write tries the removal again

### Requirement: Damaged archive files are skipped and never panic the app

The app SHALL load the archive strictly and SHALL skip every invalid file: not listed, not counted against the limit, never deleted. No input SHALL panic the app. A file is valid if it is at most 64 KiB, has known fields and version, a legal start position, at most 1000 legal plies and a result that fits the last position. Only files named `<16 hex characters>.json` are read, at most 200 entries are examined, and a file that does not parse is renamed to `<name>.damaged` once.

#### Scenario: Truncated, garbage and oversized files

- **WHEN** `games/` holds a truncated file, a file of random bytes and a file of 1 MiB, besides valid ones
- **THEN** the valid games are listed, the three are not, none is deleted, and the app does not crash

#### Scenario: Illegal move or wrong version

- **WHEN** a file's moves contain an illegal move, or its version is not known, or it says `checkmate` for a position that is no checkmate
- **THEN** the file is skipped like a damaged one

#### Scenario: Strange names

- **WHEN** `games/` holds a directory, a link, and files named `x.json` and `../save`
- **THEN** none of them is read or listed

#### Scenario: Unreadable directory

- **WHEN** `games/` cannot be read
- **THEN** the list is empty, the menu works, and games can still be played

### Requirement: Recent games are listed

The list SHALL show the archived games, newest first, eight to a page, with `Newer`, `Older`, `Menu` and the text `Page 2 of 5`. Each row SHALL show the result for the user (`You won — checkmate`, `Draw — stalemate`, `You resigned`, `Not finished`) and, below it, the game (`Stockfish · 1800 · You played White · 31 moves · 30 Dec`). The year is added for another year; a date before 2024-01-01 is left out. The draw texts are those of the game screen.

#### Scenario: A page of games

- **WHEN** 11 games are archived and the user opens `Recent games`
- **THEN** page 1 shows the eight newest, `Page 1 of 2` is shown, `Newer` is inactive and `Older` works, and `Older` shows the other three

#### Scenario: Row texts

- **WHEN** a game as Black at `2100` was lost by checkmate on 28 Dec of this year with 31 plies
- **THEN** the row reads `You lost — checkmate` and `Stockfish · 2100 · You played Black · 16 moves · 28 Dec`

#### Scenario: Unfinished game

- **WHEN** the list shows a game left behind by a new game
- **THEN** its first line reads `Not finished`

#### Scenario: No games

- **WHEN** nothing is archived and the user opens `Recent games`
- **THEN** `No games yet.` and `Menu` are shown, and no error

#### Scenario: Directory unreadable

- **WHEN** `games/` cannot be read
- **THEN** the list reads `Recent games could not be read.` and `Menu` works

#### Scenario: Layout

- **WHEN** the list is rendered at 1404×1872 with a full page
- **THEN** all eight rows, the page text and the buttons are visible, nothing overlaps or scrolls, every row and button is at least 120 px wide and 100 px tall, and paging marks only the rows and the buttons that change for redraw

### Requirement: An archived game is opened in a viewer that cannot change it

Tapping a row SHALL open the game in a viewer at its last move, with the board, marks and move list of that move (the current move highlighted without relying on colour) and the status line `Move 12 of 31` (`Start position` before the first move). The buttons SHALL be `Recent games`, `Start`, `Back`, `Forward`, `End` and `Flip board`; those that cannot act are drawn inactive. The viewer SHALL accept no move or board input and SHALL never change the archive or the saved game.

#### Scenario: Open a game

- **WHEN** the user taps a row of a game of 31 plies
- **THEN** the board shows the final position, the status line shows the result, `Forward` and `End` are inactive, and the last move is highlighted in the move list and marked on the board

#### Scenario: Step back and forward

- **WHEN** the user taps `Back` three times and `Forward` once
- **THEN** the board shows the position after ply 29, the status line reads `Move 29 of 31`, the move list highlights that move, and the saved game and the archive file are unchanged

#### Scenario: Start and End

- **WHEN** the user taps `Start`, then `End`
- **THEN** the board shows the start position with `Start position` and no mark, then the final position

#### Scenario: Only what changed is redrawn

- **WHEN** the user taps `Back` or `Forward` once
- **THEN** only the squares whose piece or mark changed, the two move-list rows, and the status line are marked for redraw, and no full-screen refresh is requested

#### Scenario: Castling and en passant

- **WHEN** a step passes a castling move or an en passant capture
- **THEN** the squares of the king and rook, or of the passed pawn, are marked for redraw as well

#### Scenario: Taps on the board do nothing

- **WHEN** the user taps squares in the viewer
- **THEN** nothing is selected and no state is sent

#### Scenario: Back to the list

- **WHEN** the user taps `Recent games` in the viewer
- **THEN** the list shows the page the game was on

#### Scenario: The file is damaged when it is opened

- **WHEN** the file of a row has become unreadable or damaged since the list was made
- **THEN** the list stays, the game leaves it, and the notice reads `This game could not be read.`

#### Scenario: Hostile commands

- **WHEN** a command names a game id that is not listed, a step outside the game or a wrong type
- **THEN** nothing changes and the app does not panic

#### Scenario: The viewer never wakes the engine

- **WHEN** an archived game is open
- **THEN** no engine process is started by it and no board is read as a move

### Requirement: The stored games are enough for later analysis and puzzles

A stored game SHALL hold everything needed to replay and to analyse it without the saved game: the start position, the full move list, the user's colour, the strength, the result and the reason. The loader SHALL be one function that later changes use, and a later version for another source SHALL add optional fields under a new version without changing version 1.

#### Scenario: A game is read from a file only

- **WHEN** a test loads an archived game from its file with no save file present
- **THEN** it yields the start position, every move as a legal move, the colour, the strength, the result and the reason

#### Scenario: A game from another start position

- **WHEN** a file has a legal `startFen` that is not the standard start position
- **THEN** it is loaded and the viewer shows that position at ply 0
