#!/bin/bash
# A fake lc0 for the tests: like fake_engine.sh, but it checks the WeightsFile: when the file
# does not exist it prints an error and exits, like the real lc0 does. With FAKE_LC0_ERROR_ON_GO
# set it answers `go` with an error line and no bestmove (a corrupt weight file fails at the
# first `go`, not at `isready`). The first argument is the log file of every line it gets.
fen=""
LOG="${ENGINE_LOG:-${1:-/dev/null}}"
while IFS= read -r line; do
  echo "$line" >> "$LOG"
  case "$line" in
    uci) echo "id name FakeLc0"; echo uciok;;
    isready) echo readyok;;
    setoption\ name\ WeightsFile\ value\ *)
      path="${line##*value }"
      if [ ! -f "$path" ]; then
        echo "error The file $path does not exist or is not readable"
        exit 1
      fi
      ;;
    setoption*) ;;
    position*) fen="${line#position fen }";;
    go*)
      if [ -n "$FAKE_LC0_ERROR_ON_GO" ]; then
        echo "error The file seems to be unparseable"
      else
        case "$fen" in
          "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w "*) echo "bestmove e2e4";;
          "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b "*) echo "bestmove e7e5";;
          "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b "*) echo "bestmove b8c6";;
          "r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R b "*) echo "bestmove g8f6";;
          "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w "*) echo "bestmove g1f3";;
        esac
      fi
      ;;
    quit) exit 0;;
  esac
done
