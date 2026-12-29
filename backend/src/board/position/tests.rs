use super::*;

/// The start position as the board reports it. The bytes are worked out from the documented
/// format (`docs/chessnut-air.md`), not captured from a board: the document records that the
/// start position was read as `rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR`, and this is that
/// position in the documented encoding.
pub const START_REPORT: [u8; 34] = [
    0x01, 0x20, // report ID, 32 bytes follow
    0x58, 0x23, 0x31, 0x85, // rank 8, h8 first: r n | b k | q b | n r
    0x44, 0x44, 0x44, 0x44, // rank 7: pawns
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // ranks 6 to 3
    0x77, 0x77, 0x77, 0x77, // rank 2: pawns
    0xa6, 0xc9, 0x9b, 0x6a, // rank 1, h1 first: R N | B K | Q B | N R
];

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR";

fn board(placement: &str) -> Board {
    board_from_placement(placement).unwrap()
}

#[test]
fn the_recorded_start_position_decodes() {
    assert_eq!(decode_report(&START_REPORT).unwrap(), board(START));
}

#[test]
fn encoding_the_start_position_gives_the_recorded_bytes() {
    assert_eq!(encode_report(&board(START)), START_REPORT);
}

#[test]
fn decode_and_encode_are_inverse_for_other_positions() {
    for placement in [
        "8/8/8/8/8/8/8/8",
        "4k3/8/8/3pP3/8/8/8/4K3",
        "r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R3K2R",
        "QQQQQQQQ/qqqqqqqq/8/8/8/8/rrrrrrrr/RRRRRRRR",
    ] {
        let b = board(placement);
        assert_eq!(decode_report(&encode_report(&b)).unwrap(), b, "{placement}");
    }
}

#[test]
fn every_value_is_the_documented_piece() {
    // Values 0..=12 in one report, then read back square by square.
    let mut bytes = START_REPORT;
    bytes[2..].fill(0);
    // h8 .. : 0 1 2 3 4 5 6 7 8 9 10 11 12 0 0 0
    for v in 0..=12u8 {
        let n = usize::from(v);
        bytes[2 + n / 2] |= if n % 2 == 0 { v } else { v << 4 };
    }
    let b = decode_report(&bytes).unwrap();
    let letters = [
        '.', 'q', 'k', 'b', 'p', 'n', 'R', 'P', 'r', 'B', 'N', 'Q', 'K',
    ];
    for (v, letter) in letters.iter().enumerate() {
        let sq = square_of_nibble(v);
        let got = b.piece_at(sq).map_or('.', |p| p.char());
        assert_eq!(got, *letter, "value {v}");
    }
}

#[test]
fn the_square_order_is_h8_to_a1() {
    assert_eq!(square_of_nibble(0), Square::H8);
    assert_eq!(square_of_nibble(1), Square::G8);
    assert_eq!(square_of_nibble(7), Square::A8);
    assert_eq!(square_of_nibble(8), Square::H7);
    assert_eq!(square_of_nibble(63), Square::A1);
}

#[test]
fn a_report_that_is_not_one_is_an_error_not_a_panic() {
    assert_eq!(decode_report(&[]), Err(DecodeError::Short));
    assert_eq!(decode_report(&[1, 32]), Err(DecodeError::Short));
    assert_eq!(decode_report(&START_REPORT[..33]), Err(DecodeError::Short));
    let mut wrong_id = START_REPORT;
    wrong_id[0] = 0x2a;
    assert_eq!(decode_report(&wrong_id), Err(DecodeError::WrongId(0x2a)));
    let mut wrong_length = START_REPORT;
    wrong_length[1] = 31;
    assert_eq!(
        decode_report(&wrong_length),
        Err(DecodeError::WrongLength(31))
    );
    // Values 13, 14 and 15, in either nibble.
    for bad in [13u8, 14, 15] {
        let mut low = START_REPORT;
        low[10] = bad;
        assert_eq!(decode_report(&low), Err(DecodeError::BadValue(bad)));
        let mut high = START_REPORT;
        high[20] = bad << 4;
        assert_eq!(decode_report(&high), Err(DecodeError::BadValue(bad)));
    }
}

/// Captured over USB from a Chessnut Air on 2026-12-29: the length byte is 61, not 32, because
/// it also counts the bytes after the squares.
#[test]
fn a_report_captured_over_usb_decodes() {
    let mut captured = [0u8; 63];
    captured[..34].copy_from_slice(&START_REPORT);
    captured[1] = 0x3d;
    captured[34..38].copy_from_slice(&[0x5a, 0x1f, 0x11, 0x07]);
    assert_eq!(decode_report(&captured).unwrap(), board(START));
}

#[test]
fn a_padded_report_decodes() {
    let mut padded = START_REPORT.to_vec();
    padded.resize(64, 0xff);
    assert_eq!(decode_report(&padded).unwrap(), board(START));
}

#[test]
fn any_bytes_decode_or_fail_without_panic() {
    // A cheap sweep over odd inputs.
    let mut seed = 12345u32;
    for len in 0..80 {
        let mut bytes = vec![0u8; len];
        for round in 0..50 {
            for b in bytes.iter_mut() {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                *b = (seed >> 24) as u8;
            }
            if len > 1 && round % 2 == 0 {
                bytes[0] = 1;
                bytes[1] = 32;
            }
            let _ = decode_report(&bytes);
        }
    }
}

#[test]
fn light_a2_is_the_byte_sequence_the_test_fixes() {
    // Rank 2 is the seventh rank byte (ranks 8 to 1), the a file is the last bit.
    // (unverified order: Manual check 10.5.)
    assert_eq!(
        encode_leds(&[Square::A2]),
        [0x0a, 0x08, 0, 0, 0, 0, 0, 0, 0x80, 0]
    );
}

#[test]
fn leds_for_other_squares_and_several_squares() {
    assert_eq!(
        encode_leds(&[Square::H8]),
        [0x0a, 0x08, 0x01, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_eq!(
        encode_leds(&[Square::A1]),
        [0x0a, 0x08, 0, 0, 0, 0, 0, 0, 0, 0x80]
    );
    // e2 and e4: the same file bit in two rank bytes.
    assert_eq!(
        encode_leds(&[Square::E2, Square::E4]),
        [0x0a, 0x08, 0, 0, 0, 0, 0x08, 0, 0x08, 0]
    );
    // Nothing lit: all lights off.
    assert_eq!(encode_leds(&[]), [0x0a, 0x08, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(
        encode_leds(&[Square::E2, Square::E2]),
        encode_leds(&[Square::E2])
    );
}

#[test]
fn every_square_has_its_own_light() {
    let mut seen = std::collections::HashSet::new();
    for sq in Square::ALL {
        let leds = encode_leds(&[sq]);
        assert_eq!(leds.len(), LED_LENGTH);
        let lit: u32 = leds[2..].iter().map(|b| b.count_ones()).sum();
        assert_eq!(lit, 1);
        assert!(seen.insert(leds));
    }
}

#[test]
fn a_battery_report_has_a_percentage_and_a_charging_bit() {
    assert_eq!(
        decode_battery(&[0x2a, 0x02, 80, 0]),
        Some(Battery {
            percent: 80,
            charging: false
        })
    );
    assert_eq!(
        decode_battery(&[0x2a, 0x02, 0x80 | 55, 0, 0, 0]),
        Some(Battery {
            percent: 55,
            charging: true
        })
    );
}

#[test]
fn bytes_that_are_no_battery_report_are_none() {
    assert_eq!(decode_battery(&[]), None);
    assert_eq!(decode_battery(&[0x2a, 0x02]), None);
    assert_eq!(decode_battery(&[0x2a, 0x03, 50, 0]), None);
    assert_eq!(decode_battery(&[0x2b, 0x02, 50, 0]), None);
    assert_eq!(
        decode_battery(&[0x2a, 0x02, 101, 0]),
        None,
        "not a percentage"
    );
    assert_eq!(decode_battery(&[0x2a, 0x02, 0x7f, 0]), None);
}
