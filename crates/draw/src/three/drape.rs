//! Hair, skirts and ribbons that hang by themselves: as a body goes from standing into its pose they
//! are left behind, sink toward the ground, and are pushed aside by the legs, the arms and the trunk.

use super::math::*;
use super::model::Model;
use super::pose::{Body, Pose, Posed};
use super::rig::Role;

/// A limb what hangs can't go through: between two bones, so thick.
#[derive(Clone, Copy, Debug)]
struct Limb { a: usize, b: usize, r: f32 }
/// A bone that hangs: which way it goes on and how far, how many hang over it, and how near each limb it came as the model was made.
#[derive(Clone, Debug)]
struct Lock { bone: usize, way: V3, deep: u32, near: Vec<f32> }
#[derive(Clone, Debug, Default)]
pub struct Drape { limbs: Vec<Limb>, locks: Vec<Lock>, /// Bones under one that hangs: placed anew.
    under: Vec<usize> }

fn to_line(p: V3, a: V3, b: V3) -> V3 { let d = b - a; let t = ((p - a).dot(d) / d.dot(d).max(1e-12)).clamp(0., 1.); p - a - d * t }

impl Drape {
    pub fn of(m: &Model) -> Drape {
        let Some(rig) = &m.rig else { return Drape::default() };
        if !m.bones.iter().any(|b| b.loose) { return Drape::default() }
        let at = m.places(&[]);
        let mut limbs = vec![];
        for right in [false, true] { for (a, b) in [(Role::UPPER_LEG, Role::LOWER_LEG), (Role::LOWER_LEG, Role::FOOT), (Role::UPPER_ARM, Role::LOWER_ARM), (Role::LOWER_ARM, Role::HAND)] { limbs.push((a.sided(right), b.sided(right))); } }
        limbs.push((Role::HIPS, Role::SPINE));
        limbs.push((Role::SPINE, Role::NECK));
        let mut limbs: Vec<Limb> = limbs.into_iter().filter_map(|(a, b)| Some(Limb { a: rig.get(a)?, b: rig.get(b)?, r: 0. })).collect();
        // which limb each bone's skin is: its own, or that of what it follows or hangs on
        let mut of: Vec<Option<usize>> = Vec::with_capacity(m.bones.len());
        for (i, b) in m.bones.iter().enumerate() {
            let own = limbs.iter().position(|l| l.a == i);
            let next = b.follow.filter(|f| f.1 > 0.3).and_then(|f| limbs.iter().position(|l| l.a == f.0));
            of.push(if b.loose || rig.role(i).is_some() && own.is_none() { None } else { own.or(next).or(b.parent.and_then(|p| of[p])) });
        }
        // as thick as most of the skin round it lies away
        let mut far: Vec<Vec<f32>> = vec![vec![]; limbs.len()];
        for p in &m.parts { for (v, (j, w)) in p.pos.iter().zip(p.joints.iter().zip(&p.weights)).step_by(3) {
            let k = (0..4).max_by(|a, b| w[*a].total_cmp(&w[*b])).unwrap_or(0);
            let (bone, m) = &p.bones[j[k] as usize];
            if let Some(l) = of[*bone].filter(|_| w[k] > 0.6) { far[l].push(to_line((at[*bone] * *m).at(*v), at[limbs[l].a].t, at[limbs[l].b].t).len()); }
        } }
        for (l, f) in limbs.iter_mut().zip(&mut far) { if f.len() < 12 { continue } f.sort_by(f32::total_cmp); l.r = f[f.len() * 7 / 10].min((at[l.b].t - at[l.a].t).len() * 0.6); }
        let mut deep = vec![0u32; m.bones.len()];
        let mut hung = vec![false; m.bones.len()];
        let mut d = Drape { limbs, ..Drape::default() };
        for (i, b) in m.bones.iter().enumerate() {
            let over = b.parent.is_some_and(|p| hung[p]);
            hung[i] = b.loose || over;
            if !b.loose { if over { d.under.push(i); } continue }
            deep[i] = b.parent.map_or(0, |p| deep[p]) + 1;
            // toward the next one, or on as the last came
            let next = m.bones.iter().enumerate().skip(i + 1).find(|(_, c)| c.parent == Some(i) && c.t.len() > 1e-4).map(|(_, c)| c.t);
            let way = next.unwrap_or_else(|| at[i].inv().dir(b.parent.map_or(-V3::Y, |p| at[i].t - at[p].t)).unit() * (b.t.len() * 0.8).clamp(0.001, 0.2 / at[i].x.len().max(1e-6)));
            let end = at[i].at(way);
            let near = d.limbs.iter().map(|l| if l.r <= 0. { 0. } else { (to_line(end, at[l.a].t, at[l.b].t).len() * 0.97).min(l.r) }).collect();
            d.locks.push(Lock { bone: i, way, deep: deep[i], near });
        }
        d
    }
    pub fn is_empty(&self) -> bool { self.locks.is_empty() }

    /// The pose with all that hangs let down by `much` (0 as it was carried along – 1).
    pub fn hang(&self, body: &Body, pose: &Pose, much: f32) -> Posed {
        let whole = body.posed(pose);
        if self.is_empty() || much <= 0. { return whole }
        let m = body.model;
        // from how the model came to how it stands, step by step: what is pushed aside stays on its side
        let start = Pose { turns: body.stance.pose(m, &m.rest()), shift: V3::ZERO };
        const STEPS: usize = 9;
        const REST: usize = 3;
        let mut off = vec![Quat::ID; m.bones.len()];
        let mut out = whole.clone();
        for s in 1..=STEPS + REST {
            let t = (s as f32 / STEPS as f32).min(1.);
            let at = if t < 1. { body.posed(&Pose { turns: (0..m.bones.len()).map(|i| { let q = |p: &Pose| p.turns.get(i).copied().unwrap_or(Quat::ID); q(&start).slerp(q(pose), t) }).collect(), shift: pose.shift * t }) } else { whole.clone() };
            out = at.clone();
            let mut n = 0;
            let settle = |out: &mut Posed, i: usize| {
                let Some(p) = m.bones[i].parent else { return };
                let by = out.turned[p] * at.turned[p].inv();
                let place = |v: V3| by.turn(v);
                let o = at.places[i];
                out.places[i] = M4 { x: place(o.x), y: place(o.y), z: place(o.z), t: out.places[p].at(m.bones[i].t) };
                out.turned[i] = (by * at.turned[i]).unit();
            };
            for l in &self.locks {
                while n < self.under.len() && self.under[n] < l.bone { settle(&mut out, self.under[n]); n += 1; }
                let i = l.bone;
                settle(&mut out, i);
                let o = out.places[i];
                let carried = o.dir(l.way);
                let len = carried.len();
                if len < 1e-7 { continue }
                let was = off[i].turn(carried);
                // how it hung when its wearer stood upright; near its root it is held
                let upright = Quat::between(out.turned[i].turn(V3::Y), V3::Y);
                let free = match l.deep { 1 => 0.25, 2 => 0.55, 3 => 0.8, _ => 1. } * much;
                let bent = pose.turns.get(i).is_some_and(|q| q.angle() > 1e-3);
                let down = if bent { carried } else { Quat::ID.slerp(upright, free).turn(carried) };
                let way = (was.unit() * 0.55 + down.unit() * 0.45).unit();
                let mut end = o.t + way * len;
                for _ in 0..3 {
                    let mut hit = false;
                    for (k, near) in self.limbs.iter().zip(&l.near) {
                        if *near <= 0. { continue }
                        let v = to_line(end, at.places[k.a].t, at.places[k.b].t);
                        let d = v.len();
                        if d < *near && d > 1e-6 { end += v * ((*near - d) / d); hit = true; }
                    }
                    if end.y < 0.004 && o.t.y > 0.004 { end.y = 0.004; hit = true; }
                    end = o.t + (end - o.t).unit() * len;
                    if !hit { break }
                }
                let turn = Quat::between(carried, end - o.t);
                off[i] = turn;
                out.places[i] = M4 { x: turn.turn(o.x), y: turn.turn(o.y), z: turn.turn(o.z), t: o.t };
                out.turned[i] = (turn * out.turned[i]).unit();
            }
            while n < self.under.len() { settle(&mut out, self.under[n]); n += 1; }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::Kept;
    #[test]
    fn hair_hangs_down_from_a_bowed_head() {
        let m = super::super::model::open("a.pmx", &super::super::pmx::sample(), &|_| None).unwrap();
        let k = Kept::new(m);
        let body = k.body();
        let by = |n: &str| k.model.bones.iter().position(|b| b.name == n).unwrap();
        let d = Drape::of(&k.model);
        assert_eq!(d.locks.len(), 1);
        let still = Pose { turns: k.stance.pose(&k.model, &k.model.rest()), shift: V3::ZERO };
        let (a, b) = (body.posed(&still), d.hang(&body, &still, 1.));
        assert!((a.places[by("髪")].t - b.places[by("髪")].t).len() < 1e-4 && (a.turned[by("髪")] * b.turned[by("髪")].inv()).angle() < 0.02, "standing still nothing moves");
        let mut p = still.clone();
        body.turn(&mut p, by("上半身"), Quat::about(V3::X, 1.4));
        let (a, b) = (body.posed(&p), d.hang(&body, &p, 1.));
        let off = |q: &Posed| (q.turned[by("髪")]).angle();
        assert!(off(&b) < off(&a) - 0.2, "{} {}", off(&a), off(&b));
        assert!(a.places.iter().zip(&b.places).enumerate().all(|(i, (a, b))| i == by("髪") || (a.t - b.t).len() < 1e-6), "only what hangs");
    }
}
