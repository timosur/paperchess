#!/usr/bin/perl
# Check the pictures the game screen draws (game-screen-players): each exists, has the stated size
# and holds both dark and light (or transparent) pixels, and the two avatars differ. Prints
# `ok:` and `FAIL:` lines like package-test.sh, and exits 1 on a failure. Core Perl only.
#   perl scripts/check-art.pl frontend
use strict;
use warnings;
use Compress::Zlib;

my $dir = shift // 'frontend';
my $failed = 0;
sub ok   { print "ok:   $_[0]\n"; }
sub fail { print "FAIL: $_[0]\n"; $failed++; }

# Returns (width, height, [ [luminance, alpha] ... ]) of an 8-bit, non-interlaced PNG, or undef.
sub read_png {
    my ($file) = @_;
    open(my $fh, '<:raw', $file) or return;
    local $/;
    my $d = <$fh>;
    return unless substr($d, 0, 8) eq "\x89PNG\r\n\x1a\n";
    my ($w, $h, $depth, $ct, $inter);
    my $idat = '';
    for (my $p = 8; $p + 8 <= length $d;) {
        my $len = unpack('N', substr($d, $p, 4));
        my $type = substr($d, $p + 4, 4);
        my $body = substr($d, $p + 8, $len);
        ($w, $h, $depth, $ct, undef, undef, $inter) = unpack('NNCCCCC', $body) if $type eq 'IHDR';
        $idat .= $body if $type eq 'IDAT';
        $p += 12 + $len;
    }
    return unless $w && $depth == 8 && !$inter && exists { 0 => 1, 2 => 1, 4 => 1, 6 => 1 }->{$ct};
    my $raw = uncompress($idat) // return;
    my $bpp = { 0 => 1, 2 => 3, 4 => 2, 6 => 4 }->{$ct};
    my $stride = $w * $bpp;
    my @prev = (0) x $stride;
    my @px;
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
        for my $x (0 .. $w - 1) {
            my @v = @cur[ $x * $bpp .. $x * $bpp + $bpp - 1 ];
            push @px, $ct == 0 ? [ $v[0], 255 ] : $ct == 2 ? [ $v[0], 255 ] : $ct == 4 ? [ $v[0], $v[1] ] : [ $v[0], $v[3] ];
        }
        @prev = @cur;
    }
    return ($w, $h, \@px);
}

my @files = (
    (map { [ $_, 72 ] } qw(avatar-engine avatar-person)),
    (map { [ $_, 56 ] } qw(menu moves takeback resign flip board board-off restart abort draw done back previous next play practice games)),
    (map { my $c = $_; map { [ "small-$c$_", 36 ] } qw(Q R B N P) } qw(w b)),
    (map { my $c = $_; map { [ "piece-$c$_", 140 ] } qw(K Q R B N P) } qw(w b)),
);
my %bytes;
for my $f (@files) {
    my ($name, $size) = @$f;
    my $file = "$dir/$name.png";
    unless (-f $file) { fail("$name.png does not exist"); next; }
    my ($w, $h, $px) = read_png($file);
    unless (defined $w) { fail("$name.png is not a readable 8-bit PNG"); next; }
    if ($w != $size || $h != $size) { fail("$name.png is ${w}x$h, not ${size}x$size"); next; }
    my ($dark, $light) = (0, 0);
    for my $p (@$px) {
        $dark++  if $p->[1] > 200 && $p->[0] < 60;
        $light++ if $p->[1] < 50 || $p->[0] > 200;
    }
    if ($dark && $light) { ok("$name.png is ${size}x$size with dark and light pixels"); }
    else { fail("$name.png lacks " . ($dark ? "light or transparent" : "dark") . " pixels"); }
    open(my $fh, '<:raw', $file); local $/; $bytes{$name} = <$fh>;
}
if (defined $bytes{'avatar-engine'} && defined $bytes{'avatar-person'}) {
    $bytes{'avatar-engine'} ne $bytes{'avatar-person'} ? ok("the two avatars differ") : fail("the two avatars are the same picture");
}
exit($failed ? 1 : 0);
