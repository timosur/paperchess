#!/bin/sh
# Prints the network names a Stockfish source tree defaults to: the argument of every
# `#define EvalFileDefaultName...` line in its headers and sources, comments left out.
# Usage: scripts/one-net.sh <stockfish src folder>   (package.sh fails unless this is one name)
set -eu
src=${1:?usage: one-net.sh <stockfish src folder>}
grep -rhE '^[[:space:]]*#[[:space:]]*define[[:space:]]+EvalFileDefaultName' "$src" --include=*.h --include=*.cpp \
    | sed 's://.*$::; s:/\*.*\*/::g' \
    | grep -oE '"[^"]*"' | tr -d '"' | sort -u
