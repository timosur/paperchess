# Puzzles

The bundled puzzles are a selection of 3,000 from the Lichess puzzle database. This file records what was checked and how the set is built and rebuilt.

## Source and licence (task 1.1)

- Database: <https://database.lichess.org/#puzzles>, file `lichess_db_puzzle.csv.zst`.
- Checked on 2026-12-30: the page says "Database exports are released under the Creative Commons CC0 license. Use them for research, commercial purpose, publication, anything you like. You can download, modify and redistribute them, without asking for permission." CC0 is compatible with GPL-3.0.
- Verified: the licence wording and the download address. Not verified: anything about the licence of the games the puzzles come from (the file carries only positions and moves).

## Format (task 1.2)

Checked on the first rows of the real file (a `Range` request, decompressed in memory) and on the whole file by the build:

- Header: `PuzzleId,FEN,Moves,Rating,RatingDeviation,Popularity,NbPlays,Themes,GameUrl,OpeningTags,DailyDate`.
- `FEN` is the position **before** the opponent's first move; `Moves[0]` is that move and the user plays `Moves[1]`. In 10 sample rows the first move is legal in the FEN and the second in the position after it (`backend/tests/fixtures/puzzles/db-sample.csv`, test `the_fen_of_a_database_row_is_before_the_opponents_first_move`). The app stores the position after `Moves[0]` in its normal form.
- `Moves` always had an even count in the sample; the tool keeps only even counts of 2 to 8.
- `Themes` and `Popularity` are as designed (space-separated codes; popularity 0–100).

## Checker rule (task 1.3)

lila's `ui/puzzle/src/moveTest.ts`: a move is correct when it equals the solution's move, or when it gives checkmate (any mate counts); the castling move may be written as the king's two squares or as the king taking its rook. `puzzle::check` does the same.

## The selection

`backend/examples/make_puzzles.rs` reads the CSV from standard input; the selection is in `backend/src/puzzle/builder.rs` (so `cargo test` runs its tests):

- Keep a row with `Popularity ≥ 90`, `NbPlays ≥ 2000`, `RatingDeviation ≤ 90`, an even move count from 2 to 8 and at least one of eight themes (`mateIn1`, `mateIn2`, `fork`, `pin`, `backRankMate`, `discoveredAttack`, `endgame`, `hangingPiece`); other themes are dropped from the file.
- Rating buckets of 200 from 600 to 2599 (ten), 300 puzzles each, filled round-robin over the themes in id order; one puzzle per FEN; sorted by id; no randomness, so the same input gives the same bytes.
- **Deviation from the plan:** the plan had buckets from 400 with 273 each. In the real database only 18 puzzles under 600 pass the filters, so the first bucket starts at 600 and the quota is 300.
- Every kept puzzle passes the app's own validation (`Puzzle::from_db_moves`). A bucket with fewer than 100 puzzles fails the build.

Result of the first build (database of 2026-12-30): 3,000 puzzles, 308,602 bytes; 300 per bucket; themes (a puzzle can carry several) `endgame` 1453, `mateIn2` 588, `fork` 529, `discoveredAttack` 443, `pin` 443, `hangingPiece` 400, `mateIn1` 369, `backRankMate` 364. Nothing was dropped as invalid or duplicate.

## Rebuilding

```sh
curl -sS --fail https://database.lichess.org/lichess_db_puzzle.csv.zst \
  | zstd -d \
  | cargo run --release --example make_puzzles -- --out puzzles/bundled.tsv --date <yyyy-mm-dd>
```

The download is about 250 MB; stream it as above and do not store or run anything from it. Then update `puzzles/SOURCE` and run `make check`. The file is read by `puzzle::bundled` (strict: at most 2 MiB, 512-byte lines, 20,000 lines, ASCII, a header with the count and the date).

## Files in the data directory

- `puzzles/progress.json`: `{"version":1,"bundled":{"<id>":"s"|"f"},"mine":{…}}`, at most 256 KiB and 20,000 entries; written after each result through a new file and a rename; a bad file is renamed and the progress starts again (`Your puzzle progress could not be read. Started again.`). One mark per puzzle, from the first attempt of a showing.
- `puzzles/mine.json`: the puzzles from the user's mistakes, below.

## Puzzles from mistakes

Made at the end of an analysis (`docs/game-analysis.md`), by `puzzle::maker` and the step in `controller/analysis.rs`:

1. From the user's `Mistake` and `Blunder` marks of a complete result: the win percentage before the move at least 35, two or more legal moves; the 12 biggest drops (the earlier move first among equals).
2. Each position is searched again with `setoption name MultiPV value 2` and `go depth 12 movetime 2000` at full strength (`Engine::analyse_lines`); both lines are taken from the greatest depth that both reached; the second line counts only with a legal first move that is not the best one, and no bound.
3. It is a puzzle when the best move is not the one played and the best line is at least 15 points of win probability better than the second, or the second line is mated and the first is not. The solution is the best move; the line (at most 8 moves) is shown after solving.

`puzzles/mine.json`: `{"version":1,"puzzles":[{"id","fen","best","played","lastSan","line","gameId","ply"}],"processed":[{"gameId","fnv"}]}`. `id` is the FNV-1a 64-bit of `fen + " " + best` (16 hex characters), so the same position and answer are stored once. At most 200 puzzles (when full the oldest solved goes, else the oldest), 100 processed games, 128 KiB; read strictly (unknown fields, another version, a FEN that is not a position, an illegal move, a `lastSan` over 8 characters are refused; a bad entry is skipped, a bad file renamed `mine.json.damaged`), written atomically. The file does not depend on `games/` or `analysis/`: a puzzle stays when its game leaves the archive. The three constants (35, 15, 12) are in `puzzle/maker.rs`; they are a first guess, to be judged on real games (manual check M4).
