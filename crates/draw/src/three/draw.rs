//! A scene drawn into pixels, on the processor's every core: what one sees at each point is found
//! first, tile by tile, then shaded once. Shadows come from a picture of the depths as the light
//! sees them; contours from where depths, directions or parts break off.

use super::math::*;
use super::model::{Look, Model, Texture};
use super::{Camera, Eye, Light, Shade, Style};
use crate::tile::Px;
use rayon::prelude::*;

/// A point of the surface as posed, in the world and on the picture.
#[derive(Clone, Copy, Default)]
struct Dot { p: V3, n: V3, uv: [f32; 2], x: f32, y: f32, w: f32 }

/// The figures as they stand: every point in place. For drawing and for finding what a pointer is on.
#[derive(Default)]
pub struct Shape { dots: Vec<Dot>, tris: Vec<Tri>, pub lo: V3, pub hi: V3 }
#[derive(Clone, Copy)]
struct Tri { v: [u32; 3], figure: u16, look: u16, part: u32 }
pub struct Hit { pub figure: usize, pub bone: usize, pub at: V3, pub far: f32 }

/// A figure to be drawn: its model and every bone's place in the world.
pub struct Stood<'a> { pub model: &'a Model, pub places: Vec<M4>, pub color: [u8; 3], /// Where an expression puts the points of a part, and how much of each look is seen.
    moved: rustc_hash::FxHashMap<u32, Vec<V3>>, cover: Vec<f32> }
impl<'a> Stood<'a> {
    pub fn new(model: &'a Model, places: Vec<M4>, color: [u8; 3], face: &[(usize, f32)]) -> Stood<'a> {
        let mut s = Stood { model, places, color, moved: Default::default(), cover: model.looks.iter().map(|l| if l.hidden { 0. } else { l.color[3] }).collect() };
        for (i, k) in face {
            let Some(m) = model.morphs.get(*i) else { continue };
            for (p, n, v) in &m.moves { s.moved.entry(*p).or_insert_with(|| model.parts[*p as usize].pos.clone())[*n as usize] += *v * *k; }
            for (l, a) in &m.shows { if let Some(c) = s.cover.get_mut(*l as usize) { *c = (*c + a * k).clamp(0., 1.); } }
        }
        s
    }
    fn gone(&self, look: usize) -> bool { self.cover.get(look).is_some_and(|c| *c < 0.004) }
}

impl Shape {
    pub fn of(v: &[Stood]) -> Shape {
        let mut s = Shape { lo: V3::ONE * f32::MAX, hi: V3::ONE * f32::MIN, ..Shape::default() };
        let mut count = 0u32;
        for (f, st) in v.iter().enumerate() {
            for (np, p) in st.model.parts.iter().enumerate() {
                if st.gone(p.look) { continue }
                let pos = st.moved.get(&(np as u32)).unwrap_or(&p.pos);
                let ms: Vec<M4> = p.bones.iter().map(|(b, m)| st.places[*b] * *m).collect();
                // a surface's direction is not stretched as its points are
                let ns: Vec<M4> = ms.iter().map(|m| { let k = m.det().signum() / m.det().abs().max(1e-20).powf(2. / 3.); M4 { x: m.y.cross(m.z) * k, y: m.z.cross(m.x) * k, z: m.x.cross(m.y) * k, t: V3::ZERO } }).collect();
                let base = s.dots.len() as u32;
                s.dots.par_extend((0..p.pos.len()).into_par_iter().with_min_len(4096).map(|i| {
                    let (j, w) = (p.joints[i], p.weights[i]);
                    let (mut q, mut n) = (V3::ZERO, V3::ZERO);
                    for k in 0..4 { if w[k] > 0. { let m = &ms[j[k] as usize]; q += m.at(pos[i]) * w[k]; n += ns[j[k] as usize].dir(p.nor[i]) * w[k]; } }
                    Dot { p: q, n: n.unit(), uv: p.uv[i], ..Dot::default() }
                }));
                let flip = ms.first().is_some_and(|m| m.det() < 0.);
                s.tris.extend(p.tri.iter().map(|t| Tri { v: if flip { [t[0] + base, t[2] + base, t[1] + base] } else { t.map(|i| i + base) }, figure: f as u16, look: p.look as u16, part: count }));
                count += 1;
            }
        }
        let (lo, hi) = s.dots.par_chunks(8192).map(|c| c.iter().fold((s.lo, s.hi), |b, d| (b.0.min(d.p), b.1.max(d.p)))).reduce(|| (s.lo, s.hi), |a, b| (a.0.min(b.0), a.1.max(b.1)));
        (s.lo, s.hi) = (lo, hi);
        s
    }
    pub fn is_empty(&self) -> bool { self.tris.is_empty() }

    /// The nearest surface a ray meets, and which bone holds it most there.
    pub fn hit(&self, v: &[Stood], from: V3, dir: V3) -> Option<Hit> {
        let best = self.tris.par_iter().enumerate().with_min_len(4096).filter_map(|(i, t)| {
            let [a, b, c] = t.v.map(|i| self.dots[i as usize].p);
            let (e1, e2) = (b - a, c - a);
            let h = dir.cross(e2);
            let d = e1.dot(h);
            if d.abs() < 1e-12 { return None }
            let s = from - a;
            let u = s.dot(h) / d;
            if !(-1e-5..=1.00001).contains(&u) { return None }
            let q = s.cross(e1);
            let w = dir.dot(q) / d;
            if w < -1e-5 || u + w > 1.00001 { return None }
            let far = e2.dot(q) / d;
            (far > 1e-3).then_some((far, i, u, w))
        }).min_by(|a, b| a.0.total_cmp(&b.0))?;
        let (far, i, u, w) = best;
        let t = self.tris[i];
        // the triangle's own part and points again
        let (mut n, mut base) = (0u32, 0u32);
        for (f, st) in v.iter().enumerate() {
            for p in &st.model.parts {
                if st.gone(p.look) { continue }
                if n == t.part && f == t.figure as usize {
                    let mut sum: Vec<(usize, f32)> = vec![];
                    for (k, share) in t.v.iter().zip([1. - u - w, u, w]) {
                        let i = (*k - base) as usize;
                        let (j, g) = (p.joints.get(i)?, p.weights.get(i)?);
                        for c in 0..4 { if g[c] > 0. { let b = p.bones[j[c] as usize].0; match sum.iter_mut().find(|e| e.0 == b) { Some(e) => e.1 += g[c] * share, None => sum.push((b, g[c] * share)) } } }
                    }
                    let bone = sum.into_iter().max_by(|a, b| a.1.total_cmp(&b.1))?.0;
                    return Some(Hit { figure: f, bone, at: from + dir * far, far });
                }
                n += 1;
                base += p.pos.len() as u32;
            }
        }
        None
    }
}

/// Divides by 1, 2, 3 and 4: a tile holds whole pixels however finely they are looked at.
const TILE: usize = 48;
const NEAR: f32 = 0.03;
const NONE: u32 = u32::MAX;

/// A triangle ready to be filled: its edges as `a·x + b·y + c`, growing inwards, 1 at the far corner.
#[derive(Clone, Copy)]
struct Fill { e: [[f32; 3]; 3], w: [f32; 3], t: u32, box_: [i32; 4], /// How much of the texture one step on the picture crosses.
    step: f32, back: bool }

fn fills(dots: &[Dot], tris: &[Tri], w: i32, h: i32, both: &(dyn Fn(&Tri) -> bool + Sync)) -> Vec<Fill> {
    tris.par_iter().enumerate().with_min_len(2048).filter_map(|(i, t)| {
        let d = t.v.map(|i| dots[i as usize]);
        if d.iter().any(|d| d.w <= 0.) { return None }
        let (x, y) = (d.map(|d| d.x as f64), d.map(|d| d.y as f64));
        let area = (x[1] - x[0]) * (y[2] - y[0]) - (x[2] - x[0]) * (y[1] - y[0]);
        // y grows downwards here: what faces us runs the other way about
        if area.abs() < 1e-9 || (area > 0. && !both(t)) { return None }
        let b = [x[0].min(x[1]).min(x[2]).floor() as i32, y[0].min(y[1]).min(y[2]).floor() as i32, x[0].max(x[1]).max(x[2]).ceil() as i32, y[0].max(y[1]).max(y[2]).ceil() as i32];
        let b = [b[0].max(0), b[1].max(0), b[2].min(w), b[3].min(h)];
        if b[0] >= b[2] || b[1] >= b[3] { return None }
        let e = std::array::from_fn(|k| {
            let (p, q) = ((k + 1) % 3, (k + 2) % 3);
            let (a, bb) = ((y[p] - y[q]) / area, (x[q] - x[p]) / area);
            [a as f32, bb as f32, (-(a * x[p] + bb * y[p])) as f32]
        });
        let uv = d.map(|d| d.uv);
        let over = ((uv[1][0] - uv[0][0]) * (uv[2][1] - uv[0][1]) - (uv[2][0] - uv[0][0]) * (uv[1][1] - uv[0][1])).abs();
        Some(Fill { e, w: d.map(|d| d.w), t: i as u32, box_: b, step: (over as f64 / area.abs()).sqrt() as f32, back: area > 0. })
    }).collect()
}

fn bins(f: &[Fill], tw: usize, th: usize) -> Vec<Vec<u32>> {
    let mut v = vec![vec![]; tw * th];
    for (i, f) in f.iter().enumerate() { for ty in f.box_[1] as usize / TILE..=(f.box_[3] as usize - 1) / TILE { for tx in f.box_[0] as usize / TILE..=(f.box_[2] as usize - 1) / TILE { v[ty * tw + tx].push(i as u32); } } }
    v
}

/// The nearest triangle at each point of tile (tx, ty): its number, and how near (1 / depth).
fn fill_tile(list: &[u32], f: &[Fill], tx: usize, ty: usize, z: &mut [f32], id: &mut [u32], seen: &mut impl FnMut(&Fill, f32, f32) -> bool) {
    let (ox, oy) = ((tx * TILE) as i32, (ty * TILE) as i32);
    let t = TILE as i32;
    for n in list {
        let f = &f[*n as usize];
        let (x0, x1, y0, y1) = ((f.box_[0] - ox).max(0), (f.box_[2] - ox).min(t), (f.box_[1] - oy).max(0), (f.box_[3] - oy).min(t));
        // counted from the tile's corner: exact however large the picture
        let c: [f32; 3] = std::array::from_fn(|k| f.e[k][2] + f.e[k][0] * (ox as f32 + 0.5) + f.e[k][1] * (oy as f32 + 0.5));
        let near = |a: f32, b: f32, c: f32| a * f.w[0] + b * f.w[1] + c * f.w[2];
        let dw = near(f.e[0][0], f.e[1][0], f.e[2][0]);
        for y in y0..y1 {
            let row: [f32; 3] = std::array::from_fn(|k| c[k] + f.e[k][1] * y as f32);
            // where along the row it begins and ends
            let (mut a, mut b) = (x0, x1);
            for k in 0..3 {
                let s = f.e[k][0];
                if s.abs() < 1e-12 { if row[k] < 0. { b = a; } continue }
                let cut = -row[k] / s;
                if s > 0. { a = a.max(cut.ceil().clamp(-1e6, 1e6) as i32); } else { b = b.min(cut.floor().clamp(-1e6, 1e6) as i32 + 1); }
            }
            if a >= b { continue }
            let mut w = near(row[0], row[1], row[2]) + dw * a as f32;
            let at = (y * t) as usize;
            for x in a..b {
                let i = at + x as usize;
                if w >= z[i] && w > 0. && seen(f, (ox + x) as f32 + 0.5, (oy + y) as f32 + 0.5) { z[i] = w; id[i] = *n; }
                w += dw;
            }
        }
    }
}

// ---------------------------------------------------------------- shadows

/// The scene's depths as the light sees them.
struct Dark { side: usize, z: Vec<f32>, x: V3, y: V3, dir: V3, mid: V3, k: f32, far: f32 }
impl Dark {
    fn of(s: &Shape, looks: &(dyn Fn(&Tri) -> bool + Sync), dir: V3, side: usize) -> Dark {
        let mid = (s.lo + s.hi) / 2.;
        let r = ((s.hi - s.lo).len() / 2.).max(0.05) * 1.02;
        let x = dir.cross(if dir.y.abs() > 0.95 { V3::X } else { V3::Y }).unit();
        let y = x.cross(dir);
        let k = side as f32 / (2. * r);
        let mut d = Dark { side, z: vec![], x, y, dir, mid, k, far: 2. * r };
        let dots: Vec<Dot> = s.dots.par_iter().map(|q| { let (x, y, w) = d.to(q.p); Dot { x, y, w, ..Dot::default() } }).collect();
        let n = side as i32;
        let f = fills(&dots, &s.tris, n, n, &|_| true);
        let tw = side.div_ceil(TILE);
        let b = bins(&f, tw, tw);
        let mut z = vec![0f32; side * side];
        // tile rows apart, each a band of the picture
        z.par_chunks_mut(side * TILE).enumerate().for_each(|(ty, band)| {
            let (mut tz, mut id) = (vec![0f32; TILE * TILE], vec![NONE; TILE * TILE]);
            for tx in 0..tw {
                let list = &b[ty * tw + tx];
                if list.is_empty() { continue }
                tz.fill(0.);
                fill_tile(list, &f, tx, ty, &mut tz, &mut id, &mut |t, _, _| looks(&s.tris[t.t as usize]));
                for y in 0..band.len() / side { let w = TILE.min(side - tx * TILE); band[y * side + tx * TILE..][..w].copy_from_slice(&tz[y * TILE..][..w]); }
            }
        });
        d.z = z;
        d
    }
    /// Where a point is on it; nearer the light is more (all above 0).
    fn to(&self, p: V3) -> (f32, f32, f32) { let q = p - self.mid; let h = self.side as f32 / 2.; (h + q.dot(self.x) * self.k, h - q.dot(self.y) * self.k, 1.5 - q.dot(self.dir) / self.far) }
    /// How much light gets to `p` on a surface looking along `n`: 0–1, soft at the edge.
    fn lit(&self, p: V3, n: V3) -> f32 {
        let texel = 1. / self.k;
        // off the picture nothing stands in the way
        let q = p - self.mid;
        if q.dot(self.x).abs().max(q.dot(self.y).abs()) * self.k > self.side as f32 / 2. + 4. { return 1. }
        let slope = 1. - n.dot(-self.dir).clamp(0., 1.);
        let (x, y, w) = self.to(p + n * (texel * (1.2 + 2.5 * slope)));
        let w = w + texel * 1.2 / self.far;
        let (x, y) = (x - 0.5, y - 0.5);
        let (ix, iy, fx, fy) = (x.floor() as i32, y.floor() as i32, x - x.floor(), y - y.floor());
        let n = self.side as i32;
        let open = |x: i32, y: i32| if x < 0 || y < 0 || x >= n || y >= n { 1. } else if self.z[(y * n + x) as usize] <= w { 1. } else { 0. };
        // 3 × 3, each softened between its texels
        let (wx, wy) = ([1. - fx, 1., 1., fx], [1. - fy, 1., 1., fy]);
        let mut s = 0.;
        for j in 0..4 { for i in 0..4 { s += open(ix - 1 + i as i32, iy - 1 + j as i32) * wx[i] * wy[j]; } }
        s / 9.
    }
}

// ---------------------------------------------------------------- colour

pub(super) fn to_linear() -> &'static [f32; 256] { static T: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new(); T.get_or_init(|| std::array::from_fn(|i| { let v = i as f32 / 255.; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } })) }
fn to_srgb() -> &'static [u8] { static T: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new(); T.get_or_init(|| (0..=4096).map(|i| { let v = i as f32 / 4096.; ((if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1. / 2.4) - 0.055 }) * 255. + 0.5) as u8 }).collect()) }

/// The texture's colour (straight, as it is in the file) where `uv` points, from the halving whose dots are about a pixel.
fn sample(t: &Texture, uv: [f32; 2], step: f32) -> [f32; 4] {
    let level = (step * t.mips[0].w.max(t.mips[0].h) as f32).max(1.).log2().clamp(0., (t.mips.len() - 1) as f32);
    let m = &t.mips[level as usize];
    let (x, y) = ((uv[0] - uv[0].floor()) * m.w as f32 - 0.5, (uv[1] - uv[1].floor()) * m.h as f32 - 0.5);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let at = |x: i32, y: i32| m.px[y.rem_euclid(m.h as i32) as usize * m.w + x.rem_euclid(m.w as i32) as usize];
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (a, b, c, d) = (at(ix, iy), at(ix + 1, iy), at(ix, iy + 1), at(ix + 1, iy + 1));
    std::array::from_fn(|k| (a[k] as f32 * (1. - fx) + b[k] as f32 * fx) * (1. - fy) + (c[k] as f32 * (1. - fx) + d[k] as f32 * fx) * fy)
}

/// Everything a drawing of the scene is made from.
pub struct Job<'a> {
    pub v: &'a [Stood<'a>],
    pub camera: &'a Camera,
    /// The camera over the picture (`Scene::eye`).
    pub eye: Eye,
    pub light: &'a Light,
    pub style: &'a Style,
    pub w: usize,
    pub h: usize,
    /// Points looked at along a pixel's side: 1 while a hand is at it, 2 for good.
    pub fine: usize,
}

/// What is at a point of the picture, for the contours.
#[derive(Clone, Copy, Default)]
struct Mark { near: f32, n: [i8; 3], figure: u8, look: u16 }

/// The scene as `w` × `h` premultiplied pixels, clear where there is nothing.
pub fn draw(job: &Job, shape: &mut Shape) -> Vec<Px> {
    let k = job.fine.clamp(1, 4);
    let (w, h) = (job.w * k, job.h * k);
    if w == 0 || h == 0 { return vec![] }
    let eye = job.eye.finer(k as f32);
    // onto the picture; what is behind the near edge is cut off
    shape.dots.par_iter_mut().with_min_len(8192).for_each(|d| { let (x, y, z) = eye.to(d.p); if z >= NEAR { (d.x, d.y, d.w) = (x, y, 1. / z); } else { d.w = -1.; } });
    let (whole_dots, whole_tris) = (shape.dots.len(), shape.tris.len());
    cut_near(shape, &eye);
    let looks = |t: &Tri| &job.v[t.figure as usize].model.looks[t.look as usize];
    let f = fills(&shape.dots, &shape.tris, w as i32, h as i32, &|t| looks(t).both_sides);
    let (tw, th) = (w.div_ceil(TILE), h.div_ceil(TILE));
    let b = bins(&f, tw, th);
    let toward = job.light.toward(job.camera);
    let only_lines = job.style.shade == Shade::Lines;
    let dark = (job.light.shadow && !shape.is_empty() && !only_lines && job.style.shade != Shade::Flat).then(|| Dark::of(shape, &|t| !looks(t).clear, -toward, if k > 1 { 2048 } else { 1024 }));
    let lines = job.style.lines > 0.;
    let paint = Paint { job, eye: &eye, shape, dark: dark.as_ref(), toward, pixel: k as f32 / eye.k };

    // how much of what is behind a point hides
    let cover = |t: &Tri, f: &Fill, q: &Dot| { let st = &job.v[t.figure as usize]; st.cover[t.look as usize] * st.model.looks[t.look as usize].texture.and_then(|i| st.model.textures.get(i)).map_or(1., |t| sample(t, q.uv, f.step)[3] / 255.) };

    let (n, lut) = ((k * k) as f32, to_srgb());
    let mut out = vec![[0u8; 4]; job.w * job.h];
    // a few rows of tiles at a time, so a large sheet takes no large memory; for the contours one row more to each side
    let rows = (8_000_000 / (w * TILE)).max(4);
    for (slab, out) in out.chunks_mut(job.w * rows * TILE / k).enumerate() {
        let (first, last) = (slab * rows, ((slab + 1) * rows).min(th));
        let (from, to) = if lines { (first.saturating_sub(1), (last + 1).min(th)) } else { (first, last) };
        let mut marks: Vec<Mark> = if lines { vec![Mark::default(); w * ((to * TILE).min(h) - from * TILE)] } else { vec![] };
        let band = |s: &mut Scratch, ty: usize, out: Option<&mut [Px]>, marks: &mut [Mark]| {
            let Scratch { z, id, px, over } = s;
            px.fill([0.; 4]);
            for tx in 0..tw {
                z.fill(0.);
                id.fill(NONE);
                fill_tile(&b[ty * tw + tx], &f, tx, ty, z, id, &mut |f, x, y| {
                    let tri = &shape.tris[f.t as usize];
                    let l = looks(tri);
                    // holes in leaves, hair and lashes: a texture's clear places
                    if l.cut.is_none() && !l.clear { return true }
                    let a = cover(tri, f, &paint.at(f, x, y));
                    a >= l.cut.unwrap_or(0.97)
                });
                // what is seen through, over what stands behind it, in the model's own order
                let thin = !only_lines && out.is_some() && b[ty * tw + tx].iter().any(|i| looks(&shape.tris[f[*i as usize].t as usize]).clear);
                if thin {
                    over.fill([0.; 4]);
                    let list: Vec<u32> = b[ty * tw + tx].iter().copied().filter(|i| looks(&shape.tris[f[*i as usize].t as usize]).clear).collect();
                    let (mut z, mut id) = (z.clone(), vec![NONE; TILE * TILE]);
                    fill_tile(&list, &f, tx, ty, &mut z, &mut id, &mut |f, x, y| {
                        let q = paint.at(f, x, y);
                        let a = cover(&shape.tris[f.t as usize], f, &q);
                        if !(0.01..0.97).contains(&a) { return false }
                        let c = paint.shade(f, &q);
                        let o = &mut over[(y as usize - ty * TILE) * TILE + x as usize - tx * TILE];
                        for k in 0..3 { o[k] = o[k] * (1. - a) + c[k] * a; }
                        o[3] = o[3] * (1. - a) + a;
                        a > 0.5
                    });
                }
                for y in 0..TILE.min(h - ty * TILE) {
                    for x in 0..TILE.min(w - tx * TILE) {
                        let i = y * TILE + x;
                        let gx = tx * TILE + x;
                        let (fx, fy) = (gx as f32 + 0.5, (ty * TILE + y) as f32 + 0.5);
                        let c = if id[i] == NONE { if out.is_none() { continue } paint.ground(fx, fy) } else {
                            let f = &f[id[i] as usize];
                            let q = paint.at(f, fx, fy);
                            if lines { let t = &shape.tris[f.t as usize]; marks[y * w + gx] = Mark { near: z[i], n: [(q.n.x * 127.) as i8, (q.n.y * 127.) as i8, (q.n.z * 127.) as i8], figure: (t.figure % 255) as u8 + 1, look: if looks(t).own { u16::MAX } else { t.look } }; }
                            if out.is_none() { continue }
                            if only_lines { [0.; 4] } else { paint.shade(f, &q) }
                        };
                        let c = if thin && over[i][3] > 0. { let v = over[i]; std::array::from_fn(|k| c[k] * (1. - v[3]) + v[k]) } else { c };
                        if c[3] > 0. { let o = &mut px[y / k * job.w + gx / k]; for n in 0..4 { o[n] += c[n]; } }
                    }
                }
            }
            let Some(out) = out else { return };
            for (out, c) in out.iter_mut().zip(px.iter()) {
                if c[3] <= 0. { continue }
                // summed as light, so edges are as bright as they should be
                let a = c[3] / n;
                let s = |v: f32| (lut[((v / c[3]).clamp(0., 1.) * 4096.) as usize] as f32 * a + 0.5) as u8;
                let a = (a * 255. + 0.5) as u8;
                *out = [s(c[0]).min(a), s(c[1]).min(a), s(c[2]).min(a), a];
            }
        };
        let scratch = || Scratch { z: vec![0.; TILE * TILE], id: vec![NONE; TILE * TILE], px: vec![[0.; 4]; job.w * TILE / k], over: vec![[0.; 4]; TILE * TILE] };
        if lines {
            let mut parts: Vec<Option<&mut [Px]>> = (from..to).map(|_| None).collect();
            for (i, p) in out.chunks_mut(job.w * TILE / k).enumerate() { parts[first - from + i] = Some(p); }
            marks.par_chunks_mut(w * TILE).zip(parts).enumerate().for_each_init(scratch, |s, (i, (m, p))| band(s, from + i, p, m));
        } else { out.par_chunks_mut(job.w * TILE / k).enumerate().for_each_init(scratch, |s, (i, p)| band(s, first + i, Some(p), &mut [])); }
        if !lines { continue }
        let ink = contours(&marks, w, k, job, (first - from) * TILE, out.len() / job.w, &eye);
        let lc = job.style.line_color.map(|c| c as f32);
        out.par_iter_mut().zip(&ink).with_min_len(4096).for_each(|(o, g)| if *g > 0. {
            let a = (o[3] as f32 * (1. - g) + 255. * g + 0.5) as u8;
            for n in 0..3 { o[n] = ((o[n] as f32 * (1. - g) + lc[n] * g + 0.5) as u8).min(a); }
            o[3] = a;
        });
    }
    shape.dots.truncate(whole_dots);
    shape.tris.truncate(whole_tris);
    out
}

/// What one worker draws a row of tiles with.
struct Scratch { z: Vec<f32>, id: Vec<u32>, px: Vec<[f32; 4]>, over: Vec<[f32; 4]> }

/// Triangles reaching behind the eye are cut where they come out in front of it.
fn cut_near(s: &mut Shape, eye: &Eye) {
    let cut: Vec<usize> = s.tris.par_iter().enumerate().with_min_len(8192).filter(|(_, t)| { let n = t.v.iter().filter(|i| s.dots[**i as usize].w < 0.).count(); n == 1 || n == 2 }).map(|(i, _)| i).collect();
    for i in cut {
        let t = s.tris[i];
        let d = t.v.map(|i| s.dots[i as usize]);
        let far = d.map(|d| eye.to(d.p).2);
        let mut ring: Vec<Dot> = vec![];
        for k in 0..3 {
            let n = (k + 1) % 3;
            if far[k] >= NEAR { ring.push(d[k]); }
            if (far[k] >= NEAR) != (far[n] >= NEAR) {
                let c = (NEAR * 1.0001 - far[k]) / (far[n] - far[k]);
                let mut q = Dot { p: d[k].p.mix(d[n].p, c), n: d[k].n.mix(d[n].n, c), uv: [d[k].uv[0] + (d[n].uv[0] - d[k].uv[0]) * c, d[k].uv[1] + (d[n].uv[1] - d[k].uv[1]) * c], ..Dot::default() };
                let (x, y, z) = eye.to(q.p);
                (q.x, q.y, q.w) = (x, y, 1. / z.max(NEAR));
                ring.push(q);
            }
        }
        let base = s.dots.len() as u32;
        let n = ring.len() as u32;
        s.dots.extend(ring);
        for k in 2..n { s.tris.push(Tri { v: [base, base + k - 1, base + k], ..t }); }
    }
}

struct Paint<'a> { job: &'a Job<'a>, eye: &'a Eye, shape: &'a Shape, dark: Option<&'a Dark>, toward: V3, /// How wide a pixel is a metre away.
    pixel: f32 }
impl Paint<'_> {
    /// The surface of a triangle where a point of the picture sees it.
    fn at(&self, f: &Fill, x: f32, y: f32) -> Dot {
        let t = self.shape.tris[f.t as usize];
        let d = t.v.map(|i| &self.shape.dots[i as usize]);
        let l: [f32; 3] = std::array::from_fn(|k| (f.e[k][0] * x + f.e[k][1] * y + f.e[k][2]) * f.w[k]);
        let s = 1. / (l[0] + l[1] + l[2]).max(1e-12);
        let l = l.map(|v| v * s);
        let n = (d[0].n * l[0] + d[1].n * l[1] + d[2].n * l[2]).unit();
        Dot { p: d[0].p * l[0] + d[1].p * l[1] + d[2].p * l[2], n: if f.back { -n } else { n }, uv: std::array::from_fn(|k| d[0].uv[k] * l[0] + d[1].uv[k] * l[1] + d[2].uv[k] * l[2]), x, y, w: s }
    }
    fn shade(&self, f: &Fill, q: &Dot) -> [f32; 4] {
        let t = self.shape.tris[f.t as usize];
        let st = &self.job.v[t.figure as usize];
        let l: &Look = &st.model.looks[t.look as usize];
        let lin = to_linear();
        let (style, light) = (self.job.style, self.job.light);
        let own = style.shade == Shade::Clay || l.own;
        let mut base = if own { st.color.map(|c| lin[c as usize]) } else {
            let c = l.color.map(|v| (v.clamp(0., 1.) * 255.) as usize);
            let c = [lin[c[0]], lin[c[1]], lin[c[2]]];
            match l.texture.and_then(|i| st.model.textures.get(i)) { Some(t) => { let p = sample(t, q.uv, f.step); std::array::from_fn(|i| c[i] * lin[p[i] as usize]) } None => c }
        };
        let away = (self.eye.at - q.p).len();
        // the mannequin's own lines: its middle, and round its joints
        if l.guides && style.guides {
            let px = self.pixel * away;
            let half = 0.0016f32.max(px * 0.6);
            // where the measure jumps from one joint's to the next one's there is no line
            let v = t.v.map(|i| self.shape.dots[i as usize].uv);
            let line = |k: usize| { let (lo, hi) = (v[0][k].min(v[1][k]).min(v[2][k]), v[0][k].max(v[1][k]).max(v[2][k])); if hi - lo > 0.03 { 0. } else { 1. - smooth(half, half + px, q.uv[k].abs()) } };
            let g = line(0).max(line(1)) * 0.55;
            for c in &mut base { *c *= 1. - g; }
        }
        if style.shade == Shade::Flat || (l.flat && !own) { return [base[0], base[1], base[2], 1.] }
        let view = (self.eye.at - q.p) / away.max(1e-6);
        let facing = q.n.dot(self.toward);
        let lit = if facing > -0.2 { self.dark.map_or(1., |d| d.lit(q.p, q.n)) } else { 0. };
        let sky = 0.5 + 0.5 * q.n.y;
        let (key, fill) = (light.power, light.fill);
        let k = if style.shade == Shade::Toon {
            // two tones, their border as wide as a pixel or two
            let v = smooth(0.02, 0.07, facing) * smooth(0.45, 0.62, lit);
            return { let (hi, lo) = (1. + 0.1 * (key - 1.), (0.34 + 0.4 * fill).min(0.9)); std::array::from_fn(|i| if i == 3 { 1. } else { base[i] * (lo * [0.94, 0.95, 1.06][i] * (1. - v) + hi * v) }) }
        } else if own {
            // clay: soft across the light's edge, dimmer below, a thin sheen at the rim
            let wrap = ((facing + 0.18) / 1.18).max(0.);
            let half = (self.toward + view).unit();
            let gloss = q.n.dot(half).max(0.).powi(24) * 0.07 * lit;
            let rim = (1. - q.n.dot(view).max(0.)).powi(4) * 0.10;
            // what comes back from behind, so the side in shade has a shape too
            let bounce = (q.n.dot(v3(-self.toward.x, 0.25, -self.toward.z).unit()) * 0.5 + 0.5).powi(2) * 0.26;
            let k = wrap * (0.12 + 0.88 * lit) * 0.98 * key + (0.07 + 0.24 * sky + bounce) * fill;
            return std::array::from_fn(|i| if i == 3 { 1. } else { base[i] * k * [1.02, 1., 0.98][i] + gloss * key + rim * fill * sky })
        } else { ((facing + 0.25) / 1.25).max(0.) * (0.15 + 0.85 * lit) * 0.58 * key + (0.36 + 0.20 * sky) * fill };
        [base[0] * k, base[1] * k, base[2] * k, 1.]
    }
    /// Where nothing stands: the ground's shadow and its squares.
    fn ground(&self, x: f32, y: f32) -> [f32; 4] {
        let (style, only_lines) = (self.job.style, self.job.style.shade == Shade::Lines);
        if !style.grid && (self.dark.is_none() || !style.floor) { return [0.; 4] }
        let (from, dir) = self.eye.ray(x, y);
        if dir.y.abs() < 1e-5 { return [0.; 4] }
        let far = -from.y / dir.y;
        if far <= NEAR || far > 400. { return [0.; 4] }
        let p = from + dir * far;
        let mut o = [0f32; 4];
        if style.floor && !only_lines && from.y > 0. && let Some(d) = self.dark {
            // past what the light sees nothing is in shade
            let a = (1. - d.lit(p, V3::Y)) * 0.42 * self.toward.y.max(0.).sqrt();
            if a > 0. { o = [0.012 * a, 0.012 * a, 0.022 * a, a]; }
        }
        if style.grid {
            // a line's width in the world: a pixel, seen this far and this slanted
            let foot = self.pixel * far;
            let (long, side) = (foot / dir.y.abs().max(0.02), foot);
            let flat = v3(dir.x, 0., dir.z).unit();
            let across = |along: f32| (side * side + (long * along).powi(2)).sqrt();
            let (wx, wz) = (across(flat.x), across(flat.z));
            let line = |v: f32, step: f32, w: f32| { let d = (v / step - (v / step).round()).abs() * step; (1. - (d / w - 0.35).clamp(0., 1.)) * (1. - smooth(step * 0.15, step * 0.45, w)) };
            let fade = 1. - smooth(6., 26., (p - v3(self.job.camera.mid.x, 0., self.job.camera.mid.z)).len());
            let small = line(p.x, 0.5, wx).max(line(p.z, 0.5, wz)) * 0.16;
            let big = line(p.x, 2., wx * 1.2).max(line(p.z, 2., wz * 1.2)) * 0.34;
            let a = small.max(big) * fade;
            // the figure's left-right line reddish, its front-back one bluish
            let (ax, az) = (if p.z.abs() < wz { 0.6 * fade } else { 0. }, if p.x.abs() < wx { 0.6 * fade } else { 0. });
            let (c, a) = if ax > a && ax >= az { ([0.55, 0.09, 0.08], ax) } else if az > a { ([0.06, 0.16, 0.55], az) } else { ([0.12, 0.13, 0.16], a) };
            if a > 0. { for i in 0..3 { o[i] = o[i] * (1. - a) + c[i] * a; } o[3] = o[3] * (1. - a) + a; }
        }
        o
    }
}

/// How much ink each pixel of the slab gets: lines where depth, direction or part breaks off.
/// `skip` rows of marks lie above the slab's first.
fn contours(m: &[Mark], w: usize, k: usize, job: &Job, skip: usize, rows: usize, eye: &Eye) -> Vec<f32> {
    let h = m.len() / w;
    let crease = 0.62;
    // the nearer side of each break, and whether it is an outer one
    let found: Vec<(u32, u32, bool)> = (0..h).into_par_iter().flat_map_iter(|y| {
        let mut v = vec![];
        for x in 0..w {
            let i = y * w + x;
            let a = &m[i];
            for (step, there) in [(1, x + 1 < w), (w, y + 1 < h)] {
                if !there { continue }
                let b = &m[i + step];
                if a.figure == 0 && b.figure == 0 { continue }
                let outer = a.figure != b.figure;
                let edge = outer || a.look != b.look || {
                    let d = (a.n[0] as f32 * b.n[0] as f32 + a.n[1] as f32 * b.n[1] as f32 + a.n[2] as f32 * b.n[2] as f32) / 16129.;
                    // 1 / depth runs straight along a flat piece: how far off that it is
                    let gap = { let back = (i >= step && (step == w || x > 0) && m[i - step].figure == a.figure).then(|| 2. * a.near - m[i - step].near); let ahead = (i + 2 * step < m.len() && (step == w || x + 2 < w) && m[i + 2 * step].figure == b.figure).then(|| 2. * b.near - m[i + 2 * step].near);
                        let g = |p: Option<f32>, q: f32| p.map_or(f32::MAX, |p| (1. / p.max(1e-4) - 1. / q).abs()); g(back, b.near).min(g(ahead, a.near)).min((1. / a.near - 1. / b.near).abs()) };
                    d < crease || gap > 0.006f32.max(5. / a.near.min(b.near) / eye.k)
                };
                if edge { let nearer = if b.near > a.near { i + step } else { i }; v.push(((nearer % w) as u32, (nearer / w) as u32, outer)); }
            }
        }
        v
    }).collect();
    let mut ink = vec![0f32; job.w * rows];
    for (x, y, outer) in found {
        let r = job.style.lines * if outer { 0.62 } else { 0.42 };
        let (cx, cy) = ((x as f32 + 0.5) / k as f32, (y as f32 + 0.5 - skip as f32) / k as f32);
        let (x0, x1) = (((cx - r - 1.).floor().max(0.)) as usize, ((cx + r + 1.).ceil().max(0.) as usize).min(job.w));
        let (y0, y1) = (((cy - r - 1.).floor().max(0.)) as usize, ((cy + r + 1.).ceil().max(0.) as usize).min(rows));
        for py in y0..y1 { for px in x0..x1 {
            let d = ((px as f32 + 0.5 - cx).powi(2) + (py as f32 + 0.5 - cy).powi(2)).sqrt();
            let c = (r + 0.5 - d).clamp(0., 1.) * (r * 2.5).min(1.);
            let o = &mut ink[py * job.w + px];
            if c > *o { *o = c; }
        } }
    }
    ink
}
