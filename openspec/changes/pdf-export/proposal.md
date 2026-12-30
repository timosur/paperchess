# Proposal

## Why

A game, a position or a puzzle on Paperchess cannot leave the tablet. The user would like to annotate it with the pen in the reMarkable library, keep it, or look at it in another program. Research (tasks PAPER-20 and PAPER-26) found that writing into the library folder of xochitl is the riskiest route (undocumented format, a restart kills the AppLoad app, sync can spread a damaged entry), and that the safe route needs only a PDF in Paperchess's own folder. Users who run their own rmfakecloud server can get the same PDF into their library by the tablet's normal sync, with one more opt-in step.

## What Changes

- **Export** (new capability `export`, for everyone, offline): the backend writes a PDF of a position, of a game, or of a puzzle, and a PGN of a game, into `export/` of the data directory (`/home/root/.local/share/paperchess/export/`). The PDF is hand-written in Rust (no new dependency), 1404×1872 pt, with a board diagram drawn from the cburnett piece paths, the result and the move list; marked mistakes get one position page each when `game-analysis` exists. Files are written atomically (temp file, `fsync`, rename, `fsync` of the folder). The user is told the path and how to import the file (USB web interface or a computer).
- **Where** (`start-menu`, `game-screen`): an `Export` button on the start menu and on the panel that opens when a game ends opens an export screen for the current game or position. The viewer of `game-archive` and the puzzle screen of `local-puzzles` plug in as sources when they land; the current game and position work without them.
- **Optional upload** (new capability `rmfakecloud-upload`, opt-in): the user can pair Paperchess with their own rmfakecloud server as its own device, from a second device (phone or computer), and switch `Send to my server` on. After that, an export also uploads the PDF to that server; the tablet then receives it through its normal sync, at the top level of the library. Server address, pairing code and an optional CA file are entered on the second device; nothing is typed on the tablet. Tokens are kept in owner-only files and never logged. No connection is opened unless the user turned the upload on and exports.
- **Rules** (`AGENTS.md`, in this change's branch): the offline rule gets one exception for that upload, the token rule covers the rmfakecloud tokens, and the untrusted list gains the server's responses. The exact old and new texts are in `design.md` (decision 12).

Out of scope, deliberately:

- **Any write into `/home/root/.local/share/remarkable/xochitl/`** (rejected by the board member): no metadata files, no folder entries, no restart of xochitl.
- Choosing a folder on the server (needs the account's e-mail and password and the web UI API; see `design.md` decision 8 — later, if wanted), uploading to the real reMarkable cloud or any other service, upload to the USB web interface at `10.11.99.1`, reading xochitl's own tokens.
- Importing PGN, sharing by other means (mail, Bluetooth), several games in one PDF, export of a running Lichess game (it stays closed to anything that looks like help; a finished one can be exported once `lichess-play` stores it), choice of paper size or piece set.
- Changing `README.md` now (it describes only what is built; the needed change is a task).

Works offline? **Yes: the export, the PDF and the PGN need no network.** Only the opt-in upload uses the network, and only to the server the user configured.

## Capabilities

### New Capabilities

- `export`: what can be exported, the PDF and PGN contents, file names, limits, atomic writing, what the user is told, failures.
- `rmfakecloud-upload`: the opt-in upload to the user's own rmfakecloud server: pairing, tokens, TLS, the upload, failures, and the guarantee of no connection otherwise.

### Modified Capabilities

- `start-menu`: the `Export` button.
- `game-screen`: the `Export` button of the game-over panel.

## Impact

- New backend modules `backend/src/export/` (pdf writer, board drawing, pgn, files) and `backend/src/rmfakecloud/` (client, pairing, token files); `texts.rs` and `Texts.js` gain the texts; the controller gains the screens `export` and `exportSetup`; new QML `ExportScreen.qml`.
- Dependencies: **none for the export.** The upload reuses the network layer of `lichess-play` (`ureq` 3 + `rustls`/`ring`, listener, QR code), so it is built after that change is merged, or takes its network section with it (see "Open questions" 1). The user's CA is added to rustls's root store, no new crate.
- Interaction with open changes: `game-archive` (export of archived games from its viewer), `game-analysis` (position pages for marks), `local-puzzles` (export of a puzzle). Each is a small follow-up when it merges (tasks section 9); this change builds and tests without them.
- `AGENTS.md` changes now; `README.md` changes with the code (task 10.1).

## Open questions

Each has a recommendation; none blocks the work.

1. **Order with `lichess-play`.** The upload needs its HTTP client, local listener and QR code. Recommended: merge `lichess-play` first and build this change on it; the export part (sections 1–5) needs none of it and can ship earlier on its own.
2. **Folders on the server.** Recommended: not now. The device API puts documents at the top level only; folders need e-mail and password at rest and a daily re-login. The user moves the document on the tablet, and the move syncs back. Revisit when the board member says it is a hard requirement.
3. **Plain HTTP on a LAN.** Recommended: refuse (tokens would travel in the clear); HTTPS with a public CA or the user's own CA file only. If the board member's server is HTTP-only, a separate explicit opt-in with a warning can follow.
4. **Page size.** Recommended: 1404×1872 pt on every tablet (the Paper Pro's 1620×2160 has the same 3:4 ratio; unverified, see `Manual:` checks). Alternative: A4, which reflows less well on the e-ink screen.
5. **Exports are never deleted by the app.** Recommended, with a limit of 200 files that refuses further exports with a text. Alternative: keep the newest N like the archive does; this deletes files the user may not have imported yet.
6. **Does the notification make the document appear at once?** Depends on firmware and server version (unverified); `Manual:` check 0.2. The fallback is the tablet's own sync.
7. **Which rmfakecloud version and `deviceDesc`** the server accepts for a third device (unverified; verified first in section 0).
