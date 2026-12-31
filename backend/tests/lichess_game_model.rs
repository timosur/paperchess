//! The wire types and the live game of a Lichess game (task 5.1 of `lichess-play`), from the
//! fixtures of `tests/fixtures/lichess/`. Each test is named after what the spec scenario says.

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use paperchess::lichess::live::{result_text, LiveError, LiveGame};
use paperchess::lichess::wire::{self, GameEvent, Status, WireError};
use serde_json::{json, Value};
use shakmaty::{Color, Position};

fn fixture(name: &str) -> String {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lichess");
    fs::read_to_string(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The API's `gameFull` example, made a game of `tester` (White, 1710) against `Bob` (1832),
/// Rapid 10 + 5, with these moves.
fn full_with(moves: &str, patch: impl FnOnce(&mut Value)) -> String {
    let mut v: Value =
        serde_json::from_str(&fixture("board-streamBoardGameState-gameFull.json")).expect("json");
    v["speed"] = json!("rapid");
    v["clock"] = json!({"initial": 600000, "increment": 5000});
    v["white"] = json!({"id":"tester","name":"Tester","rating":1710});
    v["black"] = json!({"id":"bob","name":"Bob","rating":1832});
    v["state"]["moves"] = json!(moves);
    v["state"]["wtime"] = json!(600000);
    v["state"]["btime"] = json!(600000);
    patch(&mut v);
    v.to_string()
}

fn game_of(line: &str) -> Result<LiveGame, LiveError> {
    let full = wire::game_full(line).expect("a valid gameFull");
    let user = full.colour_of("Tester").expect("the user is a player");
    LiveGame::from_full(&full, user, Instant::now())
}

fn state_line(moves: &str) -> String {
    json!({"type":"gameState","moves":moves,"wtime":590000,"btime":600000,"winc":5000,"binc":5000,
        "status":"started"})
    .to_string()
}

fn state_of(moves: &str) -> wire::GameState {
    wire::game_state(&state_line(moves)).expect("a valid gameState")
}

/// lichess-game: A game starts
#[test]
fn a_game_starts() {
    let game = game_of(&full_with("", |_| {})).expect("game");
    assert_eq!(game.player_line(Color::Black), "Bob (1832)");
    assert_eq!(game.player_line(Color::White), "You (1710)");
    assert_eq!(game.info_line(), "Rapid 10 + 5 · casual");
    assert_eq!(game.status_line(), "Your move.");
    assert!(game.user_to_move());
    assert_eq!(game.plies(), 0);
    assert_eq!(game.clocks.wtime, 600_000);
}

/// lichess-game: A game starts (the user is Black: waiting for the opponent)
#[test]
fn a_game_as_black_waits_for_the_opponent() {
    let full = wire::game_full(&full_with("", |_| {})).expect("full");
    assert_eq!(full.colour_of("BOB"), Some(Color::Black));
    assert_eq!(full.colour_of("someone"), None);
    let game = LiveGame::from_full(&full, Color::Black, Instant::now()).expect("game");
    assert_eq!(game.status_line(), "Waiting for Tester…");
    assert_eq!(game.player_line(Color::White), "Tester (1710)");
}

/// lichess-game: A rated game
#[test]
fn a_rated_game() {
    let game = game_of(&full_with("", |v| v["rated"] = json!(true))).expect("game");
    assert_eq!(game.info_line(), "Rapid 10 + 5 · rated");
}

/// lichess-game: The opponent moves
#[test]
fn the_opponent_moves() {
    let mut game = game_of(&full_with("e2e4", |_| {})).expect("game");
    assert!(!game.user_to_move());
    assert_eq!(game.last_move().as_deref(), Some("e2e4"));
    game.apply_state(&state_of("e2e4 e7e5"), Instant::now())
        .expect("update");
    assert_eq!(game.last_move().as_deref(), Some("e7e5"));
    assert!(game.user_to_move());
    assert_eq!(
        game.fen(),
        "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2"
    );
    assert_eq!(game.position().legal_moves().len(), 29);
    assert_eq!(game.clocks.wtime, 590_000);
}

/// A takeback or a reconnect cannot desynchronise the game: the position is the one of the list.
#[test]
fn a_shorter_move_list_takes_a_move_back() {
    let mut game = game_of(&full_with("e2e4 e7e5", |_| {})).expect("game");
    game.apply_state(&state_of("e2e4"), Instant::now())
        .expect("update");
    assert_eq!(game.plies(), 1);
    assert!(!game.user_to_move());
}

const WHITE_CASTLES: &str = "e2e4 e7e5 g1f3 b8c6 f1c4 g8f6";
const BLACK_CASTLES: &str = "e2e4 e7e5 g1f3 g8f6 f1c4 f8c5 d2d3 h7h6";

/// lichess-game: Castling in either notation
#[test]
fn castling_in_either_notation() {
    use shakmaty::{Role, Square};
    let play = |moves: &str| game_of(&full_with(moves, |_| {})).expect(moves);
    let white = |last: &str| format!("{WHITE_CASTLES} {last}");
    let black = |last: &str| format!("{BLACK_CASTLES} {last}");
    // White castles: the king two squares, or king takes rook
    let (a, b) = (play(&white("e1g1")), play(&white("e1h1")));
    assert_eq!(a.fen(), b.fen());
    let board = a.position().board();
    assert_eq!(board.role_at(Square::G1), Some(Role::King));
    assert_eq!(board.role_at(Square::F1), Some(Role::Rook));
    // Black castles after the same kind of start
    let (a, b) = (play(&black("e1g1 e8g8")), play(&black("e1h1 e8h8")));
    assert_eq!(a.fen(), b.fen());
    let board = a.position().board();
    assert_eq!(board.role_at(Square::G8), Some(Role::King));
    assert_eq!(board.role_at(Square::F8), Some(Role::Rook));
    // a castling that is not possible is not accepted in either notation
    for moves in [white("e1c1"), white("e1a1")] {
        assert!(game_of(&full_with(&moves, |_| {})).is_err(), "{moves}");
    }
}

/// lichess-game: A game the app cannot play
#[test]
fn a_game_the_app_cannot_play() {
    let chess960 = full_with("", |v| v["variant"]["key"] = json!("chess960"));
    let fen = full_with("", |v| {
        v["initialFen"] = json!("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1")
    });
    let crazy = full_with("", |v| v["variant"]["key"] = json!("crazyhouse"));
    for line in [chess960, fen, crazy] {
        let err = game_of(&line).expect_err("not playable");
        assert_eq!(err, LiveError::Unsupported);
        assert_eq!(
            err.text(),
            "This Lichess game cannot be played here. Open it on lichess.org."
        );
    }
}

/// lichess-game: Every status maps to a text
#[test]
fn every_status_maps_to_a_text() {
    let texts_for =
        |status: Status, winner: Option<Color>| result_text(status, winner, Color::White, "Bob");
    // the words of the API's GameStatusName
    let names = [
        "created",
        "started",
        "aborted",
        "mate",
        "resign",
        "stalemate",
        "timeout",
        "draw",
        "outoftime",
        "cheat",
        "noStart",
        "unknownFinish",
        "insufficientMaterialClaim",
        "variantEnd",
    ];
    for name in names {
        assert_ne!(Status::parse(name), Status::Unknown, "{name}");
        for winner in [None, Some(Color::White), Some(Color::Black)] {
            let text = texts_for(Status::parse(name), winner);
            assert_eq!(
                text.is_none(),
                matches!(name, "created" | "started"),
                "{name}"
            );
            if let Some(text) = text {
                assert!(
                    !text.is_empty() && text.chars().count() < 80,
                    "{name}: {text}"
                );
            }
        }
    }
    let user = Some(Color::White);
    let bob = Some(Color::Black);
    let expect = [
        (Status::Mate, user, "Checkmate — you win."),
        (Status::Mate, bob, "Checkmate — Bob wins."),
        (Status::Resign, bob, "You resigned — Bob wins."),
        (Status::Resign, user, "Bob resigned — you win."),
        (Status::Stalemate, None, "Stalemate — draw."),
        (Status::Draw, None, "Draw."),
        (Status::OutOfTime, user, "Time is up — you win."),
        (Status::OutOfTime, bob, "Time is up — Bob wins."),
        (Status::Timeout, user, "Bob left the game — you win."),
        (Status::Timeout, bob, "You left the game — Bob wins."),
        (Status::Aborted, None, "The game was aborted."),
        (
            Status::NoStart,
            None,
            "The game was aborted — a first move was not made in time.",
        ),
        (
            Status::InsufficientMaterialClaim,
            None,
            "Draw — insufficient material.",
        ),
        (Status::Cheat, bob, "The game ended."),
        (Status::UnknownFinish, None, "The game ended."),
        (Status::VariantEnd, user, "The game ended."),
        // a status the app has never heard of is an end too, and a decided status without a
        // winner does not panic
        (Status::parse("something new"), None, "The game ended."),
        (Status::Mate, None, "The game ended."),
    ];
    for (status, winner, text) in expect {
        assert_eq!(
            texts_for(status, winner).as_deref(),
            Some(text),
            "{status:?} {winner:?}"
        );
    }
    // from a line, the result reaches the status line
    let mut game = game_of(&full_with("f2f3 e7e5 g2g4 d8h4", |_| {})).expect("game");
    let mut over = state_of("f2f3 e7e5 g2g4 d8h4");
    over.status = Status::Mate;
    over.winner = Some(Color::Black);
    game.apply_state(&over, Instant::now()).expect("update");
    assert!(game.is_over());
    assert_eq!(game.status_line(), "Checkmate — Bob wins.");
}

/// lichess-network: Illegal moves in a game
#[test]
fn illegal_moves_in_a_game() {
    // the third move (e2e4 again) is illegal
    let line = full_with("e2e4 e7e5 e2e4", |_| {});
    let err = game_of(&line).expect_err("not shown");
    assert_eq!(err, LiveError::Unreadable);
    assert_eq!(err.text(), "Lichess sent a game the app cannot read.");
    // an update with an illegal move is refused whole; the game stays as it was
    let mut game = game_of(&full_with("e2e4", |_| {})).expect("game");
    let fen = game.fen();
    assert_eq!(
        game.apply_state(&state_of("e2e4 e7e5 e2e4"), Instant::now()),
        Err(LiveError::Unreadable)
    );
    assert_eq!(game.fen(), fen);
    assert_eq!(game.plies(), 1);
    // moves that are not moves at all
    for moves in ["e2e5", "zzzz", "e7e8q", "e1g1", "e2e4 e2e4", "e2e4e5"] {
        let before = game.fen();
        let state = wire::game_state(&state_line(moves));
        match state {
            Ok(s) => assert!(game.apply_state(&s, Instant::now()).is_err(), "{moves}"),
            Err(e) => assert_eq!(e, WireError::Invalid, "{moves}"),
        }
        assert_eq!(game.fen(), before, "{moves}");
    }
}

/// lichess-network: Hostile names
#[test]
fn hostile_names() {
    let long = "x".repeat(200);
    for name in [
        "<b>x</b>",
        long.as_str(),
        "",
        "a",
        "with space",
        "ünï",
        "a\u{0}b",
    ] {
        let line = full_with("", |v| v["black"]["name"] = json!(name));
        let full = wire::game_full(&line).expect("full");
        assert_eq!(full.black.name, "Opponent", "{name:?}");
        let game = LiveGame::from_full(&full, Color::White, Instant::now()).expect("game");
        assert_eq!(game.player_line(Color::Black), "Opponent (1832)");
        assert_eq!(game.status_line(), "Your move.");
    }
    // a name that fits the charset is kept; ratings outside 0–4000 are left out
    let line = full_with("", |v| {
        v["black"]["name"] = json!("Bob_the-2nd");
        v["black"]["rating"] = json!(99999);
    });
    let game = game_of(&line).expect("game");
    assert_eq!(game.player_line(Color::Black), "Bob_the-2nd");
}

/// lichess-network: Hostile names (the result text uses the clean name too)
#[test]
fn a_hostile_name_does_not_reach_the_result() {
    let line = full_with("", |v| {
        v["black"]["name"] = json!("<script>alert(1)</script>")
    });
    let full = wire::game_full(&line).expect("full");
    let mut game = LiveGame::from_full(&full, Color::White, Instant::now()).expect("game");
    let mut over = state_of("");
    over.status = Status::Resign;
    over.winner = Some(Color::White);
    game.apply_state(&over, Instant::now()).expect("update");
    assert_eq!(game.status_line(), "Opponent resigned — you win.");
}

#[test]
fn the_api_examples_parse() {
    let full = wire::game_full(&fixture("board-streamBoardGameState-gameFull.json")).expect("full");
    assert_eq!(full.id, "umaa1cYl");
    assert_eq!(full.speed, "blitz");
    assert_eq!(full.colour_of("Kenneth"), Some(Color::White));
    assert_eq!(full.black.rating, Some(752));
    assert!(full.black.provisional);
    assert_eq!(full.state.status, Status::Started);
    let state =
        wire::game_state(&fixture("board-streamBoardGameState-gameState.json")).expect("state");
    assert_eq!(state.moves, ["e2e4"]);
    assert_eq!(state.wtime, 300_000);
    let gone = wire::opponent_gone(&fixture("board-streamBoardGameState-opponentGone.json"))
        .expect("gone");
    assert!(gone.gone);
    assert_eq!(gone.claim_win_in_seconds, Some(50));
    // the stream's own dispatch
    assert!(matches!(
        wire::game_event(&fixture("board-streamBoardGameState-gameFull.json")),
        Ok(GameEvent::Full(_))
    ));
    assert!(matches!(
        wire::game_event(&fixture("board-streamBoardGameState-chatLine.json")),
        Ok(GameEvent::Other)
    ));
    let start = wire::game_start(&value(&fixture("stream-gameStart.json")))
        .expect("start")
        .expect("a gameStart");
    assert_eq!(start.id, "iCy8DD3K");
    assert_eq!(start.colour, Some(Color::White));
    assert_eq!(start.opponent.name, "Aaron");
    assert_eq!(start.opponent.rating, Some(889));
    assert!(start.fen.is_some() && !start.has_moved && start.rated == Some(true));
    let ai = wire::game_start(&value(&fixture("stream-gameStart-ai.json")))
        .expect("start")
        .expect("a gameStart");
    assert_eq!(
        ai.opponent.name, "Opponent",
        "a name with spaces is not shown"
    );
    assert!(wire::game_start(&value(&fixture("stream-gameFinish.json")))
        .expect("ok")
        .is_none());
}

#[test]
fn the_playing_list_is_validated() {
    let body = json!({"nowPlaying":[
        {"gameId":"iCy8DD3K","fullId":"iCy8DD3KxNmI","color":"black","fen":"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
         "hasMoved":false,"isMyTurn":false,"source":"lobby","speed":"rapid","rated":true,
         "variant":{"key":"standard"},"secondsLeft":600,"opponent":{"username":"Bob","rating":1832}},
        {"gameId":"../../x","fen":"nonsense"},
        {"gameId":"abcdefgh","fen":"8/8/8/8/8/8/8/8 w - - 0 1","opponent":{"username":"<i>","rating":-5}}
    ]})
    .to_string();
    let games = wire::account_playing(body.as_bytes()).expect("list").games;
    assert_eq!(games.len(), 2, "the entry with a bad id is skipped");
    let g = games.first().expect("first");
    assert_eq!(
        (g.id.as_str(), g.colour, g.rated),
        ("iCy8DD3K", Some(Color::Black), Some(true))
    );
    assert_eq!(g.source.as_deref(), Some("lobby"));
    assert_eq!(g.opponent.name, "Bob");
    assert_eq!(g.seconds_left, Some(600));
    assert!(g.fen.is_some());
    let h = games.get(1).expect("second");
    assert!(h.fen.is_none(), "a position without kings is not shown");
    assert_eq!(h.opponent.name, "Opponent");
    assert_eq!(h.opponent.rating, None);
    // 60 entries: only the first 50 are read
    let many: Vec<Value> = (0..60)
        .map(|i| json!({"gameId": format!("game{i:04}")}))
        .collect();
    let body = json!({"nowPlaying": many}).to_string();
    assert_eq!(
        wire::account_playing(body.as_bytes())
            .expect("list")
            .games
            .len(),
        50
    );
}

/// lichess-network: Hostile input (nothing panics, sizes are bounded)
#[test]
fn hostile_messages_are_errors_not_panics() {
    for line in [
        "",
        "null",
        "[]",
        "{",
        r#"{"type":"gameFull"}"#,
        r#"{"type":"gameFull","id":"umaa1cYl","white":1,"black":2}"#,
        r#"{"type":"gameFull","id":"too long id here","white":{},"black":{}}"#,
        r#"{"type":"gameState","moves":5}"#,
        r#"{"type":"gameState","wtime":"soon"}"#,
        r#"{"type":"opponentGone","gone":"yes"}"#,
        r#"{"type":["gameState"]}"#,
    ] {
        let _ = wire::game_event(line);
        let _ = wire::game_full(line);
        let _ = wire::game_state(line);
        let _ = wire::opponent_gone(line);
        let _ = wire::game_start(&serde_json::from_str(line).unwrap_or(Value::Null));
        let _ = wire::account_playing(line.as_bytes());
    }
    assert_eq!(wire::game_state("{"), Err(WireError::Malformed));
    assert_eq!(
        wire::game_state(r#"{"type":"gameFull"}"#),
        Err(WireError::WrongType)
    );
    // more than 1,000 plies, or a move that is too long, is not read
    let long = vec!["e2e4"; 1001].join(" ");
    assert_eq!(
        wire::game_state(&state_line(&long)),
        Err(WireError::Invalid)
    );
    assert_eq!(
        wire::game_state(&state_line("e2e4 e7e5e7e5e7e5")),
        Err(WireError::Invalid)
    );
    // clocks are clamped to 24 h and never negative
    let s = wire::game_state(
        r#"{"type":"gameState","moves":"","wtime":1e30,"btime":-5,"winc":1e12,"binc":0,"status":"started"}"#,
    )
    .expect("state");
    assert_eq!((s.wtime, s.btime, s.winc), (86_400_000, 0, 86_400_000));
    // unknown fields are ignored
    assert!(wire::game_state(
        r#"{"type":"gameState","moves":"","wtime":1,"btime":1,"status":"started","novelty":{"a":1}}"#
    )
    .is_ok());
}

/// lichess-network: Hostile lines (a message without what makes a game is not an empty game)
#[test]
fn a_message_without_moves_status_or_clocks_is_invalid_and_leaves_the_game() {
    let mut game = game_of(&full_with("e2e4 e7e5", |_| {})).expect("game");
    let fen = game.fen();
    let good = json!({"type":"gameState","moves":"e2e4 e7e5","wtime":1000,"btime":2000,
        "winc":0,"binc":0,"status":"started"});
    for missing in ["moves", "status", "wtime", "btime"] {
        for null in [false, true] {
            let mut line = good.clone();
            if null {
                line[missing] = Value::Null;
            } else {
                line.as_object_mut().expect("object").remove(missing);
            }
            assert_eq!(
                wire::game_state(&line.to_string()),
                Err(WireError::Invalid),
                "{missing} null={null}"
            );
        }
    }
    assert_eq!(
        wire::game_state(r#"{"type":"gameState"}"#),
        Err(WireError::Invalid)
    );
    // a gameFull needs its state, and the state its essentials
    let mut no_state: Value = serde_json::from_str(&full_with("", |_| {})).expect("json");
    no_state.as_object_mut().expect("object").remove("state");
    assert_eq!(
        wire::game_full(&no_state.to_string()),
        Err(WireError::Invalid)
    );
    let mut null_moves: Value = serde_json::from_str(&full_with("", |_| {})).expect("json");
    null_moves["state"]["moves"] = Value::Null;
    assert_eq!(
        wire::game_full(&null_moves.to_string()),
        Err(WireError::Invalid)
    );
    // the optional fields keep their defaults
    let mut lean = good.clone();
    for key in ["winc", "binc"] {
        lean.as_object_mut().expect("object").remove(key);
    }
    assert!(wire::game_state(&lean.to_string()).is_ok());
    assert_eq!(game.fen(), fen);
    assert_eq!(game.plies(), 2);
    let _ = &mut game;
}

/// lichess-network: Hostile lines (one badly typed entry of the playing list)
#[test]
fn one_bad_entry_of_the_playing_list_does_not_discard_the_others() {
    let body = json!({"nowPlaying":[
        {"gameId":"iCy8DD3K","opponent":{"username":"Bob","rating":1500.5}},
        {"gameId":"abcdefgh","rated":"yes"},
        "not an object",
        {"gameId":"hgfedcba"}
    ]})
    .to_string();
    let list = wire::account_playing(body.as_bytes()).expect("list");
    let ids: Vec<&str> = list.games.iter().map(|g| g.id.as_str()).collect();
    assert_eq!(
        ids,
        ["hgfedcba"],
        "the entries that cannot be read are left out"
    );
    assert_eq!(list.entries, 4, "but they are counted");
}

/// lichess-game: A full list at the cap (skipped entries still count)
#[test]
fn a_full_playing_list_with_one_bad_id_still_counts_fifty_entries() {
    let mut many: Vec<Value> = (0..50)
        .map(|i| json!({"gameId": format!("game{i:04}")}))
        .collect();
    many[7] = json!({"gameId": "../../x"});
    let body = json!({"nowPlaying": many}).to_string();
    let list = wire::account_playing(body.as_bytes()).expect("list");
    assert_eq!(list.games.len(), 49);
    assert_eq!(list.entries, 50);
    // more than the cap: the count stops at the cap and only the first 50 are read
    let more: Vec<Value> = (0..60)
        .map(|i| json!({"gameId": format!("game{i:04}")}))
        .collect();
    let body = json!({"nowPlaying": more}).to_string();
    let list = wire::account_playing(body.as_bytes()).expect("list");
    assert_eq!((list.games.len(), list.entries), (50, 50));
}

/// lichess-game: The opponent left (only `opponentGone` and a new `gameFull` change the notice)
#[test]
fn the_left_notice_stays_through_a_game_state_until_the_opponent_is_back() {
    let mut game = game_of(&full_with("", |_| {})).expect("game");
    let gone = wire::opponent_gone(r#"{"type":"opponentGone","gone":true,"claimWinInSeconds":20}"#)
        .expect("gone");
    game.apply_opponent_gone(gone);
    assert!(game.opponent_gone.is_some());
    game.apply_state(&state_of("e2e4"), Instant::now())
        .expect("the user's own move");
    assert!(
        game.opponent_gone.is_some(),
        "a gameState does not clear it"
    );
    let back = wire::opponent_gone(r#"{"type":"opponentGone","gone":false}"#).expect("back");
    game.apply_opponent_gone(back);
    assert!(game.opponent_gone.is_none());
}

/// lichess-game: Every status maps to a text (`timeout` without a winner is a draw)
#[test]
fn a_timeout_without_a_winner_is_a_draw() {
    assert_eq!(
        result_text(Status::Timeout, None, Color::White, "Bob").as_deref(),
        Some("Draw.")
    );
    assert_eq!(
        result_text(Status::OutOfTime, None, Color::White, "Bob").as_deref(),
        Some("Draw.")
    );
}

/// lichess-game: Every status maps to a text (the end of a game as Lichess sends it)
#[test]
fn the_end_of_a_game_is_read_from_the_json_line() {
    let mut game = game_of(&full_with("f2f3 e7e5 g2g4 d8h4", |_| {})).expect("game");
    let mate = json!({"type":"gameState","moves":"f2f3 e7e5 g2g4 d8h4","wtime":1000,"btime":2000,
        "winc":0,"binc":0,"status":"mate","winner":"black","wdraw":true,"bdraw":true})
    .to_string();
    game.apply_state(&wire::game_state(&mate).expect("state"), Instant::now())
        .expect("update");
    assert!(game.is_over());
    assert_eq!(game.status, Status::Mate);
    assert_eq!(game.winner, Some(Color::Black));
    assert_eq!((game.wdraw, game.bdraw), (true, true));
    assert_eq!(game.status_line(), "Checkmate — Bob wins.");
    // a draw offer and the creation time come from the JSON too
    let game = game_of(&full_with("", |v| {
        v["state"]["wdraw"] = json!(true);
        v["createdAt"] = json!(1796185037532u64);
    }))
    .expect("game");
    assert_eq!((game.wdraw, game.bdraw), (true, false));
    assert_eq!(game.created_at, Some(1_796_185_037_532));
}

/// lichess-network: Illegal moves in a game (a refused update changes nothing at all)
#[test]
fn a_refused_update_leaves_status_winner_draw_flags_and_clocks_alone() {
    let mut game = game_of(&full_with("e2e4", |v| {
        v["state"]["wdraw"] = json!(true);
    }))
    .expect("game");
    let clocks = (game.clocks.wtime, game.clocks.btime, game.clocks.winc);
    let bad = json!({"type":"gameState","moves":"e2e4 e2e4","wtime":1,"btime":2,"winc":3,
        "binc":4,"status":"mate","winner":"white","wdraw":false,"bdraw":true})
    .to_string();
    let state = wire::game_state(&bad).expect("a valid line with an illegal move");
    assert!(game.apply_state(&state, Instant::now()).is_err());
    assert_eq!(game.status, Status::Started);
    assert_eq!(game.winner, None);
    assert_eq!((game.wdraw, game.bdraw), (true, false));
    assert_eq!(
        (game.clocks.wtime, game.clocks.btime, game.clocks.winc),
        clocks
    );
    assert_eq!(game.plies(), 1);
}

/// lichess-network: Hostile names (the limits are exact)
#[test]
fn a_name_of_thirty_characters_is_kept_and_one_of_thirty_one_is_not() {
    for (name, shown) in [
        ("x".repeat(30), "x".repeat(30)),
        ("x".repeat(31), "Opponent".to_string()),
        ("xy".to_string(), "xy".to_string()),
    ] {
        let full =
            wire::game_full(&full_with("", |v| v["black"]["name"] = json!(name))).expect("full");
        assert_eq!(full.black.name, shown);
    }
}

/// lichess-network: Illegal moves in a game (the cap on the number of plies is exact)
#[test]
fn a_thousand_plies_are_read_and_a_thousand_and_one_are_not() {
    let moves = |n: usize| vec!["e2e4"; n].join(" ");
    assert!(wire::game_state(&state_line(&moves(1000))).is_ok());
    assert_eq!(
        wire::game_state(&state_line(&moves(1001))),
        Err(WireError::Invalid)
    );
}

fn value(line: &str) -> Value {
    serde_json::from_str(line).expect("json")
}

/// lichess-seek: a `gameStart` is read without trusting it (the one parser of the seek and the resume)
#[test]
fn a_game_start_line_is_read_without_trusting_it() {
    let ok = json!({"type":"gameStart","game":{"gameId":"5IrD6Gzz","source":"lobby","hasMoved":false,
        "rated":true,"speed":"rapid","secondsLeft":600,"variant":{"key":"kingOfTheHill"}}});
    let g = wire::game_start(&ok).expect("valid").expect("a start");
    assert_eq!(g.id, "5IrD6Gzz");
    assert_eq!(g.source.as_deref(), Some("lobby"));
    assert!(!g.has_moved);
    assert_eq!(g.rated, Some(true));
    assert_eq!(g.speed.as_deref(), Some("rapid"));
    assert_eq!(g.seconds_left, Some(600));
    assert_eq!(g.variant.as_deref(), Some("kingOfTheHill"));
    // `id` instead of `gameId`, and nothing else: moved, rated unknown
    let bare = json!({"type":"gameStart","game":{"id":"5IrD6Gzz"}});
    let g = wire::game_start(&bare).expect("valid").expect("a start");
    assert!(g.source.is_none() && g.has_moved && g.rated.is_none());
    for bad in [
        json!({"type":"gameStart"}),
        json!({"type":"gameStart","game":[]}),
        json!({"type":"gameStart","game":{"gameId":"short"}}),
        json!({"type":"gameStart","game":{"gameId":"5IrD6Gz/"}}),
        json!({"type":"gameStart","game":{"gameId":7}}),
        json!({"type":"gameStart","game":{"gameId":"5IrD6Gzz","rated":"yes"}}),
        json!(null),
    ] {
        assert!(wire::game_start(&bad).is_err(), "{bad}");
    }
    for other in [
        json!({"type":"gameFinish","game":{"gameId":"5IrD6Gzz"}}),
        json!({"type":5}),
    ] {
        assert_eq!(wire::game_start(&other), Ok(None), "{other}");
    }
}

#[test]
fn a_game_start_with_a_wrong_type_in_a_field_the_seek_does_not_use_is_still_read() {
    let line = json!({"type":"gameStart","game":{"gameId":"5IrD6Gzz","color":"black","source":"lobby",
        "hasMoved":false,"rated":false,"speed":"rapid","variant":{"key":"standard"},
        "opponent":{"username":"bob","rating":1500.5},"secondsLeft":"soon","isMyTurn":"yes",
        "fen":42}});
    let g = wire::game_start(&line).expect("valid").expect("a start");
    assert_eq!(g.id, "5IrD6Gzz");
    assert_eq!(g.colour, Some(Color::Black));
    assert_eq!(g.opponent.name, "bob");
    assert_eq!(g.opponent.rating, None);
    assert_eq!(g.seconds_left, None);
    assert_eq!(g.is_my_turn, None);
    assert_eq!(g.fen, None);
    let opponent = json!({"type":"gameStart","game":{"gameId":"5IrD6Gzz","opponent":"bob"}});
    assert!(wire::game_start(&opponent).expect("valid").is_some());
}

#[test]
fn a_game_start_with_a_color_of_the_wrong_type_is_still_read_without_a_side() {
    let line = json!({"type":"gameStart","game":{"gameId":"5IrD6Gzz","color":42,"source":"lobby",
        "hasMoved":false,"rated":false,"speed":"rapid","variant":{"key":"standard"}}});
    let g = wire::game_start(&line).expect("valid").expect("a start");
    assert_eq!(g.id, "5IrD6Gzz");
    assert_eq!(g.colour, None);
}
