#!/bin/sh
# `scripts/crate-licenses.sh <rust target> table|texts`: the Rust crates linked into the backend
# for that target (normal dependencies, no build scripts, no proc macros), from the lockfile and the
# cargo registry on this machine (no network).
#   table  one line per crate for THIRD_PARTY.md: `| name | version | licence |`
#   texts  the licence files of every crate, as shipped in licenses/rust-crates.txt; a text that
#          is the same as one already printed is named, not repeated; a crate without a licence file
#          (qrcodegen) contributes the licence notice at the top of its lib.rs.
set -eu
cd "$(dirname "$0")/../backend"
target=${1:?usage: crate-licenses.sh <rust target> table|texts}
mode=${2:?usage: crate-licenses.sh <rust target> table|texts}

crates=$(cargo tree --offline --target "$target" -e normal,no-proc-macro --prefix none --format '{p}' \
    | sed 's/ (.*//' | sort -u | grep -v '^paperchess ')

dir_of() { # name version
    for d in "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/"$1-${2#v}"; do
        [ -d "$d" ] && { echo "$d"; return; }
    done
    echo "no source of $1 $2 in the cargo registry (run cargo fetch)" >&2
    return 1
}
licence_of() { sed -n 's/^license = "\(.*\)"$/\1/p' "$1/Cargo.toml" | head -1; }

case "$mode" in
table)
    echo "$crates" | while read -r name version; do
        d=$(dir_of "$name" "$version")
        printf '| %s | %s | %s |\n' "$name" "${version#v}" "$(licence_of "$d")"
    done
    ;;
texts)
    seen=$(mktemp)
    trap 'rm -f "$seen"' EXIT
    echo "Licences of the Rust crates linked into backend/paperchess ($target)"
    echo "====================================================================="
    echo "$crates" | while read -r name version; do
        d=$(dir_of "$name" "$version")
        printf '\n\n########## %s %s: %s\n' "$name" "${version#v}" "$(licence_of "$d")"
        found=0
        for f in $(cd "$d" && ls | grep -Ei '^(licen[cs]e|copying|unlicense)' | sort); do
            found=1
            sum=$(sha256sum "$d/$f" | cut -d' ' -f1)
            printf '\n----- %s\n' "$f"
            if first=$(grep "^$sum " "$seen" | head -1 | cut -d' ' -f2-) && [ -n "$first" ]; then
                echo "(the same text as $first)"
            else
                echo "$sum $name-${version#v}/$f" >> "$seen"
                cat "$d/$f"
            fi
        done
        if [ "$found" = 0 ]; then
            printf '\n----- notice at the top of src/lib.rs (the crate has no licence file)\n'
            sed -n '1,/\*\//p' "$d/src/lib.rs"
        fi
    done
    ;;
*) echo "usage: crate-licenses.sh <rust target> table|texts" >&2; exit 2 ;;
esac
