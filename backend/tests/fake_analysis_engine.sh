#!/bin/bash
# A fake UCI engine for the analysis tests of the controller. It answers `uci` and `isready`,
# and logs every `setoption`, `position`, `go` and `stop` line to the file named by its first
# argument ($LOG). Its other settings are files next to the log, so that tests running side by
# side do not share anything:
#   $LOG.answers  lines `<fen>|<score>|<move>` (`<score>`: centipawns, or `mate<n>`); a position
#                 that is not in the table gets no answer at all (a hang);
#   $LOG.delay    seconds to wait before every answer;
#   $LOG.crash    the number of the `go` at which the engine exits;
#   $LOG.nostop   when it exists, `stop` is ignored;
#   $LOG.pids     every start appends its pid;
#   $LOG.second   lines `<fen>|<score>|<move>` like `answers`: the second line (`multipv 2`) of a
#                 two-line search (`setoption name MultiPV value 2`) of that position; a position
#                 without one gives one line only.
fen=""
n=0
multipv=1
LOG="${1:-/dev/null}"
echo $$ >> "$LOG.pids"
while IFS= read -r line; do
  case "$line" in
    uci) echo "id name Fake Analysis"; echo uciok;;
    isready) echo readyok;;
    setoption*)
      echo "$line" >> "$LOG"
      case "$line" in "setoption name MultiPV value "*) multipv="${line##* }";; esac;;
    position*) fen="${line#position fen }"; echo "$line" >> "$LOG";;
    stop) echo "$line" >> "$LOG";;
    go*)
      echo "$line" >> "$LOG"
      n=$((n + 1))
      if [ -f "$LOG.crash" ] && [ "$n" -ge "$(cat "$LOG.crash")" ]; then exit 1; fi
      if [ -f "$LOG.delay" ]; then sleep "$(cat "$LOG.delay")"; fi
      answer=$(grep -F -- "$fen|" "$LOG.answers" | head -1)
      if [ -n "$answer" ]; then
        rest="${answer#*|}"; score="${rest%%|*}"; move="${rest#*|}"
        case "$score" in
          mate*) echo "info depth 12 seldepth 12 multipv 1 score mate ${score#mate} nodes 100 pv $move";;
          *) echo "info depth 12 seldepth 12 multipv 1 score cp $score nodes 100 pv $move";;
        esac
        if [ "$multipv" = 2 ] && [ -f "$LOG.second" ]; then
          other=$(grep -F -- "$fen|" "$LOG.second" | head -1)
          if [ -n "$other" ]; then
            rest2="${other#*|}"; score2="${rest2%%|*}"; move2="${rest2#*|}"
            case "$score2" in
              mate*) echo "info depth 12 seldepth 12 multipv 2 score mate ${score2#mate} nodes 100 pv $move2";;
              *) echo "info depth 12 seldepth 12 multipv 2 score cp $score2 nodes 100 pv $move2";;
            esac
          fi
        fi
        echo "bestmove $move"
      fi;;
    quit) exit 0;;
  esac
done
