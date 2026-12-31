//! A small PDF writer, by hand and with no dependency (design decision 1): PDF 1.4, a header,
//! objects, one `Pages` tree, content streams (uncompressed: a game is 10–40 KB), the base-14
//! fonts Helvetica and Helvetica-Bold, a classic xref table and a trailer. It only ever *writes*
//! PDF; it never reads untrusted PDF input.
//!
//! Text is ASCII only, with two exceptions mapped to their WinAnsi bytes (`·` → `0xB7`,
//! `—` → `0x97`; the fonts are declared `/Encoding /WinAnsiEncoding`): the move list is pure
//! ASCII, the footers and the result line carry the two. Any other character outside ASCII and
//! the map becomes `?`, so a string can never break the file. `( ) \` are escaped.
//!
//! Numbers are written without trailing zeros and with a decimal point when they have a
//! fraction, so the same drawing gives the same bytes every time.

use std::fmt::Write as _;

/// The page size of every export (design decision 2): 1404×1872 pt, 3:4 like every tablet.
pub const PAGE_WIDTH: f32 = 1404.0;
pub const PAGE_HEIGHT: f32 = 1872.0;

/// A number for the file: integers plain, fractions with a decimal point (PDF accepts either
/// `5` and `5.0`; one format keeps the bytes stable).
fn num(v: f32) -> String {
    if v == v.trunc() && v.abs() < 1e9 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

/// The two base-14 fonts the export uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Font {
    Regular,
    Bold,
}

impl Font {
    fn name(self) -> &'static str {
        match self {
            Font::Regular => "Helvetica",
            Font::Bold => "Helvetica-Bold",
        }
    }

    /// The object number of the font (fixed: 3 regular, 4 bold).
    fn object(self) -> u32 {
        match self {
            Font::Regular => 3,
            Font::Bold => 4,
        }
    }
}

/// One PDF document: the pages in order, each a content stream.
#[derive(Debug, Default)]
pub struct Pdf {
    pages: Vec<Vec<u8>>,
}

impl Pdf {
    pub fn new() -> Pdf {
        Pdf::default()
    }

    /// Add a page with the given content stream bytes.
    pub fn add_page(&mut self, content: Vec<u8>) {
        self.pages.push(content);
    }

    /// The finished file. Object numbers: 1 the catalog, 2 the page tree, 3 and 4 the fonts,
    /// then per page (from object 5): the page object, then its content stream.
    pub fn build(&self) -> Vec<u8> {
        let count = self.pages.len();
        assert!(count > 0, "a PDF has at least one page");
        let mut out = Vec::new();
        let mut text = String::new();
        out.extend_from_slice(b"%PDF-1.4\n");
        // The binary marker: a comment line of four bytes above 127, so tools treat the file as binary.
        out.extend_from_slice(b"%\xe2\xe3\xcf\xd3\n");

        let mut offsets: Vec<usize> = Vec::with_capacity(4 + 2 * count);
        offsets.push(0); // object 0 is the free head of the xref table

        // Object 1: the catalog.
        offsets.push(out.len());
        writeln!(text, "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj").unwrap();
        out.extend_from_slice(text.as_bytes());
        text.clear();

        // Object 2: the page tree.
        offsets.push(out.len());
        let kids: Vec<String> = (0..count).map(|i| format!("{} 0 R", 5 + 2 * i)).collect();
        writeln!(
            text,
            "2 0 obj\n<< /Type /Pages /Kids [{}] /Count {count} /MediaBox [0 0 {} {}] /Resources << /Font << /F3 3 0 R /F4 4 0 R >> >> >>\nendobj",
            kids.join(" "),
            num(PAGE_WIDTH),
            num(PAGE_HEIGHT)
        )
        .unwrap();
        out.extend_from_slice(text.as_bytes());
        text.clear();

        // Objects 3 and 4: the fonts, WinAnsi encoded.
        for font in [Font::Regular, Font::Bold] {
            offsets.push(out.len());
            writeln!(
                text,
                "{} 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /{} /Encoding /WinAnsiEncoding >>\nendobj",
                font.object(),
                font.name()
            )
            .unwrap();
            out.extend_from_slice(text.as_bytes());
            text.clear();
        }

        // The pages.
        for (i, content) in self.pages.iter().enumerate() {
            let page = 5 + 2 * i;
            let stream = page + 1;
            offsets.push(out.len());
            writeln!(
                text,
                "{page} 0 obj\n<< /Type /Page /Parent 2 0 R /Contents {stream} 0 R >>\nendobj"
            )
            .unwrap();
            out.extend_from_slice(text.as_bytes());
            text.clear();

            offsets.push(out.len());
            writeln!(
                text,
                "{stream} 0 obj\n<< /Length {} >>\nstream",
                content.len()
            )
            .unwrap();
            out.extend_from_slice(text.as_bytes());
            text.clear();
            out.extend_from_slice(content);
            out.extend_from_slice(b"\nendstream\nendobj\n");
        }

        // The xref table: every entry exactly 20 bytes.
        let startxref = out.len();
        writeln!(text, "xref\n0 {}", offsets.len()).unwrap();
        out.extend_from_slice(text.as_bytes());
        text.clear();
        out.extend_from_slice(b"0000000000 65535 f \n");
        for offset in &offsets[1..] {
            write!(text, "{offset:010} 00000 n ").unwrap();
            text.push('\n');
        }
        writeln!(
            text,
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{startxref}\n%%EOF",
            offsets.len()
        )
        .unwrap();
        out.extend_from_slice(text.as_bytes());
        out
    }
}

/// A content stream under construction. Every operator goes on its own line, so the tests can
/// count operators by line.
#[derive(Debug, Default)]
pub struct Content {
    ops: Vec<u8>,
}

impl Content {
    pub fn new() -> Content {
        Content::default()
    }

    fn write(&mut self, s: &str) {
        self.ops.extend_from_slice(s.as_bytes());
    }

    /// Start a graphics state (operator `q`).
    pub fn q_save(&mut self) {
        self.write("q\n");
    }

    /// End a graphics state (operator `Q`).
    pub fn q_restore(&mut self) {
        self.write("Q\n");
    }

    /// Fill with a grey level (0 black … 1 white).
    pub fn fill_gray(&mut self, g: f32) {
        self.write(&format!("{} g\n", num(g)));
    }

    /// A rectangle at x, y with the given size (PDF coordinates, origin bottom-left).
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.write(&format!("{} {} {} {} re\n", num(x), num(y), num(w), num(h)));
    }

    /// Fill the current path (non-zero rule).
    pub fn fill(&mut self) {
        self.write("f\n");
    }

    pub fn stroke(&mut self) {
        self.write("S\n");
    }

    /// Stroke colour (grey).
    pub fn stroke_gray(&mut self, g: f32) {
        self.write(&format!("{} G\n", num(g)));
    }

    /// Line width in points.
    pub fn line_width(&mut self, w: f32) {
        self.write(&format!("{} w\n", num(w)));
    }

    /// Line cap and join: round (`true`) or butt / miter (`false`).
    pub fn cap_join(&mut self, round_cap: bool, round_join: bool) {
        self.write(&format!(
            "{} J {} j\n",
            u8::from(round_cap),
            u8::from(round_join)
        ));
    }

    /// End the current path: fill, stroke, both or neither (`f f* S B B* n`).
    pub fn paint(&mut self, fill: bool, stroke: bool, evenodd: bool) {
        self.write(match (fill, stroke, evenodd) {
            (true, false, false) => "f\n",
            (true, false, true) => "f*\n",
            (false, true, _) => "S\n",
            (true, true, false) => "B\n",
            (true, true, true) => "B*\n",
            (false, false, _) => "n\n",
        });
    }

    /// A comment line (`% …`), so the tests can count what was drawn. Anything that is not
    /// printable ASCII is dropped.
    pub fn comment(&mut self, s: &str) {
        let clean: String = s
            .chars()
            .filter(|c| c.is_ascii_graphic() || *c == ' ')
            .collect();
        self.write(&format!("% {clean}\n"));
    }

    pub fn move_to(&mut self, x: f32, y: f32) {
        self.write(&format!("{} {} m\n", num(x), num(y)));
    }

    pub fn line_to(&mut self, x: f32, y: f32) {
        self.write(&format!("{} {} l\n", num(x), num(y)));
    }

    pub fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.write(&format!(
            "{} {} {} {} {} {} c\n",
            num(x1),
            num(y1),
            num(x2),
            num(y2),
            num(x),
            num(y)
        ));
    }

    pub fn close_path(&mut self) {
        self.write("h\n");
    }

    /// A transform matrix for the paths that follow (`a b c d e f cm`).
    pub fn transform(&mut self, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32) {
        self.write(&format!(
            "{} {} {} {} {} {} cm\n",
            num(a),
            num(b),
            num(c),
            num(d),
            num(e),
            num(f)
        ));
    }

    /// Text at x, y in the given font and size.
    pub fn text(&mut self, x: f32, y: f32, font: Font, size: f32, s: &str) {
        self.write(&format!(
            "BT /F{} {} Tf {} {} Td (",
            font.object(),
            num(size),
            num(x),
            num(y)
        ));
        self.ops.extend_from_slice(&escape(s));
        self.write(") Tj ET\n");
    }

    /// The bytes of the stream.
    pub fn into_bytes(self) -> Vec<u8> {
        self.ops
    }
}

/// Escape `s` for a PDF string: `\`, `(` and `)` get a backslash; `·` and `—` become their
/// WinAnsi bytes; every other non-ASCII character becomes `?` (the file stays ASCII plus the
/// two mapped bytes).
pub fn escape(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.extend_from_slice(b"\\\\"),
            '(' => out.extend_from_slice(b"\\("),
            ')' => out.extend_from_slice(b"\\)"),
            '·' => out.push(0xb7),
            '—' => out.push(0x97),
            c if c.is_ascii() => out.push(c as u8),
            _ => out.push(b'?'),
        }
    }
    out
}

#[cfg(test)]
mod tests;
