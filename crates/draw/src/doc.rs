//! A drawing: its size, its paper and the tree of its layers. Copying a [`Doc`] is
//! cheap (layers and tiles are shared until changed), which is what undo keeps.

use crate::blend::Blend;
use crate::effects::Effect;
use crate::geom::{Affine, Rect};
use crate::tile::{Key, Mask, Pixels, Px, T, TU, Tile, keys_in, premul, rect_of};
use rayon::prelude::*;
use rustc_hash::FxHashSet;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

pub type Id = u64;

/// Ids are never used twice in one run; a file's are taken as they are and passed.
static NEXT: AtomicU64 = AtomicU64::new(1);
pub fn new_id() -> Id { NEXT.fetch_add(1, Ordering::Relaxed) }
pub fn seen_id(id: Id) { NEXT.fetch_max(id + 1, Ordering::Relaxed); }

/// A picture in a layer that isn't drawn on but placed: it is laid out again from its own pixels each time it is moved.
#[derive(Clone)]
pub struct Picture { pub w: u32, pub h: u32, pub px: Arc<Vec<Px>>, pub at: Affine }

/// A colour going into another along a line, over the whole canvas.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gradient { pub from: Px, pub to: Px, pub angle: f32, #[serde(default)] pub round: bool }
impl Gradient {
    /// Straight RGBA at a pixel.
    pub fn at(&self, x: f32, y: f32, w: f32, h: f32) -> Px {
        let t = if self.round { let (dx, dy) = (x - w / 2., y - h / 2.); (dx * dx + dy * dy).sqrt() / (w * w + h * h).sqrt() * 2. }
            else { let (s, c) = self.angle.to_radians().sin_cos(); let half = (w * c.abs() + h * s.abs()) / 2.; ((x - w / 2.) * c + (y - h / 2.) * s) / half.max(1.) * 0.5 + 0.5 };
        let t = t.clamp(0., 1.);
        std::array::from_fn(|i| (self.from[i] as f32 + (self.to[i] as f32 - self.from[i] as f32) * t + 0.5) as u8)
    }
}

/// What a layer is.
#[derive(Clone, Default)]
pub enum Kind {
    /// Pixels one draws.
    #[default]
    Paint,
    Group,
    /// One colour everywhere (straight).
    Fill(Px),
    Gradient(Gradient),
    /// The layer's effects, on everything under it.
    Adjust,
    Picture(Picture),
    /// A 3D scene, by its own state (`crate::three`): drawn into the layer's pixels.
    Scene(Arc<crate::three::Scene>),
    /// A page of the document's PDF, drawn into the pixels by whoever can read PDF.
    Page(u32),
}
impl Kind {
    pub fn is_group(&self) -> bool { matches!(self, Kind::Group) }
    /// Drawn on directly.
    pub fn paintable(&self) -> bool { matches!(self, Kind::Paint) }
}

#[derive(Clone)]
pub struct Layer {
    pub id: Id,
    pub name: String,
    pub kind: Kind,
    pub visible: bool,
    /// 0–1.
    pub opacity: f32,
    pub blend: Blend,
    /// Seen only where the layer under it has something.
    pub clip: bool,
    pub locked: bool,
    /// What is clear stays clear.
    pub lock_alpha: bool,
    /// The bucket and the wand look at these only.
    pub reference: bool,
    /// Seen while drawing, left out of exports.
    pub draft: bool,
    /// A label's colour, 0 none.
    pub tag: u8,
    pub effects: Vec<Effect>,
    pub mask: Option<Mask>,
    pub mask_on: bool,
    pub pixels: Pixels,
    /// Bottom first.
    pub kids: Vec<Arc<Layer>>,
    /// A group's row is open.
    pub open: bool,
}

impl Layer {
    pub fn new(name: impl Into<String>, kind: Kind) -> Layer {
        let group = kind.is_group();
        Layer { id: new_id(), name: name.into(), kind, visible: true, opacity: 1., blend: if group { Blend::Through } else { Blend::Normal }, clip: false, locked: false, lock_alpha: false, reference: false,
            draft: false, tag: 0, effects: vec![], mask: None, mask_on: true, pixels: Pixels::default(), kids: vec![], open: true }
    }
    /// How far its effects reach past its pixels.
    pub fn margin(&self) -> i32 { self.effects.iter().filter(|e| e.on).map(|e| e.margin()).sum() }
    pub fn has_effects(&self) -> bool { self.effects.iter().any(|e| e.on) }
    /// A deep copy with ids of its own.
    pub fn duplicate(&self) -> Layer { let mut l = self.clone(); l.id = new_id(); l.kids = l.kids.iter().map(|k| Arc::new(k.duplicate())).collect(); l }
    /// The tiles it (and what is in it) covers, its effects' reach included. `None`: everywhere.
    pub fn covers(&self) -> Option<FxHashSet<Key>> {
        if matches!(self.kind, Kind::Fill(_) | Kind::Gradient(_) | Kind::Adjust) { return None }
        let mut out: FxHashSet<Key> = self.pixels.tiles.keys().copied().collect();
        for k in &self.kids { out.extend(k.covers()?); }
        Some(reach(out, self.margin()))
    }
    /// Lays the picture or colour out into its pixels again, over `r` only when given.
    pub fn redraw(&mut self, w: i32, h: i32) {
        let all = Rect::new(0, 0, w, h);
        match &self.kind {
            Kind::Fill(c) => {
                let t = Arc::new(Tile::of(premul(*c)));
                self.pixels.tiles = keys_in(&all).map(|k| (k, t.clone())).collect();
            }
            Kind::Gradient(g) => {
                let keys: Vec<Key> = keys_in(&all).collect();
                self.pixels.tiles = keys.into_par_iter().map(|k| {
                    let r = rect_of(k);
                    let t: Vec<Px> = (0..TU * TU).map(|i| premul(g.at((r.x0 + i as i32 % T) as f32 + 0.5, (r.y0 + i as i32 / T) as f32 + 0.5, w as f32, h as f32))).collect();
                    (k, Arc::new(Tile(t.into_boxed_slice())))
                }).collect();
            }
            Kind::Picture(p) => self.pixels = p.lay(),
            _ => {}
        }
    }
}

/// `keys` and every tile within `by` pixels of one.
pub fn reach(keys: FxHashSet<Key>, by: i32) -> FxHashSet<Key> {
    if by <= 0 { return keys }
    let n = (by + T - 1) / T;
    keys.iter().flat_map(|&(x, y)| (-n..=n).flat_map(move |dy| (-n..=n).map(move |dx| (x + dx, y + dy)))).collect()
}

/// Half as wide and high, each pixel the mean of four.
pub(crate) fn half(src: &[Px], w: usize, h: usize) -> Vec<Px> {
    let (hw, hh) = (w / 2, h / 2);
    (0..hw * hh).into_par_iter().map(|i| {
        let (x, y) = (i % hw * 2, i / hw * 2);
        let p = [src[y * w + x], src[y * w + x + 1], src[(y + 1) * w + x], src[(y + 1) * w + x + 1]];
        std::array::from_fn(|c| ((p[0][c] as u32 + p[1][c] as u32 + p[2][c] as u32 + p[3][c] as u32 + 2) / 4) as u8)
    }).collect()
}

impl Picture {
    pub fn new(w: u32, h: u32, px: Vec<Px>) -> Picture { Picture { w, h, px: Arc::new(px), at: Affine::ID } }
    /// Fitted into `r`, whole.
    pub fn fit(mut self, r: &Rect) -> Picture {
        let k = (r.w() as f32 / self.w.max(1) as f32).min(r.h() as f32 / self.h.max(1) as f32);
        self.at = Affine { a: k, d: k, e: r.x0 as f32 + (r.w() as f32 - self.w as f32 * k) / 2., f: r.y0 as f32 + (r.h() as f32 - self.h as f32 * k) / 2., ..Affine::ID };
        self
    }
    /// Its pixels on the canvas: smooth when enlarged, averaged from halves when made smaller.
    pub fn lay(&self) -> Pixels {
        let (mut src, mut sw, mut sh, mut at) = (std::borrow::Cow::Borrowed(self.px.as_slice()), self.w as usize, self.h as usize, self.at);
        while at.det().abs() < 0.25 && sw > 1 && sh > 1 {
            let (hw, hh) = (sw / 2, sh / 2);
            let half = half(&src, sw, sh);
            // the halves cover the same picture, also when a side was odd
            at = at.of(&Affine::scale(sw as f32 / hw as f32, sh as f32 / hh as f32));
            (src, sw, sh) = (half.into(), hw, hh);
        }
        let r = at.rect(&Rect::new(0, 0, sw as i32, sh as i32)).grow(1);
        // not more than a canvas could ever show
        let r = r.and(&Rect::new(-20_000, -20_000, 40_000, 40_000));
        let back = at.back();
        let keys: Vec<Key> = keys_in(&r).collect();
        let get = |x: i32, y: i32| -> [f32; 4] { if x < 0 || y < 0 || x >= sw as i32 || y >= sh as i32 { [0.; 4] } else { src[y as usize * sw + x as usize].map(|v| v as f32) } };
        let tiles = keys.into_par_iter().filter_map(|k| {
            let tr = rect_of(k);
            let mut t = Tile::of([0; 4]);
            let mut any = false;
            for y in 0..T {
                for x in 0..T {
                    let (u, v) = back.at((tr.x0 + x) as f32 + 0.5, (tr.y0 + y) as f32 + 0.5);
                    let (u, v) = (u - 0.5, v - 0.5);
                    if u <= -1. || v <= -1. || u >= sw as f32 || v >= sh as f32 { continue }
                    let (x0, y0) = (u.floor(), v.floor());
                    let (fx, fy) = (u - x0, v - y0);
                    let (x0, y0) = (x0 as i32, y0 as i32);
                    let (a, b, c, d) = (get(x0, y0), get(x0 + 1, y0), get(x0, y0 + 1), get(x0 + 1, y0 + 1));
                    let p: Px = std::array::from_fn(|i| { let (p, q) = (a[i] + (b[i] - a[i]) * fx, c[i] + (d[i] - c[i]) * fx); (p + (q - p) * fy + 0.5) as u8 });
                    if p[3] > 0 { any = true; t.0[(y * T + x) as usize] = p; }
                }
            }
            any.then(|| (k, Arc::new(t)))
        }).collect();
        Pixels { tiles, blank: [0; 4] }
    }
}

#[derive(Clone)]
pub struct Doc {
    pub w: i32,
    pub h: i32,
    pub dpi: u32,
    /// The paper under everything (straight), or none: clear.
    pub paper: Option<[u8; 3]>,
    /// Bottom first.
    pub layers: Vec<Arc<Layer>>,
}

impl Doc {
    pub fn new(w: i32, h: i32) -> Doc { Doc { w, h, dpi: 300, paper: Some([255; 3]), layers: vec![] } }
    pub fn rect(&self) -> Rect { Rect::new(0, 0, self.w, self.h) }
    pub fn get(&self, id: Id) -> Option<&Arc<Layer>> {
        fn find(v: &[Arc<Layer>], id: Id) -> Option<&Arc<Layer>> { v.iter().find_map(|l| if l.id == id { Some(l) } else { find(&l.kids, id) }) }
        find(&self.layers, id)
    }
    pub fn edit(&mut self, id: Id) -> Option<&mut Layer> {
        fn find(v: &mut [Arc<Layer>], id: Id) -> Option<&mut Layer> {
            let i = v.iter().position(|l| l.id == id || holds(l, id))?;
            let l = Arc::make_mut(&mut v[i]);
            if l.id == id { Some(l) } else { find(&mut l.kids, id) }
        }
        find(&mut self.layers, id)
    }
    /// Its group (`None`: the top) and its place in it.
    pub fn place(&self, id: Id) -> Option<(Option<Id>, usize)> {
        fn find(v: &[Arc<Layer>], up: Option<Id>, id: Id) -> Option<(Option<Id>, usize)> {
            v.iter().enumerate().find_map(|(i, l)| if l.id == id { Some((up, i)) } else { find(&l.kids, Some(l.id), id) })
        }
        find(&self.layers, None, id)
    }
    pub fn list(&self, group: Option<Id>) -> Option<&[Arc<Layer>]> { match group { None => Some(&self.layers), Some(g) => self.get(g).filter(|l| l.kind.is_group()).map(|l| l.kids.as_slice()) } }
    fn list_mut(&mut self, group: Option<Id>) -> Option<&mut Vec<Arc<Layer>>> { match group { None => Some(&mut self.layers), Some(g) => self.edit(g).filter(|l| l.kind.is_group()).map(|l| &mut l.kids) } }
    pub fn insert(&mut self, group: Option<Id>, at: usize, l: Arc<Layer>) -> bool {
        let Some(v) = self.list_mut(group) else { return false };
        let at = at.min(v.len());
        v.insert(at, l);
        true
    }
    /// Just over `id` (inside it when it is an open group), at the top when there is none.
    pub fn insert_over(&mut self, id: Option<Id>, l: Arc<Layer>) {
        let to = match id.and_then(|id| self.get(id)) {
            Some(g) if g.kind.is_group() && g.open => (Some(g.id), g.kids.len()),
            Some(o) => self.place(o.id).map_or((None, usize::MAX), |(g, i)| (g, i + 1)),
            None => (None, usize::MAX),
        };
        self.insert(to.0, to.1, l);
    }
    pub fn take(&mut self, id: Id) -> Option<Arc<Layer>> { let (g, i) = self.place(id)?; Some(self.list_mut(g)?.remove(i)) }
    /// Every layer with how deep it is in groups, top first as a layer list shows them; closed groups' insides only when `all`.
    pub fn rows(&self, all: bool) -> Vec<(Arc<Layer>, usize)> {
        fn walk(v: &[Arc<Layer>], depth: usize, all: bool, out: &mut Vec<(Arc<Layer>, usize)>) {
            for l in v.iter().rev() { out.push((l.clone(), depth)); if all || l.open { walk(&l.kids, depth + 1, all, out); } }
        }
        let mut out = vec![];
        walk(&self.layers, 0, all, &mut out);
        out
    }
    /// The layer the pen would go to first: the topmost one drawn on.
    pub fn first_paint(&self) -> Option<Id> { self.rows(true).iter().find(|(l, _)| l.kind.paintable() && !l.locked).or(self.rows(true).first()).map(|(l, _)| l.id) }
    pub fn seen(&self, id: Id) -> bool {
        fn walk(v: &[Arc<Layer>], id: Id) -> Option<bool> { v.iter().find_map(|l| if l.id == id { Some(l.visible) } else { walk(&l.kids, id).map(|s| s && l.visible) }) }
        walk(&self.layers, id).unwrap_or(false)
    }
}

/// `id` is inside `l`.
pub fn holds(l: &Layer, id: Id) -> bool { l.kids.iter().any(|k| k.id == id || holds(k, id)) }

/// What two states of a drawing show differently.
#[derive(Clone, Debug, PartialEq)]
pub enum Damage { None, Tiles(FxHashSet<Key>), All }
impl Damage {
    pub fn add(&mut self, o: Damage) {
        match (&mut *self, o) {
            (Damage::All, _) | (_, Damage::None) => {}
            (Damage::Tiles(a), Damage::Tiles(b)) => a.extend(b),
            (s, o) => *s = o,
        }
    }
    fn of(k: Option<FxHashSet<Key>>) -> Damage { match k { None => Damage::All, Some(k) if k.is_empty() => Damage::None, Some(k) => Damage::Tiles(k) } }
}

/// What has to be drawn again going from `a` to `b`.
pub fn damage(a: &Doc, b: &Doc) -> Damage {
    if (a.w, a.h, a.paper) != (b.w, b.h, b.paper) { return Damage::All }
    lists(&a.layers, &b.layers)
}
fn lists(a: &[Arc<Layer>], b: &[Arc<Layer>]) -> Damage {
    let mut out = Damage::None;
    let same = a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.id == y.id);
    if same { for (x, y) in a.iter().zip(b) { out.add(layers(x, y)); } return out }
    // moved, added or gone: all of what those cover (and what is clipped to or adjusted by a neighbour)
    if a.iter().chain(b).any(|l| l.clip || matches!(l.kind, Kind::Adjust)) { return a.iter().chain(b).fold(Damage::None, |mut d, l| { d.add(Damage::of(l.covers())); d }) }
    let order = |v: &[Arc<Layer>], w: &[Arc<Layer>]| v.iter().filter(|l| w.iter().any(|m| m.id == l.id)).map(|l| l.id).collect::<Vec<_>>();
    let moved = order(a, b) != order(b, a);
    for x in a { match b.iter().find(|y| y.id == x.id) { Some(y) if !moved => out.add(layers(x, y)), _ => out.add(Damage::of(x.covers())) } }
    for y in b { if moved || !a.iter().any(|x| x.id == y.id) { out.add(Damage::of(y.covers())); } }
    out
}
/// What going from one state of a layer to another changes in its own picture (its pixels, mask
/// and effects), however it is then put onto the others.
pub fn layer_damage(a: &Arc<Layer>, b: &Arc<Layer>) -> Damage {
    if Arc::ptr_eq(a, b) { return Damage::None }
    if a.effects != b.effects || a.mask_on != b.mask_on || a.mask.is_some() != b.mask.is_some() || a.kind.is_group() != b.kind.is_group() { return Damage::All }
    inside(a, b)
}
fn layers(a: &Arc<Layer>, b: &Arc<Layer>) -> Damage {
    if Arc::ptr_eq(a, b) || (!a.visible && !b.visible) { return Damage::None }
    let same = a.visible == b.visible && a.opacity == b.opacity && a.blend == b.blend && a.clip == b.clip && a.draft == b.draft && a.effects == b.effects && a.mask_on == b.mask_on && a.mask.is_some() == b.mask.is_some()
        && a.kind.is_group() == b.kind.is_group();
    if !same { let mut d = Damage::of(a.covers()); d.add(Damage::of(b.covers())); return d }
    inside(a, b)
}
fn inside(a: &Layer, b: &Layer) -> Damage {
    let mut keys: FxHashSet<Key> = a.pixels.changed(&b.pixels).collect();
    if let (Some(m), Some(n)) = (&a.mask, &b.mask) { if m.blank != n.blank { return Damage::of(b.covers()) } keys.extend(m.changed(n)); }
    match lists(&a.kids, &b.kids) { Damage::All => return Damage::All, Damage::Tiles(k) => keys.extend(k), Damage::None => {} }
    Damage::of(Some(reach(keys, a.margin())))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn doc() -> (Doc, Id, Id, Id) {
        let mut d = Doc::new(1000, 800);
        let (a, mut g, b) = (Layer::new("a", Kind::Paint), Layer::new("g", Kind::Group), Layer::new("b", Kind::Paint));
        let ids = (a.id, g.id, b.id);
        g.kids.push(Arc::new(b));
        d.layers = vec![Arc::new(a), Arc::new(g)];
        (d, ids.0, ids.1, ids.2)
    }
    #[test]
    fn layers_are_found_moved_and_taken_out_of_groups() {
        let (mut d, a, g, b) = doc();
        assert_eq!(d.place(b), Some((Some(g), 0)));
        assert_eq!(d.rows(true).iter().map(|(l, n)| (l.id, *n)).collect::<Vec<_>>(), [(g, 0), (b, 1), (a, 0)]);
        let l = d.take(a).unwrap();
        d.insert_over(Some(g), l);
        assert_eq!(d.place(a), Some((Some(g), 1)));
        d.edit(g).unwrap().open = false;
        assert_eq!(d.rows(false).len(), 1);
        d.edit(g).unwrap().visible = false;
        assert!(!d.seen(b));
    }
    #[test]
    fn only_what_changed_is_drawn_again() {
        let (mut d, a, g, b) = doc();
        d.edit(a).unwrap().pixels.edit((0, 0)).0[0] = [1; 4];
        d.edit(b).unwrap().pixels.edit((2, 2)).0[0] = [1; 4];
        let e = d.clone();
        assert_eq!(damage(&d, &e), Damage::None);
        d.edit(b).unwrap().pixels.edit((2, 2)).0[1] = [1; 4];
        assert_eq!(damage(&d, &e), Damage::Tiles([(2, 2)].into_iter().collect()));
        // a hidden group shows no change; showing it is one, where it has something
        let mut f = d.clone();
        f.edit(g).unwrap().visible = false;
        assert_eq!(damage(&d, &f), Damage::Tiles([(2, 2)].into_iter().collect()));
        let t = f.take(a).unwrap();
        f.insert(None, 9, t);
        assert!(matches!(damage(&d, &f), Damage::Tiles(k) if k.len() == 2));
        f.paper = None;
        assert_eq!(damage(&d, &f), Damage::All);
    }
    #[test]
    fn a_picture_is_fitted_and_stays_sharp() {
        let px: Vec<Px> = (0..100 * 50).map(|i| if i % 100 < 50 { [255, 0, 0, 255] } else { [0, 0, 255, 255] }).collect();
        let p = Picture::new(100, 50, px).fit(&Rect::new(0, 0, 1000, 1000));
        let l = p.lay();
        assert_eq!(l.at(100, 500), [255, 0, 0, 255]);
        assert_eq!(l.at(900, 500), [0, 0, 255, 255]);
        assert_eq!(l.at(500, 100), [0; 4]);
        let small = Picture { at: Affine::scale(0.1, 0.1), ..p }.lay();
        assert_eq!(small.at(2, 2), [255, 0, 0, 255]);
        assert!(small.bounds().w() <= 12);
    }
}
