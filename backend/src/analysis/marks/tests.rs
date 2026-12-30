use super::*;

fn cp(v: i32) -> String {
    eval_text(Score::Cp(v))
}

#[test]
fn evaluation_texts() {
    assert_eq!(cp(40), "+0.4");
    assert_eq!(cp(-520), "\u{2212}5.2");
    assert_eq!(cp(0), "0.0");
    assert_eq!(eval_text(Score::Mate(3)), "Mate in 3");
    assert_eq!(eval_text(Score::Mate(-3)), "Mated in 3");
    assert_eq!(eval_text(Score::Mate(1)), "Mate in 1");
    assert_eq!(eval_text(Score::Mate(0)), "Checkmate");
}

#[test]
fn centipawns_round_to_a_tenth_with_halves_away_from_zero() {
    assert_eq!(cp(4), "0.0");
    assert_eq!(cp(-4), "0.0");
    assert_eq!(cp(5), "+0.1");
    assert_eq!(cp(-5), "\u{2212}0.1");
    assert_eq!(cp(44), "+0.4");
    assert_eq!(cp(45), "+0.5");
    assert_eq!(cp(99), "+1.0");
    assert_eq!(cp(123), "+1.2");
    assert_eq!(cp(-987), "\u{2212}9.9");
}

#[test]
fn beyond_ten_pawns_the_text_says_so() {
    assert_eq!(cp(1000), "+10.0");
    assert_eq!(cp(-1000), "\u{2212}10.0");
    assert_eq!(cp(1001), "+10+");
    assert_eq!(cp(-1001), "\u{2212}10+");
    assert_eq!(cp(32_000), "+10+");
    assert_eq!(cp(i32::MIN), "\u{2212}10+");
    assert_eq!(cp(i32::MAX), "+10+");
    assert_eq!(
        eval_text(Score::Mate(i32::MIN)),
        format!("Mated in {}", 2_147_483_648u32)
    );
}

#[test]
fn a_score_is_turned_to_the_users_side() {
    assert_eq!(for_user(Score::Cp(40), true), Score::Cp(40));
    assert_eq!(for_user(Score::Cp(40), false), Score::Cp(-40));
    assert_eq!(for_user(Score::Mate(3), false), Score::Mate(-3));
    assert_eq!(for_user(Score::Mate(0), false), Score::Mate(0));
    // Black as the user: the opponent (White) is ahead by 0.8, which reads −0.8 for the user.
    assert_eq!(eval_text(for_user(Score::Cp(80), false)), "\u{2212}0.8");
    assert_eq!(eval_text(for_user(Score::Mate(-2), false)), "Mate in 2");
    assert_eq!(for_user(Score::Cp(i32::MIN), false), Score::Cp(i32::MAX));
}

#[test]
fn class_names() {
    assert_eq!(class_name(Class::Inaccuracy), "Inaccuracy");
    assert_eq!(class_name(Class::Mistake), "Mistake");
    assert_eq!(class_name(Class::Blunder), "Blunder");
}

#[test]
fn the_counts_line_has_plurals_and_leaves_out_empty_classes() {
    let c = |blunder, mistake, inaccuracy| Counts {
        inaccuracy,
        mistake,
        blunder,
    };
    assert_eq!(
        counts_text(c(1, 2, 3)),
        "1 blunder \u{b7} 2 mistakes \u{b7} 3 inaccuracies"
    );
    assert_eq!(
        counts_text(c(2, 1, 1)),
        "2 blunders \u{b7} 1 mistake \u{b7} 1 inaccuracy"
    );
    assert_eq!(counts_text(c(0, 0, 1)), "1 inaccuracy");
    assert_eq!(counts_text(c(0, 4, 0)), "4 mistakes");
    assert_eq!(counts_text(c(0, 0, 0)), "No mistakes found.");
}

#[test]
fn counts_add_up() {
    let mut c = Counts::default();
    for class in [
        Class::Blunder,
        Class::Mistake,
        Class::Mistake,
        Class::Inaccuracy,
    ] {
        c.add(class);
    }
    assert_eq!(
        (c.blunder, c.mistake, c.inaccuracy, c.total()),
        (1, 2, 1, 4)
    );
    let mut full = Counts {
        inaccuracy: u32::MAX,
        mistake: u32::MAX,
        blunder: 0,
    };
    full.add(Class::Inaccuracy);
    assert_eq!(full.inaccuracy, u32::MAX);
    assert_eq!(full.total(), u32::MAX);
}

#[test]
fn time_left_rounds_up_to_ten_seconds_below_one_hundred() {
    assert_eq!(time_left_text(0), "about 10 s");
    assert_eq!(time_left_text(1), "about 10 s");
    assert_eq!(time_left_text(10), "about 10 s");
    assert_eq!(time_left_text(11), "about 20 s");
    assert_eq!(time_left_text(60), "about 60 s");
    assert_eq!(time_left_text(90), "about 90 s");
    assert_eq!(time_left_text(91), "about 2 min");
}

#[test]
fn time_left_goes_in_steps_of_thirty_seconds_and_minutes_from_one_hundred() {
    assert_eq!(time_left_text(100), "about 2 min");
    assert_eq!(time_left_text(120), "about 2 min");
    assert_eq!(time_left_text(121), "about 2 min 30 s");
    assert_eq!(time_left_text(150), "about 2 min 30 s");
    assert_eq!(time_left_text(151), "about 3 min");
    assert_eq!(time_left_text(322), "about 5 min 30 s");
    assert_eq!(time_left_text(u64::MAX), time_left_text(u64::MAX - 1));
}
