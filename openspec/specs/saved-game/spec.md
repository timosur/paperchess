# saved-game Specification

## Purpose

The saved game: the position and history survive closing the app, the tablet sleeping and
crashes, saved after every move by writing a new file, syncing it, and renaming it, and a
damaged save file never panics the app and loses no more than necessary.

## Requirements

### Requirement: The game is saved after every move

After every move — by the user or the engine — and after take back, resign and new game, the
app SHALL save the game atomically: write the complete new save to a temporary file next to
the save file, sync the file, rename it over the save file, and sync the directory. A crash
during saving SHALL leave either the old or the new save, never a half-written one.

#### Scenario: Save after the user's move

- **WHEN** the user plays a move
- **THEN** the save file is replaced (write, sync, rename, sync directory) before the app is
  ready for the next input, and it contains the position after the move

#### Scenario: Crash during saving

- **WHEN** the app or the tablet dies while the new save file is being written
- **THEN** the previous complete save file is still intact and the game continues from it

### Requirement: A previous save is kept

Before every save the app SHALL rotate the current save file to a backup (`save.prev`), so a
damaged current save can fall back to the state one save earlier. A damaged `save` SHALL
never be rotated into `save.prev`: after a fallback the damaged file is set aside
(moved to `save.damaged`, never deleted), so the good older save survives. A file that is only
unreadable (a permission or I/O error) is left where it is and is never rotated either.

#### Scenario: Rotation happens on every save

- **WHEN** the game is saved twice
- **THEN** the first save's content is found in the backup file and the newest content in the
  save file

#### Scenario: Fallback does not destroy the backup

- **WHEN** the app falls back to `save.prev` because `save` is damaged
- **THEN** the damaged `save` is set aside as `save.damaged` (not deleted), and `save.prev` still
  holds the good older game

### Requirement: A failed save does not stop the game

When writing the save fails (a full disk, a read-only folder), the game SHALL go on and the
screen SHALL show `The game could not be saved. Play continues.` as a notice under the status
line, together with whatever the status line says (a game-over text, for example). The notice
goes away with the next successful save. A damaged `save.prev` SHALL be set aside as `save.damaged` before the
rotation instead of being overwritten.

#### Scenario: The save fails

- **WHEN** the user plays a move and the save file cannot be written
- **THEN** the move is played, the engine answers, and the notice
  `The game could not be saved. Play continues.` shows under the status line until a later save
  succeeds

#### Scenario: The last move of a game cannot be saved

- **WHEN** the move that ends the game cannot be saved
- **THEN** the status line shows the game-over text and the notice shows
  `The game could not be saved. Play continues.`

#### Scenario: The backup is damaged at the next save

- **WHEN** `save.prev` exists and is damaged, and the game is saved
- **THEN** the damaged backup is kept as `save.damaged` and the previous good `save` becomes the
  backup

### Requirement: Missing save files start cleanly

When the backup exists but the current save does not (a crash between the rotation and the
new rename), the app SHALL continue silently from the backup. When neither file exists (first
start), the app SHALL start a new game silently, with no message.

#### Scenario: Only the backup exists

- **WHEN** the app starts and finds `save.prev` but no `save`
- **THEN** the game continues silently from `save.prev`, with no error message

#### Scenario: First start

- **WHEN** the app starts and finds no save files at all
- **THEN** a new game starts silently, with no message

### Requirement: The game continues after close, sleep or crash

Starting the app SHALL restore the saved game — position, side to move, move list, colour and
strength — and show the menu, from which the game continues exactly where it stopped.

#### Scenario: App closed mid-game

- **WHEN** the app is closed after a few moves and started again, and the user taps `Continue`
- **THEN** the same position, move list and turn are shown, and the user plays on

#### Scenario: Tablet slept mid-game

- **WHEN** the tablet sleeps while the game is open and wakes again
- **THEN** the game is unchanged and playable, and the save file still holds the last state

#### Scenario: App crashed mid-game

- **WHEN** the app crashes after the user's move was saved and is started again
- **THEN** the game is restored to the last saved state; at most the in-flight engine reply is
  lost

#### Scenario: Resigned game stays over after restart

- **WHEN** the user resigned, the app is closed and started again, and the user taps
  `Look at the last game`
- **THEN** the game is shown as resigned with `You resigned — Stockfish wins.`, and no move is
  accepted until a new game is started

### Requirement: A damaged save file never panics and loses no more than necessary

The app SHALL validate the save file strictly (known format and version, replayable legal move
history, consistent position). On a damaged, empty or unreadable file it SHALL fall back to
the backup save if one exists, and to a new game otherwise, and SHALL report what it did in
the status line. No malformed input — truncated, garbage, wrong version, illegal move or
oversized — SHALL panic the app.

#### Scenario: Save file is truncated

- **WHEN** the save file is found truncated or half-written at start
- **THEN** the app does not crash; if the backup save exists it restores it and shows
  `The saved game could not be read. Started the previous save.`, otherwise it starts a new
  game and shows `The saved game could not be read. Started a new game.`

#### Scenario: Save file contains an illegal move

- **WHEN** the save file parses as JSON but replaying its moves fails or yields an illegal
  position
- **THEN** the app treats it as damaged: the fallback of the scenario above applies and no
  illegal position is ever shown or played

#### Scenario: Save file has an unknown version or is oversized

- **WHEN** the save file's version is not known to the app or its size exceeds the limit
- **THEN** the app treats it as damaged without panicking and applies the fallback above

### Requirement: The saved game and the archive live in the data directory

The app SHALL keep its saved game and its archive (`games/`, see `game-archive`) in a data directory outside the AppLoad package folder (`/home/root/.local/share/paperchess/` on the tablet, configurable for tests), which survives updating the package, and SHALL need no network or account for them. The directory SHALL be created on the first save. A damaged archive SHALL never change the saved game.

#### Scenario: Saved game without network

- **WHEN** the tablet has no Wi-Fi and the app is started
- **THEN** the saved game loads normally

#### Scenario: Saved game survives a package update

- **WHEN** the AppLoad package folder is replaced by a new version of the package
- **THEN** the saved game and the archived games are still found, because they live outside the folder

#### Scenario: Directory is created on first save

- **WHEN** the app saves for the first time and the data directory does not exist
- **THEN** the app creates it and the save lands in it

#### Scenario: A damaged archive leaves the save alone

- **WHEN** every file in `games/` is damaged
- **THEN** the saved game loads as usual and the menu shows `Continue`

### Requirement: The strength is saved as a number and old levels are migrated

The save file SHALL keep the strength in `strength` as one number: 20 for `Max`, and an Elo from 1320 to 3190. The file version SHALL stay as it is. A save written by an earlier version with the level numbers 2, 6, 11 or 16 SHALL be read as `1320`, `1500`, `1800` or `2100`, and one with 20 as `Max`; the next save SHALL write the new number. Any other number SHALL make the file damaged, as for any damaged save.

#### Scenario: An old save with a level

- **WHEN** the save file holds `"strength": 11` and a legal game
- **THEN** the game loads without a message, plays at `1800`, and the next save holds `"strength": 1800`

#### Scenario: A new save round trip

- **WHEN** a game at `2500` is saved and read again
- **THEN** it has the strength `2500`

#### Scenario: An unknown strength

- **WHEN** the save file holds `"strength": 3`, `"strength": 7`, `"strength": 1000`, `"strength": 3191`, `"strength": -1` or `"strength": "Normal"`
- **THEN** the file is treated as damaged and the fallback of a damaged save applies, without a panic

### Requirement: The save of a new game has the default strength

A new game started when no save can be read SHALL be played at `1800` with the user as White.

#### Scenario: Nothing to restore

- **WHEN** the app starts with no save files
- **THEN** the game it holds is White against `1800`, and the menu shows no `Continue`

### Requirement: A saved game has an identity

The saved game SHALL carry an id of 16 lower-case hexadecimal characters, made when a game starts (first start, new game, rematch) and kept for the whole game, take backs included. A save without an id (written by an earlier version) SHALL still load and SHALL get an id when it is next saved. A save whose id is not 16 hexadecimal characters SHALL count as damaged. The id SHALL be the file name of the game's archive entry.

#### Scenario: A new game gets an id

- **WHEN** the user starts a new game and plays a move
- **THEN** the save file holds an id, and it is the same after the next move and after a take back

#### Scenario: An older save without an id

- **WHEN** the app starts with a save that has no id
- **THEN** the game loads without a message, and the next save holds an id

#### Scenario: An id that is not valid

- **WHEN** the save holds an id with other characters or another length
- **THEN** the save is treated as damaged and the fallback of `A damaged save file never panics and loses no more than necessary` applies
