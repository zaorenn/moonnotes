//! Posing: a figure's bones turned by hand. A hand pulled takes its arm along, a foot its leg; the
//! hips move over planted feet; a bone can be turned about its own axes; joints stop where a body's
//! do; the whole can be mirrored, laid on another figure, or blended with a ready pose.

use super::math::*;
use super::model::Model;
use super::rig::{Rig, Role, Stance};
use std::f32::consts::PI;

/// What a pose is: each bone's turn from the common stance (`rig::Stance`), and where the hips went.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pose { pub turns: Vec<Quat>, pub shift: V3 }

/// A model standing in a pose: every bone's place, and how far each has turned altogether.
#[derive(Clone, Debug, Default)]
pub struct Posed { pub places: Vec<M4>, pub turned: Vec<Quat> }

/// The model with what posing needs to know of it, worked out once.
pub struct Body<'a> { pub model: &'a Model, pub stance: &'a Stance }

impl Body<'_> {
    pub fn posed(&self, p: &Pose) -> Posed {
        let m = self.model;
        let mut own = self.stance.turns(m, &p.turns);
        self.carry(&mut own);
        let mut turned: Vec<Quat> = super::rig::world_turns(m, &own).iter().zip(&self.stance.world).map(|(q, s)| (*q * s.inv()).unit()).collect();
        let mut places = m.places(&own);
        if p.shift != V3::ZERO { let h = m.rig.as_ref().map_or(0, Rig::hips); let under = self.under(h); for (q, u) in places.iter_mut().zip(under) { if u { q.t += p.shift; } } }
        for (h, j) in &m.halves {
            let up = m.bones[*j].parent.map_or(Quat::ID, |p| turned[p]);
            turned[*h] = up.slerp(turned[*j], 0.5);
            places[*h] = M4::of(places[*j].t, turned[*h] * self.stance.world[*h], V3::ONE);
        }
        Posed { places, turned }
    }
    /// The bones' own turns with what goes along: twists laid on the bones that wind, and those that follow others.
    fn carry(&self, own: &mut [Quat]) {
        let bones = &self.model.bones;
        for (i, b) in bones.iter().enumerate() {
            let Some(t) = b.twist else { continue };
            let k = bones[t.of].r;
            if t.over { let q = k.inv() * own[t.of]; let (swing, twist) = q.split(t.axis); own[t.of] = (k * swing).unit(); own[i] = (twist * own[i]).unit(); }
            else { let q = (own[t.of] * k.inv()).inv(); let (swing, twist) = q.split(t.axis); own[t.of] = (swing.inv() * k).unit(); own[i] = (own[i] * twist.inv()).unit(); }
        }
        for (i, b) in bones.iter().enumerate() {
            let Some((of, k)) = b.follow else { continue };
            let q = bones[of].r.inv() * own[of];
            own[i] = (own[i] * Quat::ID.slerp(if k < 0. { q.inv() } else { q }, k.abs().min(1.))).unit();
        }
    }
    /// Which bones hang on `b`, itself too.
    pub fn under(&self, b: usize) -> Vec<bool> { let mut v = vec![false; self.model.bones.len()]; for i in b..v.len() { v[i] = i == b || self.model.bones[i].parent.is_some_and(|p| v[p]); } v }
    fn over(&self, b: usize) -> Option<usize> { self.model.bones[b].parent }

    /// Bone `b` and all that hangs on it turned by `by`, seen from the model.
    pub fn turn(&self, p: &mut Pose, b: usize, by: Quat) {
        p.turns.resize(self.model.bones.len(), Quat::ID);
        let up = { let at = self.posed(p); self.over(b).map_or(Quat::ID, |o| at.turned[o]) };
        p.turns[b] = (up.inv() * by * up * p.turns[b]).unit();
    }
    /// Bone `b` turned so that altogether it is turned by `to`.
    fn set(&self, p: &mut Pose, b: usize, to: Quat) { p.turns.resize(self.model.bones.len(), Quat::ID); let at = self.posed(p); let up = self.over(b).map_or(Quat::ID, |o| at.turned[o]); p.turns[b] = (up.inv() * to).unit(); }
    fn at(&self, p: &Pose, b: usize) -> V3 { self.posed(p).places[b].t }

    /// The joint limits of a body, for the bone's own turn.
    pub fn hold(&self, p: &mut Pose, b: usize) { if let Some(r) = self.model.rig.as_ref().and_then(|r| r.role(b)) && let Some(q) = p.turns.get_mut(b) { *q = limit(r, *q); } }

    // -------------------------------------------------------- pulling

    /// An arm or a leg brought to `target` with its end; the elbow or knee stays on the side it is on.
    /// `keep`: the hand or foot stays turned as it is (a foot on the ground).
    pub fn reach(&self, p: &mut Pose, end: Role, target: V3, keep: bool, pole: Option<V3>) {
        let Some(rig) = &self.model.rig else { return };
        let arm = end.left() == Role::HAND;
        let (top, mid) = if arm { (Role::UPPER_ARM, Role::LOWER_ARM) } else { (Role::UPPER_LEG, Role::LOWER_LEG) };
        let right = end.is_right();
        let (Some(a), Some(b), Some(c)) = (rig.get(top.sided(right)), rig.get(mid.sided(right)), rig.get(end)) else { return };
        p.turns.resize(self.model.bones.len(), Quat::ID);
        let at = self.posed(p);
        let (pa, pb, pc) = (at.places[a].t, at.places[b].t, at.places[c].t);
        let (l1, l2) = ((pb - pa).len(), (pc - pb).len());
        if l1 < 1e-6 || l2 < 1e-6 { return }
        let foot = at.turned[c];
        let way = target - pa;
        let far = way.len().clamp((l1 - l2).abs().max((l1 + l2) * 0.08), (l1 + l2) * 0.9995);
        let d = if way.len() > 1e-6 { way.unit() } else { (pc - pa).unit() };
        // where the bend looks: where it looked, or where a body's would
        let side = self.over(a).map_or(Quat::ID, |o| at.turned[o]);
        let natural = if arm { side.turn(v3(0., -0.55, -0.85)) } else { (side.turn(V3::Z) + at.turned[c].turn(V3::Z) * 0.5).unit() };
        let own = (pb - pa).off((pc - pa).unit());
        let bend = pole.map(|q| (q - pa).off(d)).filter(|v| v.len() > 1e-4).unwrap_or_else(|| {
            // from the old way to the new one, the old bend carried along
            let carried = Quat::between(pc - pa, d).turn(own);
            let k = (own.len() / (l1 * 0.12)).min(1.);
            (carried.unit() * k + natural * (1. - k)).off(d)
        });
        let bend = if bend.len() > 1e-5 { bend.unit() } else { d.aside() };
        let cos = ((l1 * l1 + far * far - l2 * l2) / (2. * l1 * far)).clamp(-1., 1.);
        let elbow = pa + d * (l1 * cos) + bend * (l1 * (1. - cos * cos).max(0.).sqrt());
        let wrist = pa + d * far;
        // the hinge: the upper bone is laid with it, so an elbow only ever bends as one
        let (d1, d2) = ((elbow - pa).unit(), (wrist - elbow).unit());
        let hinge = bend.cross(d).unit();
        let (rest, axis) = hinge_of(top.sided(right));
        let lay = |dir: V3| { let z = dir.cross(hinge).unit(); turn_of(dir, hinge, z) * turn_of(rest, axis, rest.cross(axis)).inv() };
        // the forearm's own twist stays
        let twist = p.turns[b].split(rest).1;
        self.set(p, a, lay(d1));
        self.set(p, b, lay(d2) * twist);
        if keep { self.set(p, c, foot); }
    }

    /// The shoulder goes along with its arm: up as it is raised, forward as it reaches ahead or across.
    pub fn shrug(&self, p: &mut Pose, right: bool, target: V3) {
        let Some(rig) = &self.model.rig else { return };
        let (Some(s), Some(a)) = (rig.get(Role::SHOULDER.sided(right)), rig.get(Role::UPPER_ARM.sided(right))) else { return };
        p.turns.resize(self.model.bones.len(), Quat::ID);
        p.turns[s] = Quat::ID;
        let at = self.posed(p);
        let up = self.over(s).map_or(Quat::ID, |o| at.turned[o]);
        let d = up.inv().turn(target - at.places[a].t);
        let d = d / d.len().max(1e-6);
        let x = if right { -d.x } else { d.x };
        let ease = |a: f32, b: f32, v: f32| { let t = ((v - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) };
        let (raise, ahead) = (ease(-0.45, 1., d.y) * 30f32.to_radians(), (d.z * 0.16 + ease(0.3, -0.6, x) * 0.16) * (1. - ease(0.2, 1., d.y)));
        let q = Quat::about(V3::Y, -ahead) * Quat::about(V3::Z, raise);
        p.turns[s] = if right { q.mirrored() } else { q };
    }

    /// Bone `b` pulled so that its point `grip` (in its own space) goes to `target`: by its arm or leg
    /// when it has one, else by the bones it hangs on, the nearest the most. `held` hands and feet stay put.
    pub fn pull(&self, p: &mut Pose, b: usize, grip: V3, target: V3, held: &[Role], limits: bool) {
        p.turns.resize(self.model.bones.len(), Quat::ID);
        let Some(rig) = &self.model.rig else { return self.follow(p, b, grip, target, 3, limits) };
        let role = self.role_over(rig, b);
        let was = self.posed(p);
        // hair and skirts bend by themselves; else what is taken is the limb, whichever bone its skin hangs on there
        let loose = self.model.bones[b].loose;
        let (b, grip) = match role.and_then(|r| rig.get(r)) { Some(x) if x != b && !loose => (x, was.places[x].inv().at(was.places[b].at(grip))), _ => (b, grip) };
        if loose { let mut n = 1; let mut i = b; while let Some(o) = self.over(i).filter(|o| self.model.bones[*o].loose) { n += 1; i = o; } return self.follow(p, b, grip, target, n.min(5), false) }
        let stays: Vec<(Role, V3, Quat)> = held.iter().filter_map(|r| { let i = rig.get(*r)?; Some((*r, was.places[i].t, was.turned[i])) }).collect();
        let again = |me: &Self, p: &mut Pose, but: Option<Role>| for (r, t, q) in &stays { if Some(*r) != but { me.reach(p, *r, *t, true, None); if let Some(i) = rig.get(*r) { me.set(p, i, *q); } } };
        let end = |r: Role| match r.left() { Role::LOWER_ARM | Role::HAND => Some(Role::HAND), Role::LOWER_LEG | Role::FOOT | Role::TOES => Some(Role::FOOT), _ if r.as_finger().is_some() => Some(Role::HAND), _ => None }.map(|e| e.sided(r.is_right()));
        match role {
            Some(Role::HIPS) | None => { let g = was.places[rig.hips()].at(grip); if role == Some(Role::HIPS) { p.shift += target - g; } else { p.shift += target - was.places[b].at(grip); } again(self, p, None); }
            Some(r) if matches!(r.left(), Role::LOWER_ARM | Role::LOWER_LEG) => {
                // near the joint it leads the bend, near the end the limb is brought along
                let e = end(r).unwrap_or(r);
                let (Some(i), Some(top)) = (rig.get(e), rig.get(if r.left() == Role::LOWER_ARM { Role::UPPER_ARM } else { Role::UPPER_LEG }.sided(r.is_right()))) else { return };
                let (elbow, wrist, now) = (was.places[b].t, was.places[i].t, was.places[b].at(grip));
                let t = ((now - elbow).dot(wrist - elbow) / (wrist - elbow).dot(wrist - elbow).max(1e-9)).clamp(0., 1.);
                if t < 0.35 {
                    if held.contains(&e) { self.reach(p, e, wrist, true, Some(elbow + (target - now))); }
                    else { let s = was.places[top].t; self.turn(p, top, Quat::between(elbow - s, elbow + (target - now) - s)); if limits { self.hold(p, top); } }
                } else { self.reach(p, e, wrist + (target - now) / t.max(0.4), e.left() == Role::FOOT, None); self.stretch(p, e, wrist + (target - now) / t.max(0.4)); }
            }
            Some(r) if end(r).is_some() => {
                let e = end(r).unwrap_or(r);
                let Some(i) = rig.get(e) else { return };
                // a finger pulled brings its hand
                let to = was.places[i].t + (target - was.places[b].at(grip));
                if e.left() == Role::HAND { self.shrug(p, e.is_right(), to); }
                self.reach(p, e, to, e.left() == Role::FOOT, None);
                self.stretch(p, e, to);
                again(self, p, Some(e));
            }
            Some(r) if matches!(r.left(), Role::UPPER_ARM | Role::UPPER_LEG | Role::SHOULDER) => {
                let s = was.places[b].t;
                self.turn(p, b, Quat::between(was.places[b].at(grip) - s, target - s));
                if limits { self.hold(p, b); }
                again(self, p, None);
            }
            // head, neck, chest: the spine bends
            Some(r) => { self.follow(p, b, grip, target, if r == Role::HEAD || r == Role::NECK { 3 } else { 4 }, limits); again(self, p, None); }
        }
        if limits { for r in Role::all() { if let Some(i) = rig.get(r).filter(|i| p.turns[*i] != Quat::ID) && r.as_finger().is_none() && !matches!(r.left(), Role::UPPER_ARM | Role::LOWER_ARM | Role::UPPER_LEG | Role::LOWER_LEG | Role::FOOT) { self.hold(p, i); } } }
    }
    /// Which part of a body bone `b` belongs to: its own, or that of the nearest over it (a twist bone, hair, a sleeve).
    pub fn role_over(&self, rig: &Rig, b: usize) -> Option<Role> { let mut i = Some(b); while let Some(x) = i { if let Some(r) = rig.role(x) { return Some(r) } if let Some(r) = self.model.bones[x].follow.filter(|f| f.1 > 0.).and_then(|f| rig.role(f.0)) { return Some(r) } i = self.over(x); } None }
    /// Out of an arm's reach: the shoulder and the back lean after it.
    fn stretch(&self, p: &mut Pose, end: Role, to: V3) {
        let Some(rig) = &self.model.rig else { return };
        if end.left() != Role::HAND { return }
        let Some(i) = rig.get(end) else { return };
        for (r, most) in [(Role::SHOULDER.sided(end.is_right()), 0.5), (Role::UPPER_CHEST, 0.35), (Role::CHEST, 0.35), (Role::SPINE, 0.35)] {
            let now = self.at(p, i);
            if (to - now).len() < 0.01 { return }
            let Some(b) = rig.get(r) else { continue };
            let s = self.at(p, b);
            let q = Quat::between(now - s, to - s);
            let part = (most / q.angle().max(1e-6)).min(0.6);
            self.turn(p, b, Quat::ID.slerp(q, part));
            self.hold(p, b);
            self.reach(p, end, to, false, None);
        }
    }
    /// The bones from `b` up (at most `n`) turned so that `grip` nears `target`.
    fn follow(&self, p: &mut Pose, b: usize, grip: V3, target: V3, n: usize, limits: bool) {
        let mut chain = vec![b];
        while chain.len() < n { match chain.last().and_then(|x| self.over(*x)) { Some(o) if self.over(o).is_some() && self.model.rig.as_ref().is_none_or(|r| o != r.hips()) => chain.push(o), _ => break } }
        for _ in 0..6 {
            for (k, i) in chain.iter().enumerate() {
                let at = self.posed(p);
                let (g, s) = (at.places[b].at(grip), at.places[*i].t);
                if (target - g).len() < 1e-4 || (g - s).len() < 1e-5 { continue }
                // the further from what is pulled, the stiffer
                self.turn(p, *i, Quat::ID.slerp(Quat::between(g - s, target - s), if chain.len() == 1 { 1. } else { 0.6 / (k + 1) as f32 }));
                if limits { self.hold(p, *i); }
            }
        }
    }

    // -------------------------------------------------------- whole poses

    /// The pose as in a mirror, or (`half`) one side's laid on the other: `Some(false)` the left's on the right.
    pub fn mirror(&self, p: &Pose, half: Option<bool>) -> Pose {
        let Some(rig) = &self.model.rig else { return p.clone() };
        let mut out = p.clone();
        out.turns.resize(self.model.bones.len(), Quat::ID);
        for r in Role::all() {
            let (Some(a), Some(b)) = (rig.get(r), rig.get(r.other())) else { continue };
            let q = p.turns.get(a).copied().unwrap_or(Quat::ID).mirrored();
            if half.is_none_or(|right| r.0 >= 6 && r.is_right() == right) { out.turns[b] = q; }
        }
        if half.is_none() { out.shift.x = -out.shift.x; }
        out
    }
    /// The pose by the body's own parts: what is saved and given to other figures. The shift is counted in hip heights.
    pub fn named(&self, p: &Pose) -> (Vec<(Role, Quat)>, V3) {
        let Some(rig) = &self.model.rig else { return (vec![], V3::ZERO) };
        let v = Role::all().filter_map(|r| { let q = *p.turns.get(rig.get(r)?)?; (q.angle() > 1e-4).then_some((r, q)) }).collect();
        (v, p.shift / self.hip_height())
    }
    pub fn hip_height(&self) -> f32 { let m = self.model; m.rig.as_ref().map_or(1., |r| m.places(&self.stance.turns(m, &[]))[r.hips()].t.y).max(0.05) }
    /// A pose by parts put on this figure; parts it lacks give their turn to the next. Hair and clothes keep hanging as they came.
    pub fn wear(&self, parts: &[(Role, Quat)], shift: V3) -> Pose {
        let Some(rig) = &self.model.rig else { return Pose::default() };
        let mut p = Pose { turns: vec![Quat::ID; self.model.bones.len()], shift: shift * self.hip_height() };
        for (r, q) in parts {
            let to = match *r { Role::UPPER_CHEST => [Some(Role::UPPER_CHEST), Some(Role::CHEST), Some(Role::SPINE)], Role::CHEST => [Some(Role::CHEST), Some(Role::SPINE), None], Role::NECK => [Some(Role::NECK), Some(Role::HEAD), None], r => [Some(r), None, None] };
            if let Some(b) = to.into_iter().flatten().find_map(|r| rig.get(r)) { p.turns[b] = (p.turns[b] * *q).unit(); }
        }
        p
    }
    /// The hands' fingers: `curl` 0 straight – 1 a fist for thumb and each finger, `spread` them from one another.
    pub fn fingers(&self, p: &mut Pose, right: bool, curl: [f32; 5], spread: f32) {
        let Some(rig) = &self.model.rig else { return };
        p.turns.resize(self.model.bones.len(), Quat::ID);
        for f in 0..5u8 { for j in 0..3u8 { if let Some(b) = rig.get(Role::finger(f, j).sided(right)) { let q = finger_turn(f, j, curl[f as usize], spread); p.turns[b] = if right { q.mirrored() } else { q }; } } }
    }
    /// How the fingers of a hand are now, as `fingers` would set them.
    pub fn curls(&self, p: &Pose, right: bool) -> ([f32; 5], f32) {
        let Some(rig) = &self.model.rig else { return ([0.; 5], 0.) };
        let own = |f: u8, j: u8| rig.get(Role::finger(f, j).sided(right)).and_then(|b| p.turns.get(b)).map_or(Quat::ID, |q| if right { q.mirrored() } else { *q });
        let off = |f: u8, c: f32, s: f32| (0..3).map(|j| { let a = (finger_turn(f, j, c, s).inv() * own(f, j)).angle(); a * a }).sum::<f32>();
        let best = |f: u8, s: f32| (0..=70).map(|i| -0.3 + i as f32 * 0.02).map(|c| (c, off(f, c, s))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0., 0.));
        let all = |s: f32| -> ([f32; 5], f32) { let v: [(f32, f32); 5] = std::array::from_fn(|f| best(f as u8, s)); (v.map(|v| v.0), v.iter().map(|v| v.1).sum()) };
        (0..=16).map(|i| i as f32 * 0.1).map(|s| (s, all(s))).min_by(|a, b| a.1.1.total_cmp(&b.1.1)).map_or(([0.; 5], 0.), |(s, (c, _))| (c, s))
    }
    /// So that the lowest foot (or whatever is lowest) is on the ground again.
    pub fn ground(&self, p: &mut Pose) {
        let at = self.posed(p);
        let low = self.model.sole(&at.places);
        if low.is_finite() { p.shift.y -= low; }
    }
}

/// How a finger of the left hand is turned when curled by `c`.
pub fn finger_turn(f: u8, j: u8, c: f32, spread: f32) -> Quat {
    let r = |d: f32| d.to_radians();
    if f == 0 {
        // the thumb closes across the palm
        return match j { 0 => Quat::about(V3::Y, r(28. * c - 22. * spread)) * Quat::about(V3::X, r(38. * c)), 1 => Quat::about(V3::Y, r(34. * c)) * Quat::about(V3::Z, r(-12. * c)), _ => Quat::about(V3::Y, r(58. * c)) };
    }
    let bend = [82., 98., 62.][j as usize] * c;
    let side = if j == 0 { (f as f32 - 2.2) * 9. * spread * (1. - c * 0.8) } else { 0. };
    Quat::about(V3::Y, r(side)) * Quat::about(V3::Z, r(-bend))
}

/// A limb's direction in the common stance, and the axis its next joint bends about (the right hand's way).
fn hinge_of(top: Role) -> (V3, V3) {
    let (dir, axis) = if top.left() == Role::UPPER_ARM { (if top.is_right() { -V3::X } else { V3::X }, if top.is_right() { V3::Y } else { -V3::Y }) } else { (-V3::Y, V3::X) };
    (dir, axis)
}

/// What a body's joint can do, taken from its turn.
pub fn limit(r: Role, q: Quat) -> Quat {
    let d = |a: f32| a.to_radians();
    // a joint's swing, at most `most`, and its twist about the bone
    let cone = |q: Quat, axis: V3, most: f32, twist: (f32, f32)| {
        let (s, t) = q.split(axis);
        let a = s.angle();
        let s = if a > d(most) { Quat::ID.slerp(s, d(most) / a) } else { s };
        let mut w = 2. * t.v().dot(axis).atan2(t.w);
        if w > PI { w -= 2. * PI; } else if w < -PI { w += 2. * PI; }
        s * Quat::about(axis, w.clamp(d(twist.0), d(twist.1)))
    };
    // only about `axis`, from lo to hi, and the twist along `bone`
    let hinge = |q: Quat, axis: V3, lo: f32, hi: f32, bone: V3, twist: f32| {
        let along = q.turn(bone).off(axis);
        let mut a = bone.cross(along).dot(axis).atan2(bone.dot(along));
        if a < d(lo) - PI * 0.6 { a += 2. * PI; }
        let h = Quat::about(axis, a.clamp(d(lo), d(hi)));
        let t = (Quat::about(axis, a).inv() * q).split(bone).1;
        let mut w = 2. * t.v().dot(bone).atan2(t.w);
        if w > PI { w -= 2. * PI; } else if w < -PI { w += 2. * PI; }
        h * Quat::about(bone, w.clamp(-d(twist), d(twist)))
    };
    // a finger, checked first: `left()` of one is no other part
    if let Some((f, j)) = r.as_finger() { return if f == 0 { cone(q, V3::Z, 75., (-30., 30.)) } else { cone(q, V3::X, [105., 115., 85.][j as usize], (-12., 12.)) } }
    let (dir, axis) = (if r.is_right() { -V3::X } else { V3::X }, if r.is_right() { V3::Y } else { -V3::Y });
    match r.left() {
        Role::HIPS => q,
        Role::SPINE | Role::CHEST | Role::UPPER_CHEST => cone(q, V3::Y, 38., (-28., 28.)),
        Role::NECK => cone(q, V3::Y, 45., (-45., 45.)),
        Role::HEAD => cone(q, V3::Y, 42., (-55., 55.)),
        Role::SHOULDER => cone(q, dir, 32., (-15., 15.)),
        Role::UPPER_ARM => cone(q, dir, 135., (-100., 100.)),
        Role::LOWER_ARM => hinge(q, axis, -4., 152., dir, 100.),
        Role::HAND => cone(q, dir, 82., (-30., 30.)),
        Role::UPPER_LEG => cone(q, -V3::Y, 135., (-50., 50.)),
        Role::LOWER_LEG => hinge(q, V3::X, -3., 155., -V3::Y, 15.),
        Role::FOOT => cone(q, V3::Y, 60., (-30., 30.)),
        Role::TOES => cone(q, V3::Z, 60., (-10., 10.)),
        _ => q,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::three::rig::{find_rig, tests::bones};
    fn figure() -> Model { let b = bones(|r| r.name(), 0.); Model { rig: find_rig(&b), bones: b, ..Default::default() } }
    fn near(a: V3, b: V3, e: f32) -> bool { (a - b).len() < e }

    #[test]
    fn a_hand_goes_where_it_is_pulled_and_the_elbow_bends_like_one() {
        let m = figure();
        let s = Stance::of(&m);
        let b = Body { model: &m, stance: &s };
        let r = m.rig.clone().unwrap();
        for right in [false, true] {
            let (hand, x) = (Role::HAND.sided(right), if right { -1. } else { 1. });
            let i = r.get(hand).unwrap();
            for target in [v3(0.3 * x, 1.3, 0.35), v3(0.25 * x, 1.75, 0.1), v3(0.2 * x, 0.95, 0.05), v3(-0.05 * x, 1.3, 0.3)] {
                let mut p = Pose::default();
                b.reach(&mut p, hand, target, false, None);
                let at = b.posed(&p);
                assert!(near(at.places[i].t, target, 2e-3), "{:?} for {target:?}", at.places[i].t);
                // the elbow's turn is a bend and nothing else
                let e = r.get(Role::LOWER_ARM.sided(right)).unwrap();
                let q = p.turns[e];
                let l = limit(Role::LOWER_ARM.sided(right), q);
                assert!((l * q.inv()).angle() < 0.02, "{} of {:?}", (l * q.inv()).angle(), q.euler());
            }
        }
    }
    #[test]
    fn the_hips_go_down_over_planted_feet() {
        let m = figure();
        let s = Stance::of(&m);
        let b = Body { model: &m, stance: &s };
        let r = m.rig.clone().unwrap();
        let (hips, foot, knee) = (r.hips(), r.get(Role::FOOT).unwrap(), r.get(Role::LOWER_LEG).unwrap());
        let mut p = Pose::default();
        let was = b.posed(&p);
        b.pull(&mut p, hips, V3::ZERO, was.places[hips].t + v3(0.05, -0.3, 0.), &[Role::FOOT, Role::FOOT.right()], true);
        let now = b.posed(&p);
        assert!(near(now.places[foot].t, was.places[foot].t, 3e-3) && now.turned[foot].angle() < 0.01);
        assert!(now.places[knee].t.z > was.places[knee].t.z + 0.1, "the knee goes forward: {:?}", now.places[knee].t);
    }
    #[test]
    fn mirrored_twice_is_as_before_and_another_figure_can_wear_it() {
        let m = figure();
        let s = Stance::of(&m);
        let b = Body { model: &m, stance: &s };
        let mut p = Pose::default();
        b.reach(&mut p, Role::HAND, v3(0.3, 1.5, 0.3), false, None);
        b.fingers(&mut p, false, [0.5; 5], 0.4);
        let q = b.mirror(&b.mirror(&p, None), None);
        assert!(p.turns.iter().zip(&q.turns).all(|(a, b)| (*a * b.inv()).angle() < 1e-3));
        let i = |r: Role| m.rig.as_ref().unwrap().get(r).unwrap();
        let one = b.mirror(&p, Some(false));
        let (l, rt) = (b.posed(&one).places[i(Role::HAND)].t, b.posed(&one).places[i(Role::HAND.right())].t);
        assert!(near(l, v3(-rt.x, rt.y, rt.z), 1e-3));
        // on a figure that came with hanging arms the hand is in the same place
        let bones2 = bones(|r| r.name(), 0.8);
        let m2 = Model { rig: find_rig(&bones2), bones: bones2, ..Default::default() };
        let s2 = Stance::of(&m2);
        let b2 = Body { model: &m2, stance: &s2 };
        let (parts, shift) = b.named(&p);
        assert!(near(b2.posed(&b2.wear(&parts, shift)).places[i(Role::HAND)].t, b.posed(&p).places[i(Role::HAND)].t, 3e-3));
    }
    #[test]
    fn joints_stop_where_a_bodys_do() {
        // an elbow doesn't bend back
        let back = Quat::about(V3::Y, 1.2);
        assert!(limit(Role::LOWER_ARM, back).angle() < 0.1);
        let fwd = Quat::about(V3::Y, -1.2);
        assert!((limit(Role::LOWER_ARM, fwd) * fwd.inv()).angle() < 1e-3);
        assert!((limit(Role::LOWER_ARM.right(), back) * back.inv()).angle() < 1e-3);
        assert!(limit(Role::LOWER_LEG, Quat::about(V3::X, -1.)).angle() < 0.1 && (limit(Role::LOWER_LEG, Quat::about(V3::X, 1.)).angle() - 1.).abs() < 1e-3);
        assert!(limit(Role::HEAD, Quat::about(V3::Y, 2.)).angle() < 56f32.to_radians());
    }
}
