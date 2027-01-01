# Tasks

Every section leaves `make check` passing (no warning). Tests need no tablet and no Wi-Fi: PDF output is checked by a minimal PDF checker written for the tests (`qpdf` is not in the sandbox; a test additionally runs `qpdf --check` when `which qpdf` finds it, and says so when it skips). Each task names the spec scenarios it covers (`capability: scenario`). What only the tablet can show is a `Manual:` check: section 0 and section 7. The upload to an rmfakecloud server (the old sections 6–8, the server tests of section 0 and the upload parts of sections 10 and 11) is not part of this change: it moved to `openspec/changes/rmfakecloud-upload/`.

## 0. Verify on the tablet (manual)

These are the offline facts of PAPER-20 that only the tablet can show. Their results are written into `design.md` (replace "unverified").

- [ ] 0.1 Manual: does a PDF of 1404×1872 pt show on a reMarkable 2 and on a Paper Pro family tablet without bars or cropping (put a hand-made export PDF into the library through the USB web interface)? Is the dark-square grey 0.78 readable on both?
- [ ] 0.2 Manual: does the USB web interface at `http://10.11.99.1` accept the PDF and show it without a restart (the import path the user is told)?

## 1. The export module: files and atomic writes

- [x] 1.1 `backend/src/export/files.rs`: the folder (`export/` of the data directory, mode 0755, created on first use), file names from kind, UTC time and slug (`[a-z0-9-]`, ≤ 80), counter suffix on a clash, 200-file limit, atomic write (temp `.<name>.tmp`, `fsync`, rename, `fsync` of the folder; reuse `save.rs`'s helper if it has one), removal of leftover `.tmp` files, no write outside `export/`. Dates by hand as in `game-archive`, or via its helper when merged. Tests: `export: Two exports in the same minute`, `export: The folder is full`, `export: The app is closed during an export` (a test kills the write between temp file and rename by calling the two halves), `export: The disk is full or read-only` (read-only directory), names with only allowed characters for hostile slugs.
- [x] 1.2 A guard test for `export: Nothing is written to the library folder`: the export code takes only the data directory; a test that scans the sources of `backend/src/export/` and fails on the string `remarkable/xochitl` or a call to `systemctl`, plus a runtime test with a temporary fake root that is checked unchanged.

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

## 6. Documentation and rules

- [x] 6.1 `README.md` (changed only here, because it describes only what is built): describe the export (what it writes, where, how to import it); add the export folder to the data-folder description; keep the section on the idea as is. **The `no network at runtime` line stays as it is: nothing is sent.**
- [x] 6.2 `THIRD_PARTY.md`: note that the piece pictures appear in exports (in `scripts/package.sh`, which writes `THIRD_PARTY.md`).
- [x] 6.3 `make check` passes with no warning, and `make package` builds both folders.

## 7. Manual checks

- [ ] 7.1 Manual: export a game, a position and a puzzle on a reMarkable 2; import them through the USB web interface; open them in the library and annotate with the pen. Nothing in `/home/root/.local/share/remarkable/` was written by Paperchess.
- [ ] 7.2 Manual: the same PDF on a Paper Pro family tablet: page scaling (no bars, no crop), board readable, piece lines not too thin, dark squares readable in greyscale and on the e-ink screen. Ghosting after the export screen's refresh of the result area.
- [ ] 7.3 Manual: touch targets on the export screen with a finger (≥ 140 px).
