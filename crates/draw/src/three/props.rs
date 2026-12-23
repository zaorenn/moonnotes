//! Simple things to sit on, lean on and hold: solids in the scene's own measures.

use super::math::*;
use super::model::*;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Prop { Box, Ball, Cylinder, Cone, Panel, Stairs, Chair, Stool, Table, Sword, Staff, Phone }
pub const PROPS: [Prop; 12] = [Prop::Box, Prop::Ball, Prop::Cylinder, Prop::Cone, Prop::Panel, Prop::Stairs, Prop::Chair, Prop::Stool, Prop::Table, Prop::Sword, Prop::Staff, Prop::Phone];

#[derive(Default)]
struct Shape { p: Part }
impl Shape {
    fn quad(&mut self, v: [V3; 4], n: V3) { let b = self.p.pos.len() as u32; self.p.pos.extend(v); self.p.nor.extend([n; 4]); self.p.tri.extend([[b, b + 1, b + 2], [b, b + 2, b + 3]]); }
    fn cube(&mut self, lo: V3, hi: V3) {
        let c = |x: bool, y: bool, z: bool| v3(if x { hi.x } else { lo.x }, if y { hi.y } else { lo.y }, if z { hi.z } else { lo.z });
        let (o, i) = (false, true);
        self.quad([c(o, o, i), c(i, o, i), c(i, i, i), c(o, i, i)], V3::Z);
        self.quad([c(i, o, o), c(o, o, o), c(o, i, o), c(i, i, o)], -V3::Z);
        self.quad([c(i, o, i), c(i, o, o), c(i, i, o), c(i, i, i)], V3::X);
        self.quad([c(o, o, o), c(o, o, i), c(o, i, i), c(o, i, o)], -V3::X);
        self.quad([c(o, i, i), c(i, i, i), c(i, i, o), c(o, i, o)], V3::Y);
        self.quad([c(o, o, o), c(i, o, o), c(i, o, i), c(o, o, i)], -V3::Y);
    }
    /// Turned on a lathe about Y: (radius, height) from below up; a corner where two pieces meet.
    fn lathe(&mut self, mid: V3, line: &[(f32, f32)], smooth: bool) {
        const N: usize = 48;
        let piece = |a: usize| { let (d, e) = (line[a], line[a + 1]); let v = (e.1 - d.1, d.0 - e.0); let l = v.0.hypot(v.1).max(1e-9); (v.0 / l, v.1 / l) };
        for a in 0..line.len() - 1 {
            let own = piece(a);
            let at = |i: usize| if !smooth { own } else { let (p, q) = (if i > 0 { piece(i - 1) } else { own }, if i + 1 < line.len() { piece(i) } else { own }); let (x, y) = (p.0 + q.0, p.1 + q.1); let l = x.hypot(y).max(1e-9); (x / l, y / l) };
            let (na, nb) = (at(a), at(a + 1));
            let b = self.p.pos.len() as u32;
            for k in 0..=N {
                let (s, c) = (k as f32 / N as f32 * TAU).sin_cos();
                for (r, n) in [(line[a], na), (line[a + 1], nb)] { self.p.pos.push(mid + v3(s * r.0, r.1, c * r.0)); self.p.nor.push(v3(s * n.0, n.1, c * n.0)); }
            }
            for k in 0..N as u32 { let i = b + k * 2; self.p.tri.extend([[i, i + 2, i + 3], [i, i + 3, i + 1]]); }
        }
    }
}

pub fn make(p: Prop) -> Model {
    let mut s = Shape::default();
    let leg = |s: &mut Shape, x: f32, z: f32, h: f32, r: f32| s.cube(v3(x - r, 0., z - r), v3(x + r, h, z + r));
    match p {
        Prop::Box => s.cube(v3(-0.25, 0., -0.25), v3(0.25, 0.5, 0.25)),
        Prop::Ball => { let line: Vec<(f32, f32)> = (0..=24).map(|i| { let a = i as f32 / 24. * TAU / 2.; (0.15 * a.sin(), 0.15 - 0.15 * a.cos()) }).collect(); s.lathe(V3::ZERO, &line, true); }
        Prop::Cylinder => s.lathe(V3::ZERO, &[(0., 0.), (0.2, 0.), (0.2, 0.6), (0., 0.6)], false),
        Prop::Cone => s.lathe(V3::ZERO, &[(0., 0.), (0.2, 0.), (0., 0.6)], false),
        Prop::Panel => s.cube(v3(-1., 0., -0.03), v3(1., 2., 0.03)),
        Prop::Stairs => for i in 0..6 { let (y, z) = (i as f32 * 0.17, -(i as f32) * 0.28); s.cube(v3(-0.5, 0., z - 0.28), v3(0.5, y + 0.17, z)); },
        Prop::Chair => {
            for (x, z) in [(-0.19, 0.19), (0.19, 0.19)] { leg(&mut s, x, z, 0.44, 0.018); }
            for x in [-0.19, 0.19] { leg(&mut s, x, -0.19, 0.92, 0.018); }
            s.cube(v3(-0.215, 0.43, -0.21), v3(0.215, 0.465, 0.22));
            for y in [0.62, 0.8] { s.cube(v3(-0.175, y, -0.2), v3(0.175, y + 0.09, -0.18)); }
        }
        Prop::Stool => { s.lathe(v3(0., 0.62, 0.), &[(0., 0.), (0.16, 0.), (0.17, 0.02), (0.17, 0.045), (0., 0.045)], false); for (x, z) in [(-0.1, -0.1), (0.1, -0.1), (-0.1, 0.1), (0.1, 0.1)] { leg(&mut s, x, z, 0.62, 0.014); } s.lathe(v3(0., 0.2, 0.), &[(0.13, 0.), (0.145, 0.), (0.145, 0.018), (0.13, 0.018), (0.13, 0.)], false); }
        Prop::Table => { s.cube(v3(-0.6, 0.71, -0.375), v3(0.6, 0.745, 0.375)); for (x, z) in [(-0.55, -0.325), (0.55, -0.325), (-0.55, 0.325), (0.55, 0.325)] { leg(&mut s, x, z, 0.71, 0.025); } }
        Prop::Sword => {
            // the grip at its foot, so it sits in a hand
            s.lathe(V3::ZERO, &[(0., -0.02), (0.02, -0.015), (0.022, 0.), (0.013, 0.015), (0.014, 0.09), (0.013, 0.17)], true);
            s.cube(v3(-0.09, 0.17, -0.012), v3(0.09, 0.19, 0.012));
            let (w, t, top, tip) = (0.021, 0.0045, 0.86, 0.95);
            for (x, z) in [(1f32, 1f32), (-1., 1.), (1., -1.), (-1., -1.)] {
                let (e, m, n) = (v3(x * w, 0.19, 0.), v3(0., 0.19, z * t), v3(x * t, 0., z * w).unit());
                let (e1, m1, tp) = (v3(x * w, top, 0.), v3(0., top, z * t), v3(0., tip, 0.));
                if x * z > 0. { s.quad([m, e, e1, m1], n); s.quad([m1, e1, tp, tp], n); } else { s.quad([e, m, m1, e1], n); s.quad([e1, m1, tp, tp], n); }
            }
        }
        Prop::Staff => s.lathe(V3::ZERO, &[(0., 0.), (0.014, 0.004), (0.016, 0.9), (0.014, 1.796), (0., 1.8)], false),
        Prop::Phone => s.cube(v3(-0.037, 0., -0.004), v3(0.037, 0.15, 0.004)),
    }
    let mut m = Model { name: format!("{p:?}"), looks: vec![Look { color: [0.80, 0.78, 0.75, 1.], both_sides: true, ..Look::default() }], bones: vec![Bone { name: "root".into(), parent: None, t: V3::ZERO, r: Quat::ID, s: V3::ONE, ..Bone::default() }], parts: vec![s.p], ..Model::default() };
    m.settle().ok();
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn things_look_outwards_and_stand_on_the_ground() {
        for p in PROPS {
            let m = make(p);
            assert!(m.triangles() > 0, "{p:?}");
            let (lo, _) = m.reach(&m.places(&[]));
            assert!(lo.y.abs() < 1e-3, "{p:?} {lo:?}");
            // every triangle runs the way its normals say
            for q in &m.parts { for t in &q.tri { let [a, b, c] = t.map(|i| q.pos[i as usize]); let f = (b - a).cross(c - a); let n = q.nor[t[0] as usize] + q.nor[t[1] as usize] + q.nor[t[2] as usize]; assert!(f.len() < 1e-9 || f.dot(n) > 0., "{p:?}"); } }
        }
    }
}
