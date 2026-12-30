# Design

## Context

Facts from the repository: the backend is std-only Rust with files written by temp file + rename (`save.rs`); the data directory is `PAPERCHESS_DATA_DIR`, on the tablet `/home/root/.local/share/paperchess/`; the piece pictures are the cburnett SVGs in `assets/pieces/` (GPL-2.0-or-later, credited in `THIRD_PARTY.md`); `game.rs` has `fen()` and a SAN move list. The screens are 1404×1872 (reMarkable 1 and 2) and 1620×2160 (Paper Pro family); both are 3:4.

Facts from research (artifacts `pdf-export-findings.md` of PAPER-20 and `rmfakecloud-export-findings.md` of PAPER-26, read as data and re-checked against the repository, not against a running server): rmfakecloud (AGPL-3.0; its API is described here, none of its code is used) has a device API (`POST /token/json/2/device/new` with a one-time code, `POST /token/json/2/user/new` for a 3-hour user token, `POST /doc/v2/files` with header `Rm-Meta` and the PDF as body, top level only) and a web UI API with e-mail and password (folders). The tablet keeps a websocket open and is notified of an upload. **All of this is unverified on the user's server and tablet; section 0 of `tasks.md` checks it first.**

## Goals / Non-Goals

**Goals:** one PDF of the position, game or puzzle, readable and annotatable on e-ink; a PGN for other programs; a clear message of where the file is and what to do; an opt-in upload that never endangers the local file or the game.

**Non-Goals:** see `proposal.md` (no write into xochitl, no folders now, no other servers).

## Decisions

### 1. Hand-written PDF, no new dependency

A board is 64 squares, up to 32 pieces and some text. The writer produces PDF 1.4 by hand: header, objects, one `Pages` tree, a classic xref table, trailer. Fonts: the base-14 `Helvetica` and `Helvetica-Bold` (no embedding; move lists use ASCII only, with `x`, `+`, `#`, `=`; the figurine pieces are drawn, not typed). Content streams are uncompressed (no `flate` crate; a game is 10–40 KB). The writer is a small module with its own unit tests; it never reads untrusted PDF input.

Pieces are vector paths converted **once** from `assets/pieces/*.svg` into Rust constants (`export/pieces.rs`: path commands `M L C Z` with coordinates in the 45×45 box of the SVGs, plus fill/stroke flags per path). A test converts the SVGs again at build time (a small `build`-free test reading the files) and compares, so the constants cannot drift from the credited pictures. The pieces keep the cburnett licence; `THIRD_PARTY.md` already credits them and gets one line saying they also appear in exports. If a path uses an SVG feature the converter does not support (arcs, transforms), the converter fails and the task stops, rather than drawing a wrong piece. Rejected: `printpdf` (heavy), rendering from QML (no PDF writer in AppLoad's Qt, unverified), a raster PNG in the PDF (large, blurry when annotated).

### 2. Page layout

Page size **1404×1872 pt** on every tablet. The reMarkable 1 and 2 show it 1:1 per pixel; the Paper Pro family has the same 3:4 ratio, so xochitl should scale it to the page without bars (unverified: `Manual:` 11.2).

Coordinates in pt, origin bottom-left in the file, described here from the top:

- **Page 1 of a game.** Margin 102. Title (Helvetica-Bold 44 pt) at y 100: `Paperchess game` for the current game or the archive's title. Line 2 (28 pt): `White: You · Black: Stockfish (Normal)` and the date (UTC, `2026-12-30`). Board: 8×150 = **1200 pt** square at x 102, y 220–1420, light squares white, dark squares grey 0.78 (readable in greyscale and printable), 3 pt black frame, coordinates `a`–`h` and `1`–`8` in 24 pt outside the frame; the orientation is the user's colour at the bottom; the last move is marked with a 6 pt black frame inside the two squares. Below the board (y 1480): result line (36 pt bold), e.g. `Checkmate — Stockfish wins.` (the text of the game's status, taken from the same function as the screen), then the first moves of the list.
- **Move list.** Two columns of `12. Nf3 Nc6` lines at 30 pt, line height 40, from y 1540 to 1780 on page 1 (6 lines per column), then full pages of 2 columns × 40 lines = 80 numbered moves (160 plies) per page, starting at y 150. Very long games take more pages. Footer on every page (20 pt grey): `Paperchess · page 2 of 3`.
- **Mistake pages** (only when a `game-analysis` result is stored for the game; absent otherwise): after the move list, one page per marked move (limit 20, the largest drops first): the position before the move, played move and better move as arrows, the mark (`Mistake`, `Blunder`) and the evaluation text of `game-analysis`. A game without analysis has none.
- **Position** (`export position`): one page, the board as above, a title `Position after move 14` and the FEN in 24 pt below, the side to move. No move list.
- **Puzzle**: one page: the board, `Puzzle — White to move`, the FEN, its source (`Lichess puzzle <id>` or `From your game of <date>`), and on a second page the solution in SAN (so the first page can be annotated without seeing it).
- Everything is drawn in black and grey only (e-ink is greyscale); line widths ≥ 2 pt so thin lines survive scaling.

### 3. File names and the folder

`export/<kind>-<yyyy-mm-dd>-<hhmm>-<slug>.<ext>`, UTC like `game-archive` (the tablet's clock without Wi-Fi is unverified; see that change), ASCII lower case, `[a-z0-9-]` only, at most 80 characters, with kind `game`, `position` or `puzzle`, and an optional slug from the opponent (`stockfish-normal`). A name that exists gets `-2`, `-3`, … (never overwritten). The PDF and PGN of one game share the stem. The names contain no user-typed text and no input from outside, so nothing in them needs escaping. The same name (without folder) is the upload's `file_name`, without `.pdf` (rmfakecloud names the library entry after it, unverified; `Manual:` 0.2).

The folder is created on first export with mode 0755; files get 0644 (the PDF is meant to be copied away; tokens are not here).

### 4. Size limits and atomic writing

- A game exports at most 1000 plies (a longer one is cut at 1000 with the page note `Only the first 1000 half-moves are shown.`; the PGN has the full list up to the saved game's own limit). A PDF is at most 2 MiB: the generator computes the page count first and fails with `This game is too long to export.` before writing if over. A game of 100 plies is about 25 KB.
- The folder holds at most **200 files**; the 201st export fails with `The export folder is full. Remove files from /home/root/.local/share/paperchess/export/ and try again.` The app never deletes the user's exports.
- Atomic write: the full bytes are built in memory, written to `export/.<name>.tmp`, `fsync`ed, renamed to the final name, and the folder is `fsync`ed. A crash leaves at worst a `.tmp` file; temp files older than the app start are removed at the next export (only names starting with `.` and ending `.tmp`). The same helper as `save.rs`'s if it exists (task 1.1 reuses it rather than writing a second one).
- Free space is not checked; a failed write reports `The file could not be written.` and leaves the game untouched. Export never touches the saved game, the archive or the engine.

### 5. PGN

One game per file, standard seven-tag roster, ASCII, `\n` line ends, movetext wrapped at 80 characters:

```text
[Event "Paperchess game"]
[Site "Paperchess"]
[Date "2026.12.30"]
[Round "-"]
[White "You"]
[Black "Stockfish (Normal)"]
[Result "0-1"]
```

Added only when they apply: `[FEN]` and `[SetUp "1"]` for a game with a start position other than the standard one, `[Termination "Checkmate"|"Resignation"|…]`. `Result` is `1-0`, `0-1`, `1/2-1/2` or `*` for a game in progress. Moves are SAN from the move list, no comments (marks from `game-analysis` are not written; they are not part of the played game). Names come from the app's own fixed strings; they contain no `"` or `\`, and any such character in a future name is replaced by a space. A PGN is offered only for a game, not for a position or a puzzle.

### 6. Where Export is and what the user is told

The game screen's button row is full (`Menu`, `Take back`, `Resign`, `Flip`, board and engine buttons), and `game-archive` and `game-analysis` add more, so the entry points are:

- **Start menu:** `Export` (1260×140, below the game description, shown when a game exists, opens the export screen for that game).
- **Game-over panel:** a fourth button `Export` beside `Rematch`, `Look at the board` and `Menu`.
- **Archive viewer** and **puzzle screen**: an `Export` button each, added by the follow-ups in section 9.

**Export screen** (`export`, 1404×1872): title `Export` (56 px, y 140–240); the subject line (`Game against Stockfish · Normal · Move 14`); buttons 1260×140 at x 72: `Game as PDF` (y 330), `Game as PGN` (y 500), `Position as PDF` (y 670; the position after the move shown), and a `Back` button (y 1650). For a puzzle: `Puzzle as PDF`. If the upload is on: the toggle line `Also send to my server: Yes` (y 880, tap switches it for this export only, not the setting) and under it `Set up server` leads to the setup screen (decision 7); if it was never set up, only `Set up server` shows. The result area (y 1000–1600, 40 px text) shows one of: empty; `Working…`; the success text; an error. A tap on an export button refreshes only the result area. Touch targets ≥ 140 px high. Tapping an export button again after success writes a new numbered file; it never overwrites.

**Success text:** `Saved: /home/root/.local/share/paperchess/export/game-2026-12-30-1412-stockfish-normal.pdf` then `To read it on the tablet: turn on the USB web interface in Settings, connect the cable, open http://10.11.99.1 on a computer and drop the file there.` and `Or copy it from the folder above with a computer.` (the second line is shown only the first time per session, to keep the area calm). With the upload done: `Sent to your server. It appears in your library after the tablet syncs.`

Error states: see each decision. Nothing blocks the game: the export screen has a `Back` always; the game is not changed; the engine neither starts nor stops; a connected board stays connected and its positions are not read while the screen is open (as for the menu).

### 7. rmfakecloud setup (touch only, second device)

Reuses decision 6 of `lichess-play` (a listener the tablet opens only while the setup screen is open, a QR code with a short URL containing a one-time nonce, `qrcodegen`) and its rules (nonce, bounded request size, closes at once when done or when the screen closes). The tablet has no keyboard at any step.

1. `Export` → `Set up server` → the setup screen shows a QR code and the address `http://<tablet-ip>:<port>/s/<nonce>` and the text `Open this page on your phone or computer in the same Wi-Fi.` (a plain-HTTP page on the LAN: it carries the server address, the one-time pairing code and a public CA certificate; **no password or token ever goes through it**).
2. On the second device a form (served by the tablet, no external resources) has: `Server address` (`https://…`), `Pairing code` (the 8-character one-time code that the user's rmfakecloud web UI shows under "Add device"), and an optional `CA certificate (PEM)` text area. The page says what each is.
3. The tablet receives the form (size ≤ 32 KiB, strict parse, address must be `https://host[:port]` with no path, user info or query), connects to that address **once**, and runs the pairing: `POST /token/json/2/device/new` with `{code, deviceDesc, deviceID}` (the `deviceID` a random UUID from `/dev/urandom`; `deviceDesc` the fixed string decided by the verification in section 0, `desktop-linux`-style values are unverified) → device token; then `POST /token/json/2/user/new` with it once, to prove it works. Both succeed → the files are written (decision 9), the upload is switched on, and the screen says `Paired with <host>. Files you export can now be sent there.` A wrong or used code: `The server did not accept the pairing code. Make a new one in the web page of your server.`
4. `Switch off` (a button on the export screen when set up) sets `Also send to my server` off for good without forgetting the pairing; `Forget server` deletes the token and CA files and tells the user `Forgotten on this tablet. To remove the device from your server, delete it in its web page.` (a tablet cannot revoke the device token: the API has no such call in what was read, unverified).

The listener is open only while the setup screen is shown and not while a Lichess game is running. If the listener cannot start (no network address): `No Wi-Fi: the tablet has no address to show. Connect to Wi-Fi first.` and no connection is made.

### 8. Folders: later, not now (recommendation)

The device API cannot name a folder. Folders need the account's e-mail and password and a 24-hour web UI login (separate JWT, separate API). That means a password at rest on the tablet, a daily re-login and a second set of failure modes, for something the user does with one drag on the tablet. This change builds the device API path only. If folders become a requirement, a follow-up adds a second mode (credentials, folder list, `parent` field of `POST /ui/api/documents/upload`), and does not mix the two.

### 9. Tokens, files and TLS

- **Files** in the data directory, created with mode `0600` as temp file, `fsync`, rename (exactly decision 7 of `lichess-play`; the same helper): `rmfakecloud.json` = `{"version":1,"server":"https://host:port","deviceId":"…","deviceToken":"…"}`, size ≤ 8 KiB, strict parse, token charset `[A-Za-z0-9._-]`, ≤ 4 KiB; an optional `rmfakecloud-ca.pem` (≤ 64 KiB, ≤ 8 certificates, only `CERTIFICATE` blocks). Mode bits wider than `0600` are fixed at load; a damaged file counts as "not set up" and is deleted, with a notice on the export screen. The files are not part of the saved game and the save code never reads them. The **user token** (3 hours) lives in memory only and is fetched when needed.
- **Never logged.** Token types with `Debug` printing `Token(…)` and no `Display`; errors are the app's own enum with fixed texts, never the library's text (it can contain a URL) and never the server's text. A test with a canary token fails the build if the canary appears on stderr, in the notice, in an error text or in any file of the data directory except the token file.
- **TLS:** HTTPS only, `ureq` 3 + `rustls`/`ring` with bundled roots (decision 2 of `lichess-play`). A user CA file is added to the `RootCertStore` **in addition to** the bundled roots, for the rmfakecloud client only (the Lichess client never sees it). A certificate error is told as: `The server's certificate is not trusted. Add your server's CA certificate in the setup.` and a date error as `The tablet's date or time looks wrong.` Plain HTTP is refused except `127.0.0.1` in tests. The tablet's own system store is not used (unverified there, and would add a dependency).
- **One base, no redirects:** the client is built for the one stored server; its functions take paths, never URLs; redirects are off (a `3xx` is an error and its `Location` is not followed or logged); no proxy; a generic `User-Agent: Paperchess/<version>`. Name resolution and static linking follow `lichess-play`'s task 1.2 (its resolver finding for armv7 is recorded there; aarch64 is unverified).

### 10. The upload

Only after the PDF is written and only if upload is on **and** the user tapped an export button of this session with `Also send to my server: Yes`:

1. A worker thread (the controller loop does not block; the export screen shows `Sending…`) gets a user token with `POST /token/json/2/user/new` (device token as bearer) unless it holds one younger than 2 h.
2. `POST /doc/v2/files` with `Rm-Meta: base64({"file_name":"<stem>"})`, `Content-Type: application/pdf`, the PDF bytes as body (≤ 2 MiB). A `2xx` is success; the body is not used. The older `POST /doc/v1/files` is the fallback if v2 answers `404` (unverified which one the user's version has: section 0).
3. Timeouts: connect 10 s, whole request 60 s. At most one request at a time, no retry loop: a failure is shown and the user taps `Send again`.
4. **Failure handling, each with a fixed text**; the local file is always already saved and the text says so:
   - no route, DNS or connect failure, or Wi-Fi off: `Saved on the tablet. Your server could not be reached.`
   - timeout: `Saved on the tablet. Your server did not answer in time.`
   - TLS error: the certificate text of decision 9.
   - `401` on `user/new` (device token revoked or server reset): `Your server no longer accepts this tablet. Set up the server again.` and a button `Set up server`; the files are kept until the user sets up again or forgets (a single-use code cannot be reused automatically). A `401` on the upload only (user token expired early): one new `user/new`, one retry of the upload, then as above.
   - `409`, `413`, `4xx`, `5xx`, malformed answer, redirect: `Saved on the tablet. Your server refused the file (error <status>).` (the number is the only part of the answer shown).
5. A successful upload shows the success text; the export screen's `Send again` button appears after any failure and re-sends the same file (not a new export).
6. Notification: the server notifies the tablet's websocket; whether the document appears at once or at the next sync is unverified (open question 6). Paperchess says `It appears in your library after the tablet syncs.` and promises no timing.

**No connection otherwise:** with the upload off, never set up, or on a screen other than export or setup, no socket to the server is opened, no DNS lookup is made, no thread of the client exists. A test with a listener that fails on any accept proves it: starting the app, playing, exporting with upload off, and shutting down make no connection.

### 11. Untrusted input

Everything from the server is untrusted: status lines, headers, bodies (bounded to 64 KiB read, then dropped), JSON (strict, types checked, unknown fields ignored), token strings (charset and length), certificates. The 409 and error bodies are not shown. No `unwrap` or index on a server value; a malformed answer is `refused`. Fuzz-style tests feed truncated, oversized and wrong-type answers from a fake server. The pairing form from the second device is untrusted too (size, charset, URL shape).

### 12. Rule changes in `AGENTS.md` and `README.md`

`AGENTS.md`, rule "offline" — from:

> - The app works fully offline until the user signs in to Lichess. No telemetry.

to:

> - The app works fully offline until the user signs in to Lichess. No telemetry. One exception besides Lichess: when the user has set up an upload to their own rmfakecloud server and switched it on, exporting sends that one document to that server, only when the user exports. Nothing else is sent anywhere except to lichess.org.

Token rule — from:

> - The Lichess token stays in a file only its owner can read, and out of logs and error messages.

to:

> - The Lichess token and the rmfakecloud tokens stay in files only their owner can read, and out of logs and error messages.

Untrusted rule — from `Untrusted: everything from Lichess, saved game files, …` to `Untrusted: everything from Lichess and from the rmfakecloud server, saved game files, …`.

`README.md` says `Everything the app needs is in the folder: no network at runtime.` (install section). It is true today and stays; the section on the idea says "works without Wi-Fi or an account", which stays true for everything but the opt-in upload. `README.md` describes only what is built, so it changes in task 10.1, when the upload exists: the sentence gets `, except the optional upload of an export to your own rmfakecloud server`. `packaging` needs no change (installing needs no network).

## Risks / Trade-offs

- The PDF may look wrong on the Paper Pro (scaling) or the pieces may be too thin: mitigated by line widths and `Manual:` 11.2.
- A second network client in the app widens the attack surface: bounded by one stored host, no redirects, opt-in, and the setup listener being open only on its screen.
- The pairing form travels over plain HTTP on the LAN: a person on the same Wi-Fi who sees the page address can use the one-time nonce before the user does, or read the code; the code is single-use and short-lived, and the result is a pairing to the user's own server, so the worst case is a hijacked pairing, not a leaked credential. Same model as `lichess-play`'s listener.
- rmfakecloud's device API is not documented as a stable interface (it is whatever xochitl uses); a server update can break it. The failure texts above cover it and the local file is never lost.
- Tokens of a paired device have no expiry; `Forget server` removes them from the tablet only.

## Migration

None: new folder and files; no existing file changes.
