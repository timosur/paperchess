# Spec Delta

## Purpose

How the app talks to Lichess: HTTPS and NDJSON streams, reconnecting, rate limits, sleep, and
what it does with everything Lichess sends. Everything from Lichess is untrusted.

## ADDED Requirements

### Requirement: The app talks only to Lichess, only after sign-in, with no telemetry

The backend SHALL connect only to `lichess.org` over HTTPS (certificates checked against the
bundled roots) with `User-Agent: Paperchess/<version> (<repository URL>)`, no proxy, and
no request to any other host. It SHALL send no analytics, crash reports or identifiers. The
environment override `PAPERCHESS_LICHESS_URL` SHALL be accepted only for `http://127.0.0.1:<port>`
or `http://localhost:<port>`.

#### Scenario: Only the fake server is contacted in tests

- **WHEN** the integration tests run with `PAPERCHESS_LICHESS_URL=http://127.0.0.1:<port>`
- **THEN** every request in the fake server's log carries the `User-Agent`, an `Authorization:
  Bearer` header only on requests that need one, and the test machine opened no other connection

#### Scenario: A foreign override is ignored

- **WHEN** `PAPERCHESS_LICHESS_URL=http://example.com` is set
- **THEN** the value is ignored, a log line says so, and the base stays `https://lichess.org`

#### Scenario: localhost and plain http are refused

- **WHEN** `PAPERCHESS_LICHESS_URL` is `http://localhost:8080`, `http://10.0.0.5:8080` or `http://127.0.0.1.evil.example`
- **THEN** the value is ignored and the base stays `https://lichess.org`; a non-HTTPS base other than `http://127.0.0.1:<port>` can not be constructed

#### Scenario: A redirect is not followed

- **WHEN** the fake server answers a request that carries a token with `302` to a second local server
- **THEN** the second server receives no request and no `Authorization` header, and the status is `Could not reach Lichess.`

#### Scenario: Wrong date on the tablet

- **WHEN** the TLS handshake fails because the certificate is not yet valid or expired
- **THEN** the status is `The tablet's date or time looks wrong. Lichess cannot be reached.`

#### Scenario: Names are resolved without the libc resolver

- **WHEN** the backend resolves `lichess.org` against a fake DNS server that answers one A record
- **THEN** it connects to that address, and with a reply that is truncated, has a bad compression
  pointer or a wrong transaction id it fails with `Could not reach Lichess.` and does not panic

### Requirement: Streams are read on their own threads and handed over in bounded batches

Each stream (events, game, seek) and the one-shot request worker SHALL run on its own
thread. Threads SHALL hand events to the controller loop through a channel of at most 256 events and 1 MiB
and wake the loop, and the loop SHALL handle at most 64 events per turn, and the loop SHALL ignore events of an older generation. No more than one
one-shot request SHALL run at a time.

#### Scenario: A flood of lines

- **WHEN** the fake server sends 10,000 lines of 60 KiB in a burst
- **THEN** the bytes waiting in the inbox never exceed 1 MiB and 256 events, no line is lost or reordered, the loop handles at most 64 events per turn, and commands from the frontend and the signal pipe are still answered within 200 ms

#### Scenario: A line arrives in two parts

- **WHEN** the fake server sends half a line, pauses 3 times the read timeout and sends the rest
- **THEN** one event with the whole line is delivered

#### Scenario: Stale events are dropped

- **WHEN** a stream is replaced and its old thread still delivers a line
- **THEN** the line has no effect on the game

#### Scenario: Requests are serial

- **WHEN** a move and a draw offer are queued together
- **THEN** the fake server never sees two one-shot requests at the same time and the move arrives first

### Requirement: Lost streams reconnect with backoff

The controller SHALL restart a failed or closed stream after 1, 2, 4, 8, 16 and then 30 seconds
(±20 %), reset after the stream stayed up 60 s. A stream that delivers nothing for 20 s SHALL be
treated as failed. While no stream is connected the status SHALL say `No connection to Lichess. Reconnecting…`.

#### Scenario: Wi-Fi lost mid-game

- **WHEN** the fake server drops the game stream during a game and refuses new connections for a while
- **THEN** the status is `No connection to Lichess. Reconnecting…`, the retries follow the backoff,
  the clocks keep counting on the display, and when the server answers again the new `gameFull`
  replaces moves and clocks and the status clears

#### Scenario: The server stream ends

- **WHEN** the game stream closes without a final status
- **THEN** the first retry is immediate and the game is read again from `gameFull`

#### Scenario: A silent connection

- **WHEN** no byte arrives on the event stream for 20 s
- **THEN** it is closed and restarted, with the status of the first scenario

### Requirement: The app respects Lichess's rate limits

On an HTTP `429` the app SHALL start no request of any kind for `max(60 s, Retry-After)` (at most 10
minutes), keep open streams, and show `Lichess asked the app to wait. Trying again in about 1 min.`
(minutes rounded up).

#### Scenario: Rate limited while seeking

- **WHEN** the seek request answers `429`
- **THEN** the screen shows `Lichess asked the app to wait. Trying again in about 1 min.`, no further
  request reaches the fake server for 60 s of test time, and the seek is not started by itself

#### Scenario: Rate limited with a move waiting

- **WHEN** a move request answers `429` during a game
- **THEN** the status says the same text, the move is sent once when the wait has passed, and the
  game stream is not closed

#### Scenario: Retry-After is longer

- **WHEN** the `429` carries `Retry-After: 180`
- **THEN** the text says `…in about 3 min.` and nothing is sent for 180 s

### Requirement: Everything from Lichess is validated before it is used

Bodies SHALL be limited to 256 KiB and stream lines to 64 KiB. Parsing SHALL never panic. A FEN
and every move SHALL be validated with the chess library before anything is shown or sent. Text
from Lichess that is shown SHALL be reduced to its documented character set. Server error texts
SHALL never be shown.

#### Scenario: Hostile lines

- **WHEN** the stream delivers a line of 100 KiB, invalid UTF-8, JSON of the wrong shape, a number
  where a string is expected, and `null`
- **THEN** each is dropped, the game stays as it was, nothing panics, and after ten bad lines in a
  row the stream is restarted

#### Scenario: Illegal moves in a game

- **WHEN** `gameFull` holds a move list in which the third move is illegal
- **THEN** the game is not shown, the stream is restarted, and after three bad tries the status is
  `Lichess sent a game the app cannot read.`

#### Scenario: Hostile names

- **WHEN** the opponent's name is `<b>x</b>` or 200 characters long
- **THEN** the screen shows `Opponent`

#### Scenario: Server error text

- **WHEN** a move request answers `400` with `{"error":"<script>"}`
- **THEN** the screen shows `Lichess did not accept your move.` and nothing of the body

### Requirement: A sleeping tablet is noticed

When the wall clock moves more than 3 s further than the monotonic clock between two loop turns, the app SHALL subtract the excess from the interpolated clocks and mark every stream suspect; a suspect stream that delivers no line within 10 s SHALL be restarted. A seek SHALL be declared lost.

#### Scenario: The tablet sleeps mid-game and the connection is dead

- **WHEN** the test clock reports a 10-minute wall-clock jump with no monotonic time passing and the fake server sends nothing afterwards
- **THEN** after 10 s the game stream is restarted, the status is `No connection to Lichess. Reconnecting…` until the new `gameFull` arrives, and the clocks then show the server's values

#### Scenario: The tablet sleeps briefly and the connection survives

- **WHEN** the same kind of jump of 30 s happens and the stream delivers a keepalive line within 10 s
- **THEN** the stream is not restarted and the running clock shows the old value minus 30 s

#### Scenario: A wall-clock step that is not a sleep

- **WHEN** the wall clock steps forward by 1 minute and the stream stays alive
- **THEN** nothing is restarted and the displayed clock is corrected by the next server event (documented false positive)

#### Scenario: The tablet sleeps during a seek

- **WHEN** the same jump happens while a seek is waiting
- **THEN** the seek is closed and the screen shows `The seek ended while the tablet was asleep. Seek again.`
