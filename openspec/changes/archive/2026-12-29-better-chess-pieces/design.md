# Design

## Context

`frontend/Piece.qml` is the only place that knows how a piece looks; the board and the promotion picker both use it. It is a `Text` with a character from `Texts.glyphs`. Squares are 175 or 176 px, promotion choices 200 px. The dark squares are `#bcbcbc`.

`scripts/make-qrc.sh` lists only files directly in `frontend/`, and `package-test.sh` rejects any resource from a subfolder, so that the AppLoad test stub never ships.

## Goals / Non-Goals

**Goals:** a set that is sharp on e-ink, has a clear licence, and needs no new Qt module on the tablet.

**Non-Goals:** support for several sets or other sizes.

## Decisions

### 1. The set: cburnett

Eight sets from Lichess's repository with a licence that fits GPL-3.0 were drawn at board size on the app's two square colours and compared in greyscale:

| Set | Licence | On e-ink |
|---|---|---|
| **cburnett** | GPL-2.0-or-later | pure black and white, familiar, clear details |
| chessnut | Apache-2.0 | pure black and white, thinner lines; the runner-up |
| mpchess | GPL-3.0-or-later | bold and plain, small pawns and rooks |
| merida | GPL-2.0-or-later | grey gradients in the white pieces |
| fantasy, celtic, spatial | MIT | gradients; black pieces are dark grey |
| rhosgfx | CC0 | mid-grey; black pieces are close to the dark squares |

Gradients cost contrast and are dithered on e-ink. Many other sets there (staunty, maestro, california and more) are CC BY-NC-SA: the non-commercial condition does not fit GPL-3.0.

The source is `public/piece/cburnett/` of `lichess-org/lila` at commit `63d3e5025b18497003f2590959d7f00e48ebbd89`; the licence is stated in that repository's `COPYING.md`. "Or later" lets us use it under GPL-3.0, so `LICENSE` already holds the right text.

Changing the set later means replacing the files and the credit; no code changes.

### 2. PNG in the app, SVG as the source

The app ships PNG files. Tried in the sandbox image (Qt 6.8.2): a PNG loads, and an SVG fails with `Unsupported image format`, because Qt's SVG plugin is not installed. Whether the tablet has that plugin is unknown, and PNG does not need it.

The 12 SVG files are committed unchanged in `assets/pieces/`, as the source the GPL asks for. The PNG files are made from them once, by hand, and committed, like `package/icon.png`; `make check` and `make package` never render anything. The command goes into `docs/packaging.md`. It was tried on the Mac with `uv run --with cairosvg`; Homebrew's own `cairosvg` is currently broken there.

### 3. One size, 170 px, never scaled

Every picture is 170×170 px with a transparent background and is centred with `Image.Pad`. A 170 px picture fits a 175 px square and a 200 px choice, so one file serves both. The artwork has a margin of its own, which keeps the 10 px selection border free (measured: at least 12 px on every side, in all twelve).

Tried in the sandbox: in a 175 px square, every opaque pixel is drawn exactly as stored, with no blur from the odd difference of 5 px.

Alternative: filling the square. That scales by a fraction of a pixel and blurs the outlines.

### 4. Flat file names

The files are `frontend/piece-wK.png` to `piece-bP.png`: colour, then piece. The FEN letter alone would not work, because `K.png` and `k.png` are the same file on a Mac. They sit directly in `frontend/`, so `make-qrc.sh` only gains one more pattern and the rule against subfolders stays as it is.

### 5. Screen, touch and refresh

- Layout and touch targets at 1404×1872 do not change: the board, the squares and the 200 px promotion choices keep their sizes.
- Refresh does not change: a square redraws only when its piece changes. The test counter in `BoardView.qml` listens to the text of `Piece` today and will listen to its `piece` property.
- Empty state: no piece means no picture source, which draws nothing and logs nothing.
- Waiting: pictures come from the app's own resources and load at once, so there is no loading state.
- Error: a missing picture would leave a square empty. That can only be a packaging fault, so the package test checks for all twelve.

## Risks / Trade-offs

- [Solid black areas may ghost more than today's characters] → Manual check on the tablet.
- [The target ring on a capture is black, so it is hard to see on a black piece; this is already so with today's characters] → Not changed here; worth a small change of its own.
