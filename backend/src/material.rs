//! The pieces each side has captured and the material lead, worked out by replaying the moves
//! of a game (design decision 3 of `game-screen-players`). The frontend holds no chess rules, so
//! the backend sends these with the state. Nothing is cached: the replay is a few hundred
//! microseconds for a game of 1,100 plies, far below the engine's move time.

use shakmaty::uci::UciMove;
use shakmaty::{Chess, Color, Move, Position, Role};

/// The most pieces one side can have captured, with the standard start: 15 (the opponent's
/// pawns, knights, bishops, rooks and queen; a promoted piece counts as what it became).
pub const MAX_CAPTURED: usize = 15;

/// Largest lead a board can show (a side with nine queens, two rooks and more against a bare king
/// is beyond what the screen's bound of 39 keeps).
const MAX_LEAD: u32 = 39;

/// Captured pieces and lead of both sides, indexed by [`index`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Material {
    /// FEN letters of the captured pieces, queen first, then rook, bishop, knight and pawn:
    /// `qpp` for White having taken a black queen and two pawns.
    pub captured: [String; 2],
    /// Material on the board minus the other side's (pawn 1, knight 3, bishop 3, rook 5, queen
    /// 9), `0` for the side that is not ahead.
    pub lead: [u8; 2],
}

/// `0` for White, `1` for Black.
pub fn index(colour: Color) -> usize {
    usize::from(colour == Color::Black)
}

impl Material {
    pub fn captured(&self, colour: Color) -> &str {
        &self.captured[index(colour)]
    }

    pub fn lead(&self, colour: Color) -> u8 {
        self.lead[index(colour)]
    }
}

fn value(role: Role) -> u32 {
    match role {
        Role::Pawn => 1,
        Role::Knight | Role::Bishop => 3,
        Role::Rook => 5,
        Role::Queen => 9,
        Role::King => 0,
    }
}

/// The order pieces are listed in: queen first.
fn rank(role: Role) -> usize {
    match role {
        Role::Queen => 0,
        Role::Rook => 1,
        Role::Bishop => 2,
        Role::Knight => 3,
        Role::Pawn => 4,
        Role::King => 5,
    }
}

/// The material after `ply` of the moves `ucis` (each played from `positions[i]`, the position
/// after `i` plies; `positions[0]` is the start). A move that does not parse or is not legal in
/// its position ends the replay there, so damaged data gives a smaller count, never a panic.
pub fn at_ply<'a>(
    positions: &[Chess],
    ucis: impl IntoIterator<Item = &'a str>,
    ply: usize,
) -> Material {
    let Some(start) = positions.first() else {
        return Material::default();
    };
    let moves = ucis
        .into_iter()
        .take(ply)
        .zip(positions)
        .map_while(|(uci, before)| uci.parse::<UciMove>().ok()?.to_move(before).ok());
    of(start, moves)
}

/// The material of `moves` played from `start`. A move that is not legal in its position (the
/// callers hold only legal ones) is played without a check, as the rest of the backend does; a
/// capture is read from the move itself, so a promoted piece that is taken counts as what it is.
pub fn of(start: &Chess, moves: impl IntoIterator<Item = Move>) -> Material {
    let mut pos = start.clone();
    let mut taken: [Vec<Role>; 2] = [Vec::new(), Vec::new()];
    for m in moves {
        if let Some(role) = m.capture() {
            taken[index(pos.turn())].push(role);
        }
        pos.play_unchecked(m);
    }
    let mut out = Material::default();
    for colour in [Color::White, Color::Black] {
        let i = index(colour);
        taken[i].sort_by_key(|r| rank(*r));
        taken[i].truncate(MAX_CAPTURED);
        // Pieces of the other colour are what was captured: lower case for Black's.
        out.captured[i] = taken[i]
            .iter()
            .map(|r| {
                let c = r.char();
                if colour == Color::White {
                    c
                } else {
                    c.to_ascii_uppercase()
                }
            })
            .collect();
    }
    let sum = |colour: Color| -> u32 {
        pos.board()
            .by_color(colour)
            .into_iter()
            .filter_map(|sq| pos.board().role_at(sq))
            .map(value)
            .sum()
    };
    let (white, black) = (sum(Color::White), sum(Color::Black));
    out.lead[0] = white.saturating_sub(black).min(MAX_LEAD) as u8;
    out.lead[1] = black.saturating_sub(white).min(MAX_LEAD) as u8;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use shakmaty::uci::UciMove;
    use std::time::{Duration, Instant};

    fn moves(start: &Chess, list: &str) -> Vec<Move> {
        let mut pos = start.clone();
        let mut out = Vec::new();
        for text in list.split_whitespace() {
            let m = text
                .parse::<UciMove>()
                .unwrap()
                .to_move(&pos)
                .unwrap_or_else(|_| panic!("{text} is legal"));
            pos.play_unchecked(m);
            out.push(m);
        }
        out
    }

    #[test]
    fn a_game_of_1100_plies_is_counted_in_no_time_with_at_most_15_letters() {
        let start = Chess::default();
        let list = "g1f3 g8f6 f3g1 f6g8 ".repeat(275);
        let all = moves(&start, &list);
        assert_eq!(all.len(), 1100);
        let t = Instant::now();
        let m = of(&start, all);
        assert!(t.elapsed() < Duration::from_millis(50), "{:?}", t.elapsed());
        assert_eq!(m, Material::default());
    }

    #[test]
    fn at_ply_replays_1100_plies_with_captures_in_no_time() {
        let mut list = String::from("e2e4 d7d5 e4d5 d8d5 b1c3 d5a2 a1a2 ");
        list.push_str(&"g8f6 g1f3 f6g8 f3g1 ".repeat(273));
        list.push_str("g8f6");
        let mut pos = Chess::default();
        let mut positions = vec![pos.clone()];
        let ucis: Vec<&str> = list.split_whitespace().collect();
        for uci in &ucis {
            let m = uci.parse::<UciMove>().unwrap().to_move(&pos).unwrap();
            pos.play_unchecked(m);
            positions.push(pos.clone());
        }
        assert_eq!(ucis.len(), 1100);
        let t = Instant::now();
        let m = at_ply(&positions, ucis.iter().copied(), 1100);
        assert!(t.elapsed() < Duration::from_millis(50), "{:?}", t.elapsed());
        assert_eq!(m.captured(Color::White), "qp");
        assert_eq!(m.captured(Color::Black), "PP");
        assert_eq!((m.lead(Color::White), m.lead(Color::Black)), (8, 0));
        assert!(m.captured.iter().all(|c| c.len() <= MAX_CAPTURED));
    }

    #[test]
    fn the_lead_is_capped_at_39() {
        let fen: Chess = "4k3/8/8/8/8/8/QQQQQQQQ/4K3 b - - 0 1"
            .parse::<shakmaty::fen::Fen>()
            .unwrap()
            .into_position(shakmaty::CastlingMode::Standard)
            .unwrap();
        assert_eq!(of(&fen, Vec::new()).lead(Color::White), 39);
        assert_eq!(of(&fen, Vec::new()).lead(Color::Black), 0);
    }
}
