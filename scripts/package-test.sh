#!/bin/sh
# The tests of the package.
#   scripts/package-test.sh --sources       what `make package` will be built from (fast, no build:
#                                           part of `make check`)
#   scripts/package-test.sh <package folder> <armv7|aarch64>
#                                           the built folder for that CPU (run by `make package`)
#   scripts/package-test.sh --pair <armv7 folder> <aarch64 folder>
#                                           the two folders differ only in their binaries
set -u
cd "$(dirname "$0")/.." || exit 2
root=$(pwd)
mode=${1:?usage: package-test.sh --sources | --pair <armv7 folder> <aarch64 folder> | <package folder> <armv7|aarch64>}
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
    [ "$(json_field "$m" supportsScaling)" = false ] && pass "manifest supportsScaling is false" || fail "manifest supportsScaling"
    [ "$(json_field "$m" aspectRatio)" = original ] && pass "manifest aspectRatio is original" || fail "manifest aspectRatio"
    [ "$(json_field "$m" width)" = 1404 ] && pass "manifest width is 1404" || fail "manifest width is not 1404"
    [ -n "$entry" ] && [ -f "$root/frontend$entry" ] && pass "manifest entry $entry is a frontend file" \
        || fail "manifest entry '$entry' is no file of frontend/"
}

# The twelve piece pictures (frontend/Piece.qml). A missing one would leave a square empty.
pieces=
for c in w b; do for p in K Q R B N P; do pieces="$pieces piece-$c$p.png"; done; done
# The game screen's own pictures (game-screen-players; scripts/make-art.pl and the renders of
# docs/packaging.md): avatars, icons and the captured pieces.
art="avatar-engine.png avatar-person.png"
for i in menu moves takeback resign flip board board-off restart abort draw done; do art="$art $i.png"; done
for c in w b; do for p in Q R B N P; do art="$art small-$c$p.png"; done; done

check_qrc() { # qrc
    # An alias with a folder or a test/stub name, or a file from a subfolder of frontend/.
    bad=$(grep -E 'alias="[^"]*(/|tests|stubs|AppLoad)|/frontend/[^/<]+/' "$1" | head -3)
    if [ -n "$bad" ]; then
        fail "the resource list holds test or stub files: $bad"
    else
        pass "the resource list holds no tests/ or stub files"
    fi
    grep -q 'alias="Main.qml"' "$1" && pass "the resource list has Main.qml" || fail "no Main.qml in the resource list"
    for n in $pieces $art; do
        grep -q "alias=\"$n\"" "$1" && pass "the resource list has $n" || fail "no $n in the resource list"
    done
}

check_png() { # file
    [ "$(head -c 8 "$1" | od -An -tx1 | tr -d ' \n')" = 89504e470d0a1a0a ] \
        && pass "$(basename "$1") is a PNG" || fail "$1 is not a PNG"
}

# A static little-endian ELF for the CPU, nothing to load but the kernel (no NEEDED library, no
# program interpreter), so it does not depend on the tablet's libc. armv7: 32-bit ARM EABI5
# hard-float. aarch64: 64-bit AArch64.
check_elf() { # file arch
    command -v readelf >/dev/null 2>&1 || { fail "readelf is needed to check $1"; return; }
    h=$(readelf -h "$1" 2>&1)
    ok=1
    echo "$h" | grep -q "little endian" || { fail "$1 is not little-endian"; ok=0; }
    case "$2" in
    armv7)
        echo "$h" | grep -q 'Class: *ELF32' || { fail "$1 is not a 32-bit ELF"; ok=0; }
        echo "$h" | grep -Eq 'Machine: *ARM$' || { fail "$1 is not ARM"; ok=0; }
        echo "$h" | grep -q 'Version5 EABI' || { fail "$1 is not EABI5"; ok=0; }
        echo "$h" | grep -q 'hard-float ABI' || { fail "$1 is not hard-float"; ok=0; }
        what="a static 32-bit little-endian ARM EABI5 hard-float ELF" ;;
    aarch64)
        echo "$h" | grep -q 'Class: *ELF64' || { fail "$1 is not a 64-bit ELF"; ok=0; }
        echo "$h" | grep -Eq 'Machine: *AArch64$' || { fail "$1 is not AArch64"; ok=0; }
        what="a static 64-bit little-endian AArch64 ELF" ;;
    *) fail "unknown CPU '$2'"; return ;;
    esac
    if readelf -d "$1" 2>/dev/null | grep -q NEEDED; then
        fail "$1 needs shared libraries: $(readelf -d "$1" | grep NEEDED | tr -s ' ' | tr '\n' ';')"; ok=0
    fi
    if readelf -l "$1" 2>/dev/null | grep -q INTERP; then fail "$1 has a program interpreter"; ok=0; fi
    [ $ok -eq 1 ] && pass "$1 is $what"
}

# Every file except the three binaries and the SOURCE files must be the same in both folders.
check_pair() { # armv7 folder, aarch64 folder
    a=$(cd "$1" && find . -type f | sort)
    b=$(cd "$2" && find . -type f | sort)
    [ "$a" = "$b" ] && pass "the two folders hold the same file names" || fail "the two folders hold different files"
    same=1
    for f in $a; do
        case "$f" in
        ./backend/paperchess|./stockfish/stockfish|./lc0/lc0) continue ;;
        # Only the lines that name the CPU (target, compiler, build command) may differ.
        ./SOURCE|./stockfish/SOURCE|./lc0/SOURCE|./weights/SOURCE)
            [ "$(grep -v -E '^(Built with|Backend|Build command|Compiler|Target) ' "$1/$f")" = "$(grep -v -E '^(Built with|Backend|Build command|Compiler|Target) ' "$2/$f")" ] \
                || { fail "$f differs between the two folders"; same=0; }
            continue ;;
        esac
        cmp -s "$1/$f" "$2/$f" || { fail "$f differs between the two folders"; same=0; }
    done
    [ $same -eq 1 ] && pass "the two folders differ only in their binaries and SOURCE files"
}

# Fixtures for the checks above, built with the cross compilers of the sandbox: tiny static programs.
make_fixture_elf() { # arch outfile
    cxx=arm-linux-gnueabihf-g++
    [ "$1" = aarch64 ] && cxx=aarch64-linux-gnu-g++
    printf 'int main() { return 0; }\n' > "$tmp/fixture.cpp"
    "$cxx" -static -o "$2" "$tmp/fixture.cpp" || fail "$cxx cannot build the test binary"
}

check_elf_checks() {
    make_fixture_elf armv7 "$tmp/arm32"
    make_fixture_elf aarch64 "$tmp/arm64"
    check_elf "$tmp/arm32" armv7
    check_elf "$tmp/arm64" aarch64
    # A binary for the wrong CPU fails, and the message names the file.
    out=$(check_elf "$tmp/arm32" aarch64)
    echo "$out" | grep -q "^FAIL: $tmp/arm32 " && pass "an armv7 binary in the aarch64 folder fails and is named" \
        || fail "an armv7 binary checked as aarch64 did not fail by name"
    out=$(check_elf "$tmp/arm64" armv7)
    echo "$out" | grep -q "^FAIL: $tmp/arm64 " && pass "an aarch64 binary in the armv7 folder fails and is named" \
        || fail "an aarch64 binary checked as armv7 did not fail by name"
    # The pair check: equal but for the binaries, then one other file changed.
    mkdir -p "$tmp/p1/backend" "$tmp/p2/backend"
    for d in p1 p2; do printf 'x\n' > "$tmp/$d/manifest.json"; done
    printf 'Commit 1\nTarget armv7\n' > "$tmp/p1/SOURCE"; printf 'Commit 1\nTarget aarch64\n' > "$tmp/p2/SOURCE"
    cp "$tmp/arm32" "$tmp/p1/backend/paperchess"; cp "$tmp/arm64" "$tmp/p2/backend/paperchess"
    out=$(check_pair "$tmp/p1" "$tmp/p2")
    echo "$out" | grep -q '^FAIL' && fail "check_pair fails on folders that differ only in binaries and SOURCE" \
        || pass "check_pair accepts folders that differ only in binaries and SOURCE"
    printf 'Commit 2\nTarget aarch64\n' > "$tmp/p2/SOURCE"
    out=$(check_pair "$tmp/p1" "$tmp/p2")
    echo "$out" | grep -q '^FAIL: ./SOURCE differs' && pass "check_pair names a SOURCE that differs in a line that is not a build line" \
        || fail "check_pair did not name a SOURCE that differs outside its build lines"
    printf 'Commit 1\nTarget aarch64\n' > "$tmp/p2/SOURCE"
    printf 'y\n' > "$tmp/p2/manifest.json"
    out=$(check_pair "$tmp/p1" "$tmp/p2")
    echo "$out" | grep -q '^FAIL: ./manifest.json differs' && pass "check_pair names a differing file" \
        || fail "check_pair did not name a differing manifest.json"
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

# The bundled puzzles: the file has a header and at least one puzzle line, SOURCE names the
# database, its address, the download date and CC0. Fails by file name.
check_puzzles() { # folder holding bundled.tsv and SOURCE
    d=$1
    if [ -s "$d/bundled.tsv" ] && head -1 "$d/bundled.tsv" | grep -Eq '^#paperchess-puzzles 1 [0-9]+ [0-9]{4}-[0-9]{2}-[0-9]{2}$' \
        && [ "$(wc -l < "$d/bundled.tsv")" -ge 2 ]; then
        pass "$d/bundled.tsv has a header and puzzle lines"
    else
        fail "$d/bundled.tsv is missing or has no puzzle line"
    fi
    if [ -s "$d/SOURCE" ] && grep -q 'https://database.lichess.org/#puzzles' "$d/SOURCE" \
        && grep -Eq '^Downloaded: [0-9]{4}-[0-9]{2}-[0-9]{2}$' "$d/SOURCE" && grep -q 'CC0' "$d/SOURCE"; then
        pass "$d/SOURCE names the puzzle database, its address, the download date and CC0"
    else
        fail "$d/SOURCE is missing or does not name the puzzle database, address, date and CC0"
    fi
}

# The five shipped Maia weights, pinned by sha256 (the same pins as scripts/package.sh).
MAIA_WEIGHT_PINS='maia-1100.pb.gz:e1cf1cd0c96b8a4fa6a275f4b9fd54ed1ffebf9fe44641b9fceded310e9619c4
maia-1300.pb.gz:36195f87bf4761834baa0bf87472b18509a7261a9d7d6f1a8443261369a733f2
maia-1500.pb.gz:35ab6f20421d59e1df3b17c5a5016947af4c6761368ef84044a9a9c7619a9a00
maia-1700.pb.gz:d277eacd792d340a30abb464dc65127254e65cac57abca17facc469889b96478
maia-1900.pb.gz:e2f565f42d7cd9f122557e6dc4eb84e5bbaedceda1d404dc485d3611c7c97a12'

# The weights of a built package: exactly the five pinned files, each with its pinned sha256
# (a tampered weight fails here by name), each of a plausible size.
check_weights() { # weights folder
    d=$1
    have=$(cd "$d" && ls maia-*.pb.gz 2>/dev/null | sort)
    want=$(printf '%s\n' "$MAIA_WEIGHT_PINS" | cut -d: -f1 | sort)
    [ "$have" = "$want" ] && pass "the weights folder holds exactly the five shipped weights" \
        || fail "the weights folder holds '$have', not the five shipped weights"
    for entry in $MAIA_WEIGHT_PINS; do
        name=${entry%%:*}
        sha=${entry#*:}
        if [ ! -f "$d/$name" ]; then
            fail "$name is missing"
            continue
        fi
        got=$(sha256sum "$d/$name" | cut -d' ' -f1)
        [ "$got" = "$sha" ] && pass "$name matches its pinned sha256" \
            || fail "$name does not match its pinned sha256 (tampered?)"
        size=$(wc -c < "$d/$name")
        [ "$size" -gt 1000000 ] && [ "$size" -lt 2000000 ] \
            && pass "$name has a plausible size ($size bytes)" \
            || fail "$name has an implausible size ($size bytes)"
    done
}

check_puzzle_checks() { # the check itself, on a good, a missing and an empty fixture
    mkdir -p "$tmp/pz-ok" "$tmp/pz-empty" "$tmp/pz-none"
    cp puzzles/bundled.tsv puzzles/SOURCE "$tmp/pz-ok/"
    : > "$tmp/pz-empty/bundled.tsv"; cp puzzles/SOURCE "$tmp/pz-empty/"
    printf '#paperchess-puzzles 1 0 2026-12-30\n' > "$tmp/pz-none/bundled.tsv"; cp puzzles/SOURCE "$tmp/pz-none/"
    out=$(check_puzzles "$tmp/pz-ok"); echo "$out" | grep -q '^FAIL' && fail "check_puzzles fails on the committed puzzle files" \
        || pass "check_puzzles accepts the committed puzzle files"
    for d in pz-empty pz-none; do
        out=$(check_puzzles "$tmp/$d")
        echo "$out" | grep -q "^FAIL: $tmp/$d/bundled.tsv " && pass "an empty puzzle file ($d) fails and is named" \
            || fail "check_puzzles did not fail by name on $d"
    done
    rm -f "$tmp/pz-ok/bundled.tsv"
    out=$(check_puzzles "$tmp/pz-ok")
    echo "$out" | grep -q "^FAIL: $tmp/pz-ok/bundled.tsv " && pass "a missing puzzle file fails and is named" \
        || fail "check_puzzles did not fail by name on a missing file"
}

# The credit for the opening catalogue (opening-library): the dataset, its address, the commit, the
# licence and the statement about the texts must all be named in `$1`, a THIRD_PARTY.md or the
# script that writes it. One failure per missing item.
check_opening_credit() {
    for needle in "lichess-org/chess-openings" "https://github.com/lichess-org/chess-openings" \
        468fab651fdf9d85683f1536b60a90c069b45c32 "CC0 1.0 Universal" "were written for this project"; do
        grep -qF "$needle" "$1" && pass "$2 names $needle" || fail "$2 lacks $needle (opening catalogue credit)"
    done
}

# Every crate that is linked into the backend for `$1` (a Rust target) has its licence text in `$3`
# (licenses/rust-crates.txt) and a row in `$2` (THIRD_PARTY.md): the list comes from the dependency
# tree itself, so a new crate that nobody added to the notices fails here.
check_crate_notices() { # target third-party-file rust-crates-file label
    crates=$(cd "$root/backend" && cargo tree --offline --target "$1" -e normal,no-proc-macro --prefix none --format '{p}' 2>/dev/null \
        | sed 's/ (.*//' | sort -u | grep -v '^paperchess ')
    if [ -z "$crates" ]; then
        fail "$4: could not list the crates of the dependency tree for $1"
        return
    fi
    missing=
    count=0
    for entry in $(echo "$crates" | tr ' ' '#'); do
        name=${entry%%#*}
        version=${entry#*#v}
        count=$((count + 1))
        grep -q "^########## $name $version: " "$3" || missing="$missing text:$name-$version"
        grep -q "^| $name | $version | " "$2" || missing="$missing row:$name-$version"
    done
    if [ -z "$missing" ]; then
        pass "$4: all $count crates of the dependency tree ($1) have a row and a licence text"
    else
        fail "$4: the notices lack:$missing"
    fi
}

# The pictures of the game screen: size and content (scripts/check-art.pl).
check_art() {
    out=$(perl scripts/check-art.pl frontend) && pass "the avatars, icons and pieces have the stated sizes and content" || {
        fail "a picture of the game screen is wrong"
        echo "$out" | grep "^FAIL"
    }
}

mkdir_tmp() { tmp=$(mktemp -d "${TMPDIR:-/tmp}/paperchess-pkg.XXXXXX"); trap 'rm -rf "$tmp"' EXIT; }

case "$mode" in
--sources)
    mkdir_tmp
    check_manifest package/manifest.json
    scripts/make-qrc.sh "$tmp" > "$tmp/resources.qrc"
    check_qrc "$tmp/resources.qrc"
    check_png package/icon.png
    check_art
    check_one_net
    check_puzzle_checks
    check_puzzles puzzles
    check_elf_checks
    check_opening_credit scripts/package.sh "scripts/package.sh (writes THIRD_PARTY.md)"
    # The lc0 and weights pins of scripts/package.sh: the tag, both commits, the wraps, the weights.
    for needle in 'v0.32.1' 'fd71a2d921b689c5f479d3227c3806c8e272d9c5' 'b326b154221a6eb91977bdccf11d6f89e8547875' \
        'b4c198460eba6f28d34894e3a5710998818515104d6e74e5cc331ce31e46e626' \
        'f50e5ac311a81382da7fa75b97310e4b9006474f9560ac46f54a9967f07d4ae3' \
        'c3e5e9fdd5004dcb542feda5ee4f0ff0744628baf8ed2dd5d66f8ca1197cb1a1' \
        'e1cf1cd0c96b8a4fa6a275f4b9fd54ed1ffebf9fe44641b9fceded310e9619c4' \
        '36195f87bf4761834baa0bf87472b18509a7261a9d7d6f1a8443261369a733f2' \
        '35ab6f20421d59e1df3b17c5a5016947af4c6761368ef84044a9a9c7619a9a00' \
        'd277eacd792d340a30abb464dc65127254e65cac57abca17facc469889b96478' \
        'e2f565f42d7cd9f122557e6dc4eb84e5bbaedceda1d404dc485d3611c7c97a12'; do
        grep -q "$needle" scripts/package.sh && pass "scripts/package.sh pins $needle" \
            || fail "scripts/package.sh lacks the pin $needle"
    done
    sh -n scripts/package.sh && pass "scripts/package.sh parses with sh" || fail "sh -n scripts/package.sh"
    sh -n scripts/package-test.sh && pass "scripts/package-test.sh parses with sh" || fail "sh -n scripts/package-test.sh"
    {
        echo "| Rust crate | Version | Licence |"
        scripts/crate-licenses.sh armv7-unknown-linux-gnueabihf table
    } > "$tmp/third-party-table.md"
    scripts/crate-licenses.sh armv7-unknown-linux-gnueabihf texts > "$tmp/rust-crates.txt"
    check_crate_notices armv7-unknown-linux-gnueabihf "$tmp/third-party-table.md" "$tmp/rust-crates.txt" "the generated notices"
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
--pair)
    [ -d "${2:-}" ] && [ -d "${3:-}" ] || { echo "FAIL: usage: package-test.sh --pair <armv7 folder> <aarch64 folder>"; exit 1; }
    check_pair "$2" "$3"
    ;;
*)
    pkg=$mode
    arch=${2:?usage: package-test.sh <package folder> <armv7|aarch64>}
    case "$arch" in armv7) sf_arch=armv7 ;; aarch64) sf_arch=armv8 ;; *) echo "FAIL: unknown CPU $arch"; exit 1 ;; esac
    [ -d "$pkg" ] || { echo "FAIL: no folder $pkg"; exit 1; }
    want='LICENSE
SOURCE
THIRD_PARTY.md
backend/entry
backend/paperchess
icon.png
lc0/Copying.txt
lc0/SOURCE
lc0/lc0
licenses/LGPL-2.1.txt
licenses/glibc-copyright.txt
licenses/rust-crates.txt
manifest.json
puzzles/SOURCE
puzzles/bundled.tsv
resources.rcc
stockfish/Copying.txt
stockfish/SOURCE
stockfish/stockfish
weights/SOURCE
weights/maia-1100.pb.gz
weights/maia-1300.pb.gz
weights/maia-1500.pb.gz
weights/maia-1700.pb.gz
weights/maia-1900.pb.gz'
    have=$(cd "$pkg" && find . -type f | sed 's|^\./||' | sort)
    if [ "$have" = "$(printf %s "$want")" ]; then
        pass "the folder holds exactly the files of the package"
    else
        fail "the file list is not the package's: $(echo "$have" | tr '\n' ' ')"
    fi
    for x in backend/entry backend/paperchess stockfish/stockfish lc0/lc0; do
        [ -x "$pkg/$x" ] && pass "$x is executable" || fail "$x is not executable"
    done
    check_manifest "$pkg/manifest.json"
    check_png "$pkg/icon.png"
    check_elf "$pkg/backend/paperchess" "$arch"
    check_elf "$pkg/stockfish/stockfish" "$arch"
    check_elf "$pkg/lc0/lc0" "$arch"
    # lc0 is a real engine binary, not a stub.
    lc0_size=$(wc -c < "$pkg/lc0/lc0")
    [ "$lc0_size" -gt 1000000 ] && pass "the lc0 binary is a full build ($lc0_size bytes)" \
        || fail "the lc0 binary is small ($lc0_size bytes)"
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
    for needle in 'sf_19' 'edb0d9db6731067ec50ce619ff372b463bc4dd5d' "make build ARCH=$sf_arch" 'github.com/official-stockfish/Stockfish' 'nn-1a298aa575a0.nnue'; do
        grep -q "$needle" "$pkg/stockfish/SOURCE" && pass "stockfish/SOURCE names $needle" || fail "stockfish/SOURCE lacks $needle"
    done
    # lc0's licence and source offer, and the weights' origin.
    head -5 "$pkg/lc0/Copying.txt" | grep -q 'GNU GENERAL PUBLIC LICENSE' \
        && grep -q 'Version 3, 29 June 2007' "$pkg/lc0/Copying.txt" \
        && pass "lc0/Copying.txt is the GPL-3.0 text" || fail "lc0/Copying.txt is not the GPL-3.0 text"
    for needle in 'v0.32.1' 'fd71a2d921b689c5f479d3227c3806c8e272d9c5' 'b326b154221a6eb91977bdccf11d6f89e8547875' \
        'github.com/LeelaChessZero/lc0' 'eigen' 'abseil' 'zlib' 'wrapdb.mesonbuild.com' 'meson setup'; do
        grep -q "$needle" "$pkg/lc0/SOURCE" && pass "lc0/SOURCE names $needle" || fail "lc0/SOURCE lacks $needle"
    done
    for needle in 'github.com/CSSLab/maia-chess' 'v1.0' 'GPL-3.0' '35ab6f20421d59e1df3b17c5a5016947af4c6761368ef84044a9a9c7619a9a00'; do
        grep -q "$needle" "$pkg/weights/SOURCE" && pass "weights/SOURCE names $needle" || fail "weights/SOURCE lacks $needle"
    done
    for entry in $MAIA_WEIGHT_PINS; do
        grep -q "${entry#*:}" "$pkg/weights/SOURCE" && pass "weights/SOURCE pins ${entry%%:*}" \
            || fail "weights/SOURCE lacks the pin of ${entry%%:*}"
    done
    check_weights "$pkg/weights"
    # Paperchess's own licence and source note, and the notices for the linked libraries.
    cmp -s LICENSE "$pkg/LICENSE" && head -5 "$pkg/LICENSE" | grep -q 'GNU GENERAL PUBLIC LICENSE' \
        && pass "LICENSE is the GPL-3.0 text of the repository" || fail "LICENSE is not the repository's GPL-3.0 text"
    grep -Eq '^Commit +[0-9a-f]{40}(-dirty)?$' "$pkg/SOURCE" && grep -q '^Repository  *https://' "$pkg/SOURCE" \
        && pass "SOURCE names the repository and the commit" || fail "SOURCE does not name the repository and a commit"
    for needle in glibc LGPL-2.1 libstdc++ libgcc "Runtime Library Exception" "apt-get source" \
        ureq rustls rustls-webpki ring webpki-roots untrusted subtle qrcodegen shakmaty "CDLA-Permissive-2.0" "BSD-3-Clause" "Apache-2.0 AND ISC" "no OpenSSL or SSLeay" licenses/rust-crates.txt \
        "Colin M.L. Burnett" cburnett "https://github.com/lichess-org/lila" 63d3e5025b18497003f2590959d7f00e48ebbd89 "GPL-2.0-or-later"; do
        grep -q "$needle" "$pkg/THIRD_PARTY.md" && pass "THIRD_PARTY.md names $needle" || fail "THIRD_PARTY.md lacks $needle"
    done
    check_opening_credit "$pkg/THIRD_PARTY.md" "THIRD_PARTY.md"
    cmp -s /usr/share/common-licenses/LGPL-2.1 "$pkg/licenses/LGPL-2.1.txt" && grep -q "GNU LESSER GENERAL PUBLIC LICENSE" "$pkg/licenses/LGPL-2.1.txt" \
        && pass "licenses/LGPL-2.1.txt is the full LGPL-2.1 text" || fail "licenses/LGPL-2.1.txt is missing or not the LGPL-2.1 text"
    grep -qi copyright "$pkg/licenses/glibc-copyright.txt" && pass "licenses/glibc-copyright.txt is present" || fail "licenses/glibc-copyright.txt is missing"
    # The licence texts of the Rust crates: every crate of the lockfile that is linked, and the texts
    # that their licences ask to be kept (ISC, BSD-3-Clause, MIT, Apache-2.0, CDLA-Permissive-2.0).
    rc=$pkg/licenses/rust-crates.txt
    case "$arch" in armv7) rust_target=armv7-unknown-linux-gnueabihf ;; *) rust_target=aarch64-unknown-linux-gnu ;; esac
    check_crate_notices "$rust_target" "$pkg/THIRD_PARTY.md" "$rc" "the package notices"
    for crate in ureq ureq-proto rustls rustls-webpki rustls-pki-types ring webpki-roots untrusted subtle qrcodegen zeroize shakmaty serde serde_json libc; do
        grep -q "^########## $crate " "$rc" && pass "rust-crates.txt has $crate" || fail "rust-crates.txt lacks $crate"
    done
    for needle in 'Permission to use, copy, modify, and/or distribute this software for any' 'Redistribution and use in source and binary forms' 'Permission is hereby granted, free of charge' 'Apache License' 'Community Data License Agreement'; do
        grep -q "$needle" "$rc" && pass "rust-crates.txt has the text: $needle" || fail "rust-crates.txt lacks the text: $needle"
    done
    ! grep -qi 'ssleay\|openssl license' "$rc" && pass "rust-crates.txt holds no OpenSSL/SSLeay licence text" || fail "rust-crates.txt holds OpenSSL/SSLeay text: check ring's licence"
    grep -q '^Backend .*crt-static' "$pkg/SOURCE" && grep -Eq 'rustc [0-9]+\.[0-9]+\.[0-9]+' "$pkg/SOURCE" \
        && pass "SOURCE has the backend build command and the rustc version" || fail "SOURCE lacks the backend build command or rustc version"
    ! grep -q 'unknown' "$pkg/THIRD_PARTY.md" && pass "THIRD_PARTY.md has the library versions" || fail "THIRD_PARTY.md has an unknown version"
    # The puzzles: present, with their origin, and the same bytes as the repository's.
    check_puzzles "$pkg/puzzles"
    cmp -s puzzles/bundled.tsv "$pkg/puzzles/bundled.tsv" && cmp -s puzzles/SOURCE "$pkg/puzzles/SOURCE" \
        && pass "the puzzle files are the repository's, byte for byte" || fail "the puzzle files differ from the repository's"
    for needle in "Lichess puzzle database" "https://database.lichess.org/#puzzles" "CC0" "$(sed -n 's/^Downloaded: //p' puzzles/SOURCE)"; do
        grep -q "$needle" "$pkg/THIRD_PARTY.md" && pass "THIRD_PARTY.md names $needle" || fail "THIRD_PARTY.md lacks $needle"
    done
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
