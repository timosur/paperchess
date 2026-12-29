#!/usr/bin/perl
# Draw package/icon.png: a 128x128 greyscale chessboard (4x4 squares, light and dark) with a
# black frame. Our own work, made here with core Perl only (no image library, no third-party art):
#   perl scripts/make-icon.pl package/icon.png
use strict;
use warnings;
use Compress::Zlib;

my $out = shift // 'package/icon.png';
my ($w, $h, $square, $frame) = (128, 128, 28, 8);
my @rows;
for my $y (0 .. $h - 1) {
    my $row = "\0";    # PNG filter type 0 (none) for each scanline
    for my $x (0 .. $w - 1) {
        my $v;
        if ($x < $frame || $y < $frame || $x >= $w - $frame || $y >= $h - $frame) {
            $v = 0;                                  # the frame
        } else {
            my ($cx, $cy) = (int(($x - $frame) / $square), int(($y - $frame) / $square));
            $v = (($cx + $cy) % 2) ? 70 : 235;       # dark and light squares
        }
        $row .= chr($v);
    }
    push @rows, $row;
}
sub chunk {
    my ($type, $data) = @_;
    return pack('N', length $data) . $type . $data . pack('N', crc32($type . $data));
}
my $png = "\x89PNG\r\n\x1a\n"
    . chunk('IHDR', pack('NNCCCCC', $w, $h, 8, 0, 0, 0, 0))    # 8-bit greyscale
    . chunk('IDAT', compress(join '', @rows))
    . chunk('IEND', '');
open(my $fh, '>:raw', $out) or die "$out: $!";
print $fh $png;
close $fh;
