//! A picture pulled out of its rectangle: by its four corners (as if seen at an angle), or by
//! sixteen points of a net laid over it.

use crate::doc::half;
use crate::geom::{Affine, Rect};
use crate::tile::{Key, Pixels, Px, T, TU, Tile, keys_in, rect_of};
use rayon::prelude::*;
use rustc_hash::FxHashMap;
use std::sync::Arc;

type P = (f32, f32);

#[derive(Clone, Debug, PartialEq)]
pub enum Bend {
    /// Left top, right top, right bottom, left bottom.
    Corners([P; 4]),
    /// Four rows of four, which the picture goes through.
    Net([P; 16]),
}

/// The corners' own places on the picture, 0–1.
const UNIT: [P; 4] = [(0., 0.), (1., 0.), (1., 1.), (0., 1.)];

/// How the unit square goes onto four corners. None: no eye could see it so (a corner pulled past the others).
fn seen(q: &[P; 4]) -> Option<[f32; 8]> {
    let (dx1, dx2, dx3) = (q[1].0 - q[2].0, q[3].0 - q[2].0, q[0].0 - q[1].0 + q[2].0 - q[3].0);
    let (dy1, dy2, dy3) = (q[1].1 - q[2].1, q[3].1 - q[2].1, q[0].1 - q[1].1 + q[2].1 - q[3].1);
    let det = dx1 * dy2 - dx2 * dy1;
    if det.abs() < 1e-3 { return None }
    let (g, h) = ((dx3 * dy2 - dx2 * dy3) / det, (dx1 * dy3 - dx3 * dy1) / det);
    if [1. + g, 1. + h, 1. + g + h].iter().any(|w| *w < 0.02) { return None }
    Some([q[1].0 - q[0].0 + g * q[1].0, q[3].0 - q[0].0 + h * q[3].0, q[0].0, q[1].1 - q[0].1 + g * q[1].1, q[3].1 - q[0].1 + h * q[3].1, q[0].1, g, h])
}
/// The curve through four points at 0, ⅓, ⅔ and 1: how much each has to say at `t`.
fn through(t: f32) -> [f32; 4] {
    let (a, b, c, d) = (t, t - 1. / 3., t - 2. / 3., t - 1.);
    [-4.5 * b * c * d, 13.5 * a * c * d, -13.5 * a * b * d, 4.5 * a * b * c]
}

impl Bend {
    /// A picture of `w` × `h` as it lies at `at`.
    pub fn of(at: &Affine, w: f32, h: f32) -> Bend { Bend::Corners(UNIT.map(|(u, v)| at.at(u * w, v * h))) }
    pub fn net(&self) -> Bend { match self { Bend::Net(_) => self.clone(), _ => { let f = self.map(); Bend::Net(std::array::from_fn(|i| f((i % 4) as f32 / 3., (i / 4) as f32 / 3.))) } } }
    fn map(&self) -> Box<dyn Fn(f32, f32) -> P + Sync + '_> {
        match self {
            Bend::Corners(q) => match seen(q) {
                Some(m) => Box::new(move |u, v| { let w = m[6] * u + m[7] * v + 1.; ((m[0] * u + m[1] * v + m[2]) / w, (m[3] * u + m[4] * v + m[5]) / w) }),
                None => Box::new(move |u, v| { let l = |a: P, b: P, t: f32| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t); l(l(q[0], q[1], u), l(q[3], q[2], u), v) }),
            },
            Bend::Net(p) => Box::new(move |u, v| {
                let (a, b) = (through(u), through(v));
                let mut o = (0., 0.);
                for (i, p) in p.iter().enumerate() { let k = a[i % 4] * b[i / 4]; o.0 += p.0 * k; o.1 += p.1 * k; }
                o
            }),
        }
    }
    /// Where the picture's `u`, `v` (0–1) is.
    pub fn at(&self, u: f32, v: f32) -> P { self.map()(u, v) }
    /// The points one can pull.
    pub fn points(&self) -> &[P] { match self { Bend::Corners(p) => p, Bend::Net(p) => p } }
    pub fn pull(&mut self, i: usize, to: P) { let p: &mut [P] = match self { Bend::Corners(p) => p, Bend::Net(p) => p }; if let Some(p) = p.get_mut(i) { *p = to; } }
    pub fn moved(mut self, m: &Affine) -> Bend { let p: &mut [P] = match &mut self { Bend::Corners(p) => p, Bend::Net(p) => p }; for q in p { *q = m.at(q.0, q.1); } self }
    pub fn corners(&self) -> [P; 4] { UNIT.map(|(u, v)| self.at(u, v)) }
    /// Its outline, `n` steps a side.
    pub fn rim(&self, n: usize) -> Vec<P> { let f = self.map(); (0..4 * n).map(|i| { let (a, b, t) = (UNIT[i / n], UNIT[(i / n + 1) % 4], (i % n) as f32 / n as f32); f(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t) }).collect() }

    /// The picture's pixels on the canvas.
    pub fn lay(&self, px: &[Px], w: u32, h: u32) -> Pixels {
        const N: usize = 40;
        let f = self.map();
        // how large it ends up, for halving first
        let q = self.rim(16);
        let area = (0..q.len()).map(|i| { let (a, b) = (q[i], q[(i + 1) % q.len()]); a.0 * b.1 - b.0 * a.1 }).sum::<f32>().abs() / 2.;
        let (mut src, mut sw, mut sh) = (std::borrow::Cow::Borrowed(px), w as usize, h as usize);
        while area < 0.25 * (sw * sh) as f32 && sw > 1 && sh > 1 { let next = half(&src, sw, sh); (src, sw, sh) = (next.into(), sw / 2, sh / 2); }
        let (fw, fh) = (sw as f32, sh as f32);
        // one pixel beyond the rim, where it fades out
        let along = |i: usize, l: f32| -1. + (l + 2.) * i as f32 / N as f32;
        let net: Vec<P> = (0..(N + 1) * (N + 1)).map(|i| f(along(i % (N + 1), fw) / fw, along(i / (N + 1), fh) / fh)).collect();
        struct Tri { p: [P; 3], back: Affine, r: Rect }
        let most = Rect::new(-20_000, -20_000, 40_000, 40_000);
        let mut tris = Vec::with_capacity(N * N * 2);
        for y in 0..N {
            for x in 0..N {
                let c = |dx: usize, dy: usize| (net[(y + dy) * (N + 1) + x + dx], (along(x + dx, fw), along(y + dy, fh)));
                for t in [[c(0, 0), c(1, 0), c(1, 1)], [c(0, 0), c(1, 1), c(0, 1)]] {
                    let (o, a, b) = (t[0], t[1], t[2]);
                    // from the canvas back into the picture
                    let on = Affine { a: a.0.0 - o.0.0, b: a.0.1 - o.0.1, c: b.0.0 - o.0.0, d: b.0.1 - o.0.1, e: o.0.0, f: o.0.1 };
                    if on.det().abs() < 1e-6 || !on.det().is_finite() { continue }
                    let of = Affine { a: a.1.0 - o.1.0, b: a.1.1 - o.1.1, c: b.1.0 - o.1.0, d: b.1.1 - o.1.1, e: o.1.0, f: o.1.1 };
                    let p = [o.0, a.0, b.0];
                    let r = Rect::around(p).grow(1).and(&most);
                    if !r.is_empty() { tris.push(Tri { p, back: of.of(&on.back()), r }); }
                }
            }
        }
        let mut on: FxHashMap<Key, Vec<usize>> = FxHashMap::default();
        for (i, t) in tris.iter().enumerate() { for k in keys_in(&t.r) { on.entry(k).or_default().push(i); } }
        let get = |x: i32, y: i32| -> [f32; 4] { if x < 0 || y < 0 || x >= sw as i32 || y >= sh as i32 { [0.; 4] } else { src[y as usize * sw + x as usize].map(|v| v as f32) } };
        let tiles = on.into_par_iter().filter_map(|(k, which)| {
            let tr = rect_of(k);
            let mut t = Tile::of([0; 4]);
            let mut any = false;
            for i in which {
                let Tri { p, back, r } = &tris[i];
                let r = r.and(&tr);
                let side = |a: P, b: P, x: f32, y: f32| (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0);
                let s = side(p[0], p[1], p[2].0, p[2].1).signum();
                for y in r.y0..r.y1 {
                    for x in r.x0..r.x1 {
                        let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
                        // a hair over the side, so that no seam shows
                        if (0..3).any(|i| side(p[i], p[(i + 1) % 3], cx, cy) * s < -0.02) { continue }
                        let (u, v) = back.at(cx, cy);
                        let (u, v) = (u - 0.5, v - 0.5);
                        let (x0, y0) = (u.floor(), v.floor());
                        let (fx, fy) = (u - x0, v - y0);
                        let (x0, y0) = (x0 as i32, y0 as i32);
                        let (a, b, c, d) = (get(x0, y0), get(x0 + 1, y0), get(x0, y0 + 1), get(x0 + 1, y0 + 1));
                        let c: Px = std::array::from_fn(|i| { let (p, q) = (a[i] + (b[i] - a[i]) * fx, c[i] + (d[i] - c[i]) * fx); (p + (q - p) * fy + 0.5) as u8 });
                        if c[3] > 0 { any = true; t.0[((y - tr.y0) * T + x - tr.x0) as usize] = c; }
                    }
                }
            }
            debug_assert_eq!(t.0.len(), TU * TU);
            any.then(|| (k, Arc::new(t)))
        }).collect();
        Pixels { tiles, blank: [0; 4] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const RED: Px = [255, 0, 0, 255];
    const BLUE: Px = [0, 0, 255, 255];
    /// Red at the left, blue at the right.
    fn two(w: u32, h: u32) -> Vec<Px> { (0..w * h).map(|i| if i % w < w / 2 { RED } else { BLUE }).collect() }
    #[test]
    fn left_as_it_lies_it_is_the_same_picture() {
        let at = Affine::shift(30., 40.);
        let b = Bend::of(&at, 100., 60.);
        for b in [b.net(), b] {
            let px = b.lay(&two(100, 60), 100, 60);
            assert_eq!((px.at(35, 45), px.at(120, 95), px.at(80, 70)), (RED, BLUE, BLUE));
            assert_eq!(px.bounds(), Rect::new(30, 40, 130, 100));
            assert!(px.read(&Rect::new(31, 41, 129, 99)).iter().all(|p| p[3] == 255), "a seam");
        }
    }
    #[test]
    fn seen_at_an_angle_the_middle_moves_to_the_far_side() {
        // the right side further away
        let b = Bend::Corners([(0., 0.), (100., 30.), (100., 70.), (0., 100.)]);
        let m = b.at(0.5, 0.5);
        assert!(m.0 > 60. && (m.1 - 50.).abs() < 1e-3, "{m:?}");
        assert!(b.corners().iter().zip(b.points()).all(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1) < 1e-2));
        // a corner pulled over the others still gives something
        assert!(!Bend::Corners([(0., 0.), (100., 0.), (20., 20.), (0., 100.)]).lay(&two(50, 50), 50, 50).tiles.is_empty());
    }
    #[test]
    fn a_net_goes_through_its_points() {
        let mut b = Bend::of(&Affine::ID, 90., 90.).net();
        b.pull(5, (44., 20.));
        let p = b.at(1. / 3., 1. / 3.);
        assert!((p.0 - 44.).abs() < 1e-3 && (p.1 - 20.).abs() < 1e-3);
        assert!(b.at(1., 1.) == (90., 90.) || (b.at(1., 1.).0 - 90.).abs() < 1e-3);
        let m = b.clone().moved(&Affine::shift(5., 0.));
        assert!((m.at(1. / 3., 1. / 3.).0 - 49.).abs() < 1e-3);
    }
}
