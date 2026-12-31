# Tasks

Every section leaves `make check` passing (no warning). Nothing in sections 0–10 needs the real
Lichess, a phone or the tablet, except the one early gate in 0.3: tests use the **local fake
Lichess** of task 1.3 (a `TcpListener` on `127.0.0.1` with scripted HTTP/NDJSON replies), recorded
fixtures, a fake DNS server, the fake board device and the fake engine. Each task names the spec
scenarios it covers (`capability: scenario`); every scenario is named in the section that makes its
test possible. What only the tablet, the real Lichess, a phone or a board can show is a `Manual:`
check: M0 in section 0 (a gate before any sign-in code) and M1–M9 in section 11. The sections build
on the merged offline MVP and the built change `start-menu`, and on both being archived first, in that
order (their specs are the base of the added requirements here). Task numbers are referred to from `design.md`.

## 0. Verify first (the risky facts, before any Lichess code)

- [x] 0.1 Record what was measured in planning as fixtures and tests (so a change on Lichess's side
  shows up). Copy the examples of `lichess-org/api` (`doc/specs/examples/`: `board-streamBoardGameState-*`,
  `stream-gameStart*`, `stream-gameFinish*`, `puzzles-getNewPuzzle`, `board-createRealTimeSeek`) into
  `backend/tests/fixtures/lichess/`. If the sandbox may reach `lichess.org` (it was reached in planning;
  an approval for `lichess.org:443` exists), fetch 10 anonymous `GET /api/puzzle/next` responses (one request
  per second, `User-Agent` set) and store them; a test parses `puzzle.fen` with `shakmaty` and asserts that the
  side to move plays `solution[0]` legally, every later solution move is legal in turn, and the `lastMove`
  target square is occupied (design 16; planning found 6 of 6). Add an **ignored-by-default** test
  (`cargo test -- --ignored lichess_authorize`) that requests `GET /oauth` with `redirect_uri` set to an `http` LAN
  address (expects `303` to `/login`), `ftp://x/y` (expects `400`) and `javascript:alert(1)` (expects `403`), so the
  facts of design "Facts measured" can be re-checked; it is never part of `make check`. If a host is blocked, ask
  with `request_approval`, one host with the reason.
- [x] 0.2 A probe binary `backend/examples/lichess_probe.rs` (not shipped, built with the same toolchain, target and static flags as the current `make package` (the cross toolchain in the sandbox, not the Toltec image; `crt-static`, no other environment);  `cargo clippy --all-targets`
  covers it in `make check`). It prints one line per check: (a) the clock (`date`) and a TLS handshake plus
  `GET /api/puzzle/daily` to `lichess.org` with the bundled roots; (b) name resolution with the **libc** resolver
  and with a **first version of the own resolver** (a throwaway of about 80 lines, the real one is task 2.1);
  (c) a listener on `0.0.0.0:<port>` that prints each request line it gets and answers `Paperchess probe`, so a
  phone on Wi-Fi can be tried (the USB cable is not used: board decision 2026-12-30). It adds the
  dependencies of task 1.1 (it is the first user of them; 1.1 then only keeps them). `make check` passes.
- [x] 0.3 **Manual: M0 — the gate (done 2026-12-30 on a reMarkable 2, armv7 probe: libc resolution, TLS and a phone over Wi-Fi all work; see `docs/lichess-probe.md`).** The probe result holds only for a build made like the current `make package` (0.2); its libc-resolver result is not valid for any other build, and M0 is rerun if the release build moves to the Toltec image (open question 2 of the offline MVP). Copy the probe to the tablet (`scp`), run it, and record the result in
  `docs/lichess-probe.md` (the tablet's date, the TLS result, libc resolution, own resolution, the listener
  reached from a phone over Wi-Fi). **Sections 2 (task 2.1) and 3 depend on it**, and
  the plan changes as in `design.md` decision 0: libc resolution works → drop task 2.1; both resolutions fail,
  or the listener cannot be reached over Wi-Fi → stop and ask the board member. If there is no tablet at hand, sections 1 and 2.2–2.3 can go ahead, but task
  2.1 and section 3 wait.

## 1. Dependencies, HTTP client and the fake Lichess

- [x] 1.1 Dependencies in `backend/Cargo.toml`: `ureq = { version = "=3.6.1", default-features = false,
  features = ["rustls-no-provider", "rustls-webpki-roots"] }`, `rustls = { version = "0.23",
  default-features = false, features = ["ring", "std", "tls12"] }`, `ring = "0.17"`, `qrcodegen = "1.8"`. A new
  `backend/src/lichess/mod.rs` with `#![deny(clippy::unwrap_used, clippy::indexing_slicing)]`. Verify
  `make check` (including the `armv7` compile), a `crt-static` release build for the tablet target with no extra
  environment variable, and record the stripped size growth in the commit message (probe: about +1.5 MB).
- [x] 1.2 `lichess::client` and `lichess::ndjson`: the agent (`proxy(None)`, `http_status_as_error(false)`,
  `max_redirects(0)`, bundled roots, the `ring` provider, `User-Agent`), a base fixed at construction (HTTPS, or
  `http://127.0.0.1:<port>` only) and a client API that takes **paths, never URLs**; one-shot requests with a
  256 KiB body limit; the streaming reader with a 500 ms read timeout (recognised by downcasting
  `ureq::Error::Timeout(PerRead)`), a **64 KiB** line limit, a byte buffer kept across timeouts, a `stop` flag and
  the idle watchdog; the `NetError` enum (its `Display` never holds a URL, header or body; `Redirect` is a class
  of its own); the `Token` type (redacting `Debug`, no `Display`); the TLS-time-error mapping. Tests against the
  fake server of 1.3: `lichess-network: A line arrives in two parts`, `Hostile lines` (100 KiB line, invalid UTF-8,
  wrong shapes, `null`, ten bad lines fail the stream), `Server error text`, `Only the fake server is contacted
  in tests` (the `User-Agent` and `Authorization` assertions), `A redirect is not followed` (a second loopback
  server sees nothing), `localhost and plain http are refused` (the construction fails; a compile-level check that
  no client function takes a URL), `Wrong date on the tablet` (a unit test of the mapping), and a stream
  cancelled by the `stop` flag closes the TCP connection within 1 s (the fake server logs the close).
- [x] 1.3 `backend/tests/support/fake_lichess.rs` (std only): scripted routes, chunked NDJSON streams with delays
  and keepalive lines, a pause longer than the read timeout, a drop mid-line, statuses `401`/`429` (`Retry-After`)/`500`/
  `302`, a request log (method, path, query, headers, body, close times), a `/oauth` page that returns `redirect_uri` and
  `state`, and a `/api/token` that verifies PKCE (`S256`) and the `redirect_uri`. `Settings` gets `lichess_url`
  (default `https://lichess.org`; override `PAPERCHESS_LICHESS_URL` only for `http://127.0.0.1:<port>`) and
  `LichessTimings` (read timeout, idle limit, backoff base, auth limits; short values in tests). Tests:
  `lichess-network: A foreign override is ignored`, and the fake server's own self-test (it answers a request, a
  stream, a `302`).

## 2. Resolver and the network inbox

- [x] 2.1 ~~`lichess::resolve`: the UDP resolver of design 2
  (nameservers from `/etc/resolv.conf`, A records only, 2 s timeout, 3 tries, name compression handled, response
  length and loop limits, transaction id and question checked) plugged into `ureq`'s `Resolver`; the path of
  `resolv.conf` and the port are parameters. Tests with a fake DNS server on `127.0.0.1` (UDP): `lichess-network:
  Names are resolved without the libc resolver` (a good answer, a truncated answer, a compression pointer loop, a
  wrong transaction id, no answer → error, no panic). If M0 shows libc resolution works, this task is dropped and
  the scenario is removed from the spec in the same pull request that drops it.~~ **Dropped: M0 2026-12-30, libc resolution works** (the scenario `Names are resolved without the libc resolver` is removed from `lichess-network`).
- [x] 2.2 The network inbox: `Net` handle with the bounded channel (256 events and a 1 MiB byte budget), the wake
  pipe (`pipe2`, added to `wait_for`), at most 64 events handled per loop turn, generations, one-shot worker with a
  queue of 4 and priority for moves, and `Backoff` (pure, 1/2/4/8/16/30 s ±20 %, reset after 60 s up). The
  controller drains the inbox and includes the next due time in `wait()`. Nothing is created until sign-in or a
  stored marker; `Controller::net_created()` counts handles. Tests: `lichess-network: A flood of lines` (10,000
  lines of 60 KiB, bytes ≤ 1 MiB, ordered, 64 per turn, a command and the signal pipe answered within 200 ms),
  `Stale events are dropped`, `Requests are serial`, the `Backoff` table, and `lichess-auth: Offline start without a
  token` and `The menu alone opens nothing` (no `Net`, no extra entries in `/proc/self/task` and `/proc/self/fd`).
  The existing offline integration tests pass unchanged.
- [x] 2.3 The `RateGate` and the sleep detector (pure, injectable clocks): a `429` closes the gate for
  `max(60 s, Retry-After)` (cap 10 min, the text rounded up to minutes); wall-clock step vs monotonic step, the
  `slept` offset, suspect streams restarted after 10 s of silence. Tests: `lichess-network: Retry-After is longer`,
  `A silent connection` (an idle event stream), `The tablet sleeps mid-game and the connection is dead`, `The tablet
  sleeps briefly and the connection survives`, `A wall-clock step that is not a sleep` (all three on a stub stream
  with injected clocks). The scenarios that need a seek or a move (`Rate limited while seeking`, `Rate limited with
  a move waiting`, `The tablet sleeps during a seek`, `Wi-Fi lost mid-game`, `The server stream ends`) are tested in
  4.3 and 6.3.

## 3. Sign-in (after M0)

- [x] 3.1 `lichess::oauth`: PKCE (`verifier`, `challenge` with `ring::digest`, `state`, `nonce` from `ring::rand`,
  base64url without padding, the authorize URL builder with percent-encoding), the session struct with the
  pinned address. Unit tests with known vectors (RFC 7636 appendix B for the S256 pair) and the URL's parameters
  and exact scopes (`board:play puzzle:read`).
- [x] 3.2 The listener (`li-auth` thread): bind `0.0.0.0:0`, the routes `/s/<nonce>` and `/callback`, size limits,
  at most 4 connections on short-lived threads with eviction of the oldest connection without a complete request
  line, the 2 s deadline, the 5-minute session, `local_addr()` as the redirect host and the **pin** of the latest
  `/s/` address, the static page headers, close after the first valid callback / cancel / timeout, the UDP-connect
  trick for the LAN address (no USB address: board decision 2026-12-30). Tests with a plain `TcpStream` as browser and injected clocks:
  `lichess-auth: A phone on Wi-Fi`, `A request on another local address`, `Two addresses, one callback` (127.0.0.1 and
  127.0.0.2, a security test of the pin), `A callback on another address`, `Wrong nonce`, `The callback closes the listener`, `Slow clients do
  not block the callback`, `Wrong state is ignored`, `Junk requests`, `The user cancels on Lichess`, `Another error
  from Lichess`, `The session times out`, `Cancel`, `The phone is not on the same network` (the 60 s hint), `The
  listener cannot start` (an injected failing bind), `The tablet has no network address` (an injected failing
  route lookup), `No second device can reach the tablet`.
- [x] 3.3 Token exchange, token file and account name: `POST /api/token` (with the pinned `redirect_uri`),
  validation of the token (charset, `Bearer`, 1024 chars), `lichess-token` written `0600` through temp + `fsync` +
  rename (shared `store.rs` helper; `save.rs` untouched), the strict loader (≤ 4 KiB, mode fix, damaged → delete),
  `expires`, `GET /api/account` for the name (a failure keeps the token and shows `Signed in.`). Tests: `lichess-auth:
  Successful sign-in` (end to end through the fake `/oauth`, listener and `/api/token`, file mode `0600`), `The
  exchange fails`, `The name cannot be fetched`, `PKCE is verified by the fake server`, `A token file with wide
  permissions`, `A damaged token file`, and **`The token never leaks`** (run the backend as a subprocess with a
  canary token through 401/429/500/dropped connection/bad JSON, grep its stderr and the data directory).
- [x] 3.4 Sign-out, expiry and revocation without a game: `DELETE /api/token`, file deleted in every case, `401`
  handling (streams stopped, token file kept), the `expires` check at start. Tests: `lichess-auth: Sign-out with a
  connection`, `Sign-out without a connection`, `The token expired`. (`Sign-out during a game` and `The token is
  revoked during a game` need a game: tested in 6.3.)
- [x] 3.5 QR: `lichess::qr` builds the matrix as rows of `0`/`1` from `qrcodegen` with `minversion = maxversion = 4`
  and error correction M; an error if the text does not fit. Tests: size 33 for the longest possible text
  (`http://255.255.255.255:65535/s/` + 22 characters = 53 bytes) and for a short one, the matrix equals
  `qrcodegen`'s, finder patterns present, a 70-byte text is an error (no panic).
- [x] 3.6 State message and texts: the `lichess` field and the new values of `screen` (lichessMenu, signIn), the commands `lichess`, `lichessBack`,
  `signIn`, `signInCancel`, `signOut`; `texts.rs` constants for every text of design 14 (menu, sign-in, token,
  rate-limit); `Mode` in the controller with the offline paths unchanged. Tests: every text constant equals its spec
  string, `lichess-auth: The sign-in screen` (state contents), `lichess-network: Rate limited…` text rounding (`about 1
  min`, `about 3 min`), `lichess-auth: The sign-in screen` with `Cancel` returning to the menu.
- [x] 3.7 Frontend: `State.js` accepts the new `screen` values and `lichess` (bounds: 33 rows of 33 chars, 300-char texts, known
  phases only), `LichessMenu.qml`, `SignInScreen.qml` with `Qr.js` (runs of dark modules → `Rectangle`s, 14 px per
  module, 4-module margin), the `Play on Lichess` button in `MenuScreen.qml` (`Texts.js` strings). QML tests with the
  `FakeBackend`: `start-menu: The Lichess button`, `No connection from the button`, `game-screen: Back to the start menu`, `A screen is chosen by the backend`, `The QR code`, `Hostile state`,
  the sign-in layout at 1404×1872 (positions of design 14), every button ≥ 120×100, the QR drawn once.

## 4. Event stream, seek, marker, engine rule

- [x] 4.1 The marker `lichess.json` (`store.rs` write, strict loader): `seeking` and `game` phases with `time`,
  `increment`, `rated`, `startedAt`, `lockedFor`, `seenAt`; the pure `lock_limit` and `LockClock` (`advance(mono, wall)`, `restart(now)`, written at creation, every 5 minutes of lock time and at shutdown); the start-up rule (a locking marker keeps the controller out of offline mode; at the limit one `account/playing` deadline check with a 5 s timeout decides, see 6.2). Tests:
  `saved-game: The marker follows the game`, `A damaged marker`, `A crash while writing the marker`, `A lock that has
  ended`; `lichess-game: The lock limits` (table 30/80/140/70/270 min), `An old seeking marker at start`, `An expired
  game marker at start, no network`, `The first state does not wait for the check` (a fake server that answers after 5 s: the first state message arrives within 200 ms, the result follows), `The clock is behind and there is no network`, `The clock jumps forward` (the pure clock with injected times; the deadline outcome is finished in 6.2), `Time counted while the app runs`.
- [x] 4.2 Engine rule and the save guard: `ensure_engine`/`settle`/`restart_engine`/`newGame` guarded by
  offline mode (`Menu`, `Offline`, `LichessMenu` or `SignIn`) and no locking marker; entering `seek` or `puzzle` kills the engine and keeps the offline reply
  pending; leaving runs `settle()`; the startup path skips `settle()` while a locking marker exists; `shutdown()` and
  `save_now()` write only in offline mode and only when the offline game is dirty; a debug assertion in the loop.
  Extend `backend/tests/fake_engine.sh` (pid file `$ENGINE_PIDFILE`, removed by a trap; `go` lines in `$ENGINE_LOG`).
  Tests: `engine: The engine is stopped when a seek starts` (pid file gone and `/proc/<pid>` absent), `The engine stays
  off after a restart with a running game`, `start-menu: A running Lichess game opens before the menu`, `Offline commands are refused`, `Back to offline play`, `The lock ends`;
  `saved-game: A move in a Lichess game saves nothing offline`, `Closing the app during a Lichess game` (socket close and
  SIGTERM), `A failed offline save is still retried`. Also run the first with `/usr/games/stockfish` when present
  (skipped with a message when missing). `The engine stays off for the whole game`, `A puzzle` and `Offline game and a
  Lichess game` are finished in 6.3 and 8.3.
- [x] 4.3 The event stream and the seek: `seekBack` only before the seek request is sent; after it only `seekCancel`; test both. start order (marker, event stream `200`, then seek POST), the `Casual`/`Rated`
  choice sent as `rated=false|true`, the five time controls with the estimate test, `Cancel seek` through the stop flag,
  the late-match abort within 30 s, ignoring unrelated `gameStart`, the 5 s grace after the seek closes, the 20-minute
  limit, the connection-loss path (`The seek was cancelled.`), error mapping (`400`, no connection, `401` and `429`
  delete the marker); reconnect and idle watchdog on the event stream. Tests: every scenario of `lichess-seek` (The
  choices, Choosing rated, Casual is the default, No Blitz, Waiting, Cancelled with the close time ≤ 1 s, A game starts
  after cancelling, A game started elsewhere is left alone, Matched, The seek expires, Nobody in 20 minutes with
  injected time, The connection drops during the seek, The seek request fails, The token is bad, Rate limited), and
  `lichess-network: Rate limited while seeking`, `The tablet sleeps during a seek`.
- [x] 4.4 Frontend: `SeekScreen.qml` (the `Casual`/`Rated` choice 672×120 each, five buttons 1356×150, waiting view,
  `Cancel seek`, `Back`), texts, command wiring. QML tests: `game-screen: The seek choices`, layout positions, `Leaving is
  not offered while a game runs` (with a stub open game state).

## 5. The game over the Board API: model, moves, clocks

- [x] 5.1 `lichess::wire` types for `gameStart`, `gameFull`, `gameState`, `opponentGone`, `account/playing` with the
  validation of design 5; `lichess::live` (`LiveGame`): rebuild from `moves`, both castling notations (match
  `to_uci(Standard)` or `to_uci(Chess960)`), unsupported variants, name sanitising, status → result text. Tests from the
  fixtures: `lichess-game: A game starts`, `A rated game`, `The opponent moves`, `Castling in either notation`, `A game the
  app cannot play`, `Every status maps to a text`; `lichess-network: Illegal moves in a game`, `Hostile names`.
- [x] 5.2 The game stream thread, the controller's `Game` mode, `board_target()`, and the moves: optimistic apply, one
  POST per move, pending until confirmed, `400` revert, the retry rule (twice, then resend only if the server position is
  unchanged), the 3 s wait for the next `gameState` after a `400` that follows a transport error, `legalMoves` empty while
  the stream is down, promotion picker by touch. Tests: `lichess-game: A move by touch`, `Not the user's turn`, `Lichess
  refuses the move`, `The move cannot be sent at once`, `A 400 after a retried move`, `A 400 after a retried move that
  really failed`, `Moves while the stream is down`, `Promotion by touch`; `lichess-network: Rate limited with a move
  waiting`.
- [x] 5.3 The clock: pure `clock_display(ms) -> (text, next_change)` with the table of design 15, interpolation (two
  plies, running game, the `slept` offset), `wait()` includes the next change, a state message only when a text changes,
  `0:00` handling and `Time is up — waiting for Lichess.`. Tests: a table test of `clock_display` at every band boundary
  (120 000, 119 999, 97 000, 95 000, 20 000, 19 999, 17 400, 0) and `lichess-game: Minutes above two minutes`, `Five-second
  steps`, `Whole seconds at the end`, `A server event resets the clock`, `Before both sides have moved`, `Time runs out`.

## 6. The game over the Board API: resign, draw, resume, failures, screen

- [x] 6.1 Resign, abort (shown while < 2 plies), draw offer/accept/decline, takeback proposals ignored, `opponentGone`,
  the end of the game (marker deleted, `Done`). Tests: `lichess-game: Resign`, `The user offers a draw`, `The user declines
  a draw`, `Takeback proposals are ignored`, `Lichess refuses an abort`, `Abort early`, `The opponent offers a draw`, `A move
  lapses the offer`, `The opponent left`, `Done`.
- [x] 6.2 Resume and the lock-out: the deadline check (listed game or `started` stream keeps the lock and resumes it, rechecked every 10 minutes; no token, no network, an error or an unlisted game releases it), `startedAt` of an adopted game from `createdAt` (validated, else the time of adoption, never the seek's time), at start with a locking marker, `Resuming your Lichess game…`, `account/playing`, the
  adoption rule for `seeking` (one lobby game, `rated`, speed, then the stream's clock must match `time`/`increment`), the
  finished-game path, `404`, no network with the lock notice and the runtime deadline, a revoked token and re-sign-in, the
  ordering that keeps the engine off. A sleep longer than the `seeking` lock limit during a seek must not release the lock
  before the event stream reports a match (`poll_lock` runs before `poll_seek`). Tests: `lichess-game: The app is closed mid-game and started again` (stop the
  controller, start a new one on the same data directory and fake server), `The app crashes right after the match`, `The
  seek is gone after a restart`, `A game that is not the seek's`, `The game ended while the app was closed`, `The game is
  unknown`, `Restart without a network`, `Restart with a revoked token`, `No network inside the lock`, `A revoked token
  inside and after the lock`, `The server ends the game first`, `The deadline with the game still listed`, `The deadline with no network`, `A game adopted from a seek` (createdAt 40 minutes ago, missing, invalid, in the future), `Leaving is refused`; `engine: The lock stays while the game is still listed`; `lichess-auth: A locked-out user with
  no second device`.
- [x] 6.3 Failure scenarios of the whole game and the guarantees that need a game: `lichess-network: Wi-Fi lost mid-game`,
  `The server stream ends`, `lichess-game: The tablet sleeps mid-game`; `lichess-auth: The token is revoked during a game`,
  `Sign-out during a game`; `engine: The engine stays off for the whole game`; `saved-game: Offline game and a Lichess
  game` (bytes and mtimes of `save` and `save.prev`).
- [x] 6.4 Frontend: `LichessGameScreen.qml` at 1404×1872 (opponent bar, 1296 board with 162 px squares via a `BoardView` size
  property, own bar, info strip, button row of 4 × 330 px with 12 px gaps, clock boxes inverted for the side to move, the
  **in-place confirm view** `Yes, resign`/`Yes, abort` + `No`, no `MoveList`), `State.js` fields, the dirty set with `clocks`
  and `infoStrip`. QML tests: `game-screen: Layout`, `Only changed areas refresh`, `The running clock is inverted`,
  `Resign confirm view`, `The game ends while asking`, all buttons ≥ 120×100, the draw-offer buttons (672×100), the result
  and `Done`; `lichess-game: Only the changed box refreshes` (the dirty set).

## 7. The board in Lichess games

- [ ] 7.1 `Recognizer::new(accepted, Params)` with `Params { stable, min_ms, promotion }`; offline keeps `(3, 0,
  QueenByDefault)`; a `promotion needed` result; the position comes from `board_target()`. Tests: `chessnut-air: Offline
  behaviour is unchanged` (all existing recognition tests pass unmodified), `Stricter in a game`, `Reports in a burst`, `A pawn
  on the last rank`.
- [ ] 7.2 Sending board moves: the conditions of design 13 (N reports and 700 ms, legal, the user's turn, nothing pending,
  stream up), the promotion picker/status, the mismatch text with `Your clock is running.`, the status priority list, `Lichess
  did not accept your move. Move the pieces back to match.`, re-anchoring on mode changes. Tests from constructed report streams
  (as the offline tests): `lichess-board: A clean move`, `Reports in a burst`, `A reading that flickers`, `A piece put down and
  moved on within a second`, `Pieces in the air`, `An illegal rearrangement`, `Capture and castling`, `En passant`, `Promotion
  with a capture`, `Not the user's turn`, `The stream is down`, `A pawn rests on the last rank`, `The piece is put down`, `The
  picker is used`, `Mismatch on the user's turn`, `Mismatch on the opponent's turn`, `The user plays on the screen instead`,
  `Lichess refuses a board move`, `A lit opponent move with the clock running`, `A lit opponent move and a board that shows
  something else`, `A mismatch and a lost connection`; `chessnut-air: Entering a Lichess game with a board connected`, `Back to
  offline play`.
- [ ] 7.3 Opponent move lights and unplugging: `Cause::Opponent`, several moves after a reconnect, device error handling in game
  mode, the USB port back to `gadget` (fake role file). Tests: `lichess-board: One opponent move`, `Several moves at once after a
  reconnect`, `Unplugged mid-game`, `Connecting a board mid-game`.

## 8. Puzzles

- [ ] 8.1 `lichess::puzzle`: parse and validate (design 16), the recent-id list, a pure checker (move i correct if it equals
  `solution[2i]` as a chess move or mates), reply playing, retry. Tests: `lichess-puzzles: A puzzle starts` (fixture `ceUYj`),
  `An unusable puzzle`, `Solving by touch`, `A wrong move`, `Another mating move`, `Castling in the solution`, `A puzzle seen
  recently`, `Try again and next`.
- [ ] 8.2 The request path and errors: `GET /api/puzzle/next?difficulty=normal` with the token, `The fetch fails`, `Not signed
  in, token revoked, rate limited`, `Leaving` (`puzzleBack`), the `puzzle` mode in the controller (no marker, no save), `The app
  closes mid-puzzle`. Tests as named.
- [ ] 8.3 Puzzle on the board and the engine rule: stable 5 reports and 700 ms, reply lit, the state after a wrong move on the
  board. Tests: `lichess-board: A puzzle on the board`, `lichess-puzzles: A wrong move on the board`, `engine: A puzzle`.
- [ ] 8.4 Frontend: `PuzzleScreen.qml` (board 1404 px, buttons, info line, `Back`), texts, QML tests for the layout (design 14)
  and the buttons.

## 9. Packaging

- [ ] 9.1 `THIRD_PARTY.md` and `licenses/` gain the notices of every new crate (the list from `cargo tree --target
  armv7-unknown-linux-gnueabihf -e normal`); extend `scripts/package-test.sh` so it fails when a crate of the tree is missing from
  the notices; check the package build log has no `getaddrinfo` linker warning when the own resolver is used; update
  `docs/packaging.md` (size, dependencies, TLS roots, the probe result). `make check` and `make package` (when its inputs are cached)
  pass.

## 10. README

- [ ] 10.1 Update `README.md`: what is built (Lichess sign-in, casual or rated seeks, game with clocks, puzzles, the board in
  Lichess), the first-time sign-in steps, the new files (`lichess-token`, `lichess.json`), the environment variable
  `PAPERCHESS_LICHESS_URL` (`http://127.0.0.1:<port>` only, tests), what is not built, the lock-out rule in one sentence, and the
  pointer to section 11 for the checks that need the tablet. Keep "The idea" as it is.

## 11. Manual checks

Each is done on the tablet, with the real Lichess, a phone or a board. None is reported as verified before someone did it. M0 (task
0.3) is the early gate; it is not repeated here.

- [ ] 11.1 Manual: M1 — the packaged backend makes a TLS connection to `lichess.org` on the tablet and the sign-in screen opens a
  listener (the packaged static build, not only the probe).
  On the tablet over Wi-Fi a stream opens over TLS and stays open while idle (the `Slice` timeout).
- [ ] 11.2 Manual: M2 — name resolution in the packaged static backend on the tablet (libc: task 2.1 was dropped after M0).
- [ ] 11.3 Manual: M3 — a real sign-in from a phone on the same Wi-Fi: the QR code scans from the
  e-ink screen, Lichess accepts the `http://<IP>:<port>/callback` redirect and shows the insecure-connection warning, the token
  arrives, `Signed in as <name>` is right. A phone on another network: the hint appears after 60 s. Sign out and check on
  `lichess.org/account/oauth/token` that the token is revoked.
- [ ] 11.4 Manual: M4 — a real seek, casual and rated: `Cancel seek` leaves no ghost seek and no game; note how long a seek lasts before
  the server closes it (settles the 20-minute limit); check that a rated seek really is rated on Lichess.
  `Cancel seek` closes the seek within 1 s on the real Lichess (the stop flag waits for the response headers).
- [ ] 11.5 Manual: M5 — a real Rapid 10 + 5 game by touch: record the game stream into `backend/tests/fixtures/lichess/` (token
  removed); confirm that the game stream sends keepalive lines (idle limit), that the clocks start after both sides moved, that `Abort` is
  possible only before both moved, a draw offer both ways, a resign and the result texts.
- [ ] 11.6 Manual: M6 — a real game on the Chessnut Air: 20 moves with captures, en passant if it comes, a castle and a promotion; no
  misread move is sent, castling is accepted by Lichess as `e1g1`, the 8-report/700 ms rule feels right, the opponent's moves light
  correctly, the board pulled out mid-game keeps the game running and the port at `gadget`.
- [ ] 11.7 Manual: M7 — the tablet sleeps (power button) mid-game and during a seek; close the app mid-game and start it again; `kill -9`
  the backend mid-game and start the app again; Wi-Fi off for 2 minutes mid-game. Each time the game is found again with the right clocks
  and no move is lost; and with the network off, after the lock limit offline play is free again.
- [ ] 11.8 Manual: M8 — the e-ink screen: clock boxes (the minute, 5 s and 1 s bands) do not ghost or flash, the inverted box is readable,
  the 1296 board and the 162 px squares are comfortable, the in-place confirm view, the QR code scans, no overlap. Adjust the band table
  (design 15) if needed.
- [ ] 11.9 Manual: M9 — a puzzle on screen and on the board: five puzzles, one wrong move (on the board too), one solved, one with a
  promotion and one with castling if available; the opponent's reply is lit.
