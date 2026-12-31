use super::*;

// lichess-seek: No Blitz
#[test]
fn every_time_control_is_rapid_or_classical_by_lichess_estimate() {
    assert_eq!(CONTROLS.len(), 5);
    for c in CONTROLS {
        assert!(
            (480..=21599).contains(&c.estimate()),
            "{} is {} s",
            c.label,
            c.estimate()
        );
        assert_eq!(c.key, format!("{}+{}", c.time, c.increment));
        assert_eq!(Control::find(c.key), Some(&c));
    }
    assert_eq!(Control::find("5+0"), None);
}

#[test]
fn the_seek_form_carries_rated_time_and_increment_and_no_rating_range() {
    let form = CONTROLS.get(1).expect("control").form(true);
    assert_eq!(
        form,
        vec![
            ("rated".to_string(), "true".to_string()),
            ("time".to_string(), "10".to_string()),
            ("increment".to_string(), "5".to_string())
        ]
    );
    assert_eq!(
        CONTROLS.first().map(|c| c.form(false)),
        Some(vec![
            ("rated".to_string(), "false".to_string()),
            ("time".to_string(), "10".to_string()),
            ("increment".to_string(), "0".to_string())
        ])
    );
}
