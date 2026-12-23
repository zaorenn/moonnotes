//! Shapes drawn with the brush: pulled out by the shape tool, or what a line drawn by
//! hand was meant to be when the pen rests at its end.

use crate::stroke::Sample;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Form { #[default] Line, Arrow, Rect, Ellipse, Triangle, Diamond, Star }

fn at(x: f32, y: f32) -> Sample { Sample { x, y, p: 1., lean: 0., dir: 0., t: 0. } }
fn along(v: &mut Vec<Sample>, a: (f32, f32), b: (f32, f32)) {
    let n = ((b.0 - a.0).hypot(b.1 - a.1) / 6.).ceil().clamp(1., 4000.);
    for i in 1..=n as i32 { let t = i as f32 / n; v.push(at(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)); }
}
fn closed(corners: &[(f32, f32)]) -> Vec<Sample> {
    let mut v = vec![at(corners[0].0, corners[0].1)];
    for i in 0..corners.len() { along(&mut v, corners[i], corners[(i + 1) % corners.len()]); }
    v
}

/// The line of a shape pulled from `a` to `b`. `even`: as wide as high, a line at whole
/// 15°; `middle`: `a` is its middle. `turned`: the page's own turn, so that a box is level on screen.
pub fn outline(form: Form, a: (f32, f32), b: (f32, f32), even: bool, middle: bool, turned: f32) -> Vec<Sample> {
    let (mut dx, mut dy) = crate::geom::turn(b.0 - a.0, b.1 - a.1, turned);
    if matches!(form, Form::Line | Form::Arrow) {
        if even { let l = dx.hypot(dy); let k = PI / 12.; let g = (dy.atan2(dx) / k).round() * k; (dx, dy) = (l * g.cos(), l * g.sin()); }
        let (dx, dy) = crate::geom::turn(dx, dy, -turned);
        let from = if middle { (a.0 - dx, a.1 - dy) } else { a };
        let to = (a.0 + dx, a.1 + dy);
        let mut v = vec![at(from.0, from.1)];
        along(&mut v, from, to);
        if form == Form::Line { return v }
        let l = (to.0 - from.0).hypot(to.1 - from.1);
        let (g, h) = ((to.1 - from.1).atan2(to.0 - from.0), (l * 0.25).clamp(8., 90.));
        let wing = |s: f32| (to.0 - h * (g + s).cos(), to.1 - h * (g + s).sin());
        let (p, q) = (wing(0.5), wing(-0.5));
        for (a, b) in [(to, p), (p, to), (to, q)] { along(&mut v, a, b); }
        return v
    }
    if even { let m = dx.abs().max(dy.abs()); (dx, dy) = (m.copysign(dx), m.copysign(dy)); }
    // the box's middle and halves, in the turned frame from `a`
    let (cx, cy, rx, ry) = if middle { (0., 0., dx.abs(), dy.abs()) } else { (dx / 2., dy / 2., dx.abs() / 2., dy.abs() / 2.) };
    let p = |x: f32, y: f32| { let (x, y) = crate::geom::turn(cx + x, cy + y, -turned); (a.0 + x, a.1 + y) };
    match form {
        Form::Rect => closed(&[p(-rx, -ry), p(rx, -ry), p(rx, ry), p(-rx, ry)]),
        Form::Triangle => closed(&[p(0., -ry), p(rx, ry), p(-rx, ry)]),
        Form::Diamond => closed(&[p(0., -ry), p(rx, 0.), p(0., ry), p(-rx, 0.)]),
        Form::Star => closed(&(0..10).map(|i| { let g = i as f32 * PI / 5. - PI / 2.; let k = if i % 2 == 0 { 1. } else { 0.4 }; p(rx * k * g.cos(), ry * k * g.sin()) }).collect::<Vec<_>>()),
        _ => {
            let n = (TAU * rx.max(ry) / 5.).ceil().clamp(24., 2000.) as i32;
            (0..=n).map(|i| { let g = i as f32 / n as f32 * TAU; let q = p(rx * g.cos(), ry * g.sin()); at(q.0, q.1) }).collect()
        }
    }
}

/// What `points` were meant to be: a straight line, an ellipse, or a figure of straight sides. None: as drawn.
pub fn meant(points: &[Sample]) -> Option<Vec<Sample>> {
    let (a, b) = (points.first()?, points.last()?);
    let long: f32 = points.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum();
    if long < 24. { return None }
    let press = |t: f32| points[((points.len() - 1) as f32 * t).round() as usize].p;
    let with = |mut v: Vec<Sample>, even: bool| { let n = (v.len() - 1).max(1) as f32; let mean = points.iter().map(|p| p.p).sum::<f32>() / points.len() as f32; for (i, s) in v.iter_mut().enumerate() { s.p = if even { mean } else { press(i as f32 / n) }; } v };
    let gap = (b.x - a.x).hypot(b.y - a.y);
    if gap > long * 0.8 {
        // no point far from the straight way
        let far = points.iter().map(|p| ((b.x - a.x) * (a.y - p.y) - (a.x - p.x) * (b.y - a.y)).abs() / gap).fold(0., f32::max);
        if far <= gap * 0.06 {
            let mut v = vec![at(a.x, a.y)];
            along(&mut v, (a.x, a.y), (b.x, b.y));
            return Some(with(v, false))
        }
    }
    if gap > long * 0.22 { return arc(points, long).map(|v| with(v, false)) }
    // evenly spaced along the line
    let n = 96;
    let mut even = Vec::with_capacity(n);
    let (mut walked, mut next) = (0., 0.);
    for w in points.windows(2) {
        let d = (w[1].x - w[0].x).hypot(w[1].y - w[0].y);
        while d > 0. && next <= walked + d && even.len() < n { let t = (next - walked) / d; even.push((w[0].x + (w[1].x - w[0].x) * t, w[0].y + (w[1].y - w[0].y) * t)); next += long / n as f32; }
        walked += d;
    }
    if even.len() < 24 { return None }
    let m = even.len();
    // corners: where the way turns sharply within a tenth of the round
    let reach = m / 12;
    let bend = |i: usize| {
        let (p, q, r) = (even[(i + m - reach) % m], even[i], even[(i + reach) % m]);
        let g = (r.1 - q.1).atan2(r.0 - q.0) - (q.1 - p.1).atan2(q.0 - p.0);
        (g + PI).rem_euclid(TAU) - PI
    };
    let bends: Vec<f32> = (0..m).map(|i| bend(i).abs()).collect();
    let corners: Vec<usize> = (0..m).filter(|&i| bends[i] > 0.95 && (1..=reach).all(|k| bends[i] >= bends[(i + k) % m] && bends[i] > bends[(i + m - k) % m])).collect();
    if (3..=6).contains(&corners.len()) {
        let v: Vec<(f32, f32)> = corners.iter().map(|&i| even[i]).collect();
        let size = v.iter().map(|p| (p.0 - v[0].0).hypot(p.1 - v[0].1)).fold(0., f32::max);
        // the sides between them are straight
        let straight = (0..v.len()).all(|k| {
            let (i, j) = (corners[k], corners[(k + 1) % v.len()]);
            let (p, q) = (even[i], even[j]);
            let l = (q.0 - p.0).hypot(q.1 - p.1).max(1.);
            (1..(j + m - i) % m).all(|s| { let r = even[(i + s) % m]; ((q.0 - p.0) * (p.1 - r.1) - (p.0 - r.0) * (q.1 - p.1)).abs() / l < size * 0.09 })
        });
        if straight { return Some(with(closed(&level(v)), true)) }
    }
    // an ellipse: its middle, its axes from how the points spread
    let (cx, cy) = (even.iter().map(|p| p.0).sum::<f32>() / m as f32, even.iter().map(|p| p.1).sum::<f32>() / m as f32);
    let (mut xx, mut xy, mut yy) = (0f32, 0f32, 0f32);
    for (x, y) in &even { let (x, y) = (x - cx, y - cy); xx += x * x; xy += x * y; yy += y * y; }
    let mut g = 0.5 * (2. * xy).atan2(xx - yy);
    let (mut rx, mut ry) = (0f32, 0f32);
    for (x, y) in &even { let (u, v) = crate::geom::turn(x - cx, y - cy, -g); rx = rx.max(u.abs()); ry = ry.max(v.abs()); }
    if rx.min(ry) < 4. { return None }
    let off = even.iter().map(|(x, y)| { let (u, v) = crate::geom::turn(x - cx, y - cy, -g); ((u / rx).hypot(v / ry) - 1.).abs() }).sum::<f32>() / m as f32;
    if off > 0.13 { return None }
    // nearly round is round: by how the points spread, so that one bump doesn't count for the whole
    let (mut uu, mut vv) = (0f32, 0f32);
    for (x, y) in &even { let (u, v) = crate::geom::turn(x - cx, y - cy, -g); uu += u * u; vv += v * v; }
    if (uu.min(vv) / uu.max(vv)).sqrt() > 0.8 { rx = even.iter().map(|(x, y)| (x - cx).hypot(y - cy)).sum::<f32>() / m as f32; ry = rx; g = 0.; }
    let start = { let (u, v) = crate::geom::turn(a.x - cx, a.y - cy, -g); (v / ry).atan2(u / rx) };
    let spin: f32 = even.windows(2).map(|w| (w[0].0 - cx) * (w[1].1 - cy) - (w[1].0 - cx) * (w[0].1 - cy)).sum::<f32>().signum();
    let k = (TAU * rx.max(ry) / 5.).ceil().clamp(24., 2000.) as i32;
    Some(with((0..=k).map(|i| { let t = start + spin * i as f32 / k as f32 * TAU; let (x, y) = crate::geom::turn(rx * t.cos(), ry * t.sin(), g); at(cx + x, cy + y) }).collect(), true))
}
/// One even bend from the first point to the last. None: it turns both ways, or sharply.
fn arc(points: &[Sample], long: f32) -> Option<Vec<Sample>> {
    let (a, b) = (points.first()?, points.last()?);
    // the third point of a curve between the two, by least squares; where along it each point is, twice over
    let mut ts: Vec<f32> = { let mut d = 0.; let mut v = vec![0.]; for w in points.windows(2) { d += (w[1].x - w[0].x).hypot(w[1].y - w[0].y); v.push(d / long); } v };
    let mut c = (0., 0.);
    let on = |c: (f32, f32), t: f32| { let (p, q, r) = ((1. - t) * (1. - t), 2. * t * (1. - t), t * t); (a.x * p + c.0 * q + b.x * r, a.y * p + c.1 * q + b.y * r) };
    for _ in 0..4 {
        let (mut n, mut x, mut y) = (0f32, 0f32, 0f32);
        for (p, t) in points.iter().zip(&ts) { let q = 2. * t * (1. - t); let o = on((0., 0.), *t); n += q * q; x += q * (p.x - o.0); y += q * (p.y - o.1); }
        if n < 1e-6 { return None }
        c = (x / n, y / n);
        for (p, t) in points.iter().zip(&mut ts) {
            // a step towards the nearest place
            let o = on(c, *t);
            let d = (2. * (1. - *t) * (c.0 - a.x) + 2. * *t * (b.x - c.0), 2. * (1. - *t) * (c.1 - a.y) + 2. * *t * (b.y - c.1));
            *t = (*t + ((p.x - o.0) * d.0 + (p.y - o.1) * d.1) / (d.0 * d.0 + d.1 * d.1).max(1e-3)).clamp(0., 1.);
        }
    }
    let off = points.iter().zip(&ts).map(|(p, t)| { let o = on(c, *t); (p.x - o.0).hypot(p.y - o.1) }).fold(0., f32::max);
    if off > long * 0.045 { return None }
    let n = (long / 5.).ceil().clamp(8., 2000.) as i32;
    Some((0..=n).map(|i| { let p = on(c, i as f32 / n as f32); at(p.0, p.1) }).collect())
}

/// A line at whole 15°, an ellipse a circle, a box a square, three corners all alike; an arc stays.
pub fn even(v: &[Sample]) -> Vec<Sample> {
    let (Some(a), Some(b)) = (v.first(), v.last()) else { return vec![] };
    let closed = (a.x - b.x).hypot(a.y - b.y) < 1.;
    if !closed {
        let l = (b.x - a.x).hypot(b.y - a.y).max(1e-3);
        if v.iter().any(|p| ((b.x - a.x) * (a.y - p.y) - (a.x - p.x) * (b.y - a.y)).abs() / l > 1.) { return v.to_vec() }
        let k = PI / 12.;
        let g = (b.y - a.y).atan2(b.x - a.x);
        let by = (g / k).round() * k - g;
        return v.iter().map(|p| { let (x, y) = crate::geom::turn(p.x - a.x, p.y - a.y, by); Sample { x: a.x + x, y: a.y + y, ..*p } }).collect()
    }
    // how its area spreads about its middle; made the same every way, as large as before
    let (mut m, mut sx, mut sy, mut xx, mut xy, mut yy) = (0f64, 0f64, 0f64, 0f64, 0f64, 0f64);
    for i in 0..v.len() {
        let (p, q) = (&v[i], &v[(i + 1) % v.len()]);
        let (x0, y0, x1, y1) = ((p.x - a.x) as f64, (p.y - a.y) as f64, (q.x - a.x) as f64, (q.y - a.y) as f64);
        let c = x0 * y1 - x1 * y0;
        m += c / 2.; sx += (x0 + x1) * c / 6.; sy += (y0 + y1) * c / 6.;
        xx += (x0 * x0 + x0 * x1 + x1 * x1) * c / 12.; yy += (y0 * y0 + y0 * y1 + y1 * y1) * c / 12.;
        xy += (x0 * y1 + 2. * x0 * y0 + 2. * x1 * y1 + x1 * y0) * c / 24.;
    }
    if m.abs() < 1. { return v.to_vec() }
    let (cx, cy) = (sx / m, sy / m);
    let (xx, xy, yy) = (xx / m - cx * cx, xy / m - cx * cy, yy / m - cy * cy);
    let g = 0.5 * (2. * xy).atan2(xx - yy);
    let (s, c) = g.sin_cos();
    let (p, q) = (xx * c * c + 2. * xy * s * c + yy * s * s, xx * s * s - 2. * xy * s * c + yy * c * c);
    if p <= 0. || q <= 0. { return v.to_vec() }
    let k = (p / q).powf(0.25);
    v.iter().map(|o| {
        let (x, y) = ((o.x - a.x) as f64 - cx, (o.y - a.y) as f64 - cy);
        let (u, w) = ((x * c + y * s) / k, (y * c - x * s) * k);
        Sample { x: a.x + (cx + u * c - w * s) as f32, y: a.y + (cy + u * s + w * c) as f32, ..*o }
    }).collect()
}
/// Four corners that are nearly a box are one; one that nearly stands level does.
fn level(v: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    if v.len() != 4 { return v }
    let side = |i: usize| { let (p, q) = (v[i], v[(i + 1) % 4]); (q.0 - p.0, q.1 - p.1) };
    let square = (0..4).all(|i| { let (a, b) = (side(i), side((i + 1) % 4)); ((a.0 * b.0 + a.1 * b.1) / (a.0.hypot(a.1) * b.0.hypot(b.1)).max(1.)).abs() < 0.26 });
    if !square { return v }
    let (cx, cy) = (v.iter().map(|p| p.0).sum::<f32>() / 4., v.iter().map(|p| p.1).sum::<f32>() / 4.);
    let (a, c) = (side(0), side(2));
    let mut g = (a.1 - c.1).atan2(a.0 - c.0);
    let near = (g / (PI / 2.)).round() * (PI / 2.);
    if (g - near).abs() < 0.12 { g = near; }
    let len = |i: usize, j: usize| { let (a, b) = (side(i), side(j)); (a.0.hypot(a.1) + b.0.hypot(b.1)) / 4. };
    let (w, h) = (len(0, 2), len(1, 3));
    let spin = { let (a, b) = (side(0), side(1)); (a.0 * b.1 - a.1 * b.0).signum() };
    [(-w, -h), (w, -h), (w, h), (-w, h)].iter().map(|(x, y)| { let (x, y) = crate::geom::turn(*x, *y * spin, g); (cx + x, cy + y) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wobbly(v: impl Iterator<Item = (f32, f32)>) -> Vec<Sample> { v.enumerate().map(|(i, (x, y))| Sample { p: 0.5, ..at(x + (i as f32 * 1.7).sin() * 1.5, y + (i as f32 * 2.3).cos() * 1.5) }).collect() }
    #[test]
    fn a_shaky_line_is_straight_and_ends_where_it_did() {
        let v = meant(&wobbly((0..80).map(|i| (i as f32 * 4., i as f32 * 2.)))).unwrap();
        let (a, b) = (v[0], v[v.len() - 1]);
        assert!((b.x - 316.).abs() < 3. && (b.y - 158.).abs() < 3.);
        assert!(v.iter().all(|p| ((b.x - a.x) * (a.y - p.y) - (a.x - p.x) * (b.y - a.y)).abs() / 350. < 0.1));
        assert!((v[5].p - 0.5).abs() < 1e-3);
    }
    #[test]
    fn a_shaky_round_is_a_circle() {
        let v = meant(&wobbly((0..=120).map(|i| { let g = i as f32 / 120. * TAU; (200. + 100. * g.cos(), 200. + 95. * g.sin()) }))).unwrap();
        let r: Vec<f32> = v.iter().map(|p| (p.x - 200.).hypot(p.y - 200.)).collect();
        assert!(r.iter().all(|r| (r - r_mean(&v)).abs() < 3.), "{r:?}");
        fn r_mean(v: &[Sample]) -> f32 { v.iter().map(|p| (p.x - 200.).hypot(p.y - 200.)).sum::<f32>() / v.len() as f32 }
    }
    #[test]
    fn a_dented_round_is_a_circle_and_an_egg_stays_long() {
        let ratio = |v: &[Sample]| { let s = |f: fn(&Sample) -> f32| v.iter().map(f).fold(f32::MIN, f32::max) - v.iter().map(f).fold(f32::MAX, f32::min); s(|p| p.x) / s(|p| p.y) };
        let round = |rx: f32, ry: f32| (0..=120).map(move |i| { let g = i as f32 / 120. * TAU; let k = 1. + 0.1 * (g * 5.).sin() + 0.08 * (g * 3.).cos(); (200. + rx * k * g.cos(), 200. + ry * k * g.sin()) });
        assert!((ratio(&meant(&wobbly(round(100., 93.))).unwrap()) - 1.).abs() < 0.02);
        assert!(ratio(&meant(&wobbly(round(150., 90.))).unwrap()) > 1.4);
    }
    #[test]
    fn a_shaky_box_is_a_box() {
        let c = [(50., 50.), (250., 56.), (246., 180.), (46., 176.)];
        let v = meant(&wobbly((0..160).map(|i| { let k = i / 40; let t = (i % 40) as f32 / 40.; let (p, q): ((f32, f32), (f32, f32)) = (c[k], c[(k + 1) % 4]); (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t) }))).unwrap();
        // level: every point is on one of two heights or widths
        let (x0, x1) = (v.iter().map(|p| p.x).fold(f32::MAX, f32::min), v.iter().map(|p| p.x).fold(f32::MIN, f32::max));
        let (y0, y1) = (v.iter().map(|p| p.y).fold(f32::MAX, f32::min), v.iter().map(|p| p.y).fold(f32::MIN, f32::max));
        assert!(v.iter().all(|p| (p.x - x0).abs() < 0.1 || (p.x - x1).abs() < 0.1 || (p.y - y0).abs() < 0.1 || (p.y - y1).abs() < 0.1));
        assert!((x1 - x0 - 200.).abs() < 14. && (y1 - y0 - 122.).abs() < 14.);
    }
    #[test]
    fn a_shaky_bend_is_one_even_arc() {
        let v = meant(&wobbly((0..90).map(|i| { let g = PI + i as f32 / 89. * PI * 0.7; (300. + 150. * g.cos(), 300. + 150. * g.sin()) }))).unwrap();
        assert!((v[0].x - 150.).abs() < 3. && v.len() > 20);
        // turns one way only
        let turns: Vec<f32> = v.windows(3).map(|w| (w[1].x - w[0].x) * (w[2].y - w[1].y) - (w[1].y - w[0].y) * (w[2].x - w[1].x)).collect();
        assert!(turns.iter().all(|t| *t > 0.));
        assert_eq!(even(&v), v);
    }
    #[test]
    fn made_even_an_ellipse_is_a_circle_and_a_box_a_square() {
        let v = even(&outline(Form::Ellipse, (100., 100.), (300., 180.), false, false, 0.4));
        let (x, y) = (v[1..].iter().map(|p| p.x).sum::<f32>() / (v.len() - 1) as f32, v[1..].iter().map(|p| p.y).sum::<f32>() / (v.len() - 1) as f32);
        let r: Vec<f32> = v.iter().map(|p| (p.x - x).hypot(p.y - y)).collect();
        let (lo, hi) = (r.iter().copied().fold(f32::MAX, f32::min), r.iter().copied().fold(0., f32::max));
        assert!(hi / lo < 1.06, "{lo} {hi}");
        let v = even(&outline(Form::Rect, (0., 0.), (200., 50.), false, false, 0.));
        let (w, h) = (v.iter().map(|p| p.x).fold(f32::MIN, f32::max) - v.iter().map(|p| p.x).fold(f32::MAX, f32::min), v.iter().map(|p| p.y).fold(f32::MIN, f32::max) - v.iter().map(|p| p.y).fold(f32::MAX, f32::min));
        assert!((w - 100.).abs() < 0.5 && (h - 100.).abs() < 0.5, "{w} {h}");
        let l = even(&outline(Form::Line, (0., 0.), (100., 4.), false, false, 0.));
        assert!(l.last().unwrap().y.abs() < 0.01);
    }
    #[test]
    fn handwriting_stays_as_written() {
        assert!(meant(&wobbly((0..100).map(|i| (i as f32 * 3., 60. * (i as f32 * 0.2).sin())))).is_none());
        assert!(meant(&[at(0., 0.), at(1., 1.)]).is_none());
    }
    #[test]
    fn pulled_shapes_keep_to_their_box() {
        for f in [Form::Rect, Form::Ellipse, Form::Triangle, Form::Diamond, Form::Star] {
            let v = outline(f, (10., 20.), (110., 70.), false, false, 0.);
            assert!(v.iter().all(|p| p.x > 9.9 && p.x < 110.1 && p.y > 19.9 && p.y < 70.1), "{f:?}");
            let e = outline(f, (0., 0.), (50., 10.), true, true, 0.);
            assert!(e.iter().any(|p| p.y < -39.));
        }
        let l = outline(Form::Line, (0., 0.), (100., 8.), true, false, 0.);
        assert!(l.last().unwrap().y.abs() < 1e-3);
        assert!(outline(Form::Arrow, (0., 0.), (100., 0.), false, false, 0.).iter().any(|p| p.y < -10.));
    }
}
