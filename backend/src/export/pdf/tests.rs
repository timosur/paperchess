//! Tests of the PDF writer and the checker (spec `export`: *The file is a valid PDF*).

use super::super::check;
use super::*;

/// A two-page document: a filled square and text on both.
fn sample() -> Pdf {
    let mut pdf = Pdf::new();
    let mut c1 = Content::new();
    c1.q_save();
    c1.fill_gray(0.78);
    c1.rect(102.0, 220.0, 1200.0, 1200.0);
    c1.fill();
    c1.fill_gray(0.0);
    c1.text(102.0, 1700.0, Font::Bold, 44.0, "Paperchess game");
    c1.text(
        102.0,
        1600.0,
        Font::Regular,
        28.0,
        "White: You · Black: Stockfish (Normal)",
    );
    c1.q_restore();
    pdf.add_page(c1.into_bytes());
    let mut c2 = Content::new();
    c2.text(
        102.0,
        150.0,
        Font::Regular,
        20.0,
        "Paperchess · page 1 of 2",
    );
    pdf.add_page(c2.into_bytes());
    pdf
}

#[test]
fn a_generated_pdf_is_valid() {
    let bytes = sample().build();
    let checked = check::check(&bytes).expect("the generated PDF is valid");
    assert_eq!(checked.pages, 2);
    assert_eq!(checked.page_contents.len(), 2);
    // The first stream holds the text (the · is the WinAnsi byte; the parentheses are escaped
    // in the file and unescaped again by the checker).
    let strings = check::text_strings(&checked.page_contents[0]);
    assert!(strings.contains(&b"Paperchess game".to_vec()));
    assert!(strings.contains(&b"White: You \xb7 Black: Stockfish (Normal)".to_vec()));

    // qpdf when it is there; said when it is not.
    match check::qpdf_check(&bytes) {
        check::Qpdf::Passed => {}
        check::Qpdf::Missing => eprintln!("qpdf is not installed: qpdf --check skipped"),
        check::Qpdf::Failed(e) => panic!("qpdf --check failed: {e}"),
    }
}

#[test]
fn the_checker_rejects_broken_files() {
    // No header.
    assert!(check::check(b"garbage").is_err());
    // The header, but no startxref.
    assert!(check::check(b"%PDF-1.4\nnothing else").is_err());
    // A startxref that points past the end.
    let broken = b"%PDF-1.4\nstartxref\n99999999\n%%EOF\n".to_vec();
    assert!(check::check(&broken).is_err());
    // A startxref that points at nothing that looks like xref.
    let broken = b"%PDF-1.4\nxxxxx\nstartxref\n0\n%%EOF\n".to_vec();
    assert!(check::check(&broken).is_err());
    // An unbalanced q/Q in a stream.
    let mut pdf = Pdf::new();
    let mut c = Content::new();
    c.q_save();
    pdf.add_page(c.into_bytes());
    let broken = pdf.build();
    assert!(check::check(&broken).unwrap_err().contains("q left open"));
    let mut pdf = Pdf::new();
    let mut c = Content::new();
    c.q_restore();
    pdf.add_page(c.into_bytes());
    assert!(check::check(&pdf.build())
        .unwrap_err()
        .contains("Q without q"));
}

#[test]
fn strings_are_escaped_for_the_file() {
    assert_eq!(escape(r"a\b(c)d"), br"a\\b\(c\)d");
    assert_eq!(escape("plain"), b"plain");
    // The two WinAnsi bytes the fonts carry; anything else non-ASCII becomes '?'.
    assert_eq!(escape("a·b—c"), &[b'a', 0xb7, b'b', 0x97, b'c']);
    assert_eq!(escape("漢"), b"?");
}

#[test]
fn the_checker_rejects_a_good_file_with_one_thing_broken() {
    let good = sample().build();
    check::check(&good).expect("good as built");
    // Same length, so every offset stays right: only the named thing is wrong.
    for (from, to, why) in [
        ("/F3 3 0 R", "/F9 3 0 R", "/F3"),
        ("/Resources", "/Resourcex", "font"),
        ("/Count 2", "/Count 3", "/Count"),
        ("/Size 9", "/Size 8", "/Size"),
        ("\nendstream", "x\nendstrea", "/Length"),
        ("5 0 obj", "7 0 obj", "points at object"),
    ] {
        let mut broken = good.clone();
        let at = broken
            .windows(from.len())
            .position(|w| w == from.as_bytes())
            .unwrap_or_else(|| panic!("{from:?} is not in the file"));
        broken[at..at + to.len()].copy_from_slice(to.as_bytes());
        let err = check::check(&broken).expect_err(why);
        assert!(err.contains(why), "{why}: {err}");
    }
    // The binary marker after the header is a comment (its bytes are not UTF-8).
    let mut broken = good;
    assert_eq!(broken[9], b'%');
    broken[9] = b'x';
    assert!(check::check(&broken).unwrap_err().contains("comment"));
}
