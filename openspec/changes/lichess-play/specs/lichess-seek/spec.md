# Spec Delta

## Purpose

Asking Lichess for a game against a random opponent, casual or rated, in Rapid or Classical, and waiting for it.

## ADDED Requirements

### Requirement: The user picks casual or rated and a time control from five

The seek screen SHALL offer `Casual` / `Rated` (default `Casual`, never remembered) and exactly five time controls as buttons of at least 1356×150 px, each a Rapid or Classical control by Lichess's estimate (480–21599 s). The seek SHALL send `rated`, `time` and `increment` to `POST /api/board/seek`.

#### Scenario: The choices

- **WHEN** a signed-in user taps `Play a game`
- **THEN** the screen shows `Play a game`, `Random opponent · casual`, the choice `Casual` / `Rated` with `Casual` chosen, the five buttons and `Back`

#### Scenario: Choosing rated

- **WHEN** the user taps `Rated`
- **THEN** the line reads `Random opponent · rated`, and tapping `Rapid 10 + 5` sends `time=10`, `increment=5`, `rated=true` to the same endpoint `POST /api/board/seek`

#### Scenario: Casual is the default

- **WHEN** the user leaves the seek screen after choosing `Rated` and opens it again
- **THEN** `Casual` is chosen, and a seek started without touching the choice sends `rated=false`

#### Scenario: No Blitz

- **WHEN** the list is checked by the test
- **THEN** every entry's estimate is between 480 and 21599 seconds

### Requirement: A seek keeps its connection open and can be cancelled

Choosing a time control SHALL first write the `seeking` marker (with `rated` and `startedAt`), open the event stream and wait for `200`, then send `POST /api/board/seek` and keep that connection open. The screen SHALL show `Looking for an opponent…`, the chosen label with its mode and `Cancel seek`. Cancelling SHALL close the seek connection within 1 s.

#### Scenario: Waiting

- **WHEN** the user taps `Rapid 10 + 5`
- **THEN** the fake server sees `GET /api/stream/event` before `POST /api/board/seek` with `time=10`, `increment=5`, `rated=false`, the screen shows `Looking for an opponent…` and `Rapid 10 + 5 · casual`, and the local engine is not running

#### Scenario: Cancelled

- **WHEN** the user taps `Cancel seek`
- **THEN** the fake server logs the seek connection closed within 1 s, the marker is deleted, and the screen shows the choices with `Seek cancelled.`

#### Scenario: A game starts after cancelling

- **WHEN** a `gameStart` for a lobby game with no moves arrives 5 s after the cancel
- **THEN** the app sends `POST /api/board/game/<id>/abort` for it, shows nothing, and the choices stay

#### Scenario: A game started elsewhere is left alone

- **WHEN** a `gameStart` arrives for a game the app never asked for, and no seek was cancelled in the last 30 s
- **THEN** the app ignores it

### Requirement: A match opens the game

A `gameStart` on the event stream during a seek SHALL store the `game` marker (game id, `time`, `increment`, `rated`, `startedAt`) before the game stream is opened, and then show the game screen.

#### Scenario: Matched

- **WHEN** the fake server sends `gameStart` with `game.id` `5IrD6Gzz` while the seek waits
- **THEN** `lichess.json` holds `"phase":"game"`, that id, the time control and `startedAt`, the game stream is requested for it, and the game screen is shown

### Requirement: A seek that ends without a match says so

A seek that is cancelled, expires, fails or loses its connection SHALL end with a clear text, the marker deleted (except after a lost connection, see below) and the choices shown again.

#### Scenario: The seek expires

- **WHEN** the server closes the seek connection and no `gameStart` follows within 5 s
- **THEN** the marker is deleted and the screen shows `No opponent was found. Try again.` with the choices

#### Scenario: Nobody in 20 minutes

- **WHEN** 20 minutes of test time pass while the seek waits
- **THEN** the app closes the seek connection and shows `No opponent was found in 20 minutes. Try again.`

#### Scenario: The connection drops during the seek

- **WHEN** the event stream fails while the seek waits
- **THEN** the seek connection is closed, the screen shows `The seek was cancelled.`, the marker stays (a match may have happened), and after the stream is back the resume rules of `lichess-game` run (a game that did start is found, otherwise the marker is deleted)

#### Scenario: The seek request fails

- **WHEN** the seek request answers `400` or cannot connect
- **THEN** the screen shows `Lichess refused the seek.` or `Could not start the seek. Check the connection.` and the marker is deleted

#### Scenario: The token is bad

- **WHEN** the seek request answers `401`
- **THEN** the `seeking` marker is deleted (nothing is running), the screen shows `Your Lichess sign-in is no longer valid.` with `Sign in again`, and after signing in again the seek screen is shown

#### Scenario: Rate limited

- **WHEN** the seek request answers `429`
- **THEN** the `seeking` marker is deleted, the screen shows `Lichess asked the app to wait. Trying again in about 1 min.` and the choices, and no seek is started by itself
