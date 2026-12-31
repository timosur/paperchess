//! Tests of the document layout (spec `export`).

use super::*;
use crate::export::check;
use crate::export::testdata::sample_game;
use crate::export::Outcome;

/// The text strings of every page, as Latin-1 text (`·` is byte 0xb7, `—` is 0x97).
fn page_texts(pdf: &[u8]) -> Vec<Vec<String>> {
    let checked = check::check(pdf).expect("a valid PDF");
    assert_eq!(checked.page_contents.len(), checked.pages);
    checked
        .page_contents
        .iter()
        .map(|c| {
            check::text_strings(c)
                .into_iter()
                .map(|s| s.iter().map(|&b| b as char).collect())
                .collect()
        })
        .collect()
}

fn move_strings(texts: &[Vec<String>]) -> Vec<String> {
    texts
        .iter()
        .flatten()
        .filter(|s| {
            s.chars().next().is_some_and(|c| c.is_ascii_digit())
                && (s.contains(". ") || s.contains("... "))
        })
        .cloned()
        .collect()
}

fn finished() -> GameData {
    let (mut game, _) = sample_game(62, None);
    game.outcome = Outcome::BlackWins;
    game.status_text = "Checkmate — Stockfish wins.".into();
    game
}

/// A legal game of knight moves back and forth, `plies` half-moves long.
fn shuffle(plies: usize) -> GameData {
    let (mut game, _) = sample_game(0, None);
    game.sans = (0..plies)
        .map(|i| ["Nf3", "Nf6", "Ng1", "Ng8"][i % 4].to_string())
        .collect();
    game
}

#[test]
fn a_finished_game_has_title_players_result_and_the_first_moves_on_page_1() {
    let bytes = game_pdf(&finished()).unwrap();
    let texts = page_texts(&bytes);
    let p1 = &texts[0];
    assert!(p1.contains(&"Paperchess game".to_string()));
    assert!(p1.contains(&"White: You · Black: Stockfish (Normal) · 2026-12-30".to_string()));
    assert!(p1.iter().any(|s| s == "Checkmate \u{97} Stockfish wins."));
    assert!(p1.iter().any(|s| s.starts_with("1. ")));
    assert!(
        p1.contains(&"Paperchess · page 1 of 2".to_string()),
        "{p1:?}"
    );
    // 31 moves: 12 on page 1, 19 on the next page: two pages.
    assert_eq!(texts.len(), 2);
    assert!(texts[1].contains(&"Paperchess · page 2 of 2".to_string()));
}

#[test]
fn a_long_game_continues_on_more_pages_with_every_move_once_and_in_order() {
    let (game, _) = sample_game(200, None);
    let ply_count = game.sans.len();
    assert!(
        ply_count > 160,
        "the sample game must be long enough: {ply_count}"
    );
    let bytes = game_pdf(&game).unwrap();
    let texts = page_texts(&bytes);
    let lines = move_lines(&game);
    // Page 1 holds 12 lines, later pages 80.
    assert_eq!(texts.len(), 1 + (lines.len() - 12).div_ceil(80));
    for (i, page) in texts.iter().enumerate() {
        assert!(
            page.contains(&format!("Paperchess · page {} of {}", i + 1, texts.len())),
            "footer on page {}",
            i + 1
        );
    }
    // The lines in the order of the page streams: column 1 down, then column 2.
    assert_eq!(move_strings(&texts), lines);
    // Each half-move once: split the lines into SANs again.
    let sans: Vec<String> = move_strings(&texts)
        .iter()
        .flat_map(|l| l.split(' ').skip(1).map(str::to_string).collect::<Vec<_>>())
        .filter(|t| !t.ends_with('.'))
        .collect();
    assert_eq!(sans, game.sans);
}

#[test]
fn the_position_after_a_chosen_move_is_one_page_without_a_move_list() {
    let fen = "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 2";
    let pages = position_pages("Position after move 14", fen, Color::Black, None).unwrap();
    let bytes = finish(pages).unwrap();
    let texts = page_texts(&bytes);
    assert_eq!(texts.len(), 1);
    assert!(texts[0].contains(&"Position after move 14".to_string()));
    assert!(texts[0].contains(&fen.to_string()));
    assert!(texts[0].contains(&"White to move".to_string()));
    assert!(move_strings(&texts).is_empty());
}

#[test]
fn a_game_of_1500_half_moves_shows_the_first_1000_and_a_note() {
    let game = shuffle(1500);
    let bytes = game_pdf(&game).unwrap();
    let texts = page_texts(&bytes);
    let lines = move_strings(&texts);
    // 1000 plies = 500 numbered moves, the last one `500. Nf3 Nf6`... never move 501.
    assert_eq!(lines.len(), 500);
    assert!(lines.last().unwrap().starts_with("500. "));
    let notes = texts.iter().flatten().filter(|s| *s == CUT_NOTE).count();
    assert_eq!(notes, 1);
    assert!(texts.last().unwrap().contains(&CUT_NOTE.to_string()));
    // A game of exactly 1000 plies has no note.
    let texts = page_texts(&game_pdf(&shuffle(1000)).unwrap());
    assert!(!texts.iter().flatten().any(|s| s == CUT_NOTE));
}

#[test]
fn a_pdf_over_the_size_limit_is_refused_and_nothing_is_built() {
    let pages = game_pages(&finished()).unwrap();
    let err = finish_with_limit(pages, 1000).unwrap_err();
    assert_eq!(err, Error::TooLong);
    assert_eq!(err.text(), "This game is too long to export.");
    // And the real limit lets a 1000-ply game through, far below 2 MiB.
    let bytes = game_pdf(&shuffle(1500)).unwrap();
    assert!(bytes.len() < MAX_BYTES);
}

#[test]
fn a_game_in_progress_says_so() {
    let (game, _) = sample_game(9, None);
    let texts = page_texts(&game_pdf(&game).unwrap());
    assert!(texts[0].contains(&"Game in progress".to_string()));
}

#[test]
fn a_game_with_an_illegal_move_is_refused_not_drawn() {
    let (mut game, _) = sample_game(4, None);
    game.sans.push("Qh9".into());
    assert_eq!(game_pdf(&game).unwrap_err(), Error::BadGame);
    game.sans = vec!["e5".into()];
    assert_eq!(game_pdf(&game).unwrap_err(), Error::BadGame);
    game.sans.clear();
    game.start_fen = Some("nonsense".into());
    assert_eq!(game_pdf(&game).unwrap_err(), Error::BadGame);
}

#[test]
fn names_with_brackets_or_unicode_leave_a_valid_file() {
    let (mut game, _) = sample_game(3, None);
    game.white = "Zoë (the \\ great)".into();
    game.black = "漢字".into();
    let bytes = game_pdf(&game).unwrap();
    let texts = page_texts(&bytes);
    assert!(
        texts[0]
            .contains(&"White: Zo? (the \\ great) \u{b7} Black: ?? \u{b7} 2026-12-30".to_string()),
        "{:?}",
        texts[0]
    );
}

#[test]
fn a_game_from_a_start_position_with_black_to_move_numbers_from_it() {
    let start = "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 2 12";
    let (game, _) = sample_game(5, Some(start));
    let lines = move_lines(&game);
    assert!(lines[0].starts_with("12... "), "{lines:?}");
    assert!(lines[1].starts_with("13. "));
    page_texts(&game_pdf(&game).unwrap());
}

#[test]
fn a_puzzle_keeps_its_solution_for_page_2() {
    let fen = "6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1";
    let solution: Vec<String> = ["Rd8+", "Kf8", "Rxd8#"].map(String::from).to_vec();
    let pages = puzzle_pages(fen, "Lichess puzzle abc12", &solution, Color::White).unwrap();
    let texts = page_texts(&finish(pages).unwrap());
    assert_eq!(texts.len(), 2);
    assert!(texts[0].contains(&"Puzzle \u{97} White to move".to_string()));
    assert!(texts[0].contains(&"Lichess puzzle abc12".to_string()));
    assert!(!texts[0].iter().any(|s| s.contains("Rd8")));
    assert!(texts[1].contains(&"Rd8+ Kf8 Rxd8#".to_string()));
    assert_eq!(
        puzzle_pages("x", "s", &[], Color::White).unwrap_err(),
        Error::BadPosition
    );
}

#[test]
fn the_files_pass_qpdf_when_it_is_installed() {
    let bytes = game_pdf(&finished()).unwrap();
    match check::qpdf_check(&bytes) {
        check::Qpdf::Failed(why) => panic!("qpdf: {why}"),
        check::Qpdf::Passed => {}
        check::Qpdf::Missing => eprintln!("qpdf is not installed: skipped"),
    }
}

#[test]
fn a_40_move_game_is_a_small_file() {
    let (game, _) = sample_game(80, None);
    assert_eq!(game.sans.len(), 80);
    let bytes = game_pdf(&game).unwrap();
    eprintln!("PDF of a 40-move game: {} bytes", bytes.len());
    assert!(bytes.len() < 100_000);
}

fn mistake(drop: f64) -> crate::export::MistakePage {
    crate::export::MistakePage {
        number: drop as usize,
        black: false,
        class: "Mistake".into(),
        symbol: "?".into(),
        san: "Nf3".into(),
        best_san: "d4".into(),
        eval_before: "+0.4".into(),
        eval_after: "\u{2212}1.8".into(),
        played_uci: "g1f3".into(),
        best_uci: "d2d4".into(),
        fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".into(),
        drop,
    }
}

#[test]
fn at_most_20_mistake_pages_come_largest_drop_first() {
    let marks: Vec<_> = (1..=30).map(|i| mistake(f64::from(i))).collect();
    let pages = mistake_pages(&marks, Color::White);
    assert_eq!(pages.len(), MAX_MISTAKE_PAGES);
    let bytes = finish(pages).unwrap();
    let texts = page_texts(&bytes);
    assert_eq!(texts.len(), 20);
    assert!(
        texts[0].contains(&"Mistake 30. Nf3 ?".to_string()),
        "{:?}",
        texts[0]
    );
    assert!(texts[19].contains(&"Mistake 11. Nf3 ?".to_string()));
    // The minus sign becomes a hyphen: the file stays ASCII.
    assert!(texts[0].contains(&"Evaluation before +0.4, after -1.8".to_string()));
}

#[test]
fn a_mistake_with_a_bad_position_or_move_is_left_out_and_none_means_no_pages() {
    assert!(mistake_pages(&[], Color::White).is_empty());
    let mut bad = mistake(5.0);
    bad.fen = "nonsense".into();
    let mut bad_move = mistake(6.0);
    bad_move.best_uci = "x".into();
    assert!(mistake_pages(&[bad, bad_move], Color::White).is_empty());
}

#[test]
fn a_black_mistake_is_numbered_with_three_dots() {
    let mut m = mistake(10.0);
    m.black = true;
    let texts = page_texts(&finish(mistake_pages(&[m], Color::Black)).unwrap());
    assert!(
        texts[0].contains(&"Mistake 10... Nf3 ?".to_string()),
        "{:?}",
        texts[0]
    );
}

#[test]
fn a_start_position_with_the_largest_move_number_is_no_overflow() {
    let (mut game, _) = sample_game(0, None);
    game.start_fen = Some("4k3/8/8/8/8/8/8/R3K3 w - - 0 4294967295".into());
    game.sans = ["Kd2", "Kd7", "Kd3", "Kd6"].map(String::from).to_vec();
    assert!(game_pdf(&game).is_ok());
    let pgn = crate::export::pgn::build(&game).unwrap();
    assert!(
        pgn.ends_with("4294967295. Kd2 Kd7 4294967295. Kd3 Kd6 *\n"),
        "{pgn}"
    );
}
