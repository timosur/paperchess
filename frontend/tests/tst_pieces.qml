pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."

// How the pieces look: each from its own picture, readable in greyscale, clear of the selection
// border. Sharpness and ghosting on e-ink are manual checks.
TestCase {
    id: testCase

    name: "Pieces"
    when: windowShown
    visible: true
    width: 1404
    height: 1872

    Component {
        id: boardComponent

        BoardView {}
    }

    Component {
        id: pickerComponent

        PromotionPicker {
            width: 1404
            height: 1872
        }
    }

    readonly property var letters: ["K", "Q", "R", "B", "N", "P", "k", "q", "r", "b", "n", "p"]
    // All twelve, each on a light and on a dark square (ranks 8 and 7, ranks 6 and 5).
    readonly property string allFen: "KQRBNPkq/KQRBNPkq/rbnp4/rbnp4/8/8/8/8 w - - 0 1"

    function fileOf(letter: string): string {
        return "piece-" + (letter === letter.toUpperCase() ? "w" : "b") + letter.toUpperCase() + ".png";
    }

    // The Piece inside a square or a promotion choice.
    function pieceIn(item: Item): var {
        for (const child of item.children) {
            if (child.piece !== undefined)
                return child;
        }
        return null;
    }

    function squares(board: Item): var {
        return Array.from(board.children).filter(c => c.objectName.startsWith("square-"));
    }

    // 1400 px wide, so that every square is 175 px and two grabs can be compared pixel by pixel.
    function makeBoard(fen: string): var {
        return createTemporaryObject(boardComponent, testCase, {
                "fen": fen,
                "width": 1400,
                "height": 1400
            });
    }

    function verifyPicture(piece: var, letter: string): void {
        verify(piece.source !== undefined, letter + " is not drawn from a picture");
        verify(String(piece.source).endsWith(fileOf(letter)), letter + ": " + piece.source);
        tryCompare(piece, "status", Image.Ready);
        compare(piece.implicitWidth, 170, letter);
        compare(piece.implicitHeight, 170, letter);
        // Not scaled.
        compare(piece.fillMode, Image.Pad, letter);
        compare(piece.paintedWidth, 170, letter);
        compare(piece.paintedHeight, 170, letter);
    }

    function test_every_piece_has_its_own_picture() {
        const board = makeBoard(allFen);
        const sources = new Set();
        for (const square of squares(board)) {
            const letter = board.placement[square.objectName.substring(7)];
            if (letter === undefined)
                continue;
            const piece = pieceIn(square);
            verifyPicture(piece, letter);
            sources.add(String(piece.source));
        }
        compare(sources.size, 12);
    }

    function test_promotion_choices_use_the_pictures_of_the_board() {
        const picker = createTemporaryObject(pickerComponent, testCase, {
                "visible": true
            });
        for (const colour of ["white", "black"]) {
            picker.colour = colour;
            for (const p of ["q", "r", "b", "n"]) {
                const choice = findChild(picker, "promotion-" + p);
                verifyPicture(pieceIn(choice), colour === "white" ? p.toUpperCase() : p);
            }
        }
    }

    function test_nothing_is_drawn_for_an_empty_square_or_a_damaged_position_data() {
        return [
            {
                "tag": "empty board",
                "fen": "8/8/8/8/8/8/8/8 w - - 0 1",
                "occupied": []
            },
            {
                "tag": "damaged position",
                "fen": "k7/ppXp4/9/toString",
                "occupied": ["a8", "a7", "b7"]
            }
        ];
    }

    function test_nothing_is_drawn_for_an_empty_square_or_a_damaged_position(data) {
        const board = makeBoard(data.fen);
        let empty = 0;
        for (const square of squares(board)) {
            if (data.occupied.indexOf(square.objectName.substring(7)) >= 0)
                continue;
            const piece = pieceIn(square);
            compare(String(piece.source), "", square.objectName);
            compare(piece.status, Image.Null, square.objectName);
            empty++;
        }
        compare(empty, 64 - data.occupied.length);
        // A letter that names no piece has no picture either.
        const piece = pieceIn(squares(board)[63]);
        for (const odd of ["x", "KQ", "1"]) {
            piece.piece = odd;
            compare(String(piece.source), "", odd);
            compare(piece.status, Image.Null, odd);
        }
    }

    // A pixel is the picture's own (opaque) where it looks the same on the light and on the dark
    // square, so the white of a light square never counts.
    function test_pieces_are_white_or_black_on_both_square_colours() {
        const board = makeBoard(allFen);
        const grabs = {};
        for (const square of squares(board)) {
            const letter = board.placement[square.objectName.substring(7)];
            if (letter === undefined)
                continue;
            if (grabs[letter] === undefined)
                grabs[letter] = {};
            grabs[letter][square.dark ? "dark" : "light"] = grabImage(square);
        }
        for (const letter of letters) {
            const light = grabs[letter].light;
            const dark = grabs[letter].dark;
            verify(light !== undefined && dark !== undefined, letter + " is not on both square colours");
            let opaque = 0, white = 0, black = 0, nearEdge = 0;
            // Inside the 1 px border of the square.
            for (let x = 1; x < 174; x++) {
                for (let y = 1; y < 174; y++) {
                    const value = light.red(x, y);
                    if (value !== dark.red(x, y))
                        continue;
                    opaque++;
                    if (value > 200)
                        white++;
                    else if (value < 55)
                        black++;
                    if (x < 10 || x >= 165 || y < 10 || y >= 165)
                        nearEdge++;
                }
            }
            verify(opaque > 1000, letter + ": " + opaque + " opaque pixels");
            compare(nearEdge, 0, letter + " reaches into the selection border");
            if (letter === letter.toUpperCase()) {
                verify(white >= opaque / 3, letter + ": " + white + " white of " + opaque);
                // The outline.
                verify(black >= opaque * 0.2, letter + ": " + black + " black of " + opaque);
            } else {
                verify(black >= opaque * 0.6, letter + ": " + black + " black of " + opaque);
            }
        }
    }

    function test_the_selection_border_stays_visible_around_every_piece() {
        const board = makeBoard(allFen);
        board.legalMoves = Object.keys(board.placement).map(name => name + "e4");
        for (const name in board.placement) {
            const square = findChild(board, "square-" + name);
            mouseClick(square);
            compare(board.selected, name);
            const image = grabImage(square);
            let covered = 0;
            for (let x = 0; x < 175; x++) {
                for (let y = 0; y < 175; y++) {
                    if ((x < 10 || x >= 165 || y < 10 || y >= 165) && image.red(x, y) !== 0)
                        covered++;
                }
            }
            compare(covered, 0, name);
        }
    }
}
