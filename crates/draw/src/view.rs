//! What a viewport shows of a canvas: anywhere, any size, turned and mirrored,
//! worked out on the CPU a screen tile at a time, so a stroke redraws only the
//! screen tiles it crosses.

use crate::compose::{Composer, LEVELS};
use crate::geom::{Affine, Rect};
use crate::tile::{Key, Mask, Px, T, TU, Tile, keys_in};
use std::sync::Arc;

/// Where one looks: the canvas point in the middle, device pixels per canvas pixel,
/// the turn in radians and whether it is seen in a mirror.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View { pub cx: f32, pub cy: f32, pub zoom: f32, pub angle: f32, pub flip: bool, pub w: f32, pub h: f32 }

pub const ZOOMS: (f32, f32) = (0.02, 64.);

impl View {
    pub fn new(w: f32, h: f32) -> View { View { cx: 0., cy: 0., zoom: 1., angle: 0., flip: false, w, h } }
    /// Canvas → screen (device pixels from the viewport's corner).
    pub fn map(&self) -> Affine {
        Affine::shift(self.w / 2., self.h / 2.).of(&Affine::scale(if self.flip { -1. } else { 1. }, 1.)).of(&Affine::turn(self.angle)).of(&Affine::scale(self.zoom, self.zoom)).of(&Affine::shift(-self.cx, -self.cy))
    }
    pub fn to_canvas(&self, x: f32, y: f32) -> (f32, f32) { self.map().back().at(x, y) }
    pub fn to_screen(&self, x: f32, y: f32) -> (f32, f32) { self.map().at(x, y) }
    /// The whole canvas with `pad` device pixels around it.
    pub fn fit(&mut self, w: i32, h: i32, pad: f32) {
        let (s, c) = (self.angle.sin().abs(), self.angle.cos().abs());
        let (rw, rh) = (w as f32 * c + h as f32 * s, w as f32 * s + h as f32 * c);
        self.zoom = ((self.w - 2. * pad).max(16.) / rw.max(1.)).min((self.h - 2. * pad).max(16.) / rh.max(1.)).clamp(ZOOMS.0, ZOOMS.1);
        (self.cx, self.cy) = (w as f32 / 2., h as f32 / 2.);
    }
    /// Zooms by `by`, the canvas point under `(x, y)` staying there.
    pub fn zoom_at(&mut self, x: f32, y: f32, by: f32) {
        let p = self.to_canvas(x, y);
        self.zoom = (self.zoom * by).clamp(ZOOMS.0, ZOOMS.1);
        self.hold(p, x, y);
    }
    /// Turns by `by` around the canvas point under `(x, y)`.
    pub fn turn_at(&mut self, x: f32, y: f32, by: f32) {
        let p = self.to_canvas(x, y);
        self.angle = (self.angle + by + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        self.hold(p, x, y);
    }
    pub fn flip_at(&mut self, x: f32, y: f32) { let p = self.to_canvas(x, y); self.flip = !self.flip; self.hold(p, x, y); }
    /// Puts canvas point `p` under `(x, y)`.
    fn hold(&mut self, p: (f32, f32), x: f32, y: f32) { let q = self.to_canvas(x, y); self.cx += p.0 - q.0; self.cy += p.1 - q.1; }
    pub fn pan(&mut self, dx: f32, dy: f32) { let (a, b) = (self.to_canvas(0., 0.), self.to_canvas(dx, dy)); self.cx -= b.0 - a.0; self.cy -= b.1 - a.1; }
    /// The halving a look from this far reads.
    pub fn level(&self) -> usize { ((1. / self.zoom).log2() + 0.15).floor().clamp(0., LEVELS as f32 - 1.) as usize }
    /// The canvas pixels a screen rectangle shows.
    pub fn canvas_rect(&self, r: &Rect) -> Rect { self.map().back().rect(r).grow(2) }
    /// The tiles of `level()` a screen rectangle reads.
    pub fn keys(&self, r: &Rect, canvas: &Rect) -> Vec<Key> {
        let n = self.level();
        let c = self.canvas_rect(r).grow(2 << n).and(canvas);
        if c.is_empty() { return vec![] }
        keys_in(&Rect::new(c.x0 >> n, c.y0 >> n, ((c.x1 - 1) >> n) + 1, ((c.y1 - 1) >> n) + 1)).collect()
    }
}

/// The colours around and behind the canvas, straight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look { pub desk: [u8; 3], pub checks: [[u8; 3]; 2], pub edge: [u8; 3] }
impl Default for Look { fn default() -> Self { Look { desk: [58, 58, 64], checks: [[255, 255, 255], [225, 225, 228]], edge: [30, 30, 34] } } }

/// Dense access to a level's tiles around one screen tile.
struct Near<'a> { x0: i32, y0: i32, w: i32, h: i32, tiles: Vec<Option<&'a Tile<Px>>> }
impl<'a> Near<'a> {
    fn new(c: &'a Composer, n: usize, keys: &[Key]) -> Near<'a> {
        let (x0, y0) = (keys.iter().map(|k| k.0).min().unwrap_or(0), keys.iter().map(|k| k.1).min().unwrap_or(0));
        let (x1, y1) = (keys.iter().map(|k| k.0).max().unwrap_or(-1), keys.iter().map(|k| k.1).max().unwrap_or(-1));
        let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
        let tiles = (0..w * h).map(|i| c.tile(n, (x0 + i % w, y0 + i / w)).map(|t: &Arc<Tile<Px>>| &**t)).collect();
        Near { x0, y0, w, h, tiles }
    }
    fn tile(&self, x: i32, y: i32) -> Option<&'a Tile<Px>> {
        let (kx, ky) = ((x >> 8) - self.x0, (y >> 8) - self.y0);
        if kx < 0 || ky < 0 || kx >= self.w || ky >= self.h { return None }
        self.tiles[(ky * self.w + kx) as usize]
    }
    fn at(&self, x: i32, y: i32) -> u32 { self.tile(x, y).map_or(0, |t| u32::from_le_bytes(t.0[((y & 255) as usize) * TU + (x & 255) as usize])) }
    /// The four pixels from `(x, y)` on, kept inside `0..=w` and `0..=h`.
    fn four(&self, x: i32, y: i32, w: i32, h: i32) -> [u32; 4] {
        if x >= 0 && y >= 0 && x < w && y < h && x & 255 != 255 && y & 255 != 255 {
            let Some(t) = self.tile(x, y) else { return [0; 4] };
            let i = ((y & 255) as usize) * TU + (x & 255) as usize;
            let (p, q) = (&t.0[i..i + 2], &t.0[i + TU..i + TU + 2]);
            return [p[0], p[1], q[0], q[1]].map(u32::from_le_bytes)
        }
        let (x0, x1, y0, y1) = (x.clamp(0, w), (x + 1).clamp(0, w), y.clamp(0, h), (y + 1).clamp(0, h));
        [self.at(x0, y0), self.at(x1, y0), self.at(x0, y1), self.at(x1, y1)]
    }
}
const _: () = assert!(T == 256);

/// Two colours at once, `f` of 256 on the way from one to the other.
fn between(a: u32, b: u32, f: u32) -> u32 {
    const M: u32 = 0x00ff_00ff;
    let g = 256 - f;
    let lo = ((a & M) * g + (b & M) * f + 0x0080_0080) >> 8 & M;
    let hi = ((a >> 8 & M) * g + (b >> 8 & M) * f + 0x0080_0080) & !M;
    lo | hi
}

/// Draws the screen rectangle `r` into `out` (BGRA, solid). The tiles of `view.keys` must be ready.
/// `ants`: a selection whose edge is drawn dashed, and how far the dashes have crept.
pub fn draw(c: &Composer, view: &View, r: &Rect, look: &Look, ants: Option<(&Mask, i32)>, out: &mut [u8]) {
    let Some(doc) = c.doc() else { return };
    let (cw, ch) = (doc.w as f32, doc.h as f32);
    let n = view.level();
    let keys = view.keys(r, &doc.rect());
    let near = Near::new(c, n, &keys);
    let k = 1. / (1 << n) as f32;
    let (lw, lh) = (((doc.w - 1) >> n).max(0), ((doc.h - 1) >> n).max(0));
    let back = view.map().back();
    // canvas pixels of this level per screen pixel
    let step = k / view.zoom;
    let crisp = 1. / step;
    let taps: &[(f32, f32)] = if step > 1.12 { &[(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)] } else { &[(0., 0.)] };
    let desk = [look.desk[2], look.desk[1], look.desk[0], 255];
    let w = r.w() as usize;
    let one = |u: f32, v: f32| -> u32 {
        // the middle of a pixel is at .5
        let (u, v) = (u - 0.5, v - 0.5);
        let (x, y) = (u.floor(), v.floor());
        let (mut fx, mut fy) = (u - x, v - y);
        // enlarged: whole pixels with smooth seams
        if crisp > 1.5 { let s = |f: f32| ((f - 0.5) * crisp + 0.5).clamp(0., 1.); (fx, fy) = (s(fx), s(fy)); }
        let (fx, fy) = ((fx * 256.) as u32, (fy * 256.) as u32);
        let [a, b, c, d] = near.four(x as i32, y as i32, lw, lh);
        if a == b && a == c && a == d { return a }
        between(between(a, b, fx), between(c, d, fx), fy)
    };
    let taps = taps.iter().map(|(tx, ty)| (back.a * tx + back.c * ty, back.b * tx + back.d * ty)).collect::<Vec<_>>();
    for y in 0..r.h() {
        for x in 0..r.w() {
            let o = &mut out[(y as usize * w + x as usize) * 4..][..4];
            let (sx, sy) = ((r.x0 + x) as f32 + 0.5, (r.y0 + y) as f32 + 0.5);
            let (u, v) = back.at(sx, sy);
            // how much of this screen pixel the canvas covers
            let edge = u.min(cw - u).min(v).min(ch - v) * view.zoom + 0.5;
            if edge <= 0. { o.copy_from_slice(&desk); continue }
            let p = if taps.len() == 1 { one(u * k, v * k) } else {
                let (mut lo, mut hi) = (0x0002_0002, 0x0002_0002);
                for (du, dv) in &taps { let q = one((u + du) * k, (v + dv) * k); lo += q & 0x00ff_00ff; hi += q >> 8 & 0x00ff_00ff; }
                (lo >> 2 & 0x00ff_00ff) | (hi >> 2 & 0x00ff_00ff) << 8
            };
            let mut p = p.to_le_bytes().map(|v| v as u32);
            if p[3] < 255 {
                let g = look.checks[(((r.x0 + x) >> 3) + ((r.y0 + y) >> 3)).rem_euclid(2) as usize];
                let a = 255 - p[3];
                for i in 0..3 { p[i] += (g[i] as u32 * a + 127) / 255; }
            }
            let mut c = [p[2].min(255) as u8, p[1].min(255) as u8, p[0].min(255) as u8, 255];
            if let Some((m, creep)) = ants {
                let on = |x: f32, y: f32| { let (u, v) = back.at(x, y); u >= 0. && v >= 0. && u < cw && v < ch && m.at(u.floor() as i32, v.floor() as i32) >= 128 };
                let here = on(sx, sy);
                if here && !(on(sx - 1., sy) && on(sx + 1., sy) && on(sx, sy - 1.) && on(sx, sy + 1.)) {
                    let dark = (r.x0 + x + r.y0 + y + creep).rem_euclid(8) < 4;
                    c = if dark { [20, 20, 20, 255] } else { [255, 255, 255, 255] };
                }
            }
            if edge < 1. { for i in 0..3 { c[i] = (c[i] as f32 * edge + desk[i] as f32 * (1. - edge)) as u8; } }
            o.copy_from_slice(&c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::{Doc, Kind, Layer};
    fn shot(d: &Doc, v: &View, r: Rect) -> Vec<[u8; 4]> {
        let mut c = Composer::default();
        c.update(d);
        c.ready(v.level(), v.keys(&r, &d.rect()));
        let mut out = vec![0; (r.w() * r.h() * 4) as usize];
        draw(&c, v, &r, &Look::default(), None, &mut out);
        out.chunks(4).map(|p| [p[2], p[1], p[0], p[3]]).collect()
    }
    fn doc() -> Doc {
        let mut d = Doc::new(400, 200);
        let mut l = Layer::new("a", Kind::Paint);
        l.pixels.write(&Rect::new(0, 0, 200, 200), &[[255, 0, 0, 255]; 40_000]);
        d.layers = vec![std::sync::Arc::new(l)];
        d
    }
    #[test]
    fn a_point_stays_under_the_pointer() {
        let mut v = View::new(800., 600.);
        v.fit(400, 200, 0.);
        assert_eq!(v.zoom, 2.);
        let p = v.to_canvas(100., 150.);
        v.zoom_at(100., 150., 1.7);
        v.turn_at(100., 150., 0.6);
        v.flip_at(100., 150.);
        let q = v.to_canvas(100., 150.);
        assert!((p.0 - q.0).abs() < 1e-2 && (p.1 - q.1).abs() < 1e-2);
        let s = v.to_screen(p.0, p.1);
        assert!((s.0 - 100.).abs() < 1e-1 && (s.1 - 150.).abs() < 1e-1);
        let before = v.to_screen(10., 10.);
        v.pan(13., -7.);
        let after = v.to_screen(10., 10.);
        assert!((after.0 - before.0 - 13.).abs() < 1e-2 && (after.1 - before.1 + 7.).abs() < 1e-2);
    }
    #[test]
    fn it_shows_the_canvas_from_near_afar_and_turned() {
        let d = doc();
        for (zoom, angle, flip) in [(1., 0., false), (5., 0., false), (0.3, 0., false), (0.3, 1., false), (1.4, -2., true)] {
            let mut v = View::new(300., 300.);
            (v.cx, v.cy, v.zoom, v.angle, v.flip) = (200., 100., zoom, angle, flip);
            let px = shot(&d, &v, Rect::new(0, 0, 300, 300));
            for (x, y, want) in [(150., 50., [255, 0, 0, 255]), (250., 150., [255, 255, 255, 255])] {
                let (sx, sy) = v.to_screen(x, y);
                if sx < 0. || sy < 0. || sx >= 300. || sy >= 300. { continue }
                assert_eq!(px[sy as usize * 300 + sx as usize], want, "zoom {zoom} turn {angle}");
            }
        }
    }
    #[test]
    fn beside_the_canvas_is_the_desk_and_clear_shows_checks() {
        let mut d = doc();
        d.paper = None;
        let mut v = View::new(500., 300.);
        (v.cx, v.cy) = (200., 100.);
        let px = shot(&d, &v, Rect::new(0, 0, 500, 300));
        assert_eq!(px[0], [58, 58, 64, 255]);
        let (x, y) = v.to_screen(300., 100.);
        let row = &px[y as usize * 500 + x as usize..][..16];
        assert!(row.contains(&[255, 255, 255, 255]) && row.contains(&[225, 225, 228, 255]));
    }
}
