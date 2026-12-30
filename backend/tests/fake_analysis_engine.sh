#!/bin/bash
# A fake UCI engine for the analysis tests of the controller. It answers `uci` and `isready`,
# logs every `setoption`, `position`, `go` and `stop` line to the file named by its first
# argument, and answers each `go` from the table in $FAKE_ANALYSIS_ANSWERS, whose lines are
# `<fen>|<score>|<move>` (`<score>` is a number of centipawns or `mate<n>`). A position that is
# not in the table gets no answer at all (a hang). FAKE_ENGINE_DELAY seconds pass before every
# answer; FAKE_ANALYSIS_CRASH_AT=<n> makes it exit at the n-th `go`; FAKE_ANALYSIS_IGNORE_STOP
# keeps it from answering `stop`. Every start appends its pid to $FAKE_ENGINE_PIDFILE.
fen=""
n=0
LOG="${1:-/dev/null}"
[ -n "$FAKE_ENGINE_PIDFILE" ] && echo $$ >> "$FAKE_ENGINE_PIDFILE"
while IFS= read -r line; do
  case "$line" in
    uci) echo "id name Fake Analysis"; echo uciok;;
    isready) echo readyok;;
    setoption*) echo "$line" >> "$LOG";;
    position*) fen="${line#position fen }"; echo "$line" >> "$LOG";;
    stop) echo "$line" >> "$LOG";;
    go*)
      echo "$line" >> "$LOG"
      n=$((n + 1))
      if [ -n "$FAKE_ANALYSIS_CRASH_AT" ] && [ "$n" -ge "$FAKE_ANALYSIS_CRASH_AT" ]; then exit 1; fi
      if [ -n "$FAKE_ENGINE_DELAY" ]; then sleep "$FAKE_ENGINE_DELAY"; fi
      answer=$(grep -F -- "$fen|" "$FAKE_ANALYSIS_ANSWERS" | head -1)
      if [ -n "$answer" ]; then
        rest="${answer#*|}"; score="${rest%%|*}"; move="${rest#*|}"
        case "$score" in
          mate*) echo "info depth 12 seldepth 12 multipv 1 score mate ${score#mate} nodes 100 pv $move";;
          *) echo "info depth 12 seldepth 12 multipv 1 score cp $score nodes 100 pv $move";;
        esac
        echo "bestmove $move"
      fi;;
    quit) exit 0;;
  esac
done
