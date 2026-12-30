.pragma library

// The QR code of the sign-in screen: the backend sends 33 rows of 33 characters (`1` is a dark
// module); the screen draws each run of dark modules in a row as one rectangle (about 300 items
// for a typical code) at 14 px per module with a 4-module white margin: 41 × 14 = 574 px.

var SIZE = 33;
var MODULE = 14;
var MARGIN = 4;
var EDGE = (SIZE + 2 * MARGIN) * MODULE;

// `key` is the 33 rows joined without a separator, or "" for no code. The result is a list of
// `{x, y, w}` in modules (without the margin), one entry per run of dark modules in a row.
function runs(key) {
    var out = [];
    if (typeof key !== "string" || key.length !== SIZE * SIZE)
        return out;
    for (var y = 0; y < SIZE; y++) {
        var x = 0;
        while (x < SIZE) {
            if (key.charAt(y * SIZE + x) !== "1") {
                x++;
                continue;
            }
            var start = x;
            while (x < SIZE && key.charAt(y * SIZE + x) === "1")
                x++;
            out.push({ "x": start, "y": y, "w": x - start });
        }
    }
    return out;
}
