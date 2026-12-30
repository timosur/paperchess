//! The build tool of `design.md` decision 3: reads the Lichess puzzle database CSV from
//! standard input and writes `puzzles/bundled.tsv`. Not shipped; run by hand:
//!
//! ```sh
//! zstd -dc lichess_db_puzzle.csv.zst | cargo run --release --example make_puzzles -- \
//!     --out puzzles/bundled.tsv --date 2026-12-24
//! ```
//!
//! The selection itself lives in `puzzle::builder` (so its tests run with `cargo test`); this
//! file only parses the CSV, calls it and writes the file and the report.

use std::io::{BufRead, Write};

use paperchess::puzzle::builder::{self, Row};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out: Option<String> = None;
    let mut date: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => {
                out = args.get(i + 1).cloned();
                i += 1;
            }
            "--date" => {
                date = args.get(i + 1).cloned();
                i += 1;
            }
            other => {
                eprintln!("unknown argument: {other}");
                std::process::exit(2);
            }
        }
        i += 1;
    }
    let date = date.unwrap_or_else(|| {
        eprintln!("--date <yyyy-mm-dd> (the database download date) is required");
        std::process::exit(2);
    });
    if !paperchess::puzzle::bundled::valid_date(&date) {
        eprintln!("--date is not a yyyy-mm-dd date: {date}");
        std::process::exit(2);
    }

    // The database is streamed: stdin is read line by line and only rows that pass the
    // filters are kept, so the whole CSV is never held in memory.
    let mut rows: Vec<Row> = Vec::new();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { continue };
        let Some(row) = parse_csv_line(&line) else {
            continue;
        };
        if row.passes_filters() {
            rows.push(row);
        }
    }

    let built = builder::build(rows);
    // The report: counts per bucket and per theme, and the drops.
    for (bucket, count) in built.per_bucket.iter().enumerate() {
        let from = builder::BUCKET_FROM + bucket as u16 * builder::BUCKET_SIZE;
        let to = from + builder::BUCKET_SIZE - 1;
        println!("bucket {from}..{to}: {count}");
    }
    for (theme, count) in &built.per_theme {
        println!("theme {theme}: {count}");
    }
    println!(
        "written: {} (dropped: {} filters, {} invalid, {} duplicate FEN)",
        built.rows.len(),
        built.dropped_filters,
        built.dropped_invalid,
        built.dropped_duplicate_fen
    );
    if !built.ok() {
        eprintln!(
            "a bucket has fewer than {} puzzles: the set is not written",
            builder::MIN_PER_BUCKET
        );
        std::process::exit(1);
    }

    let mut text = format!("#paperchess-puzzles 1 {} {date}\n", built.rows.len());
    for row in &built.rows {
        let kept: Vec<&str> = paperchess::puzzle::model::Theme::ALL_LIST
            .iter()
            .map(|t| t.as_str())
            .filter(|t| row.themes.iter().any(|s| s == *t))
            .collect();
        text.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\n",
            row.id,
            row.fen,
            row.moves.join(" "),
            row.rating,
            kept.join(" ")
        ));
    }
    match out {
        Some(path) if path != "-" => {
            std::fs::write(&path, text.as_bytes()).expect("write the output file");
        }
        _ => {
            std::io::stdout()
                .write_all(text.as_bytes())
                .expect("write to standard output");
        }
    }
}

/// Parse one database CSV line. The columns are
/// `PuzzleId,FEN,Moves,Rating,RatingDeviation,Popularity,NbPlays,Themes,GameUrl,OpeningTags,DailyDate`;
/// the first eight are what the tool needs. Quoted fields (with `""` inside) are handled; a
/// line with fewer fields or a bad number is `None`. Nothing panics.
fn parse_csv_line(line: &str) -> Option<Row> {
    if line.is_empty() {
        return None;
    }
    let fields = split_csv_line(line);
    if fields.len() < 8 {
        return None;
    }
    let (id, fen, moves, rating, deviation, popularity, plays, themes) = {
        (
            fields[0].trim(),
            fields[1].trim(),
            fields[2].trim(),
            fields[3].trim(),
            fields[4].trim(),
            fields[5].trim(),
            fields[6].trim(),
            fields[7].trim(),
        )
    };
    let rating = rating.parse::<u16>().ok()?;
    let deviation = deviation.parse::<u8>().ok()?;
    let popularity = popularity.parse::<u8>().ok()?;
    let plays = plays.parse::<u64>().ok()?;
    Some(Row {
        id: id.to_string(),
        fen: fen.to_string(),
        moves: moves.split_whitespace().map(str::to_string).collect(),
        rating,
        deviation,
        popularity,
        plays,
        themes: themes.split_whitespace().map(str::to_string).collect(),
    })
}

/// Split one CSV line, honouring `"quoted"` fields with `""` inside.
fn split_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted => {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    current.push('"');
                } else {
                    quoted = false;
                }
            }
            '"' if !quoted && current.is_empty() => quoted = true,
            ',' if !quoted => {
                fields.push(std::mem::take(&mut current));
            }
            _ => current.push(c),
        }
    }
    fields.push(current);
    fields
}
