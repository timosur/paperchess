.pragma library

// The shared regions of the two game screens (menu-navigation): the header holds the status and
// notice lines, so each screen is 148 + 96 + 1280 + 96 + 100 + 152 = 1872 high.
var HEADER = 148;
var BAR = 96;
var BOARD = 1280;
var BOARD_X = 62;
var STRIP = 100;
var ROW = 152;

// The integer widths of a row of `count` buttons in `total` px with `gap` px between them:
// every button gets floor(w) and the first `remainder` buttons 1 px more, so the widths plus
// the gaps fill the row exactly, for 4 to 8 buttons.
function buttonRowWidths(total, count, gap) {
    var space = total - gap * (count - 1);
    var base = Math.floor(space / count);
    var remainder = space - base * count;
    var widths = [];
    for (var i = 0; i < count; i++)
        widths.push(i < remainder ? base + 1 : base);
    return widths;
}
