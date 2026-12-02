//! CSS Animations 1 and CSS Transitions 1 over computed styles: the
//! `@keyframes` rules of the author sheets, the animations of
//! `animation-name` with their duration, delay, easing, iteration count,
//! direction, fill mode and play state, and the transitions that start
//! when a property of `transition-property` changes between two style
//! recalculations. Values interpolate by type over the components of
//! their computed values (numbers, lengths, percentages, colors,
//! functions, comma-separated lists, shadows); the interpolated text is
//! computed again with the property's grammar, so it ends in the same
//! canonical form as a declared value. A value pair that does not
//! interpolate is discrete: it flips at the middle of an animation, and
//! a transition only starts for it with `transition-behavior:
//! allow-discrete`.
//!
//! Animation time comes from the clock the user agent installs
//! ([`set_clock`]): the time of the last rendering update, which stands
//! still while a task runs. Styles are recalculated when the document changes,
//! not on every frame, so a running animation only advances on screen
//! when something else changes (LIMITATIONS.md). There are no animation
//! events and no Web Animations API.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use super::declaration::{DeclContext, DeclarationBlock};
use super::parser::{self, BlockItem, ComponentValue, RawAtRule, RawRule};
use super::properties::{self, PROPERTIES};
use super::style::{CValue, ComputedStyle};
use super::tokenizer::{Token, tokenize};
use super::values::color::{self, Absolute, Color, HueMethod, Space};
use super::values::{Value, number, serialize_list};
use crate::dom::{Document, NodeId};

// ----- @keyframes ------------------------------------------------------------------------

/// One keyframe rule: its offsets in [0, 1] and its declarations.
#[derive(Debug)]
pub struct Keyframe {
    pub offsets: Vec<f64>,
    pub block: DeclarationBlock,
}

/// A `@keyframes` rule.
#[derive(Debug)]
pub struct Keyframes {
    pub name: String,
    pub frames: Vec<Keyframe>,
}

/// The keyframe selector list of a keyframe rule (`from`, `to`,
/// percentages); `None` if one of them is invalid.
fn offsets(prelude: &[ComponentValue]) -> Option<Vec<f64>> {
    let mut out = Vec::new();
    for part in parser::to_tokens(prelude).split(|t| *t == Token::Comma) {
        let significant: Vec<&Token> = part.iter().filter(|t| **t != Token::Whitespace).collect();
        let o = match significant.as_slice() {
            [Token::Ident(k)] if k.eq_ignore_ascii_case("from") => 0.0,
            [Token::Ident(k)] if k.eq_ignore_ascii_case("to") => 1.0,
            [Token::Percentage(p)] if (0.0..=100.0).contains(&p.value) => p.value / 100.0,
            _ => return None,
        };
        out.push(o);
    }
    (!out.is_empty()).then_some(out)
}

/// Parses `@keyframes name { … }`; `None` for an invalid name.
pub fn parse_keyframes(a: &RawAtRule) -> Option<Keyframes> {
    let name = a.name.to_ascii_lowercase();
    if name != "keyframes" && name != "-webkit-keyframes" {
        return None;
    }
    let prelude = parser::to_tokens(parser::trim(&a.prelude));
    let name = match prelude.as_slice() {
        [Token::Ident(n)] => {
            let lower = n.to_ascii_lowercase();
            if lower == "none" || lower == "default" || properties::is_css_wide_keyword(&lower) {
                return None;
            }
            n.clone()
        }
        [Token::String(s)] => s.clone(),
        _ => return None,
    };
    let mut frames = Vec::new();
    for item in a.block.as_deref().unwrap_or_default() {
        let BlockItem::Rule(RawRule::Qualified(q)) = item else {
            continue;
        };
        let Some(offsets) = offsets(&q.prelude) else {
            continue;
        };
        let mut block = DeclarationBlock::new(DeclContext::Style);
        for d in parser::declarations_of(&q.block) {
            // `!important` declarations of a keyframe are ignored.
            if !d.important {
                block.push_raw(&d.name, &parser::to_tokens(&d.value), false);
            }
        }
        frames.push(Keyframe { offsets, block });
    }
    Some(Keyframes { name, frames })
}

// ----- the clock -------------------------------------------------------------------------

thread_local! {
    static CLOCK: Cell<Option<fn() -> f64>> = const { Cell::new(None) };
}

/// Installs the clock of animation time, in milliseconds.
pub fn set_clock(clock: fn() -> f64) {
    CLOCK.with(|c| c.set(Some(clock)));
}

fn now() -> f64 {
    CLOCK.with(|c| c.get()).map_or(0.0, |f| f())
}

// ----- easing ----------------------------------------------------------------------------

/// An easing function (css-easing-2).
#[derive(Clone, Debug, PartialEq)]
pub enum Easing {
    Linear,
    CubicBezier(f64, f64, f64, f64),
    /// Steps: count and whether the jump happens at the start, at the
    /// end, at both or at neither (`jump-*`).
    Steps(u32, bool, bool),
}

impl Easing {
    fn from_values(v: &[Value]) -> Easing {
        match v {
            [Value::Keyword(k)] => match k.as_str() {
                "ease" => Easing::CubicBezier(0.25, 0.1, 0.25, 1.0),
                "ease-in" => Easing::CubicBezier(0.42, 0.0, 1.0, 1.0),
                "ease-out" => Easing::CubicBezier(0.0, 0.0, 0.58, 1.0),
                "ease-in-out" => Easing::CubicBezier(0.42, 0.0, 0.58, 1.0),
                "step-start" => Easing::Steps(1, true, false),
                "step-end" => Easing::Steps(1, false, true),
                _ => Easing::Linear,
            },
            [Value::Function(f, args)] if f == "cubic-bezier" => {
                let n: Vec<f64> = args.iter().filter_map(numeric).collect();
                match n.as_slice() {
                    [a, b, c, d] => Easing::CubicBezier(*a, *b, *c, *d),
                    _ => Easing::Linear,
                }
            }
            [Value::Function(f, args)] if f == "steps" => {
                let n = args.iter().find_map(numeric).unwrap_or(1.0).max(1.0) as u32;
                let pos = args.iter().find_map(|a| match a {
                    Value::Keyword(k) => Some(k.as_str()),
                    _ => None,
                });
                let (start, end) = match pos {
                    Some("start" | "jump-start") => (true, false),
                    Some("jump-both") => (true, true),
                    Some("jump-none") => (false, false),
                    _ => (false, true),
                };
                Easing::Steps(n, start, end)
            }
            _ => Easing::Linear,
        }
    }

    /// The output progress for input progress `x`; `before` is the
    /// before flag of step easing functions.
    pub fn apply(&self, x: f64, before: bool) -> f64 {
        match *self {
            Easing::Linear => x,
            Easing::CubicBezier(x1, y1, x2, y2) => cubic_bezier(x1, y1, x2, y2, x),
            Easing::Steps(n, start, end) => {
                let n = f64::from(n);
                let mut step = (x * n).floor();
                if start {
                    step += 1.0;
                }
                if before && (x * n).fract() == 0.0 && x >= 0.0 {
                    step -= 1.0;
                }
                if x >= 0.0 && step < 0.0 {
                    step = 0.0;
                }
                let jumps = match (start, end) {
                    (true, true) => n + 1.0,
                    (false, false) => n - 1.0,
                    _ => n,
                };
                if x <= 1.0 && step > jumps {
                    step = jumps;
                }
                if jumps <= 0.0 { x } else { step / jumps }
            }
        }
    }
}

fn numeric(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) | Value::Integer(n) => Some(*n),
        _ => None,
    }
}

/// `cubic-bezier(x1, y1, x2, y2)` at `x`; outside [0, 1] it continues
/// along the tangent at the end point (css-easing-2 §3.3).
fn cubic_bezier(x1: f64, y1: f64, x2: f64, y2: f64, x: f64) -> f64 {
    let bez = |a: f64, b: f64, t: f64| {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    };
    if x < 0.0 {
        let slope = if x1 > 0.0 {
            y1 / x1
        } else if y1 == 0.0 && x2 > 0.0 {
            y2 / x2
        } else {
            0.0
        };
        return slope * x;
    }
    if x > 1.0 {
        let slope = if x2 < 1.0 {
            (y2 - 1.0) / (x2 - 1.0)
        } else if y2 == 1.0 && x1 < 1.0 {
            (y1 - 1.0) / (x1 - 1.0)
        } else {
            0.0
        };
        return 1.0 + slope * (x - 1.0);
    }
    // Solve bez(x1, x2, t) = x by bisection, then evaluate y.
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    let mut t = x;
    for _ in 0..60 {
        let v = bez(x1, x2, t);
        if (v - x).abs() < 1e-12 {
            break;
        }
        if v < x {
            lo = t;
        } else {
            hi = t;
        }
        t = (lo + hi) / 2.0;
    }
    bez(y1, y2, t)
}

// ----- interpolation ---------------------------------------------------------------------

/// Properties that are not animatable (css-animations-1 §3: their
/// keyframe values are ignored; transitions never start for them).
fn not_animatable(name: &str) -> bool {
    name.starts_with("animation")
        || name.starts_with("transition")
        || matches!(
            name,
            "direction" | "unicode-bidi" | "will-change" | "writing-mode" | "text-orientation"
        )
}

fn split_commas(v: &[Value]) -> Vec<&[Value]> {
    v.split(|x| *x == Value::Comma).collect()
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// The neutral layer of the same shape as `layer`: numbers at 0 and
/// colors transparent (the padding of shadow lists).
fn zero_layer(layer: &[Value]) -> Vec<Value> {
    layer
        .iter()
        .map(|v| match v {
            Value::Number(_) => Value::Number(0.0),
            Value::Dimension(_, u) => Value::Dimension(0.0, u.clone()),
            Value::Percentage(_) => Value::Percentage(0.0),
            Value::Color(_) => {
                Value::Color(Box::new(Color::Absolute(Absolute::rgb8(0, 0, 0, 0.0))))
            }
            other => other.clone(),
        })
        .collect()
}

fn absolute(c: &Color, current: Absolute) -> Option<Absolute> {
    match c {
        Color::Absolute(a) => Some(*a),
        c => c.resolve(current, false),
    }
}

/// A computed length-percentage as (pixels, percentage, has a
/// percentage): a length, a percentage, or a calc() sum of one of each.
fn length_percentage(v: &Value) -> Option<(f64, f64, bool)> {
    use super::values::calc::Node;
    let leaf = |n: &Node| match n {
        Node::Dimension(x, u) if u == "px" => Some((*x, 0.0, false)),
        Node::Percentage(p) => Some((0.0, *p, true)),
        _ => None,
    };
    match v {
        Value::Dimension(x, u) if u == "px" => Some((*x, 0.0, false)),
        Value::Percentage(p) => Some((0.0, *p, true)),
        Value::Math(m) => match &m.root {
            Node::Sum(terms) => terms.iter().try_fold((0.0, 0.0, false), |acc, n| {
                let (x, p, h) = leaf(n)?;
                Some((acc.0 + x, acc.1 + p, acc.2 || h))
            }),
            n => leaf(n),
        },
        _ => None,
    }
}

/// Interpolates one component; `None` if the pair is discrete.
fn interpolate_value(a: &Value, b: &Value, t: f64, current: Absolute) -> Option<Value> {
    if a == b {
        return Some(a.clone());
    }
    let calc = |a: &Value, b: &Value| {
        let text = format!(
            "calc(({}) * {} + ({}) * {})",
            a.to_css(),
            number(1.0 - t),
            b.to_css(),
            number(t)
        );
        Value::Raw(tokenize(&text))
    };
    Some(match (a, b) {
        (Value::Number(x), Value::Number(y)) => Value::Number(lerp(*x, *y, t)),
        (Value::Integer(x), Value::Integer(y)) => Value::Integer(lerp(*x, *y, t).round()),
        (Value::Percentage(x), Value::Percentage(y)) => Value::Percentage(lerp(*x, *y, t)),
        (Value::Dimension(x, u), Value::Dimension(y, v)) if u == v => {
            Value::Dimension(lerp(*x, *y, t), u.clone())
        }
        // Flexible lengths only interpolate with each other.
        (Value::Dimension(_, u), _) | (_, Value::Dimension(_, u)) if u == "fr" => return None,
        // A length and a percentage (or a sum of both): a percentage with
        // a length term that is left out when it is 0.
        _ if length_percentage(a)
            .zip(length_percentage(b))
            .is_some_and(|(x, y)| x.2 || y.2) =>
        {
            let ((ax, ap, _), (bx, bp, _)) = length_percentage(a).zip(length_percentage(b))?;
            let (px, pct) = (lerp(ax, bx, t), lerp(ap, bp, t));
            if px == 0.0 {
                Value::Percentage(pct)
            } else {
                let text = format!("calc({}% + {}px)", number(pct), number(px));
                Value::Raw(tokenize(&text))
            }
        }
        (
            Value::Dimension(..) | Value::Percentage(_) | Value::Math(_),
            Value::Dimension(..) | Value::Percentage(_) | Value::Math(_),
        ) => calc(a, b),
        (Value::Color(x), Value::Color(y)) => {
            let x = absolute(x, current)?;
            let y = absolute(y, current)?;
            let legacy = x.legacy && y.legacy;
            let space = if legacy { Space::Srgb } else { Space::Oklab };
            let mut c = color::interpolate(space, HueMethod::Shorter, &x, &y, t);
            c.legacy = legacy;
            // Extrapolation: the alpha is clamped before the components
            // are divided by it (premultiplied interpolation).
            let raw = lerp(x.alpha.unwrap_or(1.0), y.alpha.unwrap_or(1.0), t);
            let alpha = raw.clamp(0.0, 1.0);
            if raw != alpha {
                let scale = if raw == 0.0 { 1.0 } else { raw };
                let hue = space.hue_index();
                for (i, v) in c.c.iter_mut().enumerate() {
                    if Some(i) != hue {
                        if let Some(v) = v {
                            *v = if alpha == 0.0 {
                                0.0
                            } else {
                                *v * scale / alpha
                            };
                        }
                    }
                }
                c.alpha = Some(alpha);
            }
            Value::Color(Box::new(Color::Absolute(c)))
        }
        (Value::Function(f, xs), Value::Function(g, ys)) if f == g && xs.len() == ys.len() => {
            let args = xs
                .iter()
                .zip(ys)
                .map(|(x, y)| interpolate_value(x, y, t, current))
                .collect::<Option<Vec<_>>>()?;
            Value::Function(f.clone(), args)
        }
        _ => return None,
    })
}

fn interpolate_list(a: &[Value], b: &[Value], t: f64, current: Absolute) -> Option<Vec<Value>> {
    if a.len() != b.len() {
        return None;
    }
    a.iter()
        .zip(b)
        .map(|(x, y)| interpolate_value(x, y, t, current))
        .collect()
}

/// A track list (css-grid-2 §7.2.5): lists with the same number of
/// tracks interpolate track by track, a component that does not
/// interpolate flips at the middle; `repeat()` with different counts
/// makes the whole pair discrete.
fn interpolate_tracks(a: &[Value], b: &[Value], t: f64, current: Absolute) -> Option<Vec<Value>> {
    // Tracks with the line names before each one, and the last names.
    fn split(v: &[Value]) -> (Vec<(Option<&Value>, &Value)>, Option<&Value>) {
        let mut tracks = Vec::new();
        let mut names = None;
        for x in v {
            if matches!(x, Value::Block(_)) {
                names = Some(x);
            } else {
                tracks.push((names.take(), x));
            }
        }
        (tracks, names)
    }
    let (ta, na) = split(a);
    let (tb, nb) = split(b);
    if ta.len() != tb.len() {
        return None;
    }
    let flip = |x: &Value, y: &Value| if t < 0.5 { x.clone() } else { y.clone() };
    let names =
        |x: Option<&Value>, y: Option<&Value>| if t < 0.5 { x.cloned() } else { y.cloned() };
    let mut out = Vec::new();
    for ((xn, x), (yn, y)) in ta.into_iter().zip(tb) {
        out.extend(names(xn, yn));
        out.push(match (x, y) {
            (Value::Function(f, _), y) | (y, Value::Function(f, _))
                if f == "repeat" && !matches!(y, Value::Function(g, _) if g == "repeat") =>
            {
                // A repetition against a single track: the lists differ
                // in structure, so the pair is discrete.
                return None;
            }
            (Value::Function(f, xs), Value::Function(g, ys)) if f == "repeat" && g == "repeat" => {
                // Different counts, and automatic repetitions, are discrete.
                if xs.first() != ys.first() || matches!(xs.first(), Some(Value::Keyword(_))) {
                    return None;
                }
                Value::Function(f.clone(), interpolate_tracks(xs, ys, t, current)?)
            }
            (Value::Function(f, xs), Value::Function(g, ys)) if f == g && xs.len() == ys.len() => {
                let args = xs
                    .iter()
                    .zip(ys)
                    .map(|(p, q)| interpolate_value(p, q, t, current).unwrap_or_else(|| flip(p, q)))
                    .collect();
                Value::Function(f.clone(), args)
            }
            (Value::Keyword(k), _) | (_, Value::Keyword(k)) if k == "subgrid" || k == "none" => {
                if x != y {
                    return None;
                }
                x.clone()
            }
            _ => interpolate_value(x, y, t, current).unwrap_or_else(|| flip(x, y)),
        });
    }
    out.extend(names(na, nb));
    Some(out)
}

fn is_shadow(name: &str) -> bool {
    name == "box-shadow" || name == "text-shadow"
}

/// The interpolated values of `name` between `a` and `b`, as component
/// values; `None` if the pair is discrete.
fn interpolate_values(
    name: &str,
    a: &[Value],
    b: &[Value],
    t: f64,
    current: Absolute,
) -> Option<Vec<Value>> {
    if name == "visibility" {
        let vis = |v: &[Value]| matches!(v, [Value::Keyword(k)] if k == "visible");
        if vis(a) || vis(b) {
            return Some(if t <= 0.0 {
                a.to_vec()
            } else if t >= 1.0 {
                b.to_vec()
            } else {
                vec![Value::Keyword("visible".to_string())]
            });
        }
        return None;
    }
    let none = |v: &[Value]| matches!(v, [Value::Keyword(k)] if k == "none");
    if is_shadow(name) {
        let mut la: Vec<Vec<Value>> = if none(a) {
            Vec::new()
        } else {
            split_commas(a).into_iter().map(<[Value]>::to_vec).collect()
        };
        let mut lb: Vec<Vec<Value>> = if none(b) {
            Vec::new()
        } else {
            split_commas(b).into_iter().map(<[Value]>::to_vec).collect()
        };
        while la.len() < lb.len() {
            la.push(zero_layer(&lb[la.len()]));
        }
        while lb.len() < la.len() {
            lb.push(zero_layer(&la[lb.len()]));
        }
        if la.is_empty() {
            return Some(vec![Value::Keyword("none".to_string())]);
        }
        let mut out = Vec::new();
        for (x, y) in la.iter().zip(&lb) {
            if !out.is_empty() {
                out.push(Value::Comma);
            }
            out.extend(interpolate_list(x, y, t, current)?);
        }
        return Some(out);
    }
    if name.starts_with("grid-template-") {
        return interpolate_tracks(a, b, t, current);
    }
    let la = split_commas(a);
    let lb = split_commas(b);
    if la.len() == lb.len() {
        return interpolate_list(a, b, t, current);
    }
    // Lists of different lengths repeat to their least common multiple.
    let gcd = |mut x: usize, mut y: usize| {
        while y != 0 {
            (x, y) = (y, x % y);
        }
        x
    };
    let n = la.len() * lb.len() / gcd(la.len(), lb.len());
    let mut out = Vec::new();
    for i in 0..n {
        if !out.is_empty() {
            out.push(Value::Comma);
        }
        out.extend(interpolate_list(
            la[i % la.len()],
            lb[i % lb.len()],
            t,
            current,
        )?);
    }
    Some(out)
}

/// Wraps every dimension, percentage and number in `calc()`, so that a
/// value outside the property's range is clamped instead of rejected.
fn with_calc(values: &[Value]) -> Vec<Value> {
    values
        .iter()
        .map(|v| match v {
            Value::Dimension(..) | Value::Percentage(_) | Value::Number(_) => {
                Value::Raw(tokenize(&format!("calc({})", v.to_css())))
            }
            Value::Function(f, args) => Value::Function(f.clone(), with_calc(args)),
            other => other.clone(),
        })
        .collect()
}

/// The computed value of `name` at progress `t` between `a` and `b`;
/// `None` if the pair is discrete.
pub fn interpolate(
    name: &str,
    a: &CValue,
    b: &CValue,
    t: f64,
    style: &ComputedStyle,
) -> Option<CValue> {
    if a.text == b.text {
        return Some(a.clone());
    }
    let (Some(va_orig), Some(vb_orig)) = (&a.values, &b.values) else {
        return None;
    };
    let (va, vb) = (va_orig, vb_orig);
    if name == "aspect-ratio" {
        return interpolate_ratio(va, vb, t, style);
    }
    let (va, vb) = (as_animated(name, va), as_animated(name, vb));
    // A keyword stands for its value only between the end points.
    let keywords = matches!(name, "letter-spacing" | "word-spacing" | "font-style")
        && (&va != va_orig || &vb != vb_orig);
    let (va, vb) = if is_sides(name) {
        (four_sides(&va), four_sides(&vb))
    } else {
        (va, vb)
    };
    let values = interpolate_values(name, &va, &vb, t, style.color)?;
    let values = if is_sides(name) {
        short_sides(values)
    } else {
        values
    };
    // The end points are the values themselves, unless they interpolate
    // as a different type (a calc() mix, a padded or repeated list).
    if keywords && t == 0.0 {
        return Some(a.clone());
    }
    if keywords && t == 1.0 {
        return Some(b.clone());
    }
    let ctx = super::style::context_of(style);
    let text = serialize_list(&values);
    super::style::compute_text(name, &text, &ctx)
        .or_else(|| super::style::compute_text(name, &serialize_list(&with_calc(&values)), &ctx))
}

/// The value that interpolates in place of a keyword: `normal` is 0 for
/// `letter-spacing` and `word-spacing` and `oblique 0deg` for
/// `font-style` (css-fonts-4 §3.3).
fn as_animated(name: &str, v: &[Value]) -> Vec<Value> {
    match (name, v) {
        ("letter-spacing" | "word-spacing", [Value::Keyword(k)]) if k == "normal" => {
            vec![Value::Dimension(0.0, "px".to_string())]
        }
        ("font-style", [Value::Keyword(k)]) if k == "normal" => vec![
            Value::Keyword("oblique".to_string()),
            Value::Dimension(0.0, "deg".to_string()),
        ],
        ("font-style", [Value::Keyword(k)]) if k == "oblique" => vec![
            Value::Keyword("oblique".to_string()),
            Value::Dimension(14.0, "deg".to_string()),
        ],
        // A corner radius of one value is the same in both axes.
        (n, [x]) if n.starts_with("border-") && n.ends_with("-radius") => {
            vec![x.clone(), x.clone()]
        }
        ("background-position-x" | "background-position-y", _) => split_commas(v)
            .into_iter()
            .enumerate()
            .flat_map(|(i, layer)| {
                let mut out = if i > 0 {
                    vec![Value::Comma]
                } else {
                    Vec::new()
                };
                out.extend(position_offset(layer));
                out
            })
            .collect(),
        _ => v.to_vec(),
    }
}

/// A `background-position-x` or `-y` layer as a length-percentage:
/// `left` and `top` are 0%, `center` 50%, `right` and `bottom` 100%, and
/// an offset from the far edge subtracts from 100%.
fn position_offset(layer: &[Value]) -> Vec<Value> {
    let edge = |k: &str| match k {
        "left" | "top" => Some(0.0),
        "center" => Some(50.0),
        "right" | "bottom" => Some(100.0),
        _ => None,
    };
    match layer {
        [Value::Keyword(k)] => match edge(k) {
            Some(p) => vec![Value::Percentage(p)],
            None => layer.to_vec(),
        },
        [Value::Keyword(k), off] => match k.as_str() {
            "left" | "top" => vec![off.clone()],
            "right" | "bottom" => vec![Value::Raw(tokenize(&format!(
                "calc(100% - {})",
                off.to_css()
            )))],
            _ => layer.to_vec(),
        },
        _ => layer.to_vec(),
    }
}

/// `aspect-ratio`: ratios interpolate on a logarithmic scale and serialize
/// as `r / 1`; `auto` must match on both sides (css-sizing-4 §2.1).
fn interpolate_ratio(a: &[Value], b: &[Value], t: f64, style: &ComputedStyle) -> Option<CValue> {
    fn split(v: &[Value]) -> Option<(bool, Option<f64>)> {
        let auto = v
            .iter()
            .any(|x| matches!(x, Value::Keyword(k) if k == "auto"));
        let nums: Vec<f64> = v.iter().filter_map(numeric).collect();
        let ratio = match nums.as_slice() {
            [] => None,
            [r] => Some(*r),
            [w, h] => Some(w / h),
            _ => return None,
        };
        Some((auto, ratio))
    }
    let (auto_a, ra) = split(a)?;
    let (auto_b, rb) = split(b)?;
    let (ra, rb) = (ra?, rb?);
    if auto_a != auto_b || ra <= 0.0 || rb <= 0.0 || !ra.is_finite() || !rb.is_finite() {
        return None;
    }
    let r = (ra.ln() + (rb.ln() - ra.ln()) * t).exp();
    let text = format!("{}{} / 1", if auto_a { "auto " } else { "" }, number(r));
    super::style::compute_text("aspect-ratio", &text, &super::style::context_of(style))
}

/// Properties of one to four values for the four sides.
fn is_sides(name: &str) -> bool {
    matches!(
        name,
        "border-image-width" | "border-image-slice" | "border-image-outset"
    )
}

/// The values of a sides property as four sides (and `fill`).
fn four_sides(v: &[Value]) -> Vec<Value> {
    let (sides, rest): (Vec<Value>, Vec<Value>) = v.iter().cloned().partition(|x| !is_fill(x));
    let get = |i: usize| sides.get(i).cloned();
    let t = get(0);
    let r = get(1).or_else(|| t.clone());
    let b = get(2).or_else(|| t.clone());
    let l = get(3).or_else(|| r.clone());
    let mut out: Vec<Value> = [t, r, b, l].into_iter().flatten().collect();
    out.extend(rest);
    out
}

/// The `fill` of `border-image-slice` (`auto` is a side value).
fn is_fill(v: &Value) -> bool {
    matches!(v, Value::Keyword(k) if k == "fill")
}

/// The shortest form of four sides.
fn short_sides(v: Vec<Value>) -> Vec<Value> {
    let (mut sides, rest): (Vec<Value>, Vec<Value>) = v.into_iter().partition(|x| !is_fill(x));
    if sides.len() == 4 {
        if sides[3] == sides[1] {
            sides.pop();
            if sides[2] == sides[0] {
                sides.pop();
                if sides[1] == sides[0] {
                    sides.pop();
                }
            }
        }
    }
    sides.extend(rest);
    sides
}

/// The sum of two components (css-values-4 §3.6, addition); `None` if
/// they do not add.
fn add_value(a: &Value, b: &Value) -> Option<Value> {
    Some(match (a, b) {
        (Value::Number(x), Value::Number(y)) => Value::Number(x + y),
        (Value::Integer(x), Value::Integer(y)) => Value::Integer(x + y),
        (Value::Percentage(x), Value::Percentage(y)) => Value::Percentage(x + y),
        (Value::Dimension(x, u), Value::Dimension(y, v)) if u == v => {
            Value::Dimension(x + y, u.clone())
        }
        (Value::Dimension(_, u), _) | (_, Value::Dimension(_, u)) if u == "fr" => return None,
        (
            Value::Dimension(..) | Value::Percentage(_) | Value::Math(_),
            Value::Dimension(..) | Value::Percentage(_) | Value::Math(_),
        ) => Value::Raw(tokenize(&format!("calc({} + {})", a.to_css(), b.to_css()))),
        (Value::Function(f, xs), Value::Function(g, ys)) if f == g && xs.len() == ys.len() => {
            let args = xs
                .iter()
                .zip(ys)
                .map(|(x, y)| {
                    if x == y && !numeric_like(x) {
                        Some(x.clone())
                    } else {
                        add_value(x, y)
                    }
                })
                .collect::<Option<Vec<_>>>()?;
            Value::Function(f.clone(), args)
        }
        _ if a == b && !numeric_like(a) => a.clone(),
        _ => return None,
    })
}

fn numeric_like(v: &Value) -> bool {
    matches!(
        v,
        Value::Number(_)
            | Value::Integer(_)
            | Value::Percentage(_)
            | Value::Dimension(..)
            | Value::Math(_)
            | Value::Color(_)
    )
}

/// The sum of two track lists (css-grid-2 §7.2.5): track by track, a
/// track that does not add keeps the keyframe's, `repeat()`s with the
/// same count add their tracks, and the line names are the keyframe's;
/// `None` if the lists have different numbers of tracks.
fn add_tracks(u: &[Value], v: &[Value]) -> Option<Vec<Value>> {
    let tracks = |x: &[Value]| -> Vec<Value> {
        x.iter()
            .filter(|t| !matches!(t, Value::Block(_)))
            .cloned()
            .collect()
    };
    let ut = tracks(u);
    if ut.len() != tracks(v).len() {
        return None;
    }
    let mut ut = ut.into_iter();
    let mut out = Vec::with_capacity(v.len());
    for t in v {
        if matches!(t, Value::Block(_)) {
            out.push(t.clone());
            continue;
        }
        let a = ut.next()?;
        out.push(match (&a, t) {
            (Value::Function(f, xs), Value::Function(g, ys)) if f == "repeat" && g == "repeat" => {
                let split = |z: &[Value]| {
                    let i = z.iter().position(|c| *c == Value::Comma)?;
                    Some((z[..i].to_vec(), z[i + 1..].to_vec()))
                };
                let ((xc, xt), (yc, yt)) = (split(xs)?, split(ys)?);
                if xc != yc {
                    return None;
                }
                let mut args = yc;
                args.push(Value::Comma);
                args.extend(add_tracks(&xt, &yt)?);
                Value::Function(g.clone(), args)
            }
            (Value::Function(f, _), _) | (_, Value::Function(f, _)) if f == "repeat" => {
                return None;
            }
            // So does each part of a `minmax()`.
            (Value::Function(f, xs), Value::Function(g, ys)) if f == g && xs.len() == ys.len() => {
                Value::Function(
                    g.clone(),
                    xs.iter()
                        .zip(ys)
                        .map(|(x, y)| add_value(x, y).unwrap_or_else(|| y.clone()))
                        .collect(),
                )
            }
            _ => add_value(&a, t).unwrap_or_else(|| t.clone()),
        });
    }
    Some(out)
}

/// A keyframe value composited onto the underlying value with `add` or
/// (if `accumulate`) `accumulate` (web-animations-1 §5.4.4); `None` if
/// the pair does not add, which replaces.
fn compose(
    name: &str,
    underlying: &CValue,
    value: &CValue,
    accumulate: bool,
    style: &ComputedStyle,
) -> Option<CValue> {
    let (Some(u), Some(v)) = (&underlying.values, &value.values) else {
        return None;
    };
    let none = |x: &[Value]| matches!(x, [Value::Keyword(k)] if k == "none");
    let values =
        if is_shadow(name) && (!accumulate || split_commas(u).len() != split_commas(v).len()) {
            // Shadow lists add by concatenation.
            match (none(u), none(v)) {
                (true, _) => v.clone(),
                (_, true) => u.clone(),
                _ => {
                    let mut out = u.clone();
                    out.push(Value::Comma);
                    out.extend(v.iter().cloned());
                    out
                }
            }
        } else if name.starts_with("grid-template-") {
            add_tracks(u, v)?
        } else {
            let (u, v) = if is_sides(name) {
                (four_sides(u), four_sides(v))
            } else {
                (u.clone(), v.clone())
            };
            if u.len() != v.len() {
                return None;
            }
            let sum: Vec<Value> = u
                .iter()
                .zip(&v)
                .map(|(a, b)| add_value(a, b))
                .collect::<Option<Vec<_>>>()?;
            if is_sides(name) {
                short_sides(sum)
            } else {
                sum
            }
        };
    let ctx = super::style::context_of(style);
    super::style::compute_text(name, &serialize_list(&values), &ctx)
        .or_else(|| super::style::compute_text(name, &serialize_list(&with_calc(&values)), &ctx))
}

/// [`interpolate`], or the discrete flip at the middle.
fn interpolate_or_flip(
    name: &str,
    a: &CValue,
    b: &CValue,
    t: f64,
    style: &ComputedStyle,
) -> CValue {
    interpolate(name, a, b, t, style).unwrap_or_else(|| if t < 0.5 { a.clone() } else { b.clone() })
}

// ----- the per-document state ------------------------------------------------------------

/// A running transition.
struct Transition {
    start: CValue,
    end: CValue,
    start_time: f64,
    delay: f64,
    duration: f64,
    easing: Easing,
}

impl Transition {
    /// The value at `now`; `None` once it is finished.
    fn value(&self, name: &str, now: f64, style: &ComputedStyle) -> Option<CValue> {
        let elapsed = now - self.start_time - self.delay;
        if elapsed >= self.duration {
            return None;
        }
        if elapsed < 0.0 {
            return Some(self.start.clone());
        }
        let p = if self.duration > 0.0 {
            elapsed / self.duration
        } else {
            1.0
        };
        let t = self.easing.apply(p, false);
        Some(interpolate_or_flip(name, &self.start, &self.end, t, style))
    }
}

#[derive(Default)]
struct DocState {
    transitions: HashMap<(NodeId, &'static str), Transition>,
    /// The start time of each animation, by element, name and index.
    animations: HashMap<(NodeId, String, usize), f64>,
}

thread_local! {
    static STATES: RefCell<Vec<(Weak<RefCell<Document>>, DocState)>> = const { RefCell::new(Vec::new()) };
}

/// Animates the styles of one recalculation of a document.
pub struct Animator {
    doc: Weak<RefCell<Document>>,
    state: DocState,
    keyframes: HashMap<String, Rc<Keyframes>>,
    now: f64,
    seen: Vec<NodeId>,
}

impl Animator {
    /// The animator of `doc` with the `@keyframes` rules in force (later
    /// rules of the same name win).
    pub fn new(doc: &Rc<RefCell<Document>>, keyframes: Vec<Rc<Keyframes>>) -> Animator {
        let state = STATES.with(|s| {
            let mut s = s.borrow_mut();
            s.retain(|(d, _)| d.strong_count() > 0);
            match s.iter().position(|(d, _)| d.as_ptr() == Rc::as_ptr(doc)) {
                Some(i) => s.remove(i).1,
                None => DocState::default(),
            }
        });
        Animator {
            doc: Rc::downgrade(doc),
            state,
            keyframes: keyframes.into_iter().map(|k| (k.name.clone(), k)).collect(),
            now: now(),
            seen: Vec::new(),
        }
    }

    /// Applies the animations and transitions of `element` to `style`.
    /// `before` is its style of the previous recalculation (the
    /// before-change style).
    pub fn animate(
        &mut self,
        doc: &Document,
        element: NodeId,
        style: ComputedStyle,
        before: Option<&ComputedStyle>,
        parent: &ComputedStyle,
    ) -> ComputedStyle {
        self.seen.push(element);
        let style = self.animations(doc, element, style, parent);
        let mut out = self.transitions(element, style, before);
        // A border side whose style is `none` or `hidden` has no width,
        // whatever its animated value.
        for side in ["top", "right", "bottom", "left"] {
            let width = format!("border-{side}-width");
            let style = out.text(&format!("border-{side}-style"));
            if (style == "none" || style == "hidden") && out.text(&width) != "0px" {
                out = out.with_value(&width, CValue::length(0.0));
            }
        }
        out
    }

    /// Stores the state for the next recalculation.
    pub fn finish(mut self) {
        let seen: std::collections::HashSet<NodeId> = self.seen.drain(..).collect();
        self.state.transitions.retain(|(e, _), _| seen.contains(e));
        self.state
            .animations
            .retain(|(e, _, _), _| seen.contains(e));
        let doc = self.doc.clone();
        STATES.with(|s| s.borrow_mut().push((doc, self.state)));
    }

    fn animations(
        &mut self,
        doc: &Document,
        element: NodeId,
        style: ComputedStyle,
        parent: &ComputedStyle,
    ) -> ComputedStyle {
        let names = list(&style, "animation-name");
        if names
            .iter()
            .all(|n| matches!(n.as_slice(), [Value::Keyword(k)] if k == "none"))
        {
            self.state.animations.retain(|(e, _, _), _| *e != element);
            return style;
        }
        let durations = list(&style, "animation-duration");
        let delays = list(&style, "animation-delay");
        let easings = list(&style, "animation-timing-function");
        let counts = list(&style, "animation-iteration-count");
        let directions = list(&style, "animation-direction");
        let fills = list(&style, "animation-fill-mode");
        let states = list(&style, "animation-play-state");
        let composites = list(&style, "animation-composition");
        let underlying = style.clone();
        let mut out = style;
        let mut live = Vec::new();
        for (i, n) in names.iter().enumerate() {
            let name = match n.as_slice() {
                [Value::Ident(s)] | [Value::String(s)] => s.clone(),
                _ => continue,
            };
            let Some(kf) = self.keyframes.get(&name).cloned() else {
                continue;
            };
            let key = (element, name.clone(), i);
            let start = *self.state.animations.entry(key.clone()).or_insert(self.now);
            live.push(key);
            let paused = keyword_at(&states, i) == Some("paused");
            let elapsed = if paused { 0.0 } else { self.now - start };
            let duration = time_at(&durations, i).max(0.0);
            let delay = time_at(&delays, i);
            let count = match at(&counts, i) {
                [Value::Keyword(k)] if k == "infinite" => f64::INFINITY,
                [v] => numeric(v).unwrap_or(1.0).max(0.0),
                _ => 1.0,
            };
            let fill = keyword_at(&fills, i).unwrap_or("none");
            let direction = keyword_at(&directions, i).unwrap_or("normal");
            let local = elapsed - delay;
            let active = duration * count;
            let (overall, before) = if local < 0.0 {
                if !matches!(fill, "backwards" | "both") {
                    continue;
                }
                (0.0, true)
            } else if local >= active {
                if !matches!(fill, "forwards" | "both") {
                    continue;
                }
                (count, false)
            } else if duration > 0.0 {
                (local / duration, false)
            } else {
                (count, false)
            };
            let (iteration, mut p) = if overall >= count && count.is_finite() {
                let it = (count - 1.0).max(0.0).floor();
                let frac = count.fract();
                (
                    if frac == 0.0 { it } else { count.floor() },
                    if frac == 0.0 { 1.0 } else { frac },
                )
            } else {
                (overall.floor(), overall.fract())
            };
            let reverse = match direction {
                "reverse" => true,
                "alternate" => iteration % 2.0 == 1.0,
                "alternate-reverse" => iteration % 2.0 == 0.0,
                _ => false,
            };
            if reverse {
                p = 1.0 - p;
            }
            let easing = Easing::from_values(at(&easings, i));
            let composite = keyword_at(&composites, i).unwrap_or("replace").to_string();
            out = self.apply_keyframes(
                doc,
                element,
                &kf,
                (p, before),
                (&easing, &composite),
                &underlying,
                out,
                parent,
            );
        }
        self.state
            .animations
            .retain(|k, _| k.0 != element || live.contains(k));
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_keyframes(
        &self,
        doc: &Document,
        element: NodeId,
        kf: &Keyframes,
        (p, before): (f64, bool),
        (easing, composite): (&Easing, &str),
        underlying: &ComputedStyle,
        mut out: ComputedStyle,
        parent: &ComputedStyle,
    ) -> ComputedStyle {
        // The keyframes of each property, by offset (a later keyframe at
        // the same offset wins).
        let mut by_property: HashMap<&'static str, Vec<(f64, CValue, Easing)>> = HashMap::new();
        let wm = underlying.writing_mode().to_string();
        let rtl = underlying.rtl();
        let ctx = super::style::context_of(underlying);
        for frame in &kf.frames {
            let frame_easing = frame
                .block
                .declarations
                .iter()
                .find(|d| d.name == "animation-timing-function")
                .and_then(|d| {
                    super::style::compute_tokens("animation-timing-function", &d.value, &ctx)
                })
                .and_then(|v| v.values)
                .map(|v| Easing::from_values(&v));
            let frame_composite = frame
                .block
                .declarations
                .iter()
                .find(|d| d.name == "animation-composition")
                .and_then(|d| super::style::compute_tokens("animation-composition", &d.value, &ctx))
                .map(|v| v.text)
                .unwrap_or_else(|| composite.to_string());
            for d in &frame.block.declarations {
                let name = properties::logical_to_physical(&d.name, &wm, rtl).unwrap_or(&d.name);
                let Some(prop) = properties::property(name) else {
                    continue;
                };
                if not_animatable(prop.name) {
                    continue;
                }
                let Some(mut v) = super::style::keyframe_value(
                    doc, element, d, prop.name, underlying, parent, &ctx,
                ) else {
                    continue;
                };
                if frame_composite != "replace" {
                    if let Some(u) = underlying.get(prop.name) {
                        let accumulate = frame_composite == "accumulate";
                        if let Some(c) = compose(prop.name, u, &v, accumulate, underlying) {
                            v = c;
                        }
                    }
                }
                for o in &frame.offsets {
                    let list = by_property.entry(prop.name).or_default();
                    list.retain(|(x, _, _)| x != o);
                    list.push((
                        *o,
                        v.clone(),
                        frame_easing.clone().unwrap_or_else(|| easing.clone()),
                    ));
                }
            }
        }
        for (name, mut frames) in by_property {
            frames.sort_by(|a, b| a.0.total_cmp(&b.0));
            let Some(base) = underlying.get(name).cloned() else {
                continue;
            };
            if frames.first().is_none_or(|f| f.0 > 0.0) {
                frames.insert(0, (0.0, base.clone(), easing.clone()));
            }
            if frames.last().is_none_or(|f| f.0 < 1.0) {
                frames.push((1.0, base.clone(), easing.clone()));
            }
            // The interval that contains `p` (the first or last one when
            // `p` is outside [0, 1]).
            let mut i = 0;
            while i + 2 < frames.len() && p >= frames[i + 1].0 {
                i += 1;
            }
            let (o1, v1, e1) = &frames[i];
            let (o2, v2, _) = &frames[i + 1];
            let local = if o2 > o1 { (p - o1) / (o2 - o1) } else { 1.0 };
            let t = e1.apply(local, before);
            let v = interpolate_or_flip(name, v1, v2, t, &out);
            out = out.with_value(name, v);
        }
        out
    }

    fn transitions(
        &mut self,
        element: NodeId,
        style: ComputedStyle,
        before: Option<&ComputedStyle>,
    ) -> ComputedStyle {
        let props = list(&style, "transition-property");
        let durations = list(&style, "transition-duration");
        let delays = list(&style, "transition-delay");
        let easings = list(&style, "transition-timing-function");
        let behaviors = list(&style, "transition-behavior");
        let any_time = durations.iter().any(|d| time_value(d) > 0.0)
            || delays.iter().any(|d| time_value(d) > 0.0);
        if let (Some(before), true) = (before, any_time) {
            for (i, p) in props.iter().enumerate() {
                let names: Vec<&'static str> = match p.as_slice() {
                    [Value::Keyword(k)] if k == "all" => {
                        PROPERTIES.iter().map(|p| p.name).collect()
                    }
                    [Value::Keyword(k)] if k == "none" => Vec::new(),
                    [Value::Ident(n)] | [Value::Keyword(n)] => match properties::longhands_of(n) {
                        Some(l) => l,
                        None => properties::property(n)
                            .map(|p| vec![p.name])
                            .unwrap_or_default(),
                    },
                    _ => Vec::new(),
                };
                let duration = time_at(&durations, i).max(0.0);
                let delay = time_at(&delays, i);
                let discrete = keyword_at(&behaviors, i) == Some("allow-discrete");
                for name in names {
                    if not_animatable(name) {
                        continue;
                    }
                    let (Some(old), Some(new)) = (before.get(name), style.get(name)) else {
                        continue;
                    };
                    let key = (element, name);
                    if let Some(running) = self.state.transitions.get(&key) {
                        if running.end.text == new.text {
                            continue;
                        }
                    }
                    if old.text == new.text {
                        continue;
                    }
                    let current = self
                        .state
                        .transitions
                        .get(&key)
                        .and_then(|r| r.value(name, self.now, &style))
                        .unwrap_or_else(|| old.clone());
                    self.state.transitions.remove(&key);
                    if duration + delay <= 0.0 {
                        continue;
                    }
                    if !discrete && interpolate(name, &current, new, 0.5, &style).is_none() {
                        continue;
                    }
                    self.state.transitions.insert(
                        key,
                        Transition {
                            start: current,
                            end: new.clone(),
                            start_time: self.now,
                            delay,
                            duration,
                            easing: Easing::from_values(at(&easings, i)),
                        },
                    );
                }
            }
        }
        let mut out = style;
        let keys: Vec<(NodeId, &'static str)> = self
            .state
            .transitions
            .keys()
            .filter(|(e, _)| *e == element)
            .copied()
            .collect();
        for key in keys {
            let name = key.1;
            // A transition whose property's value changed again without
            // starting a new one is canceled.
            let Some(end) = self.state.transitions.get(&key).map(|r| r.end.text.clone()) else {
                continue;
            };
            if out.get(name).is_none_or(|v| v.text != end) {
                self.state.transitions.remove(&key);
                continue;
            }
            match self.state.transitions[&key].value(name, self.now, &out) {
                Some(v) => out = out.with_value(name, v),
                None => {
                    self.state.transitions.remove(&key);
                }
            }
        }
        out
    }
}

/// The comma-separated items of the computed value of `name`.
fn list(style: &ComputedStyle, name: &str) -> Vec<Vec<Value>> {
    match style.get(name).and_then(|v| v.values.as_deref()) {
        Some(v) => split_commas(v).into_iter().map(<[Value]>::to_vec).collect(),
        None => Vec::new(),
    }
}

/// Item `i` of a list, repeating the list when it is shorter.
fn at(items: &[Vec<Value>], i: usize) -> &[Value] {
    if items.is_empty() {
        &[]
    } else {
        &items[i % items.len()]
    }
}

fn keyword_at(items: &[Vec<Value>], i: usize) -> Option<&str> {
    match at(items, i) {
        [Value::Keyword(k)] => Some(k.as_str()),
        _ => None,
    }
}

/// A `<time>` in milliseconds.
fn time_value(v: &[Value]) -> f64 {
    match v {
        [Value::Dimension(n, u)] if u == "s" => n * 1000.0,
        [Value::Dimension(n, u)] if u == "ms" => *n,
        _ => 0.0,
    }
}

fn time_at(items: &[Vec<Value>], i: usize) -> f64 {
    time_value(at(items, i))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_functions() {
        let e = Easing::CubicBezier(0.0, 0.5, 1.0, 0.5);
        assert!((e.apply(0.5, false) - 0.5).abs() < 1e-9);
        // createEasing(y) of the interpolation tests gives y at 0.5.
        let y = 1.5;
        let b = (8.0 * y - 1.0) / 6.0;
        let e = Easing::CubicBezier(0.0, b, 1.0, b);
        assert!((e.apply(0.5, false) - y).abs() < 1e-9);
        assert_eq!(Easing::Steps(1, false, true).apply(0.5, false), 0.0);
        assert_eq!(Easing::Steps(1, true, false).apply(0.5, false), 1.0);
        assert_eq!(Easing::Steps(4, false, true).apply(0.6, false), 0.5);
    }

    #[test]
    fn keyframes_rule() {
        let raw = parser::parse_stylesheet(
            "@keyframes spin { from { width: 10px } 50%, 75% { width: 20px; color: red !important } to { width: 30px } }",
        );
        let RawRule::At(a) = &raw[0] else {
            panic!("an at-rule");
        };
        let k = parse_keyframes(a).unwrap();
        assert_eq!(k.name, "spin");
        assert_eq!(k.frames.len(), 3);
        assert_eq!(k.frames[1].offsets, vec![0.5, 0.75]);
        assert_eq!(k.frames[1].block.len(), 1);
    }

    #[test]
    fn interpolates_components() {
        let white = Absolute::rgb8(255, 255, 255, 1.0);
        let v = interpolate_values(
            "width",
            &[Value::Dimension(10.0, "px".into())],
            &[Value::Dimension(30.0, "px".into())],
            0.25,
            white,
        );
        assert_eq!(v, Some(vec![Value::Dimension(15.0, "px".into())]));
        assert!(
            interpolate_values(
                "display",
                &[Value::Keyword("block".into())],
                &[Value::Keyword("none".into())],
                0.5,
                white
            )
            .is_none()
        );
        let shadow = interpolate_values(
            "box-shadow",
            &[Value::Keyword("none".into())],
            &[
                Value::Dimension(10.0, "px".into()),
                Value::Dimension(20.0, "px".into()),
            ],
            0.5,
            white,
        );
        assert_eq!(
            shadow,
            Some(vec![
                Value::Dimension(5.0, "px".into()),
                Value::Dimension(10.0, "px".into())
            ])
        );
    }

    fn run(script: &str) -> String {
        use crate::browser::{Browser, BrowserOptions, ClockMode};
        let mut b = Browser::new(BrowserOptions {
            clock: ClockMode::Virtual,
            ..BrowserOptions::default()
        });
        let id = b.open("about:blank").unwrap();
        b.run_until_idle(std::time::Duration::from_secs(5));
        b.evaluate_to_string(id, script)
    }

    #[test]
    fn timing_shorthands() {
        let r = run(
            "var t = document.createElement('div'); document.body.append(t); \
             t.style.transition = 'width 100s linear -50s'; t.style.animation = 'a 100s linear -50s'; var c = getComputedStyle(t); \
             [c.transitionProperty, c.transitionDuration, c.transitionDelay, c.transitionTimingFunction, c.animationName, c.animationDuration].join('|')",
        );
        assert_eq!(r, "width|100s|-50s|linear|a|100s");
    }

    #[test]
    fn transition_with_negative_delay() {
        let r = run(
            "var t = document.createElement('div'); document.body.append(t); \
             t.style.width = '10px'; getComputedStyle(t).width; \
             t.style.transition = 'width 100s linear -50s'; t.style.width = '30px'; \
             getComputedStyle(t).width",
        );
        assert_eq!(r, "20px");
    }

    #[test]
    fn animation_with_easing() {
        let r = run("var s = document.createElement('style'); \
             s.textContent = '@keyframes a { from { color: rgb(0, 0, 0) } to { color: rgb(200, 100, 0) } }'; \
             document.head.append(s); var t = document.createElement('div'); document.body.append(t); \
             t.style.animation = 'a 100s cubic-bezier(0, 0.16666666666666666, 1, 0.16666666666666666) -50s'; \
             getComputedStyle(t).color + '|' + getComputedStyle(document.body).color");
        // createEasing(0.25): a quarter of the way.
        assert_eq!(r, "rgb(50, 25, 0)|rgb(0, 0, 0)");
    }

    #[test]
    fn discrete_values() {
        let r = run("var s = document.createElement('style'); \
             s.textContent = '@keyframes d { from { float: left } to { float: right } }'; \
             document.head.append(s); var t = document.createElement('div'); document.body.append(t); \
             t.style.animation = 'd 100s linear -60s'; var a = getComputedStyle(t).float; \
             var u = document.createElement('div'); document.body.append(u); \
             u.style.float = 'left'; getComputedStyle(u).float; \
             u.style.transition = 'float 100s -50s'; u.style.float = 'right'; \
             a + '|' + getComputedStyle(u).float");
        assert_eq!(r, "right|right");
    }

    #[test]
    fn track_lists() {
        let white = Absolute::rgb8(255, 255, 255, 1.0);
        let px = |n: f64| Value::Dimension(n, "px".into());
        let fr = |n: f64| Value::Dimension(n, "fr".into());
        let names = |n: &str| Value::Block(vec![Value::Ident(n.into())]);
        // Line names and a px/fr pair flip; the lengths interpolate.
        let v = interpolate_tracks(
            &[names("a"), px(10.0), fr(1.0)],
            &[px(20.0), px(30.0)],
            0.25,
            white,
        );
        assert_eq!(v, Some(vec![names("a"), px(12.5), fr(1.0)]));
        let rep = |n: f64| {
            Value::Function(
                "repeat".into(),
                vec![Value::Integer(n), Value::Comma, px(10.0)],
            )
        };
        assert!(interpolate_tracks(&[rep(2.0)], &[rep(3.0)], 0.5, white).is_none());
    }

    #[test]
    fn keyword_values_that_interpolate() {
        let r = run(
            "var t = document.createElement('div'); document.body.append(t); \
             t.style.aspectRatio = '0.5'; t.style.letterSpacing = 'normal'; \
             t.style.borderLeftStyle = 'solid'; getComputedStyle(t).width; \
             t.style.transition = 'aspect-ratio 100s linear -50s, letter-spacing 100s linear -50s'; \
             t.style.aspectRatio = '2'; t.style.letterSpacing = '20px'; \
             var s = document.createElement('style'); \
             s.textContent = '@keyframes b { from { border-left-width: initial } to { border-left-width: 23px } }'; \
             document.head.append(s); t.style.animation = 'b 100s linear -50s'; \
             [getComputedStyle(t).aspectRatio, getComputedStyle(t).letterSpacing, getComputedStyle(t).borderLeftWidth].join('|')",
        );
        assert_eq!(r, "1 / 1|10px|13px");
    }

    #[test]
    fn inline_easings_keep_their_precision() {
        // 30% of the way from black to orange, through a curve whose
        // numbers do not survive six significant digits.
        let r = run(
            "var e = document.createElement('div'); document.body.append(e); \
             e.style.color = 'black'; getComputedStyle(e).color; var b = (8 * 0.3 - 1) / 6; \
             e.style.transitionDuration = '100s'; e.style.transitionDelay = '-50s'; \
             e.style.transitionTimingFunction = 'cubic-bezier(0, ' + b + ', 1, ' + b + ')'; \
             e.style.transitionProperty = 'color'; e.style.color = 'orange'; \
             var w = document.createElement('div'); document.body.append(w); \
             w.style.backgroundColor = 'white'; getComputedStyle(w).backgroundColor; \
             w.style.transitionDuration = '100s'; w.style.transitionDelay = '-50s'; \
             w.style.transitionTimingFunction = e.style.transitionTimingFunction; \
             w.style.transitionProperty = 'background-color'; \
             w.style.backgroundColor = 'orange'; getComputedStyle(e).color + '|' + getComputedStyle(w).backgroundColor + '|' + e.style.transitionTimingFunction",
        );
        assert_eq!(
            r,
            "rgb(77, 50, 0)|rgb(255, 228, 179)|cubic-bezier(0, 0.2333333333333333, 1, 0.2333333333333333)"
        );
    }

    #[test]
    fn track_lists_add_track_by_track() {
        let r = run("var s = document.createElement('style'); \
             s.textContent = '@keyframes g { from { grid-template-rows: 1fr [a b] minmax(10px, 2fr) } \
             to { grid-template-rows: 3fr [c] minmax(30px, auto) } } \
             @keyframes p { from { grid-template-rows: 100px 100px } to { grid-template-rows: 200px 20% } }'; \
             document.head.append(s); \
             function el(u, a, d) { var e = document.createElement('div'); document.body.append(e); \
               e.style.gridTemplateRows = u; \
               e.style.animation = a + ' 100s linear ' + d; e.style.animationComposition = 'add'; return e; } \
             var a = el('1fr 1fr', 'g', '-25s'), b = el('50px 10%', 'p', '-100s'); \
             b.style.animationFillMode = 'forwards'; \
             var c = document.createElement('div'); document.body.append(c); \
             c.style.gridTemplateRows = '10px repeat(auto-fill, minmax(25px, 1fr)) 10px'; \
             getComputedStyle(c).gridTemplateRows; \
             c.style.transition = 'grid-template-rows 100s linear -30s allow-discrete'; \
             c.style.gridTemplateRows = '20px 20px repeat(auto-fill, minmax(30px, 1fr))'; \
             [getComputedStyle(a).gridTemplateRows, getComputedStyle(b).gridTemplateRows, \
              getComputedStyle(c).gridTemplateRows].join('|')");
        assert_eq!(
            r,
            "2.5fr [a b] minmax(15px, 2fr)|250px 30%|10px repeat(auto-fill, minmax(25px, 1fr)) 10px"
        );
    }

    #[test]
    fn end_points_interpolate_as_their_common_type() {
        // Transitions at their start (t = 0) and end (t = 1).
        let r = run("function at(prop, from, to, end) { \
               var e = document.createElement('div'); document.body.append(e); \
               e.style.setProperty(prop, from); getComputedStyle(e).getPropertyValue(prop); \
               e.style.transition = prop + ' 100s ' + (end ? 'steps(1, start)' : 'steps(1, end)') + ' -50s'; \
               e.style.setProperty(prop, to); return getComputedStyle(e).getPropertyValue(prop); } \
             [at('border-top-left-radius', '10px', '100%', 0), at('border-top-left-radius', '10px', '100%', 1), \
              at('border-top-left-radius', '20px', '10px 30px', 0), \
              at('background-position-x', 'left', 'right', 1), \
              at('box-shadow', 'none', '2px 2px 0px 0px black', 0), \
              at('border-left-width', '10px', '20px', 1)].join('|')");
        assert_eq!(
            r,
            "calc(0% + 10px)|100%|20px|100%|rgba(0, 0, 0, 0) 0px 0px 0px 0px|0px"
        );
    }

    #[test]
    fn keyframes_compose_with_the_underlying_value() {
        let r = run("var s = document.createElement('style'); \
             s.textContent = '@keyframes c { from { border-image-width: 1 2 3 4; animation-composition: add } \
             to { border-image-width: 101 102 103 104; animation-composition: add } } \
             @keyframes w { from { width: 10px } to { width: 30px } } \
             @keyframes h { from { box-shadow: 1px 1px red } to { box-shadow: 3px 3px red } }'; \
             document.head.append(s); \
             var a = document.createElement('div'); document.body.append(a); \
             a.style.borderImageWidth = '1 2 3 4'; a.style.animation = 'c 100s linear -25s'; \
             var e = document.createElement('div'); document.body.append(e); \
             e.style.borderImageWidth = '10px auto auto 20'; e.style.transition = 'border-image-width 100s linear -30s'; \
             getComputedStyle(e).borderImageWidth; e.style.borderImageWidth = '110px auto auto 120'; \
             var b = document.createElement('div'); document.body.append(b); \
             b.style.width = '5px'; b.style.animation = 'w 100s linear -50s'; b.style.animationComposition = 'add'; \
             var c = document.createElement('div'); document.body.append(c); \
             c.style.boxShadow = '0px 0px blue'; c.style.animation = 'h 100s linear -50s'; c.style.animationComposition = 'add'; \
             [getComputedStyle(a).borderImageWidth, getComputedStyle(b).width, getComputedStyle(c).boxShadow, \
             getComputedStyle(e).borderImageWidth].join('|')");
        assert_eq!(
            r,
            "27 29 31 33|25px|rgb(0, 0, 255) 0px 0px, rgb(255, 0, 0) 2px 2px|40px auto auto 50"
        );
    }
}
