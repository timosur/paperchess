# Change proposal: icon-set

Replace the self-drawn button icons, avatars and app icon with the Tabler Icons set (v3.65.0, MIT), and make every border and button-row geometry pixel-exact: one border width of 3 px everywhere, integer button widths that fill the 1356 px row exactly, the Back button at (24, 12) with 200 × 121 px so 12 px of white sit above the header line, and stacked list rows that share one 3 px line.

## Why

The board member finds the icons drawn by `scripts/make-art.pl` / `scripts/make-icon.pl` "quite off" and wants an icon set from the internet. The borders, the Back button's above all, are "off": today Back sits at y 4 with 140 px height, ending at 144, one white pixel row above the 3 px header line at 145–148, so two black lines sit 1 px apart. The button rows divide 1356 px into fractional widths (261.6, 183.43, …).

## What changes

- The PNGs in `frontend/` (button icons 56×56, avatars 72×72) and `package/icon.png` (128×128) are rendered from Tabler Icons v3.65.0 SVGs by a new `scripts/make-icons.sh` (resvg); file names, pixel sizes and PNG formats stay, so `scripts/check-art.pl`, the qrc and the QML stay valid. `scripts/make-art.pl` and `scripts/make-icon.pl` are removed.
- One border width, 3 px, for every button, list row, dialog, the game-over panel, the promotion picker, the clock box, the eval bar, the export area and the avatar frame. Board marks (selected 10, last move 5, check 8, hint 12, unselected 1) stay as they are.
- Button rows split 1356 px into integer widths (`floor(w)`, the first `remainder` buttons 1 px more) via one function in `GameGeometry.js`, used by the game screen, the step row and the Lichess screen.
- The icon in `ScreenButton` is centred with `Math.round`; the move outline and the eval bar round every x and width.
- The Back button is at (24, 12), 200 × 121 px; its vertical centre equals the title's.
- Rows in Recent/Marks (height 150) and Openings (100) are placed at `top + i*(height-3)` so neighbouring borders overlap into one 3 px line; the touch area keeps its full height.

## What is out of scope

- The chess pieces (`piece-*`, `small-*`, `assets/pieces/`) stay as they are.
- No layout changes beyond the items above, no new features, no Rust changes.
- How the icons read and ghost on the tablet is a manual check, not done here.

## Offline

The change works fully offline at runtime; the icon SVGs are fetched once at build time and committed, together with Tabler's `LICENSE` in `assets/icons/LICENSE` and an origin note in `THIRD_PARTY.md`, `docs/packaging.md` and `README.md`.
