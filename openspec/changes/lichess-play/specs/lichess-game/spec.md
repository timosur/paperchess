# Spec Delta

## Purpose

Playing a Lichess seek game over the Board API: moves, both clocks, resign, abort and draws,
results, and finding a running game again after the app closed, the tablet slept or the app crashed.

## ADDED Requirements

### Requirement: The game follows the server

The game screen SHALL show the position, the player names and ratings and the clocks as the game
stream says. The position SHALL be rebuilt from the `moves` string of `gameFull` and every `gameState`.
Only `standard` games from the start position SHALL be played.

#### Scenario: A game starts

- **WHEN** `gameFull` arrives for a game in which the user is White, with no moves, opponent `Bob` (1832)
- **THEN** the screen shows `Bob (1832)` above the board, `You (1710)` below it, `Rapid 10 + 5 · casual`
  in the info strip, and the status `Your move.`

#### Scenario: A rated game

- **WHEN** the game was started by a rated seek
- **THEN** the info strip shows `Rapid 10 + 5 · rated`

#### Scenario: The opponent moves

- **WHEN** `gameState` adds `e7e5` to the moves
- **THEN** the board shows the new position, `legalMoves` holds the user's moves and the info strip
  shows the last move

#### Scenario: Castling in either notation

- **WHEN** the stream's move list contains `e1g1` in one test and `e1h1` in another
- **THEN** both produce the same castled position

#### Scenario: A game the app cannot play

- **WHEN** `gameFull` says `variant.key` is `chess960`, or `initialFen` is not `startpos`
- **THEN** the status is `This Lichess game cannot be played here. Open it on lichess.org.`, `Done` is
  shown, and the game marker is deleted

### Requirement: The user's move is sent once, and only when allowed

A move from the screen or the board SHALL be checked against the live position, applied at once
and sent with `POST /api/board/game/{id}/move/{uci}` exactly once. It SHALL be refused when it is not the user's
turn, when an earlier move is still pending, when the game has ended, or when the game stream is not connected.

#### Scenario: A move by touch

- **WHEN** the user taps `e2` and then `e4`
- **THEN** the board shows the move, the fake server receives one `POST …/move/e2e4`, and the move
  stays pending until `gameState` contains it

#### Scenario: Not the user's turn

- **WHEN** a `move` command arrives while the opponent is to move
- **THEN** it is refused, no request is sent, and a state is returned

#### Scenario: Lichess refuses the move

- **WHEN** the move request answers `400`
- **THEN** the position goes back to the server's, and the status is `Lichess did not accept your move.`
  (`Lichess did not accept your move. Move the pieces back to match.` when a board is connected)

#### Scenario: The move cannot be sent at once

- **WHEN** the move request fails twice with a network error and the third try also fails
- **THEN** the status is `Your move was not sent yet. Reconnecting…`; after the next `gameFull`, if the server's
  moves equal the position before the move and it is still the user's turn, the move is sent once more;
  otherwise it is dropped with the status `Your move was not played.`

#### Scenario: A 400 after a retried move

- **WHEN** the first move request failed with a network error and the retry answers `400`, and the next `gameState` contains the move
- **THEN** no error is shown and the move stays played

#### Scenario: A 400 after a retried move that really failed

- **WHEN** the same happens but the next `gameState` or `gameFull` (or 3 s) shows the move is absent
- **THEN** the position goes back to the server's and the status is `Lichess did not accept your move.`

#### Scenario: Moves while the stream is down

- **WHEN** the game stream is down
- **THEN** `legalMoves` is `[]` and a `move` command is refused

#### Scenario: Promotion by touch

- **WHEN** the user moves a pawn to the last rank
- **THEN** the promotion picker opens and the move is sent with the chosen piece, for example `e7e8q`

### Requirement: Both clocks come from the server and are shown in coarse steps

`wtime` and `btime` of `gameFull` and every `gameState` SHALL set the clocks when received. Between events the side to move SHALL be shown counting down, after at least two plies, as `N min` from 120 s, `m:ss` in steps of 5 s down to 20 s, whole seconds below, `0:00` at zero; a message SHALL be sent only when the text changes, and local time SHALL never end the game.

#### Scenario: Minutes above two minutes

- **WHEN** the server says `wtime` 183000 and White is to move after two plies
- **THEN** White's box shows `3 min`, then `2 min` from 4 s of test time and `1:55` from 64 s of test time; exactly one message is sent at each of those two moments and none between them

#### Scenario: Five-second steps

- **WHEN** the running clock stands at 97 s
- **THEN** it shows `1:35`, and changes to `1:30` when it reaches 95 s, 5 s later

#### Scenario: Whole seconds at the end

- **WHEN** the running clock stands at 17.4 s
- **THEN** it shows `0:17`, then `0:16` one second later

#### Scenario: A server event resets the clock

- **WHEN** a `gameState` arrives with `btime` 301000 while Black's box shows `0:59`
- **THEN** Black's box shows `5 min` at once, and White's box is unchanged

#### Scenario: Before both sides have moved

- **WHEN** fewer than two plies were played
- **THEN** neither clock counts down on the display

#### Scenario: Time runs out

- **WHEN** the running clock reaches zero and the server has not ended the game
- **THEN** the box shows `0:00`, the status is `Time is up — waiting for Lichess.`, and the game is not ended
  until `gameState` says `outoftime`, then the result `Time is up — Bob wins.` is shown

#### Scenario: Only the changed box refreshes

- **WHEN** one second passes in the last 20 s
- **THEN** the dirty set holds the clock box of the side to move and nothing else

### Requirement: Resign, abort and draw

`Resign` (with `Resign this game?`) or `Abort` (with `Abort this game?`, shown instead of `Resign` while fewer
than two plies were played) SHALL send `POST …/resign` or `…/abort`. `Offer draw` SHALL send `POST …/draw/yes`.
An opponent's offer (`wdraw` or `bdraw` for the other colour) SHALL show `<name> offers a draw.` with
`Accept draw` (`draw/yes`) and `Decline` (`draw/no`).

#### Scenario: Resign

- **WHEN** the user taps `Resign` and confirms
- **THEN** the fake server receives `POST …/resign` and, after `gameState` with `status: resign` and
  `winner` the opponent's colour, the status is `You resigned — Bob wins.`

#### Scenario: The user offers a draw

- **WHEN** the user taps `Offer draw`
- **THEN** the fake server receives `POST …/draw/yes` and the info strip shows `Draw offered.` until the next `gameState`

#### Scenario: The user declines a draw

- **WHEN** the opponent's offer is shown and the user taps `Decline`
- **THEN** the fake server receives `POST …/draw/no` and the offer buttons are gone

#### Scenario: Takeback proposals are ignored

- **WHEN** `gameState` has `btakeback: true`
- **THEN** no request is sent, nothing is shown, and play continues

#### Scenario: Lichess refuses an abort

- **WHEN** the abort request answers `400`
- **THEN** the status is `Lichess did not accept that. Try Resign.` and the game goes on

#### Scenario: A resign or an abort gets no answer

- **WHEN** the resign or abort request fails with `5xx` or on the network
- **THEN** the status is `Lichess did not answer. Try again.` and the game goes on

#### Scenario: Abort early

- **WHEN** only one ply was played
- **THEN** the button row shows `Abort`, not `Resign`, and after confirming, the game ends with `The game was aborted.`

#### Scenario: The opponent offers a draw

- **WHEN** the user is White and `gameState` has `bdraw: true`
- **THEN** the info strip shows `Bob offers a draw.` with `Accept draw` and `Decline`, and tapping
  `Accept draw` sends `POST …/draw/yes`

#### Scenario: A move lapses the offer

- **WHEN** the user moves while the offer stands and the next `gameState` has no `bdraw`
- **THEN** the offer buttons are gone

#### Scenario: The opponent left

- **WHEN** `opponentGone` says `gone: true`
- **THEN** the status is `Bob has left the game.` and clears when `gone` is `false`

### Requirement: The end of the game shows the result

When `status` is neither `created` nor `started` the game SHALL end: clocks frozen, the marker deleted, `Done` shown, and the status SHALL be the result text for the status and winner.

#### Scenario: Every status maps to a text

- **WHEN** the test feeds each status of the API's `GameStatusName` with both winners
- **THEN** each shows one of: `Checkmate — you win.`, `Checkmate — Bob wins.`, `You resigned — Bob wins.`, `Bob resigned — you win.`, `Stalemate — draw.`, `Draw.`, `Time is up — you win.`, `Time is up — Bob wins.`, `Bob left the game — you win.`, `You left the game — Bob wins.`, `The game was aborted.`, `The game was aborted — a first move was not made in time.`, `Draw — insufficient material.`, `The game ended.` (the right one for the status and winner), and none panics

#### Scenario: Done

- **WHEN** the user taps `Done` after the result
- **THEN** the Lichess menu is shown and the local engine may run again

### Requirement: A running game is found again after the app closed, the tablet slept or the app crashed

Whenever `lichess.json` exists at start, the app SHALL start in the game screen with `Resuming your
Lichess game…`, SHALL NOT start the engine, and with a token SHALL call `GET /api/account/playing`.
The game with the stored id in `nowPlaying` SHALL be continued from `gameFull`.

#### Scenario: The app is closed mid-game and started again

- **WHEN** the controller is stopped during a game and started again with the same data directory
- **THEN** the screen shows `Resuming your Lichess game…`, then the same game with the server's
  moves and clocks, and the user's move can be played

#### Scenario: The app crashes right after the match

- **WHEN** the backend is killed after `lichess.json` held `"phase":"seeking"` and the fake server's
  `account/playing` lists one lobby game
- **THEN** the app adopts it, stores `"phase":"game"` with its id and plays it

#### Scenario: The seek is gone after a restart

- **WHEN** the marker says `seeking` and `account/playing` lists no game
- **THEN** the marker is deleted and the start menu shows `The seek ended when the app closed.`

#### Scenario: A game that is not the seek's

- **WHEN** the marker says `seeking` with `time` 10, `increment` 5, `rated` false, and the only lobby game in `nowPlaying` has `gameFull.clock` 15 + 10, or is rated
- **THEN** the game is not adopted, the marker is deleted and the start menu shows `The seek ended when the app closed.`

#### Scenario: The game ended while the app was closed

- **WHEN** the stored game is not in `nowPlaying` and its stream returns `gameFull` with `status: mate`
- **THEN** the result is shown with `Done`, and the marker is deleted

#### Scenario: The game is unknown

- **WHEN** the stored game is not in `nowPlaying` and its stream answers `404`
- **THEN** the marker is deleted and the start menu shows `That Lichess game is no longer running.`

#### Scenario: Restart without a network

- **WHEN** the marker exists and no connection can be made
- **THEN** the status is `No connection to Lichess. Your game is still running. Trying again…`, the retries
  follow the backoff, the engine is never started, and the offline game is not shown

#### Scenario: Restart with a revoked token

- **WHEN** the marker exists and `account/playing` answers `401`
- **THEN** the sign-in screen shows `Sign in again to continue your Lichess game.`, and after signing in
  the game is continued

#### Scenario: The tablet sleeps mid-game

- **WHEN** the test clock jumps by 10 minutes in a game
- **THEN** the stream is restarted and the clocks show the server's values (see `lichess-network`)

### Requirement: A running seek or game cannot be left, until the lock ends

While a seek is open, or a game is open and its lock has not ended, `lichessBack` SHALL be refused, no `Back to menu` button SHALL be shown and no offline command SHALL be accepted.

#### Scenario: Leaving is refused

- **WHEN** the user sends `lichessBack` during a game
- **THEN** the state is unchanged and no offline command (`newGame`, `takeBack`) changes the offline game

### Requirement: A running game locks offline play only for a bounded time

A `game` marker SHALL lock offline play and the engine until the server confirms the end of the game, or until its observed lock time `lockedFor` reaches `lock_limit` and a deadline check (one `GET /api/account/playing`) cannot confirm that the game is running. A listed game keeps the lock and resumes; no token, no network or an error releases it and deletes the marker. A `seeking` marker lives 25 minutes of `lockedFor`.

#### Scenario: The lock limits

- **WHEN** the limit is computed for 10+0, 10+5, 15+10, 30+0 and 30+20
- **THEN** it is 30, 80, 140, 70 and 270 minutes

#### Scenario: An old seeking marker at start

- **WHEN** the app starts with a `seeking` marker whose lock time is over 25 minutes, with no network
- **THEN** one `account/playing` request fails, the marker is deleted, the start menu is shown with `The seek ended when the app closed.`, and the engine may run

#### Scenario: The marker cannot be written

- **WHEN** a seek starts and `lichess.json` cannot be written
- **THEN** no lock is set, the Lichess menu stays and the notice reads `The game could not be started: the tablet could not save its state.`

#### Scenario: The first state does not wait for the check

- **WHEN** the app starts with a `game` marker and the `account/playing` check takes 5 s
- **THEN** the first state message is sent at once with the locked or resume state, and the result of the check follows as a later state message

#### Scenario: An expired game marker at start, no network

- **WHEN** the app starts with a `game` marker of a 10+5 game whose lock time is over 80 minutes, with no network
- **THEN** one `account/playing` request fails, the marker is deleted, the start menu is shown with `This Lichess game must have ended by now. Open lichess.org to see the result.`, and the pending offline reply is requested from the engine

#### Scenario: The deadline with the game still listed

- **WHEN** the lock time of a 10+5 game reaches 80 minutes and `account/playing` still lists the game
- **THEN** the lock stays, the engine does not run, the game is resumed from `gameFull`, the check repeats after 10 minutes, and the marker is deleted only when the server ends the game

#### Scenario: A full list at the cap

- **WHEN** `account/playing?nb=50` lists 50 other games and not the marker's game, and the lock time has reached the 6 h cap of `lock_limit` (6 h 10 min)
- **THEN** the lock is released and the marker is deleted; before the cap the same answer keeps the lock, because the game may lie beyond the list

#### Scenario: `seekBack` is refused for a seek restored at start

- **WHEN** the app starts with a `seeking` marker, the seek screen is shown and the user sends `seekBack`
- **THEN** nothing changes: the marker stays and the engine stays off, until the 25-minute lock ends or `account/playing` decides

#### Scenario: The deadline with no network

- **WHEN** the lock time of a 10+5 game reaches 80 minutes, the check cannot connect or answers an error, and the game stream is down
- **THEN** the lock is released, the marker is deleted and the game screen shows `This Lichess game must have ended by now. Open lichess.org to see the result.` with `Done`, which leads to the start menu

#### Scenario: The deadline check fails while the game stream is open

- **WHEN** the lock time of a 10+5 game reaches 80 minutes, the check cannot connect or answers an error, and the game stream is open and shows a game that is not over
- **THEN** the lock stays, the marker stays, the engine does not run, and the check is made again after 10 minutes

#### Scenario: No network inside the lock

- **WHEN** the app starts with a `game` marker of a 10+5 game with 5 minutes of lock time, with no network
- **THEN** the screen shows `No connection to Lichess. Your game is still running. Trying again…` with the notice `Offline play will be available again in about 80 min.`, and the engine does not run

#### Scenario: A revoked token inside and after the lock

- **WHEN** `account/playing` answers `401` for a 10+5 game with 5 minutes of lock time
- **THEN** the sign-in screen shows `Sign in again to continue your Lichess game.` and the engine does not run; when the lock time reaches the limit the check fails, the marker is deleted and offline play is free without a sign-in

#### Scenario: The server ends the game first

- **WHEN** the server's `gameState` says the game ended 3 minutes after the start
- **THEN** the marker is deleted at once, long before the limit

#### Scenario: The clock is behind and there is no network

- **WHEN** the wall clock is stuck before `startedAt` (and before `seenAt`), there is no network, and the app runs and is restarted several times
- **THEN** `lockedFor` grows by the monotonic time and never shrinks, and after one `lock_limit` of observed time the check fails and the lock is released

#### Scenario: The clock jumps forward

- **WHEN** the wall clock jumps forward by a day while a 10+5 game's lock time is 5 minutes, with the game still listed
- **THEN** `lockedFor` reaches the limit, the check lists the game and the lock stays; with no network the same jump releases the lock early, which is accepted

#### Scenario: A game adopted from a seek

- **WHEN** a `seeking` marker is adopted and the game's `createdAt` is 40 minutes ago, or is missing or invalid
- **THEN** `startedAt` is that `createdAt`, or the time of adoption when it is missing or invalid, and never the seek's time; `lockedFor` starts at 40 minutes, resp. 0

### Requirement: The lock clock counts observed time

`lock_limit` SHALL be `min(2 × 60 × time + 2 × 300 × increment, 6 h) + 10 min`, and `lockedFor` SHALL grow by the larger of the monotonic time and the forward wall-clock time seen, never by a wall clock that stands still or goes back.

#### Scenario: Time counted while the app runs

- **WHEN** the app runs 10 minutes on the monotonic clock while the wall clock moved 3 minutes forward, then 10 minutes while the wall clock moved 12 minutes
- **THEN** `lockedFor` grew by 10 and then by 12 minutes
