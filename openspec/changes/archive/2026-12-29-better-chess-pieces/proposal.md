# Proposal

## Why

The pieces are Unicode characters, so their look depends on whatever font the tablet has: they may be thin, uneven, or missing. A drawn piece set looks the same everywhere and is easier to read on e-ink.

## What Changes

- The board and the promotion choices show the **cburnett** piece set by Colin M.L. Burnett, known from Lichess and Wikipedia, instead of Unicode characters.
- The pictures are stored in the repository and compiled into the app. Nothing is downloaded at runtime: the change works fully offline.
- The package and `README.md` name the author, the origin and the licence of the pieces (GPL-2.0-or-later, used here under GPL-3.0).

Out of scope:

- A setting to choose between piece sets.
- New colours or patterns for the squares, the app icon, or the marks for selected and target squares.
- Piece symbols in the move list, which stays text.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `game-screen`: adds how pieces look.
- `packaging`: adds the credit for the piece artwork.

## Impact

- `frontend/Piece.qml`, one line of `frontend/BoardView.qml`, `frontend/Texts.js` (the characters go away), 12 new PNG files in `frontend/`, and their 12 SVG sources in `assets/pieces/`.
- `scripts/make-qrc.sh`, `scripts/package.sh`, `scripts/package-test.sh`.
- `README.md`, `docs/packaging.md`.
- The package grows by about 60 KB. No new dependency, and no change to the backend or to saved games.
- The change `lichess-play` uses the same board and gets the new pieces without any work.
