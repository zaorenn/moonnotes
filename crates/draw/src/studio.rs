//! The open drawing: which layer the pen is on, the stroke being drawn, undo, and
//! everything a menu or a panel can do to layers. Each change ends as one undo step.

use crate::bend::Bend;
use crate::blend::{self, Blend};
use crate::brush::Brush;
use crate::compose::{self, Opts};
use crate::doc::{Damage, Doc, Id, Kind, Layer, Picture};
use crate::geom::{Affine, Rect};
use crate::guide::Guide;
use crate::select::{self, Join, Near};
use crate::stroke::{Mirror, Paint, Sample, Stroke};
use crate::tile::{Key, Mask, Pixels, Px, T, TU, premul, rect_of};
use std::sync::Arc;

/// Undo steps kept, and the most their own pixels may take.
const STEPS: usize = 200;
const BYTES: usize = 1 << 30;

#[derive(Clone)]
struct Step { doc: Doc, active: Id, selection: Option<Mask>, what: &'static str }

/// Pixels being moved, turned or resized: cut out of their layer until put down.
pub struct Lifted {
    pub layer: Id, pub picture: Picture, pub start: Affine, under: Pixels, pub bounds: Rect,
    /// Pulled out of its rectangle: where it is instead of `picture.at`.
    pub bend: Option<Bend>,
    /// Was bent and is a picture of its own by now.
    baked: bool,
    /// Comes back when it is put down where it was.
    redo: Vec<Step>,
}
impl Lifted {
    fn new(layer: Id, picture: Picture, under: Pixels, redo: Vec<Step>) -> Lifted { Lifted { layer, start: picture.at, bounds: Rect::new(0, 0, picture.w as i32, picture.h as i32), picture, under, bend: None, baked: false, redo } }
    fn lay(&self) -> Pixels { match &self.bend { Some(b) => b.lay(&self.picture.px, self.picture.w, self.picture.h), None => self.picture.lay() } }
    /// Its corners: left top, right top, right bottom, left bottom.
    pub fn corners(&self) -> [(f32, f32); 4] { match &self.bend { Some(b) => b.corners(), None => { let (w, h) = (self.bounds.w() as f32, self.bounds.h() as f32); [(0., 0.), (w, 0.), (w, h), (0., h)].map(|p| self.picture.at.at(p.0, p.1)) } } }
}

pub struct Studio {
    pub doc: Doc,
    pub active: Id,
    pub selection: Option<Mask>,
    /// The pen works on the active layer's mask.
    pub on_mask: bool,
    pub color: [u8; 3],
    pub mirror: Mirror,
    pub guide: Guide,
    /// How heavily the pen moves.
    pub weight: crate::stroke::Weight,
    /// No other has it, for as long as the program runs.
    pub own: u64,
    undo: Vec<Step>,
    redo: Vec<Step>,
    stroke: Option<(Stroke, Id, Step)>,
    pub lifted: Option<Lifted>,
    /// A change still being made (a slider being pulled) joins the step before.
    joined: Option<&'static str>,
    /// Goes up with every change.
    pub version: u64,
    seed: u32,
}

/// Why the pen does nothing there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum No { Hidden, Locked, NotPaint, Nothing }

impl Studio {
    pub fn new(doc: Doc) -> Studio {
        let active = doc.first_paint().unwrap_or(0);
        Studio { doc, active, selection: None, on_mask: false, color: [20, 20, 28], mirror: Mirror::Off, guide: Guide::default(), weight: Default::default(), own: crate::doc::new_id(), undo: vec![], redo: vec![], stroke: None, lifted: None, joined: None, version: 0, seed: 1 }
    }
    pub fn layer(&self) -> Option<&Arc<Layer>> { self.doc.get(self.active) }

    // ------------------------------------------------------------ undo

    fn step(&self, what: &'static str) -> Step { Step { doc: self.doc.clone(), active: self.active, selection: self.selection.clone(), what } }
    fn keep(&mut self, s: Step) {
        self.redo.clear();
        self.undo.push(s);
        self.joined = None;
        self.version += 1;
        if self.undo.len() > STEPS { self.undo.remove(0); }
        // the oldest go when their pixels, no longer used by a newer state, take too much
        while self.undo.len() > 8 && self.weight() > BYTES { self.undo.remove(0); }
    }
    /// What undo's own tiles take, from the latest steps' changes.
    fn weight(&self) -> usize {
        let tiles = |a: &Doc, b: &Doc| -> usize { a.rows(true).iter().map(|(l, _)| b.get(l.id).map_or(l.pixels.tiles.len(), |m| if Arc::ptr_eq(l, m) { 0 } else { l.pixels.changed(&m.pixels).count() })).sum() };
        let docs: Vec<&Doc> = self.undo.iter().map(|s| &s.doc).chain([&self.doc]).collect();
        docs.windows(2).map(|w| tiles(w[0], w[1])).sum::<usize>() * TU * TU * 4
    }
    /// One change as one step; `f` says whether it changed anything.
    pub fn change(&mut self, what: &'static str, f: impl FnOnce(&mut Studio) -> bool) -> bool {
        self.finish();
        let s = self.step(what);
        if !f(self) { (self.doc, self.active, self.selection) = (s.doc, s.active, s.selection); return false }
        self.keep(s);
        true
    }
    /// Like `change`, but one after another of the same kind are one step, until `settle`.
    pub fn pull(&mut self, what: &'static str, f: impl FnOnce(&mut Studio) -> bool) -> bool {
        if self.joined == Some(what) { let ok = f(self); if ok { self.version += 1; } return ok }
        let ok = self.change(what, f);
        if ok { self.joined = Some(what); }
        ok
    }
    pub fn settle(&mut self) { self.joined = None; }
    pub fn can_undo(&self) -> Option<&'static str> { self.undo.last().map(|s| s.what) }
    pub fn can_redo(&self) -> Option<&'static str> { self.redo.last().map(|s| s.what) }
    pub fn undo(&mut self) -> bool { if self.cancel() { return true } let Some(s) = self.undo.pop() else { return false }; let now = self.back_to(s); self.redo.push(now); true }
    pub fn redo(&mut self) -> bool { self.finish(); let Some(s) = self.redo.pop() else { return false }; let now = self.back_to(s); self.undo.push(now); true }
    fn back_to(&mut self, s: Step) -> Step {
        let now = Step { what: s.what, ..self.step("") };
        (self.doc, self.active, self.selection) = (s.doc, s.active, s.selection);
        if self.doc.get(self.active).is_none() { self.active = self.doc.first_paint().unwrap_or(0); }
        if self.layer().is_none_or(|l| l.mask.is_none()) { self.on_mask = false; }
        self.joined = None;
        self.version += 1;
        now
    }
    /// Ends what is still in the hand: a stroke, moved pixels.
    pub fn finish(&mut self) { if self.stroke.is_some() { self.pen_up(); } if self.lifted.is_some() { self.put_down(); } }
    /// Drops it instead. Says whether there was something.
    pub fn cancel(&mut self) -> bool {
        if let Some((_, _, s)) = self.stroke.take() { self.doc = s.doc; self.version += 1; return true }
        if let Some(l) = self.lifted.take() { if let Some(s) = self.undo.pop() { (self.doc, self.selection) = (s.doc, s.selection); } self.redo = l.redo; self.version += 1; return true }
        false
    }

    // ------------------------------------------------------------ the pen

    /// Pixels that are not the user's doing (a PDF's page once it is drawn): in every step back as well. None: let go of.
    pub fn supply(&mut self, id: Id, px: &Pixels) {
        fn put(v: &mut Vec<Arc<Layer>>, id: Id, px: &Pixels) { for l in v { if l.id == id { Arc::make_mut(l).pixels = px.clone(); } else if crate::doc::holds(l, id) { put(&mut Arc::make_mut(l).kids, id, px); } } }
        put(&mut self.doc.layers, id, px);
        for s in self.undo.iter_mut().chain(&mut self.redo) { put(&mut s.doc.layers, id, px); }
    }

    /// A 3D layer as it was just drawn from what it holds: no change of the user's.
    pub fn drawn(&mut self, id: Id, px: Pixels) { if let Some(l) = self.doc.edit(id) { l.pixels = px; self.version += 1; } }

    /// Whether the pen can draw on the active layer.
    pub fn may_draw(&self) -> Result<(), No> {
        let l = self.layer().ok_or(No::Nothing)?;
        if !self.doc.seen(l.id) { return Err(No::Hidden) }
        if l.locked { return Err(No::Locked) }
        if self.on_mask && l.mask.is_some() { return Ok(()) }
        if !l.kind.paintable() { return Err(No::NotPaint) }
        Ok(())
    }
    pub fn drawing(&self) -> bool { self.stroke.is_some() }
    pub fn pen_down(&mut self, brush: Brush, s: Sample) -> Result<(), No> {
        self.finish();
        self.may_draw()?;
        // a mask has no pixels to move
        if self.on_mask && brush.act.bends() { return Err(No::NotPaint) }
        let before = self.step("stroke");
        let id = self.active;
        self.seed = self.seed.wrapping_add(1);
        let Some(l) = self.doc.edit(id) else { return Err(No::Nothing) };
        let paint = Paint { color: self.color, lock_alpha: l.lock_alpha, selection: self.selection.clone(), mirror: self.mirror };
        let mut st = match (&l.mask, self.on_mask) { (Some(m), true) => Stroke::on_mask(brush, paint, m, self.seed), _ => Stroke::new(brush, paint, &l.pixels, self.seed) };
        st.weight = self.weight;
        st.add(s, &mut l.pixels);
        self.stroke = Some((st, id, before));
        self.version += 1;
        Ok(())
    }
    fn on_stroke(&mut self, f: impl FnOnce(&mut Stroke, &mut Pixels)) {
        let Some((st, id, _)) = &mut self.stroke else { return };
        let Some(l) = self.doc.edit(*id) else { return };
        f(st, &mut l.pixels);
        if let Some(m) = st.masked() { l.mask = Some(m); }
        self.version += 1;
    }
    pub fn pen_move(&mut self, s: Sample) { self.on_stroke(|st, px| { st.add(s, px); }) }
    /// Time goes on while the pen is held still.
    pub fn pen_wait(&mut self, t: f64) { self.on_stroke(|st, px| { st.wait(t, px); }) }
    /// A shape pulled out: the whole stroke goes through these points instead.
    pub fn pen_shape(&mut self, points: &[Sample]) { self.on_stroke(|st, px| { st.redo(points, px); }) }
    pub fn pen_up(&mut self) {
        self.on_stroke(|st, px| { st.end(px); });
        self.pen_shape_up();
    }
    /// A shape is done as it is.
    pub fn pen_shape_up(&mut self) {
        let Some((st, id, before)) = self.stroke.take() else { return };
        if let Some(l) = self.doc.edit(id) { let k: Vec<Key> = if st.brush.direct() { l.pixels.tiles.keys().copied().collect() } else { st.keys().into_iter().collect() }; l.pixels.tidy(k); }
        self.keep(before);
    }

    // ------------------------------------------------------------ filling, selecting

    /// What the bucket and the wand look at: the reference layers when there are some, else everything (or this layer alone).
    fn looked_at(&self, all: bool) -> Vec<Px> {
        let r = self.doc.rect();
        if !all { return self.layer().map(|l| l.pixels.read(&r)).unwrap_or_default() }
        let marked: Vec<Arc<Layer>> = self.doc.rows(true).into_iter().rev().filter(|(l, _)| l.reference && l.visible).map(|(l, _)| l).collect();
        let doc = if marked.is_empty() { self.doc.clone() } else { Doc { layers: marked, ..self.doc.clone() } };
        compose::region(&doc, &r, Opts::default())
    }
    pub fn bucket(&mut self, x: i32, y: i32, near: &Near, all: bool, opacity: f32) -> Result<(), No> {
        self.finish();
        self.may_draw()?;
        let mut m = select::like(&self.looked_at(all), &self.doc.rect(), x, y, near);
        if let Some(s) = &self.selection { m = select::join(Some(s), m, Join::Both, &self.doc.rect()).unwrap_or(Mask::new(0)); }
        self.fill_mask("bucket", &m, opacity);
        Ok(())
    }
    fn fill_mask(&mut self, what: &'static str, m: &Mask, opacity: f32) {
        let (c, on_mask) = (premul([self.color[0], self.color[1], self.color[2], 255]), self.on_mask);
        let grey = ((c[0] as u32 * 77 + c[1] as u32 * 150 + c[2] as u32 * 29) >> 8) as f32;
        self.change(what, |s| {
            let id = s.active;
            let Some(l) = s.doc.edit(id) else { return false };
            for (k, t) in &m.tiles {
                if let (Some(q), true) = (&mut l.mask, on_mask) { let to = q.edit(*k); for i in 0..TU * TU { let a = t.0[i] as f32 / 255. * opacity; to.0[i] = (to.0[i] as f32 + (grey - to.0[i] as f32) * a + 0.5) as u8; } continue }
                let lock = l.lock_alpha;
                let to = l.pixels.edit(*k);
                for i in 0..TU * TU { if t.0[i] > 0 { let o = blend::scaled(c, (t.0[i] as f32 * opacity + 0.5) as u8); to.0[i] = if lock { blend::inside(Blend::Normal, to.0[i], o) } else { blend::over(to.0[i], o) }; } }
            }
            l.pixels.tidy(m.tiles.keys().copied());
            true
        });
    }
    /// The selection (or the whole canvas) in the colour.
    pub fn fill(&mut self) -> Result<(), No> {
        self.may_draw()?;
        let r = self.doc.rect();
        let m = self.selection.clone().unwrap_or_else(|| select::rectangle((0., 0.), (r.x1 as f32, r.y1 as f32), &r));
        self.fill_mask("fill", &m, 1.);
        Ok(())
    }
    /// The inside of a closed line in the colour; `join`: one undo step with the line around it.
    pub fn fill_shape(&mut self, points: &[(f32, f32)], join: bool) -> Result<(), No> {
        self.may_draw()?;
        let r = self.doc.rect();
        let mut m = select::polygon(points, &r);
        if let Some(s) = &self.selection { m = select::join(Some(s), m, Join::Both, &r).unwrap_or(Mask::new(0)); }
        self.fill_mask("shape", &m, 1.);
        if join && self.undo.len() > 1 { self.undo.pop(); }
        Ok(())
    }
    /// Clears the selection's pixels, or the whole layer.
    pub fn clear(&mut self) -> Result<(), No> {
        self.may_draw()?;
        let sel = self.selection.clone();
        self.change("clear", |s| {
            let id = s.active;
            let Some(l) = s.doc.edit(id) else { return false };
            match sel { None => l.pixels = Pixels::default(), Some(m) => cut(&mut l.pixels, &m) }
            true
        });
        Ok(())
    }
    pub fn select(&mut self, m: Mask, how: Join) { let r = self.doc.rect(); self.change("select", |s| { s.selection = select::join(s.selection.as_ref(), m, how, &r); true }); }
    pub fn wand(&mut self, x: i32, y: i32, near: &Near, all: bool, how: Join) { let m = select::like(&self.looked_at(all), &self.doc.rect(), x, y, near); self.select(m, how); }
    pub fn select_none(&mut self) { if self.selection.is_some() { self.change("select", |s| { s.selection = None; true }); } }
    pub fn select_all(&mut self) { let r = self.doc.rect(); self.select(select::rectangle((0., 0.), (r.x1 as f32, r.y1 as f32), &r), Join::New); }
    pub fn select_invert(&mut self) { let r = self.doc.rect(); let Some(m) = &self.selection else { self.select_all(); return }; let m = select::invert(m, &r); self.select(m, Join::New); }
    /// What the layer covers, as a selection.
    pub fn select_layer(&mut self, id: Id, how: Join) {
        let Some(l) = self.doc.get(id).cloned() else { return };
        let px = compose::alone(&self.doc, &l);
        let mut m = Mask::new(0);
        for (k, t) in &px.tiles { let q = m.edit(*k); for i in 0..TU * TU { q.0[i] = t.0[i][3]; } }
        self.select(m, how);
    }
    pub fn reshape(&mut self, by: f32, soft: f32) { let r = self.doc.rect(); if let Some(m) = &self.selection { let m = select::reshape(m, by, soft, &r); self.change("select", |s| { s.selection = Some(m); true }); } }

    // ------------------------------------------------------------ moving pixels

    /// Takes the selected pixels (or all) of the layer into the hand. A placed picture is moved as it is.
    pub fn lift(&mut self) -> Result<(), No> {
        if self.lifted.is_some() { return Ok(()) }
        self.finish();
        let l = self.layer().ok_or(No::Nothing)?.clone();
        if l.locked { return Err(No::Locked) }
        if !self.doc.seen(l.id) { return Err(No::Hidden) }
        if let Kind::Picture(p) = &l.kind {
            let (s, redo) = (self.step("move"), std::mem::take(&mut self.redo));
            self.keep(s);
            self.lifted = Some(Lifted::new(l.id, p.clone(), Pixels::default(), redo));
            return Ok(())
        }
        if !l.kind.paintable() { return Err(No::NotPaint) }
        let mut up = l.pixels.clone();
        if let Some(m) = &self.selection { up = within(up, m); }
        let r = up.bounds();
        if r.is_empty() { return Err(No::Nothing) }
        let (s, redo) = (self.step("move"), std::mem::take(&mut self.redo));
        self.keep(s);
        let picture = Picture { w: r.w() as u32, h: r.h() as u32, px: Arc::new(up.read(&r)), at: Affine::shift(r.x0 as f32, r.y0 as f32) };
        let sel = self.selection.take();
        let mut under = l.pixels.clone();
        match &sel { None => under = Pixels::default(), Some(m) => cut(&mut under, m) }
        self.lifted = Some(Lifted::new(l.id, picture, under, redo));
        Ok(())
    }
    /// Where the lifted pixels are now.
    pub fn carry(&mut self, at: Affine) {
        let Some(l) = &mut self.lifted else { return };
        (l.picture.at, l.bend) = (at, None);
        self.lay_lifted();
    }
    /// Pulls them out of their rectangle.
    pub fn bend(&mut self, b: Bend) {
        let Some(l) = &mut self.lifted else { return };
        l.bend = Some(b);
        self.lay_lifted();
    }
    /// What is bent becomes a picture as it is now, to be moved and turned like any other.
    pub fn unbend(&mut self) {
        let Some(l) = &mut self.lifted else { return };
        if l.bend.is_none() { return }
        let px = l.lay();
        let r = px.bounds();
        if r.is_empty() { return }
        l.picture = Picture { w: r.w() as u32, h: r.h() as u32, px: Arc::new(px.read(&r)), at: Affine::shift(r.x0 as f32, r.y0 as f32) };
        (l.bounds, l.bend, l.baked) = (Rect::new(0, 0, r.w(), r.h()), None, true);
    }
    fn lay_lifted(&mut self) {
        let Some(l) = &self.lifted else { return };
        let (up, under, at, flat) = (l.lay(), l.under.clone(), l.picture.at, l.bend.is_none() && !l.baked);
        let Some(layer) = self.doc.edit(l.layer) else { return };
        // a placed picture is only ever moved; bent it is pixels
        if !flat && matches!(layer.kind, Kind::Picture(_)) { layer.kind = Kind::Paint; }
        if let Kind::Picture(p) = &mut layer.kind { p.at = at; layer.pixels = up; } else {
            // moved by whole pixels nothing is blurred
            let mut out = under;
            for (k, t) in up.tiles { let u = out.edit(k); for i in 0..TU * TU { u.0[i] = blend::over(u.0[i], t.0[i]); } }
            layer.pixels = out;
        }
        self.version += 1;
    }
    pub fn put_down(&mut self) {
        let Some(l) = self.lifted.take() else { return };
        let moved = l.bend.is_some() || l.baked || l.picture.at != l.start;
        if !moved { if let Some(s) = self.undo.pop() { (self.doc, self.selection) = (s.doc, s.selection); } self.redo = l.redo; }
        self.version += 1;
    }

    // ------------------------------------------------------------ layers

    pub fn add(&mut self, l: Layer) -> Id {
        let id = l.id;
        self.change("add-layer", |s| { let mut l = l; let (w, h) = (s.doc.w, s.doc.h); l.redraw(w, h); let over = Some(s.active); s.doc.insert_over(over, Arc::new(l)); s.active = id; s.on_mask = false; true });
        id
    }
    pub fn remove(&mut self, id: Id) -> bool {
        self.change("remove-layer", |s| {
            let Some((g, i)) = s.doc.place(id) else { return false };
            let gone = s.doc.take(id);
            if gone.is_some_and(|l| l.id == s.active || crate::doc::holds(&l, s.active)) {
                let near = s.doc.list(g).and_then(|v| v.get(i.min(v.len().wrapping_sub(1))).or(v.last())).map(|l| l.id);
                s.active = near.or(g).or(s.doc.first_paint()).unwrap_or(0);
                s.on_mask = false;
            }
            true
        })
    }
    pub fn duplicate(&mut self, id: Id, name: String) -> Option<Id> {
        let mut l = self.doc.get(id)?.duplicate();
        l.name = name;
        let new = l.id;
        self.change("duplicate-layer", |s| { let Some((g, i)) = s.doc.place(id) else { return false }; s.doc.insert(g, i + 1, Arc::new(l)); s.active = new; true }).then_some(new)
    }
    /// To place `at` of `group` as the list is without it.
    pub fn move_to(&mut self, id: Id, group: Option<Id>, at: usize) -> bool {
        if group == Some(id) || group.is_some_and(|g| self.doc.get(id).is_some_and(|l| crate::doc::holds(l, g))) || self.doc.place(id) == Some((group, at)) { return false }
        self.change("move-layer", |s| { let Some(l) = s.doc.take(id) else { return false }; s.doc.insert(group, at, l) })
    }
    /// Puts the layer into a group of its own.
    pub fn group(&mut self, id: Id, name: String) -> Option<Id> {
        let g = Layer::new(name, Kind::Group);
        let gid = g.id;
        self.change("group", |s| { let Some((up, i)) = s.doc.place(id) else { return false }; let Some(l) = s.doc.take(id) else { return false }; let mut g = g; g.kids.push(l); s.doc.insert(up, i, Arc::new(g)) }).then_some(gid)
    }
    pub fn ungroup(&mut self, id: Id) -> bool {
        self.change("ungroup", |s| {
            let Some((up, i)) = s.doc.place(id) else { return false };
            if !s.doc.get(id).is_some_and(|l| l.kind.is_group()) { return false }
            let Some(g) = s.doc.take(id) else { return false };
            for (n, l) in g.kids.iter().enumerate() { s.doc.insert(up, i + n, l.clone()); }
            if s.active == id { s.active = g.kids.last().map(|l| l.id).or(s.doc.first_paint()).unwrap_or(0); }
            true
        })
    }
    /// The layer's look (its effects, its mask; a group whole) as plain pixels.
    pub fn flatten_layer(&mut self, id: Id) -> bool {
        let Some(l) = self.doc.get(id).cloned() else { return false };
        let px = compose::alone(&self.doc, &l);
        self.change("rasterize", |s| { let Some(l) = s.doc.edit(id) else { return false }; (l.kind, l.pixels, l.effects, l.mask, l.kids) = (Kind::Paint, px, vec![], None, vec![]); if l.blend == Blend::Through { l.blend = Blend::Normal; } s.on_mask = false; true })
    }
    /// Joins the layer with the one under it, looking the same.
    pub fn merge_down(&mut self, id: Id) -> bool {
        let Some((g, i)) = self.doc.place(id) else { return false };
        let Some(under) = i.checked_sub(1).and_then(|i| self.doc.list(g)?.get(i).cloned()) else { return false };
        let Some(top) = self.doc.get(id).cloned() else { return false };
        // the two alone, as they lie, on nothing
        let both = Doc { paper: None, layers: vec![Arc::new(Layer { blend: Blend::Normal, opacity: 1., clip: false, ..(*under).clone() }), top], ..self.doc.clone() };
        let r = both.layers.iter().fold(Rect::EMPTY, |r, l| r.or(&l.covers().map_or(self.doc.rect(), |k| k.iter().fold(Rect::EMPTY, |r, k| r.or(&rect_of(*k))))));
        let px = compose::region(&both, &r, Opts::default());
        self.change("merge", |s| {
            s.doc.take(id);
            let Some(u) = s.doc.edit(under.id) else { return false };
            (u.kind, u.effects, u.mask, u.kids, u.pixels) = (Kind::Paint, vec![], None, vec![], Pixels::default());
            if u.blend == Blend::Through { u.blend = Blend::Normal; }
            if !r.is_empty() { u.pixels.write(&r, &px); }
            s.active = under.id;
            true
        })
    }
    /// Everything that shows as one layer; the hidden ones go.
    pub fn flatten_all(&mut self, name: String) -> bool {
        let r = self.doc.rect();
        let px = compose::region(&self.doc, &r, Opts { paper: false, drafts: true });
        self.change("flatten", |s| { let mut l = Layer::new(name, Kind::Paint); l.pixels.write(&r, &px); s.active = l.id; s.doc.layers = vec![Arc::new(l)]; true })
    }
    /// Everything that shows as a new layer over the rest.
    pub fn stamp_all(&mut self, name: String) -> Id {
        let r = self.doc.rect();
        let px = compose::region(&self.doc, &r, Opts { paper: false, drafts: true });
        let mut l = Layer::new(name, Kind::Paint);
        l.pixels.write(&r, &px);
        self.add(l)
    }
    /// Changes a layer's settings; `live` while a slider is being pulled.
    pub fn set(&mut self, id: Id, what: &'static str, live: bool, f: impl FnOnce(&mut Layer)) -> bool {
        let g = |s: &mut Studio| { let (w, h) = (s.doc.w, s.doc.h); let Some(l) = s.doc.edit(id) else { return false }; f(l); if matches!(l.kind, Kind::Fill(_) | Kind::Gradient(_)) { l.redraw(w, h); } true };
        if live { self.pull(what, g) } else { self.change(what, g) }
    }
    /// A mask from the selection (or showing everything).
    pub fn add_mask(&mut self, id: Id) -> bool {
        let sel = self.selection.clone();
        let ok = self.change("mask", |s| { let Some(l) = s.doc.edit(id) else { return false }; if l.mask.is_some() { return false } l.mask = Some(sel.unwrap_or(Mask::new(255))); l.mask_on = true; s.selection = None; true });
        if ok { self.active = id; self.on_mask = true; }
        ok
    }

    // ------------------------------------------------------------ the canvas

    /// Cut or widened to `r` of the canvas as it is.
    pub fn crop(&mut self, r: Rect) -> bool {
        if r.w() < 1 || r.h() < 1 || r == self.doc.rect() { return false }
        self.change("crop", |s| {
            fn shift(l: &Arc<Layer>, r: &Rect, was: (f32, f32)) -> Arc<Layer> {
                let mut l = (**l).clone();
                l.pixels = moved(&l.pixels, -r.x0, -r.y0);
                l.mask = l.mask.map(|m| moved(&m, -r.x0, -r.y0));
                if let Kind::Picture(p) = &mut l.kind { p.at = Affine::shift(-r.x0 as f32, -r.y0 as f32).of(&p.at); }
                if let Kind::Scene(c) = &mut l.kind { let mut to = (**c).clone(); to.moved(&Affine::shift(-r.x0 as f32, -r.y0 as f32), was.0, was.1); *c = Arc::new(to); }
                l.kids = l.kids.iter().map(|k| shift(k, r, was)).collect();
                if matches!(l.kind, Kind::Fill(_) | Kind::Gradient(_)) { l.redraw(r.w(), r.h()); }
                Arc::new(l)
            }
            let was = (s.doc.w as f32, s.doc.h as f32);
            s.doc.layers = s.doc.layers.iter().map(|l| shift(l, &r, was)).collect();
            (s.doc.w, s.doc.h) = (r.w(), r.h());
            s.selection = None;
            true
        })
    }
    /// The whole picture through a map (resized, turned, mirrored) onto a canvas of `w` × `h`.
    pub fn remap(&mut self, what: &'static str, m: Affine, w: i32, h: i32) -> bool {
        self.change(what, |s| {
            fn go(l: &Arc<Layer>, m: &Affine, w: i32, h: i32, was: (f32, f32)) -> Arc<Layer> {
                let mut l = (**l).clone();
                match &mut l.kind {
                    Kind::Picture(p) => { p.at = m.of(&p.at); }
                    Kind::Paint | Kind::Page(_) | Kind::Scene(_) => {
                        if let Kind::Scene(c) = &mut l.kind { let mut to = (**c).clone(); if to.moved(m, was.0, was.1) { *c = Arc::new(to); } else { l.kind = Kind::Paint; } }
                        let r = l.pixels.bounds(); if !r.is_empty() { l.pixels = Picture { w: r.w() as u32, h: r.h() as u32, px: Arc::new(l.pixels.read(&r)), at: m.of(&Affine::shift(r.x0 as f32, r.y0 as f32)) }.lay(); } }
                    _ => {}
                }
                if let Some(q) = &l.mask {
                    // as grey pixels, so what is outside keeps its blank
                    let r = q.bounds();
                    if !r.is_empty() {
                        let p = Picture { w: r.w() as u32, h: r.h() as u32, px: Arc::new(q.read(&r).into_iter().map(|v| [v, v, v, 255]).collect()), at: m.of(&Affine::shift(r.x0 as f32, r.y0 as f32)) }.lay();
                        let mut out = Mask::new(q.blank);
                        for (k, t) in &p.tiles { let o = out.edit(*k); for i in 0..TU * TU { let c = t.0[i]; o.0[i] = (c[0] as u32 + (q.blank as u32 * (255 - c[3] as u32) + 127) / 255).min(255) as u8; } }
                        l.mask = Some(out);
                    }
                }
                l.kids = l.kids.iter().map(|k| go(k, m, w, h, was)).collect();
                l.redraw(w, h);
                Arc::new(l)
            }
            let was = (s.doc.w as f32, s.doc.h as f32);
            s.doc.layers = s.doc.layers.iter().map(|l| go(l, &m, w, h, was)).collect();
            (s.doc.w, s.doc.h) = (w, h);
            s.selection = None;
            true
        })
    }
    pub fn resize(&mut self, w: i32, h: i32) -> bool { let m = Affine::scale(w as f32 / self.doc.w as f32, h as f32 / self.doc.h as f32); self.remap("resize", m, w, h) }
    pub fn turn(&mut self, right: bool) -> bool { let (w, h) = (self.doc.w, self.doc.h); let m = if right { Affine { a: 0., b: 1., c: -1., d: 0., e: h as f32, f: 0. } } else { Affine { a: 0., b: -1., c: 1., d: 0., e: 0., f: w as f32 } }; self.remap("turn", m, h, w) }
    pub fn mirror_all(&mut self, upright: bool) -> bool { let (w, h) = (self.doc.w, self.doc.h); let m = if upright { Affine { a: 1., d: -1., e: 0., f: h as f32, ..Affine::ID } } else { Affine { a: -1., d: 1., e: w as f32, f: 0., ..Affine::ID } }; self.remap("mirror", m, w, h) }
    /// How the pixels one sees changed since `old`.
    pub fn since(&self, old: &Doc) -> Damage { crate::doc::damage(old, &self.doc) }
}

/// `px` where `m` has something.
pub fn within(mut px: Pixels, m: &Mask) -> Pixels {
    for (k, t) in px.tiles.iter_mut() { let mt = m.get(*k); let t = Arc::make_mut(t); for i in 0..TU * TU { t.0[i] = blend::scaled(t.0[i], mt.map_or(m.blank, |m| m.0[i])); } }
    let keys: Vec<Key> = px.tiles.keys().copied().collect();
    px.tidy(keys);
    px
}
fn cut(px: &mut Pixels, m: &Mask) {
    let keys: Vec<Key> = px.tiles.keys().copied().collect();
    for k in &keys { let mt = m.get(*k); if mt.is_none() && m.blank == 0 { continue } let t = px.edit(*k); for i in 0..TU * TU { t.0[i] = blend::scaled(t.0[i], 255 - mt.map_or(m.blank, |m| m.0[i])); } }
    px.tidy(keys);
}
fn moved<P: Copy + PartialEq + Send + Sync>(m: &crate::tile::Map<P>, dx: i32, dy: i32) -> crate::tile::Map<P> {
    let mut out = crate::tile::Map::new(m.blank);
    if dx % T == 0 && dy % T == 0 { out.tiles = m.tiles.iter().map(|(k, t)| ((k.0 + dx / T, k.1 + dy / T), t.clone())).collect(); return out }
    let r = m.bounds();
    if !r.is_empty() { out.write(&Rect::sized(r.x0 + dx, r.y0 + dy, r.w(), r.h()), &m.read(&r)); }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn open() -> Studio { let mut d = Doc::new(600, 400); d.layers.push(Arc::new(Layer::new("a", Kind::Paint))); Studio::new(d) }
    fn at(s: &Studio, x: i32, y: i32) -> Px { compose::region(&s.doc, &Rect::sized(x, y, 1, 1), Opts::default())[0] }
    fn pen() -> Brush { Brush { size: 20., smooth: 0., ..Brush::default() } }
    fn draw(s: &mut Studio, a: (f32, f32), b: (f32, f32)) {
        s.pen_down(pen(), Sample { x: a.0, y: a.1, p: 1., ..Default::default() }).unwrap();
        for i in 1..=10 { let k = i as f32 / 10.; s.pen_move(Sample { x: a.0 + (b.0 - a.0) * k, y: a.1 + (b.1 - a.1) * k, p: 1., t: i as f64 * 8., ..Default::default() }); }
        s.pen_up();
    }
    const INK: Px = [20, 20, 28, 255];
    #[test]
    fn strokes_are_undone_one_by_one() {
        let mut s = open();
        draw(&mut s, (50., 50.), (200., 50.));
        draw(&mut s, (50., 150.), (200., 150.));
        assert_eq!((at(&s, 100, 50), at(&s, 100, 150)), (INK, INK));
        s.undo();
        assert_eq!((at(&s, 100, 50), at(&s, 100, 150)), (INK, [255; 4]));
        s.undo();
        assert!(!s.undo());
        assert_eq!(at(&s, 100, 50), [255; 4]);
        s.redo(); s.redo();
        assert_eq!(at(&s, 100, 150), INK);
        assert!(s.can_redo().is_none());
    }
    #[test]
    fn the_pen_says_why_it_cannot_draw() {
        let mut s = open();
        let id = s.active;
        s.set(id, "lock", false, |l| l.locked = true);
        assert_eq!(s.pen_down(pen(), Sample::default()), Err(No::Locked));
        s.set(id, "lock", false, |l| { l.locked = false; l.visible = false; });
        assert_eq!(s.pen_down(pen(), Sample::default()), Err(No::Hidden));
        s.add(Layer::new("g", Kind::Group));
        assert_eq!(s.may_draw(), Err(No::NotPaint));
    }
    #[test]
    fn a_pulled_slider_is_one_step() {
        let mut s = open();
        let id = s.active;
        for i in 0..10 { s.set(id, "opacity", true, |l| l.opacity = i as f32 / 10.); }
        s.settle();
        s.set(id, "opacity", true, |l| l.opacity = 0.2);
        s.undo();
        assert_eq!(s.doc.get(id).unwrap().opacity, 0.9);
        s.undo();
        assert_eq!(s.doc.get(id).unwrap().opacity, 1.);
        assert!(s.can_undo().is_none());
    }
    #[test]
    fn selected_pixels_are_carried_and_put_back_by_undo() {
        let mut s = open();
        draw(&mut s, (50., 50.), (250., 50.));
        let r = s.doc.rect();
        s.select(select::rectangle((0., 0.), (150., 100.), &r), Join::New);
        s.lift().unwrap();
        let from = s.lifted.as_ref().unwrap().start;
        s.carry(Affine::shift(0., 200.).of(&from));
        assert_eq!((at(&s, 100, 50), at(&s, 100, 250), at(&s, 200, 50)), ([255; 4], INK, INK));
        s.put_down();
        s.undo();
        assert_eq!((at(&s, 100, 50), at(&s, 100, 250)), (INK, [255; 4]));
        assert!(s.selection.is_some());
        // given up in the middle: as it was, and no step left behind
        s.lift().unwrap();
        s.carry(Affine::shift(5., 5.).of(&from));
        assert!(s.cancel());
        assert_eq!(at(&s, 100, 50), INK);
        assert_eq!(s.can_undo(), Some("select"));
    }
    #[test]
    fn what_is_lifted_can_be_bent_and_let_go() {
        let mut s = Studio::new(Doc::new(600, 600));
        s.add(Layer::new("a", Kind::Paint));
        s.select(select::rectangle((100., 100.), (200., 200.), &s.doc.rect()), Join::New);
        s.fill().unwrap();
        s.undo(); s.redo(); s.undo();
        s.redo();
        s.undo();
        let could = s.can_redo();
        // lifted and put down where it was: nothing happened, not even to redo
        s.fill().unwrap();
        s.select_none();
        s.undo();
        s.lift().unwrap();
        s.finish();
        assert!(s.can_redo().is_some() && could.is_some() && s.selection.is_some());
        s.lift().unwrap();
        s.bend(Bend::Corners([(300., 300.), (400., 320.), (400., 380.), (300., 400.)]));
        let seen = |s: &Studio, x, y| s.layer().unwrap().pixels.at(x, y)[3];
        assert_eq!((seen(&s, 350, 350), seen(&s, 150, 150), seen(&s, 395, 305)), (255, 0, 0));
        s.unbend();
        let at = s.lifted.as_ref().unwrap().picture.at;
        s.carry(Affine::shift(0., 100.).of(&at));
        assert_eq!((seen(&s, 350, 450), seen(&s, 350, 310)), (255, 0));
        s.finish();
        assert!(s.undo());
        assert_eq!((seen(&s, 350, 450), seen(&s, 150, 150)), (0, 255));
        // given up while bent
        s.lift().unwrap();
        s.bend(Bend::Corners([(300., 300.), (400., 320.), (400., 380.), (300., 400.)]));
        assert!(s.cancel() && seen(&s, 150, 150) == 255 && seen(&s, 350, 350) == 0);
    }
    #[test]
    fn layers_join_looking_the_same() {
        let mut s = open();
        draw(&mut s, (50., 50.), (250., 50.));
        let mut l = Layer::new("b", Kind::Paint);
        l.blend = Blend::Multiply;
        l.opacity = 0.7;
        l.effects.push(crate::effects::Effect::new(crate::effects::Fx::Blur { radius: 6. }));
        s.color = [200, 80, 40];
        let id = s.add(l);
        draw(&mut s, (60., 55.), (300., 90.));
        let see = |s: &Studio| compose::flatten(&s.doc, Opts::default());
        let before = see(&s);
        assert!(s.merge_down(id));
        assert_eq!(s.doc.layers.len(), 1);
        let after = see(&s);
        let worst = before.iter().zip(&after).flat_map(|(a, b)| (0..4).map(move |i| (a[i] as i32 - b[i] as i32).abs())).max().unwrap();
        assert!(worst <= 3, "{worst}");
        s.undo();
        assert!(see(&s) == before);
    }
    #[test]
    fn groups_open_and_close_around_layers() {
        let mut s = open();
        let a = s.active;
        let g = s.group(a, "g".into()).unwrap();
        assert_eq!(s.doc.place(a), Some((Some(g), 0)));
        assert!(!s.move_to(g, Some(g), 0));
        let b = s.add(Layer::new("b", Kind::Paint));
        assert_eq!(s.doc.place(b), Some((Some(g), 1)));
        assert!(s.move_to(b, None, 0));
        assert!(s.ungroup(g));
        assert_eq!(s.doc.layers.iter().map(|l| l.id).collect::<Vec<_>>(), [b, a]);
        s.active = a;
        s.remove(a);
        assert_eq!(s.active, b);
    }
    #[test]
    fn the_canvas_is_cropped_turned_and_resized() {
        let mut s = open();
        draw(&mut s, (50., 50.), (200., 50.));
        s.crop(Rect::new(40, 30, 440, 330));
        assert_eq!((s.doc.w, s.doc.h, at(&s, 60, 20)), (400, 300, INK));
        s.turn(true);
        assert_eq!((s.doc.w, s.doc.h, at(&s, 300 - 1 - 20, 60)), (300, 400, INK));
        s.turn(false);
        assert_eq!(at(&s, 60, 20), INK);
        s.resize(200, 150);
        assert_eq!((s.doc.w, at(&s, 30, 10)), (200, INK));
        s.mirror_all(false);
        assert_eq!(at(&s, 170, 10), INK);
        for _ in 0..5 { s.undo(); }
        assert_eq!((s.doc.w, at(&s, 100, 50)), (600, INK));
    }
    #[test]
    fn a_mask_hides_and_the_bucket_fills_up_to_the_lines() {
        let mut s = open();
        for (a, b) in [((100., 100.), (300., 100.)), ((300., 100.), (300., 300.)), ((300., 300.), (100., 300.)), ((100., 300.), (100., 100.))] { draw(&mut s, a, b); }
        let lines = s.active;
        let fill = s.add(Layer::new("fill", Kind::Paint));
        s.color = [255, 200, 0];
        s.bucket(200, 200, &Near::default(), true, 1.).unwrap();
        assert_eq!((at(&s, 200, 200), at(&s, 50, 50)), ([255, 200, 0, 255], [255; 4]));
        assert!(s.doc.get(lines).unwrap().pixels.at(200, 200)[3] == 0);
        s.add_mask(fill);
        s.color = [0, 0, 0];
        draw(&mut s, (120., 200.), (280., 200.));
        assert_eq!((at(&s, 200, 200), at(&s, 200, 230)), ([255; 4], [255, 200, 0, 255]));
        s.undo(); s.undo();
        assert_eq!(at(&s, 200, 200), [255, 200, 0, 255]);
        assert!(!s.on_mask);
    }
}
