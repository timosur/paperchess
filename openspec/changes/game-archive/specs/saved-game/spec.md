## ADDED Requirements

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

## RENAMED Requirements

- FROM: `### Requirement: The saved game is the only persistent state`
- TO: `### Requirement: The saved game and the archive live in the data directory`

## MODIFIED Requirements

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
