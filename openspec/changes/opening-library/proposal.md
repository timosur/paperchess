# Proposal

## Why

Paperchess plays games, but it cannot teach the first moves. A person who wants to learn the Italian Game, or to find out what to answer to 1.e4, has to leave the tablet. The e-ink screen is a good place for exactly this kind of slow reading: one position, one short text, a button to step on. This change adds a small offline catalogue of the most important openings, for White and for Black, to read on the tablet.

## What Changes

- **An `Openings` button in the start menu** opens the catalogue. It needs no account and no network.
- **A list in two groups**, `For White` and `For Black`, switched by two buttons. A curated list of 12 openings per side (24 in all; the limit is 14 per side), not the roughly 3,000 lines of the full ECO catalogue. Each row shows the name and the ECO code.
- **A detail screen** per opening: name, ECO code, side, the main line on the board with `Back` and `Forward` stepping, the moves in text with the current move marked, and a short text on the idea (about 45 words).
- **The data** is one JSON file in the repository, compiled into the backend binary. Names, ECO codes and move lines come from the Lichess `chess-openings` dataset (CC0 as far as known, to be verified first). The explanatory texts are original text, written for this project. A test validates every line with `shakmaty` and every field.
- **Credit and licence** in `THIRD_PARTY.md`: the dataset, its commit and its licence; the texts are GPL-3.0 like the rest of the project.

Works offline? **Yes, completely.** The catalogue is inside the binary; nothing is fetched at build time of the package or at run time.

Out of scope, deliberately:

- **Playing an opening against Stockfish** (a game from the end position). Recommended as a follow-up change, not in this one; see design decision 8 and open question 1.
- Engine evaluation of openings, statistics, an opening explorer from Lichess (online), recognising the opening in a running game.
- All ~3,000 ECO lines, a search box, favourites, own notes, several variations per opening, translations.
- Showing the catalogue on the Chessnut Air (no lights, no board moves in it).
- Drawing arrows or new board artwork.

## Capabilities

### New Capabilities

- `opening-library`: the catalogue, its data and its validation, the list and detail screens, stepping through the main line, and its independence from the saved game, the engine and the board.

### Modified Capabilities

- `start-menu`: the `Openings` button.
- `packaging`: the credit of the dataset in `THIRD_PARTY.md`.

## Impact

- Backend: a new module `openings` (data, validation, positions) and a new `Screen` variant pair in `controller.rs`; new commands `openings`, `openingsSide`, `openOpening`, `openingPly`; new fields in the state message. No new dependency (`shakmaty` and `serde_json` are already used). The save format does not change.
- Frontend: new `OpeningsScreen.qml` and `OpeningScreen.qml`; `BoardView.qml` is reused unchanged except that its size is taken from its width (already so); `Main.qml`, `MenuScreen.qml`, `State.js`, `Texts.js` change.
- Data: new `backend/data/openings.json`.
- Docs: `THIRD_PARTY.md` (package), `README.md`.
- Planning: `lichess-play` also adds a button to the start menu (`Play on Lichess`, y 1450). The two changes touch different requirements of `start-menu` (both only ADD), so either can be archived first; decision 6 names the position of the button in both cases.

## Decisions (board member, 2026-12-30)

DECIDED:

- **12 openings per side** (open question 3).
- **"Play this opening against Stockfish" comes later**, not in this change (open question 1).
- **The lines are exactly the dataset's lines**, no own extensions (open question 5).
- **The idea texts are written by the implementing agent**: original, 40 to 300 characters, plain
  English, not copied or closely paraphrased from any book or site; the board member reads all 24
  before merge (open question 2, task 5.4).

## Open questions

Recommendations are in `design.md`; none of these blocks the work.

1. **Play an opening against Stockfish?** Recommendation: not in this change. It needs a saved game that starts from a position or a move list, which changes the save format (`saved-game`), and it overwrites the game in progress. Do it as a follow-up once the catalogue is tried on the tablet.
2. **Who writes the explanatory texts?** Recommendation: the implementing agent writes them from its own chess knowledge in its own words; the board member reads all 24 before merging (task 5.4). A text is not accepted without that read.
3. **How many openings?** Recommendation: 12 per side. The board member may add or swap names in the list in `design.md` decision 2 before implementation.
4. **Is the dataset licence really CC0?** To our knowledge yes (stated in the dataset's README); unverified here, nothing was downloaded. Task 0.1 verifies it and stops the change if it is not GPL-3.0-compatible.
5. **Dataset line or longer line?** Recommendation: show exactly the dataset's line for the chosen name (often 3 to 12 half-moves), no own extensions, so every move can be traced to its source.
