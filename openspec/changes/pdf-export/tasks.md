# Tasks

Every section leaves `make check` passing (no warning). Tests need no tablet, no real rmfakecloud and no Wi-Fi: PDF output is checked by a minimal PDF checker written for the tests (`qpdf` is not in the sandbox; a test additionally runs `qpdf --check` when `which qpdf` finds it, and says so when it skips), and the upload is tested against a fake rmfakecloud (a `TcpListener` on `127.0.0.1` with scripted replies; TLS cases use a test CA and certificates committed as fixtures under `backend/tests/fixtures/export/`). Each task names the spec scenarios it covers (`capability: scenario`). What only the tablet or a real server can show is a `Manual:` check: section 0 (the gate) and section 11. Sections 1–5 need nothing from `lichess-play`; sections 6–8 build on its network layer (open question 1).

## 0. Verify first (manual; before any upload code)

These are the tests of the PAPER-26 report and the open facts of PAPER-20. Their results are written into `design.md` (replace "unverified"). The board member runs them on their own server and tablet; do not record the server's address or credentials anywhere.

- [ ] 0.1 Manual: upload a small PDF in the rmfakecloud web UI, top level and into a folder. Does it appear on the tablet without touching Sync, and how fast? Which rmfakecloud version and firmware? (open question 6)
- [ ] 0.2 Manual: with `curl` from a computer, run the device flow: pairing code from the web UI → `POST /token/json/2/device/new` `{"code","deviceDesc","deviceID"}` → `POST /token/json/2/user/new` → `POST /doc/v2/files` with `Rm-Meta: base64({"file_name":"test"})`, `Content-Type: application/pdf`. Record: the `deviceDesc` values the server accepts, whether v2 or v1 exists, how the entry is named, whether the tablet shows it and the server logs `notify sync`, and the exact status codes of a used code, a bad token and a duplicate name.
- [ ] 0.3 Manual: leave the setup for more than 3 hours, then upload again with the old user token: is it a `401`, and does fetching a new user token with the same device token work? (token refresh, decision 10)
- [ ] 0.4 Manual: from the tablet, fetch the server's URL with `wget` or `curl` and read the certificate chain: which CA signs it, is the CA in the bundled roots (public CA) or does the user need the CA file? (decision 9)
- [ ] 0.5 Manual (only if folders are wanted, decision 8): `POST /ui/api/login`, `POST /ui/api/folders`, `POST /ui/api/documents/upload` with `parent`; check placement on the tablet.
- [ ] 0.6 Manual: does a PDF of 1404×1872 pt show on a reMarkable 2 and on a Paper Pro family tablet without bars or cropping (put the hand-made test PDF of task 2.1 into the library through the USB web interface)? Is the dark-square grey 0.78 readable on both?
- [ ] 0.7 Manual: does the USB web interface at `http://10.11.99.1` accept the PDF and show it without a restart (the import path the user is told)?

## 1. The export module: files and atomic writes

- [x] 1.1 `backend/src/export/files.rs`: the folder (`export/` of the data directory, mode 0755, created on first use), file names from kind, UTC time and slug (`[a-z0-9-]`, ≤ 80), counter suffix on a clash, 200-file limit, atomic write (temp `.<name>.tmp`, `fsync`, rename, `fsync` of the folder; reuse `save.rs`'s helper if it has one), removal of leftover `.tmp` files, no write outside `export/`. Dates by hand as in `game-archive`, or via its helper when merged. Tests: `export: Two exports in the same minute`, `export: The folder is full`, `export: The app is closed during an export` (a test kills the write between temp file and rename by calling the two halves), `export: The disk is full or read-only` (read-only directory), names with only allowed characters for hostile slugs.
- [x] 1.2 A guard test for `export: Nothing is written to the library folder`: the export code takes only the data directory; a test that scans the sources of `backend/src/export/` and `backend/src/rmfakecloud/` and fails on the string `remarkable/xochitl` or a call to `systemctl`, plus a runtime test with a temporary fake root that is checked unchanged.

## 2. The PDF writer and the board drawing

- [x] 2.1 `export/pdf.rs`: a small writer (objects, pages, content streams, base-14 fonts, xref, trailer; text escaped for `( ) \`; ASCII only). `export/check.rs` (test-only module): a minimal PDF checker that parses the output (header, `startxref`, xref offsets point at `N 0 obj`, page count matches `/Count`, every page has a content stream whose length matches, and operators balance `q`/`Q`). Covers `export: The file is a valid PDF`; runs `qpdf --check` too when installed.
- [x] 2.2 `export/pieces.rs`: piece paths converted from `assets/pieces/*.svg` into constants; a test reads the SVGs and re-derives the constants (fails when they differ or when an SVG uses an unsupported command). One line in `THIRD_PARTY.md` says the pieces also appear in exports (check what `make package` expects of that file). **Deferred to a later round (file ownership): the `THIRD_PARTY.md` line.**
- [x] 2.3 `export/board.rs`: draws the board in the layout of `design.md` decision 2 (1200 pt, 150 pt squares, grey 0.78, coordinates, orientation, last-move frame, all pieces). Tests: the content stream of the start position has 32 piece paths and 64 square fills; an upside-down orientation for Black; a golden file of the content stream of one position committed under `backend/tests/fixtures/export/` (reviewed once by looking at it on the tablet: 11.2). **Golden file written by the test (`UPDATE_GOLDEN=1`); not yet looked at on the tablet (11.2).**
- [x] 2.4 Layout of game, position and puzzle documents (`export/document.rs`): page 1, move columns of 40 lines, footers, 1000 half-move cut and note, 2 MiB limit, `Game in progress`. Tests: `export: Export of a finished game`, `export: A long game continues on more pages` (200 half-moves, each move once and in order, checked by extracting the text strings from the content streams), `export: The position after a chosen move`, `export: A game that is too long` (1500 plies; and a forced size over 2 MiB fails with `This game is too long to export.` and writes nothing), `export: A game still in progress`. **Note: with 12 moves on page 1 and 80 on later pages (design decision 2), 200 half-moves take a third page, not a second as the scenario says; the test follows the design. The mistake and puzzle plug-in point is `document::game_pages` / `finish`, which takes more pages.**

## 3. PGN

- [x] 3.1 `export/pgn.rs`: the seven-tag roster, optional `FEN`/`SetUp`/`Termination`, SAN from the game's own move list, wrapping at 80 characters, ASCII. Tests: `export: PGN of a game` (replay the PGN with the repository's chess library and compare the final FEN), a start position that is not standard, a game in progress `*`, a name with `"`.

## 4. Controller, screen and texts

- [x] 4.1 Backend: commands `export` (kind: `gamePdf`, `gamePgn`, `positionPdf`, `puzzlePdf`), screens `export` and the subject line; the export runs on the controller thread for the (short) file work; results as a `export` field of the state message (`path`, `text`, `kind`); no change to the saved game, engine or board; refused while a Lichess game, seek or puzzle is open. Texts in `texts.rs`/`Texts.js` exactly as in the specs. Tests: `export: Back leaves everything as it was`, `export: The engine and the board` (fake engine and fake board), `export: Not during a Lichess game`, `export: Success message`, `export: Nothing is written ...` again through the controller. **Deviations: commands are `exportOpen`, `export {kind}` (`gamePdf`, `gamePgn`, `positionPdf`; `puzzlePdf` waits for section 5) and `exportBack`; the state has `exportAvailable` and a flat `export` object `{subject, kind, ok, path, text, hint}`.**
- [x] 4.2 QML `ExportScreen.qml` at 1404×1872: title, subject line, three buttons (≥ 140 px), result area (only it refreshes), `Back`. Tests: layout (nothing overlaps, no text cut), states empty / working / success / error, only the result area changes (the existing refresh test pattern).
- [x] 4.3 `start-menu: The menu opens the export` (both scenarios) and `game-screen: The game-over panel offers export` (both scenarios): the buttons, their place without moving other parts, and the way back. Tests in the QML tests and a controller test of the screen change.

## 5. Archive viewer and puzzles plug in (when they exist)

- [x] 5.1 Only when `game-archive` is merged: an `Export` button in its viewer opens the same screen for the archived game (the position shown is the one of `Position as PDF`). Test with a stored game. If it is not merged, skip and say so in the summary.
- [x] 5.2 Only when `game-analysis` is merged: mistake pages (`export: Marked mistakes`) from the stored analysis, at most 20, the drops largest first; with no analysis file the pages are absent. Test with a fixture analysis file.
- [x] 5.3 Only when `local-puzzles` is merged: `Puzzle as PDF` with solution on page 2 from a puzzle on the puzzle screen. Test with a fixture puzzle.

## 6. The rmfakecloud client (needs the network layer of `lichess-play`)

- [ ] 6.1 `rmfakecloud/net.rs` on the shared `ureq` + `rustls`/`ring` agent: fixed base, paths only, redirects off, no proxy, generic `User-Agent`, bounded bodies (64 KiB), HTTPS only (loopback exception for tests), user CA added to the root store for this client only. Tests against the fake server: `rmfakecloud-upload: One server only` (a `302` to a second listener that must see nothing), `Plain HTTP`, `Own CA`, `Unknown CA`.
- [ ] 6.2 The device API calls: pairing, user token, upload v2 with v1 fallback, with the status and answer mapped into the app's own error enum (fixed texts only). Fake server tests: `Successful upload` (bytes, path and headers checked exactly), `Token expired early` (one retry), `Server down`, `Server hangs` (60 s total timeout made short by a test setting), `Device token revoked`, `Hostile answers` (oversized, truncated, wrong-typed JSON, invalid UTF-8, redirect: no panic, no server text shown).
- [ ] 6.3 Token and CA files (`rmfakecloud/store.rs`): mode 0600 by temp file + `fsync` + rename, strict parse, size and charset limits, fix of wider modes, deletion of damaged files, `Forget`. Tests: `Owner-only file`, `Wider mode is repaired`, `Damaged file` (truncated, wrong type, oversized), `Forget the server`, and the canary test `Canary token` over the failing requests of 6.2 (stderr, texts, the whole data directory).
- [ ] 6.4 A test that proves `No connection unless the user turned the upload on`: `Never set up` and `Upload switched off` run the controller with a listener that fails on any accept and a fake resolver that fails on any lookup, play, export with and without the toggle, and close.

## 7. Setup from a second device

- [ ] 7.1 The setup screen state and the listener (reuse the listener, nonce and QR code of `lichess-play`: its tasks for decision 6 and 8; if it has not merged, stop and say so): the page, the strict form parser (address shape, code charset and length, PEM with only `CERTIFICATE` blocks, ≤ 8, ≤ 32 KiB form), the pairing via the client of 6.2. Tests with a plain `TcpStream` as the phone: `Successful pairing`, `Code not accepted`, `Bad form input`, `No Wi-Fi`, `The setup is left`.
- [ ] 7.2 QML `ExportSetupScreen.qml` (QR drawn as in `lichess-play`, address text, states, `Back`) at 1404×1872; texts exactly as in the specs.

## 8. Upload in the export screen

- [ ] 8.1 The `Also send to my server` toggle (per export), `Switch off`, `Forget server`, `Set up server`, `Send again`; the worker thread for the upload with the controller polling its channel; `Sending…` state; results as in the spec. Tests: `The game goes on while sending` (a fake server that stalls 30 s while the fake engine replies; the reply is saved at once), `Send again` (the same file, no new export), `Closed or asleep while sending` (kill during the upload: the file and the save are intact), `Only PDF files are sent`.
- [ ] 8.2 QML for the toggle line and the new buttons; the result area shows every failure text of the spec; layout at 1404×1872 with the longest text.

## 9. Follow-ups when the other open changes merge

- [ ] 9.1 When `game-archive`, `game-analysis`, `local-puzzles` land after this change, their sections 5.1–5.3 become tasks of the second change to merge (each re-checks this change's deltas of `start-menu` and `game-screen`).

## 10. Documentation and rules

- [x] 10.1 `README.md` (changed only here, because it describes only what is built): describe the export (what it writes, where, how to import it) and the optional upload and its setup; change `Everything the app needs is in the folder: no network at runtime.` to say `…except the optional upload of an export to your own rmfakecloud server`; add the export folder and token files to the data-folder description; keep the section on the idea as is. The `AGENTS.md` rule texts are already changed in this change's branch (`design.md` decision 12). **Done without the upload part (sections 6–8 are not built): README describes the export only; the rmfakecloud sentence of the `no network` line waits for the upload.**
- [x] 10.2 `THIRD_PARTY.md`: note that rmfakecloud's API is used as described, none of its code (AGPL-3.0), and that the piece pictures appear in exports. **Done for the piece pictures (in `scripts/package.sh`, which writes `THIRD_PARTY.md`); the rmfakecloud note waits for the upload.**
- [ ] 10.3 `make check` passes with no warning, and `make package` builds both folders (the network crates build for both CPUs).

## 11. Manual checks

- [ ] 11.1 Manual: export a game, a position and (if built) a puzzle on a reMarkable 2; import them through the USB web interface; open them in the library and annotate with the pen. Nothing in `/home/root/.local/share/remarkable/` was written by Paperchess.
- [ ] 11.2 Manual: the same PDF on a Paper Pro family tablet: page scaling (no bars, no crop), board readable, piece lines not too thin, dark squares readable in greyscale and on the e-ink screen. Ghosting after the export screen's refresh of the result area.
- [ ] 11.3 Manual: touch targets on the export screen and the setup screen with a finger (≥ 140 px), the QR code scans from a phone, the setup form works on a phone and on a computer.
- [ ] 11.4 Manual: pairing with the board member's own rmfakecloud server (public CA, then own CA with the CA file), upload with the toggle on and off, the document appears in the library after sync (time noted), `Send again` after switching Wi-Fi off and on, `Forget server`, and a revoked device in the server's web page gives the re-pair text.
- [ ] 11.5 Manual: with the upload off and with no setup, check the router or the server log: Paperchess opens no connection to the server during a game and an export.
- [ ] 11.6 Manual: sleep the tablet and close the app during an upload; the game and the local file are intact at the next start.
