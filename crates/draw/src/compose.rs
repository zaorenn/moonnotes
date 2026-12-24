//! Layers put together, tile by tile and on every core. [`Composer`] keeps what it
//! made (whole size and halved again and again for a view from afar) with the state
//! it was made from, and works out itself what a new state changes.

use crate::blend::{self, Blend};
use crate::doc::{Damage, Doc, Id, Kind, Layer, damage, layer_damage};
use crate::effects::Buf;
use crate::geom::Rect;
use crate::tile::{Key, Mask, Px, T, TU, Tile, keys_in, mul, premul, rect_of};
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

type PxTile = Tile<Px>;
type FxTiles = FxHashMap<(Id, Key), Option<Arc<PxTile>>>;
/// How many times the picture is halved.
pub const LEVELS: usize = 6;

/// What an export leaves out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opts { pub paper: bool, pub drafts: bool }
impl Default for Opts { fn default() -> Self { Opts { paper: true, drafts: true } } }

struct Cx<'a> { doc: &'a Doc, fx: &'a FxTiles, opts: Opts }

fn opacity(l: &Layer) -> u8 { (l.opacity.clamp(0., 1.) * 255. + 0.5) as u8 }
fn mask_of(l: &Layer) -> Option<&Mask> { l.mask.as_ref().filter(|_| l.mask_on) }

impl Cx<'_> {
    fn shown(&self, l: &Layer) -> bool { l.visible && l.opacity > 0. && (self.opts.drafts || !l.draft) }

    /// `v` (bottom first) onto `u`.
    fn stack(&self, v: &[Arc<Layer>], k: Key, u: &mut PxTile) {
        let mut i = 0;
        while i < v.len() {
            let l = &v[i];
            let end = i + 1 + v[i + 1..].iter().take_while(|c| c.clip).count();
            let clipped = &v[i + 1..end];
            i = end;
            if !self.shown(l) { continue }
            if matches!(l.kind, Kind::Adjust) { self.adjust(l, k, u); continue }
            let clipped = clipped.iter().any(|c| self.shown(c)).then_some(clipped);
            if l.kind.is_group() && l.blend == Blend::Through && !l.has_effects() && clipped.is_none() {
                if l.opacity >= 1. && mask_of(l).is_none() { self.stack(&l.kids, k, u); continue }
                let mut with = u.clone();
                self.stack(&l.kids, k, &mut with);
                fade(u, &with, opacity(l), mask_of(l), k);
                continue
            }
            let Some(src) = self.source(l, k) else { continue };
            match clipped {
                None => blend::row(l.blend, &mut u.0, &src.0, opacity(l), None, false),
                Some(cs) => {
                    let mut base = Arc::unwrap_or_clone(src);
                    for c in cs.iter().filter(|c| self.shown(c)) {
                        if matches!(c.kind, Kind::Adjust) { self.adjust(c, k, &mut base); continue }
                        if let Some(s) = self.source(c, k) { blend::row(c.blend, &mut base.0, &s.0, opacity(c), None, true); }
                    }
                    blend::row(l.blend, &mut u.0, &base.0, opacity(l), None, false);
                }
            }
        }
    }

    /// The layer's own picture there, its mask and effects on it; `None`: nothing.
    fn source(&self, l: &Layer, k: Key) -> Option<Arc<PxTile>> {
        if l.has_effects() {
            return match self.fx.get(&(l.id, k)) { Some(t) => t.clone(), None => self.effects(l, k) };
        }
        self.bare(l, k)
    }

    /// Without its effects.
    fn bare(&self, l: &Layer, k: Key) -> Option<Arc<PxTile>> {
        let t = if l.kind.is_group() {
            let mut t = Tile::of([0; 4]);
            self.stack(&l.kids, k, &mut t);
            Arc::new(t)
        } else { l.pixels.get(k)?.clone() };
        let Some(m) = mask_of(l) else { return Some(t) };
        match m.get(k) {
            None => (m.blank != 0).then_some(t),
            Some(m) => { let mut t = Arc::unwrap_or_clone(t); for (p, m) in t.0.iter_mut().zip(&m.0) { *p = blend::scaled(*p, *m); } Some(Arc::new(t)) }
        }
    }

    fn effects(&self, l: &Layer, k: Key) -> Option<Arc<PxTile>> {
        let (tr, r) = (rect_of(k), rect_of(k).grow(l.margin()));
        let mut px = vec![[0u8; 4]; (r.w() * r.h()) as usize];
        let (w, mut any) = (r.w() as usize, false);
        for q in keys_in(&r) {
            let Some(t) = self.bare(l, q) else { continue };
            any = true;
            let (qr, c) = (rect_of(q), rect_of(q).and(&r));
            for y in c.y0..c.y1 {
                let (to, from, n) = ((y - r.y0) as usize * w + (c.x0 - r.x0) as usize, (c.x0 - qr.x0) as usize, c.w() as usize);
                px[to..to + n].copy_from_slice(&t.row((y - qr.y0) as usize)[from..from + n]);
            }
        }
        if !any || px.iter().all(|p| p[3] == 0) { return None }
        let mut b = Buf::of(r, &px);
        for e in l.effects.iter().filter(|e| e.on) { e.apply(&mut b, self.doc.w as f32, self.doc.h as f32); }
        Some(Arc::new(Tile(b.cut(&tr).into_boxed_slice())))
    }

    /// The layer's effects on what is already there.
    fn adjust(&self, l: &Layer, k: Key, u: &mut PxTile) {
        let mut b = Buf::of(rect_of(k), &u.0);
        for e in l.effects.iter().filter(|e| e.on && e.fx.adjusts()) { e.apply(&mut b, self.doc.w as f32, self.doc.h as f32); }
        let with = Tile(b.cut(&rect_of(k)).into_boxed_slice());
        fade(u, &with, opacity(l), mask_of(l), k);
    }

    fn whole(&self, k: Key) -> PxTile {
        let mut u = Tile::of(self.doc.paper.filter(|_| self.opts.paper).map_or([0; 4], |c| premul([c[0], c[1], c[2], 255])));
        self.stack(&self.doc.layers, k, &mut u);
        u
    }
}

/// `u` towards `with`.
fn fade(u: &mut PxTile, with: &PxTile, by: u8, m: Option<&Mask>, k: Key) {
    let mt = m.and_then(|m| m.get(k));
    let all = m.map_or(255, |m| m.blank);
    for i in 0..TU * TU {
        let a = mul(by, mt.map_or(all, |t| t.0[i])) as i32;
        let (p, q) = (u.0[i], with.0[i]);
        if a == 0 || p == q { continue }
        u.0[i] = std::array::from_fn(|c| (p[c] as i32 + ((q[c] as i32 - p[c] as i32) * a + if q[c] >= p[c] { 127 } else { -127 }) / 255) as u8);
    }
}

/// The whole canvas, premultiplied, row by row.
pub fn flatten(doc: &Doc, opts: Opts) -> Vec<Px> { region(doc, &doc.rect(), opts) }
pub fn region(doc: &Doc, r: &Rect, opts: Opts) -> Vec<Px> {
    let fx = FxTiles::default();
    let cx = Cx { doc, fx: &fx, opts };
    let keys: Vec<Key> = keys_in(r).collect();
    let tiles = keys.into_par_iter().map(|k| (k, Arc::new(cx.whole(k)))).collect();
    crate::tile::Pixels { tiles, blank: [0; 4] }.read(r)
}
/// Layer `l`'s own pixels small, for its row in a list: `side` the longer side of the canvas.
pub fn thumb(doc: &Doc, l: &Layer, side: i32) -> (usize, usize, Vec<Px>) {
    let k = side as f32 / doc.w.max(doc.h) as f32;
    let (w, h) = (((doc.w as f32 * k).round() as i32).max(1), ((doc.h as f32 * k).round() as i32).max(1));
    // 16 places looked at for each pixel
    let at = |i: i32, n: i32, of: i32| ((i as f32 + 0.5) / n as f32 * of as f32) as i32;
    let out = (0..w * h).map(|i| {
        let (x, y) = (i % w, i / w);
        let mut s = [0u32; 4];
        for j in 0..16 { let p = l.pixels.at(at(x * 4 + j % 4, w * 4, doc.w), at(y * 4 + j / 4, h * 4, doc.h)); for c in 0..4 { s[c] += p[c] as u32; } }
        s.map(|v| ((v + 8) / 16) as u8)
    }).collect();
    (w as usize, h as usize, out)
}

/// One layer (or group) by itself, its mask and effects on it, as it would be merged.
pub fn alone(doc: &Doc, l: &Layer) -> crate::tile::Pixels {
    let fx = FxTiles::default();
    let cx = Cx { doc, fx: &fx, opts: Opts::default() };
    let keys: Vec<Key> = match l.covers() { Some(k) => k.into_iter().collect(), None => keys_in(&doc.rect()).collect() };
    crate::tile::Pixels { tiles: keys.into_par_iter().filter_map(|k| Some((k, cx.source(l, k)?))).filter(|(_, t)| !t.all([0; 4])).collect(), blank: [0; 4] }
}

#[derive(Clone, Default)]
pub struct Composer { seen: Option<Doc>, fx: FxTiles, levels: [FxHashMap<Key, Arc<PxTile>>; LEVELS] }

impl Composer {
    /// Whether showing `doc` next takes so long that it is better made aside, with a copy of this one: a large
    /// drawing whose layer effects are others than before.
    pub fn slow(&self, doc: &Doc) -> bool {
        let Some(old) = &self.seen else { return false };
        (old.w, old.h) == (doc.w, doc.h) && doc.w as i64 * doc.h as i64 > 3_000_000 && doc.rows(true).iter().any(|(l, _)| l.has_effects() && old.get(l.id).is_some_and(|o| o.effects != l.effects || o.visible != l.visible))
    }
    /// Takes the state to show; says what looks different.
    pub fn update(&mut self, doc: &Doc) -> Damage {
        let Some(old) = self.seen.replace(doc.clone()) else { return Damage::All };
        let d = damage(&old, doc);
        match &d {
            Damage::None => return d,
            Damage::All => self.levels.iter_mut().for_each(|l| l.clear()),
            Damage::Tiles(keys) => for k in keys { for (n, l) in self.levels.iter_mut().enumerate() { l.remove(&(k.0 >> n, k.1 >> n)); } },
        }
        if !self.fx.is_empty() || doc.rows(true).iter().any(|(l, _)| l.has_effects()) {
            let mut gone: FxHashMap<Id, Damage> = FxHashMap::default();
            let now: FxHashMap<Id, Arc<Layer>> = doc.rows(true).into_iter().map(|(l, _)| (l.id, l)).collect();
            for id in self.fx.keys().map(|k| k.0).collect::<FxHashSet<_>>() {
                gone.insert(id, match (old.get(id), now.get(&id)) { (Some(a), Some(b)) if (old.w, old.h) == (doc.w, doc.h) => layer_damage(a, b), _ => Damage::All });
            }
            self.fx.retain(|(id, k), _| match &gone[id] { Damage::None => true, Damage::All => false, Damage::Tiles(t) => !t.contains(k) });
        }
        d
    }

    /// Makes sure `keys` of level `n` are there.
    pub fn ready(&mut self, n: usize, keys: impl IntoIterator<Item = Key>) {
        let Some(doc) = self.seen.clone() else { return };
        let inside: FxHashSet<Key> = keys_in(&doc.rect()).collect();
        let mut want: Vec<FxHashSet<Key>> = vec![FxHashSet::default(); n + 1];
        want[n] = keys.into_iter().filter(|k| !self.levels[n].contains_key(k)).collect();
        for m in (1..=n).rev() {
            let below: Vec<Key> = want[m].iter().flat_map(|&(x, y)| [(2 * x, 2 * y), (2 * x + 1, 2 * y), (2 * x, 2 * y + 1), (2 * x + 1, 2 * y + 1)]).filter(|k| !self.levels[m - 1].contains_key(k)).collect();
            want[m - 1] = below.into_iter().collect();
        }
        want[0].retain(|k| inside.contains(k));
        if !want[0].is_empty() {
            self.effects(&doc, &want[0]);
            let cx = Cx { doc: &doc, fx: &self.fx, opts: Opts::default() };
            let made: Vec<(Key, Arc<PxTile>)> = want[0].par_iter().map(|&k| (k, Arc::new(cx.whole(k)))).collect();
            self.levels[0].extend(made);
        }
        for m in 1..=n {
            let from = &self.levels[m - 1];
            let made: Vec<(Key, Arc<PxTile>)> = want[m].par_iter().filter_map(|&(x, y)| {
                let four = [(2 * x, 2 * y), (2 * x + 1, 2 * y), (2 * x, 2 * y + 1), (2 * x + 1, 2 * y + 1)].map(|k| from.get(&k));
                four.iter().any(|t| t.is_some()).then(|| ((x, y), Arc::new(halve(four))))
            }).collect();
            self.levels[m].extend(made);
        }
    }

    /// The effects of every layer over `keys`, side by side, before the tiles that need them.
    fn effects(&mut self, doc: &Doc, keys: &FxHashSet<Key>) {
        let mut rows: Vec<(Arc<Layer>, usize)> = doc.rows(true).into_iter().filter(|(l, _)| l.has_effects() && !matches!(l.kind, Kind::Adjust) && doc.seen(l.id)).collect();
        // groups after what is in them
        rows.sort_by_key(|(_, depth)| std::cmp::Reverse(*depth));
        for (l, _) in rows {
            let near = l.covers();
            let need: Vec<Key> = keys.iter().copied().filter(|k| near.as_ref().is_none_or(|n| n.contains(k)) && !self.fx.contains_key(&(l.id, *k))).collect();
            if need.is_empty() { continue }
            let cx = Cx { doc, fx: &self.fx, opts: Opts::default() };
            let made: Vec<_> = need.into_par_iter().map(|k| ((l.id, k), cx.effects(&l, k))).collect();
            self.fx.extend(made);
        }
    }

    pub fn tile(&self, n: usize, k: Key) -> Option<&Arc<PxTile>> { self.levels[n].get(&k) }
    pub fn doc(&self) -> Option<&Doc> { self.seen.as_ref() }
    /// The colour shown at a pixel (straight).
    pub fn color(&mut self, x: i32, y: i32) -> Px {
        let k = crate::tile::key_of(x, y);
        self.ready(0, [k]);
        self.tile(0, k).map_or([0; 4], |t| crate::tile::straight(t.at(x, y)))
    }
    /// The canvas made small, no side over `side`, premultiplied; its width and height.
    pub fn small(&mut self, side: i32) -> (usize, usize, Vec<Px>) {
        let Some(doc) = self.seen.clone() else { return (0, 0, vec![]) };
        let (mut n, mut big) = (0, doc.w.max(doc.h));
        while big > side && n + 1 < LEVELS { n += 1; big = (big + 1) / 2; }
        let (w, h) = ((doc.w >> n).max(1), (doc.h >> n).max(1));
        let r = Rect::new(0, 0, w, h);
        self.ready(n, keys_in(&r).collect::<Vec<_>>());
        let px = crate::tile::Pixels { tiles: keys_in(&r).filter_map(|k| Some((k, self.tile(n, k)?.clone()))).collect(), blank: [0; 4] }.read(&r);
        (w as usize, h as usize, px)
    }
    /// Frees the halved and whole tiles (a page put away).
    pub fn clear(&mut self) { *self = Composer::default(); }
}

/// Four tiles into one of half the size.
fn halve(four: [Option<&Arc<PxTile>>; 4]) -> PxTile {
    let mut out = Tile::of([0; 4]);
    let h = TU / 2;
    for (q, t) in four.into_iter().enumerate() {
        let Some(t) = t else { continue };
        let (ox, oy) = ((q % 2) * h, (q / 2) * h);
        for y in 0..h {
            let (a, b) = (t.row(2 * y), t.row(2 * y + 1));
            let to = &mut out.row_mut(oy + y)[ox..ox + h];
            for (x, o) in to.iter_mut().enumerate() {
                let (p, q, r, s) = (a[2 * x], a[2 * x + 1], b[2 * x], b[2 * x + 1]);
                *o = std::array::from_fn(|c| ((p[c] as u32 + q[c] as u32 + r[c] as u32 + s[c] as u32 + 2) >> 2) as u8);
            }
        }
    }
    out
}
const _: () = assert!(T % 2 == 0);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::{Effect, Fx, Side};
    fn solid(name: &str, r: Rect, c: Px) -> Layer { let mut l = Layer::new(name, Kind::Paint); l.pixels.write(&r, &vec![c; (r.w() * r.h()) as usize]); l }
    fn doc(v: Vec<Layer>) -> Doc { let mut d = Doc::new(600, 300); d.layers = v.into_iter().map(Arc::new).collect(); d }
    fn at(d: &Doc, x: i32, y: i32) -> Px { region(d, &Rect::sized(x, y, 1, 1), Opts::default())[0] }
    const R: Px = [255, 0, 0, 255];
    const B: Px = [0, 0, 255, 255];
    #[test]
    fn a_clipped_layer_stays_in_the_one_under() {
        let mut top = solid("top", Rect::new(0, 0, 600, 300), B);
        top.clip = true;
        let mut d = doc(vec![solid("base", Rect::new(10, 10, 50, 50), R), top]);
        assert_eq!((at(&d, 20, 20), at(&d, 100, 100)), (B, [255; 4]));
        // hidden, the base hides what is clipped to it
        let id = d.layers[0].id;
        d.edit(id).unwrap().visible = false;
        assert_eq!(at(&d, 20, 20), [255; 4]);
    }
    #[test]
    fn groups_fade_and_mask_as_one() {
        let mut g = Layer::new("g", Kind::Group);
        g.kids = vec![Arc::new(solid("a", Rect::new(0, 0, 100, 100), R)), Arc::new(solid("b", Rect::new(0, 0, 100, 100), B))];
        g.opacity = 0.5;
        let mut m = Mask::new(255);
        m.write(&Rect::new(50, 0, 100, 100), &[0; 5000]);
        g.mask = Some(m);
        let d = doc(vec![g]);
        let p = at(&d, 10, 10);
        assert!(p[0].abs_diff(127) <= 1 && p[2] == 255, "red under blue must not show: {p:?}");
        assert_eq!(at(&d, 60, 10), [255; 4]);
    }
    #[test]
    fn an_adjustment_changes_what_is_under_it_only() {
        let mut a = Layer::new("adj", Kind::Adjust);
        a.effects.push(Effect::new(Fx::Invert));
        let d = doc(vec![solid("a", Rect::new(0, 0, 50, 50), R), a, solid("b", Rect::new(20, 20, 50, 50), R)]);
        assert_eq!((at(&d, 5, 5), at(&d, 30, 30), at(&d, 200, 5)), ([0, 255, 255, 255], R, [0, 0, 0, 255]));
    }
    #[test]
    fn an_effect_crosses_tiles_and_follows_changes() {
        let mut l = solid("a", Rect::new(200, 100, 255, 150), R);
        l.effects.push(Effect::new(Fx::Outline { size: 10., color: [0, 255, 0, 255], side: Side::Outside }));
        let id = l.id;
        let mut d = doc(vec![l]);
        let mut c = Composer::default();
        assert_eq!(c.update(&d), Damage::All);
        // the outline reaches the next tile, which has nothing of its own
        assert_eq!(c.color(260, 120), [0, 255, 0, 255]);
        assert_eq!(c.color(270, 120), [255; 4]);
        d.edit(id).unwrap().pixels.write(&Rect::new(200, 100, 255, 150), &[[0; 4]; 55 * 50]);
        assert!(matches!(c.update(&d), Damage::Tiles(k) if k.contains(&(1, 0))));
        assert_eq!(c.color(260, 120), [255; 4]);
        assert_eq!(c.update(&d), Damage::None);
    }
    #[test]
    fn what_is_kept_is_what_a_fresh_look_gives() {
        let mut g = Layer::new("g", Kind::Group);
        g.blend = Blend::Multiply;
        g.effects.push(Effect::new(Fx::Shadow { angle: 45., far: 12., blur: 10., grow: 0., color: [0, 0, 0, 200] }));
        let inner = solid("in", Rect::new(230, 40, 300, 200), [90, 120, 30, 200]);
        let id = inner.id;
        g.kids.push(Arc::new(inner));
        let mut d = doc(vec![solid("a", Rect::new(0, 0, 400, 280), [200, 180, 10, 255]), g]);
        let mut c = Composer::default();
        c.update(&d);
        c.ready(0, keys_in(&d.rect()).collect::<Vec<_>>());
        for step in 0..4 {
            let r = Rect::sized(100 * step, 60, 80, 30);
            d.edit(id).unwrap().pixels.write(&r, &vec![[60, 0, 60, 120]; 2400]);
            c.update(&d);
            c.ready(0, keys_in(&d.rect()).collect::<Vec<_>>());
        }
        let kept = crate::tile::Pixels { tiles: keys_in(&d.rect()).map(|k| (k, c.tile(0, k).unwrap().clone())).collect(), blank: [0; 4] }.read(&d.rect());
        assert!(kept == flatten(&d, Opts::default()));
    }
    #[test]
    fn halves_are_averages() {
        let d = doc(vec![solid("a", Rect::new(0, 0, 1, 2), [0, 0, 0, 255])]);
        let mut c = Composer::default();
        c.update(&d);
        c.ready(1, [(0, 0)]);
        assert_eq!(c.tile(1, (0, 0)).unwrap().0[0], [128, 128, 128, 255]);
        let (w, h, px) = c.small(100);
        assert_eq!((w, h, px.len()), (75, 37, 75 * 37));
    }
    #[test]
    fn drafts_and_paper_stay_out_of_an_export() {
        let mut l = solid("sketch", Rect::new(0, 0, 10, 10), B);
        l.draft = true;
        let d = doc(vec![l]);
        assert_eq!(region(&d, &Rect::new(0, 0, 1, 1), Opts { paper: false, drafts: false })[0], [0; 4]);
        assert_eq!(region(&d, &Rect::new(0, 0, 1, 1), Opts { paper: false, drafts: true })[0], B);
    }
}
