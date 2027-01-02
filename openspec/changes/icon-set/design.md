# Design: icon-set

## Decision 1: Tabler Icons v3.65.0 as the icon source

The icons come from the npm package `@tabler/icons` version 3.65.0 (MIT, Copyright (c) 2020-2026 Paweł Kuna), fetched from `https://registry.npmjs.org/@tabler/icons/-/icons-3.65.0.tgz` and checked against the npm `dist.integrity` of `https://registry.npmjs.org/@tabler/icons/3.65.0`. Only the used SVGs are copied into `assets/icons/` under their Tabler names, plus Tabler's `LICENSE` as `assets/icons/LICENSE`.

Mapping (outline unless noted; all verified to exist at v3.65.0):

| PNG | size | Tabler icon |
|---|---|---|
| back.png | 56 | `arrow-left` |
| previous.png | 56 | `player-skip-back` |
| next.png | 56 | `player-skip-forward` |
| play.png | 56 | `player-play` |
| practice.png | 56 | `target` |
| games.png | 56 | `chess` |
| moves.png | 56 | `list` |
| takeback.png | 56 | `arrow-back-up` |
| resign.png | 56 | `flag` |
| flip.png | 56 | `arrows-up-down` |
| restart.png | 56 | `rotate-clockwise` |
| abort.png | 56 | `circle-x` |
| draw.png | 56 | `equal` |
| board.png | 56 | `plug-connected` |
| board-off.png | 56 | `plug-connected-x` |
| avatar-engine.png | 72 | `robot` |
| avatar-person.png | 72 | `user` |
| package/icon.png | 128 | `chess-knight` filled |

File names, pixel sizes and PNG formats stay exactly as today, so `scripts/check-art.pl`, the qrc (`scripts/make-qrc.sh`) and the QML stay valid: button icons are black on transparent 8-bit RGBA, the avatars are 8-bit greyscale black on white, the app icon is 8-bit greyscale black on white. Tabler's `stroke-width="2"` (about 4.7 px at 56 px) is kept; icons stay centred in Tabler's own 24-unit box with no extra padding.

## Decision 2: rasterising with resvg

`scripts/make-icons.sh` (POSIX sh) renders `assets/icons/*.svg` to the PNGs with `resvg --width/--height`, setting `currentColor` to black by substitution in a temp copy. resvg is a build tool only (`cargo install resvg --locked`, on the Mac or in the sandbox with `--root /tmp/resvg`); it is not a dependency of the app and nothing goes into `Cargo.toml`. `docs/packaging.md` documents how to regenerate the icons on a Mac with the same script. `scripts/make-art.pl` and `scripts/make-icon.pl` are removed; the PNGs are committed.

## Decision 3: one border width, 3 px

Every border that is not a board mark becomes 3 px: `ScreenButton` (already 3, also inactive), the list rows of Recent/Marks/Openings (already 3), `ConfirmDialog` (5 → 3), `GameOverPanel` (5 → 3), `PromotionPicker` (4 → 3 and 2 → 3), the clock box, the eval bar, the export area and the avatar frame (already 3). Inactive stays grey `#909090` with fill `#e8e8e8` and the same 3 px. Board marks stay: selected square 10, last move 5, check 8, hint 12, unselected 1. Circles and the 45° capture corners stay antialiased by nature.

## Decision 4: integer button-row widths

`GameGeometry.js` gets one function that splits a row width into integer button widths: every button gets `floor(w)`, the first `remainder` buttons 1 px more, so widths plus the 12 px gaps fill 1356 exactly, for 4 to 8 buttons. The game screen's button row, the step row and the marks row (GameScreen.qml) and the Lichess game screen's row all use it. Example: 5 buttons in 1356 px → 1308 px for the buttons (4 gaps of 12), 1308/5 = 261.6 → widths 262, 262, 262, 261, 261.

## Decision 5: pixel-exact placement

- `ScreenButton`'s icon: `x: Math.round((root.width - width) / 2)`.
- The move outline (`MoveList.qml`) and the eval bar's fill, right edge and number box (`GameScreen.qml`): `Math.round` on every x and width.
- The Back button: (24, 12), 200 × 121 px. Today it is at y 4, 140 high, ending at 144, one white pixel row above the 3 px header line at 145–148. After the change there are 12 px of white above the line and the button's vertical centre (12 + 121/2 = 72.5) equals the title's centre (148/2 = 74, within half a pixel; the title slot is 144 high centred in 148). Inside, the icon is at y 12 and the label under it; the label still fits 28 px (min 22).
- Stacked rows share one line: rows in Recent/Marks (height 150) and Openings (height 100) are placed at `top + i*(height-3)`, so neighbouring borders overlap into one 3 px line instead of 6 px; each row keeps its full height as touch area.
