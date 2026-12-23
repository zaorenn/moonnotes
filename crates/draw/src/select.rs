//! What part of the canvas is worked on: a mask made from a shape, a loop drawn
//! freely or a colour, and the bucket, which fills what the same search finds.

use crate::geom::Rect;
use crate::tile::{Mask, Px, T, keys_in, rect_of};
use rayon::prelude::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Join { #[default] New, Add, Cut, Both }

/// `a` with `b`.
pub fn join(a: Option<&Mask>, b: Mask, how: Join, canvas: &Rect) -> Option<Mask> {
    let out = match (a, how) {
        (None, Join::Cut | Join::Both) if a.is_none() && how == Join::Cut => return None,
        (None, _) | (_, Join::New) => b,
        (Some(a), _) => {
            let mut out = Mask::new(0);
            for k in keys_in(canvas) {
                if a.get(k).is_none() && a.blank == 0 && b.get(k).is_none() { continue }
                let (at, bt) = (a.get(k), b.get(k));
                let t = out.edit(k);
                for i in 0..t.0.len() {
                    let (p, q) = (at.map_or(a.blank, |t| t.0[i]), bt.map_or(b.blank, |t| t.0[i]));
                    t.0[i] = match how { Join::Add => p.max(q), Join::Cut => p.min(255 - q), _ => p.min(q) };
                }
            }
            out.tidy(keys_in(canvas));
            out
        }
    };
    (!out.tiles.is_empty() || out.blank != 0).then_some(out)
}

/// The inside of a closed loop, its edge smooth (even-odd, four lines a pixel).
pub fn polygon(points: &[(f32, f32)], canvas: &Rect) -> Mask {
    let mut m = Mask::new(0);
    if points.len() < 3 { return m }
    let r = Rect::around(points.iter().copied()).and(canvas);
    if r.is_empty() { return m }
    const SUB: i32 = 4;
    let w = r.w() as usize;
    let rows: Vec<Vec<u8>> = (r.y0..r.y1).into_par_iter().map(|y| {
        let mut sum = vec![0f32; w + 1];
        for s in 0..SUB {
            let sy = y as f32 + (s as f32 + 0.5) / SUB as f32;
            let mut xs: Vec<f32> = vec![];
            for i in 0..points.len() {
                let ((ax, ay), (bx, by)) = (points[i], points[(i + 1) % points.len()]);
                if (ay <= sy) != (by <= sy) { xs.push(ax + (sy - ay) / (by - ay) * (bx - ax)); }
            }
            xs.sort_by(f32::total_cmp);
            for p in xs.chunks_exact(2) {
                let (a, b) = ((p[0] - r.x0 as f32).clamp(0., w as f32), (p[1] - r.x0 as f32).clamp(0., w as f32));
                if b <= a { continue }
                let (ia, ib) = (a as usize, b as usize);
                if ia == ib { sum[ia] += b - a; continue }
                sum[ia] += ia as f32 + 1. - a;
                for v in &mut sum[ia + 1..ib] { *v += 1.; }
                sum[ib] += b - ib as f32;
            }
        }
        sum[..w].iter().map(|v| (v / SUB as f32 * 255. + 0.5).min(255.) as u8).collect()
    }).collect();
    m.write(&r, &rows.concat());
    m
}
pub fn rectangle(a: (f32, f32), b: (f32, f32), canvas: &Rect) -> Mask { polygon(&[a, (b.0, a.1), b, (a.0, b.1)], canvas) }
pub fn ellipse(a: (f32, f32), b: (f32, f32), canvas: &Rect) -> Mask {
    let (cx, cy, rx, ry) = ((a.0 + b.0) / 2., (a.1 + b.1) / 2., (a.0 - b.0).abs() / 2., (a.1 - b.1).abs() / 2.);
    let n = ((rx + ry) as usize).clamp(24, 720);
    polygon(&(0..n).map(|i| { let t = std::f32::consts::TAU * i as f32 / n as f32; (cx + rx * t.cos(), cy + ry * t.sin()) }).collect::<Vec<_>>(), canvas)
}

/// How the bucket and the wand look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Near {
    /// How different a colour may be, 0–1.
    pub tolerance: f32,
    /// Lines with holes up to this many pixels still hold the paint.
    pub gap: i32,
    /// Pixels further than what was found, so no light rim is left by a line.
    pub grow: i32,
    /// Only what touches, or that colour everywhere.
    pub touching: bool,
}
impl Default for Near { fn default() -> Self { Near { tolerance: 0.2, gap: 0, grow: 1, touching: true } } }

/// The pixels of `px` (of `r`) like the one at `(x, y)`.
pub fn like(px: &[Px], r: &Rect, x: i32, y: i32, near: &Near) -> Mask {
    let mut m = Mask::new(0);
    if !r.has(x, y) { return m }
    let (w, h) = (r.w() as usize, r.h() as usize);
    let from = px[(y - r.y0) as usize * w + (x - r.x0) as usize];
    let cut = (near.tolerance.clamp(0., 1.) * 255. * 1.8) as i32;
    let same: Vec<bool> = px.par_iter().map(|p| (0..4).map(|i| (p[i] as i32 - from[i] as i32).abs()).max().unwrap_or(0) * 2 <= cut + 1).collect();
    let mut found = if !near.touching { same } else {
        let seed = (x - r.x0, y - r.y0);
        if near.gap <= 0 { flood(&same, w, h, seed) } else {
            // the paint can't pass where the walls are closer than the gap: search away from them, then come back to the walls
            let walls: Vec<f32> = same.iter().map(|s| if *s { 0. } else { 1. }).collect();
            let far = crate::effects::distance(&walls, w, h);
            let g = near.gap as f32 / 2.;
            let open: Vec<bool> = far.iter().map(|d| *d > g).collect();
            let i = seed.1 as usize * w + seed.0 as usize;
            if !open[i] { flood(&same, w, h, seed) } else {
                let core = flood(&open, w, h, seed);
                let from: Vec<f32> = core.iter().map(|c| if *c { 1. } else { 0. }).collect();
                let d = crate::effects::distance(&from, w, h);
                same.iter().zip(d).map(|(s, d)| *s && d <= g + 1.).collect()
            }
        }
    };
    let mut soft: Vec<u8> = found.iter().map(|f| if *f { 255 } else { 0 }).collect();
    if near.grow > 0 {
        let a: Vec<f32> = found.drain(..).map(|f| if f { 1. } else { 0. }).collect();
        let d = crate::effects::distance(&a, w, h);
        soft = d.iter().map(|d| ((near.grow as f32 - d + 0.5).clamp(0., 1.) * 255.) as u8).collect();
    }
    m.write(r, &soft);
    m
}
fn flood(open: &[bool], w: usize, h: usize, seed: (i32, i32)) -> Vec<bool> {
    let mut out = vec![false; w * h];
    let mut todo = vec![seed];
    while let Some((x, y)) = todo.pop() {
        let row = y as usize * w;
        if out[row + x as usize] || !open[row + x as usize] { continue }
        let (mut a, mut b) = (x as usize, x as usize);
        while a > 0 && open[row + a - 1] && !out[row + a - 1] { a -= 1; }
        while b + 1 < w && open[row + b + 1] && !out[row + b + 1] { b += 1; }
        out[row + a..=row + b].fill(true);
        for ny in [y - 1, y + 1] {
            if ny < 0 || ny >= h as i32 { continue }
            let r = ny as usize * w;
            let mut on = false;
            for i in a..=b { let q = open[r + i] && !out[r + i]; if q && !on { todo.push((i as i32, ny)); } on = q; }
        }
    }
    out
}

pub fn invert(m: &Mask, canvas: &Rect) -> Mask {
    let mut out = Mask::new(0);
    for k in keys_in(canvas) {
        let (t, tr) = (m.get(k), rect_of(k));
        let o = out.edit(k);
        for i in 0..o.0.len() { let (x, y) = (tr.x0 + i as i32 % T, tr.y0 + i as i32 / T); if canvas.has(x, y) { o.0[i] = 255 - t.map_or(m.blank, |t| t.0[i]); } }
    }
    out.tidy(keys_in(canvas));
    out
}
/// Bigger (or, under 0, smaller) by `by` pixels, or with a soft edge that wide.
pub fn reshape(m: &Mask, by: f32, soft: f32, canvas: &Rect) -> Mask {
    let r = m.bounds().grow(by.max(0.).ceil() as i32 + soft.ceil() as i32 * 2 + 2).and(canvas);
    if r.is_empty() { return m.clone() }
    let mut a: Vec<f32> = m.read(&r).into_iter().map(|v| v as f32 / 255.).collect();
    let (w, h) = (r.w() as usize, r.h() as usize);
    if by != 0. { a = crate::effects::distance(&a, w, h).into_iter().map(|d| (by - d + 0.5).clamp(0., 1.)).collect(); }
    crate::effects::blur_plane(&mut a, w, h, soft);
    let mut out = Mask::new(0);
    out.write(&r, &a.into_iter().map(|v| (v * 255. + 0.5) as u8).collect::<Vec<_>>());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    const C: Rect = Rect { x0: 0, y0: 0, x1: 400, y1: 300 };
    #[test]
    fn shapes_are_filled_and_joined() {
        let a = rectangle((10., 10.), (50., 50.), &C);
        assert_eq!(a.bounds(), Rect::new(10, 10, 50, 50));
        let half = rectangle((10.5, 10.), (20., 20.), &C);
        assert_eq!((half.at(10, 15), half.at(11, 15)), (128, 255));
        let b = join(Some(&a), rectangle((40., 40.), (90., 90.), &C), Join::Add, &C).unwrap();
        assert_eq!((b.at(80, 80), b.at(20, 20), b.at(80, 20)), (255, 255, 0));
        let c = join(Some(&a), rectangle((40., 0.), (90., 90.), &C), Join::Cut, &C).unwrap();
        assert_eq!((c.at(45, 20), c.at(20, 20)), (0, 255));
        assert!(join(Some(&a), a.clone(), Join::Cut, &C).is_none());
        let e = ellipse((0., 0.), (100., 60.), &C);
        assert_eq!((e.at(50, 30), e.at(3, 3)), (255, 0));
        let i = invert(&a, &C);
        assert_eq!((i.at(20, 20), i.at(399, 299), i.at(400, 299)), (0, 255, 0));
    }
    #[test]
    fn a_leaky_ring_holds_when_the_gap_is_closed() {
        // a black frame with a hole of 4 in its right side
        let px: Vec<Px> = (0..400 * 300).map(|i| { let (x, y) = (i % 400, i / 400); let on = (50..150).contains(&x) && (50..150).contains(&y) && !((53..147).contains(&x) && (53..147).contains(&y)); if on && !(x >= 147 && (98..102).contains(&y)) { [0, 0, 0, 255] } else { [255; 4] } }).collect();
        let near = Near { grow: 0, ..Near::default() };
        assert_eq!(like(&px, &C, 100, 100, &near).at(300, 200), 255);
        let m = like(&px, &C, 100, 100, &Near { gap: 8, ..near });
        assert_eq!((m.at(300, 200), m.at(100, 60), m.at(54, 54)), (0, 255, 255));
        // one pixel under the line, no more
        let m = like(&px, &C, 100, 100, &Near { gap: 8, grow: 1, ..near });
        assert_eq!((m.at(52, 100), m.at(50, 100)), (255, 0));
        let m = like(&px, &C, 100, 100, &Near { touching: false, ..near });
        assert_eq!((m.at(300, 200), m.at(51, 100)), (255, 0));
    }
    #[test]
    fn a_selection_grows_shrinks_and_softens() {
        let a = rectangle((100., 100.), (200., 200.), &C);
        assert_eq!(reshape(&a, 5., 0., &C).at(96, 150), 255);
        assert_eq!(reshape(&a, -5., 0., &C).at(102, 150), 0);
        let s = reshape(&a, 0., 20., &C);
        assert!((100..156).contains(&s.at(100, 150)) && s.at(150, 150) == 255);
    }
}
