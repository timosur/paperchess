# Spec Delta

## ADDED Requirements

### Requirement: No move is read while the menu is open

While the menu is open the app SHALL keep a connected board connected and SHALL NOT read moves from it. When the game screen opens, the board SHALL match the game once before a move is read from it, unless Stockfish's move still waits to be made on the board.

#### Scenario: Setting up the pieces in the menu

- **WHEN** a game is in progress, the menu is open, and the user moves pieces on the connected board so that they show a legal move of that game for five seconds
- **THEN** the saved game is unchanged

#### Scenario: Continue with a different board

- **WHEN** the user then taps `Continue`
- **THEN** the move is not played, and the mismatch text is shown after a second

#### Scenario: Start with the pieces set up

- **WHEN** the board shows the starting position and the user taps `Start` as White
- **THEN** the status line reads `Your move — on the board or on the screen.` and a move on the board is played

#### Scenario: Stockfish replied while the menu was open

- **WHEN** Stockfish plays its reply while the menu is open and the user taps `Continue`
- **THEN** the lights show the move, the status line reads `Make Stockfish's move on the board`, and making it brings board and game in sync

## MODIFIED Requirements

### Requirement: The USB port always goes back to `gadget`

The app SHALL ensure the tablet's USB port is in `gadget` role: at every app start, when the
board disconnects, and when the app closes, and SHALL switch it to `host` only when the user
asks to connect the board. Recovery is layered: the backend exits by itself when its socket
closes, the wrapper forwards termination and restores `gadget` when the backend exits, and the
backend dies with its parent; every start restores `gadget` in any case.

#### Scenario: Start after a crash

- **WHEN** the app starts after a crash while the port was left in `host`
- **THEN** the port is in `gadget` before the user can ask to connect the board

#### Scenario: Backend killed

- **WHEN** the backend process is killed while the board is connected
- **THEN** the port ends up in `gadget`: when the backend's parent dies the kernel sends it
  SIGTERM and its handler writes `gadget`, and the start-time restore covers whatever remains

#### Scenario: App closed from the AppLoad UI

- **WHEN** the user closes the app while the port is in `host`
- **THEN** the backend notices the socket closing, the terminate message or the SIGTERM it
  gets from its parent's death, writes `gadget` and exits, and the port is in `gadget` when
  the app is gone

#### Scenario: Board unplugged

- **WHEN** the board's USB cable is pulled while connected
- **THEN** the app switches the port back to `gadget`, the notice line reads
  `Board is not connected. Touch play works.`, and the game continues by touch

#### Scenario: User connects the board

- **WHEN** the user taps `Connect board`, or `Chessnut Air` in the menu
- **THEN** the port switches to `host`, the app waits for the board, and the notice line
  reads `Connecting to the board…`

#### Scenario: Board not found

- **WHEN** the user asked to connect the board and it does not answer in time
- **THEN** the port is back in `gadget`, the notice line reads
  `Board not found. Check the cable. Touch play works.`, and the game continues by touch

#### Scenario: The USB port cannot be switched

- **WHEN** writing `host` to the role file fails after the user asked to connect the board
- **THEN** the port stays as it was, the notice line reads `The USB port could not be switched.`
  and the game continues by touch
- **WHEN** writing `gadget` fails (at start, on a disconnect, on a device error or at exit)
- **THEN** the app writes it again at most once a second until it works, and shows
  `The USB port could not be switched.` as the notice meanwhile (joined with a failed-save
  notice by `  ·  `)
