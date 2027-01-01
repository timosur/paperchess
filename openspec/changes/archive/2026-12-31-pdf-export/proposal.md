# Proposal

## Why

A game, a position or a puzzle on Paperchess cannot leave the tablet. The user would like to annotate it with the pen in the reMarkable library, keep it, or look at it in another program. Research (task PAPER-20) found that writing into the library folder of xochitl is the riskiest route (undocumented format, a restart kills the AppLoad app, sync can spread a damaged entry), and that the safe route needs only a PDF in Paperchess's own folder.

## What Changes

- **Export** (new capability `export`, for everyone, offline): the backend writes a PDF of a position, of a game, or of a puzzle, and a PGN of a game, into `export/` of the data directory (`/home/root/.local/share/paperchess/export/`). The PDF is hand-written in Rust (no new dependency), 1404×1872 pt, with a board diagram drawn from the cburnett piece paths, the result and the move list; marked mistakes get one position page each when `game-analysis` exists. Files are written atomically (temp file, `fsync`, rename, `fsync` of the folder). The user is told the path and how to import the file (USB web interface or a computer).
- **Where** (`start-menu`, `game-screen`): an `Export` button on the start menu and on the panel that opens when a game ends opens an export screen for the current game or position. The viewer of `game-archive` and the puzzle screen of `local-puzzles` plug in as sources when they land; the current game and position work without them.

Out of scope, deliberately:

- **Any upload or sending** (to an rmfakecloud server or anywhere else): it is the separate later change `rmfakecloud-upload`, which builds on this one and needs `lichess-play` first.
- **Any write into `/home/root/.local/share/remarkable/xochitl/`** (rejected by the board member): no metadata files, no folder entries, no restart of xochitl.
- Importing PGN, sharing by other means (mail, Bluetooth), several games in one PDF, export of a running Lichess game (it stays closed to anything that looks like help; a finished one can be exported once `lichess-play` stores it), choice of paper size or piece set.

Works offline? **Yes: the export, the PDF and the PGN need no network, and nothing is sent anywhere.**

## Capabilities

### New Capabilities

- `export`: what can be exported, the PDF and PGN contents, file names, limits, atomic writing, what the user is told, failures.

### Modified Capabilities

- `start-menu`: the `Export` button.
- `game-screen`: the `Export` button of the game-over panel.

## Impact

- New backend module `backend/src/export/` (pdf writer, board drawing, pgn, files); `texts.rs` and `Texts.js` gain the texts; the controller gains the screen `export`; new QML `ExportScreen.qml`.
- Dependencies: **none.**
- Interaction with open changes: `game-archive` (export of archived games from its viewer), `game-analysis` (position pages for marks), `local-puzzles` (export of a puzzle). Each is a small follow-up when it merges (tasks section 9); this change builds and tests without them.
- `README.md` changes with the code (task 6.1). `AGENTS.md` is not changed by this change.

## Open questions

Each has a recommendation; none blocks the work.

1. **Page size.** Recommended: 1404×1872 pt on every tablet (the Paper Pro's 1620×2160 has the same 3:4 ratio; unverified, see `Manual:` checks). Alternative: A4, which reflows less well on the e-ink screen.
2. **Exports are never deleted by the app.** Recommended, with a limit of 200 files that refuses further exports with a text. Alternative: keep the newest N like the archive does; this deletes files the user may not have imported yet.
