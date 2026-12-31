//! Tests of the piece constants (task 2.2): they are re-derived from the SVG files.

use super::*;

const NAMES: [(&str, Color, Role); 12] = [
    ("wK", Color::White, Role::King),
    ("wQ", Color::White, Role::Queen),
    ("wR", Color::White, Role::Rook),
    ("wB", Color::White, Role::Bishop),
    ("wN", Color::White, Role::Knight),
    ("wP", Color::White, Role::Pawn),
    ("bK", Color::Black, Role::King),
    ("bQ", Color::Black, Role::Queen),
    ("bR", Color::Black, Role::Rook),
    ("bB", Color::Black, Role::Bishop),
    ("bN", Color::Black, Role::Knight),
    ("bP", Color::Black, Role::Pawn),
];

#[derive(Clone)]
struct Style {
    fill: Option<u8>,
    stroke: Option<u8>,
    width: f32,
    round_cap: bool,
    round_join: bool,
    evenodd: bool,
}

/// What the shapes of one SVG are: the same walk a person would do, with inherited attributes.
/// Fails on any element, attribute value or colour the module cannot draw.
fn read_svg(svg: &str) -> Result<Vec<(String, Style)>, String> {
    let mut stack = vec![Style {
        fill: Some(0),
        stroke: None,
        width: 1.0,
        round_cap: false,
        round_join: false,
        evenodd: false,
    }];
    let mut out = Vec::new();
    let mut rest = svg;
    while let Some(start) = rest.find('<') {
        let end = rest[start..].find('>').ok_or("unclosed tag")? + start;
        let tag = &rest[start + 1..end];
        rest = &rest[end + 1..];
        if tag.starts_with('/') {
            if tag == "/g" {
                stack.pop().ok_or("unbalanced </g>")?;
            } else if tag != "/svg" {
                return Err(format!("unsupported end tag {tag}"));
            }
            continue;
        }
        let self_closing = tag.ends_with('/');
        let tag = tag.trim_end_matches('/');
        let name = tag.split_whitespace().next().unwrap_or("");
        let attrs = attributes(tag)?;
        let mut style = stack.last().ok_or("no style")?.clone();
        for (k, v) in &attrs {
            match k.as_str() {
                "fill" => style.fill = paint(v)?,
                "stroke" => style.stroke = paint(v)?,
                "stroke-width" => style.width = v.parse().map_err(|_| "bad width")?,
                "stroke-linecap" => {
                    style.round_cap = match v.as_str() {
                        "round" => true,
                        "butt" => false,
                        other => return Err(format!("linecap {other}")),
                    }
                }
                "stroke-linejoin" => {
                    style.round_join = match v.as_str() {
                        "round" => true,
                        "miter" => false,
                        other => return Err(format!("linejoin {other}")),
                    }
                }
                "fill-rule" => {
                    style.evenodd = match v.as_str() {
                        "evenodd" => true,
                        "nonzero" => false,
                        other => return Err(format!("fill-rule {other}")),
                    }
                }
                "xmlns" | "style" | "width" | "height" | "viewBox" | "d" | "cx" | "cy" | "r" => {}
                other => return Err(format!("unsupported attribute {other}")),
            }
        }
        let get = |key: &str| attrs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
        match name {
            "svg" => {
                if get("viewBox").as_deref() != Some("0 0 45 45") {
                    return Err("viewBox is not 0 0 45 45".into());
                }
            }
            "g" => {
                if !self_closing {
                    stack.push(style);
                }
            }
            "path" => out.push((get("d").ok_or("path without d")?, style)),
            "circle" => {
                let f = |k: &str| -> Result<f32, String> {
                    get(k)
                        .ok_or("circle attribute missing")?
                        .parse()
                        .map_err(|_| "bad circle".to_string())
                };
                let (cx, cy, r) = (f("cx")?, f("cy")?, f("r")?);
                let d = format!(
                    "M{} {}a{r} {r} 0 1 0 {} 0a{r} {r} 0 1 0 {} 0z",
                    cx - r,
                    cy,
                    2.0 * r,
                    -2.0 * r
                );
                out.push((d, style));
            }
            other => return Err(format!("unsupported element {other}")),
        }
    }
    if stack.len() != 1 {
        return Err("unbalanced groups".into());
    }
    Ok(out)
}

fn attributes(tag: &str) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    let mut rest = tag.split_once(char::is_whitespace).map_or("", |(_, r)| r);
    while let Some((key, after)) = rest.split_once("=\"") {
        let (value, tail) = after.split_once('"').ok_or("unclosed attribute")?;
        out.push((key.trim().to_string(), value.to_string()));
        rest = tail;
    }
    Ok(out)
}

/// `none`, or a grey `#rgb` / `#rrggbb`; a colour that is not grey is an error.
fn paint(v: &str) -> Result<Option<u8>, String> {
    if v == "none" {
        return Ok(None);
    }
    let hex = v.strip_prefix('#').ok_or_else(|| format!("paint {v}"))?;
    let full = match hex.len() {
        3 => hex.chars().flat_map(|c| [c, c]).collect::<String>(),
        6 => hex.to_string(),
        _ => return Err(format!("paint {v}")),
    };
    let ch = |i: usize| u8::from_str_radix(&full[i..i + 2], 16).map_err(|_| format!("paint {v}"));
    let (r, g, b) = (ch(0)?, ch(2)?, ch(4)?);
    if r != g || g != b {
        return Err(format!("paint {v} is not grey"));
    }
    Ok(Some(r))
}

fn svg_of(name: &str) -> String {
    let path = format!("{}/../assets/pieces/{name}.svg", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn the_constants_match_the_svg_files() {
    for (name, color, role) in NAMES {
        let read = read_svg(&svg_of(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        let have = shapes(color, role);
        assert_eq!(read.len(), have.len(), "{name}: number of shapes");
        for (i, ((d, style), shape)) in read.iter().zip(have).enumerate() {
            let what = format!("{name} shape {i}");
            assert_eq!(d, shape.d, "{what}: path data");
            assert_eq!(style.fill, shape.fill, "{what}: fill");
            assert_eq!(style.stroke, shape.stroke, "{what}: stroke");
            assert_eq!(style.width, shape.width, "{what}: width");
            assert_eq!(style.round_cap, shape.round_cap, "{what}: cap");
            assert_eq!(style.round_join, shape.round_join, "{what}: join");
            assert_eq!(style.evenodd, shape.evenodd, "{what}: fill rule");
        }
    }
}

#[test]
fn every_constant_path_can_be_drawn() {
    for (name, color, role) in NAMES {
        for shape in shapes(color, role) {
            let segs = parse_path(shape.d).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(
                matches!(segs.first(), Some(Seg::Move(..))),
                "{name} starts with a move"
            );
        }
    }
}

#[test]
fn an_unsupported_svg_is_refused() {
    assert!(read_svg(r##"<svg viewBox="0 0 45 45"><rect x="1"/></svg>"##).is_err());
    assert!(read_svg(r##"<svg viewBox="0 0 45 45"><path fill="#f00" d="M0 0"/></svg>"##).is_err());
    assert!(read_svg(r#"<svg viewBox="0 0 45 45"><path fill="url(#a)" d="M0 0"/></svg>"#).is_err());
    assert!(parse_path("M0 0 Q1 1 2 2").is_err());
    assert!(parse_path("M0 0 L1").is_err());
    assert!(parse_path("L1 1").is_ok()); // lenient about a missing move, never a panic
    assert!(parse_path("M1e5 0").is_err());
    assert!(parse_path("1 2").is_err());
}

#[test]
fn path_data_is_read_as_the_svg_rules_say() {
    // Relative and absolute, implicit lines after a move, `h`, `v`, close returning to the start.
    let s = parse_path("M1 2 3 4h2v-1zl1 1").unwrap();
    assert_eq!(
        s,
        vec![
            Seg::Move(1.0, 2.0),
            Seg::Line(3.0, 4.0),
            Seg::Line(5.0, 4.0),
            Seg::Line(5.0, 3.0),
            Seg::Close,
            Seg::Line(2.0, 3.0),
        ]
    );
    // Numbers that touch: ".5.5" and "1-2".
    let s = parse_path("M.5.5L1-2").unwrap();
    assert_eq!(s, vec![Seg::Move(0.5, 0.5), Seg::Line(1.0, -2.0)]);
    // A smooth curve reflects the last control point.
    let s = parse_path("M0 0C0 1 1 1 1 0S2-1 2 0").unwrap();
    assert_eq!(s[2], Seg::Curve(1.0, -1.0, 2.0, -1.0, 2.0, 0.0));
}

#[test]
fn an_arc_ends_where_it_should_and_stays_on_the_circle() {
    // A half circle of radius 1 from (0,0) to (2,0): the middle control points lie on it.
    let s = parse_path("M0 0a1 1 0 0 1 2 0").unwrap();
    let Seg::Curve(.., ex, ey) = *s.last().unwrap() else {
        panic!("a curve")
    };
    assert_eq!((ex, ey), (2.0, 0.0));
    assert_eq!(s.len(), 3, "a move and two quarter turns");
    let Seg::Curve(_, _, _, _, mx, my) = s[1] else {
        panic!("a curve")
    };
    assert!(
        (mx - 1.0).abs() < 1e-5 && (my + 1.0).abs() < 1e-5,
        "({mx}, {my})"
    );
    // Radii too small are scaled up; equal points draw nothing; zero radius is a line.
    assert!(parse_path("M0 0a0.1 0.1 0 0 1 2 0").is_ok());
    assert_eq!(parse_path("M0 0a1 1 0 0 1 0 0").unwrap().len(), 1);
    assert_eq!(
        parse_path("M0 0a0 1 0 0 1 2 0").unwrap()[1],
        Seg::Line(2.0, 0.0)
    );
}

#[test]
#[ignore = "prints the generated constants"]
fn print_constants() {
    for (name, ..) in NAMES {
        let upper = name.to_uppercase();
        println!("const {upper}: &[Shape] = &[");
        for (d, st) in read_svg(&svg_of(name)).unwrap() {
            println!(
                "    Shape {{ d: {d:?}, fill: {:?}, stroke: {:?}, width: {:?}, round_cap: {}, round_join: {}, evenodd: {} }},",
                st.fill, st.stroke, st.width, st.round_cap, st.round_join, st.evenodd
            );
        }
        println!("];");
    }
}
