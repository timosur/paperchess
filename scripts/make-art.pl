#!/usr/bin/perl
# Draw the avatars and the icons of the game screen (game-screen-players). Our own work, made here
# with core Perl only (no image library, no third-party art), in the manner of make-icon.pl:
# shapes are tested per pixel on a grid four times finer than the picture and averaged.
#   perl scripts/make-art.pl frontend
# Avatars (72×72, black on white): avatar-engine, avatar-person.
# Icons (56×56, black on transparent, strokes of at least 4 px): menu, takeback, resign, flip,
# board, board-off, restart, abort, draw, done, moves.
use strict;
use warnings;
use Compress::Zlib;

my $dir = shift // 'frontend';
my $SS = 4;
my $PI = 3.14159265358979;

# A canvas is a grid of 0/1 cells; every shape paints (1) or erases (0) the cells whose centre it covers.
sub canvas { my $n = shift; return { n => $n, c => [ map { [ (0) x ($n * $SS) ] } 1 .. $n * $SS ] }; }

sub fill {
    my ($cv, $inside, $v) = @_;
    my $m = $cv->{n} * $SS;
    for my $j (0 .. $m - 1) {
        for my $i (0 .. $m - 1) {
            $cv->{c}[$j][$i] = $v if $inside->(($i + 0.5) / $SS, ($j + 0.5) / $SS);
        }
    }
}

sub rect { my ($cv, $x0, $y0, $x1, $y1, $v) = @_; fill($cv, sub { $_[0] >= $x0 && $_[0] < $x1 && $_[1] >= $y0 && $_[1] < $y1 }, $v // 1); }
sub disc { my ($cv, $cx, $cy, $r, $v) = @_; fill($cv, sub { ($_[0] - $cx) ** 2 + ($_[1] - $cy) ** 2 <= $r * $r }, $v // 1); }

# A ring between radii $r0 and $r1, optionally only between the angles $a0 and $a1 (degrees,
# clockwise from the right, a0 < a1).
sub ring {
    my ($cv, $cx, $cy, $r0, $r1, $a0, $a1, $v) = @_;
    fill($cv, sub {
        my ($dx, $dy) = ($_[0] - $cx, $_[1] - $cy);
        my $d2 = $dx * $dx + $dy * $dy;
        return 0 if $d2 < $r0 * $r0 || $d2 > $r1 * $r1;
        return 1 unless defined $a0;
        my $a = atan2($dy, $dx) * 180 / $PI;
        $a += 360 while $a < $a0;
        $a -= 360 while $a >= $a0 + 360;
        return $a <= $a1;
    }, $v // 1);
}

# A thick line with square ends.
sub seg {
    my ($cv, $x0, $y0, $x1, $y1, $w, $v) = @_;
    my ($dx, $dy) = ($x1 - $x0, $y1 - $y0);
    my $len2 = $dx * $dx + $dy * $dy;
    fill($cv, sub {
        my $t = $len2 ? (($_[0] - $x0) * $dx + ($_[1] - $y0) * $dy) / $len2 : 0;
        $t = 0 if $t < 0;
        $t = 1 if $t > 1;
        my ($px, $py) = ($x0 + $t * $dx, $y0 + $t * $dy);
        return ($_[0] - $px) ** 2 + ($_[1] - $py) ** 2 <= ($w / 2) ** 2;
    }, $v // 1);
}

sub poly {
    my ($cv, $pts, $v) = @_;
    my @p = @$pts;
    fill($cv, sub {
        my ($x, $y) = @_;
        my $in = 0;
        for (my ($i, $j) = (0, $#p); $i <= $#p; $j = $i++) {
            my ($xi, $yi, $xj, $yj) = (@{ $p[$i] }, @{ $p[$j] });
            $in = !$in if (($yi > $y) != ($yj > $y)) && ($x < ($xj - $xi) * ($y - $yi) / ($yj - $yi) + $xi);
        }
        return $in;
    }, $v // 1);
}

sub chunk { my ($t, $d) = @_; return pack('N', length $d) . $t . $d . pack('N', crc32($t . $d)); }

# $mode 'avatar': 8-bit greyscale, black on white. 'icon': 8-bit RGBA, black with the coverage as alpha.
sub save {
    my ($cv, $name, $mode) = @_;
    my $n = $cv->{n};
    my @rows;
    for my $y (0 .. $n - 1) {
        my $row = "\0";
        for my $x (0 .. $n - 1) {
            my $sum = 0;
            for my $j (0 .. $SS - 1) { for my $i (0 .. $SS - 1) { $sum += $cv->{c}[$y * $SS + $j][$x * $SS + $i]; } }
            my $cov = $sum / ($SS * $SS);
            $row .= $mode eq 'avatar' ? chr(int(255 * (1 - $cov) + 0.5)) : "\0\0\0" . chr(int(255 * $cov + 0.5));
        }
        push @rows, $row;
    }
    my $png = "\x89PNG\r\n\x1a\n"
        . chunk('IHDR', pack('NNCCCCC', $n, $n, 8, $mode eq 'avatar' ? 0 : 6, 0, 0, 0))
        . chunk('IDAT', compress(join '', @rows))
        . chunk('IEND', '');
    open(my $fh, '>:raw', "$dir/$name.png") or die "$dir/$name.png: $!";
    print $fh $png;
    close $fh;
}

sub avatar { my ($name, $draw) = @_; my $cv = canvas(72); $draw->($cv); save($cv, $name, 'avatar'); }
sub icon   { my ($name, $draw) = @_; my $cv = canvas(56); $draw->($cv); save($cv, $name, 'icon'); }

# ---- avatars ----

avatar('avatar-engine', sub {
    my $cv = shift;
    seg($cv, 36, 26, 36, 13, 4);                 # the antenna
    disc($cv, 36, 10, 5);
    rect($cv, 14, 26, 58, 60);                   # the head
    rect($cv, 22, 35, 32, 45, 0);                # the eyes
    rect($cv, 40, 35, 50, 45, 0);
    seg($cv, 26, 53, 46, 53, 4, 0);              # the mouth
    rect($cv, 8, 36, 14, 50);                    # the ears
    rect($cv, 58, 36, 64, 50);
});

avatar('avatar-person', sub {
    my $cv = shift;
    disc($cv, 36, 25, 13);                       # the head
    fill($cv, sub { $_[1] >= 44 && ($_[0] - 36) ** 2 + ($_[1] - 72) ** 2 <= 26 * 26 }, 1);    # the shoulders
});

# ---- icons ----

icon('menu', sub {
    my $cv = shift;
    rect($cv, 8, 10, 48, 17);
    rect($cv, 8, 24.5, 48, 31.5);
    rect($cv, 8, 39, 48, 46);
});

icon('takeback', sub {
    my $cv = shift;
    ring($cv, 30, 32, 12, 18, -180, 150);        # an arc over the top, from the left to the lower right
    poly($cv, [ [ 1, 30 ], [ 25, 30 ], [ 13, 46 ] ]);
});

icon('resign', sub {
    my $cv = shift;
    rect($cv, 10, 6, 16, 50);
    poly($cv, [ [ 16, 8 ], [ 48, 19 ], [ 16, 32 ] ]);
});

icon('flip', sub {
    my $cv = shift;
    seg($cv, 17, 46, 17, 16, 6);
    poly($cv, [ [ 5, 22 ], [ 29, 22 ], [ 17, 6 ] ]);
    seg($cv, 39, 10, 39, 40, 6);
    poly($cv, [ [ 27, 34 ], [ 51, 34 ], [ 39, 50 ] ]);
});

my $board = sub {
    my $cv = shift;
    ring_rect($cv, 4, 4, 40, 40, 4);
    rect($cv, 22, 4, 40, 22);
    rect($cv, 4, 22, 22, 40);
    seg($cv, 40, 40, 51, 51, 6);                 # the cable
};
sub ring_rect { my ($cv, $x0, $y0, $x1, $y1, $w) = @_; rect($cv, $x0, $y0, $x1, $y1); rect($cv, $x0 + $w, $y0 + $w, $x1 - $w, $y1 - $w, 0); }
icon('board', $board);
icon('board-off', sub {
    my $cv = shift;
    $board->($cv);
    seg($cv, 5, 51, 51, 5, 11, 0);               # a clear lane, then the strike
    seg($cv, 5, 51, 51, 5, 5);
});

icon('restart', sub {
    my $cv = shift;
    ring($cv, 28, 30, 13, 19, 30, 330);          # a circle open at the lower right, with an arrow head
    poly($cv, [ [ 50, 17 ], [ 34, 26 ], [ 48, 36 ] ]);
});

icon('abort', sub {
    my $cv = shift;
    ring($cv, 28, 28, 20, 26);
    seg($cv, 19, 19, 37, 37, 5);
    seg($cv, 37, 19, 19, 37, 5);
});

icon('draw', sub {
    my $cv = shift;                              # an equals sign: the game is level
    rect($cv, 8, 15, 48, 22);
    rect($cv, 8, 34, 48, 41);
});

icon('done', sub {
    my $cv = shift;
    seg($cv, 9, 30, 22, 43, 7);
    seg($cv, 22, 43, 48, 12, 7);
});

icon('moves', sub {
    my $cv = shift;                              # a list: a dot and a line, three times
    for my $y (10, 25, 40) {
        rect($cv, 6, $y, 13, $y + 7);
        rect($cv, 19, $y, 50, $y + 7);
    }
});

# The icons of menu-navigation: back (an arrow to the left), previous and next (the step
# buttons), and the three group buttons of the home screen.

icon('back', sub {
    my $cv = shift;
    seg($cv, 14, 28, 46, 28, 6);                # the shaft
    poly($cv, [ [ 6, 28 ], [ 30, 12 ], [ 30, 44 ] ]);
});

icon('previous', sub {
    my $cv = shift;                              # a bar and a triangle to the left
    rect($cv, 8, 10, 15, 46);
    poly($cv, [ [ 48, 10 ], [ 48, 46 ], [ 24, 28 ] ]);
});

icon('next', sub {
    my $cv = shift;
    poly($cv, [ [ 8, 10 ], [ 8, 46 ], [ 32, 28 ] ]);
    rect($cv, 41, 10, 48, 46);
});

icon('play', sub {
    my $cv = shift;                              # a triangle to the right
    poly($cv, [ [ 18, 10 ], [ 18, 46 ], [ 46, 28 ] ]);
});

icon('practice', sub {
    my $cv = shift;                              # a target
    ring($cv, 28, 28, 12, 18);
    disc($cv, 28, 28, 5);
});

icon('games', sub {
    my $cv = shift;                              # a pawn
    disc($cv, 28, 15, 8);
    seg($cv, 28, 23, 28, 40, 12);
    rect($cv, 14, 40, 42, 48);
});
