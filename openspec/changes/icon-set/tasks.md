# Tasks: icon-set

## 1. Proposal

- [x] 1.1 `openspec/changes/icon-set/`: `proposal.md`, `design.md`, delta specs for `packaging`, `navigation`, `game-screen` and `start-menu`, this `tasks.md`; `openspec validate icon-set --strict` passes; committed as `docs: OpenSpec proposal icon-set`

## 2. Icons from Tabler Icons v3.65.0

- [x] 2.1 Fetch `https://registry.npmjs.org/@tabler/icons/-/icons-3.65.0.tgz`, check it against the npm `dist.integrity` of `https://registry.npmjs.org/@tabler/icons/3.65.0`, extract in an empty directory in `/tmp`, copy the 18 used SVGs to `assets/icons/` under their Tabler names plus `LICENSE` as `assets/icons/LICENSE`
- [x] 2.2 `scripts/make-icons.sh` (POSIX sh): render `assets/icons/*.svg` to the PNGs with `resvg --width/--height`, `currentColor` set to black by substitution in a temp copy; keep file names, sizes and formats (buttons 56×56 black on transparent 8-bit, avatars 72×72 greyscale black on white, `package/icon.png` 128×128 greyscale from filled `chess-knight`); commit the PNGs
- [x] 2.3 Remove the icon, avatar and app-icon drawing from `scripts/make-art.pl` and remove `scripts/make-icon.pl`; remove their mentions from `scripts/package.sh`, `scripts/package-test.sh`, `docs/packaging.md` and `README.md` where they name the scripts
- [x] 2.4 Origin note (project, version 3.65.0, URL, MIT, copyright line) in `THIRD_PARTY.md` (made by `scripts/package.sh` ~line 204), `docs/packaging.md` and the README's sentence about the icons
- [x] 2.5 `scripts/check-art.pl` passes unchanged on the new PNGs (adapt it only if a size or format check conflicts, not the look)

## 3. Borders and geometry

- [x] 3.1 One border width of 3 px everywhere: `ConfirmDialog` 5→3, `GameOverPanel` 5→3, `PromotionPicker` 4→3 and 2→3; the rest already 3 (`ScreenButton` incl. inactive, list rows, clock box, eval bar, export area, avatar frame); board marks unchanged
- [x] 3.2 `GameGeometry.js`: one function splitting 1356 px into integer widths (floor + first `remainder` get 1 px more); use it in the game screen's button row, the step row, the marks row and the Lichess screen's row
- [x] 3.3 `ScreenButton.qml`: icon `x: Math.round((root.width - width) / 2)`
- [x] 3.4 `MoveList.qml` move outline and `GameScreen.qml` eval bar: `Math.round` every x and width
- [x] 3.5 `BackButton.qml`: x 24, y 12, 200 × 121 px; icon y 12, label under it; `Header.qml`'s title centre matches
- [x] 3.6 Recent/Marks rows at `top + i*(height-3)`, Openings at `top + i*(height-3)`; full touch height kept
- [x] 3.7 Any other fractional-pixel border made integer, listed in the PR

## 4. Tests

- [x] 4.1 Update `tst_buttons.qml` (widths, icon y), `tst_layout.qml:128,141,168,235,243`, `tst_navigation.qml:57-64,110-111` (Back 200×121 at 24,12), `tst_lichess_game.qml:102-105,544`, `tst_viewer.qml`, `tst_gameover.qml`, `scripts/package-test.sh` art list
- [x] 4.2 Add `test_button_rows_have_integer_widths_that_fill_the_row` (4–8 buttons, integer x/width, last ends at 1380), `test_back_sits_12_px_above_the_header_line`, `test_borders_are_3_px` (ScreenButton, ConfirmDialog, GameOverPanel, PromotionPicker, a Recent row), `test_stacked_rows_share_one_line`

## 5. Screenshots for the board member

- [x] 5.1 `frontend/tests/tst_screenshots.qml` (or `scripts/screenshots.sh`): renders the listed screens, saves PNGs only when `PAPERCHESS_SHOTS=<dir>` is set, otherwise only renders; `grabToImage` + `saveToFile` + `while (!done) wait(25)`; run with `QT_QPA_PLATFORM=offscreen /usr/lib/qt6/bin/qmltestrunner`
- [x] 5.2 Before/after artifacts written with `write_artifact` under /tmp: `before-<screen>.png` / `after-<screen>.png` (Home, Play, New game, game mid-game with capture, resign dialog, viewer step row, Recent with 4 games, Lichess game fake state, Back ×4 nearest-neighbour, button-row close-up)

## 6. Checks and docs

- [x] 6.1 `scripts/gates.sh fmt clippy test qmllint qmltest entry package armv7 aarch64`, `scripts/package-test.sh --sources` and `openspec validate icon-set --strict` all pass
- [x] 6.2 `README.md` and `docs/packaging.md` updated (Tabler icons, make-icons.sh, 3 px borders, Back geometry, integer row widths)
- [ ] 6.3 PR against the menu-navigation branch with the icon mapping table and the before/after artifact names

## 7. Manual checks

- [ ] Manual: how the Tabler icons read at arm's length on the tablet
- [ ] Manual: whether the icons and the 3 px borders ghost on e-ink
