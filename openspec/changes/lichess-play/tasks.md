# Tasks

Every section leaves `make check` passing (no warning). Nothing in sections 1–8 needs the real
Lichess, a real network, a phone or the tablet: tests use the **local fake Lichess** of task 1.5
(a `TcpListener` on `127.0.0.1` with scripted HTTP/NDJSON replies), recorded NDJSON fixtures, a
fake DNS server, the fake board device and the fake engine. Each task names the spec scenarios
it covers (`capability: scenario`). What only the tablet, the real Lichess, a phone or a board can
show is in section 9 as `Manual:`. Task numbers are referred to from `design.md`. The sections
build on the merged offline MVP and on `offline-mvp` being archived first (its specs are the
base of the added requirements here).

## 1. Dependencies, HTTP client, resolver, fake Lichess

- [ ] 1.1 Fixtures and the first checks of unverified facts. Copy the examples of
  `lichess-org/api` (`doc/specs/examples/`: `board-streamBoardGameState-*`, `stream-gameStart*`,
  `stream-gameFinish*`, `puzzles-getNewPuzzle`, `board-createRealTimeSeek`) into
  `backend/tests/fixtures/lichess/` as NDJSON/JSON. If the sandbox may reach `lichess.org`, fetch
  10 anonymous `GET /api/puzzle/next` responses (one request per second, `User-Agent` set) and
  store them; write a test that, for every stored puzzle, parses `puzzle.fen` with `shakmaty`
  and asserts that the side to move plays `solution[0]` legally and every later solution
  move is legal in turn (this settles "`fen` is the position after `lastMove`", design 16). If
  the network is blocked, say so in the summary and ask for the host with `request_approval`
  (one host, with the reason); do not guess.
- [ ] 1.2 Add dependencies to `backend/Cargo.toml`: `ureq = { version = "=3.6", default-features
  = false, features = ["rustls-no-provider", "rustls-webpki-roots"] }`, `rustls = { version =
  "0.23", default-features = false, features = ["ring", "std", "tls12"] }`, `ring = "0.17"`,
  `qrcodegen = "1.8"`. Verify: `make check` passes (including the `armv7` compile), a release
  build with `RUSTFLAGS="-C target-feature=+crt-static"` for the tablet target succeeds
  with no extra environment variable, and the stripped size growth is recorded in the commit
  message (probe: about +1.5 MB). Add `#![deny(clippy::unwrap_used, clippy::indexing_slicing)]`
  to a new `backend/src/lichess/mod.rs` (and `expect_used` outside tests).
- [ ] 1.3 `lichess::resolve`: the UDP resolver of design 2 (nameservers from `/etc/resolv.conf`,
  A records only, 2 s timeout, 3 tries, name compression handled, response length and loop
  limits, transaction id and question checked) plugged into `ureq`'s `Resolver`; the path of
  `resolv.conf` and the port are parameters. Tests with a fake DNS server on `127.0.0.1`
  (UDP): `lichess-network: Names are resolved without the libc resolver` (a good answer, a truncated
  answer, a compression pointer loop, a wrong transaction id, no answer → error, no panic).
- [ ] 1.4 `lichess::client` and `lichess::ndjson`: the agent (`proxy(None)`,
  `http_status_as_error(false)`, bundled roots, the `ring` provider, `User-Agent`), one-shot
  requests with a 256 KiB body limit, the streaming reader with a 500 ms read timeout
  (recognised by downcasting `ureq::Error::Timeout(PerRead)`), a 256 KiB line limit, a byte
  buffer kept across timeouts, `stop` flag and idle watchdog, and the `NetError` enum (its
  `Display` never holds a URL, header or body). Redirects off. `Token` type (redacting `Debug`,
  no `Display`). Tests against the fake server (task 1.5): `lichess-network: A line arrives in two
  parts`, `Hostile lines` (300 KiB line, invalid UTF-8, wrong shapes, `null`, ten bad lines fail the
  stream), `Server error text`, a stream cancelled by the `stop` flag closes the TCP connection within
  1 s (the fake server logs the close), the `User-Agent` and `Authorization` assertions of
  `lichess-network: Only the fake server is contacted in tests`, and the TLS-time-error mapping
  (a unit test of the mapping function, `Wrong date on the tablet`).
- [ ] 1.5 `backend/tests/support/fake_lichess.rs` (std only): scripted routes, chunked NDJSON
  streams with delays and keepalive lines, a pause longer than the read timeout, a drop mid-line,
  statuses `401`/`429` (`Retry-After`)/`500`, a request log (method, path, query, headers,
  body, close times), a `/oauth` page that returns `redirect_uri` and `state` and a `/api/token`
  that verifies PKCE (`S256`) and the `redirect_uri`. `Settings` gets `lichess_url` (default
  `https://lichess.org`, override `PAPERCHESS_LICHESS_URL` only for `http://127.0.0.1:<port>` or
  `http://localhost:<port>`) and `LichessTimings` (read timeout, idle limit, backoff base, auth
  limits; short values in tests). Tests: `lichess-network: A foreign override is ignored`, and the
  fake server's own self-test (it answers a request and a stream).
- [ ] 1.6 The network inbox: `Net` handle with the bounded channel (256), the wake pipe
  (`pipe2`, added to `wait_for`), generations, one-shot worker with a queue of 4 and priority for
  moves, and `Backoff` (pure, 1/2/4/8/16/30 s ±20 %, reset after 60 s up). The controller loop drains the inbox
  and includes the next due time in `wait()`. Nothing is created until sign-in or a stored marker.
  Tests: `lichess-network: A flood of lines` (10,000 lines, ordered, bounded, a command answered within
  200 ms), `Stale events are dropped`, `Requests are serial`, the `Backoff` table, and
  `lichess-auth: Offline start without a token` (no thread, no socket: assert through a counter in `Net`).
  `make check` and the existing offline integration tests still pass unchanged.

## 2. Sign-in

- [ ] 2.1 `lichess::oauth`: PKCE (`verifier`, `challenge` with `ring::digest`, `state`, `nonce` from
  `ring::rand`, base64url without padding, the authorize URL builder with percent-encoding), the
  session struct. Unit tests with known vectors (RFC 7636 appendix B for the S256 pair) and
  `lichess-auth: The short address redirects` (the URL has every parameter, the exact scopes).
- [ ] 2.2 The listener (`li-auth` thread): bind `0.0.0.0:0`, the routes `/s/<nonce>` and
  `/callback`, size limits, the 2 s deadline, the 5-minute session, `local_addr()` as the redirect
  host, the static page headers, close after the first valid callback / cancel / timeout, the
  UDP-connect trick for the LAN address and the fixed `10.11.99.1`. Tests with a plain `TcpStream`
  as browser, injected clock for the 5 minutes and the 60 s hint: `lichess-auth: A phone on Wi-Fi`,
  `A computer on the USB cable` (connect to `127.0.0.1` and assert the redirect host), `Wrong nonce`,
  `The callback closes the listener`, `Wrong state is ignored`, `Junk requests`, `The user cancels on
  Lichess`, `The session times out`, `Cancel`, `The phone is not on the same network`, `The listener
  cannot start` (port taken is not enough on port 0: inject a failing bind), `The tablet has no
  network address` (inject a failing route lookup).
- [ ] 2.3 Token exchange, token file and account name: `POST /api/token`, validation of the token
  (charset, `Bearer`, 1024 chars), `lichess-token` written `0600` through temp + `fsync` + rename (shared
  `store.rs` helper; `save.rs` untouched), the strict loader (≤ 4 KiB, mode fix, damaged → delete),
  `expires`, `GET /api/account` for the name, `Token` redaction. Tests: `lichess-auth: Successful
  sign-in` (end to end through the fake `/oauth`, listener and `/api/token`, file mode `0600`),
  `The exchange fails`, `PKCE is verified by the fake server`, `A token file with wide permissions`, `A
  damaged token file`, and **`The token never leaks`** (run the controller with a canary token through
  401/429/500/dropped connection/bad JSON; capture stderr by running the backend as a subprocess and
  grep it and the data directory).
- [ ] 2.4 Sign-out, expiry and revocation: `DELETE /api/token`, file deleted in every case,
  `401` handling (streams stopped, marker kept), the `expires` check at start, the command
  refusals while a game is open. Tests: `lichess-auth: Sign-out with a connection`, `Sign-out without a
  connection`, `Sign-out during a game` (after section 4 exists, assert here with a stub open game),
  `The token expired`, and `The token is revoked during a game` (finished in 4.6 once games exist).
- [ ] 2.5 QR: `lichess::qr` builds the 33×33 matrix as rows of `0`/`1` from `qrcodegen` (ECC M).
  Tests: the matrix of a fixed text equals `qrcodegen`'s, size 33 for a 50-character URL, finder
  patterns present, and a URL too long for version 4 still encodes (larger size) without panic.
- [ ] 2.6 State message and texts: `screen` and `lichess` fields (menu, signIn), the commands
  `lichess`, `lichessBack`, `signIn`, `signInCancel`, `signOut`; `texts.rs` constants for every text
  of design 14 (menu, sign-in, token, rate-limit); `Mode` in the controller with the offline
  paths unchanged. Tests: every text constant equals its spec string (`lichess-auth` and
  `lichess-network` scenarios that name a text), `The menu alone opens nothing`, `The sign-in screen`
  (state contents), `lichess-network: Rate limited…` text rounding (`about 1 min`, `about 3 min`).
- [ ] 2.7 Frontend: `State.js` accepts `screen` and `lichess` (bounds: 33 rows of 33 chars, 300-char
  texts, known phases only), `Backend.qml` unchanged except for the new types, `LichessMenu.qml`,
  `SignInScreen.qml` with `Qr.js` (runs of dark modules → `Rectangle`s, 14 px per module, 4-module
  margin), the `Lichess` button in the offline row (`Texts.js` strings). QML tests with the
  `FakeBackend`: `game-screen: The button row`, `A screen is chosen by the backend`, `The QR code`,
  `Hostile state`, the sign-in layout at 1404×1872 (positions of design 14), every button ≥ 120×100,
  and the status line refresh rule (QR drawn once).

## 3. Event stream, seek, resume marker, engine rule

- [ ] 3.1 The Lichess marker `lichess.json` (`store.rs` write, strict loader): `seeking` and `game`
  phases, deletion rules. Tests: `saved-game: The marker follows the game`, `A damaged marker`,
  `A crash while writing the marker`, `A Lichess game never changes the offline save` (bytes and mtime of `save`
  and `save.prev` unchanged: finished in 4.6 with a whole game), `A move in a Lichess game saves nothing offline`.
- [ ] 3.2 Engine rule: `ensure_engine`/`settle`/`restart_engine`/`newGame` guarded by
  `mode == Offline && no marker`; entering `seek` or `puzzle` kills the engine and keeps the offline
  reply pending; leaving runs `settle()`; the startup path skips `settle()` when a marker exists;
  a debug assertion in the loop. Extend `backend/tests/fake_engine.sh` to log every start and
  `go` to `$ENGINE_LOG`. Tests: `engine: The engine is stopped when a seek starts`, `The engine stays off
  after a restart with a running game`, `Offline commands are refused`, `Back to offline play`;
  `The engine stays off for the whole game` and `A puzzle` are completed in 4.6 and 6.3. Also run the
  first one with `/usr/games/stockfish` (skipped with a message when missing).
- [ ] 3.3 The event stream and the seek: start order (marker, event stream `200`, then seek POST),
  the five time controls with the estimate test, `Cancel seek` through the stop flag, the
  late-match abort within 30 s, ignoring unrelated `gameStart`, the 5 s grace after the seek closes,
  the 20-minute limit, the connection-loss path, error mapping (`400`, no connection, `401`, `429`).
  Tests: every scenario of `lichess-seek` (The choices, No Blitz, Waiting, Cancelled with the close
  time ≤ 1 s, A game starts after cancelling, A game started elsewhere is left alone, Matched, The
  seek expires, Nobody in 20 minutes with injected time, The connection drops during the seek, The seek
  request fails, Not signed in or the token is bad, Rate limited).
- [ ] 3.4 Reconnect and the idle watchdog on the event stream, the `RateGate`, and the sleep
  detector (wall vs monotonic clock, injectable). Tests: `lichess-network: A silent connection`,
  `Rate limited while seeking`, `Retry-After is longer`, `The tablet sleeps during a seek`; the
  `Wi-Fi lost` and `server stream ends` scenarios for the game stream are completed in 4.6.
- [ ] 3.5 Frontend: `SeekScreen.qml` (five buttons 1356×150, waiting view, `Cancel seek`, `Back`),
  texts, command wiring. QML tests: `game-screen: The seek choices`, layout positions, no `Back` or `Sign
  out` while open (`Leaving is not offered while a game runs`).

## 4. The game over the Board API, with clocks

- [ ] 4.1 `lichess::wire` types for `gameStart`, `gameFull`, `gameState`, `opponentGone`,
  `account/playing` with the validation of design 5; `lichess::live` (`LiveGame`): rebuild from
  `moves`, both castling notations (match `to_uci(Standard)` or `to_uci(Chess960)`), unsupported
  variants, name sanitising, status → result text. Tests from the fixtures: `lichess-game: A game
  starts`, `The opponent moves`, `Castling in either notation`, `A game the app cannot play`, `Every
  status maps to a text`; `lichess-network: Illegal moves in a game`, `Hostile names`.
- [ ] 4.2 The game stream thread, the controller's `Game` mode, `board_target()`, and the moves:
  optimistic apply, one POST per move, pending until confirmed, `400` revert, retry twice, resend
  after `gameFull` only when the server position is unchanged, `legalMoves` empty while the stream
  is down, promotion picker by touch. Tests: every scenario of `lichess-game: The user's move is sent
  once, and only when allowed` (A move by touch, Not the user's turn, Lichess refuses the move, The move
  cannot be sent at once, Moves while the stream is down, Promotion by touch). Also `lichess-network: Rate limited with a move waiting` (the move waits behind the `RateGate`, is sent once when it opens, the game stream stays open).
- [ ] 4.3 The clock: pure `clock_display(ms) -> (text, next_change)` with the table of design 15,
  interpolation (two plies, running game), `wait()` includes the next change, a state message only
  when a text changes, `0:00` handling and `Time is up — waiting for Lichess.`. Tests: a table test of
  `clock_display` at every band boundary (120 000, 119 999, 97 000, 95 000, 20 000, 19 999, 17 400, 0)
  and `lichess-game`: `Minutes above two minutes`, `Five-second steps`, `Whole seconds at the end`,
  `A server event resets the clock`, `Before both sides have moved`, `Time runs out`,
  `Only the changed box refreshes` (dirty set computed in 4.7).
- [ ] 4.4 Resign, abort (shown while < 2 plies), draw offer/accept/decline, takeback proposals ignored,
  `opponentGone`, the end of the game (marker deleted, `Done`). Tests: `lichess-game: Resign`, `Abort
  early`, `The opponent offers a draw`, `A move lapses the offer`, `The opponent left`, `Done`.
- [ ] 4.5 Resume: at start with a marker, `Resuming your Lichess game…`, `account/playing`, the
  adoption rule for `seeking` (one lobby game), the finished-game path, `404`, no network, a revoked
  token and re-sign-in, the ordering that keeps the engine off. Tests: `lichess-game: The app is closed
  mid-game and started again` (stop the controller, start a new one on the same data directory and
  fake server), `The app crashes right after the match`, `The seek is gone after a restart`, `The game
  ended while the app was closed`, `The game is unknown`, `Restart without a network`, `Restart with a
  revoked token`, `A running game cannot be left` (`Leaving is refused`).
- [ ] 4.6 Failure scenarios of the whole game: `lichess-network: Wi-Fi lost mid-game`, `The server
  stream ends`, `The tablet sleeps mid-game` (injected clocks), `lichess-auth: The token is revoked
  during a game`, `lichess-game: The tablet sleeps mid-game`, the engine test `The engine stays off
  for the whole game`, and `saved-game: Offline game and a Lichess game` (bytes and mtimes).
- [ ] 4.7 Frontend: `LichessGameScreen.qml` at 1404×1872 (opponent bar, 1296 board with 162 px
  squares via `BoardView` size property, own bar, info strip, button row, clock boxes inverted for
  the side to move, confirmations `Resign this game?` and `Abort this game?`), `State.js` fields,
  the dirty set with `clocks` and `infoStrip`. QML tests: `game-screen: Layout`, `Only changed areas
  refresh`, `The running clock is inverted`, all buttons ≥ 120×100, the draw-offer buttons, the result
  and `Done`.

## 5. The board in Lichess games

- [ ] 5.1 `Recognizer::new(accepted, Params)` with `Params { stable, promotion }`; offline keeps
  `(3, QueenByDefault)`; a `promotion needed` result; the position comes from `board_target()`.
  Tests: `chessnut-air: Offline behaviour is unchanged` (all existing recognition tests pass
  unmodified), `Stricter in a game`, `A pawn on the last rank`.
- [ ] 5.2 Sending board moves: the four conditions of design 13, no send while pending or the stream is
  down, the promotion picker/status, the mismatch text with `Your clock is running.`, `Lichess did not
  accept your move. Move the pieces back to match.`, re-anchoring on mode changes. Tests from
  constructed report streams (as the offline tests): every scenario of `lichess-board` (A clean move, A
  reading that flickers, A piece put down and moved on within a second, Pieces in the air, An illegal
  rearrangement, Capture and castling, Not the user's turn, The stream is down, A pawn rests on the last
  rank, The piece is put down, The picker is used, Mismatch on the user's turn, Mismatch on the opponent's
  turn, The user plays on the screen instead, Lichess refuses a board move), `chessnut-air: Entering a
  Lichess game with a board connected`, `Back to offline play`.
- [ ] 5.3 Opponent move lights and unplugging: `Cause::Opponent`, several moves after a reconnect,
  device error handling in game mode, the USB port back to `gadget` (fake role file). Tests:
  `lichess-board: One opponent move`, `Several moves at once after a reconnect`, `Unplugged mid-game`,
  `Connecting a board mid-game`.

## 6. Puzzles

- [ ] 6.1 `lichess::puzzle`: parse and validate (design 16), a pure checker (move i correct if it
  equals `solution[2i]` as a chess move or mates), reply playing, retry. Tests: `lichess-puzzles: A puzzle
  starts` (fixture `ceUYj`), `An unusable puzzle`, `Solving by touch`, `A wrong move`, `Another mating
  move`, `Castling in the solution`, `Try again and next`.
- [ ] 6.2 The request path and errors: `GET /api/puzzle/next?difficulty=normal`, `The fetch fails`,
  `Not signed in, token revoked, rate limited`, `Leaving`; the `puzzle` mode in the controller
  (`Back`, no marker, no save). Tests as named.
- [ ] 6.3 Puzzle on the board and the engine rule: stable 5, reply lit, `A puzzle on the board`
  (`lichess-board: Puzzles use the board the same way`), `engine: A puzzle`, `The app closes mid-puzzle`.
- [ ] 6.4 Frontend: `PuzzleScreen.qml` (board 1404 px, buttons, info line, `Back`), texts, QML tests
  for the layout (design 14) and the buttons.

## 7. Packaging

- [ ] 7.1 `THIRD_PARTY.md` and `licenses/` gain the notices of every new crate (the list from
  `cargo tree --target armv7-unknown-linux-gnueabihf -e normal`: `ureq`, `ureq-proto`, `rustls`,
  `rustls-webpki`, `ring`, `webpki-roots`, `qrcodegen` and the rest); extend
  `scripts/package-test.sh` so it fails when a crate of the tree is missing from the notices; check the
  package build log has no `getaddrinfo` linker warning (the resolver of 1.3 is used and `ToSocketAddrs`
  is not called in `lichess::`); update `docs/packaging.md` (size, dependencies, TLS roots).
  `make check` and `make package` (when its inputs are cached) pass.

## 8. README

- [ ] 8.1 Update `README.md`: what is built (Lichess sign-in, seek, game with clocks, puzzles, the board in
  Lichess), the first-time sign-in steps, the new modules and files (`lichess-token`, `lichess.json`), the
  environment variable `PAPERCHESS_LICHESS_URL` (loopback only, tests), what is not built (the out-of-scope list),
  the status line pointing to section 9 of this change for the checks that need the tablet. Keep "The idea"
  as it is; move the Lichess part from "later" to "built" only after sections 1–7 are merged.

## 9. Manual checks

Each is done on the tablet, with the real Lichess, a phone or a board. None is reported as
verified before someone did it.

- [ ] 9.1 Manual: M1 — the packaged backend makes a TLS connection to `lichess.org` on the tablet
  (bundled roots work, the date is right) and the sign-in screen opens a listener. Settles "bundled CA roots".
- [ ] 9.2 Manual: M2 — name resolution in the static backend on the tablet: with the own resolver `lichess.org`
  resolves; also try a build that uses the libc resolver. If the libc one works, delete the own resolver
  (open question 3). Settles design 2.
- [ ] 9.3 Manual: M3 — a real sign-in from a phone on the same Wi-Fi and from a computer on the USB cable:
  the QR code scans from the e-ink screen, Lichess accepts the `http://<IP>:<port>/callback` redirect and shows the
  insecure-connection warning, the token arrives, `Signed in as <name>` is right. Then a phone on another
  network: the hint text appears after 60 s. Sign out and check that the token is revoked on
  `lichess.org/account/oauth/token`.
- [ ] 9.4 Manual: M4 — a real seek: the seek is cancelled by `Cancel seek` (no game is created, the seek disappears
  on Lichess), and note how long a seek lasts before the server closes it (settles the 20-minute limit).
- [ ] 9.5 Manual: M5 — a real Rapid 10 + 5 game by touch: record the game stream into
  `backend/tests/fixtures/lichess/` (token removed) to check the fixtures; confirm that the game stream sends
  keepalive lines (idle limit, design 3), that the clocks start after both sides moved, that `Abort` is possible
  only before both moved, a draw offer both ways, a resign and the result texts.
- [ ] 9.6 Manual: M6 — a real game on the Chessnut Air: 20 moves with captures, a castle and a promotion; no
  misread move is sent (watch the status and the Lichess move list), castling is accepted by Lichess as `e1g1`, 8 stable
  reports feel right (decide on the confirm tap, open question 6), the opponent's moves light correctly, the board
  pulled out mid-game keeps the game running and the port at `gadget`.
- [ ] 9.7 Manual: M7 — the tablet sleeps (power button) mid-game and during a seek; close the app mid-game and
  start it again; kill the backend (`kill -9`) mid-game and start the app again; switch Wi-Fi off for 2 minutes mid-game.
  Each time the game is found again with the right clocks and no move is lost.
- [ ] 9.8 Manual: M8 — the e-ink screen: clock boxes (once a minute, 5 s, 1 s bands) do not ghost or flash, the
  inverted box is readable, the 1296 board and the 162 px squares are comfortable, the QR code scans, the layout has no overlap.
  Adjust the band table (design 15) if needed.
- [ ] 9.9 Manual: M9 — a puzzle on screen and on the board: five puzzles, one wrong move, one solved, one
  with a promotion and one with castling if available; the opponent's reply is lit.
