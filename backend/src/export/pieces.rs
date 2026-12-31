//! The twelve cburnett pieces (`assets/pieces/*.svg`, GPL-2.0-or-later, see `THIRD_PARTY.md`)
//! as constants, so a PDF needs no SVG parser at run time. The attributes a path inherits from
//! its groups are resolved here; circles are written as two arcs. A test reads the SVG files
//! and re-derives every constant ([`tests`]), and fails on anything this module cannot draw.
//!
//! A path is drawn in the SVG's 45×45 box with the y axis down; [`draw`] places it in a square
//! of the page with a flipping matrix.

use super::pdf::Content;
use shakmaty::{Color, Role};

/// One drawn path of a piece: its data and the paint it ends up with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    /// SVG path data (commands `M L H V C S A Z`, absolute or relative).
    pub d: &'static str,
    /// Fill as a grey level 0–255, or no fill.
    pub fill: Option<u8>,
    /// Stroke as a grey level 0–255, or no stroke.
    pub stroke: Option<u8>,
    pub width: f32,
    /// Line cap: `true` round, `false` butt.
    pub round_cap: bool,
    /// Line join: `true` round, `false` miter.
    pub round_join: bool,
    pub evenodd: bool,
}

/// The side of the SVG's box.
pub const BOX: f32 = 45.0;

/// The shapes of a piece, in drawing order.
pub fn shapes(color: Color, role: Role) -> &'static [Shape] {
    match (color, role) {
        (Color::White, Role::King) => WK,
        (Color::White, Role::Queen) => WQ,
        (Color::White, Role::Rook) => WR,
        (Color::White, Role::Bishop) => WB,
        (Color::White, Role::Knight) => WN,
        (Color::White, Role::Pawn) => WP,
        (Color::Black, Role::King) => BK,
        (Color::Black, Role::Queen) => BQ,
        (Color::Black, Role::Rook) => BR,
        (Color::Black, Role::Bishop) => BB,
        (Color::Black, Role::Knight) => BN,
        (Color::Black, Role::Pawn) => BP,
    }
}

/// One path segment, absolute, in SVG coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seg {
    Move(f32, f32),
    Line(f32, f32),
    Curve(f32, f32, f32, f32, f32, f32),
    Close,
}

/// Draw a piece with its box's top-left corner at `(x, y_top)` in PDF coordinates (y up), the
/// box `size` points wide. Every shape is one `q … Q` block.
pub fn draw(c: &mut Content, color: Color, role: Role, x: f32, y_top: f32, size: f32) {
    c.comment(&format!("piece {}{}", color.char(), role.upper_char()));
    let scale = size / BOX;
    for shape in shapes(color, role) {
        let Ok(segs) = parse_path(shape.d) else {
            continue; // Cannot happen for the constants: a test parses every one.
        };
        c.q_save();
        c.transform(scale, 0.0, 0.0, -scale, x, y_top);
        if let Some(g) = shape.fill {
            c.fill_gray(f32::from(g) / 255.0);
        }
        if let Some(g) = shape.stroke {
            c.stroke_gray(f32::from(g) / 255.0);
            c.line_width(shape.width);
            c.cap_join(shape.round_cap, shape.round_join);
        }
        for seg in segs {
            match seg {
                Seg::Move(x, y) => c.move_to(x, y),
                Seg::Line(x, y) => c.line_to(x, y),
                Seg::Curve(a, b, cx, d, e, f) => c.curve_to(a, b, cx, d, e, f),
                Seg::Close => c.close_path(),
            }
        }
        c.paint(shape.fill.is_some(), shape.stroke.is_some(), shape.evenodd);
        c.q_restore();
    }
}

/// Parse SVG path data into absolute segments. Arcs become cubic curves. An unsupported
/// command or a malformed number is an error.
pub fn parse_path(d: &str) -> Result<Vec<Seg>, String> {
    let b = d.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    let (mut cx, mut cy) = (0.0f32, 0.0f32);
    let (mut sx, mut sy) = (0.0f32, 0.0f32);
    // The second control point of the last cubic, for `S`.
    let mut last_ctrl: Option<(f32, f32)> = None;
    let mut cmd = b' ';
    loop {
        skip_sep(b, &mut i);
        if i >= b.len() {
            break;
        }
        if b[i].is_ascii_alphabetic() {
            cmd = b[i];
            i += 1;
            if matches!(cmd, b'z' | b'Z') {
                out.push(Seg::Close);
                (cx, cy) = (sx, sy);
                last_ctrl = None;
                continue;
            }
        } else if cmd == b' ' || matches!(cmd, b'z' | b'Z') {
            return Err(format!("numbers without a command at {i}"));
        }
        let rel = cmd.is_ascii_lowercase();
        let (ox, oy) = if rel { (cx, cy) } else { (0.0, 0.0) };
        match cmd.to_ascii_uppercase() {
            b'M' => {
                let (x, y) = (num(b, &mut i)? + ox, num(b, &mut i)? + oy);
                out.push(Seg::Move(x, y));
                (cx, cy, sx, sy) = (x, y, x, y);
                // Further pairs after M are implicit lines.
                cmd = if rel { b'l' } else { b'L' };
                last_ctrl = None;
            }
            b'L' => {
                let (x, y) = (num(b, &mut i)? + ox, num(b, &mut i)? + oy);
                out.push(Seg::Line(x, y));
                (cx, cy) = (x, y);
                last_ctrl = None;
            }
            b'H' => {
                let x = num(b, &mut i)? + ox;
                out.push(Seg::Line(x, cy));
                cx = x;
                last_ctrl = None;
            }
            b'V' => {
                let y = num(b, &mut i)? + oy;
                out.push(Seg::Line(cx, y));
                cy = y;
                last_ctrl = None;
            }
            b'C' => {
                let mut v = [0.0f32; 6];
                for (k, slot) in v.iter_mut().enumerate() {
                    *slot = num(b, &mut i)? + if k % 2 == 0 { ox } else { oy };
                }
                out.push(Seg::Curve(v[0], v[1], v[2], v[3], v[4], v[5]));
                last_ctrl = Some((v[2], v[3]));
                (cx, cy) = (v[4], v[5]);
            }
            b'S' => {
                let mut v = [0.0f32; 4];
                for (k, slot) in v.iter_mut().enumerate() {
                    *slot = num(b, &mut i)? + if k % 2 == 0 { ox } else { oy };
                }
                let (c1x, c1y) = match last_ctrl {
                    Some((px, py)) => (2.0 * cx - px, 2.0 * cy - py),
                    None => (cx, cy),
                };
                out.push(Seg::Curve(c1x, c1y, v[0], v[1], v[2], v[3]));
                last_ctrl = Some((v[0], v[1]));
                (cx, cy) = (v[2], v[3]);
            }
            b'A' => {
                let rx = num(b, &mut i)?;
                let ry = num(b, &mut i)?;
                let rot = num(b, &mut i)?;
                let large = flag(b, &mut i)?;
                let sweep = flag(b, &mut i)?;
                let (x, y) = (num(b, &mut i)? + ox, num(b, &mut i)? + oy);
                arc(&mut out, (cx, cy), (rx, ry), rot, large, sweep, (x, y));
                (cx, cy) = (x, y);
                last_ctrl = None;
            }
            other => return Err(format!("unsupported path command {}", other as char)),
        }
    }
    Ok(out)
}

fn skip_sep(b: &[u8], i: &mut usize) {
    while *i < b.len() && (b[*i].is_ascii_whitespace() || b[*i] == b',') {
        *i += 1;
    }
}

/// An arc flag: a single `0` or `1`, which may touch the next number.
fn flag(b: &[u8], i: &mut usize) -> Result<bool, String> {
    skip_sep(b, i);
    let f = match b.get(*i) {
        Some(b'0') => false,
        Some(b'1') => true,
        _ => return Err(format!("bad arc flag at {i}")),
    };
    *i += 1;
    Ok(f)
}

/// A number: sign, digits, one dot, digits; no exponent (the files have none).
fn num(b: &[u8], i: &mut usize) -> Result<f32, String> {
    skip_sep(b, i);
    let start = *i;
    if matches!(b.get(*i), Some(b'-' | b'+')) {
        *i += 1;
    }
    let mut digits = 0;
    let mut dot = false;
    while let Some(&ch) = b.get(*i) {
        if ch.is_ascii_digit() {
            digits += 1;
        } else if ch == b'.' && !dot {
            dot = true;
        } else {
            break;
        }
        *i += 1;
    }
    if digits == 0 {
        return Err(format!("number expected at {start}"));
    }
    std::str::from_utf8(&b[start..*i])
        .ok()
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .ok_or_else(|| format!("bad number at {start}"))
}

/// An SVG elliptical arc from `p0` to `p1` as cubic curves of at most a quarter turn each
/// (SVG implementation notes, F.6). A zero radius or equal points degrade as the SVG rules say.
fn arc(
    out: &mut Vec<Seg>,
    p0: (f32, f32),
    r: (f32, f32),
    rot_deg: f32,
    large: bool,
    sweep: bool,
    p1: (f32, f32),
) {
    let (x0, y0) = (f64::from(p0.0), f64::from(p0.1));
    let (x1, y1) = (f64::from(p1.0), f64::from(p1.1));
    let (mut rx, mut ry) = (f64::from(r.0).abs(), f64::from(r.1).abs());
    if x0 == x1 && y0 == y1 {
        return;
    }
    if rx == 0.0 || ry == 0.0 {
        out.push(Seg::Line(p1.0, p1.1));
        return;
    }
    let phi = f64::from(rot_deg).to_radians();
    let (sin, cos) = phi.sin_cos();
    let dx = (x0 - x1) / 2.0;
    let dy = (y0 - y1) / 2.0;
    let x1p = cos * dx + sin * dy;
    let y1p = -sin * dx + cos * dy;
    let lambda = (x1p / rx).powi(2) + (y1p / ry).powi(2);
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
    }
    let num = (rx * ry).powi(2) - (rx * y1p).powi(2) - (ry * x1p).powi(2);
    let den = (rx * y1p).powi(2) + (ry * x1p).powi(2);
    let mut k = (num / den).max(0.0).sqrt();
    if large == sweep {
        k = -k;
    }
    let cxp = k * rx * y1p / ry;
    let cyp = -k * ry * x1p / rx;
    let cx = cos * cxp - sin * cyp + (x0 + x1) / 2.0;
    let cy = sin * cxp + cos * cyp + (y0 + y1) / 2.0;
    let angle = |ux: f64, uy: f64, vx: f64, vy: f64| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    let theta1 = angle(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut delta = angle(
        (x1p - cxp) / rx,
        (y1p - cyp) / ry,
        (-x1p - cxp) / rx,
        (-y1p - cyp) / ry,
    );
    let tau = std::f64::consts::TAU;
    if !sweep && delta > 0.0 {
        delta -= tau;
    } else if sweep && delta < 0.0 {
        delta += tau;
    }
    let n = (delta.abs() / std::f64::consts::FRAC_PI_2 - 1e-9)
        .ceil()
        .max(1.0) as usize;
    let step = delta / n as f64;
    let t = 4.0 / 3.0 * (step / 4.0).tan();
    let point = |a: f64| {
        let (sa, ca) = a.sin_cos();
        (
            cx + rx * ca * cos - ry * sa * sin,
            cy + rx * ca * sin + ry * sa * cos,
        )
    };
    let deriv = |a: f64| {
        let (sa, ca) = a.sin_cos();
        (
            -rx * sa * cos - ry * ca * sin,
            -rx * sa * sin + ry * ca * cos,
        )
    };
    let mut a = theta1;
    for k in 0..n {
        let b = a + step;
        let (pa, da) = (point(a), deriv(a));
        let (pb, db) = (point(b), deriv(b));
        // The last segment ends exactly at the requested point.
        let end = if k + 1 == n { (x1, y1) } else { pb };
        out.push(Seg::Curve(
            (pa.0 + t * da.0) as f32,
            (pa.1 + t * da.1) as f32,
            (pb.0 - t * db.0) as f32,
            (pb.1 - t * db.1) as f32,
            end.0 as f32,
            end.1 as f32,
        ));
        a = b;
    }
}

// GENERATED by `cargo test --lib export::pieces::tests::print_constants -- --ignored
// --nocapture` from `assets/pieces/*.svg`; the test `the_constants_match_the_svg_files` keeps
// them in step.
include!("pieces/constants.rs");

#[cfg(test)]
mod tests;
