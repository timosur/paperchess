# Spec Delta

## MODIFIED Requirements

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
