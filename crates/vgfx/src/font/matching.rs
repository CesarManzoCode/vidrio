//! The font style matching algorithm of CSS Fonts 4 §5.2: among the faces
//! of one family, narrow by `font-stretch`, then `font-style`, then
//! `font-weight`. Face descriptors are ranges, as `@font-face` allows
//! (system faces have single values).

/// `font-style` of a request.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    Normal,
    Italic,
    /// An oblique angle in degrees (`oblique` alone is 14).
    Oblique(f32),
}

/// `font-style` descriptor of a face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StyleRange {
    Normal,
    Italic,
    Oblique(f32, f32),
}

/// What a face offers.
#[derive(Clone, Debug, PartialEq)]
pub struct Descriptor {
    pub weight: (f32, f32),
    /// Percentages.
    pub stretch: (f32, f32),
    pub style: StyleRange,
}

/// What text asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Request {
    pub weight: f32,
    pub stretch: f32,
    pub style: Style,
}

impl Default for Request {
    fn default() -> Request {
        Request {
            weight: 400.0,
            stretch: 100.0,
            style: Style::Normal,
        }
    }
}

/// The ordering key of a range for a desired value: 0 if the range holds
/// it, otherwise the rank given by `prefer_lower` and the distance.
fn range_key(want: f32, (lo, hi): (f32, f32), prefer_lower: bool) -> (u8, f32) {
    if want >= lo && want <= hi {
        return (0, 0.0);
    }
    let below = hi < want;
    let dist = if below { want - hi } else { lo - want };
    if below == prefer_lower {
        (1, dist)
    } else {
        (2, dist)
    }
}

fn stretch_key(want: f32, d: &Descriptor) -> (u8, f32) {
    // §5.2 step 4.a: at or under 100% narrower widths first, else wider.
    range_key(want, d.stretch, want <= 100.0)
}

fn weight_key(want: f32, d: &Descriptor) -> (u8, f32) {
    let (lo, hi) = d.weight;
    if want >= lo && want <= hi {
        return (0, 0.0);
    }
    if (400.0..=500.0).contains(&want) {
        // Heavier up to 500 first, then lighter descending, then heavier.
        if lo > want && lo <= 500.0 {
            return (1, lo - want);
        }
        if hi < want {
            return (2, want - hi);
        }
        return (3, lo - want);
    }
    range_key(want, d.weight, want < 400.0)
}

/// The ordering key of an oblique face `(lo, hi)` for a requested angle
/// `a` (CSS Fonts 4 §5.2 step 4.b, as revised in csswg-drafts#9389):
/// an angle of 11° or more looks further from 0° first, then back; a
/// smaller one looks between 0° and itself first, then further, then
/// across 0°. Negative angles mirror positive ones.
fn oblique_key(a: f32, (lo, hi): (f32, f32)) -> (u8, f32) {
    if a >= lo && a <= hi {
        return (0, 0.0);
    }
    let (a, lo, hi) = if a < 0.0 { (-a, -hi, -lo) } else { (a, lo, hi) };
    if a >= 11.0 {
        if lo > a { (1, lo - a) } else { (2, a - hi) }
    } else if hi > 0.0 && hi < a {
        (1, a - hi)
    } else if lo > a {
        (2, lo - a)
    } else {
        (3, a - hi)
    }
}

fn style_key(want: Style, d: &Descriptor) -> (u8, f32) {
    // Normal faces order as oblique 0°.
    let range = match d.style {
        StyleRange::Normal => (0.0, 0.0),
        StyleRange::Oblique(lo, hi) => (lo, hi),
        StyleRange::Italic => (f32::NAN, f32::NAN),
    };
    match (want, d.style) {
        (Style::Italic, StyleRange::Italic) => (0, 0.0),
        // Italic looks through the obliques as an angle of 11°.
        (Style::Italic, _) => {
            let (r, dist) = oblique_key(11.0, range);
            (r + 1, dist)
        }
        (Style::Oblique(_), StyleRange::Italic) => (4, 0.0),
        (Style::Oblique(_), StyleRange::Normal) => (5, 0.0),
        (Style::Oblique(a), _) => oblique_key(a, range),
        (Style::Normal, StyleRange::Normal) => (0, 0.0),
        (Style::Normal, StyleRange::Italic) => (5, 0.0),
        (Style::Normal, _) => {
            let (r, dist) = oblique_key(0.0, range);
            (r + 1, dist)
        }
    }
}

fn better(a: (u8, f32), b: (u8, f32)) -> bool {
    a.0 < b.0 || (a.0 == b.0 && a.1 < b.1)
}

/// Narrows `faces` to the best ones for `req`; returns their indices (all
/// tie on every descriptor, so any of them, or a composite of them by
/// `unicode-range`, serves).
pub fn best_faces(faces: &[Descriptor], req: &Request) -> Vec<usize> {
    let mut set: Vec<usize> = (0..faces.len()).collect();
    let steps: [&dyn Fn(&Descriptor) -> (u8, f32); 3] = [
        &|d| stretch_key(req.stretch, d),
        &|d| style_key(req.style, d),
        &|d| weight_key(req.weight, d),
    ];
    for key in steps {
        let Some(best) = set
            .iter()
            .map(|&i| key(&faces[i]))
            .reduce(|a, b| if better(b, a) { b } else { a })
        else {
            return set;
        };
        set.retain(|&i| key(&faces[i]) == best);
    }
    set
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(w: f32, style: StyleRange) -> Descriptor {
        Descriptor {
            weight: (w, w),
            stretch: (100.0, 100.0),
            style,
        }
    }

    #[test]
    fn weight_order_follows_css_fonts_4() {
        let faces = [
            face(300.0, StyleRange::Normal),
            face(500.0, StyleRange::Normal),
            face(700.0, StyleRange::Normal),
        ];
        let pick = |w| {
            best_faces(
                &faces,
                &Request {
                    weight: w,
                    ..Request::default()
                },
            )
        };
        assert_eq!(pick(400.0), vec![1]);
        assert_eq!(pick(450.0), vec![1]);
        assert_eq!(pick(600.0), vec![2]);
        assert_eq!(pick(200.0), vec![0]);
        assert_eq!(pick(900.0), vec![2]);
    }

    #[test]
    fn italic_prefers_italic_then_oblique() {
        let faces = [
            face(400.0, StyleRange::Normal),
            face(400.0, StyleRange::Oblique(10.0, 20.0)),
        ];
        let r = Request {
            style: Style::Italic,
            ..Request::default()
        };
        assert_eq!(best_faces(&faces, &r), vec![1]);
        let normal = best_faces(&faces, &Request::default());
        assert_eq!(normal, vec![0]);
    }

    #[test]
    fn oblique_angles_follow_the_revised_order() {
        // The orders of css/css-fonts/variations/at-font-face-font-matching.html.
        let order = |want: Style, ranges: &[StyleRange]| {
            let mut left: Vec<StyleRange> = ranges.to_vec();
            let mut out = Vec::new();
            while !left.is_empty() {
                let faces: Vec<Descriptor> = left.iter().map(|s| face(400.0, *s)).collect();
                let i = best_faces(
                    &faces,
                    &Request {
                        style: want,
                        ..Request::default()
                    },
                )[0];
                out.push(left.remove(i));
            }
            out
        };
        let o = StyleRange::Oblique;
        let ten = [
            o(30.0, 60.0),
            o(0.0, 0.0),
            o(15.0, 20.0),
            StyleRange::Italic,
            o(5.0, 5.0),
        ];
        assert_eq!(
            order(Style::Oblique(10.0), &ten),
            vec![
                o(5.0, 5.0),
                o(15.0, 20.0),
                o(30.0, 60.0),
                o(0.0, 0.0),
                StyleRange::Italic
            ]
        );
        let neg = [o(0.0, 10.0), o(-60.0, -30.0), o(-1.0, 0.0), o(-5.0, -5.0)];
        assert_eq!(
            order(Style::Oblique(-10.0), &neg),
            vec![o(-5.0, -5.0), o(-1.0, 0.0), o(-60.0, -30.0), o(0.0, 10.0)]
        );
        let it = [
            StyleRange::Normal,
            o(-60.0, -30.0),
            o(5.0, 10.0),
            o(20.0, 20.0),
        ];
        assert_eq!(
            order(Style::Italic, &it),
            vec![
                o(20.0, 20.0),
                o(5.0, 10.0),
                StyleRange::Normal,
                o(-60.0, -30.0)
            ]
        );
    }

    #[test]
    fn stretch_narrows_before_weight() {
        let mut condensed = face(400.0, StyleRange::Normal);
        condensed.stretch = (75.0, 75.0);
        let faces = [condensed, face(700.0, StyleRange::Normal)];
        let r = Request {
            stretch: 75.0,
            weight: 700.0,
            ..Request::default()
        };
        assert_eq!(best_faces(&faces, &r), vec![0]);
    }
}
