//! The QR code of the sign-in screen: always version 4 (33×33 modules), error correction M, so
//! the picture has one size and the frontend draws it once. The backend sends it as rows of `0`
//! and `1`; the frontend turns the runs of `1` into rectangles.

use qrcodegen::{QrCode, QrCodeEcc, QrSegment, Version};

/// Modules per side of a version 4 code.
pub const SIZE: usize = 33;

/// The text does not fit a version 4 code at level M (the limit is 62 bytes in byte mode).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooLong;

/// The matrix of `text`: [`SIZE`] strings of [`SIZE`] characters, `1` for a dark module.
pub fn matrix(text: &str) -> Result<Vec<String>, TooLong> {
    let segments = QrSegment::make_segments(text);
    let code = QrCode::encode_segments_advanced(
        &segments,
        QrCodeEcc::Medium,
        Version::new(4),
        Version::new(4),
        None,
        false,
    )
    .map_err(|_| TooLong)?;
    let size = code.size();
    Ok((0..size)
        .map(|y| {
            (0..size)
                .map(|x| if code.get_module(x, y) { '1' } else { '0' })
                .collect()
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The longest address: `http://255.255.255.255:65535/s/` and a 22-character nonce.
    fn longest() -> String {
        format!("http://255.255.255.255:65535/s/{}", "A".repeat(22))
    }

    /// lichess-auth: The QR code — size 33 for the longest text and for a short one.
    #[test]
    fn the_size_is_33_for_the_longest_and_a_short_text() {
        assert_eq!(longest().len(), 53);
        for text in [
            longest(),
            "http://10.0.0.2:1/s/x".to_string(),
            String::new(),
        ] {
            let rows = matrix(&text).expect("fits");
            assert_eq!(rows.len(), SIZE);
            assert!(rows.iter().all(|r| r.len() == SIZE));
            assert!(rows
                .iter()
                .all(|r| r.bytes().all(|b| b == b'0' || b == b'1')));
        }
    }

    #[test]
    fn the_matrix_is_the_one_qrcodegen_makes() {
        let text = longest();
        let rows = matrix(&text).expect("fits");
        let code = QrCode::encode_text(&text, QrCodeEcc::Medium).expect("code");
        // `encode_text` picks the smallest version: 53 bytes at M need version 4.
        assert_eq!(code.size(), 33);
        for (y, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                assert_eq!(
                    ch == '1',
                    code.get_module(x as i32, y as i32),
                    "module {x},{y}"
                );
            }
        }
    }

    #[test]
    fn the_three_finder_patterns_are_there() {
        let rows = matrix(&longest()).expect("fits");
        let at = |x: usize, y: usize| rows.get(y).and_then(|r| r.as_bytes().get(x)) == Some(&b'1');
        for (ox, oy) in [(0, 0), (SIZE - 7, 0), (0, SIZE - 7)] {
            for dy in 0..7 {
                for dx in 0..7 {
                    let ring = dx == 0 || dx == 6 || dy == 0 || dy == 6;
                    let core = (2..=4).contains(&dx) && (2..=4).contains(&dy);
                    assert_eq!(
                        at(ox + dx, oy + dy),
                        ring || core,
                        "finder {ox},{oy} at {dx},{dy}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_text_that_does_not_fit_is_an_error_not_a_panic() {
        assert_eq!(matrix(&"x".repeat(70)), Err(TooLong));
        assert!(matrix(&"x".repeat(62)).is_ok());
        assert_eq!(matrix(&"é".repeat(40)), Err(TooLong));
    }
}
