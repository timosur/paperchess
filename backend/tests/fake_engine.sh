#!/bin/bash
# A fake UCI engine for the controller tests: it answers `uci` and `isready`, and for `go` it
# plays a fixed reply per position (so a test can predict the game), after FAKE_ENGINE_DELAY
# seconds when that is set. A position it does not know gets no answer at all.
fen=""
while IFS= read -r line; do
  case "$line" in
    uci) echo "id name Fake"; echo uciok;;
    isready) echo readyok;;
    position*) fen="${line#position fen }";;
    go*)
      if [ -n "$FAKE_ENGINE_DELAY" ]; then sleep "$FAKE_ENGINE_DELAY"; fi
      case "$fen" in
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w "*) echo "bestmove e2e4";;
        "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b "*) echo "bestmove e7e5";;
        "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b "*) echo "bestmove b8c6";;
        "r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R b "*) echo "bestmove g8f6";;
        "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w "*) echo "bestmove g1f3";;
      esac;;
    quit) exit 0;;
  esac
done
