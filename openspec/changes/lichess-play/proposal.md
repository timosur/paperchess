# Proposal

## Why

The offline version plays Stockfish by touch or on a Chessnut Air. The second step of the idea
(`README.md`) is Lichess: the same screen and the same board, played against real people. This
change adds the first Lichess version: sign in from a phone or computer, seek a Rapid or
Classical game (casual or rated) against a random opponent, play it by touch or on the board with both clocks,
and solve Lichess puzzles. A running game must survive closing the app, sleep and crashes,
because on Lichess it keeps running on the server. A user is never locked out of offline play for
good: the lock of a running game ends when the server says so or when both clocks could have run
out.

## What Changes

- **Sign-in** (`lichess-auth`): OAuth2 authorization-code flow with PKCE. The tablet shows a
  short address and a QR code; the user logs in on Lichess in the browser of their phone or
  computer; the browser is redirected to a short-lived HTTP listener on the tablet, which gets the
  code and exchanges it for a token (`client_id` `paperchess`). Sign-in needs a second device and
  has no fallback; puzzles need sign-in. Scopes: `board:play` and `puzzle:read` (the second
  changes the puzzle response, so it stays; decision A in `design.md`). The token is kept in
  a file only its owner can read, never logged, and revoked on sign-out.
- **Network layer** (`lichess-network`): HTTPS client (`ureq` with `rustls`/`ring`, bundled CA
  roots), streaming NDJSON readers on their own threads with bounded hand-off to the existing
  single-threaded controller loop, reconnect with backoff, rate-limit rules (HTTP 429), a size
  limit and strict validation on everything that comes from Lichess.
- **Seek** (`lichess-seek`): choose casual (default) or rated, then one of five Rapid or
  Classical time controls (10+0, 10+5, 15+10, 30+0, 30+20), wait with a Cancel button; cancelling closes the seek connection.
- **Game** (`lichess-game`): play the game over the Board API with both clocks (from the server's
  stream, interpolated for display only), resign, abort, offer and accept a draw; the game is
  found again after the app was closed, the tablet slept or the app crashed.
- **Puzzles** (`lichess-puzzles`): fetch a puzzle, solve it by touch or on the board, moves
  checked against the puzzle's solution (no engine), the opponent's replies played from the
  solution.
- **Board in Lichess** (`lichess-board`): the Chessnut Air works in games and puzzles from the
  start. Because a move on Lichess is final, a board move is sent only when it is legal and has
  been stable for 8 reports and at least 700 ms, with no confirm tap; a pawn left on the last rank is never sent as a default queen.
  Mismatches, the opponent's move (lights) and unplugging work as offline.
- **Leaving and the lock-out escape** (`lichess-game`, `saved-game`): a running seek or game
  cannot be left for offline play. A `seeking` marker expires after 25 minutes and a `game`
  marker when the server confirms the end or both clocks could have run out (computed from the observed lock time, time and increment, with a cap, and only when a check cannot confirm the game is running), with a single deadline check against `account/playing` and never while Lichess still lists the game.
- **Verify first** (tasks section 0): before any sign-in code, a probe on the tablet (milestone
  M0) checks TLS with bundled roots, the clock, name resolution (libc and an own UDP resolver)
  and whether a phone over Wi-Fi reaches a listener. Result 2026-12-30 (reMarkable 2): all three work,
  so the own resolver is dropped. Sign-in works over Wi-Fi only (board decision 2026-12-30): there is no
  USB address.
- **Existing capabilities extended** (added requirements in `engine`, `game-screen`,
  `chessnut-air`, `saved-game`): no local engine while a Lichess game, seek or puzzle is open; a
  `Play on Lichess` button in the start menu and the Lichess screens; the offline game and its save file are never touched
  by Lichess play.

Out of scope, deliberately:

- Playing Lichess's AI, challenges (sending or receiving), correspondence games, a list of
  ongoing games, Blitz and faster, chat, analysis, takebacks, claiming a win
  when the opponent left (the status only says so), reporting puzzle results back to Lichess
  (`puzzle:write`), Lichess account management.
- Publishing on Vellum, other tablets, other boards.
- Sign-in without a second device (typing a token on the tablet), decided: no fallback.

Works offline? **Yes, up to the first sign-in.** Before the user taps `Sign in to Lichess` the
app opens no connection and listens on no port. Nothing is sent anywhere except to
`lichess.org` and only after sign-in or during sign-in. No telemetry. The offline game against
Stockfish never needs the network and is never changed by this change.

## Capabilities

### New Capabilities

- `lichess-auth`: sign-in with OAuth2 PKCE through a local listener, token storage, sign-out and
  revocation, expired or revoked tokens.
- `lichess-network`: HTTPS and streaming client rules, reconnect, Wi-Fi lost, sleep, rate limits,
  untrusted input, offline until sign-in, no telemetry.
- `lichess-seek`: time-control choice, waiting, cancel, expiry.
- `lichess-game`: the game over the Board API, clocks, resign/abort/draw, results, resume after
  restart, the saved Lichess state.
- `lichess-puzzles`: fetch, solve, check against the solution, replies, solved/failed/next.
- `lichess-board`: the Chessnut Air in Lichess games and puzzles.

### Modified Capabilities

`offline-mvp` is archived in `openspec/specs/`; `start-menu` is not yet. The five
extensions below are written as **added requirements** (and one modified requirement of `start-menu`) in the capability names `offline-mvp`
and `start-menu` use; they merge into those capabilities when this change is archived, which must happen after `start-menu`.

- `engine`: no engine while a Lichess game, seek or puzzle is open, or while its lock lasts.
- `start-menu` (from the change `start-menu`): the `Play on Lichess` button, and a running Lichess
  game opening before the menu.
- `game-screen`: the screens of this change (layout, targets, refresh,
  states, texts).
- `chessnut-air`: recognition parameters per mode (stable reports, promotion rule) and the
  mismatch text with a running clock.
- `saved-game`: the offline save is never overwritten by Lichess, not even at shutdown; the Lichess marker file
  and the end of its lock.

## Impact

- New backend modules under `backend/src/lichess/` (client, NDJSON reader, OAuth listener, token
  file, game, puzzle, QR); the controller gains a mode and a network inbox; `texts.rs` gains the
  Lichess texts; the state message gains `lichess` and new values of `screen`; new QML screens.
- New dependencies from crates.io: `ureq` 3.6 (no default features), `rustls` 0.23 (feature
  `ring`), `ring` 0.17, `webpki-roots` 1.0 (through `ureq`), `qrcodegen` 1.8. Licences are MIT, Apache-2.0, ISC and
  CDLA-Permissive-2.0 (the CA data in `webpki-roots`). The static ARM backend grows by about
  1.5 MB (measured on a probe). The package needs `THIRD_PARTY.md` entries for them. Details and
  alternatives are in `design.md`.
- `README.md` is updated. The AppLoad package layout does not change.
