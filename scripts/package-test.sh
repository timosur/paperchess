#!/bin/sh
# The tests of the package.
#   scripts/package-test.sh --sources       what `make package` will be built from (fast, no build:
#                                           part of `make check`)
#   scripts/package-test.sh <package folder> the built folder (run by `make package`)
set -u
cd "$(dirname "$0")/.." || exit 2
root=$(pwd)
mode=${1:?usage: package-test.sh --sources | <package folder>}
QT_BIN=${QT_BIN:-/usr/lib/qt6/bin}
PATH="$QT_BIN:/usr/lib/qt6/libexec:$PATH"

failures=0
fail() { echo "FAIL: $*"; failures=$((failures + 1)); }
pass() { echo "ok:   $*"; }

json_field() { # file field -> the value of a top-level field, via core Perl
    perl -MJSON::PP -e 'local $/; my $j = decode_json(<STDIN>); my $v = $j->{$ARGV[0]};
        print JSON::PP::is_bool($v) ? ($v ? "true" : "false") : (defined $v ? $v : "")' "$2" < "$1"
}

check_manifest() { # manifest
    m=$1
    perl -MJSON::PP -e 'local $/; decode_json(<STDIN>)' < "$m" 2>/dev/null || { fail "$m is not JSON"; return; }
    app_id=$(sed -n 's/.*property string applicationID: *"\([^"]*\)".*/\1/p' "$root/frontend/Backend.qml")
    [ -n "$app_id" ] || fail "no applicationID in frontend/Backend.qml"
    [ "$(json_field "$m" id)" = "$app_id" ] && pass "manifest id equals applicationID ($app_id)" \
        || fail "manifest id '$(json_field "$m" id)' is not applicationID '$app_id'"
    [ "$(json_field "$m" name)" = Paperchess ] && pass "manifest name is Paperchess" || fail "manifest name"
    [ "$(json_field "$m" loadsBackend)" = true ] && pass "manifest loadsBackend is true" || fail "manifest loadsBackend"
    entry=$(json_field "$m" entry)
    [ -n "$entry" ] && [ -f "$root/frontend$entry" ] && pass "manifest entry $entry is a frontend file" \
        || fail "manifest entry '$entry' is no file of frontend/"
}

# The twelve piece pictures (frontend/Piece.qml). A missing one would leave a square empty.
pieces=
for c in w b; do for p in K Q R B N P; do pieces="$pieces piece-$c$p.png"; done; done

check_qrc() { # qrc
    # An alias with a folder or a test/stub name, or a file from a subfolder of frontend/.
    bad=$(grep -E 'alias="[^"]*(/|tests|stubs|AppLoad)|/frontend/[^/<]+/' "$1" | head -3)
    if [ -n "$bad" ]; then
        fail "the resource list holds test or stub files: $bad"
    else
        pass "the resource list holds no tests/ or stub files"
    fi
    grep -q 'alias="Main.qml"' "$1" && pass "the resource list has Main.qml" || fail "no Main.qml in the resource list"
    for n in $pieces; do
        grep -q "alias=\"$n\"" "$1" && pass "the resource list has $n" || fail "no $n in the resource list"
    done
}

check_png() { # file
    [ "$(head -c 8 "$1" | od -An -tx1 | tr -d ' \n')" = 89504e470d0a1a0a ] \
        && pass "$(basename "$1") is a PNG" || fail "$1 is not a PNG"
}

# A static 32-bit little-endian ARM ELF with the EABI5 hard-float ABI: nothing to load but the
# kernel (no NEEDED library, no program interpreter), so it does not depend on the tablet's libc.
check_elf() { # file
    command -v readelf >/dev/null 2>&1 || { fail "readelf is needed to check $1"; return; }
    h=$(readelf -h "$1" 2>&1)
    ok=1
    echo "$h" | grep -q 'Class: *ELF32' || { fail "$1 is not a 32-bit ELF"; ok=0; }
    echo "$h" | grep -q "little endian" || { fail "$1 is not little-endian"; ok=0; }
    echo "$h" | grep -Eq 'Machine: *ARM$' || { fail "$1 is not ARM"; ok=0; }
    echo "$h" | grep -q 'Version5 EABI' || { fail "$1 is not EABI5"; ok=0; }
    echo "$h" | grep -q 'hard-float ABI' || { fail "$1 is not hard-float"; ok=0; }
    if readelf -d "$1" 2>/dev/null | grep -q NEEDED; then
        fail "$1 needs shared libraries: $(readelf -d "$1" | grep NEEDED | tr -s ' ' | tr '\n' ';')"; ok=0
    fi
    if readelf -l "$1" 2>/dev/null | grep -q INTERP; then fail "$1 has a program interpreter"; ok=0; fi
    [ $ok -eq 1 ] && pass "$1 is a static 32-bit little-endian ARM EABI5 hard-float ELF"
}

check_one_net() { # the guard of package.sh reads the #define lines only
    d=$(mktemp -d "${TMPDIR:-/tmp}/paperchess-net.XXXXXX")
    printf '// old: nn-aaaaaaaaaaaa.nnue\n/* nn-bbbbbbbbbbbb.nnue */\n#define EvalFileDefaultName "nn-111111111111.nnue" // was nn-cccccccccccc.nnue\n' > "$d/evaluate.h"
    [ "$(scripts/one-net.sh "$d")" = nn-111111111111.nnue ] \
        && pass "one-net.sh ignores comments" || fail "one-net.sh reads a net name from a comment"
    printf '#define EvalFileDefaultNameSmall "nn-222222222222.nnue"\n' >> "$d/evaluate.h"
    [ "$(scripts/one-net.sh "$d" | wc -l)" -eq 2 ] \
        && pass "one-net.sh sees a second defined net" || fail "one-net.sh misses a second defined net"
    rm -rf "$d"
}

mkdir_tmp() { tmp=$(mktemp -d "${TMPDIR:-/tmp}/paperchess-pkg.XXXXXX"); trap 'rm -rf "$tmp"' EXIT; }

case "$mode" in
--sources)
    mkdir_tmp
    check_manifest package/manifest.json
    scripts/make-qrc.sh "$tmp" > "$tmp/resources.qrc"
    check_qrc "$tmp/resources.qrc"
    check_png package/icon.png
    check_one_net
    [ -x backend/entry ] && pass "backend/entry is executable" || fail "backend/entry is not executable"
    head -1 backend/entry | grep -q '^#!/bin/sh$' && pass "backend/entry starts with #!/bin/sh" || fail "backend/entry shebang"
    sh -n backend/entry && pass "backend/entry parses with sh" || fail "sh -n backend/entry"
    if command -v dash >/dev/null 2>&1; then dash -n backend/entry && pass "backend/entry parses with dash" || fail "dash -n"; fi
    if grep -n '\[\[\|\$'"'"'\|<(\|function \|local \|=~' backend/entry | grep -v '^[0-9]*:#'; then
        fail "backend/entry looks like it uses a bashism"
    else
        pass "backend/entry uses no bashism that grep can see"
    fi
    if command -v rcc >/dev/null 2>&1; then
        rcc --binary -o "$tmp/resources.rcc" "$tmp/resources.qrc" && pass "rcc compiles the resource list" \
            || fail "rcc fails on the resource list"
    else
        fail "rcc is not installed"
    fi
    ;;
*)
    pkg=$mode
    [ -d "$pkg" ] || { echo "FAIL: no folder $pkg"; exit 1; }
    want='LICENSE
SOURCE
THIRD_PARTY.md
backend/entry
backend/paperchess
icon.png
licenses/LGPL-2.1.txt
licenses/glibc-copyright.txt
manifest.json
resources.rcc
stockfish/Copying.txt
stockfish/SOURCE
stockfish/stockfish'
    have=$(cd "$pkg" && find . -type f | sed 's|^\./||' | sort)
    if [ "$have" = "$(printf %s "$want")" ]; then
        pass "the folder holds exactly the files of the package"
    else
        fail "the file list is not the package's: $(echo "$have" | tr '\n' ' ')"
    fi
    for x in backend/entry backend/paperchess stockfish/stockfish; do
        [ -x "$pkg/$x" ] && pass "$x is executable" || fail "$x is not executable"
    done
    check_manifest "$pkg/manifest.json"
    check_png "$pkg/icon.png"
    check_elf "$pkg/backend/paperchess"
    check_elf "$pkg/stockfish/stockfish"
    cmp -s backend/entry "$pkg/backend/entry" && pass "backend/entry is the wrapper of the repository" || fail "backend/entry differs"
    # The compiled resources: what is in resources.rcc, found in its name table (UTF-16BE).
    perl -e '
        local $/; open(my $f, "<:raw", $ARGV[0]) or die; my $d = <$f>;
        sub utf16 { my $s = shift; return join "", map { "\0" . $_ } split //, $s }
        my $bad = 0;
        for my $n ("tests", "stubs", "tst_", "AppLoad") { if (index($d, utf16($n)) >= 0) { print "FAIL: resources.rcc holds a name with $n\n"; $bad = 1 } }
        for my $n ("Main.qml", "GameScreen.qml", "Backend.qml", @ARGV[1..$#ARGV]) { if (index($d, utf16($n)) < 0) { print "FAIL: resources.rcc lacks $n\n"; $bad = 1 } }
        print "ok:   resources.rcc holds the app and no tests or stubs\n" unless $bad;
        exit $bad;
    ' "$pkg/resources.rcc" $pieces || failures=$((failures + 1))
    # The licence and the source offer next to the engine.
    head -5 "$pkg/stockfish/Copying.txt" | grep -q 'GNU GENERAL PUBLIC LICENSE' \
        && grep -q 'Version 3, 29 June 2007' "$pkg/stockfish/Copying.txt" \
        && pass "stockfish/Copying.txt is the GPL-3.0 text" || fail "stockfish/Copying.txt is not the GPL-3.0 text"
    for needle in 'sf_19' 'edb0d9db6731067ec50ce619ff372b463bc4dd5d' 'make build ARCH=armv7' 'github.com/official-stockfish/Stockfish' 'nn-1a298aa575a0.nnue'; do
        grep -q "$needle" "$pkg/stockfish/SOURCE" && pass "stockfish/SOURCE names $needle" || fail "stockfish/SOURCE lacks $needle"
    done
    # Paperchess's own licence and source note, and the notices for the linked libraries.
    cmp -s LICENSE "$pkg/LICENSE" && head -5 "$pkg/LICENSE" | grep -q 'GNU GENERAL PUBLIC LICENSE' \
        && pass "LICENSE is the GPL-3.0 text of the repository" || fail "LICENSE is not the repository's GPL-3.0 text"
    grep -Eq '^Commit +[0-9a-f]{40}(-dirty)?$' "$pkg/SOURCE" && grep -q '^Repository  *https://' "$pkg/SOURCE" \
        && pass "SOURCE names the repository and the commit" || fail "SOURCE does not name the repository and a commit"
    for needle in glibc LGPL-2.1 libstdc++ libgcc "Runtime Library Exception" "apt-get source" \
        "Colin M.L. Burnett" cburnett "https://github.com/lichess-org/lila" 63d3e5025b18497003f2590959d7f00e48ebbd89 "GPL-2.0-or-later"; do
        grep -q "$needle" "$pkg/THIRD_PARTY.md" && pass "THIRD_PARTY.md names $needle" || fail "THIRD_PARTY.md lacks $needle"
    done
    cmp -s /usr/share/common-licenses/LGPL-2.1 "$pkg/licenses/LGPL-2.1.txt" && grep -q "GNU LESSER GENERAL PUBLIC LICENSE" "$pkg/licenses/LGPL-2.1.txt" \
        && pass "licenses/LGPL-2.1.txt is the full LGPL-2.1 text" || fail "licenses/LGPL-2.1.txt is missing or not the LGPL-2.1 text"
    grep -qi copyright "$pkg/licenses/glibc-copyright.txt" && pass "licenses/glibc-copyright.txt is present" || fail "licenses/glibc-copyright.txt is missing"
    grep -q '^Backend .*crt-static' "$pkg/SOURCE" && grep -Eq 'rustc [0-9]+\.[0-9]+\.[0-9]+' "$pkg/SOURCE" \
        && pass "SOURCE has the backend build command and the rustc version" || fail "SOURCE lacks the backend build command or rustc version"
    ! grep -q 'unknown' "$pkg/THIRD_PARTY.md" && pass "THIRD_PARTY.md has the library versions" || fail "THIRD_PARTY.md has an unknown version"
    # The net is embedded: the binary holds the network, so it is far bigger than the engine code.
    size=$(wc -c < "$pkg/stockfish/stockfish")
    [ "$size" -gt 90000000 ] && pass "the engine binary embeds the network ($size bytes)" || fail "the engine binary is small ($size bytes): no embedded net?"
    ;;
esac

if [ "$failures" -ne 0 ]; then
    echo "$failures failure(s)"
    exit 1
fi
echo "package test passed ($mode)"
