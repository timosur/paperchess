# Spec Delta

## ADDED Requirements

### Requirement: The board is offered only where the port can be switched

The app SHALL offer connecting the Chessnut Air only on a tablet that has the USB role file of the reMarkable 2. On any other tablet it SHALL NOT show the button to connect the board, SHALL NOT read or write a USB role, and SHALL NOT show `The USB port could not be switched.` or any other board text. The wrapper SHALL likewise write `gadget` only when the role file exists, and SHALL then end silently. Whether the role file exists SHALL be learnt once, at start.

#### Scenario: A tablet without the role file

- **WHEN** the app starts on a tablet where the role file does not exist
- **THEN** the button row has no `Connect board`, nothing is written to any USB file, and the notice line is empty

#### Scenario: A reMarkable 2

- **WHEN** the app starts on a tablet where the role file exists
- **THEN** `Connect board` is shown and the board works as before

#### Scenario: Closing and crashing without the role file

- **WHEN** the app is closed, or the backend is killed, on a tablet without the role file
- **THEN** the wrapper and the backend end without writing a role and without an error message about the USB port

#### Scenario: A command to connect anyway

- **WHEN** the frontend sends `connectBoard` on a tablet without the role file
- **THEN** nothing is written, the board stays disconnected, and the game is unchanged

#### Scenario: A state without the field

- **WHEN** the frontend gets a state without `boardAvailable`, or with a value that is not `true` or `false`
- **THEN** it does not show `Connect board`
