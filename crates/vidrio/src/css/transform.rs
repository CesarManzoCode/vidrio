//! The resolved value of `transform` (css-transforms-2 §17): the
//! computed transform functions multiplied into one matrix, serialized
//! as `matrix()` when it is 2D and `matrix3d()` otherwise.

use super::values::calc::Resolver;
use super::values::{Category, Value, number, to_canonical};

/// A 4×4 matrix in column-major order (`m[col][row]`).
type M4 = [[f64; 4]; 4];

const IDENTITY: M4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

fn mul(a: &M4, b: &M4) -> M4 {
    let mut out = [[0.0; 4]; 4];
    for (c, col) in out.iter_mut().enumerate() {
        for (r, cell) in col.iter_mut().enumerate() {
            *cell = (0..4).map(|k| a[k][r] * b[c][k]).sum();
        }
    }
    out
}

/// A length or percentage in pixels, percentages of `basis`.
fn length(v: &Value, basis: f64) -> Option<f64> {
    match v {
        Value::Number(n) | Value::Integer(n) if *n == 0.0 => Some(0.0),
        Value::Dimension(n, u) => to_canonical(*n, u).map(|(v, _)| v),
        Value::Percentage(p) => Some(p * basis / 100.0),
        Value::Math(m) => {
            let r = Resolver {
                percent: Some((basis, Category::Length)),
                ..Resolver::default()
            };
            match m.value(&r)? {
                (v, u) if u == "px" || (u.is_empty() && v == 0.0) => Some(v),
                _ => None,
            }
        }
        _ => None,
    }
}

/// A number, or a percentage as a number.
fn scalar(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) | Value::Integer(n) => Some(*n),
        Value::Percentage(p) => Some(p / 100.0),
        Value::Math(m) => match m.value(&Resolver::default())? {
            (v, u) if u.is_empty() => Some(v),
            (v, u) if u == "%" => Some(v / 100.0),
            _ => None,
        },
        _ => None,
    }
}

/// An angle in radians (a unitless 0 is 0).
fn angle(v: &Value) -> Option<f64> {
    let deg = match v {
        Value::Number(n) | Value::Integer(n) if *n == 0.0 => 0.0,
        Value::Dimension(n, u) => to_canonical(*n, u).map(|(v, _)| v)?,
        Value::Math(m) => match m.value(&Resolver::default())? {
            (v, u) => to_canonical(v, &u).map(|(v, _)| v)?,
        },
        _ => return None,
    };
    Some(if deg.is_finite() {
        deg.to_radians()
    } else {
        0.0
    })
}

fn translate(x: f64, y: f64, z: f64) -> M4 {
    let mut m = IDENTITY;
    m[3] = [x, y, z, 1.0];
    m
}

fn scale(x: f64, y: f64, z: f64) -> M4 {
    let mut m = IDENTITY;
    m[0][0] = x;
    m[1][1] = y;
    m[2][2] = z;
    m
}

/// A rotation by `a` radians about the axis (x, y, z) (css-transforms-2
/// §13, rotate3d()).
fn rotate(x: f64, y: f64, z: f64, a: f64) -> M4 {
    let len = (x * x + y * y + z * z).sqrt();
    if len == 0.0 {
        return IDENTITY;
    }
    let (x, y, z) = (x / len, y / len, z / len);
    let s = (a / 2.0).sin();
    let sc = s * (a / 2.0).cos();
    let sq = s * s;
    [
        [
            1.0 - 2.0 * (y * y + z * z) * sq,
            2.0 * (x * y * sq + z * sc),
            2.0 * (x * z * sq - y * sc),
            0.0,
        ],
        [
            2.0 * (x * y * sq - z * sc),
            1.0 - 2.0 * (x * x + z * z) * sq,
            2.0 * (y * z * sq + x * sc),
            0.0,
        ],
        [
            2.0 * (x * z * sq + y * sc),
            2.0 * (y * z * sq - x * sc),
            1.0 - 2.0 * (x * x + y * y) * sq,
            0.0,
        ],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn skew(ax: f64, ay: f64) -> M4 {
    let mut m = IDENTITY;
    m[1][0] = ax.tan();
    m[0][1] = ay.tan();
    m
}

/// The matrix of one transform function with percentages of `size`
/// (the reference box: width, height).
fn function(name: &str, args: &[Value], size: (f64, f64)) -> Option<M4> {
    let args: Vec<&Value> = args.iter().filter(|a| **a != Value::Comma).collect();
    let n = |i: usize| args.get(i).copied();
    let lx = |i: usize| n(i).map_or(Some(0.0), |v| length(v, size.0));
    let ly = |i: usize| n(i).map_or(Some(0.0), |v| length(v, size.1));
    let lz = |i: usize| n(i).map_or(Some(0.0), |v| length(v, 0.0));
    let s = |i: usize| scalar(n(i)?);
    Some(match name.to_ascii_lowercase().as_str() {
        "matrix" if args.len() == 6 => {
            let v: Vec<f64> = args.iter().map(|a| scalar(a)).collect::<Option<_>>()?;
            let mut m = IDENTITY;
            m[0][0] = v[0];
            m[0][1] = v[1];
            m[1][0] = v[2];
            m[1][1] = v[3];
            m[3][0] = v[4];
            m[3][1] = v[5];
            m
        }
        "matrix3d" if args.len() == 16 => {
            let v: Vec<f64> = args.iter().map(|a| scalar(a)).collect::<Option<_>>()?;
            let mut m = [[0.0; 4]; 4];
            for (i, x) in v.into_iter().enumerate() {
                m[i / 4][i % 4] = x;
            }
            m
        }
        "translate" => translate(lx(0)?, ly(1)?, 0.0),
        "translatex" => translate(lx(0)?, 0.0, 0.0),
        "translatey" => translate(0.0, ly(0)?, 0.0),
        "translatez" => translate(0.0, 0.0, lz(0)?),
        "translate3d" => translate(lx(0)?, ly(1)?, lz(2)?),
        "scale" => {
            let x = s(0)?;
            scale(x, n(1).map_or(Some(x), scalar)?, 1.0)
        }
        "scalex" => scale(s(0)?, 1.0, 1.0),
        "scaley" => scale(1.0, s(0)?, 1.0),
        "scalez" => scale(1.0, 1.0, s(0)?),
        "scale3d" => scale(s(0)?, s(1)?, s(2)?),
        "rotate" | "rotatez" => rotate(0.0, 0.0, 1.0, angle(n(0)?)?),
        "rotatex" => rotate(1.0, 0.0, 0.0, angle(n(0)?)?),
        "rotatey" => rotate(0.0, 1.0, 0.0, angle(n(0)?)?),
        "rotate3d" => rotate(s(0)?, s(1)?, s(2)?, angle(n(3)?)?),
        "skew" => skew(angle(n(0)?)?, n(1).map_or(Some(0.0), angle)?),
        "skewx" => skew(angle(n(0)?)?, 0.0),
        "skewy" => skew(0.0, angle(n(0)?)?),
        "perspective" => {
            let mut m = IDENTITY;
            match n(0) {
                Some(Value::Keyword(k)) if k == "none" => {}
                Some(v) => {
                    let d = length(v, 0.0)?.max(1.0);
                    m[2][3] = -1.0 / d;
                }
                None => return None,
            }
            m
        }
        _ => return None,
    })
}

/// The resolved `transform` of computed `values` on a box of `size`:
/// `none`, `matrix(…)` or `matrix3d(…)`; `None` if a function does not
/// resolve.
pub fn resolved(values: &[Value], size: (f64, f64)) -> Option<String> {
    if matches!(values, [Value::Keyword(k)] if k == "none") {
        return Some("none".to_string());
    }
    let mut m = IDENTITY;
    for v in values {
        let Value::Function(name, args) = v else {
            return None;
        };
        m = mul(&m, &function(name, args, size)?);
    }
    // Rounding noise of the trigonometry (sin π) is 0.
    let fmt = |v: f64| number(if v.abs() < 1e-12 { 0.0 } else { v });
    let flat = m[2][0] == 0.0
        && m[2][1] == 0.0
        && m[0][2] == 0.0
        && m[1][2] == 0.0
        && m[2][2] == 1.0
        && m[3][2] == 0.0
        && m[2][3] == 0.0
        && m[0][3] == 0.0
        && m[1][3] == 0.0
        && m[3][3] == 1.0;
    Some(if flat {
        let v = [m[0][0], m[0][1], m[1][0], m[1][1], m[3][0], m[3][1]];
        format!(
            "matrix({})",
            v.iter().map(|x| fmt(*x)).collect::<Vec<_>>().join(", ")
        )
    } else {
        let v: Vec<String> = m.iter().flatten().map(|x| fmt(*x)).collect();
        format!("matrix3d({})", v.join(", "))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::css::style::compute_tokens;
    use crate::css::tokenizer::tokenize;
    use crate::css::values::compute::Context;

    fn of(text: &str, size: (f64, f64)) -> String {
        let v = compute_tokens("transform", &tokenize(text), &Context::default()).unwrap();
        resolved(v.values.as_deref().unwrap(), size).unwrap()
    }

    #[test]
    fn functions_multiply_into_one_matrix() {
        assert_eq!(of("none", (0.0, 0.0)), "none");
        assert_eq!(of("scale(2)", (0.0, 0.0)), "matrix(2, 0, 0, 2, 0, 0)");
        assert_eq!(
            of("translate(50%, 10px) scale(2, 3)", (100.0, 40.0)),
            "matrix(2, 0, 0, 3, 50, 10)"
        );
        assert_eq!(
            of("rotate(180deg) scaleX(0)", (0.0, 0.0)),
            "matrix(0, 0, 0, -1, 0, 0)"
        );
        assert_eq!(
            of("translateZ(5px)", (0.0, 0.0)),
            "matrix3d(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 5, 1)"
        );
    }
}
