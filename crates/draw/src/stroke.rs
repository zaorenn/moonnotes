//! A stroke in the making: samples of the pen are calmed, joined into a curve and
//! laid down as dabs (or, for a hard round pen, as the exact shape between two
//! circles). Paint gathers in a mask of its own and is put onto the layer as it was
//! before, so crossing one's own line doesn't darken it; brushes that move or mix
//! what is there work on the pixels directly.

use crate::blend::{self, Blend};
use crate::brush::{Act, Brush, Grain, Tip};
use crate::geom::{Rect, turn};
use crate::noise;
use crate::tile::{Key, Mask, Pixels, Px, T, TU, keys_in, premul, rect_of};
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};

/// Where the pen is (canvas pixels), how hard it presses (0–1), how far it leans (0 upright – 1 flat) and where to (radians), when (ms).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample { pub x: f32, pub y: f32, pub p: f32, pub lean: f32, pub dir: f32, pub t: f64 }

/// Copies of every stroke.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Mirror { #[default] Off, Upright(f32), Level(f32), Both(f32, f32), Round { x: f32, y: f32, n: u32 } }
impl Mirror {
    /// Each copy: a place and a direction's change.
    fn copies(&self) -> usize { match self { Mirror::Off => 1, Mirror::Upright(_) | Mirror::Level(_) => 2, Mirror::Both(..) => 4, Mirror::Round { n, .. } => (*n).clamp(1, 32) as usize } }
    fn at(&self, i: usize, x: f32, y: f32, a: f32) -> (f32, f32, f32) {
        use std::f32::consts::PI;
        match *self {
            _ if i == 0 => (x, y, a),
            Mirror::Off => (x, y, a),
            Mirror::Upright(m) => (2. * m - x, y, PI - a),
            Mirror::Level(m) => (x, 2. * m - y, -a),
            Mirror::Both(mx, my) => (if i & 1 == 1 { 2. * mx - x } else { x }, if i & 2 == 2 { 2. * my - y } else { y }, match i { 1 => PI - a, 2 => -a, _ => a + PI }),
            Mirror::Round { x: cx, y: cy, n } => { let r = std::f32::consts::TAU * i as f32 / n as f32; let (dx, dy) = turn(x - cx, y - cy, r); (cx + dx, cy + dy, a + r) }
        }
    }
}

/// How heavily the pen moves, over the brush's own calm: whatever the brush.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Weight {
    /// How long the line takes to follow, ms.
    pub lag: f32,
    /// The pen is drawn on a string this long (canvas pixels): what the hand does inside of it is not seen.
    pub string: f32,
    /// How long the pressure takes to follow, ms.
    pub press: f32,
}

/// What the stroke goes onto and how.
#[derive(Clone)]
pub struct Paint { pub color: [u8; 3], pub lock_alpha: bool, pub selection: Option<Mask>, pub mirror: Mirror }

#[derive(Clone, Copy, Debug)]
struct Dab { x: f32, y: f32, r: f32, angle: f32, ry: f32, cap: f32, flow: f32, seed: u32, along: f32, color: [f32; 3], copy: usize }
/// Two circles and what is between them.
#[derive(Clone, Copy)]
struct Bar { a: (f32, f32, f32, f32), b: (f32, f32, f32, f32) }

pub struct Stroke {
    pub brush: Brush,
    pub paint: Paint,
    pub weight: Weight,
    before: Pixels,
    /// The mask being painted instead of a layer's pixels.
    before_mask: Option<Mask>,
    gathered: FxHashMap<Key, Box<[f32]>>,
    /// The calmed samples so far.
    path: Vec<Sample>,
    calm: Option<(Sample, [f32; 2])>,
    /// The hand itself, and the end of the string it pulls.
    last: Option<Sample>,
    towed: Option<Sample>,
    /// Points of `path` already walked.
    walked: usize,
    /// How far along the stroke the next dab is due, and the length walked.
    due: f32,
    long: f32,
    dir: f32,
    dabs: u32,
    seed: u32,
    /// The whole length, once known: the thin end needs it.
    total: Option<f32>,
    carried: Vec<Option<Vec<[f32; 4]>>>,
    picked: Vec<Option<[f32; 4]>>,
    /// Where each pixel was taken from, for brushes that bend: the pixels are read once, from before the stroke, and stay sharp.
    bent: FxHashMap<Key, Box<[[f32; 2]]>>,
    /// The last dab's place, for each copy.
    dabbed: Vec<Option<(f32, f32)>>,
}

/// How far a stroke reached in one go.
pub type Touched = FxHashMap<Key, Rect>;

impl Stroke {
    pub fn new(brush: Brush, paint: Paint, before: &Pixels, seed: u32) -> Stroke {
        let n = paint.mirror.copies();
        Stroke { brush, paint, weight: Weight::default(), before: before.clone(), before_mask: None, gathered: FxHashMap::default(), path: vec![], calm: None, last: None, towed: None, walked: 0, due: 0., long: 0., dir: 0., dabs: 0, seed, total: None, carried: vec![None; n], picked: vec![None; n], bent: FxHashMap::default(), dabbed: vec![None; n] }
    }
    pub fn on_mask(brush: Brush, paint: Paint, before: &Mask, seed: u32) -> Stroke { Stroke { before_mask: Some(before.clone()), ..Stroke::new(brush, paint, &Pixels::default(), seed) } }

    /// The pen moved; the pixels it changed.
    pub fn add(&mut self, s: Sample, px: &mut Pixels) -> Touched { self.calmed(s); let t = self.walk(false); self.lay(t, px) }
    /// Time passed with the pen still: a calmed line catches up.
    pub fn wait(&mut self, t: f64, px: &mut Pixels) -> Touched {
        let Some(l) = self.last else { return Touched::default() };
        if (self.lag() < 1. && self.weight.press < 1.) || t <= l.t { return Touched::default() }
        self.add(Sample { t, ..l }, px)
    }
    /// The pen was lifted.
    pub fn end(&mut self, px: &mut Pixels) -> Touched {
        if let Some(l) = self.last {
            let mut t = l.t;
            // the line ends where the hand did
            self.weight.string = 0.;
            for _ in 0..300 {
                let Some((c, _)) = self.calm else { break };
                if (c.x - l.x).hypot(c.y - l.y) < 0.3 { break }
                t += 6.;
                self.calmed(Sample { t, ..l });
            }
            if self.path.last().is_some_and(|c| (c.x, c.y) != (l.x, l.y)) { self.path.push(Sample { p: self.path.last().map_or(l.p, |c| c.p), ..l }); }
        }
        if self.brush.taper_out > 0. && !self.brush.direct() && self.path.len() > 1 {
            // drawn once more, now that it is known where it ends
            let t: Touched = self.gathered.drain().map(|(k, _)| (k, rect_of(k))).collect();
            self.total = Some(self.path.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum());
            (self.walked, self.due, self.long, self.dabs) = (0, 0., 0., 0);
            let work = self.walk(true);
            let mut t2 = self.lay(work, px);
            for (k, r) in t { if !self.gathered.contains_key(&k) { restore(px, &self.before, k); } t2.entry(k).and_modify(|q| *q = q.or(&r)).or_insert(r); self.flush(px, &[(k, r)].into_iter().collect()); }
            return t2;
        }
        let t = self.walk(true);
        self.lay(t, px)
    }
    /// The same stroke through other points (a line or shape being pulled out).
    pub fn redo(&mut self, points: &[Sample], px: &mut Pixels) -> Touched {
        let old: Touched = self.gathered.drain().map(|(k, _)| (k, rect_of(k))).collect();
        for k in old.keys() { restore(px, &self.before, *k); }
        self.path = points.to_vec();
        (self.walked, self.due, self.long, self.dabs, self.total) = (0, 0., 0., 0, Some(points.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum()));
        let work = self.walk(true);
        let mut t = self.lay(work, px);
        for (k, r) in old { t.entry(k).and_modify(|q| *q = r).or_insert(r); }
        t
    }
    /// The mask as the stroke leaves it (`on_mask`).
    pub fn masked(&self) -> Option<Mask> {
        let mut m = self.before_mask.clone()?;
        let to = (self.paint.color[0] as f32 * 0.299 + self.paint.color[1] as f32 * 0.587 + self.paint.color[2] as f32 * 0.114).round();
        let to = if self.brush.act == Act::Erase { 0. } else { to };
        for (k, g) in &self.gathered {
            let sel = self.paint.selection.as_ref().map(|s| (s.get(*k).cloned(), s.blank));
            let t = m.edit(*k);
            for i in 0..TU * TU { if g[i] > 0. { let a = g[i] * self.brush.opacity * sel_at(&sel, i); let v = t.0[i] as f32; t.0[i] = (v + (to - v) * a + 0.5) as u8; } }
        }
        let keys: Vec<Key> = self.gathered.keys().copied().collect();
        m.tidy(keys);
        Some(m)
    }

    fn lag(&self) -> f32 { self.brush.smooth.clamp(0., 1.).powf(1.5) * 90. + self.weight.lag.max(0.) }
    /// Where the string's end is once the hand is at `s`.
    fn tow(&self, s: Sample) -> Sample {
        let (Some(t), l) = (self.towed, self.weight.string) else { return s };
        if l <= 0. { return s }
        let d = (s.x - t.x).hypot(s.y - t.y);
        let k = if d > l { 1. - l / d } else { 0. };
        Sample { x: t.x + (s.x - t.x) * k, y: t.y + (s.y - t.y) * k, ..s }
    }
    /// A damped spring between the hand and the line: the same at any rate of samples.
    fn calmed(&mut self, s: Sample) {
        let (tau, press) = (self.lag(), self.weight.press.max(0.));
        self.last = Some(s);
        let s = self.tow(s);
        let prev = self.towed.replace(s);
        let Some((mut c, mut v)) = self.calm else { self.calm = Some((s, [0.; 2])); self.path.push(s); return };
        let dt = prev.map_or(0.5, |p| (s.t - p.t).clamp(0.5, 200.) as f32);
        if tau < 1. {
            let p = if press < 1. { s.p } else { c.p + (s.p - c.p) * (1. - (-dt / press).exp()) };
            let s2 = Sample { p, ..s };
            self.calm = Some((s2, [0.; 2]));
            if (s.x, s.y) != (c.x, c.y) { self.path.push(s2); }
            return
        }
        let prev = prev.unwrap_or(s);
        let n = (dt / 4.).ceil().max(1.);
        let (h, w) = (dt / n, 2. / tau);
        for i in 1..=n as usize {
            let k = i as f32 / n;
            let (tx, ty) = (prev.x + (s.x - prev.x) * k, prev.y + (s.y - prev.y) * k);
            // critically damped, solved exactly over the step
            let e = (-w * h).exp();
            let go = |at: &mut f32, to: f32, v: &mut f32| { let d = *at - to; let q = (*v + w * d) * h; *v = (*v - w * q) * e; *at = to + (d + q) * e; };
            go(&mut c.x, tx, &mut v[0]);
            go(&mut c.y, ty, &mut v[1]);
            let j = 1. - e;
            let jp = if press > tau / 2. { 1. - (-h / press).exp() } else { j };
            c.p += (prev.p + (s.p - prev.p) * k - c.p) * jp;
            c.lean += (s.lean - c.lean) * j;
        }
        (c.dir, c.t) = (s.dir, s.t);
        if self.path.last().is_none_or(|l| (l.x - c.x).hypot(l.y - c.y) > 0.05) { self.path.push(c); }
        self.calm = Some((c, v));
    }

    /// Goes along what is new of the path (`all`: to its very end).
    fn walk(&mut self, all: bool) -> (Vec<Dab>, Vec<Bar>) {
        let (mut dabs, mut bars) = (vec![], vec![]);
        if self.path.is_empty() { return (dabs, bars) }
        if self.walked == 0 && self.dabs == 0 {
            // a press alone leaves a dot; before the hand moved, the direction isn't known
            if self.path.len() == 1 && !all { return (dabs, bars) }
            if let Some(q) = self.path.iter().find(|q| (q.x - self.path[0].x).hypot(q.y - self.path[0].y) > 1.) { self.dir = (q.y - self.path[0].y).atan2(q.x - self.path[0].x); }
            let s = self.path[0];
            if self.brush.solid() { let c = self.circle(&s, 0.); bars.push(Bar { a: c, b: c }); self.dabs += 1; } else { self.dab(&s, 0., &mut dabs); }
            self.due = self.step(&s);
        }
        // the last piece waits for the next point, which bends it
        let end = self.path.len().saturating_sub(if all { 1 } else { 2 });
        while self.walked < end {
            let i = self.walked;
            self.walked += 1;
            let at = |j: i64| self.path[j.clamp(0, self.path.len() as i64 - 1) as usize];
            let (p0, p1, p2, p3) = (at(i as i64 - 1), at(i as i64), at(i as i64 + 1), at(i as i64 + 2));
            let len = (p2.x - p1.x).hypot(p2.y - p1.y);
            if len < 1e-3 { continue }
            // a curve through the points (centripetal), straight where the hand turned sharply
            let tan = |a: &Sample, b: &Sample, c: &Sample| {
                let (d1, d2) = ((b.x - a.x).hypot(b.y - a.y).max(1e-3).sqrt(), (c.x - b.x).hypot(c.y - b.y).max(1e-3).sqrt());
                let g = |a: f32, b: f32, c: f32| ((b - a) / d1 - (c - a) / (d1 + d2) + (c - b) / d2) * len.sqrt();
                let sharp = { let (u, v) = ((b.x - a.x, b.y - a.y), (c.x - b.x, c.y - b.y)); let m = (u.0.hypot(u.1) * v.0.hypot(v.1)).max(1e-6); ((u.0 * v.0 + u.1 * v.1) / m).clamp(0., 1.) };
                (g(a.x, b.x, c.x) * sharp.sqrt(), g(a.y, b.y, c.y) * sharp.sqrt())
            };
            let (m1, m2) = (if i == 0 { (p2.x - p1.x, p2.y - p1.y) } else { tan(&p0, &p1, &p2) }, if i + 2 >= self.path.len() { (p2.x - p1.x, p2.y - p1.y) } else { tan(&p1, &p2, &p3) });
            let n = (len / 2.).ceil().clamp(1., 64.) as usize;
            let mut prev = p1;
            for j in 1..=n {
                let t = j as f32 / n as f32;
                let (t2, t3) = (t * t, t * t * t);
                let h = |a: f32, b: f32, ma: f32, mb: f32| (2. * t3 - 3. * t2 + 1.) * a + (t3 - 2. * t2 + t) * ma + (-2. * t3 + 3. * t2) * b + (t3 - t2) * mb;
                let l = |a: f32, b: f32| a + (b - a) * t;
                let q = Sample { x: h(p1.x, p2.x, m1.0, m2.0), y: h(p1.y, p2.y, m1.1, m2.1), p: l(p1.p, p2.p), lean: l(p1.lean, p2.lean), dir: p2.dir, t: p2.t };
                self.piece(&prev, &q, &mut dabs, &mut bars);
                prev = q;
            }
        }
        (dabs, bars)
    }
    fn piece(&mut self, a: &Sample, b: &Sample, dabs: &mut Vec<Dab>, bars: &mut Vec<Bar>) {
        let len = (b.x - a.x).hypot(b.y - a.y);
        if len < 1e-4 { return }
        self.dir = (b.y - a.y).atan2(b.x - a.x);
        if self.brush.solid() {
            bars.push(Bar { a: self.circle(a, self.long), b: self.circle(b, self.long + len) });
            self.long += len;
            return
        }
        while self.due <= self.long + len {
            let t = ((self.due - self.long) / len).clamp(0., 1.);
            let l = |a: f32, b: f32| a + (b - a) * t;
            let s = Sample { x: l(a.x, b.x), y: l(a.y, b.y), p: l(a.p, b.p), lean: l(a.lean, b.lean), dir: b.dir, t: b.t };
            let at = self.due;
            self.dab(&s, at, dabs);
            self.due += self.step(&s);
        }
        self.long += len;
    }
    fn step(&self, s: &Sample) -> f32 { (self.radius(s) * 2. * self.brush.round.clamp(0.2, 1.) * self.brush.spacing).max(if self.brush.tip == Tip::Pixel { 0.5 } else { 0.4 }) }
    fn radius(&self, s: &Sample) -> f32 {
        let b = &self.brush;
        b.size / 2. * (b.size_min + (1. - b.size_min) * s.p) * (1. + b.tilt * s.lean * 2.)
    }
    fn taper(&self, at: f32) -> f32 {
        let b = &self.brush;
        let ease = |t: f32| (t.clamp(0., 1.) * std::f32::consts::FRAC_PI_2).sin();
        let mut k = 1.;
        if b.taper_in > 0. { k *= 0.12 + 0.88 * ease(at / (b.taper_in * b.size).max(1.)); }
        if let (true, Some(total)) = (b.taper_out > 0., self.total) { k *= 0.04 + 0.96 * ease((total - at) / (b.taper_out * b.size).min(total * 0.6).max(1.)); }
        k
    }
    fn cap(&self, s: &Sample) -> f32 { let b = &self.brush; (b.opacity_min + (1. - b.opacity_min) * s.p) * (1. - 0.45 * b.tilt * s.lean) }
    /// Place, radius and strength of a solid line at a sample.
    fn circle(&self, s: &Sample, at: f32) -> (f32, f32, f32, f32) { (s.x, s.y, self.radius(s) * self.taper(at), self.cap(s)) }
    fn dab(&mut self, s: &Sample, at: f32, out: &mut Vec<Dab>) {
        let b = self.brush.clone();
        let r0 = self.radius(s) * self.taper(at);
        for _ in 0..b.count.max(1) {
            self.dabs += 1;
            let n = self.dabs;
            let chance = |k: u32| noise::hash(n as i32, k as i32, self.seed);
            let mut r = r0 * (1. - b.size_jitter * chance(1));
            let (mut x, mut y) = (s.x, s.y);
            if b.scatter > 0. {
                // spread evenly over the circle around the place
                let (d, a) = (chance(2).sqrt() * b.scatter * r0 * 2., chance(3) * std::f32::consts::TAU);
                if b.count > 4 { r *= 0.05; }
                (x, y) = (x + d * a.cos(), y + d * a.sin());
            }
            let mut angle = b.angle.to_radians() + (chance(4) - 0.5) * b.angle_jitter * std::f32::consts::TAU;
            if b.follow || b.tip == Tip::Bristle { angle += self.dir; }
            let lean = b.tilt * s.lean;
            if lean > 0. { angle = s.dir; }
            let ry = (b.round * (1. - 0.6 * lean)).clamp(0.02, 1.);
            let base = self.paint.color.map(|c| c as f32 / 255.);
            let color = if b.color_jitter > 0. { let (h, sa, l) = crate::effects::hsl(base); crate::effects::rgb((h + (chance(5) - 0.5) * b.color_jitter * 0.5).rem_euclid(1.), sa, (l + (chance(6) - 0.5) * b.color_jitter).clamp(0., 1.)) } else { base };
            let flow = b.flow * (b.flow_min + (1. - b.flow_min) * s.p);
            for copy in 0..self.paint.mirror.copies() {
                let (x, y, angle) = self.paint.mirror.at(copy, x, y, angle);
                out.push(Dab { x, y, r, angle, ry, cap: self.cap(s), flow, seed: n, along: at, color, copy });
            }
        }
    }

    fn lay(&mut self, (dabs, bars): (Vec<Dab>, Vec<Bar>), px: &mut Pixels) -> Touched {
        if self.brush.direct() && self.before_mask.is_none() { return self.move_paint(&dabs, px) }
        let mut on: FxHashMap<Key, (Vec<usize>, Rect)> = FxHashMap::default();
        let bars: Vec<Bar> = bars.iter().flat_map(|b| (0..self.paint.mirror.copies()).map(|i| {
            let m = |c: (f32, f32, f32, f32)| { let (x, y, _) = self.paint.mirror.at(i, c.0, c.1, 0.); (x, y, c.2, c.3) };
            Bar { a: m(b.a), b: m(b.b) }
        })).collect();
        let boxes: Vec<Rect> = dabs.iter().map(|d| Rect::around([(d.x - d.r, d.y - d.r), (d.x + d.r, d.y + d.r)]).grow(1))
            .chain(bars.iter().map(|b| { let r = b.a.2.max(b.b.2); Rect::around([(b.a.0.min(b.b.0) - r, b.a.1.min(b.b.1) - r), (b.a.0.max(b.b.0) + r, b.a.1.max(b.b.1) + r)]).grow(1) })).collect();
        for (i, r) in boxes.iter().enumerate() {
            for k in keys_in(r) {
                if self.paint.selection.as_ref().is_some_and(|s| s.blank == 0 && s.get(k).is_none()) { continue }
                let e = on.entry(k).or_insert((vec![], Rect::EMPTY));
                e.0.push(i);
                e.1 = e.1.or(&r.and(&rect_of(k)));
            }
        }
        let mut work: Vec<(Key, Box<[f32]>, Vec<usize>, Rect)> = on.into_iter().map(|(k, (v, r))| (k, self.gathered.remove(&k).unwrap_or_else(|| vec![0f32; TU * TU].into_boxed_slice()), v, r)).collect();
        let (brush, n) = (&self.brush, dabs.len());
        work.par_iter_mut().for_each(|(k, g, which, _)| {
            let tr = rect_of(*k);
            for &i in which.iter() {
                let c = boxes[i].and(&tr);
                if i < n { stamp(brush, &dabs[i], &c, &tr, g); } else { bar(&bars[i - n], &c, &tr, g); }
            }
        });
        let mut touched = Touched::default();
        for (k, g, _, r) in work { self.gathered.insert(k, g); touched.insert(k, r); }
        if self.before_mask.is_none() { self.flush(px, &touched); }
        touched
    }

    /// Puts what gathered onto the pixels as they were.
    fn flush(&self, px: &mut Pixels, touched: &Touched) {
        let b = &self.brush;
        let c = premul([self.paint.color[0], self.paint.color[1], self.paint.color[2], 255]).map(|v| v as f32);
        let soft = b.hardness < 0.9 && b.grain == Grain::None;
        let mut work: Vec<(Key, crate::tile::Tile<Px>, Rect)> = touched.iter().filter(|(k, _)| self.gathered.contains_key(k)).map(|(k, r)| (*k, px.tiles.remove(k).map_or_else(|| crate::tile::Tile::of([0; 4]), std::sync::Arc::unwrap_or_clone), *r)).collect();
        work.par_iter_mut().for_each(|(k, t, r)| {
            let (g, was, tr) = (&self.gathered[k], self.before.get(*k), rect_of(*k));
            let sel = self.paint.selection.as_ref().map(|s| (s.get(*k).cloned(), s.blank));
            for y in r.y0..r.y1 {
                for x in r.x0..r.x1 {
                    let i = ((y - tr.y0) * T + x - tr.x0) as usize;
                    let u = was.map_or([0; 4], |t| t.0[i]);
                    let mut a = g[i];
                    if a > 0. { if b.edge > 0. { a = rim(a, b.edge); } a = grain_at(b, x as f32, y as f32, a); }
                    a *= b.opacity * sel_at(&sel, i);
                    if a <= 0. { t.0[i] = u; continue }
                    // a soft brush is dithered: eight bits would show steps
                    let d = if soft { noise::hash(x, y, 5) } else { 0.5 };
                    t.0[i] = if b.mode != Blend::Normal && b.act == Act::Paint {
                        let s = c.map(|v| (v * a + 0.5) as u8);
                        if self.paint.lock_alpha { blend::inside(b.mode, u, s) } else { blend::px(b.mode, u, s) }
                    } else if b.act == Act::Erase {
                        if self.paint.lock_alpha { u } else { u.map(|v| (v as f32 * (1. - a) + 0.5) as u8) }
                    } else if self.paint.lock_alpha {
                        let s = c.map(|v| (v * a + 0.5) as u8);
                        blend::inside(Blend::Normal, u, s)
                    } else { std::array::from_fn(|j| (u[j] as f32 + (c[j] - u[j] as f32) * a + d).min(255.) as u8) };
                }
            }
        });
        for (k, t, _) in work { px.tiles.insert(k, std::sync::Arc::new(t)); }
    }

    /// Smudges, softens or lays mixed paint, one dab after the other.
    fn move_paint(&mut self, dabs: &[Dab], px: &mut Pixels) -> Touched {
        let mut touched = Touched::default();
        let b = self.brush.clone();
        if b.act.bends() { for d in dabs { self.bend(d, px, &mut touched); } return touched }
        for d in dabs {
            // what is carried is moved by whole pixels, so the dab is too
            let d = &if b.act == Act::Smudge { Dab { x: d.x.floor() + 0.5, y: d.y.floor() + 0.5, ..*d } } else { *d };
            let n = (d.r.ceil() as i32 + 1) * 2;
            let r = Rect::sized(d.x.floor() as i32 - n / 2, d.y.floor() as i32 - n / 2, n, n);
            let mut here: Vec<[f32; 4]> = px.read(&r).into_iter().map(|p| p.map(|v| v as f32)).collect();
            let mut cover = vec![0f32; here.len()];
            shape(&b, d, &r, &r, |i, c| cover[i] = c);
            match b.act {
                Act::Smudge => {
                    let k = b.drag.clamp(0., 0.99);
                    let carried = match self.carried[d.copy].take() { Some(c) if c.len() == here.len() => c, _ => here.clone() };
                    for i in 0..here.len() { let a = cover[i] * d.flow; let was = here[i]; if a > 0. { here[i] = std::array::from_fn(|j| was[j] + (carried[i][j] - was[j]) * a); } }
                    self.carried[d.copy] = Some(carried.iter().zip(&here).map(|(c, h)| std::array::from_fn(|j| c[j] * k + h[j] * (1. - k))).collect());
                }
                Act::Blur => {
                    let w = n as usize;
                    let rad = (d.r / 4.).clamp(1., 32.);
                    let mut soft = here.clone();
                    for j in 0..4 { let mut p: Vec<f32> = here.iter().map(|p| p[j]).collect(); crate::effects::blur_plane(&mut p, w, w, rad); for (s, v) in soft.iter_mut().zip(p) { s[j] = v; } }
                    for i in 0..here.len() { let a = cover[i] * d.flow; let was = here[i]; if a > 0. { here[i] = std::array::from_fn(|j| was[j] + (soft[i][j] - was[j]) * a); } }
                }
                _ => {
                    let (mut sum, mut w) = ([0f32; 4], 0f32);
                    for (p, c) in here.iter().zip(&cover) { for j in 0..4 { sum[j] += p[j] * c; } w += c; }
                    let seen = if w > 0. { sum.map(|v| v / w) } else { [0.; 4] };
                    let held = self.picked[d.copy].map_or(seen, |h| std::array::from_fn(|j| h[j] * b.drag + seen[j] * (1. - b.drag)));
                    self.picked[d.copy] = Some(held);
                    let own = [d.color[0] * 255., d.color[1] * 255., d.color[2] * 255., 255.];
                    // only as much as there was to pick up
                    let k = b.mix * held[3] / 255.;
                    let ink: [f32; 4] = std::array::from_fn(|j| if j == 3 { 255. } else { let c = if held[3] > 0. { held[j] / held[3] * 255. } else { own[j] }; own[j] + (c - own[j]) * k });
                    for i in 0..here.len() { let a = cover[i] * d.flow * d.cap * b.opacity; let was = here[i]; if a > 0. { here[i] = std::array::from_fn(|j| was[j] + (ink[j] - was[j]) * a); } }
                }
            }
            let sel = self.paint.selection.as_ref();
            let old = px.read(&r);
            let w = n as usize;
            let out: Vec<Px> = here.iter().zip(&old).enumerate().map(|(i, (h, o))| {
                if cover[i] <= 0. { return *o }
                let (x, y) = (r.x0 + (i % w) as i32, r.y0 + (i / w) as i32);
                let s = sel.map_or(1., |s| s.at(x, y) as f32 / 255.);
                let e = noise::hash(x + d.seed as i32, y, 9);
                let mut p: Px = std::array::from_fn(|j| (o[j] as f32 + (h[j] - o[j] as f32) * s + e).clamp(0., 255.) as u8);
                if self.paint.lock_alpha { let q = crate::tile::straight(p); p = premul([q[0], q[1], q[2], o[3]]); }
                [p[0].min(p[3]), p[1].min(p[3]), p[2].min(p[3]), p[3]]
            }).collect();
            px.write(&r, &out);
            for k in keys_in(&r) { let c = r.and(&rect_of(k)); touched.entry(k).and_modify(|q| *q = q.or(&c)).or_insert(c); }
        }
        touched
    }
    /// One dab that moves pixels.
    fn bend(&mut self, d: &Dab, px: &mut Pixels, touched: &mut Touched) {
        let last = self.dabbed[d.copy].replace((d.x, d.y));
        let by = last.map_or((0., 0.), |l| (d.x - l.0, d.y - l.1));
        if self.brush.act == Act::Push && by == (0., 0.) { return }
        let n = (d.r.ceil() as i32 + 1) * 2;
        let r = Rect::sized(d.x.floor() as i32 - n / 2, d.y.floor() as i32 - n / 2, n, n);
        let w = n as usize;
        let mut cover = vec![0f32; w * w];
        shape(&self.brush, d, &r, &r, |i, c| cover[i] = c);
        if let Some(s) = &self.paint.selection { for (c, s) in cover.iter_mut().zip(s.read(&r)) { *c *= s as f32 / 255.; } }
        // where they were taken from until now
        let mut was = vec![[0f32; 2]; w * w];
        for k in keys_in(&r) {
            let (Some(t), tr) = (self.bent.get(&k), rect_of(k)) else { continue };
            let c = r.and(&tr);
            for y in c.y0..c.y1 { for x in c.x0..c.x1 { was[((y - r.y0) * n + x - r.x0) as usize] = t[((y - tr.y0) * T + x - tr.x0) as usize]; } }
        }
        let (act, flow, hand) = (self.brush.act, d.flow.clamp(0., 1.), if self.paint.mirror != Mirror::Off && d.copy % 2 == 1 { -1. } else { 1. });
        let now: Vec<[f32; 2]> = (0..w * w).into_par_iter().map(|i| {
            let c = cover[i] * flow;
            if c <= 0. { return was[i] }
            let (x, y) = ((i % w) as f32, (i / w) as f32);
            let (ox, oy) = (x + r.x0 as f32 + 0.5 - d.x, y + r.y0 as f32 + 0.5 - d.y);
            let (sx, sy) = match act {
                Act::Push => (-by.0 * c, -by.1 * c),
                Act::Swell => (-ox * c * 0.08, -oy * c * 0.08),
                Act::Pinch => (ox * c * 0.08, oy * c * 0.08),
                _ => { let (a, b) = turn(ox, oy, -0.09 * c * hand); (a - ox, b - oy) }
            };
            // the way back from there goes on from where that was taken
            let (u, v) = ((x + sx).clamp(0., (w - 1) as f32), (y + sy).clamp(0., (w - 1) as f32));
            let (x0, y0) = (u as usize, v as usize);
            let (x1, y1, fx, fy) = ((x0 + 1).min(w - 1), (y0 + 1).min(w - 1), u.fract(), v.fract());
            let at = |x: usize, y: usize| was[y * w + x];
            let (a, b, c, e) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
            let l = |j: usize| { let (p, q) = (a[j] + (b[j] - a[j]) * fx, c[j] + (e[j] - c[j]) * fx); p + (q - p) * fy };
            [sx + l(0), sy + l(1)]
        }).collect();
        let from = now.iter().zip(&cover).enumerate().filter(|(_, (_, c))| **c > 0.).fold(Rect::EMPTY, |q, (i, (s, _))| {
            let (x, y) = (((i % w) as i32 + r.x0) as f32 + s[0], ((i / w) as i32 + r.y0) as f32 + s[1]);
            q.or(&Rect::new(x.floor() as i32, y.floor() as i32, x.floor() as i32 + 2, y.floor() as i32 + 2))
        });
        if from.is_empty() { return }
        let src = self.before.read(&from);
        let (sw, lock) = (from.w() as usize, self.paint.lock_alpha);
        let mut out = px.read(&r);
        out.par_iter_mut().enumerate().for_each(|(i, o)| {
            if cover[i] <= 0. { return }
            let (x, y) = (((i % w) as i32 + r.x0 - from.x0) as f32 + now[i][0], ((i / w) as i32 + r.y0 - from.y0) as f32 + now[i][1]);
            let (x0, y0) = (x as usize, y as usize);
            let (fx, fy) = (x - x0 as f32, y - y0 as f32);
            let at = |x: usize, y: usize| src[y * sw + x];
            let (a, b, c, e) = (at(x0, y0), at(x0 + 1, y0), at(x0, y0 + 1), at(x0 + 1, y0 + 1));
            let mut p: Px = std::array::from_fn(|j| { let l = |p: u8, q: u8, t: f32| p as f32 + (q as f32 - p as f32) * t; let (p, q) = (l(a[j], b[j], fx), l(c[j], e[j], fx)); (p + (q - p) * fy + 0.5) as u8 });
            if lock { let q = crate::tile::straight(p); p = premul([q[0], q[1], q[2], o[3]]); }
            *o = [p[0].min(p[3]), p[1].min(p[3]), p[2].min(p[3]), p[3]];
        });
        px.write(&r, &out);
        for k in keys_in(&r) {
            let tr = rect_of(k);
            let c = r.and(&tr);
            let t = self.bent.entry(k).or_insert_with(|| vec![[0f32; 2]; TU * TU].into_boxed_slice());
            for y in c.y0..c.y1 { for x in c.x0..c.x1 { t[((y - tr.y0) * T + x - tr.x0) as usize] = now[((y - r.y0) * n + x - r.x0) as usize]; } }
            touched.entry(k).and_modify(|q| *q = q.or(&c)).or_insert(c);
        }
    }
    /// Every tile the stroke has been on.
    pub fn keys(&self) -> FxHashSet<Key> { self.gathered.keys().copied().collect() }
}

fn restore(px: &mut Pixels, before: &Pixels, k: Key) { match before.get(k) { Some(t) => { px.tiles.insert(k, t.clone()); } None => { px.tiles.remove(&k); } } }
fn sel_at(sel: &Option<(Option<std::sync::Arc<crate::tile::Tile<u8>>>, u8)>, i: usize) -> f32 { match sel { None => 1., Some((t, blank)) => t.as_ref().map_or(*blank, |t| t.0[i]) as f32 / 255. } }
/// Stronger towards the rim, weaker inside.
fn rim(m: f32, k: f32) -> f32 { let bump = 4. * m * (1. - m); m * (1. - 0.5 * k) + bump * bump * 0.6 * k }

fn grain_at(b: &Brush, x: f32, y: f32, c: f32) -> f32 {
    let s = match b.grain { Grain::None => return c, Grain::Paper => noise::paper(), Grain::Canvas => noise::canvas(), Grain::Rough => noise::rough(), Grain::Dots => noise::dots(), Grain::Lines => noise::lines(), Grain::Speckle => noise::speckle(), Grain::Wood => noise::wood() };
    let k = b.grain_scale.max(0.05);
    let g = if k > 1. { noise::soft(s, x / k, y / k) } else { noise::at(s, x / k, y / k) };
    // print is there or not, larger where there is more of it
    if matches!(b.grain, Grain::Dots | Grain::Lines) { return ((c * 1.02 - g * b.grain_strength) * 6. * k.max(0.6) + 0.5).clamp(0., 1.) * (c * 8.).min(1.) }
    // the hills take colour first; more of it reaches into the valleys, never quite all of them
    let k = b.grain_strength;
    ((c - g * k) / (1. - k * 0.75)).clamp(0., 1.).min(c * 1.6)
}

/// How much of each pixel of `c` one dab covers, by its place in `tr`.
fn shape(b: &Brush, d: &Dab, c: &Rect, tr: &Rect, mut put: impl FnMut(usize, f32)) {
    let w = tr.w();
    let (mut r, mut weak) = (d.r, 1.);
    // thinner than a pixel is a pixel, fainter
    if r < 0.5 { weak = (r * 2.).max(0.); r = 0.5; }
    let (s, co) = (-d.angle).sin_cos();
    let ry = (r * d.ry).max(0.4);
    if b.tip == Tip::Pixel {
        let n = (d.r * 2.).round().max(1.) as i32;
        let (x0, y0) = ((d.x - (n - 1) as f32 / 2.).floor() as i32, (d.y - (n - 1) as f32 / 2.).floor() as i32);
        let q = Rect::sized(x0, y0, n, n).and(c);
        for y in q.y0..q.y1 { for x in q.x0..q.x1 { put(((y - tr.y0) * w + x - tr.x0) as usize, 1.); } }
        return
    }
    let h = b.hardness.clamp(0., 1.);
    let figure = Figure::of(b, d.seed);
    for y in c.y0..c.y1 {
        for x in c.x0..c.x1 {
            let (dx, dy) = (x as f32 + 0.5 - d.x, y as f32 + 0.5 - d.y);
            let (u, v) = (dx * co - dy * s, dx * s + dy * co);
            let cov = if let Some(f) = &figure { let (nu, nv) = (u / r, v / ry); if nu.abs() > 1. || nv.abs() > 1. { 0. } else { f.at(nu, nv, r, h) } } else if b.tip == Tip::Flat { ((r - u.abs() + 0.5).clamp(0., 1.)) * ((ry - v.abs() + 0.5).clamp(0., 1.)) } else {
                let (nu, nv) = (u / r, v / ry);
                let e = (nu * nu + nv * nv).sqrt();
                // pixels to the rim, for its one soft pixel
                let slope = if e > 1e-4 { ((nu / r).powi(2) + (nv / ry).powi(2)).sqrt() / e } else { 1. / r };
                let edge = ((1. - e) / slope + 0.5).clamp(0., 1.);
                if h >= 0.99 || e <= h { edge } else { let t = ((e - h) / (1. - h)).min(1.); let f = 1. - t * t; (f * f).min(edge) }
            };
            if cov <= 0. { continue }
            let mut cov = cov * weak;
            if b.tip == Tip::Bristle {
                let g = noise::at(noise::strands(), (d.along + u) * 0.35, v / r * 90. + (d.copy * 40) as f32 + 200.);
                cov *= ((g - 0.66 + 0.56 * d.flow) * 5.).clamp(0., 1.);
            }
            // paint that isn't gathered first takes the paper dab by dab
            if b.direct() { cov = grain_at(b, x as f32, y as f32, cov); }
            if cov > 0. { put(((y - tr.y0) * w + x - tr.x0) as usize, cov); }
        }
    }
}

/// The tips that are little pictures: how much of the place (−1…1 each way) is covered, `r` pixels to the unit.
struct Figure { tip: Tip, by: [f32; 6], picture: Option<std::sync::Arc<crate::stamp::Stamp>> }
impl Figure {
    fn of(b: &Brush, seed: u32) -> Option<Figure> {
        let tip = b.tip;
        let picture = if tip == Tip::Picture { Some(crate::stamp::get(&b.picture)?) } else { None };
        if matches!(tip, Tip::Round | Tip::Flat | Tip::Bristle | Tip::Pixel) { return None }
        Some(Figure { tip, picture, by: std::array::from_fn(|i| noise::hash(seed as i32, 40 + i as i32, 3)) })
    }
    fn at(&self, x: f32, y: f32, r: f32, hard: f32) -> f32 {
        // how far inside, in units → one soft pixel
        let cut = |inside: f32| (inside * r + 0.5).clamp(0., 1.);
        let e = x.hypot(y);
        let turn = y.atan2(x);
        let b = &self.by;
        match self.tip {
            Tip::Blob => {
                let rim = 0.74 + 0.11 * (2. * turn + b[0] * 6.28).sin() + 0.07 * (3. * turn + b[1] * 6.28).sin() + 0.05 * (5. * turn + b[2] * 6.28).sin() + 0.03 * (9. * turn + b[3] * 6.28).sin();
                if hard >= 0.95 { cut(rim - e) } else { ((rim - e) / (1. - hard).max(0.02) / rim + 0.02).clamp(0., 1.) }
            }
            Tip::Cloud => {
                let s = noise::paper();
                let n = |k: f32, o: usize| noise::soft(s, x * k + b[o] * 512., y * k + b[o + 1] * 512.);
                let t = (1. - e).clamp(0., 1.);
                let puff = t.powf(0.8) * 1.5 + (n(9., 0) - 0.5) * 0.9 + (n(4., 2) - 0.5) * 1.1 - 0.42;
                let puff = puff.clamp(0., 1.) * (t * 6.).min(1.);
                if hard > 0.8 { ((puff - 0.4) * 6.).clamp(0., 1.) } else { puff * puff * (3. - 2. * puff) }
            }
            Tip::Leaf => { let half = 0.4 * (1. - x * x) * (1. - 0.25 * x); let vein = if x > -0.85 { (0.018 - y.abs()) * r } else { 0. }; cut(half - y.abs()) * (1. - vein.clamp(0., 0.55)) }
            Tip::Star => { let k = std::f32::consts::TAU / 5.; let a = ((turn + std::f32::consts::FRAC_PI_2).rem_euclid(k) - k / 2.).abs() / (k / 2.); // 0 between the points, 1 on them
                let (o, i) = (1f32, 0.42f32); let g = k / 2.; let (px, py) = (o, 0f32); let (qx, qy) = (i * g.cos(), i * g.sin()); let t = (1. - a) * g; let (c, s) = (t.cos(), t.sin());
                let n = (py - qy, qx - px); let lim = (px * n.0 + py * n.1) / (c * n.0 + s * n.1); cut((lim - e) * 0.8) }
            Tip::Ring => { let ring = cut(0.055 - (e - 0.9).abs()); let shine = cut(0.09 - ((x + 0.4) * 0.8 + (y + 0.4) * 0.8).hypot((x + 0.4) * 1.4 - (y + 0.4) * 1.4)); ring.max(shine * 0.9).max(cut(0.9 - e) * 0.14) }
            Tip::Snow => { let k = std::f32::consts::PI / 3.; let a = (turn.rem_euclid(k) - k / 2.).abs(); let a = k / 2. - a; // from the nearest arm
                let (u, v) = (e * a.cos(), e * a.sin()); let w = 0.055; let arm = if u < 0.96 { w - v } else { 0.96 - u };
                let twig = |at: f32, long: f32| { let (dx, dy) = (u - at, v); let (p, q) = (dx * 0.5 + dy * 0.866, dy * 0.5 - dx * 0.866); if p < 0. { -1. } else { (w * 0.8 - q.abs()).min(long - p) } };
                cut(arm.max(twig(0.42, 0.3)).max(twig(0.68, 0.22))) }
            Tip::Grass => {
                let up = (1. - y) / 2.;
                let mut best = -1f32;
                for i in 0..6 {
                    let tall = 0.55 + 0.45 * b[i];
                    let t = up / tall;
                    if !(0. ..=1.).contains(&t) { continue }
                    let root = (i as f32 - 2.5) * 0.13;
                    let lean = (b[(i + 3) % 6] - 0.5) * 1.1;
                    best = best.max(0.075 * (1. - t) - (x - root - lean * t * t).abs());
                }
                cut(best)
            }
            Tip::Heart => { let (x, y) = (x * 1.2, -y * 1.2 + 0.12); let q = x * x + y * y - 1.; let f = q * q * q - x * x * y * y * y; cut(-f * 0.35) }
            Tip::Hatch => { if e > 1. { return 0. } let t = ((y * 2.5).rem_euclid(1.) - 0.5).abs(); let thin = 0.17 * (1. - x * x).max(0.).sqrt(); cut((thin - t) / 2.5) }
            _ => self.picture.as_ref().map_or(0., |p| p.at(x, y, r)),
        }
    }
}

fn gather(g: &mut f32, c: f32, cap: f32, flow: f32) { if flow >= 0.999 { *g = g.max(c * cap); } else if *g < cap { *g += (cap - *g) * c * flow; } }
fn stamp(b: &Brush, d: &Dab, c: &Rect, tr: &Rect, g: &mut [f32]) { if d.cap > 0. && d.flow > 0. { shape(b, d, c, tr, |i, v| gather(&mut g[i], v, d.cap, d.flow)); } }

/// A hard line between two circles: its exact outline, one soft pixel wide.
fn bar(l: &Bar, c: &Rect, tr: &Rect, g: &mut [f32]) {
    let ((ax, ay, ar, ac), (bx, by, br, bc)) = (l.a, l.b);
    let (dx, dy) = (bx - ax, by - ay);
    let d2 = dx * dx + dy * dy;
    for y in c.y0..c.y1 {
        for x in c.x0..c.x1 {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let t = if d2 > 0. { (((px - ax) * dx + (py - ay) * dy) / d2).clamp(0., 1.) } else { 0. };
            let r = ar + (br - ar) * t;
            let d = (px - ax - dx * t).hypot(py - ay - dy * t);
            let v = if r >= 0.5 { (r - d + 0.5).clamp(0., 1.) } else { (1. - d).clamp(0., 1.) * (r * 2.) };
            if v <= 0. { continue }
            let v = v * (ac + (bc - ac) * t);
            let i = ((y - tr.y0) * T + x - tr.x0) as usize;
            g[i] = g[i].max(v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::Tile;
    #[test]
    fn a_heavy_pen_draws_a_shaky_hand_straight_and_ends_with_it() {
        let shake = |w: Weight| {
            let mut px = Pixels::default();
            let mut st = Stroke::new(Brush { smooth: 0., ..Brush::named("tech-pen").unwrap() }, paint(), &px, 1);
            st.weight = w;
            for i in 0..=120 { st.add(s(i as f32 * 4., 100. + if i % 4 < 2 { 6. } else { -6. }, 1., i as f64 * 8.), &mut px); }
            st.end(&mut px);
            let off = st.path.iter().filter(|p| p.x > 60. && p.x < 400.).map(|p| (p.y - 100.).abs()).fold(0., f32::max);
            let l = st.path.last().unwrap();
            assert!((l.x - 480.).abs() < 1. && (l.y - 106.).abs() < 1., "{l:?}");
            off
        };
        let (light, heavy) = (shake(Weight::default()), shake(Weight { lag: 120., string: 20., press: 60. }));
        assert!(light > 5. && heavy < 1.2, "{light} {heavy}");
    }
    /// Every brush leaves something. `SHEET=<folder>`: a picture of all.
    #[test]
    fn every_brush_draws() {
        let all: Vec<(&str, Vec<Brush>)> = Brush::builtin();
        for (set, v) in all {
            let (w, h) = (900, 90 * v.len() as i32);
            let mut sheet = Pixels::default();
            sheet.write(&Rect::new(0, 0, w, h), &vec![[255; 4]; (w * h) as usize]);
            for (i, b) in v.iter().enumerate() {
                let y = 45. + 90. * i as f32;
                let mut px = Pixels::default();
                if b.act != Act::Paint { let r = Rect::new(0, y as i32 - 40, w, y as i32 + 40); px.write(&r, &(0..w * 80).map(|i| if (i % w) / 30 % 2 == 0 { [120, 60, 220, 255] } else { [0, 160, 200, 255] }).collect::<Vec<_>>()); }
                let was = px.clone();
                let b = Brush { size: if b.tip == Tip::Pixel { 4. } else { b.size.clamp(6., 60.) }, ..b.clone() };
                let mut st = Stroke::new(b.clone(), Paint { color: [30, 40, 90], ..paint() }, &px, 5);
                for i in 0..=100 { let t = i as f32 / 100.; st.add(s(60. + t * 780., y + (t * 6.283).sin() * 18., (t * 3.1416).sin().max(0.1), i as f64 * 8.), &mut px); }
                st.end(&mut px);
                assert!(!px.same(&was), "{}", b.id);
                let r = Rect::new(0, y as i32 - 45, w, y as i32 + 45);
                let (a, o) = (sheet.read(&r), px.read(&r));
                sheet.write(&r, &a.iter().zip(&o).map(|(a, o)| blend::over(*a, *o)).collect::<Vec<_>>());
            }
            if let Ok(d) = std::env::var("SHEET") { std::fs::write(format!("{d}/{set}.png"), crate::ora::png_of(w as u32, h as u32, &sheet.read(&Rect::new(0, 0, w, h))).unwrap()).unwrap(); }
        }
    }
    fn paint() -> Paint { Paint { color: [200, 30, 60], lock_alpha: false, selection: None, mirror: Mirror::Off } }
    fn s(x: f32, y: f32, p: f32, t: f64) -> Sample { Sample { x, y, p, t, ..Default::default() } }
    fn line(b: Brush, p: Paint, on: &Pixels) -> Pixels {
        let mut px = on.clone();
        let mut st = Stroke::new(b, p, on, 7);
        for i in 0..=60 { st.add(s(100. + i as f32 * 5., 200., 1., i as f64 * 8.), &mut px); }
        st.end(&mut px);
        px
    }
    #[test]
    fn a_hard_pen_leaves_a_clean_line() {
        let b = Brush { smooth: 0., size: 10., ..Default::default() };
        let px = line(b, paint(), &Pixels::default());
        for x in [100, 255, 256, 400] { assert_eq!(px.at(x, 200), [200, 30, 60, 255], "{x}"); assert_eq!(px.at(x, 207), [0; 4]); }
        assert_eq!(px.bounds(), Rect::new(95, 195, 405, 205));
    }
    #[test]
    fn crossing_ones_own_line_does_not_darken_it() {
        let b = Brush { smooth: 0., size: 20., opacity: 0.5, ..Default::default() };
        let mut px = Pixels::default();
        let mut st = Stroke::new(b, paint(), &Pixels::default(), 1);
        for (i, x) in [50., 150., 50., 150.].into_iter().enumerate() { st.add(s(x, 50., 1., i as f64 * 10.), &mut px); }
        st.end(&mut px);
        assert_eq!(px.at(100, 50)[3], 128);
    }
    #[test]
    fn every_brush_draws_and_undoes_to_nothing_outside_its_reach() {
        let mut under = Pixels::default();
        under.write(&Rect::new(0, 0, 512, 512), &(0..512 * 512).map(|i| if (i / 512 / 16 + i % 512 / 16) % 2 == 0 { [30, 90, 200, 255] } else { [250, 240, 230, 255] }).collect::<Vec<Px>>());
        for b in Brush::builtin().into_iter().flat_map(|(_, v)| v) {
            let (id, size, spread) = (b.id.clone(), b.size, b.scatter);
            let px = line(b, paint(), &under);
            let changed: Vec<Key> = px.changed(&under).collect();
            assert!(!changed.is_empty(), "{id} drew nothing");
            let reach = (size * (0.5 + spread) * 3.) as i32 + 4;
            assert_eq!(px.at(300, 200 + reach.min(290)), under.at(300, 200 + reach.min(290)), "{id}");
            assert!(px.tiles.values().all(|t| t.0.iter().all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3])), "{id}: colour over its alpha");
        }
    }
    #[test]
    fn pixels_pushed_go_with_the_hand_and_stay_sharp() {
        let mut under = Pixels::default();
        // an upright line, four wide
        under.write(&Rect::new(198, 100, 202, 300), &vec![[0, 0, 0, 255]; 800]);
        let b = Brush { smooth: 0., flow: 1., ..Brush::named("push").unwrap() };
        let mut px = under.clone();
        let mut st = Stroke::new(b, paint(), &under, 1);
        for i in 0..=30 { st.add(s(200. + i as f32, 200., 1., i as f64), &mut px); }
        st.end(&mut px);
        let at = |y: i32| { let r = px.read(&Rect::new(0, y, 400, y + 1)); let sum: f32 = r.iter().map(|p| p[3] as f32).sum(); (r.iter().enumerate().map(|(x, p)| x as f32 * p[3] as f32).sum::<f32>() / sum, r.iter().map(|p| p[3]).max().unwrap()) };
        assert!(at(200).0 > 215., "{:?}", at(200));
        assert!(at(200).1 > 230, "blurred: {:?}", at(200));
        assert!((at(110).0 - 199.5).abs() < 0.01);
        // apart and together
        for (id, wider) in [("swell", true), ("pinch", false)] {
            let mut under = Pixels::default();
            under.write(&Rect::new(180, 180, 220, 220), &vec![[0, 0, 0, 255]; 1600]);
            let mut px = under.clone();
            let mut st = Stroke::new(Brush { smooth: 0., flow: 1., ..Brush::named(id).unwrap() }, paint(), &under, 1);
            for i in 0..=40 { st.add(s(200. + (i % 2) as f32 * 8., 200., 1., i as f64), &mut px); }
            st.end(&mut px);
            let n = px.read(&Rect::new(0, 200, 400, 201)).iter().filter(|p| p[3] > 127).count();
            assert_eq!(n > 40, wider, "{id}: {n}");
        }
    }
    #[test]
    fn pressure_widens_and_the_ends_thin() {
        let b = Brush { smooth: 0., size: 40., size_min: 0.1, ..Default::default() };
        let mut px = Pixels::default();
        let mut st = Stroke::new(b.clone(), paint(), &Pixels::default(), 1);
        for i in 0..=40 { st.add(s(100. + i as f32 * 5., 100., i as f32 / 40., i as f64), &mut px); }
        st.end(&mut px);
        let thick = |x: i32| (0..200).filter(|y| px.at(x, *y)[3] > 127).count();
        assert!(thick(110) <= 7 && thick(200) > 18 && thick(290) > 35, "{} {} {}", thick(110), thick(200), thick(290));
        let px = line(Brush { size_min: 1., taper_in: 2., taper_out: 3., ..b }, paint(), &Pixels::default());
        let thick = |x: i32| (100..300).filter(|y| px.at(x, *y)[3] > 127).count();
        assert!(thick(105) < 16 && thick(395) < 16 && thick(250) >= 39, "{} {} {}", thick(105), thick(250), thick(395));
    }
    #[test]
    fn a_calm_line_ends_where_the_pen_did_whatever_the_rate() {
        let run = |every: usize| {
            let mut px = Pixels::default();
            let mut st = Stroke::new(Brush { smooth: 0.8, size: 6., ..Default::default() }, paint(), &Pixels::default(), 1);
            for i in (0..=300).step_by(every) { let t = i as f32; st.add(s(50. + t, 100. + (t / 20.).sin() * 20., 1., t as f64), &mut px); }
            st.end(&mut px);
            px
        };
        let (a, b) = (run(2), run(10));
        assert!(a.at(350, 100 + ((300f32 / 20.).sin() * 20.) as i32)[3] > 200);
        // the same path to a pixel or so
        let d = (60..330).filter(|x| { let top = |p: &Pixels| (0..300).find(|y| p.at(*x, *y)[3] > 127).unwrap_or(0); (top(&a) - top(&b)).abs() > 2 }).count();
        assert!(d < 8, "{d}");
    }
    #[test]
    fn a_selection_a_mirror_and_locked_alpha_hold() {
        let mut m = Mask::new(0);
        m.write(&Rect::new(0, 0, 200, 512), &vec![255; 200 * 512]);
        let b = Brush { smooth: 0., size: 10., ..Default::default() };
        let px = line(b.clone(), Paint { selection: Some(m), ..paint() }, &Pixels::default());
        assert_eq!((px.at(150, 200)[3], px.at(250, 200)[3]), (255, 0));
        let px = line(b.clone(), Paint { mirror: Mirror::Both(300., 300.), ..paint() }, &Pixels::default());
        assert!([(150, 200), (450, 200), (150, 399), (450, 399)].iter().all(|(x, y)| px.at(*x, *y)[3] == 255));
        let mut under = Pixels::default();
        under.tiles.insert((0, 0), std::sync::Arc::new(Tile::of([50, 50, 50, 100])));
        let px = line(b, Paint { lock_alpha: true, ..paint() }, &under);
        assert_eq!(px.at(150, 200), premul([200, 30, 60, 100]));
        assert_eq!(px.at(300, 200), [0; 4]);
    }
    #[test]
    fn a_mask_is_painted_dark_and_light() {
        let mut px = Pixels::default();
        let mut st = Stroke::on_mask(Brush { smooth: 0., size: 10., ..Default::default() }, Paint { color: [0, 0, 0], ..paint() }, &Mask::new(255), 1);
        for i in 0..10 { st.add(s(10. + i as f32 * 10., 50., 1., i as f64), &mut px); }
        st.end(&mut px);
        let m = st.masked().unwrap();
        assert_eq!((m.at(50, 50), m.at(50, 80)), (0, 255));
        assert!(px.tiles.is_empty());
    }
}
