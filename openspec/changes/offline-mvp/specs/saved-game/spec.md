# Spec Delta

## Purpose

The saved game: the position and history survive closing the app, the tablet sleeping and
crashes, saved after every move by writing a new file and renaming it, and a damaged save file
never panics the app and loses no more than necessary.

## ADDED Requirements

### Requirement: The game is saved after every move

After every move — by the user or the engine — and after take back, resign and new game, the
app SHALL save the game by writing a complete new save file and renaming it over the previous
one, so a crash during saving leaves either the old or the new save, never a half-written one.

#### Scenario: Save after the user's move

- **WHEN** the user plays a move
- **THEN** the save file is replaced (write-then-rename) before the app is ready for the next
  input, and it contains the position after the move

#### Scenario: Crash during saving

- **WHEN** the app or the tablet dies while the new save file is being written
- **THEN** the previous complete save file is still intact and the game continues from it

### Requirement: The game continues after close, sleep or crash

Starting the app SHALL restore the saved game — position, side to move, move list, colour and
strength — so the game continues exactly where it stopped.

#### Scenario: App closed mid-game

- **WHEN** the app is closed after a few moves and started again
- **THEN** the same position, move list and turn are shown, and the user plays on

#### Scenario: Tablet slept mid-game

- **WHEN** the tablet sleeps while the game is open and wakes again
- **THEN** the game is unchanged and playable

#### Scenario: App crashed mid-game

- **WHEN** the app crashes after the user's move was saved and is started again
- **THEN** the game is restored to the last saved state; at most the in-flight engine reply is
  lost

### Requirement: A damaged save file never panics and loses no more than necessary

The app SHALL validate the save file strictly (known format, legal position, consistent move
history). On a damaged file it SHALL fall back to the previous good save if one exists, and to
a new game otherwise, and SHALL report what it did in the status line.

#### Scenario: Save file is truncated

- **WHEN** the save file is found truncated or half-written at start
- **THEN** the app does not crash; if the previous save exists it restores it and shows
  `The saved game could not be read. Started the previous save.`, otherwise it starts a new
  game and shows `The saved game could not be read. Started a new game.`

#### Scenario: Save file contains an illegal position

- **WHEN** the save file parses but its position is not a legal chess position
- **THEN** the app treats it as damaged: the fallback of the scenario above applies and no
  illegal position is ever shown or played

### Requirement: The saved game is the only persistent state

The app SHALL keep its saved game inside the app's own directory on the tablet and SHALL not
depend on any network or account for reading or writing it.

#### Scenario: Saved game without network

- **WHEN** the tablet has no Wi-Fi and the app is started
- **THEN** the saved game loads normally