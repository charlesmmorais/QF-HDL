//! Readable, exact angle literals.

use std::f64::consts::PI;

const EPS: f64 = 1e-12;

/// `p·π/q` with small `q` when `x` is (numerically) such a multiple.
fn pi_fraction(x: f64) -> Option<(i64, i64)> {
    (1..=32).find_map(|q| {
        let p = x * q as f64 / PI;
        let r = p.round();
        (r != 0.0 && (p - r).abs() < EPS * q as f64 && r.abs() <= 256.0).then_some((r as i64, q))
    })
}

/// Format an angle as `pi/4`, `-3*pi/2`, `0`, or a round-tripping decimal
/// without exponent (accepted by both OpenQASM and QF-HDL).
pub fn format_angle(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    match pi_fraction(x) {
        Some((p, q)) => {
            let sign = if p < 0 { "-" } else { "" };
            let num = match p.abs() {
                1 => "pi".to_owned(),
                n => format!("{n}*pi"),
            };
            if q == 1 {
                format!("{sign}{num}")
            } else {
                format!("{sign}{num}/{q}")
            }
        }
        // `Display` for f64 prints the shortest round-tripping digits, no exponent.
        None => format!("{x}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(format_angle(PI / 4.0), "pi/4");
        assert_eq!(format_angle(-PI / 2.0), "-pi/2");
        assert_eq!(format_angle(3.0 * PI / 4.0), "3*pi/4");
        assert_eq!(format_angle(PI), "pi");
        assert_eq!(format_angle(0.37), "0.37");
        assert_eq!(format_angle(1e-20), "0.00000000000000000001");
        let v: f64 = format_angle(0.1234567891234567).parse().unwrap();
        assert_eq!(v, 0.1234567891234567);
    }
}
