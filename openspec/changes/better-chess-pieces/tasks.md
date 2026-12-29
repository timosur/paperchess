# Tasks

## 1. Artwork

- [x] 1.1 Add the 12 SVG files of `public/piece/cburnett/` from `lichess-org/lila` at commit `63d3e5025b18497003f2590959d7f00e48ebbd89`, unchanged, as `assets/pieces/{w,b}{K,Q,R,B,N,P}.svg`. Verify: each file is identical to the one at that commit.
- [x] 1.2 Render them to `frontend/piece-{w,b}{K,Q,R,B,N,P}.png`, 170×170 px with a transparent background, on the Mac (the sandbox has no SVG renderer). Write the command, the origin and the licence into a section "The pieces" of `docs/packaging.md`. Verify: running the documented command again gives 12 pictures that look the same, and `file` reports 170×170 for each.

## 2. Pieces on the screen

- [x] 2.1 Write `frontend/tests/tst_pieces.qml`, and see it fail with the current characters. It covers the `game-screen` scenarios:
  - `Every piece has its picture`: all twelve load (`Image.Ready`), are 170 px, and have different sources.
  - `Promotion choices use the same pictures`: for White and for Black.
  - `Nothing to draw`: an empty square and a damaged position give no source and no image error.
  - `White and black pieces on both square colours`: for every piece on both square colours, count the black and white pixels of the grabbed square where the picture is opaque, so that the white of a light square does not count. Measured on the artwork: White's pieces are at least 40% white (the queen has the least), Black's at least 69% black (the king has the least).
  - `The selected square stays visible`: the outer 10 px of a selected square are black on all four sides, for every piece.
- [x] 2.2 Turn `frontend/Piece.qml` into an `Image` (`fillMode: Image.Pad`) that maps the FEN letter to its file, with an empty source for anything else; update its header comment. Make the `redraws` counter in `BoardView.qml` listen to `onPieceChanged`. Remove `glyphs` from `Texts.js`. Verify: 2.1 and the existing QML tests pass, `tst_dirty.qml` without changes, and `qmllint` has no warning.
- [x] 2.3 Update `README.md`: the `frontend/` entry no longer says Unicode glyphs, and the licence section credits Colin M.L. Burnett (cburnett, GPL-2.0-or-later). Verify: `grep -rni glyph README.md frontend` finds nothing.

## 3. Package

- [x] 3.1 Add the 12 names to `scripts/package-test.sh`, in `--sources` (the resource list) and for the built folder (the names inside `resources.rcc`), for the `packaging` scenario `All pictures are in the package`. See `--sources` fail, then add `*.png` to `scripts/make-qrc.sh` and fix its header comment. Verify: `scripts/gates.sh package` passes, and fails when one PNG is moved away.
- [x] 3.2 Add the credit to the `THIRD_PARTY.md` text in `scripts/package.sh`, and check for `Colin M.L. Burnett`, `cburnett`, the source address, the commit and `GPL-2.0-or-later` in `scripts/package-test.sh` (scenario `The credit travels with the package`). Verify: `make package` passes with its package test.
- [x] 3.3 Run `make check` and `make test-gates` in the sandbox image. Verify: both pass.

## 4. Manual checks

- [ ] 4.1 Manual: on the tablet, the app shows all pieces on the board and in the promotion choices; they are sharp, and White and Black are easy to tell apart at arm's length on light and dark squares.
- [ ] 4.2 Manual: on the tablet, play about ten moves with captures; no disturbing trace of a black piece stays on the square it left.
