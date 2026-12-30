# Tasks

Every section leaves `make check` passing (no warning). Nothing needs the network except task 0.1 (reading the dataset once). Each task names the spec scenarios it covers (`capability: scenario`). What only the tablet can show is a `Manual:` check in the last section. The change builds on `start-menu` (archived); `lichess-play` may or may not be merged first (design decision 5).

## 0. Verify first

- [ ] 0.1 Verify the dataset licence: read the licence file and README of `lichess-org/chess-openings` at the current commit and note the commit hash. If the files cannot be reached, ask with `request_approval` for the one host, with the reason. If the licence is not CC0 or another GPL-3.0-compatible licence, stop and use `ask_question`. Nothing from the dataset is committed in this task. Covers: `opening-library: Credit and origin` (the facts).
- [ ] 0.2 Check in the code that the assumptions of design 5 and 6 hold: `BoardView.qml` draws correctly at 1080 px width, takes no legal moves without them, and `Controller` ignores board moves on the menu screen; fix the design if not. No scenario; a note in the pull request.

## 1. Data and validation

- [ ] 1.1 New module `backend/src/openings.rs` and `backend/data/openings.json` with the entry type, the loader (`include_str!`, `serde_json`, no `unwrap`, no indexing that can panic) and the validation of design 4. Tests: a table of broken entries and damaged files, one test per kind. Covers: `opening-library: A broken entry is rejected`, `The data file is damaged`.
- [ ] 1.2 Choose the 12 entries per side (design 2) from the dataset: name, ECO and line copied for those entries only; write `san` in the JSON. Test: the real file passes the validation. Covers: `opening-library: The data is valid`.
- [ ] 1.3 Write the 24 idea texts (design 1: original, 40 to 300 characters). Test: the real file passes the validation. Covers: `opening-library: The data is valid`.
- [ ] 1.4 Positions: a function that gives the FEN and the move marks for each ply of an entry (`shakmaty`), returning nothing for a ply out of range. Test: the FEN after each ply of two entries (one with castling or a capture), start position at ply 0, out of range clamped. Covers: `opening-library: Step forward and back`, `A bad step`.

## 2. Backend: screens and commands

- [ ] 2.1 `Screen::Openings` and `Screen::Opening`, the commands `openings`, `openingsSide`, `openOpening`, `openingPly` and the state fields of design 6. The app starts on the menu. Tests in `controller/tests.rs`: open the list, switch side and keep it through detail and back, open a row, step, `Start`, the end of the line, bad commands ignored, back to menu. Covers: `opening-library: Open the list`, `Switch side`, `Back to the menu`, `A bad command`, `Open an opening`, `Step forward and back`, `The end of the line`, `Start`, `An opening for Black`, `A bad step`, `Back to the list`.
- [ ] 2.2 Independence: a pending engine reply is played and saved with a catalogue screen open; no file is written by the catalogue; board moves are ignored on catalogue screens; no socket is opened. Tests with the fake engine and the fake board, as the menu tests do. Covers: `opening-library: Stockfish replies while the catalogue is open`, `Continue after the catalogue`, `Board moves are ignored`, `The app is closed in the catalogue`, `Offline`; `start-menu: A game in progress`.
- [ ] 2.3 The texts (`Openings`, `For White`, `For Black`, `Back`, `Forward`, `Start`, `Back to list`, `Back to menu`, `No openings could be loaded.`, `· End of the line`, `Start position`) in `texts.rs` or the frontend's `Texts.js` as the project does for such texts, with a test that they match the spec.

## 3. Frontend

- [ ] 3.1 `State.js`: clean the new fields (unknown values fall back; a bad `openings` list is empty; `screen` unknown stays the menu). QML tests for each fallback. Covers: `opening-library: The data file is damaged`; `start-menu: Before the first state`.
- [ ] 3.2 `OpeningsScreen.qml`: title, two side buttons, the list, `Back to menu`, the empty text; layout of design 5. QML tests: taps send the right commands, the chosen side is white on black, layout at 1404×1872 with 14 rows without overlap, only the buttons and the list are marked for redraw on a tab change. Covers: `opening-library: Open the list`, `Switch side`, `List layout`.
- [ ] 3.3 `OpeningScreen.qml`: header, `BoardView` of 1080 px with no legal moves, the line text with the current move marked, the three step buttons (grey and inactive at the ends), the idea text, `Back to list`. QML tests: orientation by side, taps send `openingPly`, a square tap sends nothing, grey buttons send nothing, only the named areas are marked for redraw on a step, layout at 1404×1872 with the longest line and text. Covers: `opening-library: Open an opening`, `Only what changed is redrawn`, `The end of the line`, `Detail layout`.
- [ ] 3.4 `MenuScreen.qml` and `Main.qml`: the `Openings` button (y by design 5) and the two screens. QML tests: the button sends `openings`, is inactive before the first state, no overlap at 1404×1872. Covers: `start-menu: The Openings button`, `Before the first state`.

## 4. Packaging and docs

- [ ] 4.1 `THIRD_PARTY.md` source and the package test: the credit names the dataset, commit, licence and the statement about the texts; the test fails when one is missing; the package file list is unchanged. Covers: `packaging: The credit travels with the package`, `No extra file`, `A missing credit`; `opening-library: Credit and origin`.
- [ ] 4.2 `README.md`: what is built (the catalogue, how to open it, that the texts are original and the data come from the dataset), nothing about what is not built; the manual checks section lists checks 5.1 to 5.4.

## 5. Manual checks

- [ ] 5.1 Manual: on the reMarkable 2, open the list, switch side, open three openings and step through each; the screen is calm, no ghosting that makes squares hard to read, and every button answers at the first tap.
- [ ] 5.2 Manual: the 135 px squares and their pieces are easy to read on the tablet; if not, change the board width constant.
- [ ] 5.3 Manual: open the catalogue while Stockfish is thinking and from a game in progress; `Continue` shows the game as left, with the reply if it came.
- [ ] 5.4 Manual: the board member reads all 24 idea texts and confirms that each is correct, in plain words and original (not copied or closely paraphrased from a book or site). The change is not merged before this is done.
