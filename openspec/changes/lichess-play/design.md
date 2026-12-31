# Design

## Context

The offline MVP is on `main`: one single-threaded controller loop (`backend/src/controller.rs`)
owns the game, the engine, the board link and the AppLoad endpoint and waits with `poll` on the
socket, a signal pipe and the board's usbfs descriptor. The frontend draws one full state
message (`design.md` of `offline-mvp`, decision 9) and holds no chess rules. `AGENTS.md` binds
this change: no engine help in a Lichess game, offline until sign-in, no telemetry, the token in
an owner-only file and out of every log and error text, everything from Lichess untrusted, crates
from crates.io only, no new dependency for a few lines, the USB port back to `gadget`, a saved game
never lost.

Checked on 2026-12-29 (round 2: 2026-12-30). Sources are named in each decision: the Lichess API specification
(`github.com/lichess-org/api`, `doc/specs`, short **API spec**), the Lichess server
(`github.com/lichess-org/lila`, `modules/oauth`, `ui/puzzle`, short **lila**), crates.io
metadata and the crates' source, and probes built in `/tmp` (not in the repository). Things that
could not be checked from the sandbox are marked **(unverified)**; each has a first verifying
task or a `Manual:` check in `tasks.md` (task numbers refer to `tasks.md`).

**Decided by the board member (round 2), recorded here and in the specs:** (1) a seek is casual
or rated, the user picks, default casual; (2) the five time controls stay; (3) the own DNS
resolver is built, conditional on the early probe (decision 0); (4) no sign-in fallback without a
second device; (5) puzzles need sign-in; (6) board moves need N stable reports and a wall-time
minimum, are legal, need no confirm tap, and a pawn on the last rank opens a picker; (7) leaving a
running Lichess game for offline play is blocked, except as in (9); (8) `client_id` is
`paperchess`; (9) the lock-out escape of decision 9.

**Facts measured in the sandbox on 2026-12-30** (round 2, `curl` against `lichess.org`):
`GET /oauth` with `redirect_uri=http://192.168.1.23:41234/callback` answers `303` to `/login`
(accepted; the same for `http://127.0.0.1:…`); `redirect_uri=ftp://x/y` answers `400`;
`redirect_uri=javascript:alert(1)` answers `403`; a scope list `board:play puzzle:read` is
accepted the same way; `GET /api/puzzle/next` without a token answers `200`, with an invalid
bearer token `401`; in 6 of 6 anonymous puzzles the side to move in `puzzle.fen` owns the piece
on the from-square of `solution[0]`, and the `lastMove` target square is occupied (so `fen` is the
position after `lastMove`). `lila` routes `/api/puzzle/next` through `AnonOrScoped(_.Puzzle.Read)`
(`app/controllers/Puzzle.scala`).

## Goals / Non-Goals

**Goals:** sign in from a second device; seek a Rapid or Classical game; play it by touch or
on the Chessnut Air with both clocks; survive close, sleep and crash mid-game; Lichess puzzles;
all of it testable in the sandbox against a local fake Lichess; the local engine provably off.

**Non-Goals:** see `proposal.md` (AI games, challenges, correspondence, game list, Blitz and
faster, chat, analysis, takebacks, claiming wins, puzzle results, publishing).

## Decisions

### 0. Verify first (before any sign-in code)

The riskiest facts are checked first, in `tasks.md` section 0: the sandbox facts above are
recorded as fixtures and tests (task 0.1), and a **probe binary** is run on the tablet
(**Manual M0**, task 0.3). Sections 2 and 3 depend on M0. What changes if it fails:

**M0 result, 2026-12-30 (reMarkable 2, armv7 probe):** libc name resolution works (`resolve-libc` OK in 6 ms),
TLS to `lichess.org` works with the bundled roots (200 in 216 ms), and a phone on Wi-Fi reached the listener.
So **task 2.1 (own resolver) is dropped** and section 3 goes ahead as designed. The USB path was not tried, and
the board member decided that **sign-in works over Wi-Fi only** (no `10.11.99.1`). The aarch64 probe (Paper Pro,
Paper Pro Move, Paper Pure) has not been run on a device.

| M0 result | Consequence |
|---|---|
| (build) | the probe uses the same toolchain, target and static flags as the **current `make package`**, which builds the static backend with the cross toolchain in the sandbox, not in the Toltec image (task 0.2). Its libc-resolver result holds only for that build. M0 is rerun if the release build moves to the Toltec image (open question 2 of the offline MVP) |
| TLS to `lichess.org` works with the bundled roots and the tablet's clock | none |
| TLS fails because the date is wrong | no code change: the text `The tablet's date or time looks wrong. Lichess cannot be reached.` is the answer; sign-in waits for the user to fix the clock |
| TLS fails with the bundled roots although the date is right | stop and ask: the tablet's own store (`rustls-native-certs`, a new dependency) or a bundled `lichess.org` pin become the options |
| libc name resolution works in the static probe | **task 2.1 (own resolver) is dropped**; the `std` resolver is used (this is the better outcome) |
| libc fails, the probe's own resolver works | task 2.1 proceeds as designed |
| both fail (for example no usable `/etc/resolv.conf`) | stop and ask: fixed public DNS servers are a privacy decision for the board member; no Lichess code is merged before that |
| a phone reaches the probe's listener over Wi-Fi | section 3 as designed (the USB cable is not used: board decision 2026-12-30) |
| neither works (AP isolation, a tablet firewall) | stop and ask: the sign-in design has no fallback (decision 4 of the board member); this is a blocker for the board member |

### 1. Shape: modes in the controller, one state message

The controller's `Screen` (`Menu`, `Offline`, from the change `start-menu`) becomes a `Mode` and gains
`LichessMenu`, `SignIn`, `Seek`, `Game`, `Puzzle`. **Offline mode** in this document means `Menu`, `Offline`,
`LichessMenu` or `SignIn`: the start menu, the game against Stockfish, and the two screens that only
lead to Lichess (they hold no game and no lock). The offline `Game` and its save stay in the controller untouched in every mode
(decision 9). The state message of `offline-mvp` stays one flat object, always complete, sent
after every command, and gains one field and new values of another (`State.js` is extended the same way: unknown
values replaced by safe defaults):

- `screen`: `"menu" | "offline" | "lichessMenu" | "signIn" | "seek" | "game" | "puzzle"`. The frontend
  shows the screen the backend names; so a restart lands on the right screen: the
  start menu, or a Lichess game that is still running. An unknown value shows the start menu.
- `lichess`: `null` in offline mode, else an object for the screen (field lists in decision 14).

In `game` and `puzzle` the existing top-level fields (`fen`, `orientation`, `legalMoves`,
`moves`, `status`, `notice`, `board`, `boardWait`, `mismatchSquares`, `lastMove`, `userColour`,
`promotionCorrection`) describe the Lichess game or the puzzle, so `BoardView` and the dirty-set
code are reused. `MoveList` is **not shown** on any Lichess screen (the game screen has no room,
decision 14); `moves` is still sent and the info strip shows the last move. `engine` is `"idle"`
there. New commands (type 1): `lichess` (open the Lichess menu from the start menu), `lichessBack` (to the start menu;
refused while a seek is open, or a game is open and its lock has not ended, decision 9; a puzzle is left
with `puzzleBack` first), `signIn`,
`signInCancel`, `signOut`, `seek` (`{"control":"10+0","rated":false}`; `rated` defaults to
`false`), `seekCancel`,
`resign`, `abort`, `drawOffer`, `drawAccept`, `drawDecline` (`resign` is the existing command,
valid in `game` mode), `done` (leave a finished game or puzzle), `puzzle`, `puzzleNext`,
`puzzleRetry`, `puzzleBack`. `move` and `promote` keep their meaning in `game` and `puzzle`. A command in the
wrong mode is refused and answered with a full state like every refused command today.

### 2. HTTP and TLS client: `ureq` 3 with `rustls` on `ring`, bundled roots

Checked on crates.io (2026-12-29) and by building a probe for `armv7-unknown-linux-gnueabihf`
with `RUSTFLAGS="-C target-feature=+crt-static"`, as `make package` does:

| Crate | Version | Licence | Why |
|---|---|---|---|
| `ureq` | 3.6.1 (2026-12-26, 214 KB source) | MIT OR Apache-2.0 | blocking, no async runtime (the loop has none), `timeout_per_read`, streaming bodies |
| `rustls` | 0.23.49 | Apache-2.0 OR ISC OR MIT | TLS without OpenSSL; default features off, feature `ring` |
| `ring` | 0.17.14 | Apache-2.0 AND ISC | the crypto provider; also SHA-256 and random bytes for PKCE (decision 6), so no `sha2` or `getrandom` |
| `webpki-roots` (via `ureq`) | 1.0.12 | CDLA-Permissive-2.0 | bundled Mozilla CA list |
| `qrcodegen` | 1.8.0 (2022, 15 KB, no dependencies) | MIT | decision 8 |

All are compatible with GPL-3.0 (permissive; CDLA-Permissive-2.0 covers the CA data). The probe
(`ureq` without default features + `rustls`/`ring` + `webpki-roots` + `qrcodegen`) added 30 crates
in total, built for the tablet in about 40 s on a warm cache, **without** any C compiler setting
beyond what the repository's `.cargo/config.toml` already has (`ring` builds its assembly with
`arm-linux-gnueabihf-gcc`), and produced a stripped static binary of **1.84 MB** (whole probe,
so the backend grows by about 1.5 MB). Run natively against `https://lichess.org` the probe got
`200 OK`, so `ring` + `webpki-roots` validate Lichess's certificate.

Choices and why:

- **`ureq`'s default `rustls` feature is not used.** It selects `aws-lc-rs`, which needs a C/CMake
  build per target. The change uses features `rustls-no-provider` and `rustls-webpki-roots`
  and passes the `ring` provider with
  `TlsConfig::builder().unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))`
  (API found in `ureq-3.6.1/src/tls/mod.rs`). `ureq` has `gzip` on by default: switched off.
- **Roots: bundled `webpki-roots`**, not the tablet's store. The tablet's store is
  **(unverified)** (reMarkable OS may have none, or a stale one) and `rustls-native-certs` would
  add a dependency. The cost: the list ages with the app; a new Lichess root needs an app update.
  Task 1.2 pins the dependency, and `Manual:` M1 shows a real TLS handshake on the tablet.
  TLS needs a correct date: a certificate "not yet valid" or "expired" error is shown as
  `The tablet's date or time looks wrong. Lichess cannot be reached.` (decision 11).
- **No proxy.** `ureq` reads `https_proxy` from the environment by default; the sandbox sets one
  (a local-server test got HTTP 403 from the proxy during the probe). The agent is built with
  `.proxy(None)`: the tablet has none and the fake-server tests must not leave the machine.
- **`http_status_as_error(false)`**, so a 429, 401 or 400 is read as a status and its (bounded)
  body, not as an opaque error.
- **A `User-Agent`** of `Paperchess/<version> (<repository URL from the Makefile>)`, as the API
  spec requires ("All requests going to lichess.org MUST include a `User-Agent` header with your
  website URL, or the name of your application, or a contact email"). The repository URL is the
  project's public address, not a person's.
- **Streaming**: `timeout_per_read` is short (500 ms) and a read timeout is **not fatal**: the
  probe showed that after `Err(timeout: per read)` the next `read_line` on the same body
  continues and delivers later lines (verified with `ureq` 3.6.1 against a local server that
  sent a line, paused 3.5 s, sent another). The error is `io::ErrorKind::Other` wrapping
  `ureq::Error::Timeout(Timeout::PerRead)`, to be recognised by downcasting. This gives the
  reader thread a 500 ms rhythm at which it looks at its `stop` flag (so cancelling a seek closes
  the connection within 0.5 s, decision 11) and at an idle watchdog. The reader keeps a byte
  buffer across timeouts, so a line that arrives in two parts is not lost; a line is cut at
  **64 KiB** (decision 5). Task 1.2 turns these two facts into tests against the fake server (a
  line split by a pause longer than the read timeout; stop flag closes the connection).
- **The token goes only to the configured base host, and redirects are off.** The client API
  takes a path, never a URL: the base (`https://lichess.org`, or the loopback override of
  decision 17) is fixed at construction, so a function that sends `Authorization` has no way to
  name another host. `ureq` is built with `max_redirects(0)`; a `3xx` is an error class of its own
  (`NetError::Redirect`) and its `Location` is never followed or logged. Task 1.2 tests both: a
  fake server that answers `302` to a second loopback server, which must see no request, and a
  compile-level check that no client function takes a `&str` URL.
- A non-HTTPS base is refused at construction, except `http://127.0.0.1:<port>` (decision 17).
- Alternatives rejected: `attohttpc` (MPL-2.0, smaller community, no stream API advantage);
  `minreq` (no streaming); own HTTP/1.1 + TLS client (hundreds of lines for chunked decoding,
  redirects and TLS plumbing: not "a few lines"); `reqwest`/`hyper` (async runtime, large).

**Static linking and name resolution.** `make package` links the backend with `crt-static`
(`scripts/package.sh`). In a static glibc binary `getaddrinfo` needs the shared NSS libraries of
the **same glibc version at runtime**; the probe's linker said so
(`Using 'getaddrinfo' in statically linked applications requires at runtime the shared
libraries from the glibc version used for linking`). `AGENTS.md` says the sandbox glibc
(2.41) is newer than the tablet's, so name resolution in the packaged backend is likely to fail
or misbehave **(unverified; settled first by `Manual:` M0, decision 0)**. Decision (board
member, round 2): **build a small own UDP resolver, conditional on M0 — dropped after M0 on 2026-12-30: libc resolution works on the reMarkable 2** (one A query for `lichess.org`, nameservers from `/etc/resolv.conf`, 2 s timeout, 3
tries, parsing hardened as untrusted input, about 120 lines) plugged into `ureq`'s `Resolver`
trait (`ureq-3.6.1/src/unversioned/resolver.rs`; the module is called `unversioned`, so `ureq`
is pinned `=3.6.x` and the adapter is isolated in one file). IPv4 only: IPv6 on the tablet is
unknown **(unverified)** and Lichess has A records. It is justified against "no new dependency
for a few lines": a resolver crate (`hickory-resolver`) is hundreds of KB, while the own code
is small, tested with a fake DNS server, and used instead of the broken libc path. If the probe (M0)
shows that the libc resolver works on the tablet, task 2.1 is dropped and the `std` resolver is used. Tests need no DNS: the fake server is an IP literal.

### 3. Threads and the event loop

The loop stays single-threaded and owns all state. Network I/O is blocking and lives on
**reader threads** that only parse lines into events and hand them over:

```text
 controller loop (main/controller thread; owns engine spawn, game, board, state)
   poll( appload socket, signal pipe, board usbfs fd, wake fd )   timeout = min(next due: engine,
   │                                                              clock display, backoff, auth deadline)
   ├── wake fd readable → drain NetInbox (bounded mpsc, 256 events, handled in order)
   │
   ├── thread "li-events"  GET /api/stream/event          ─┐ one connection each, started and
   ├── thread "li-game"    GET /api/board/game/stream/{id} ├─ stopped by the controller (generation
   ├── thread "li-seek"    POST /api/board/seek            ─┘ number + stop flag)
   ├── thread "li-api"     one-shot requests, one at a time (queue of 4)
   └── thread "li-auth"    sign-in listener (only while signing in)
```

- **Hand-off.** `std::sync::mpsc::sync_channel::<NetEvent>(256)` **and a byte budget of 1 MiB** (an
  atomic counter of the bytes of queued lines; with lines of at most 64 KiB the queue can never
  hold more than 1 MiB). A thread sends with `try_send` in a loop with 50 ms sleeps while its
  `stop` flag is unset and the channel or the budget is full; so a slow
  controller slows the reader (TCP backpressure) instead of growing memory, and a stopped
  thread never blocks. After every successful send the thread writes one byte to a **wake
  pipe** (`pipe2(O_NONBLOCK|O_CLOEXEC)`, like `signals.rs`), whose read end is one more fd in
  `wait_for`. A full pipe is fine (a wake is already pending). The controller drains the pipe and
  then handles **at most 64 events per loop turn**, so the AppLoad socket, the signal pipe and the
  board are looked at every turn even under a flood; the wake fd stays readable while events
  remain, so the next turn continues at once.
- **Events** carry the stream's generation: `Stream { gen, kind: Opened | Line(Value) | Closed |
  Failed(NetError) }`, `Response { id, result }`, `Auth(AuthEvent)`. The controller drops events
  of old generations, so a cancelled seek or a replaced game stream can never act.
- **Reconnecting is the controller's job**, not the thread's: a thread ends on `Closed` or
  `Failed`; the controller keeps `Backoff { attempt, due }` per stream (1, 2, 4, 8, 16, then 30 s,
  ±20 % jitter from `ring::rand`; reset after a stream stayed up 60 s) and starts a new thread when
  due. `Backoff` is a pure struct with unit tests; the loop's `wait()` includes its due time.
- **One request at a time** (API spec, "Rate limiting"): the `li-api` thread executes one
  request at a time. Moves, draw, resign and abort have priority in its queue. The long-lived
  streams (events, game, seek) are separate, as the Board API requires (event stream before
  the seek stream, `POST /api/board/seek` text).
- **Idle watchdog.** Event stream: no byte for 20 s while Lichess sends an empty line every 7 s
  (API spec, `/api/stream/event`) is `Failed(Idle)`. The game stream's keepalive is not
  documented in the spec I read **(unverified)**; the same 20 s is used and `Manual:` M5
  records a real game stream. If it sends none, the limit is raised to 120 s (constant in one
  place). The seek stream gets no watchdog (the event stream beside it detects a dead network).
- **The engine thread rule is untouched**: the engine is started on the controller thread; the
  new threads never spawn processes. The `PR_SET_PDEATHSIG` calls happen before any thread
  exists, as today. `shutdown()` keeps its order (`gadget` first, then board, engine, save) and
  only sets the stop flags; the threads are not joined (the process exits). **`shutdown()` and
  `save_now()` write the offline save only in offline mode and only when the offline game changed
  since its last successful save** (a `dirty` flag set by a failed save); in every Lichess mode they
  write nothing to `save*` (decision 9), on the SIGTERM path and the socket-closed path alike.
- **The `Lichess` module has no global state**: a `Net` handle (threads, inbox, wake fd, base
  URL, timings) is created when the user first opens `Sign in` or when a token is found at
  start, and not before (the "offline until sign-in" rule). The controller counts the `Net` handles it has created
  (`net_created()`), and the tests also read `/proc/self/task` and `/proc/self/fd` to show that
  no thread and no socket exist before sign-in.
- **Injected time.** All timing logic (clock display, backoff, auth deadline, sleep detection)
  is pure functions of `Instant`/`SystemTime` values passed in, so tests need no sleeps; the
  integration tests set short `LichessTimings` (read timeout 50 ms, backoff 20 ms…) through
  `Settings`.
- **Sleep.** Every loop turn compares the wall-clock step with the monotonic step. On Linux
  `CLOCK_MONOTONIC` does not advance in suspend, so after a sleep the wall clock steps by more than
  the monotonic clock. When the excess is more than 3 s the controller (a) adds the excess to a
  `slept` offset that the clock interpolation subtracts (the server's clocks kept running while the
  tablet slept, decision 15), and (b) marks every stream **suspect**: a suspect stream that
  delivers no line (not even a keepalive) within the next 10 s is dropped and restarted (a new
  `gameFull` re-synchronises moves and clocks), a stream that does deliver one stays. The seek is
  declared lost on a sleep (decision 11). **Documented false positive:** a large NTP step of the
  wall clock looks like a sleep; it adjusts the displayed clock until the next server event and
  restarts a stream only when that stream is really silent, which is harmless. Whether the backend
  is frozen or killed during sleep, and whether the clocks behave this way, is **(unverified)** →
  `Manual:` M7.

### 4. What the app asks Lichess (API spec, checked 2026-12-29)

| Purpose | Request | Scope |
|---|---|---|
| authorize | browser: `GET https://lichess.org/oauth?...` | – |
| token | `POST /api/token` (form) | – |
| revoke | `DELETE /api/token` (Bearer) | – |
| who am I | `GET /api/account` | any token |
| ongoing games | `GET /api/account/playing` | any token |
| events | `GET /api/stream/event` (NDJSON) | `board:play` |
| seek | `POST /api/board/seek` (form `time`, `increment`, `rated=true|false`, the same endpoint for both, checked in the API spec `api-board-seek.yaml`: `rated` is a boolean parameter of the one real-time seek schema, default `false`; NDJSON of empty lines; **closing the connection cancels the seek**) | `board:play` |
| game | `GET /api/board/game/stream/{id}` (NDJSON: `gameFull`, `gameState`, `chatLine`, `opponentGone`) | `board:play` |
| move | `POST /api/board/game/{id}/move/{uci}` | `board:play` |
| resign / abort | `POST /api/board/game/{id}/resign`, `/abort` | `board:play` |
| draw | `POST /api/board/game/{id}/draw/yes` (offer, or accept the opponent's), `/draw/no` (decline) | `board:play` |
| puzzle | `GET /api/puzzle/next?difficulty=normal` | `puzzle:read` |

**Scopes: `board:play puzzle:read`.** `board:play` is named by every Board endpoint above
(`api-board-*.yaml`, `api-stream-event.yaml`). `puzzle:read` is the scope the spec names for
`/api/puzzle/next` (`api-puzzle-next.yaml`; `lila` `Puzzle.scala`: `apiNext = AnonOrScoped(_.Puzzle.Read)`).
The call also works without a token (checked: `200`; an invalid bearer gets `401`). **Kept, because
the response differs with a token** (API spec: "If authenticated, only returns puzzles that the
user has never solved before", and `difficulty` is "relative to the authenticated user puzzle
rating, or 1500 if anonymous"), so a 2200-rated or 900-rated user gets fitting puzzles. Sign-in
stays required either way (board member, decision 5). Without `puzzle:read` (M-3 asked for the
minimum) the app would send puzzle requests without a token and get 1500-relative puzzles;
this was open question A, decided: keep. Because results are not reported, Lichess does not learn what was solved
here, so repeats are possible: the app keeps the last 50 puzzle ids in memory and asks once more
(at most twice per tap) when it gets one of them. `puzzle:write` is not requested. `/api/account`, `/api/account/playing` and `DELETE /api/token` need
only a valid token. Scope names and the absence of danger-list scopes are in
`lila modules/oauth/src/main/OAuthScope.scala`.

**Rated or casual (board member, decision 1).** The seek screen has a two-way choice `Casual` /
`Rated`, default `Casual`; it is sent as `rated=false` or `rated=true` to the same endpoint
(`POST /api/board/seek`; `rated` is a boolean of the real-time seek in `api-board-seek.yaml`, default
`false`). No `ratingRange` is sent ("better left empty", API spec). The choice is stored in the
marker (decision 9), shown in the waiting view and the game info strip, and compared when a game is
adopted after a restart. The choice is not remembered between seeks (always starts as `Casual`),
so a rated game is never started by accident.

**Time controls** (the seek screen), each checked against Lichess's classification, which uses
`time × 60 + 40 × increment` seconds: Rapid 480–1499, Classical 1500–21599
(`scalachess core/src/main/scala/Speed.scala`):

| Label | `time` | `increment` | estimate | speed |
|---|---|---|---|---|
| Rapid 10 + 0 | 10 | 0 | 600 | Rapid |
| Rapid 10 + 5 | 10 | 5 | 800 | Rapid |
| Rapid 15 + 10 | 15 | 10 | 1300 | Rapid |
| Classical 30 + 0 | 30 | 0 | 1800 | Classical |
| Classical 30 + 20 | 30 | 20 | 2600 | Classical |

A unit test recomputes the estimate for every entry, so an edit to the list cannot slip into
Blitz (the API says real-time seeks are Rapid, Classical and Correspondence only; Blitz is only
for direct challenges and AI games).

**Rate limits.** API spec: "Only make one request at a time. If you receive an HTTP 429 …
waiting one minute before retrying will be sufficient, but some limits may require longer."
Implementation: a `RateGate` in the controller. A 429 on any request closes the gate for
`max(60 s, Retry-After)` (capped at 10 min); while closed, **no** request is started (queued
requests wait, stream reconnects wait), already open streams are not touched. The user sees
`Lichess asked the app to wait. Trying again in about 1 min.` (rounded up to whole minutes, no
ticking text on e-ink). A game move waiting behind the gate is sent when it opens, and the
status says so. Nothing polls: puzzles are fetched on a tap, the event stream replaces polling,
`account/playing` is called once per start and per resume.

### 5. Untrusted input from Lichess

Everything from Lichess (and the browser during sign-in) is parsed by a validating layer in
`lichess::wire`; nothing else sees raw JSON.

- **Sizes.** One-shot response body: 256 KiB (read with the body limit of `ureq`). One NDJSON
  line: **64 KiB** (a game of 1,000 plies is about 10 KB; `gameFull` with a full move list is far below
  the limit). A stream line over the limit, or a
  non-UTF-8 line, is dropped; ten such lines in a row fail the stream (`Failed(Malformed)`) so the
  app does not read a hostile stream forever. At most 256 events and 1 MiB wait in the inbox (decision 3).
- **Parsing.** `serde_json` into typed structs with `Option` fields and `#[serde(default)]`; unknown
  fields are ignored (Lichess adds fields without notice); wrong types are a parse error of that
  line, never a panic, never `unwrap`. `clippy::unwrap_used` and `indexing_slicing` are denied in
  `backend/src/lichess/` (`#![deny(...)]`).
- **Chess data.** A FEN is parsed with `shakmaty` and must be a legal position before it is shown;
  a move string is matched against `legal_moves()` (matching `to_uci(Standard)` or
  `to_uci(Chess960)`, because the spec says the stream writes castling "King to rook" while
  the Board API takes `e1g1` **(unverified: both forms are accepted, and `e1g1` is sent; M6)**) and is
  applied only if legal. A game whose moves are illegal is **not** shown: the stream is dropped and
  re-read (three bad tries, then `Lichess sent a game the app cannot read.`).
- **Text from Lichess** shown on screen (user names, titles, puzzle ids) is reduced to the
  charset Lichess itself documents (`[A-Za-z0-9_-]`, 2–30 characters for a user name; ids
  `[A-Za-z0-9]{1,12}`), ratings to `0–4000`; anything else is replaced by `Opponent` or omitted.
  Server error texts are **never** shown; the app shows its own texts for each status (400, 401,
  404, 429, 5xx). Text is never put into logs beyond the error class.
- **Token strings** match `^[A-Za-z0-9_]{1,1024}$` (API spec "Token format": tokens match
  `^[A-Za-z0-9_]+$` and "handle at least 512 characters") before they are used in a header.
- **Clock values** are clamped to `0 ..= 24 h` in milliseconds.

### 6. Sign-in: OAuth2 PKCE through a local listener

Sources: API spec "Authorization Code Flow with PKCE" and the OAuth endpoints
(`oauth.yaml`, `api-token.yaml`); `lila modules/oauth/src/main/Protocol.scala` and
`AuthorizationRequest.scala`.

Facts from the sources:

- Lichess supports **unregistered public clients**: "no client authentication, choose any
  unique client id". The only code challenge method is `S256`. **Access tokens last 12 months**
  (`AccessTokenApi.scala`: `expires = nowInstant.plusMonths(12)`; the spec says "expect one
  year"), **no refresh tokens**.
- `redirect_uri` is any absolute URL whose scheme is `http`, `https`, a few app schemes or a
  reverse-domain scheme (`Protocol.scala`, `RedirectUri.from`). An **`http` redirect to a host
  other than `localhost`, `127.0.0.1`, `[::1]` is accepted, but the authorize page shows the
  warning "Does not use a secure connection"** (`modules/oauth/src/main/ui/AuthorizeUi.scala`,
  `prompt.redirectUri.insecure`), and "Not owned or operated by lichess.org" for hosts outside
  Lichess's list. The origin of the redirect is what the user is asked to allow. The app tells
  the user about the warning beforehand (text in decision 14).
- There is no device-code flow, so a second device must reach the tablet, or the tablet must be
  told the code by the user.

**Flow.** All of it runs while the user is on the `signIn` screen; nothing runs before.

1. The user taps `Sign in to Lichess`. The backend creates the session: `verifier` (64 random
   bytes from `ring::rand::SystemRandom`, base64url, 86 chars; RFC 7636 allows 43–128), `challenge =
   base64url(SHA-256(verifier))` (`ring::digest`), `state` (16 random bytes, 22 chars) and `nonce`
   (16 random bytes, 22 chars). Base64url without padding is about 12 own lines (`ureq`'s
   `base64` is a transitive crate, not used directly).
2. It binds **`0.0.0.0:0`** (an OS-chosen port, normally 32768–60999) and starts `li-auth`. If
   the bind fails: `Sign-in could not start on this tablet.`
3. **Addresses shown.** Wi-Fi/LAN address: found by connecting a UDP socket to a public address
   (no packet is sent) and reading `local_addr()`: the address of the default route. There is **no USB
   address** (board decision 2026-12-30: only direct Wi-Fi is supported). The QR code and the one address line encode
   `http://<lan-ip>:<port>/s/<nonce>` (at most 53 characters: an IPv4 address, a port and the nonce). No default route: `The tablet has no network address. Connect it to
   Wi-Fi and try again.` (the token exchange needs the internet anyway).
4. The short URL is served by the tablet: **`GET /s/<nonce>` answers `302` to the long Lichess
   authorize URL**:
   `https://lichess.org/oauth?response_type=code&client_id=paperchess&redirect_uri=<urlenc
   http://IP:PORT/callback>&code_challenge_method=S256&code_challenge=<challenge>&scope=board%3Aplay%20puzzle%3Aread&state=<state>`.
   The long URL would make a QR code of about 65×65 modules, hard to scan from e-ink; the
   short one is **exactly 33×33**: version 4, error correction M (62 bytes of capacity; the longest
   possible text is 53 bytes). The encoder is called with `minversion = maxversion = 4`, so the size is
   always 33; if it returns an error the sign-in fails with `Sign-in could not start on this tablet.`
   (`qrcodegen` measured: size 33 for a 50-character text). **`IP` is the local address of the accepted connection**
   (`TcpStream::local_addr()`), i.e. the address the phone actually used, so no `Host` header is trusted. **The session pins the `redirect_uri` of the latest valid
   `/s/<nonce>` request**, i.e. the address and port that request arrived on. A later `/s/` request
   through another address replaces the pin (the browser will use the redirect of its own last
   request); a callback is accepted **only if it arrives on the pinned local address** (compared with
   the callback connection's `local_addr()`), otherwise it gets `400` and the session stays open. So the
   `redirect_uri` sent to `/api/token` is always the one Lichess redirected to. The first valid
   `/s/<nonce>` request is the "phone reached the tablet" signal (status text changes).
5. The user logs in on Lichess and taps Authorize. Lichess redirects the browser to
   `http://IP:PORT/callback?code=…&state=…` (or `?error=access_denied&state=…`).
6. The listener accepts the callback only if `state` equals the session's (constant-time
   compare, `ring::constant_time`) and it arrives on the pinned address. It answers a small static HTML page (`Paperchess is signed in.
   You can close this page.`; no external resources; `Cache-Control: no-store`, `Referrer-Policy:
   no-referrer`, `Connection: close`) and **closes the listener**. An `error=access_denied` with the
   right state ends the session (`Sign-in was cancelled on Lichess.`); any other `error=…` with the right
   state ends it with `Lichess refused the sign-in. Start again.` (the error text is never shown).
7. The controller sends `POST https://lichess.org/api/token` (form: `grant_type=authorization_code`,
   `code`, `code_verifier`, `redirect_uri` (the exact one used in step 4), `client_id`). Response:
   `{token_type, access_token, expires_in}`. The token is validated (decision 5), written to the
   token file (decision 7), and `GET /api/account` shows `Signed in as <name>.` **If the token exchange
   works and `GET /api/account` fails** (network, `5xx`, bad JSON), the token file **is** written, the
   menu shows `Signed in.` without a name, and the name is fetched the next time the menu opens (a
   `401` there is the usual expired-token path).

**The listener's rules** (all unit-tested with a plain `TcpStream` as the "browser"):

| Rule | Value |
|---|---|
| Accepted requests | `GET /s/<nonce>` and `GET /callback?…` only; any other method → `405`, other path or wrong nonce → `404` |
| Request size | request line ≤ 2 KiB, headers ≤ 8 KiB total → `414`/`431`; the rest is not read |
| Query values | `code` and `state` only in `[A-Za-z0-9_-]`, ≤ 512 chars; anything else → `400` |
| Connections | handled on short-lived threads, **at most 4 at a time**, 2 s deadline each to send the request. When all 4 slots are busy, a new connection **evicts the oldest connection that has not yet sent a complete request line** (and is refused only if all 4 have), so slow clients cannot starve the callback |
| Session lifetime | 5 minutes, then the listener closes (`Sign-in timed out. Start again.`) |
| Close | after the first valid callback, on `Cancel`, on timeout, on app exit |
| Logs | never the request line, never `code`, `state`, `nonce` or the token |

**What an attacker on the same network can and cannot do.**

- *Cannot get the user's token or code.* The code is useless without the `verifier`, which never
  leaves the tablet's memory, and the token is fetched by the tablet over TLS. Someone who sniffs
  the Wi-Fi sees `code` and `state` in the callback (the redirect is plain `http`) but cannot
  exchange the code (PKCE, RFC 7636).
- *Cannot confirm a forged login.* A callback with a wrong or missing `state` is answered `400`
  and ignored; it does not close the session.
- *Can* send junk to the port. Slow or idle connections are evicted in favour of new ones, each costs at
  most 2 s, and at most 4 are served at once, so a callback that arrives fresh is served. A flood of
  *complete, fast* requests (which are answered in milliseconds) is the only thing that could delay
  it; that is a nuisance, visible and harmless (the user taps `Try again`).
- *Can* log the tablet into the **attacker's own** Lichess account if they learn the `nonce`
  (they could open `/s/<nonce>`, log in as themselves and let the browser deliver their code to
  the tablet's `state`). The nonce is 128 bits, shown only on the screen, in the QR and in the
  user's browser history; an attacker on the LAN who cannot sniff it cannot do this, one who can
  sniff it can. The result is limited: the tablet then plays as the attacker's account, and shows
  `Signed in as <name>` so the user can notice, and the user's own account is not touched. The
  app does not need a stronger defence than a visible name; `Manual:` M3 checks the real flow. The sandbox check of 2026-12-30 shows that Lichess accepts the
  `http://<LAN IP>:<port>/callback` redirect up to the login (`303` to `/login`, no error).
- *Cannot* reach anything else: the listener serves two paths and no files.

**Phone not on the same network.** The phone's browser cannot open the address; the tablet sees
no request. After 60 s without any request the screen adds: `Nothing has reached the tablet yet.
Your phone must be on the same Wi-Fi as the tablet.` The session stays open until its 5 minutes are over or `Cancel`. If Wi-Fi
is on but the router isolates clients ("AP isolation"), the same text applies. **There is no
fallback without a second device that can reach the tablet** (board member, decision 4). The probe
M0 shows early whether the listener can be reached at all (decision 0).

Whether the real Lichess authorize page and a phone browser accept `http://<LAN IP>:<port>`
redirects, and what the warning looks like, is **(unverified)** → `Manual:` M3.

### 7. The token file, sign-out, expiry, revocation

- **File** `lichess-token` in the data directory (`/home/root/.local/share/paperchess/`), JSON
  `{"version":1,"token":"…","expires":<unix seconds>}`. It is created with mode `0600` (`OpenOptions::mode`) as
  a temporary file in the same directory, `fsync`ed and renamed, so a crash never leaves a
  half-written token or a world-readable one. It is **not** part of the saved-game files and
  the save code never reads or writes it. On load: size ≤ 4 KiB, strict JSON, token charset
  checked. If the mode has group or other bits it is set to `0600` and loading continues
  (`signed in`, and the log says "token file permissions fixed", no content). A damaged file is
  deleted and the user is signed out.
- **Never in logs, saved games or error texts.** The token is a `Token` type whose `Debug` prints
  `Token(…)` and which has no `Display`; it is put into a request only by the one function that
  builds the `Authorization: Bearer` header. Errors are our own enum (`NetError`), never
  `ureq::Error`'s text (which can include a URL). A test runs the backend with a canary token
  through failing requests (401, 429, 500, dropped connection, bad JSON) and greps its stderr
  and the whole data directory (except the token file) for the canary.
- **Expiry and revocation.** A `401` on any request means the token is no longer valid
  (revoked on lichess.org, expired after 12 months, or the account closed). The controller
  stops all streams, keeps the token file (the user may have a game running), and shows
  `Your Lichess sign-in is no longer valid.` with a `Sign in again` button. A running game's marker
  (decision 9) stays; after signing in again the game is found and continued. `expires` is
  checked at start: a past value shows the same text without a request.
  The expired state is not saved: after a restart the account shows as signed in until the next
  request fails with `401`.
- **Sign-out** is a button in the menu, disabled while a game or seek is open. It sends
  `DELETE /api/token` (Bearer) and **always deletes the file**, also when the request fails.
  Failure text: `Signed out on this tablet. Lichess could not be reached to revoke the token: revoke it at lichess.org/account/oauth/token.`
  If the token file cannot be deleted, nothing else happens: no `DELETE /api/token`, the account
  stays signed in, and the status reads `Could not sign out. Try again.`
  Success: `Signed out.` After sign-out no stream or thread remains and no connection is opened
  until the next sign-in.

### 8. QR code: `qrcodegen`

A QR encoder needs Reed-Solomon coding, mask scoring and format/version bits: roughly 300
lines that have to be right to scan, not "a few lines". `qrcodegen` (MIT, Nayuki's
reference implementation, 15 KB, no dependencies, no `unsafe` need, last release 2022 and
stable by design) is the smaller risk. A probe encoded the 50-character URL (error
correction M) as a 33×33 code. The backend sends the code to the frontend as rows of `"0"`/`"1"`
characters (`lichess.qr`: 33 strings of 33); `Qr.js` turns each row into runs, and QML draws
the dark runs as `Rectangle`s (about 300 items; no `Canvas` or SVG module is assumed to exist in
AppLoad's Qt **(unverified)**). 14 px per module with a 4-module quiet zone gives 574 px. The
test decodes nothing (no decoder in the sandbox): it compares the matrix with `qrcodegen`'s
output for a fixed text and checks the finder patterns; `Manual:` M3 scans the real screen with a phone.

### 9. Saved state, the marker, and the lock-out escape

- **Separate files.** The offline game keeps `save`, `save.prev`, `save.tmp`, `save.damaged`
  exactly as today. Lichess state is `lichess.json` (+ `lichess.json.tmp` during the write):
  ```json
  {"version":1,"phase":"seeking","time":10,"increment":5,"rated":false,"startedAt":1767000000,"lockedFor":0,"seenAt":1767000000}
  {"version":1,"phase":"game","gameId":"5IrD6Gzz","time":10,"increment":5,"rated":false,"startedAt":1767000300,"lockedFor":120,"seenAt":1767000420}
  ```
  `startedAt` is wall-clock Unix seconds (when the seek was sent, resp. the game started on Lichess, see the lock-out escape); `lockedFor` and `seenAt` are the lock clock below. A game's
  moves are **not** stored: the server is the truth and the game stream returns the whole game
  (`gameFull`). Written with the same temp-file/`fsync`/rename sequence as the save (a shared helper
  in a new `store.rs`; `save.rs` is not changed). Strict loading: ≤ 4 KiB, known fields only,
  `gameId` `[A-Za-z0-9]{8}` (Lichess ids are 8 characters; if that proves wrong the check becomes
  `{1,12}`), `time` 1–180, `increment` 0–180, `lockedFor` 0–2 147 483 647, `seenAt` and `startedAt` positive integers, anything else = no marker (nothing is lost: the server
  has the game).
- **The offline `Game` stays in memory and on disk untouched** while Lichess screens are open;
  `changed()` and `save::save` are only called from the offline command paths, which are refused
  outside offline mode. **`shutdown()` and `save_now()` are guarded the same way** (review finding
  M-2): `Controller::shutdown()` calls `save_now()`, and `save()` rotates `save` into `save.prev`;
  both therefore write only in offline mode and only when the offline game changed since its last
  successful save (`dirty`). In `Seek`, `Game` and `Puzzle` they write nothing to
  `save*` (`LichessMenu` and `SignIn` are offline mode: they write as in `Menu`; `enter_seek` saves first and
  stays in the Lichess menu when that fails), on the SIGTERM path, the terminate message and the socket-closed path alike. Tests:
  `save_untouched` (play offline moves, play a Lichess game to the end, assert the bytes and
  modification time of `save` and `save.prev` did not change) and `shutdown_in_lichess_mode`
  (close the socket and send SIGTERM in `Game` mode, same assertion).
- **When the marker is written.** `seeking`: **before** the seek request is sent (so a crash
  between "matched" and "stored" is recoverable). `game`: when `gameStart` arrives and before the
  game stream opens; it replaces `seeking`. **Deleted** when the game's final state arrives
  (status other than `created`/`started`), when a seek is cancelled, expires or fails, when the seek
  request answers `401` or `429` (nothing is running), when `Done` is tapped on an unsupported game,
  and when the lock ends (below). A crash while the result screen is shown restarts into the result
  again (the stream returns the finished game) and then deletes the marker.
- **Resume after close, sleep or crash.** At start, if a valid marker exists **and its lock has not
  ended**, the controller starts in `game` mode, screen text `Resuming your Lichess game…`, **does
  not start the engine** (not even for a pending offline reply: `settle()` is skipped while a locking
  marker exists), and, with a token, calls `GET /api/account/playing`:
  - `phase: game`: the game with the stored id is in `nowPlaying` → open its stream and
    continue. Not in the list → the game has ended or is not this account's: open its stream
    once to show the result if the server still answers it (a finished game's stream returns
    `gameFull` with its final status and closes, API spec "The server closes the stream when the
    game ends, or if the game has already ended"); `404` → delete the marker, go to the start menu with
    `That Lichess game is no longer running.`
  - `phase: seeking`: the seek connection died with the app, so the seek is gone, **but** a
    match may have happened just before. If `nowPlaying` has exactly one game with `source ==
    "lobby"` and `rated` equal to the marker's and a `speed` that fits the marker's time control, the
    app opens its stream as a **candidate**, and adopts it only if `gameFull.clock.initial` and
    `clock.increment` equal the marker's `time` × 60 000 and `increment` × 1 000 ms (**review finding
    m-8**; `account/playing` carries no clock, the stream does); then it stores `phase: game`.
    Otherwise (no game, several, or a mismatch) the marker is deleted and the start menu is shown with
    `The seek ended when the app closed.` **Residual risk:** a second lobby game with the same time
    control, rating mode and moment, started on another device of the same account, could be adopted by
    mistake; it is a game of the same user and the app plays it as theirs.
  - No token (file gone) or `401`: `Sign in again to continue your Lichess game.` and the sign-in
    screen; the marker stays; after sign-in the same steps run.
  - No network: `No connection to Lichess. Your game is still running. Trying again…` with the
    reconnect backoff and the remaining lock time (below).
  - `source`, `gameId`, `isMyTurn`, `rated`, `speed` are fields of `account/playing` (API spec
    `api-account-playing.yaml`); the list is validated like every Lichess response.
  A game started elsewhere (a web game of the same account) is **ignored** unless it is the
  stored id or the seek adoption above: the app has no game list.
- **The lock-out escape (board member, decision 9; tightened in round 3).** A marker locks offline play
  and the local engine only for a bounded time, so a dead network, a revoked token, a stale clock or
  the lack of a second device can never lock the user out for good, **and the lock is never released
  while the app can see that the game is still running**:
  - **Observed time, not the wall clock alone.** The marker holds `lockedFor` (seconds the app has
    seen the lock last) and `seenAt` (wall-clock Unix seconds of the last write). The lock's age is
    `lockedFor`, never `now − startedAt`. It grows by `max(mono_delta, max(0, wall_delta))` on every
    loop turn (so a tablet that sleeps is counted by the wall clock and a wall clock that stands
    still or goes back is counted by the monotonic clock), and at start by `max(0, now − seenAt)`.
    `lockedFor` is written with `seenAt` (temp + `fsync` + rename, never touching `save`) when the marker
    is created, whenever it crosses a multiple of 5 minutes, and at shutdown; a crash loses at most
    5 minutes of the monotonic part, which the wall delta covers when the clock is right. So even a
    clock stuck in the past or set back ends the lock after one `lock_limit` of observed time. A
    clock that **jumps forward** adds the jump and may end the lock early; that is acceptable only
    because of the next rule (the deadline check), which keeps the lock whenever the game is visibly
    still running. A pure `LockClock { locked_for, seen_ms }` with `advance(mono, wall)` and
    `restart(now)` carries all of this and is unit tested without a clock.
  - A `seeking` marker's lock is 25 minutes of `lockedFor` (the 20-minute seek limit of decision 11 plus a
    5-minute grace); a `game` marker's lock is `lock_limit`: `lock_limit = min( 2 × 60 × time +
    2 × 300 × increment, 6 h ) + 10 min`, where 300 is the cap on moves per side that counts for
    increments, 6 h is an absolute cap and 10 min is the grace. Examples: 10+0 → 30 min; 10+5 → 80 min;
    15+10 → 140 min; 30+0 → 70 min; 30+20 → 270 min (a unit test pins this table).
  - **The lock ends when** (a) the server confirms the game has ended (the usual path), or (b)
    `lockedFor` has reached its limit **and the deadline check cannot confirm that the game is
    running**. The deadline check is one `GET /api/account/playing?nb=50` (5 s timeout) made when the limit
    is reached (while running, at the limit; at start, after the first state message; see the next point). If it lists the stored
    game, or the game stream answers `started`/`created`, the lock **stays**, the game is resumed as
    usual, and the check repeats every 10 minutes. If there is no token, no network, a `401`, any
    other error, or the game is not listed, the lock is released: the marker is deleted and the
    engine and the offline game are free again. For a `seeking` marker the same check adopts a game
    that matches the seek (decision 9 adoption rules) and otherwise drops the marker.
    A full list (`nb=50` returns 50 games) that does not contain the game proves nothing, since the game may lie beyond it: such an `Unconfirmed` answer keeps a `game` lock only until the lock's observed time reaches the 6 h cap of `lock_limit` (6 h 10 min); after that the lock is released. A `Listed` answer keeps the lock as before.
    A game that really goes longer than the limit is kept by the check as long as Lichess lists it;
    with no network the app cannot know, which is the accepted cost.
  - **The start-up check never delays the first screen.** At start the backend sends the first state message (the locked or resume state: `Resuming your Lichess game…` with the lock notice) **before** the check; the check runs afterwards and its result is a later state message. Until it resolves the screen shows that locked or resume state.
  - The notice after a release is `This Lichess game must have ended by now. Open lichess.org to see
    the result.` (`The seek ended when the app closed.` for a seeking marker); the marker is deleted
    (not kept to show a result later). At the limit while the app runs, the game screen shows the
    same text and `Done`; the loop's `wait()` includes the next deadline or recheck.
  - **`startedAt` of an adopted game** is the game's own start time from Lichess: `createdAt` of the
    `gameFull` (milliseconds) or of the `nowPlaying` entry, validated (an integer, not more than
    7 days in the past, not in the future by more than 5 minutes). Anything else, or a missing value,
    falls back to the time of adoption. It is **never** the seek's time, so the lock cannot end early.
    The initial `lockedFor` of an adopted game is `clamp(now − startedAt, 0, lock_limit)`; for a game
    started by the app's own seek it is 0 at the `gameStart`.
  - While locked and not connected (no network, `401`, resuming) the status area shows the notice
    `Offline play will be available again in about 80 min.` (minutes left of `lock_limit − lockedFor`,
    rounded up to 10, at most `999`), updated only when the number changes.
  - No second device: sign-in cannot be completed; the user sees the sign-in screen's `Cancel`, which
    returns to the locked game screen; the lock ends by itself as above.

### 10. The engine stays off

- **Rule.** The local engine runs only in offline mode, and only when no **locking** marker exists
  (decision 9: a marker whose lock has ended is deleted, not kept). Entering `seek` or `puzzle` (the
  first tap that can lead to a Lichess game or puzzle) kills the engine process (`Engine::kill`) and
  marks the offline game's reply as pending; leaving to the start menu runs `settle()`, which asks the
  engine again (the same path as "the crash after the user's move" after a restart).
  `ensure_engine()` returns `false` whenever the mode is not offline or a locking marker exists, so no code path can
  start it; `settle()` is guarded the same way, and `restart_engine` and `newGame` are refused outside
  offline mode.
- **Leaving is blocked** while a seek, or a game that has not finished and whose lock has not ended, is open. A
  puzzle holds nothing and is left with `Back` (to the Lichess menu, decision 16), after which the
  engine may run again. A refused `lichessBack` shows no button (texts in decision 14). So the offline game cannot be used as an engine
  next to an open Lichess game, and the user is not stuck: `Resign`, `Abort`, `Cancel seek`, `Done`, the
  end of the game and the lock limit all free the screen.
- **Test** (`engine_off`): `PAPERCHESS_ENGINE` points to `backend/tests/fake_engine.sh` extended
  to write its pid to `$ENGINE_PIDFILE` on start (removed by a trap when it exits) and to append one
  line to `$ENGINE_LOG` on every `go`. The test (a) starts offline with a user move and a pending reply,
  then taps `Play a game`, and asserts that the pid file is gone **and** `/proc/<pid>` no longer
  exists, and that no `go` follows; (b) plays the whole Lichess game (including a stream drop, a
  restart of the controller with the marker present, a 401) and asserts that the pid file never
  reappears and the log never grows; (c) after `Done` asserts the offline reply is requested; (d)
  asserts that after the lock limit (injected clock) the engine is allowed again. Also run with
  `/usr/games/stockfish` when present. The check "no engine process while a Lichess game is open" is also
  a debug assertion in the controller loop.

### 11. Seek, connection loss, Wi-Fi lost, sleep

- **Starting.** Tap `Casual`/`Rated` (default `Casual`) and a time control → the marker `seeking` (with `rated` and `startedAt`) is written → the event stream is
  opened and must have answered `200` → the seek request is sent (`li-seek`; it reads and
  discards its lines). The spec says to open the event stream first ("so you won't miss the game
  event if the seek is accepted immediately").
- **Matched.** `gameStart` on the event stream (`game.id`, `game.source == "lobby"`) → marker `game`
  → game stream. The seek thread ends by itself (the server closes it).
- **Cancel.** `Cancel seek` sets the seek thread's stop flag; within 0.5 s (the read timeout)
  it drops the response and the connection closes, which cancels the seek (API spec: "If the
  client closes the connection, the seek is canceled"). The screen returns to the choices at once
  (`Seek cancelled.`). **Late match guard:** a `gameStart` for a lobby game with no moves that
  arrives within 30 s after a cancel is **aborted** (`POST …/abort`) and not shown; a game started
  anywhere else is ignored.
- **Ends without a match.** The seek stream closes and no `gameStart` follows within 5 s:
  `No opponent was found. Try again.` The app also cancels a seek itself after **20 minutes**:
  `No opponent was found in 20 minutes. Try again.` (the server's own expiry is
  **(unverified)** → `Manual:` M4).
- **Event stream fails during the seek** (Wi-Fi lost): the seek is lost with it (the app closes the
  seek connection). The app cannot tell whether it matched. The screen says `The seek was cancelled.`
  (a text of its own, not the game's `No connection to Lichess. Reconnecting…`), the marker is
  kept, and after reconnect the resume rules of decision 9 run (they find a game if one started).
- **Wi-Fi lost mid-game.** The game stream fails (read error, `Failed(Idle)` after 20 s, or a
  closed connection without a final status). The status becomes `No connection to Lichess.
  Reconnecting…`, the clocks keep running on the display from the last server values, **the
  user's moves are not sent** (decision 12), the backoff reconnects, and the reconnected stream's
  `gameFull` replaces everything. If the game ended meanwhile, its result is shown.
- **Server stream ends** (`Closed` without final status): the same, the first retry immediately.
- **Time runs out.** When the displayed clock of the side to move reaches 0, the status says
  `Time is up — waiting for Lichess.` The app **does not end the game itself**; the server's
  `gameState` with `status: outoftime` (or `timeout`) does, normally within a second.
- **Sleep.** See decision 3. After a wake the first screen update may be stale for the time it
  takes to reconnect; the status says `Reconnecting…` meanwhile.

### 12. The game over the Board API

- **Model** (`lichess::live`): `id`, own colour, both players (name, rating, provisional),
  the move list as `shakmaty` moves with the position (rebuilt from the `moves` string of
  `gameFull.state`/`gameState` every time: at most 1,000 plies, cheap, and a takeback or a
  reconnect cannot desynchronise it), clocks `{wtime, btime, received_at}`, `status`, `winner`,
  draw offers (`wdraw`/`bdraw`), `opponentGone`. Supported: `variant.key == "standard"` and
  `initialFen == "startpos"` (always so for seeks). Anything else:
  `This Lichess game cannot be played here. Open it on lichess.org.` and `Done`.
- **User moves** (touch or board) are checked against the live position and then **applied
  optimistically** (the board shows them at once; e-ink latency matters) and sent once with
  `POST …/move/<uci>`. The move is `pending` until a `gameState` confirms it (its `moves` include
  it). A `400` (not your turn, illegal) reverts to the server position: `Lichess did not accept
  your move.` (the board then differs, decision 13). **Exception (review finding m-9):** a `400` for
  a move that had an earlier transport error is ambiguous (the first attempt may have been accepted
  and the retry then refused as "not your turn"), so the app **waits up to 3 s for the next
  `gameState` or `gameFull`**: if it contains the move, nothing is shown; only if the move is absent
  after that, the position is reverted and the error is shown. A network failure retries twice more, 1 s
  apart; if still unsent the status is `Your move was not sent yet. Reconnecting…`, and after the
  next `gameFull`: if the server's moves equal our position before the move and it is still our
  turn, the move is sent once more; otherwise it is dropped (`Your move was not played.`). While
  no stream is connected `legalMoves` is `[]` for new moves.
- **Opponent moves** arrive with `gameState`. The new position is shown and, with a board
  connected, lit (decision 13).
- **Resign / abort.** `Abort` is shown while fewer than 2 plies were played and `Resign` after
  (Lichess allows an abort only before both sides moved; **(unverified: exact rule)**, a `400`
  shows `Lichess did not accept that. Try Resign.`). Both ask first (`Resign this game?`,
  `Abort this game?`).
- **Draw.** `Offer draw` → `POST …/draw/yes` (the info strip then says `Draw offered.` until the next
  `gameState`); the opponent's offer arrives as `wdraw`/`bdraw` in
  `gameState`; `Accept draw` → `draw/yes`, `Decline` → `draw/no`. Any move of ours lapses an
  offer (Lichess does that); the status reflects the next state. Opponent takeback proposals
  (`wtakeback`/`btakeback`) are ignored. `opponentGone` shows `<name> has left the game.`; no claim
  button (out of scope).
- **End.** `gameState.status` other than `created`/`started` ends the game: the result text
  (decision 14), clocks frozen, the marker deleted, `Done` shown, no further requests but the
  stream close. Ratings after the game are not fetched.
- **Resume** is decision 9.

### 13. The Chessnut Air in Lichess games and puzzles

The offline recognizer is reused through parameters (`Recognizer::new(accepted, Params)`, the
current constants become the offline `Params`):

| | Offline | Lichess game | Puzzle |
|---|---|---|---|
| stable reports before a move is judged | 3 (≈ 0.3 s) | **8 (≈ 0.8 s)** | 5 (≈ 0.5 s) |
| minimum wall time of that stability (monotonic) | none | **700 ms** | **700 ms** |
| pawn left on the last rank | plays a queen, correctable on the screen | **not played**: shows a picker | not played: shows a picker |
| castle half made / mismatch delay / pieces in the air | unchanged (30 reports / 10 reports / ≤ 2) | unchanged | unchanged |

**Confirmation rule for a board move in a Lichess game** (it is final on the server):

1. the position is **stable for 8 consecutive reports and for at least 700 ms of wall time** since
   the first of them (**review finding m-6**: reports can arrive in a burst after a USB stall, and 8
   reports must not pass in 200 ms; 3 in the offline game, with no wall-time minimum), after the existing
   piece-in-the-air and castle-hold rules;
2. the move that explains the difference from the accepted position is **legal** in the live
   position (castling, en passant and capturing promotions included) and it is the user's turn, no
   earlier move of ours is pending, and the game stream is connected; otherwise nothing is sent (the
   board is then a mismatch, below);
3. a promotion, with or without a capture, needs the **piece put down on the last rank**; a pawn resting
   there is never sent as a queen: the screen shows the picker and the status
   `Promotion: put the new piece on the board, or pick it on the screen.`; a pick sends
   `move` with the promotion (the capture is part of the move: `d7c8q`);
4. a **confirm tap is not required** (board member, decision 6). Reason: the user's hands are on the
   pieces and a tap on the tablet would break the flow that the board exists for; the three rules above
   make a misread unlikely (one dropped reading, as noted in `docs/chessnut-air.md`, cannot last 8
   reports), a move that is not legal is never sent, and a wrongly placed piece corrected within
   0.8 s is not judged. Touch moves are two taps on purpose (piece, square) and are final the
   same way. The numbers are constants in one place; `Manual:` M6 plays real moves.

**Mismatch with a running clock.** When the board shows something no legal move explains
(or differs from the game while the stream is down), the app **never plays for the user** and
never changes the game from the board. The status says, when it is the user's turn and so their
clock runs, `Board and game do not match: e4, d5. Your clock is running. Move the pieces to match, or play on the screen.`,
otherwise the offline text. The clock display keeps going (decision 14), touch moves keep
working (a touch move re-anchors the recogniser to the new game position exactly as offline,
`Cause::Screen`).

**Status priority in a Lichess game** (first that applies; **review finding M-5**). The user's clock
runs on the user's turn, also while the opponent's move is still to be made on the board:

1. the result text of a finished game;
2. `Your Lichess sign-in is no longer valid.`;
3. the connection and send texts: `Time is up — waiting for Lichess.`, `No connection to Lichess.
   Reconnecting…`, `Your move was not sent yet. Reconnecting…`, `Rate limited…`;
4. `Lichess did not accept your move.` (board-connected variant while the board still shows the move);
5. `Promotion: put the new piece on the board, or pick it on the screen.`;
6. **the mismatch text** (with `Your clock is running.` on the user's turn): the board shows a position that
   is neither the game's nor the one the opponent's lit move is waiting for;
7. `Make your opponent's move on the board` while the lights are on and the board shows the position
   before the opponent's move (an expected state, not a mismatch; the clock box shows that the user's clock
   runs, so this text does not repeat it);
8. `<name> has left the game.`;
9. `Your move — on the board or on the screen.` / `Your move.` / `Waiting for <name>…`;
10. `Board is not connected. Touch play works.` where nothing else applies (empty status).

When the user's clock runs and the opponent's move is lit, a board that shows neither position
therefore gets the mismatch text (6) with the clock sentence, not the lit-move text (7).

**The opponent's move** is lit (from and to squares, `encode_leds`) and the status is
`Make your opponent's move on the board` until the board shows the new position, then the lights go out;
exactly the offline `expect_engine_move` path (`Cause::Engine` generalised to `Cause::Opponent`).
Several opponent moves in a row (after a reconnect) are shown as the final position; the
recogniser is re-anchored and the board is a mismatch until it matches.

**The board is pulled out mid-game.** The existing `BoardLink` path runs: the recognizer is dropped, the lights
are forgotten, the port goes back to `gadget`, the status becomes `Board is not connected. Touch
play works.`; the game, the clocks and the stream are untouched and touch continues. A move
that was being recognised at that moment is not sent.

**Where the Lichess position comes from.** One function `Controller::board_target()` returns
the position the board is compared with (the offline game, the live game, or the puzzle) and
whether the user may move now; `read_position`, `follow_with_board` and `light_last_move` use it
instead of `self.game` directly. A board connected in a Lichess game is anchored on the live
position (`Recogniser::reanchor`), so the old offline position is never compared.

### 14. Screens at 1404×1872

All screens are portrait full screen. A change of screen refreshes the whole screen once (one
unavoidable full e-ink refresh); inside a screen only the areas named below change. Every
button is at least 120 px wide and 100 px tall (most are 150 px tall). The status area (130 px,
two lines of 34 px plus a 44 px notice strip) has no opponent line; the bars
name the players. The board on these screens is not moved by the taller header of `start-menu`. State text sent by
the backend is shown as is.

**Start menu** — `Play on Lichess`, 1260×160 at x 72, y 1450, in the space `start-menu` leaves free
(its design decision 6). It sends `lichess`. Nothing else in that menu changes.

**Lichess menu (`lichessMenu`)** — title `Lichess` (56 px, y 140–240). Signed out: text
`Sign in to play on Lichess. Offline play does not need an account.` and the buttons
`Sign in to Lichess` and `Back to menu` (1356×160, x 24, y 330 and 530). Signed in:
`Signed in as <name>` (name not fetched: `Signed in.`), buttons `Play a game`, `Puzzles`, `Sign out`,
`Back to menu` (y 330, 530, 730, 930). Refresh: the status line and the one text line.
Error: `No connection to Lichess.` in the status. Expired token: `Your Lichess sign-in is no longer
valid.` and `Sign in again` replaces `Sign in to Lichess`. Rate limited: the wait text of decision 4.

**Sign-in (`signIn`)**:

```text
y    0–130  status (waiting / phone reached / errors)         x 24–1380
y  130–230  `Sign in to Lichess` (56 px)
y  230–470  1. On your phone or computer, scan the code or open the address.
            2. Log in to Lichess and tap Authorize.
            3. Come back to this screen.                       (36 px)
            `Lichess may say the connection is not secure. That is the link back to this
             tablet on your own network.`                      (30 px, italic)
y  500–1100 QR code 574×574 px at x 415, y 520 (white quiet zone included)
y 1120–1260 `Wi-Fi:` http://192.168.1.23:41234/s/…            (34 px monospace, wraps to 2 lines)
y 1440–1620 hint (after 60 s): `Nothing has reached the tablet yet. Your phone must be on the
            same Wi-Fi as the tablet.`
y 1722–1872 `Cancel` (x 24, 600×150); after a failure `Try again` beside it
```

Status texts: `Waiting for you…` (listening), `Log in on Lichess, then tap Authorize.` (the phone
reached the tablet), `Signing in…` (exchanging), failures: `Sign-in was cancelled on Lichess.`,
`Sign-in timed out. Start again.`, `Could not reach Lichess. Check the Wi-Fi and try again.`,
`Lichess refused the sign-in. Start again.`, `Sign-in could not start on this tablet.`, `The tablet has no
network address. Connect it to Wi-Fi and try again.`. Refresh: only the status line, the hint
and the buttons change; the QR code is drawn once (no countdown text on e-ink).

**Seek (`seek`)** — title `Play a game` (y 130–230) and the line `Random opponent · casual` or `Random opponent · rated`
(y 230–280). A two-way choice `Casual` / `Rated` (672×120 each, x 24 and 708, y 290; the chosen one
inverted; default `Casual` on every visit). Five choice buttons
1356×150, x 24, y 450 + 170·i: `Rapid 10 + 0`, `Rapid 10 + 5`, `Rapid 15 + 10`, `Classical 30 + 0`, `Classical 30 + 20`;
`Back` (600×150) at y 1722. Waiting: the choices are replaced by `Looking for an opponent…`
and the chosen label with the mode (`Rapid 10 + 5 · rated`), and one button `Cancel seek` (1356×150, y 600). Texts: `Seek cancelled.`,
`No opponent was found. Try again.`, `No opponent was found in 20 minutes. Try again.`,
`Could not start the seek. Check the connection.`, `Lichess refused the seek.`,
`The seek was cancelled.` (the event stream failed), `The seek ended while the tablet was asleep. Seek again.`,
and the 401/429 texts. Refresh: status line, and the area of the choices/waiting text.

**Game (`game`)** — the board is 1296 px (162 px squares, `x` offset 54) so that two clock bars
fit:

```text
y    0–130   status + notice strip
y  130–226   opponent bar:  `<name> (1832)`           left       |  clock box 360×96 at x 1020
y  226–1522  board 1296×1296 at x 54
y 1522–1618  own bar:       `You (1710)`              left       |  clock box 360×96 at x 1020
y 1618–1722  info strip:    `Rapid 10 + 5 · casual · 14. Nf3`  (30 px; `rated` for rated games)
                            or, while the opponent offers a draw, `<name> offers a draw.` with
                            `Accept draw` and `Decline` (672×100 each, x 24 and 708, y 1620)
y 1722–1872  buttons 150 px, x margin 24, gap 12: `Resign` or `Abort` · `Offer draw` · `Flip board` ·
                            `Connect board`/`Disconnect board` (4 × 330 px = 1356 − 3 × 12);
                            after the end: `Done` (1356×150)
```

Both players' names are the ones from `gameFull` (sanitised, decision 5); the own name is `You`.
The move list is **not shown** (the clocks need the space; `MoveList.qml` is not used on any Lichess
screen); the last move is in the info strip.

**Confirm view (review finding m-10).** `Resign` and `Abort` do not open a full-screen dialog: the
button row (y 1722–1872) is replaced by `Yes, resign` and `No` (`Yes, abort` and `No` for abort; 672×150
each, x 24 and 708) and the info strip shows the question `Resign this game?` / `Abort this game?` (44 px).
The board and clocks stay visible and keep running; the refresh area is the info strip and the button
row only. Any server event that ends the game closes the confirm view.
Statuses: `Your move.` (touch only) or `Your move — on the board or on the screen.` (board
connected and in sync), `Waiting for <name>…`, `Make your opponent's move on the board`,
the mismatch text (decision 13), `No connection to Lichess. Reconnecting…`,
`Your move was not sent yet. Reconnecting…`, `Lichess did not accept your move.`,
`Lichess did not accept your move. Move the pieces back to match.` (board connected),
`Time is up — waiting for Lichess.`, `<name> has left the game.`, `Draw offered.` (info strip), `Lichess did not answer. Try again.` (a resign or abort that failed), `Resuming your Lichess game…`, `No connection to Lichess. Your game is still running. Trying again…`, `Sign in again to continue your Lichess game.`, `That Lichess game is no longer running.`, the lock notice `Offline play will be available again in about 80 min.` (notice strip), `This Lichess game must have ended by now. Open lichess.org to see the result.` (with `Done`),
`Your Lichess sign-in is no longer valid.` + `Sign in again` in the info strip,
`This Lichess game cannot be played here. Open it on lichess.org.`, `Lichess sent a game the app cannot read.`.
Results (status line, from `status`/`winner`, names sanitised): `Checkmate — you win.`,
`Checkmate — <name> wins.`, `You resigned — <name> wins.`, `<name> resigned — you win.`,
`Stalemate — draw.`, `Draw.`, `Time is up — you win.`, `Time is up — <name> wins.`,
`<name> left the game — you win.`, `You left the game — <name> wins.`, `The game was aborted.`,
`The game was aborted — a first move was not made in time.` (`noStart`), `Draw — insufficient material.`
(`insufficientMaterialClaim`), `The game ended.` (`cheat`, `unknownFinish`, `variantEnd`).
Refresh areas after a message: the squares whose piece changed (as offline, FEN diff), the
status line, the **clock box(es) whose text changed**, the info strip when its text or buttons
changed, the button row only when a label changes. The frontend's dirty set gains
`clocks: {opponent, own}` and `infoStrip`.

**Clock display** (decision 15 gives the numbers): the controller sends text, the frontend
only shows it. The box of the side to move is drawn inverted (white on black), the other plain,
so the turn is visible without colour.

**Puzzle (`puzzle`)** — board 1404 px at y 130:

```text
y    0–130   status
y  130–1534  board 1404×1404  (y 130–1534)
y 1534–1684  buttons 150 px: `Next puzzle` · `Try again` · `Flip board` · `Connect board`/`Disconnect board`
y 1684–1872  info (188 px): `Puzzle rating 1544` · `Find the best move for White.`
                            and `Back` (500×100) at the right
```

Statuses: `Fetching a puzzle…`, `Find the best move for White.` / `…for Black.`, `Correct. Keep going.`,
`Solved!`, `Not the solution. Try again.` (touch) or `Not the solution. Move the pieces back to match, then try again.` (a board is connected and still shows the wrong move), `Could not get a puzzle. Check the connection.`,
`Lichess sent a puzzle the app cannot use. Try another.`, `Make your opponent's move on the board`,
plus the 401/429 texts. The puzzle's themes are not shown (they give the answer away).
`Back` (command `puzzleBack`) is available any time (a puzzle holds nothing to lose) and leads to the Lichess menu. Refresh: squares, status, info line.

### 15. The clock

- **Source.** `wtime`/`btime` (milliseconds) and `winc`/`binc` come from `gameFull.state` and every
  `gameState` (API spec `GameStateEvent.yaml`). The values are exact **at the moment the event
  was received**; the controller stores `received_at`.
- **Interpolation (display only).** The side to move runs: `shown = max(0, server_ms − (now −
  received_at) − slept)` (`slept` is the sleep excess of decision 3, since the server clocks kept running), only while the status is `started` and at least 2 plies were played (Lichess
  starts the clocks after both sides moved **(unverified; M5 compares with a real game; the
  fixture from the first real game fixes it)**). Nothing is added to or taken from the server's
  numbers except this subtraction; local time never decides anything (no flag, no result).
  Network lag is not compensated.
- **Display bands** (one pure function `clock_display(ms) -> (text, next_change_in_ms)`):

  | time left | text | changes |
  |---|---|---|
  | ≥ 120 s | `N min` (`N = floor(ms / 60000)`; `10 min` at 10:00.0) | when N changes: once a minute |
  | 20 s … < 120 s | `m:ss`, seconds rounded **down** to a multiple of 5 (`1:35` for 1:37) | every 5 s |
  | < 20 s | `0:ss`, whole seconds, rounded down | every second |
  | 0 | `0:00` | – |

  Rounding down always shows slightly **less** time than there is, never more. Only the box of
  the running side changes; the other box changes only when a server event arrives. Per
  game, a worst case of one box update per second in the last 20 s and one per 5 s up to 2 min:
  small areas (360×96), no whole-screen refresh. The controller sends a state message when the
  text changes; the loop's `wait()` includes `next_change_in_ms`, so an idle minute costs no
  messages. A server event always re-syncs: the box shows the new value at once.
- **Time runs out / connection drops.** See decision 11. With the stream down the numbers keep
  counting from the last server values (the server's clock keeps running too); on reconnect the
  fresh values replace them. The number of bands and thresholds are constants in one table;
  `Manual:` M8 judges ghosting and readability on the tablet and may change them.

### 16. Puzzles

Source: API spec `api-puzzle-next.yaml`, `PuzzleAndGame.yaml`; `lila ui/puzzle/src/moveTest.ts`
for the rule; one live anonymous sample (`GET /api/puzzle/next`: `puzzle.fen` has the side to
move that plays `solution[0]`, and `puzzle.lastMove` is the opponent's move already played in
that FEN: the FEN of the sample, `2k3r1/1b2bp2/ppq1p2p/8/5Q2/1NP2N1P/PP3PP1/3R2K1 b - - 0 1`
with `lastMove e5f4`, `solution c6f3 f4f3 b7f3`, has black to move and `c6f3` legal in it).

- **Fetch.** `GET /api/puzzle/next?difficulty=normal` with the token on tap (`Puzzles`, `Next puzzle`). The
  last 50 puzzle ids are kept in memory; if the answer is one of them the app asks once more (at most
  twice per tap).
  Validate: `fen` legal, `solution` non-empty (≤ 60 entries) and **every move legal in turn**
  from the FEN, `rating` 0–4000, `id` charset. Any failure: `Lichess sent a puzzle the app
  cannot use. Try another.` The user plays the side to move in the FEN.
- **Checking** (no engine). The user's move number *i* (0-based) is **correct** if it equals
  `solution[2i]` or **it checkmates** (`lila moveTest.ts`: a node whose SAN ends with `#` is a
  win) — moves are compared as `shakmaty` moves, never as strings, so the castling forms
  `e1g1` and `e1h1` are the same (Lichess's `altCastles` handles exactly this). Correct and not
  the last: the opponent's reply `solution[2i+1]` is played at once (lit on the board while
  a board is connected, as in decision 13); the last: `Solved!`. Wrong: the move is taken back,
  `Not the solution. Try again.`; `Try again` restarts the puzzle, `Next puzzle` fetches
  another.
- **Not reported** to Lichess (`puzzle:write` is not requested), nothing is stored, a puzzle is
  gone when the app closes (the next start shows the start menu). No engine runs.
- **Failures.** Fetch error, `401`, `429` and no connection use the texts of decision 14 and
  leave the previous puzzle as it was. The game stream and the event stream are not used.

### 17. Testing without Lichess: a local fake server

`backend/tests/support/fake_lichess.rs` (std only, no dependency): a `TcpListener` on
`127.0.0.1:0`, one thread per connection, HTTP/1.1 with chunked bodies. A test builds a
`FakeLichess` with scripted routes and drives the **real controller** through its public API
(as `controller_flow.rs` does), with `Settings.lichess_url = http://127.0.0.1:<port>` (decision 17).

- Scripts: reply with status, headers (`Retry-After`) and a body; stream NDJSON lines with delays
  and empty keepalive lines; pause longer than the read timeout; drop a connection mid-line;
  send an oversized or malformed line; answer 401/429/500; record every request (method, path,
  query, headers, body) and the **time a connection was closed by the client** (seek cancel).
- It checks PKCE properly: `/api/token` computes `base64url(SHA-256(code_verifier))`, compares it
  with the `code_challenge` seen at `/oauth`, and rejects a wrong `redirect_uri`.
- The "phone" in tests is a `TcpStream` that issues `GET /s/<nonce>` to the listener, follows the
  `302` to the fake `/oauth` (which returns the `redirect_uri`, `state`) and then issues
  `GET /callback?code=…&state=…`.
- Redirect, header and slow-client tests (review findings M-4): a fake server that answers `302` to a second loopback server proves that redirects are not followed and no `Authorization` reaches the second server; `N` slow `TcpStream`s plus one valid callback prove that the callback is served; the pin test opens `/s/` through two local addresses (`127.0.0.1` and, where available, `127.0.0.2`) and the callback through each.
- A **fake DNS server** (UDP on 127.0.0.1) for the resolver tests; recorded NDJSON fixtures
  (`backend/tests/fixtures/lichess/*.ndjson`) built from the examples in the API spec repo
  (`doc/specs/examples/board-streamBoardGameState-*.json.yaml`, `stream-gameStart.json.yaml`,
  `puzzles-getNewPuzzle.json.yaml`) and from the first real game (M5).
- `PAPERCHESS_LICHESS_URL` is accepted **only** when it is `http://127.0.0.1:<port>` (the IP literal;
  not `localhost`, which would need a lookup); any other value is ignored with a log line, so the token can never
  be sent to a host chosen through the environment. The default is `https://lichess.org`. The
  authorize URL's base is derived from the same setting (the fake serves `/oauth`).
- Board tests reuse the fake board device and the report streams of `offline-mvp` (section 7/8
  tests) with the new `Params`.

### 18. Packaging

The `AppLoad` folder layout does not change. `scripts/package.sh` needs no new tool (probe: `ring`
built with `arm-linux-gnueabihf-gcc` and no extra variable); the static link prints the
`getaddrinfo` linker warning only if `std`'s resolver is linked, which decision 2 avoids for
`ureq` by supplying the resolver (a test greps the package build log for that warning;
`std::net::ToSocketAddrs` stays out of `lichess::`). `THIRD_PARTY.md` and `licenses/` gain the
notices for `ureq`, `rustls`, `ring`, `webpki-roots`, `qrcodegen` and their dependencies
(the crate list is read from `cargo tree`; `package-test.sh` checks that every crate in the
backend's dependency tree appears). The package size grows by about 1.5 MB. `docs/packaging.md`
gets the new facts. Whether the static backend starts and resolves names on the tablet is
settled first by the probe `Manual:` M0 and again on the packaged build by `Manual:` M2.

## Risks / Trade-offs

- [The `http` redirect to a LAN address may be blocked or look alarming in a browser] → Lichess
  allows it with a warning (`AuthorizeUi.scala`); the screen explains the warning; `Manual:` M3.
  No fallback (board member): a failed probe M0 is a blocker (decision 0).
- [The static glibc binary cannot resolve names on the tablet] → own UDP resolver (decision 2);
  the probe `Manual:` M0 shows whether the libc path would have worked (then the own resolver is dropped).
- [A cancelled seek lingers on the server] → the connection is closed within 0.5 s; the late
  match guard aborts a game that still starts; `Manual:` M4.
- [Lichess changes a field or the castling notation] → every line is parsed defensively, a bad line is dropped,
  a bad game is never shown; fixtures plus M5/M6 with real games.
- [A misread board move is sent] → decision 13 (8 stable reports, legal only, no default queen);
  `Manual:` M6.
- [The user cannot leave a running game when Lichess is down] → deliberate (the engine rule);
  the game ends on the server by clock or by `Resign` when the connection returns, **and the lock
  ends by itself** after `lock_limit` (decision 9).
- [Bundled CA roots age] → the dependency is updated with the app; a failed handshake shows
  `Could not reach Lichess.` and sign-in/play stay unavailable, offline play is unaffected.
- [Clock accuracy on e-ink] → server-driven numbers, coarse bands, rounding down; `Manual:` M8.
- [Static binary grows by about 1.5 MB, 30 more crates to keep patched] → accepted; `cargo
  audit` is not available offline in the sandbox (not checked).

## Decisions of the board member (round 2)

Recorded as decided; they are no longer open questions.

1. A seek is **casual or rated**, the user picks, default casual (decision 4, decision 14, specs `lichess-seek` and `lichess-game`).
2. The five time controls stay (decision 4).
3. The own DNS resolver is **not built**: the probe M0 of 2026-12-30 showed that libc resolution works (decisions 0 and 2, task 2.1 dropped).
4. **No sign-in fallback** without a second device (decision 6).
5. **Puzzles require sign-in** (decision 4, spec `lichess-puzzles`).
6. A board move is sent when it is stable (N reports **and** 700 ms), legal, with **no confirm tap**; a pawn on the last rank opens a picker (decision 13).
7. Leaving a running Lichess game for offline play is **blocked**, except by the lock-out escape (decisions 9 and 10).
8. `client_id` is `paperchess` (decision 6).
9. The **lock-out escape** (decision 9): a `seeking` marker lives 25 minutes of observed time; a `game` marker locks until the server confirms the end, or until `lock_limit` of observed time has passed and the deadline check cannot confirm the game is running (round 3).

## Decisions A–D (board member, round 4)

The former open questions A–D are **decided**; no open question remains:

A. **Keep the `puzzle:read` scope?** The endpoint works anonymously, but with a token the puzzles fit the
   user's rating and skip ones solved on Lichess (API spec); without the scope the app would call it
   without a token (1500-relative puzzles). **Decided: keep the scope** (decision 4); the cost is one
   more line on the Lichess authorize page.
B. **The lock limit parameters:** 300 moves per side for the increments, a 10-minute grace, a 6-hour cap
   and a 25-minute `seeking` life (decision 9). **Decided: these**, with the deadline check of decision 9 (a game that Lichess still lists never loses its lock); a longer game than the limit is
   unlikely and the user can always continue it on lichess.org.
C. **After the lock ends the result is not shown** in the app (the marker is deleted). **Decided: accept**; showing it later needs a token, a network and a kept marker for no real gain.
D. **A rated game is never the default** and the choice is not remembered between seeks. **Decided: keep**: a rated game by accident costs rating points.
