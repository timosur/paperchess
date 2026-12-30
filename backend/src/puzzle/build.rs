//! The selection of `design.md` decision 3, pure and tested here; `backend/examples/
//! make_puzzles.rs` is a thin wrapper that reads the CSV from standard input and calls
//! [`build`]. Keeping the logic in the library means `cargo test` runs its tests (test
//! binaries of examples are not run by `cargo test`).
//!
//! Rules, all constants below: keep a row when `Popularity ≥ 90`, `NbPlays ≥ 2000`,
//! `RatingDeviation ≤ 90`, the move count is even from 2 to 8, and at least one theme is in
//! the whitelist. Rating buckets of 200 from 600 to 2599; within a bucket the quota is filled
//! round-robin over the themes. Rows are sorted by `PuzzleId` first, so the same input gives
//! the same bytes. One puzzle per FEN. Every kept puzzle is validated with the app's own code.

use std::collections::{BTreeMap, BTreeSet};

use crate::puzzle::model::{Puzzle, Theme};

/// The constants of decision 3, all in one place.
pub const MIN_POPULARITY: u8 = 90;
pub const MIN_PLAYS: u64 = 2000;
pub const MAX_DEVIATION: u8 = 90;
/// Even move count, from 2 to 8 (the opponent's move, then 1 to 4 of the user's with replies).
pub const MIN_MOVES: usize = 2;
pub const MAX_MOVES: usize = 8;
/// Rating buckets of 200 from 600 to 2599 (10 buckets; below 600 the database has too few popular puzzles, see docs/puzzles.md).
pub const BUCKET_FROM: u16 = 600;
pub const BUCKET_SIZE: u16 = 200;
pub const BUCKET_COUNT: usize = 10;
/// The quota of a bucket: about 3,000 puzzles over 10 buckets.
pub const QUOTA: usize = 300;
/// A bucket with fewer puzzles than this fails the build.
pub const MIN_PER_BUCKET: usize = 100;

/// One CSV row of the database, as far as the tool cares.
#[derive(Debug, Clone)]
pub struct Row {
    pub id: String,
    pub fen: String,
    pub moves: Vec<String>,
    pub rating: u16,
    pub deviation: u8,
    pub popularity: u8,
    pub plays: u64,
    /// All themes of the row, whitelist or not (the others are dropped from the file).
    pub themes: Vec<String>,
}

impl Row {
    /// The themes of the row that are in the whitelist, in [`Theme`] order.
    pub fn whitelisted(&self) -> Vec<Theme> {
        let mut out = Vec::new();
        for t in Theme::ALL_LIST {
            if self.themes.iter().any(|s| s == t.as_str()) && !out.contains(&t) {
                out.push(t);
            }
        }
        out
    }

    /// Does the row pass the filters of decision 3 (before validation)?
    pub fn passes_filters(&self) -> bool {
        if self.popularity < MIN_POPULARITY
            || self.plays < MIN_PLAYS
            || self.deviation > MAX_DEVIATION
        {
            return false;
        }
        if self.moves.len() < MIN_MOVES || self.moves.len() > MAX_MOVES || self.moves.len() % 2 != 0
        {
            return false;
        }
        if self.rating < BUCKET_FROM {
            return false;
        }
        let bucket = (self.rating - BUCKET_FROM) / BUCKET_SIZE;
        if bucket as usize >= BUCKET_COUNT {
            return false;
        }
        !self.whitelisted().is_empty()
    }

    /// The bucket of the row (0..11); the caller has checked [`Row::passes_filters`].
    pub fn bucket(&self) -> usize {
        ((self.rating - BUCKET_FROM) / BUCKET_SIZE) as usize
    }

    /// The puzzle in the normal form, validated (`Moves[0]` is the opponent's first move).
    pub fn puzzle(&self) -> Result<Puzzle, &'static str> {
        Puzzle::from_db_moves(
            self.id.clone(),
            &self.fen,
            &self.moves,
            self.rating,
            self.whitelisted(),
        )
    }
}

/// What the build produced: the rows to write, in file order, and the counts for the report.
#[derive(Debug, Default)]
pub struct Built {
    /// The selected puzzles, sorted by id (the file order).
    pub rows: Vec<Row>,
    /// Rows dropped because they did not pass the filters.
    pub dropped_filters: usize,
    /// Rows dropped because the puzzle did not validate.
    pub dropped_invalid: usize,
    /// Rows dropped because another puzzle with the same FEN was already kept.
    pub dropped_duplicate_fen: usize,
    /// Per bucket (0..11): how many were written.
    pub per_bucket: Vec<usize>,
    /// Per theme code: how many written puzzles carry it.
    pub per_theme: BTreeMap<String, usize>,
}

impl Built {
    /// Is the build acceptable (every bucket has at least [`MIN_PER_BUCKET`] puzzles)?
    pub fn ok(&self) -> bool {
        self.per_bucket.iter().all(|n| *n >= MIN_PER_BUCKET)
    }
}

/// Build the set from all rows. Deterministic: rows are sorted by id first, the quota is
/// filled round-robin over the themes, no randomness anywhere.
pub fn build(rows: Vec<Row>) -> Built {
    let mut built = Built::default();
    built.per_bucket = vec![0; BUCKET_COUNT];
    let mut sorted: Vec<Row> = rows.into_iter().collect();
    sorted.sort_by(|a, b| a.id.cmp(&b.id));
    // Per bucket, the candidates in id order, grouped per theme for the round-robin.
    let mut buckets: Vec<Vec<Row>> = vec![Vec::new(); BUCKET_COUNT];
    for row in sorted {
        if !row.passes_filters() {
            built.dropped_filters += 1;
            continue;
        }
        buckets[row.bucket()].push(row);
    }
    let mut seen_fen: BTreeSet<String> = BTreeSet::new();
    for (bucket, candidates) in buckets.into_iter().enumerate() {
        // Round-robin over the whitelist themes: per theme, the candidates in id order; take
        // the next of each theme in turn, skipping FEN duplicates and puzzles that do not
        // validate, until the quota is filled or every theme is exhausted.
        let per_theme: Vec<Vec<usize>> = Theme::ALL_LIST
            .iter()
            .map(|t| {
                candidates
                    .iter()
                    .enumerate()
                    .filter(|(_, row)| row.themes.iter().any(|s| s == t.as_str()))
                    .map(|(i, _)| i)
                    .collect()
            })
            .collect();
        let mut cursor = vec![0usize; Theme::ALL_LIST.len()];
        let mut taken: BTreeSet<usize> = BTreeSet::new();
        let mut chosen: Vec<Row> = Vec::new();
        while chosen.len() < QUOTA {
            let mut progress = false;
            for ti in 0..Theme::ALL_LIST.len() {
                if chosen.len() >= QUOTA {
                    break;
                }
                while cursor[ti] < per_theme[ti].len() {
                    let idx = per_theme[ti][cursor[ti]];
                    cursor[ti] += 1;
                    if taken.contains(&idx) {
                        continue;
                    }
                    taken.insert(idx);
                    let row = &candidates[idx];
                    if seen_fen.contains(&row.fen) {
                        built.dropped_duplicate_fen += 1;
                        progress = true;
                        continue;
                    }
                    if row.puzzle().is_err() {
                        built.dropped_invalid += 1;
                        progress = true;
                        continue;
                    }
                    seen_fen.insert(row.fen.clone());
                    chosen.push(row.clone());
                    built.per_bucket[bucket] += 1;
                    for t in row.whitelisted() {
                        *built
                            .per_theme
                            .entry(t.as_str().to_string())
                            .or_insert(0) += 1;
                    }
                    progress = true;
                    break;
                }
            }
            if !progress {
                break;
            }
        }
        built.rows.extend(chosen);
    }
    // The file order: sorted by id (the round-robin mixes buckets and themes).
    built.rows.sort_by(|a, b| a.id.cmp(&b.id));
    built
}

#[cfg(test)]
mod tests;