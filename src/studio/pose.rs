//! 3D figures posed right on the canvas, in the layer they are drawn in: pull a hand and the arm
//! comes along, turn a joint by its rings, walk round it all by dragging beside it.
//!
//! A scene layer holds what stands there (`three::Scene`) and is drawn into its pixels in the
//! background: quick and rough while a hand is at it, fine once it is let go of.

use super::*;
use crate::design::{self, ToastTone, color};
use moon_draw::three::doll::Build;
use moon_draw::three::math::*;
use moon_draw::three::model::Model;
use moon_draw::three::pack::{self, Got, Pack};
use moon_draw::three::pose::{Pose, Posed};
use moon_draw::three::rig::Role;
use moon_draw::three::{Eye, Figure, Kept, Scene, Source};
use moon_draw::tile::Pixels as Tiles;
use std::collections::HashMap;
use std::path::Path;

/// How a pull beside the figures (or on a button) moves the camera.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cam { Orbit, Slide, Near }

/// What is in the hand.
enum What {
    Cam(Cam, /** A click there lets go of what is chosen. */ bool),
    /// A point of a body: which bone's, where on it, where in the world, and how much further it hangs than it is carried.
    Limb { figure: u32, bone: usize, grip: V3, at: V3, off: V3 },
    /// A ring round a joint (or a whole thing, `bone` none).
    Ring { figure: u32, bone: Option<usize>, axis: V3, pivot: V3, along: (f32, f32), per: f32, round: Option<(f32, f32)> },
    /// Slid over the ground, or freely.
    Place { figure: u32, at: V3 },
    Lift { figure: u32, at: V3 },
    /// Turned about where it stands.
    Spin { figure: u32, pivot: V3, from: f32 },
}
pub struct Drag { what: What, layer: Id, /** In the canvas's device pixels. */ from: (f32, f32), start: Arc<Scene>, moved: bool, right: bool }

/// What the pointer is over.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Over { Joint(Role, usize), Ring(usize), Ground, Lift, Spin }

struct Shown { scene: Arc<Scene>, size: (i32, i32), full: bool }
/// Where everything of a scene stands, worked out once for each state of it.
struct Known { scene: Arc<Scene>, stood: HashMap<u32, Posed>, boxes: HashMap<usize, (V3, V3)> }

#[derive(Default)]
pub struct Posing {
    pub figure: Option<u32>,
    pub bone: Option<usize>,
    /// The scene layer last chosen, and the tool before it.
    on: Option<Id>,
    before: Tool,
    shown: HashMap<Id, Shown>,
    /// The last finished pictures: undoing to one of them draws nothing.
    drawn: std::collections::VecDeque<(Arc<Scene>, (i32, i32), Tiles)>,
    busy: bool,
    /// While a hand is at it the picture is made so many times smaller.
    by: usize,
    known: RefCell<Option<Known>>,
    pub copied: Option<(Vec<(Role, Quat)>, V3)>,
    pub loading: usize,
    /// A zip with several models, and whether the one chosen goes into the scene that is open.
    pub pack: Option<(Arc<Pack>, bool)>,
    pub ui: pose_tab::Ui,
}

/// Where a joint's dot is pulled from: the bone that has to move for it, and its place on it.
fn puller(f: &Figure, r: Role, b: usize) -> (usize, Role) {
    let rig = f.kept.model.rig.as_ref();
    let get = |r: Role| rig.and_then(|g| g.get(r)).map(|b| (b, r));
    match r.left() {
        Role::UPPER_ARM => get(Role::SHOULDER.sided(r.is_right())), Role::UPPER_LEG | Role::SPINE => get(Role::HIPS), _ => None,
    }.unwrap_or((b, r))
}

impl StudioView {
    // ------------------------------------------------------------ the scene on hand

    pub(super) fn scene(&self) -> Option<(Id, Arc<Scene>)> { let l = self.s().layer()?; if let Kind::Scene(s) = &l.kind { Some((l.id, s.clone())) } else { None } }
    /// The figure being worked on.
    pub(super) fn figure<'a>(&self, s: &'a Scene) -> Option<&'a Figure> { s.get(self.posing.figure?) }
    pub(super) fn role(&self, f: &Figure) -> Option<Role> { let b = self.posing.bone?; f.kept.model.rig.as_ref()?.role(b) }

    /// The scene changed by `f`, as one step with what is pulled at once; `done`: that was the last of it.
    pub(super) fn scene_pull(&mut self, done: bool, cx: &mut Context<Self>, f: impl FnOnce(&mut Scene)) {
        let Some((id, _)) = self.scene() else { return };
        self.edit(cx, |s| { s.pull("pose", |s| with(s, id, f)); if done { s.settle(); } });
    }
    pub(super) fn figure_pull(&mut self, done: bool, cx: &mut Context<Self>, f: impl FnOnce(&mut Figure)) {
        let Some(id) = self.posing.figure else { return };
        self.scene_pull(done, cx, |s| if let Some(g) = s.get_mut(id) { f(g) });
    }
    /// The pose of the figure on hand changed by `f`.
    pub(super) fn pose_pull(&mut self, done: bool, cx: &mut Context<Self>, f: impl FnOnce(&Figure, &mut Pose)) {
        self.figure_pull(done, cx, |g| { let mut p = g.pose.clone(); f(g, &mut p); g.pose = p; });
    }

    /// The tool and the tab go with the kind of layer that is chosen.
    pub(super) fn pose_follow(&mut self) {
        if !self.ready() { return }
        let now = self.scene();
        let id = now.as_ref().map(|s| s.0);
        if id != self.posing.on {
            if id.is_some() {
                if self.tool != Tool::Pose && self.s().lifted.is_none() { self.posing.before = self.tool; self.tool = Tool::Pose; }
                (self.posing.figure, self.posing.bone) = (None, None);
            } else {
                if self.tool == Tool::Pose { self.tool = self.posing.before; }
            }
            self.posing.on = id;
        }
        let Some((_, s)) = now else { return };
        if self.figure(&s).is_none() { self.posing.bone = None; self.posing.figure = s.figures.first().map(|f| f.id).filter(|_| s.figures.len() == 1 || self.posing.figure.is_some()); }
        if self.figure(&s).is_some_and(|f| self.posing.bone.is_some_and(|b| b >= f.kept.model.bones.len())) { self.posing.bone = None; }
    }
    /// The pose tool asked for: on the nearest scene, or on a new mannequin when there is none.
    pub(super) fn pose_tool(&mut self, cx: &mut Context<Self>) {
        if self.scene().is_none() {
            let there = self.s().doc.rows(true).iter().find(|(l, _)| matches!(l.kind, Kind::Scene(_))).map(|(l, _)| l.id);
            match there { Some(id) => self.choose_layer(id, cx), None => { self.new_doll(Build::man(), cx); return } }
        }
        self.set_tool(Tool::Pose, cx);
    }

    // ------------------------------------------------------------ drawing it

    /// What the file already shows is not drawn again.
    pub(super) fn scenes_known(&mut self) {
        self.posing.shown.clear();
        self.posing.drawn.clear();
        for p in &self.pages {
            for (l, _) in p.doc.rows(true) { if let Kind::Scene(s) = &l.kind && !l.pixels.tiles.is_empty() { self.posing.shown.insert(l.id, Shown { scene: s.clone(), size: (p.doc.w, p.doc.h), full: true }); } }
        }
    }
    fn undrawn(&self, page: usize, full: bool) -> Option<(Id, Arc<Scene>, Tiles)> {
        let d = &self.pages.get(page)?.doc;
        d.rows(true).iter().find_map(|(l, _)| { let Kind::Scene(s) = &l.kind else { return None }; let ok = self.posing.shown.get(&l.id).is_some_and(|k| Arc::ptr_eq(&k.scene, s) && k.size == (d.w, d.h) && (k.full || !full)); (!ok).then(|| (l.id, s.clone(), l.pixels.clone())) })
    }
    pub(super) fn scenes_pending(&self) -> bool { self.undrawn(self.at, true).is_some() }
    /// Before a frame: what changed is drawn in the background, the latest state first.
    pub(super) fn draw_scenes(&mut self, cx: &mut Context<Self>) {
        if self.posing.busy { return }
        let live = self.slide.is_some() || matches!(self.gesture, Some(Gesture::Pose(_)));
        let Some((id, scene, old)) = self.undrawn(self.at, !live) else { return };
        let (w, h) = (self.s().doc.w, self.s().doc.h);
        // undone or done again: that picture was drawn already
        if let Some(px) = self.posing.drawn.iter().find(|d| Arc::ptr_eq(&d.0, &scene) && d.1 == (w, h)).map(|d| d.2.clone()) {
            self.pages[self.at].drawn(id, px);
            self.posing.shown.insert(id, Shown { scene, size: (w, h), full: true });
            self.show(cx);
            return;
        }
        // no finer than one sees
        let by = if live { self.posing.by.max((1. / self.view.zoom) as usize).clamp(1, 6) } else { 1 };
        self.posing.busy = true;
        cx.spawn(async move |me, cx| {
            let s = scene.clone();
            let (px, took) = cx.background_executor().spawn(async move { let t = Instant::now(); let px = s.tiles(w, h, by, if live { 1 } else { 2 }, &old); (px, t.elapsed()) }).await;
            let _ = me.update(cx, |me, cx| {
                me.posing.busy = false;
                if live { let ms = took.as_millis(); if ms > 42 { me.posing.by = (by + 1).min(6); } else if ms < 14 { me.posing.by = by.saturating_sub(1).max(1); } }
                if !live { me.posing.drawn.push_back((scene.clone(), (w, h), px.clone())); if me.posing.drawn.len() > 16 { me.posing.drawn.pop_front(); } }
                // a finished picture of what is no longer there would only flash by
                let p = me.pages.iter_mut().find(|p| (p.doc.w, p.doc.h) == (w, h) && p.doc.get(id).is_some_and(|l| live || matches!(&l.kind, Kind::Scene(s) if Arc::ptr_eq(s, &scene))));
                if let Some(p) = p { p.drawn(id, px); me.posing.shown.insert(id, Shown { scene, size: (w, h), full: !live }); }
                if live { me.redraw(cx); } else { me.changed(cx); }
            });
        }).detach();
    }
    /// At once and for good: before the file is written or shown elsewhere.
    pub(super) fn settle_scenes(&mut self) {
        for i in 0..self.pages.len() {
            while let Some((id, scene, old)) = self.undrawn(i, true) {
                let (w, h) = (self.pages[i].doc.w, self.pages[i].doc.h);
                let px = scene.tiles(w, h, 1, 2, &old);
                self.pages[i].drawn(id, px);
                self.posing.shown.insert(id, Shown { scene, size: (w, h), full: true });
            }
        }
    }

    // ------------------------------------------------------------ where things are on the screen

    /// `f` with where the figures of `s` stand.
    fn known<R>(&self, s: &Arc<Scene>, f: impl FnOnce(&Known) -> R) -> R {
        let mut k = self.posing.known.borrow_mut();
        if !k.as_ref().is_some_and(|k| Arc::ptr_eq(&k.scene, s)) {
            let boxes = k.take().map(|k| k.boxes).unwrap_or_default();
            *k = Some(Known { scene: s.clone(), stood: HashMap::new(), boxes });
        }
        let k = k.as_mut().expect("just put there");
        for g in &s.figures {
            if !g.hidden && self.posing.figure == Some(g.id) && !k.stood.contains_key(&g.id) { k.stood.insert(g.id, g.stands()); }
            k.boxes.entry(Arc::as_ptr(&g.kept) as usize).or_insert_with(|| g.kept.model.reach(&g.kept.body().posed(&Pose::default()).places));
        }
        f(k)
    }
    fn eye(&self, s: &Scene) -> Eye { s.eye(self.s().doc.w as f32, self.s().doc.h as f32) }
    /// A point of the world on the canvas pane; none behind the camera.
    fn seen(&self, e: &Eye, p: V3) -> Option<(f32, f32)> { let (x, y, z) = e.to(p); (z > 0.03).then(|| self.view.to_screen(x, y)) }
    /// The dots on the figure's joints, the nearest to the eye last.
    pub(super) fn joints(&self, s: &Arc<Scene>) -> Vec<(Role, usize, (f32, f32))> {
        let Some(f) = self.figure(s).filter(|f| !f.hidden) else { return vec![] };
        let Some(rig) = &f.kept.model.rig else { return vec![] };
        let (e, base) = (self.eye(s), f.place());
        let at: Vec<(Role, usize, V3)> = self.known(s, |k| { let p = &k.stood[&f.id].places; Role::all().filter_map(|r| { let b = rig.get(r)?; Some((r, b, base.at(p[b].t))) }).collect() });
        // fingers only where they are large enough to be taken hold of
        let large = |right: bool| { let get = |r: Role| at.iter().find(|j| j.0 == r.sided(right)).and_then(|j| self.seen(&e, j.2)); match (get(Role::HAND), get(Role::finger(2, 0))) { (Some(a), Some(b)) => (a.0 - b.0).hypot(a.1 - b.1) > 34. * self.scale, _ => false } };
        let hands = [large(false), large(true)];
        let mut v: Vec<(Role, usize, (f32, f32), f32)> = at.into_iter()
            .filter(|(r, ..)| match r.as_finger() { Some(_) => hands[r.is_right() as usize], None => !matches!(r.left(), Role::SHOULDER) && !(*r == Role::UPPER_CHEST && rig.get(Role::CHEST).is_some()) })
            .filter_map(|(r, b, p)| Some((r, b, self.seen(&e, p)?, e.to(p).2))).collect();
        v.sort_by(|a, b| b.3.total_cmp(&a.3));
        v.into_iter().map(|(r, b, p, _)| (r, b, p)).collect()
    }
    /// The chosen joint's rings (or a thing's own): the middle, the three axes and how large they are.
    fn rings(&self, s: &Arc<Scene>) -> Option<(V3, [V3; 3], f32, Eye)> {
        let f = self.figure(s).filter(|f| !f.hidden)?;
        let e = self.eye(s);
        let (mid, axes) = match self.posing.bone {
            Some(b) => self.known(s, |k| { let p = &k.stood[&f.id]; let q = f.turn * *p.turned.get(b)?; Some((f.place().at(p.places[b].t), [q.turn(V3::X), q.turn(V3::Y), q.turn(V3::Z)])) })?,
            None if !f.is_figure() => { let (lo, hi) = self.known(s, |k| k.boxes[&(Arc::as_ptr(&f.kept) as usize)]); (f.place().at((lo + hi) / 2.), [f.turn.turn(V3::X), f.turn.turn(V3::Y), f.turn.turn(V3::Z)]) }
            None => return None,
        };
        let z = (mid - e.at).dot(e.fwd);
        if z < 0.05 { return None }
        let finger = self.role(f).is_some_and(|r| r.as_finger().is_some());
        let r = if finger { 34. } else { 58. } * self.scale / self.view.zoom * z / e.k;
        Some((mid, axes, r, e))
    }
    /// A ring's points on the screen, each with whether it is on the near side.
    pub(super) fn ring_line(&self, s: &Arc<Scene>, i: usize) -> Vec<((f32, f32), bool)> {
        let Some((mid, axes, r, e)) = self.rings(s) else { return vec![] };
        let (n, r) = if i < 3 { (axes[i], r) } else { ((e.at - mid).unit(), r * 1.22) };
        let u = n.aside();
        let v = n.cross(u);
        (0..=72).filter_map(|k| { let g = k as f32 / 72. * std::f32::consts::TAU; let d = u * g.cos() + v * g.sin(); Some((self.seen(&e, mid + d * r)?, i == 3 || d.dot((e.at - mid).unit()) > -0.06)) }).collect()
    }
    /// The mark on the ground a figure is moved by: its middle, the ring to turn it, the arrow to lift it.
    pub(super) fn stand(&self, s: &Arc<Scene>) -> Option<Stand> {
        let f = self.figure(s).filter(|f| !f.hidden)?;
        if self.posing.bone.is_some() && f.is_figure() { return None }
        let e = self.eye(s);
        let (lo, hi) = self.known(s, |k| k.boxes[&(Arc::as_ptr(&f.kept) as usize)]);
        let pivot = f.place().at(v3(f.pose.shift.x, 0., f.pose.shift.z));
        let tall = (hi.y - lo.y).abs() * f.size.y;
        let wide = (hi.x - lo.x).max(hi.z - lo.z) * f.size.x.max(f.size.z);
        let r = if f.is_figure() { tall * 0.24 } else { wide * 0.62 }.clamp(0.08, 3.);
        let mid = self.seen(&e, pivot)?;
        let ring: Vec<(f32, f32)> = (0..=60).filter_map(|k| { let g = k as f32 / 60. * std::f32::consts::TAU; self.seen(&e, pivot + v3(g.cos(), 0., g.sin()) * r) }).collect();
        // the arrow beside it, so it isn't lost among the feet
        let side = pivot + e.right * (r * 1.02);
        let (a, b) = (self.seen(&e, side)?, self.seen(&e, side + V3::Y * (r * 0.75))?);
        Some(Stand { pivot, mid, ring, lift: (a, b) })
    }
    pub(super) fn pose_over(&self, p: (f32, f32)) -> Option<Over> {
        let (_, s) = self.scene()?;
        let near = |q: (f32, f32)| (q.0 - p.0).hypot(q.1 - p.1);
        let k = self.scale;
        // the ring one sees before what lies behind it; the dot in the middle before the rings
        let joints = self.joints(&s);
        let dot = joints.iter().rev().map(|j| (near(j.2), j)).filter(|j| j.0 < 9. * k).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, j)) = dot { return Some(Over::Joint(j.0, j.1)) }
        let off = |v: &[((f32, f32), bool)]| v.windows(2).filter(|w| w[0].1).map(|w| to_line(p, w[0].0, w[1].0)).fold(f32::MAX, f32::min);
        if let Some((i, d)) = (0..4).map(|i| (i, off(&self.ring_line(&s, i)))).min_by(|a, b| a.1.total_cmp(&b.1)) && d < 6.5 * k { return Some(Over::Ring(i)) }
        if let Some(j) = joints.iter().rev().map(|j| (near(j.2), j)).filter(|j| j.0 < 13. * k).min_by(|a, b| a.0.total_cmp(&b.0)) { return Some(Over::Joint(j.1.0, j.1.1)) }
        let st = self.stand(&s)?;
        if near(st.lift.1) < 13. * k || to_line(p, st.lift.0, st.lift.1) < 6. * k { return Some(Over::Lift) }
        if near(st.mid) < 13. * k { return Some(Over::Ground) }
        st.ring.windows(2).any(|w| to_line(p, w[0], w[1]) < 7. * k).then_some(Over::Spin)
    }

    // ------------------------------------------------------------ the hand

    pub(super) fn pose_press(&mut self, h: (f32, f32), m: Modifiers, other: bool, cx: &mut Context<Self>) {
        let Some((id, s)) = self.scene() else { return };
        if self.read_only { return }
        if !self.s().doc.seen(id) { self.refused(No::Hidden, cx); return }
        if self.s().layer().is_some_and(|l| l.locked) { self.refused(No::Locked, cx); return }
        let c = self.canvas_point(h);
        let e = self.eye(&s);
        let grab = |what: What| Some(Gesture::Pose(Box::new(Drag { what, layer: id, from: h, start: s.clone(), moved: false, right: other })));
        if other { self.gesture = grab(What::Cam(Cam::Slide, false)); return }
        let over = self.pose_over(h);
        let f = self.figure(&s);
        let what = match (over, f) {
            (Some(Over::Joint(r, b)), Some(f)) => {
                let base = f.place();
                let at = self.known(&s, |k| base.at(k.stood[&f.id].places[b].t));
                let (pull, _) = puller(f, r, b);
                self.posing.bone = Some(b);
                limb(f, pull, at)
            }
            (Some(Over::Ring(i)), Some(f)) => {
                let Some((mid, axes, r, e)) = self.rings(&s) else { return };
                let on = self.posing.bone;
                if i == 3 { let (x, y, _) = e.to(mid); What::Ring { figure: f.id, bone: on, axis: -e.fwd, pivot: mid, along: (0., 0.), per: 0., round: Some((x, y)) } }
                else {
                    // the way the ring runs where it was taken
                    let (n, u) = (axes[i], axes[i].aside());
                    let v = n.cross(u);
                    let near = (0..180).map(|k| { let g = k as f32 / 180. * std::f32::consts::TAU; let (x, y, z) = e.to(mid + (u * g.cos() + v * g.sin()) * r); ((x - c.0).hypot(y - c.1) + if z > e.to(mid).2 { 4. / self.view.zoom } else { 0. }, g) }).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(0., |v| v.1);
                    let at = |g: f32| { let (x, y, _) = e.to(mid + (u * g.cos() + v * g.sin()) * r); (x, y) };
                    let (a, b) = (at(near - 0.02), at(near + 0.02));
                    let d = (b.0 - a.0, b.1 - a.1);
                    let l = d.0.hypot(d.1).max(1e-4);
                    // seen nearly from its edge it still turns at a calm pace
                    let full = r * e.k / (mid - e.at).dot(e.fwd);
                    What::Ring { figure: f.id, bone: on, axis: n, pivot: mid, along: (d.0 / l, d.1 / l), per: 1. / (l / 0.04).max(full * 0.35), round: None }
                }
            }
            (Some(Over::Ground), Some(f)) => { let Some(st) = self.stand(&s) else { return }; What::Place { figure: f.id, at: st.pivot } }
            (Some(Over::Lift), Some(f)) => { let Some(st) = self.stand(&s) else { return }; What::Lift { figure: f.id, at: e.beside(st.pivot, c.0, c.1) } }
            (Some(Over::Spin), Some(f)) => { let Some(st) = self.stand(&s) else { return }; What::Spin { figure: f.id, pivot: st.pivot, from: e.on(st.pivot, V3::Y, c.0, c.1).map_or(0., |p| (p.x - st.pivot.x).atan2(p.z - st.pivot.z)) } }
            _ => match s.hit(c.0, c.1, self.s().doc.w as f32, self.s().doc.h as f32) {
                Some((fid, hit)) => {
                    self.posing.figure = Some(fid);
                    let Some(f) = s.get(fid) else { return };
                    let rig = f.kept.model.rig.as_ref();
                    self.posing.bone = rig.and_then(|r| f.body().role_over(r, hit.bone).and_then(|x| r.get(x)));
                    if rig.is_some() { limb(f, hit.bone, hit.at) } else { What::Place { figure: fid, at: hit.at } }
                }
                None => What::Cam(if m.shift { Cam::Slide } else if m.control || m.platform { Cam::Near } else { Cam::Orbit }, true),
            },
        };
        self.gesture = grab(what);
        self.show(cx);
    }
    /// A camera button is pressed: the pull goes on from there.
    pub(super) fn cam_press(&mut self, cam: Cam, p: Point<Pixels>, cx: &mut Context<Self>) {
        let Some((id, s)) = self.scene() else { return };
        self.gesture = Some(Gesture::Pose(Box::new(Drag { what: What::Cam(cam, false), layer: id, from: self.local(p), start: s, moved: false, right: false })));
        cx.notify();
    }

    pub(super) fn pose_to(&mut self, d: &mut Drag, h: (f32, f32), m: Modifiers, cx: &mut Context<Self>) {
        let (dx, dy) = (h.0 - d.from.0, h.1 - d.from.1);
        if !d.moved && dx.hypot(dy) < 3. * self.scale { return }
        d.moved = true;
        let (c0, c) = (self.canvas_point(d.from), self.canvas_point(h));
        let (w, tall) = (self.s().doc.w as f32, self.s().doc.h as f32);
        let mut s = (*d.start).clone();
        let e = s.eye(w, tall);
        let (limits, feet) = (self.prefs.pose_limits, self.prefs.pose_feet && !m.alt);
        match &d.what {
            What::Cam(cam, _) => {
                let (dx, dy) = (dx / self.scale, dy / self.scale);
                match cam {
                    Cam::Orbit => s.camera.orbit(if self.view.flip { -dx } else { dx } * 0.42, dy * 0.42),
                    Cam::Slide => { let high = s.lies(w, tall).2; s.camera.pan(c.0 - c0.0, c.1 - c0.1, high); }
                    Cam::Near => s.camera.zoom(1.007f32.powf(dx - dy)),
                }
            }
            What::Limb { figure, bone, grip, at, off } => {
                let Some(f) = s.get_mut(*figure) else { return };
                let to = f.place().inv().at(e.beside(*at, c.0, c.1)) - *off;
                let kept = f.kept.clone();
                let body = kept.body();
                let rig = kept.model.rig.as_ref();
                let role = rig.and_then(|r| body.role_over(r, *bone));
                let own = role.and_then(|r| rig?.get(r)).filter(|_| !kept.model.bones[*bone].loose).unwrap_or(*bone);
                let was = body.posed(&f.pose);
                if m.shift && role != Some(Role::HIPS) {
                    // this part alone turns, about its own joint
                    let (o, g) = (was.places[own].t, was.places[*bone].at(*grip));
                    let own = if (g - o).len() < 0.01 { kept.model.bones[own].parent.unwrap_or(own) } else { own };
                    let o = was.places[own].t;
                    body.turn(&mut f.pose, own, Quat::between(g - o, to - o));
                    if limits { body.hold(&mut f.pose, own); }
                } else {
                    let mut held = f.held.clone();
                    if feet && role == Some(Role::HIPS) { for r in [Role::FOOT, Role::FOOT.right()] { if !held.contains(&r) { held.push(r); } } }
                    body.pull(&mut f.pose, *bone, *grip, to, &held, limits);
                }
            }
            What::Ring { figure, bone, axis, pivot, along, per, round } => {
                let mut a = match round {
                    Some(o) => { let g = |p: (f32, f32)| (p.1 - o.1).atan2(p.0 - o.0); -(g(c) - g(c0)) }
                    None => ((c.0 - c0.0) * along.0 + (c.1 - c0.1) * along.1) * per,
                };
                if m.shift { let k = std::f32::consts::PI / 12.; a = (a / k).round() * k; }
                let Some(f) = s.get_mut(*figure) else { return };
                match bone {
                    Some(b) => { let kept = f.kept.clone(); kept.body().turn(&mut f.pose, *b, Quat::about(f.turn.inv().turn(*axis), a)); if limits { kept.body().hold(&mut f.pose, *b); } }
                    None => { let q = Quat::about(*axis, a); f.turn = (q * f.turn).unit(); f.at = *pivot + q.turn(f.at - *pivot); }
                }
            }
            What::Place { figure, at } => {
                let Some(f) = s.get_mut(*figure) else { return };
                // along the ground as far as one looks down on it; ⇧: beside, wherever that is
                let flat = if m.shift || d.start.camera.pitch.abs() < 5. { None } else { e.on(*at, V3::Y, c.0, c.1) };
                let to = flat.filter(|p| (*p - *at).len() < 40.).unwrap_or_else(|| { let p = e.beside(*at, c.0, c.1); if m.shift { p } else { v3(p.x, at.y, p.z) } });
                // the hand holds the mark, wherever in it it was taken
                let from = if m.shift || flat.is_none() { e.beside(*at, c0.0, c0.1) } else { e.on(*at, V3::Y, c0.0, c0.1).unwrap_or(*at) };
                f.at += to - v3(from.x, if m.shift { from.y } else { at.y }, from.z);
            }
            What::Lift { figure, at } => { let Some(f) = s.get_mut(*figure) else { return }; let to = e.beside(*at, c.0, c.1); let y = f.at.y + to.y - at.y; f.at.y = if y.abs() < 0.015 { 0. } else { y }; }
            What::Spin { figure, pivot, from } => {
                let Some(f) = s.get_mut(*figure) else { return };
                let Some(p) = e.on(*pivot, V3::Y, c.0, c.1) else { return };
                let mut a = (p.x - pivot.x).atan2(p.z - pivot.z) - from;
                if m.shift { let k = std::f32::consts::PI / 12.; a = (a / k).round() * k; }
                let q = Quat::about(V3::Y, a);
                f.turn = (q * f.turn).unit();
                f.at = *pivot + q.turn(f.at - *pivot);
            }
        }
        if s.figures.iter().any(|f| !f.at.finite() || !f.pose.shift.finite()) { return }
        let (id, s) = (d.layer, Arc::new(s));
        self.sm().pull(if matches!(d.what, What::Cam(..)) { "camera" } else { "pose" }, |st| put(st, id, s));
        self.redraw(cx);
    }
    pub(super) fn pose_release(&mut self, d: Drag, at: Option<(f32, f32)>, cx: &mut Context<Self>) {
        self.sm().settle();
        if d.moved { self.changed(cx); return }
        if d.right { if let Some(p) = at { self.pop = Some(Pop::PoseMenu(self.bounds.origin + point(px(p.0 / self.scale), px(p.1 / self.scale)))); } }
        else if matches!(d.what, What::Cam(_, true)) { self.pose_let_go(); }
        self.show(cx);
    }
    pub(super) fn pose_abandon(&mut self, d: Drag) { if d.moved { let s = d.start.clone(); self.sm().pull(if matches!(d.what, What::Cam(..)) { "camera" } else { "pose" }, |st| put(st, d.layer, s)); self.sm().settle(); } }
    /// First the joint, then the figure. Says whether there was one.
    pub(super) fn pose_let_go(&mut self) -> bool { if self.posing.bone.take().is_some() { return true } self.posing.figure.take().is_some() }
    /// The wheel brings the camera nearer.
    pub(super) fn pose_wheel(&mut self, dy: f32, cx: &mut Context<Self>) {
        let Some((id, s)) = self.scene().filter(|_| !self.read_only && self.gesture.is_none()) else { return };
        let mut s = (*s).clone();
        s.camera.zoom(1.0018f32.powf(dy));
        self.sm().pull("camera", |st| put(st, id, Arc::new(s)));
        self.save_soon(1500, cx);
        self.redraw(cx);
    }

    // ------------------------------------------------------------ what buttons and keys do

    pub(super) fn pose_frame(&mut self, cx: &mut Context<Self>) {
        let shape = self.s().doc.w as f32 / self.s().doc.h as f32;
        let id = self.posing.figure;
        self.scene_pull(true, cx, |s| s.frame(id, shape.min(1.6)));
    }
    pub(super) fn pose_look(&mut self, yaw: f32, pitch: f32, cx: &mut Context<Self>) { self.scene_pull(true, cx, |s| (s.camera.yaw, s.camera.pitch) = (yaw, pitch)); }
    pub(super) fn pose_remove(&mut self, cx: &mut Context<Self>) {
        let (Some((id, s)), Some(f)) = (self.scene(), self.posing.figure) else { return };
        // the last one takes its layer along
        if s.figures.len() < 2 { self.edit(cx, |s| s.remove(id)); return }
        self.scene_pull(true, cx, |s| s.figures.retain(|g| g.id != f));
        (self.posing.figure, self.posing.bone) = (None, None);
    }
    pub(super) fn pose_twin(&mut self, cx: &mut Context<Self>) {
        let Some(f) = self.posing.figure else { return };
        let mut new = None;
        self.scene_pull(true, cx, |s| new = s.duplicate(f));
        (self.posing.figure, self.posing.bone) = (new, None);
        self.show(cx);
    }
    pub(super) fn pose_copy(&mut self, cx: &mut Context<Self>) {
        let Some(n) = self.scene().and_then(|(_, s)| self.figure(&s).filter(|f| f.is_figure()).map(|f| f.body().named(&f.pose))) else { return };
        self.posing.copied = Some(n);
        self.toast(ToastTone::Success, tr("Pose copied"), cx);
    }
    pub(super) fn pose_paste(&mut self, cx: &mut Context<Self>) { if let Some((p, s)) = self.posing.copied.clone() { self.pose_wear(&p, s, cx); } }
    /// A pose by the body's parts put on the figure on hand.
    pub(super) fn pose_wear(&mut self, parts: &[(Role, Quat)], shift: V3, cx: &mut Context<Self>) { self.pose_pull(true, cx, |f, p| if f.is_figure() { *p = f.body().wear(parts, shift) }); }
    /// The chosen joint (or the whole pose) as it came.
    pub(super) fn pose_reset(&mut self, cx: &mut Context<Self>) {
        let bone = self.posing.bone;
        self.pose_pull(true, cx, |f, p| {
            let stand = if matches!(f.source, Source::Doll(_)) { moon_draw::three::ready::pose(&f.body(), moon_draw::three::ready::Ready::Stand) } else { Pose { turns: f.kept.stance.pose(&f.kept.model, &f.kept.model.rest()), shift: V3::ZERO } };
            match bone { Some(b) => if let (Some(q), Some(o)) = (p.turns.get_mut(b), stand.turns.get(b)) { *q = *o; }, None => *p = stand }
        });
    }
    /// Hands and feet that stay where they are.
    pub(super) fn pose_hold(&mut self, r: Role, cx: &mut Context<Self>) { self.figure_pull(true, cx, |f| if f.held.contains(&r) { f.held.retain(|h| *h != r) } else { f.held.push(r) }); }
    /// The hand or foot the chosen joint belongs to.
    pub(super) fn pose_end(&self, f: &Figure) -> Option<Role> {
        let r = self.role(f)?;
        let e = match r.left() { Role::UPPER_ARM | Role::LOWER_ARM | Role::HAND | Role::SHOULDER => Role::HAND, Role::UPPER_LEG | Role::LOWER_LEG | Role::FOOT | Role::TOES => Role::FOOT, _ if r.as_finger().is_some() => Role::HAND, _ => return None };
        Some(e.sided(r.is_right()))
    }
    /// A new layer over the figures, which fade a little: to draw on.
    pub(super) fn draw_over(&mut self, cx: &mut Context<Self>) {
        let Some((id, _)) = self.scene() else { return };
        let name = self.next_name(tr("Layer"));
        self.edit(cx, |s| s.change("add-layer", |s| {
            if let Some(l) = s.doc.edit(id) && l.opacity > 0.99 { l.opacity = 0.5; }
            let l = Layer::new(name, Kind::Paint);
            s.active = l.id;
            s.doc.insert_over(Some(id), Arc::new(l));
            true
        }));
        if matches!(self.posing.before, Tool::Pose | Tool::Move | Tool::Select | Tool::Hand | Tool::Picker) { self.tool = Tool::Brush; }
        self.show(cx);
    }

    // ------------------------------------------------------------ bringing figures in

    fn new_scene(&mut self, mut s: Scene, name: String, cx: &mut Context<Self>) {
        let (w, h) = (self.s().doc.w as f32, self.s().doc.h as f32);
        s.frame(None, (w / h).min(1.6));
        self.add_layer(Kind::Scene(Arc::new(s)), name, cx, |l| l.draft = true);
        self.show(cx);
    }
    pub(super) fn new_doll(&mut self, b: Build, cx: &mut Context<Self>) {
        let n = self.next_name(tr("3D figure"));
        self.new_scene(Scene::new(b, tr("Mannequin").into()), n, cx);
    }
    /// Beside those in the scene that is open, or in a new layer.
    pub(super) fn add_figure(&mut self, source: Source, kept: Arc<Kept>, name: String, here: bool, cx: &mut Context<Self>) {
        if !self.ready() || self.read_only { return }
        let about = !kept.model.about.trim().is_empty();
        let figure = kept.model.rig.is_some();
        if here && self.scene().is_some() {
            let shape = (self.s().doc.w as f32 / self.s().doc.h as f32).min(1.6);
            let mut id = None;
            self.scene_pull(true, cx, |s| { id = Some(s.add(source, kept, name)); if figure { s.frame(None, shape); } });
            (self.posing.figure, self.posing.bone) = (id, None);
        } else {
            let mut s = Scene::default();
            let n = if name.is_empty() { self.next_name(tr("3D figure")) } else { name.clone() };
            s.add(source, kept, name);
            self.new_scene(s, n, cx);
        }
        if about { self.pop_from = "room-actions".into(); self.pop = Some(Pop::PoseAbout); }
        self.show(cx);
    }
    pub(super) fn ask_model(&mut self, here: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.pop = None;
        let picked = crate::devtools::take_pick();
        let rx = picked.is_none().then(|| cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(tr("Open").into()), extensions: Some(pack::KINDS.iter().map(|s| s.to_string().into()).collect()) }));
        cx.spawn_in(window, async move |me, cx| {
            let paths = match rx { Some(rx) => rx.await.ok().and_then(Result::ok).flatten(), None => picked };
            for p in paths.unwrap_or_default() { let _ = me.update(cx, |me, cx| me.take_model(p, here, cx)); }
        }).detach();
    }
    pub(super) fn take_model(&mut self, path: PathBuf, here: bool, cx: &mut Context<Self>) {
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("blend")) { self.take_blend(path, None, cx); return }
        self.model_from(here, stem, cx, move || read_model(&path));
    }
    /// One of a zip's.
    pub(super) fn take_packed(&mut self, pack: Arc<Pack>, inner: String, here: bool, cx: &mut Context<Self>) {
        let stem = Path::new(&inner).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        self.model_from(here, stem, cx, move || pack.read(&inner).map(|m| Got::One(Box::new(m))));
    }
    fn model_from(&mut self, here: bool, stem: String, cx: &mut Context<Self>, read: impl FnOnce() -> Result<Got, String> + Send + 'static) {
        self.posing.loading += 1;
        self.show(cx);
        cx.spawn(async move |me, cx| {
            let got = cx.background_executor().spawn(async move { read().map(|g| match g { Got::One(m) => Ok(Arc::new(Kept::new(*m))), Got::Many(p) => Err(Arc::new(p)) }) }).await;
            let _ = me.update(cx, |me, cx| {
                me.posing.loading -= 1;
                match got {
                    Ok(Ok(k)) => { let own = k.model.name.trim();
                        // the file's name is the one the user knows; its maker's may be in letters they can't read
                        let n = if own.is_empty() || (!stem.is_empty() && !own.is_ascii()) { stem } else { own.to_string() }; me.add_figure(Source::File(String::new()), k.clone(), n.clone(), here, cx);
                        // brought in once, there from now on
                        let mut s = Scene::default(); s.add(Source::File(String::new()), k, n.clone()); me.keep_model(n, s, false, cx); }
                    Ok(Err(p)) => { me.posing.pack = Some((p, here)); me.pop_from = "room-actions".into(); me.pop = Some(Pop::PosePack); }
                    Err(e) => me.toast(ToastTone::Error, format!("{}: {}", tr("The 3D model can't be opened"), names::model_error(&e)), cx),
                }
                me.show(cx);
            });
        }).detach();
    }
}

/// A figure's point `at` in the world, held by the bone it hangs on.
fn limb(f: &Figure, bone: usize, at: V3) -> What {
    let hung = f.stands().places[bone];
    let bare = f.body().posed(&f.pose).places[bone];
    let grip = hung.inv().at(f.place().inv().at(at));
    What::Limb { figure: f.id, bone, grip, at, off: hung.at(grip) - bare.at(grip) }
}
fn put(st: &mut Studio, id: Id, s: Arc<Scene>) -> bool { let Some(l) = st.doc.edit(id) else { return false }; l.kind = Kind::Scene(s); true }
fn with(st: &mut Studio, id: Id, f: impl FnOnce(&mut Scene)) -> bool { let Some(l) = st.doc.edit(id) else { return false }; let Kind::Scene(s) = &mut l.kind else { return false }; let mut to = (**s).clone(); f(&mut to); *s = Arc::new(to); true }
/// How far `p` is from the line from `a` to `b`.
fn to_line(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let d = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * d.0 + (p.1 - a.1) * d.1) / (d.0 * d.0 + d.1 * d.1).max(1e-6)).clamp(0., 1.);
    (a.0 + d.0 * t - p.0).hypot(a.1 + d.1 * t - p.1)
}
pub struct Stand { pub pivot: V3, pub mid: (f32, f32), pub ring: Vec<(f32, f32)>, pub lift: ((f32, f32), (f32, f32)) }

/// A model's file with its textures beside it and its maker's note.
fn read_model(path: &Path) -> Result<Got, String> {
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > 2 << 30 { return Err("the file is too large".into()) }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let dir = path.parent().unwrap_or(Path::new("")).to_path_buf();
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let beside = |n: &str| {
        let n = n.replace('\\', "/");
        // nothing outside the model's own folder
        let rel = Path::new(&n);
        if rel.components().any(|c| !matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir)) { let last = rel.file_name()?; return std::fs::read(dir.join(last)).ok() }
        std::fs::read(dir.join(rel)).ok()
    };
    let mut got = pack::open(&name, bytes, &beside)?;
    if let Got::One(m) = &mut got && !name.to_lowercase().ends_with(".zip") { note(m, &dir); }
    Ok(got)
}
fn note(m: &mut Model, dir: &Path) {
    for d in std::fs::read_dir(dir).into_iter().flatten().flatten().take(400) {
        let n = d.file_name().to_string_lossy().into_owned();
        if pack::is_note(&n) && d.metadata().is_ok_and(|m| m.len() < 200_000) && let Ok(b) = std::fs::read(d.path()) { m.noted(&pack::text(&b)); return }
    }
}

// ---------------------------------------------------------------- what is drawn over it

const AXES: [u32; 4] = [0xf0524f, 0x3fbf5f, 0x4c8dff, 0xe8e8ee];

pub fn paint(me: &StudioView, window: &mut Window) {
    let Some((id, s)) = me.scene() else { return };
    if me.tool != Tool::Pose || me.read_only || !me.s().doc.seen(id) { return }
    let at = |p: (f32, f32)| me.bounds.origin + point(px(p.0 / me.scale), px(p.1 / me.scale));
    let held = match &me.gesture { Some(Gesture::Pose(d)) => Some(&d.what), Some(_) => return, None => None };
    if matches!(held, Some(What::Cam(..))) { return }
    let over = if held.is_none() { me.pointer.and_then(|p| me.pose_over(p)) } else { None };
    let line = |pts: &[Point<Pixels>], w: f32, c: Hsla, window: &mut Window| { if pts.len() < 2 { return } let mut b = PathBuilder::stroke(px(w)); b.move_to(pts[0]); for p in &pts[1..] { b.line_to(*p); } if let Ok(p) = b.build() { window.paint_path(p, c); } };
    let dot = |c: Point<Pixels>, r: f32, fill: Hsla, edge: Hsla, w: f32, window: &mut Window| window.paint_quad(quad(Bounds::new(c - point(px(r), px(r)), size(px(2. * r), px(2. * r))), px(r), fill, px(w), edge, BorderStyle::Solid));
    // where it stands
    if (held.is_none() || matches!(held, Some(What::Place { .. } | What::Spin { .. } | What::Lift { .. }))) && let Some(st) = me.stand(&s) {
        let ring: Vec<_> = st.ring.iter().map(|p| at(*p)).collect();
        let hot = |o: Over| over == Some(o);
        line(&ring, 4., hsla(0., 0., 0., 0.22), window);
        line(&ring, if hot(Over::Spin) { 3. } else { 1.8 }, if hot(Over::Spin) { color::primary() } else { design::alpha(white(), 0.95) }, window);
        let (a, b) = (at(st.lift.0), at(st.lift.1));
        let up = if hot(Over::Lift) { color::primary() } else { rgb(AXES[1]).into() };
        let d = b - a;
        let l = f32::from(d.x).hypot(f32::from(d.y)).max(0.01);
        let (ux, uy) = (f32::from(d.x) / l, f32::from(d.y) / l);
        line(&[a, b], 4.4, hsla(0., 0., 0., 0.25), window);
        line(&[a, b], 2.4, up, window);
        let mut tip = PathBuilder::fill();
        tip.move_to(b + point(px(ux * 9.), px(uy * 9.)));
        tip.line_to(b + point(px(-uy * 5.5), px(ux * 5.5)));
        tip.line_to(b - point(px(-uy * 5.5), px(ux * 5.5)));
        tip.close();
        if let Ok(p) = tip.build() { window.paint_path(p, up); }
        dot(at(st.mid), if hot(Over::Ground) { 8. } else { 6.5 }, if hot(Over::Ground) { color::primary() } else { white() }, color::primary(), 2., window);
    }
    // the joint's rings
    if held.is_none() || matches!(held, Some(What::Ring { .. })) {
        for i in [3, 0, 1, 2] {
            let v = me.ring_line(&s, i);
            let hot = over == Some(Over::Ring(i));
            let c: Hsla = rgb(AXES[i]).into();
            for front in [false, true] {
                let mut run: Vec<Point<Pixels>> = vec![];
                for w in v.windows(2) {
                    if w[0].1 == front { if run.is_empty() { run.push(at(w[0].0)); } run.push(at(w[1].0)); }
                    else if !run.is_empty() { stroke_ring(&run, front, hot, c, &line, window); run.clear(); }
                }
                stroke_ring(&run, front, hot, c, &line, window);
            }
        }
    }
    if matches!(held, Some(What::Ring { .. } | What::Place { .. } | What::Spin { .. } | What::Lift { .. })) { return }
    // the joints
    let Some(f) = me.figure(&s) else { return };
    for (r, b, p) in me.joints(&s) {
        let on = me.posing.bone == Some(b);
        if held.is_some() && !on { continue }
        let hot = over == Some(Over::Joint(r, b));
        let k = if r.as_finger().is_some() { 3.6 } else { 5. } + if hot || on { 1.6 } else { 0. };
        let pinned = f.held.contains(&r);
        dot(at(p), k + 1., hsla(0., 0., 0., 0.22), hsla(0., 0., 0., 0.), 0., window);
        dot(at(p), k, if on || hot { color::primary() } else if pinned { rgb(0xf59e0b).into() } else { white() }, if on || hot { white() } else { color::primary() }, 1.6, window);
    }
}
fn stroke_ring(run: &[Point<Pixels>], front: bool, hot: bool, c: Hsla, line: &impl Fn(&[Point<Pixels>], f32, Hsla, &mut Window), window: &mut Window) {
    if front { line(run, if hot { 5. } else { 3.6 }, hsla(0., 0., 0., 0.25), window); line(run, if hot { 3.6 } else { 2.2 }, c, window); } else { line(run, 1.2, design::alpha(c, 0.35), window); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    use moon_draw::three::{doll, props};
    #[test]
    fn what_is_taken_hold_of_follows_the_hand() {
        let s = Scene::new(Build::man(), "A".into());
        let f = &s.figures[0];
        let hand = f.joints().into_iter().find(|j| j.0 == Role::HAND).unwrap();
        let What::Limb { grip, off, .. } = limb(f, hand.1, hand.2) else { panic!() };
        assert!(grip.len() < 1e-3 && off.len() < 1e-3);
        // the shoulder's dot moves the shoulder, the hip joint's the hips
        let rig = f.kept.model.rig.as_ref().unwrap();
        for (r, by) in [(Role::UPPER_ARM.right(), Role::SHOULDER.right()), (Role::UPPER_LEG, Role::HIPS), (Role::HEAD, Role::HEAD)] { assert_eq!(puller(f, r, rig.get(r).unwrap()).1, by); }
        assert!((to_line((5., 3.), (0., 0.), (10., 0.)) - 3.).abs() < 1e-5 && (to_line((13., 4.), (0., 0.), (10., 0.)) - 5.).abs() < 1e-5);
    }
    #[test]
    fn a_models_note_is_found_beside_it() {
        let d = std::env::temp_dir().join(format!("moonnotes-pose-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("box.obj"), "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        std::fs::write(d.join("Readme.txt"), "ask me first").unwrap();
        let Ok(Got::One(m)) = read_model(&d.join("box.obj")) else { panic!() };
        assert!(m.about.contains("ask me first") && m.rig.is_none());
        let _ = std::fs::remove_dir_all(&d);
        let _ = (doll::make(&Build::man()), props::PROPS);
    }
}
