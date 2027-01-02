#!/bin/sh
# Render the Tabler Icons SVGs of assets/icons/ to the PNGs the app ships. Tabler Icons v3.65.0
# (MIT, see assets/icons/LICENSE), fetched from the npm package @tabler/icons 3.65.0. The file
# names, pixel sizes and PNG formats are the ones scripts/check-art.pl and the qrc expect:
#   scripts/make-icons.sh            # uses `resvg` from PATH
# Install resvg once (a build tool only, not a dependency of the app) with:
#   cargo install resvg --locked          # on a Mac, or
#   cargo install resvg --locked --root /tmp/resvg   # in the sandbox, then PATH=/tmp/resvg/bin:$PATH
# The SVGs use currentColor; a temp copy with black substituted is rendered, so the button icons
# are black on transparent 8-bit RGBA. The avatars and the app icon are black on white and are
# converted to 8-bit greyscale PNG.
set -eu
cd "$(dirname "$0")/.."

RESVG=${RESVG:-resvg}
command -v "$RESVG" >/dev/null 2>&1 || { echo "no $RESVG (cargo install resvg --locked)" >&2; exit 1; }

tmp=$(mktemp -d "${TMPDIR:-/tmp}/paperchess-icons.XXXXXX")
trap 'rm -rf "$tmp"' EXIT

# render <svg> <png> <size> [white] : black strokes of the SVG at the size, on white if given.
render() {
    svg=$1; out=$2; size=$3; white=$4
    cp "assets/icons/$svg" "$tmp/in.svg"
    sed -i 's/currentColor/#000000/g' "$tmp/in.svg"
    if [ "$white" = white ]; then
        "$RESVG" "$tmp/in.svg" "$out" --width "$size" --height "$size" --background white
    else
        "$RESVG" "$tmp/in.svg" "$out" --width "$size" --height "$size"
    fi
}

# to_grey <png> : rewrite an 8-bit PNG as 8-bit greyscale (colour type 0), core Perl only.
to_grey() {
    perl - "$1" <<'PERL'
use strict; use warnings; use Compress::Zlib;
my $file = shift;
open(my $fh, '<:raw', $file) or die "$file: $!"; local $/; my $d = <$fh>; close $fh;
my ($w, $h, $depth, $ct);
my $idat = '';
for (my $p = 8; $p + 8 <= length $d;) {
    my $len = unpack('N', substr($d, $p, 4));
    my $type = substr($d, $p + 4, 4);
    my $body = substr($d, $p + 8, $len);
    ($w, $h, $depth, $ct) = unpack('NNCC', substr($body, 0, 10)) if $type eq 'IHDR';
    $idat .= $body if $type eq 'IDAT';
    $p += 12 + $len;
}
die "$file: not an 8-bit non-interlaced PNG\n" unless $w && $depth == 8 && $ct =~ /^[246]$/ && ord(substr($d, 28, 1)) == 0;
my $bpp = $ct == 2 ? 3 : $ct == 4 ? 2 : 4;
my $raw = uncompress($idat) or die "$file: bad IDAT\n";
my $stride = $w * $bpp;
my @prev = (0) x $stride;
my $grey = '';
@prev = (0) x $stride;
for my $y (0 .. $h - 1) {
    my $f = ord(substr($raw, $y * ($stride + 1), 1));
    my @cur = unpack('C*', substr($raw, $y * ($stride + 1) + 1, $stride));
    for my $i (0 .. $stride - 1) {
        my $a = $i >= $bpp ? $cur[$i - $bpp] : 0;
        my $b = $prev[$i];
        my $c = $i >= $bpp ? $prev[$i - $bpp] : 0;
        my $add = $f == 0 ? 0 : $f == 1 ? $a : $f == 2 ? $b : $f == 3 ? int(($a + $b) / 2) : do {
            my $pa = abs($b - $c); my $pb = abs($a - $c); my $pc = abs($a + $b - 2 * $c);
            $pa <= $pb && $pa <= $pc ? $a : $pb <= $pc ? $b : $c;
        };
        $cur[$i] = ($cur[$i] + $add) & 255;
    }
    my @row;
    for my $x (0 .. $w - 1) {
        my @v = @cur[$x * $bpp .. $x * $bpp + $bpp - 1];
        push @row, $bpp == 1 ? $v[0] : int(($v[0] + $v[1] + $v[2]) / 3);
    }
    $grey .= chr(0) . pack('C*', @row);
    @prev = @cur;
}
sub chunk { my ($t, $dd) = @_; return pack('N', length $dd) . $t . $dd . pack('N', crc32($t . $dd)); }
my $png = "\x89PNG\r\n\x1a\n"
    . chunk('IHDR', pack('NNCCCCC', $w, $h, 8, 0, 0, 0, 0))
    . chunk('IDAT', compress($grey))
    . chunk('IEND', '');
open(my $o, '>:raw', $file) or die "$file: $!"; print $o $png; close $o;
PERL
}

# The 56×56 button icons, black on transparent.
for pair in \
    arrow-left:back player-skip-back:previous player-skip-forward:next player-play:play \
    target:practice chess:games list:moves arrow-back-up:takeback flag:resign \
    arrows-up-down:flip rotate-clockwise:restart circle-x:abort equal:draw \
    plug-connected:board plug-connected-x:board-off; do
    svg=${pair%%:*}; name=${pair##*:}
    render "$svg.svg" "frontend/$name.png" 56 ""
done

# The 72×72 avatars, black on white, 8-bit greyscale.
for pair in robot:avatar-engine user:avatar-person; do
    svg=${pair%%:*}; name=${pair##*:}
    render "$svg.svg" "frontend/$name.png" 72 white
    to_grey "frontend/$name.png"
done

# The 128×128 app icon: Tabler's filled chess knight, black on white, 8-bit greyscale.
render chess-knight.svg package/icon.png 128 white
to_grey package/icon.png

echo "rendered $(ls frontend/*.png package/icon.png | wc -l | tr -d ' ') PNGs from assets/icons/"
