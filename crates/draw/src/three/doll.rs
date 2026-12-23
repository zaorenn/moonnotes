//! The mannequin: a body made to measure. Its flesh is rounded bones flowing into each other, a
//! skin is laid over them and hung on the skeleton; proportions are plain numbers a slider moves.

use super::body::{Body, Limb};
use super::math::*;
use super::model::*;
use super::rig::{Rig, Role};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// A body's measures. Parts are times the usual one; `woman` goes from a man's build (0) to a woman's (1).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Build { pub woman: f32, /// Metres.
    pub height: f32, pub head: f32, pub legs: f32, pub arms: f32, pub shoulders: f32, pub chest: f32, pub waist: f32, pub hips: f32, /// 0–1.
    pub muscle: f32, /// -1 lean – 1 heavy.
    pub weight: f32, pub hands: f32, pub feet: f32 }
impl Default for Build { fn default() -> Build { Build::man() } }
impl Build {
    pub const fn man() -> Build { Build { woman: 0., height: 1.78, head: 1., legs: 1., arms: 1., shoulders: 1., chest: 1., waist: 1., hips: 1., muscle: 0.4, weight: 0., hands: 1., feet: 1. } }
    pub const fn woman() -> Build { Build { woman: 1., height: 1.66, muscle: 0.2, ..Build::man() } }
    /// Long and slim, as comics draw them.
    pub const fn hero() -> Build { Build { height: 1.88, head: 0.88, legs: 1.05, shoulders: 1.14, chest: 1.1, waist: 0.93, muscle: 0.95, ..Build::man() } }
    pub const fn slim() -> Build { Build { height: 1.72, head: 0.95, legs: 1.08, waist: 0.93, weight: -0.35, ..Build::woman() } }
    pub const fn child() -> Build { Build { woman: 0.3, height: 1.2, head: 1.34, legs: 0.93, shoulders: 0.9, arms: 0.96, muscle: 0., hands: 0.98, waist: 1.12, ..Build::man() } }
    /// Three heads tall.
    pub const fn chibi() -> Build { Build { woman: 0.3, height: 1., head: 2.35, legs: 0.74, arms: 0.8, shoulders: 0.92, hips: 1.06, waist: 1.12, muscle: 0., weight: 0.05, hands: 1.25, feet: 1.15, ..Build::man() } }
    pub const fn heavy() -> Build { Build { weight: 0.9, muscle: 0.3, ..Build::man() } }
    /// Within what still makes a body.
    pub fn held(mut self) -> Build {
        self.woman = self.woman.clamp(0., 1.);
        self.height = self.height.clamp(0.4, 3.);
        self.head = self.head.clamp(0.6, 3.);
        for v in [&mut self.legs, &mut self.arms, &mut self.shoulders, &mut self.chest, &mut self.waist, &mut self.hips, &mut self.hands, &mut self.feet] { *v = v.clamp(0.5, 1.6); }
        self.muscle = self.muscle.clamp(0., 1.);
        self.weight = self.weight.clamp(-1., 1.5);
        self
    }
}

/// A rounded bone: from `a` to `b`, thick `ra` and `rb`; across it wider along `side` (`wide` times) and `deep` times the other way.
#[derive(Clone, Copy)]
pub(super) struct Lump { pub a: V3, pub x: V3, pub y: V3, pub z: V3, pub len: f32, pub ra: f32, pub rb: f32, pub wide: f32, pub deep: f32, pub soft: f32, pub cut: bool }
pub(super) fn lump(a: V3, b: V3, ra: f32, rb: f32, side: V3, wide: f32, deep: f32, soft: f32) -> Lump {
    let d = b - a;
    let y = if d.len() > 1e-6 { d.unit() } else { V3::Y };
    let x = { let s = side.off(y); if s.len() > 1e-4 { s.unit() } else { y.aside() } };
    Lump { a, x, y, z: x.cross(y), len: d.len(), ra, rb, wide, deep, soft, cut: false }
}
pub(super) fn ball(at: V3, r: V3, soft: f32) -> Lump { Lump { a: at, x: V3::X, y: V3::Y, z: V3::Z, len: 0., ra: r.y, rb: r.y, wide: r.x / r.y, deep: r.z / r.y, soft, cut: false } }
impl Lump {
    pub fn far(&self, p: V3) -> f32 {
        let q = p - self.a;
        let (x, y, z) = (q.dot(self.x) / self.wide, q.dot(self.y), q.dot(self.z) / self.deep);
        let k = self.wide.min(self.deep).min(1.);
        let r = (x * x + z * z).sqrt();
        if self.len < 1e-5 { return ((r * r + y * y).sqrt() - self.ra) * k }
        // a cone with round ends
        let b = (self.ra - self.rb) / self.len;
        let a = (1. - b * b).max(0.).sqrt();
        let c = y * a - r * b;
        (if c < 0. { (r * r + y * y).sqrt() - self.ra } else if c > a * self.len { (r * r + (y - self.len) * (y - self.len)).sqrt() - self.rb } else { r * a + y * b - self.ra }) * k
    }
}
/// Flesh: the lumps one after another, each flowing into those before it.
fn flesh(v: &[Lump], p: V3) -> f32 {
    let mut d = f32::MAX;
    for l in v {
        let e = l.far(p);
        let k = l.soft;
        if l.cut { let h = (k - (d + e).abs()).max(0.) / k; d = d.max(-e) + h * h * k / 4.; }
        else if d == f32::MAX || k <= 0. { d = d.min(e); }
        else { let h = (k - (d - e).abs()).max(0.) / k; d = d.min(e) - h * h * k / 4.; }
    }
    d
}

/// The skin of `f` within a box, its points about `step` apart (surface nets: a point to each cell the skin goes through).
fn skin(f: &(dyn Fn(V3) -> f32 + Sync), lo: V3, hi: V3, step: f32) -> (Vec<V3>, Vec<V3>, Vec<[u32; 3]>) {
    let n: [usize; 3] = <[f32; 3]>::from((hi - lo) / step).map(|v| v.ceil() as usize + 2);
    let at = |x: usize, y: usize, z: usize| lo + v3(x as f32, y as f32, z as f32) * step;
    // blocks far from the skin aren't looked at point by point
    const B: usize = 6;
    let nb = n.map(|v| v.div_ceil(B));
    let far: Vec<f32> = (0..nb[0] * nb[1] * nb[2]).into_par_iter().map(|i| f(at(i % nb[0] * B, i / nb[0] % nb[1] * B, i / nb[0] / nb[1] * B) + V3::ONE * (step * (B as f32 - 1.) / 2.))).collect();
    let safe = step * B as f32 * 1.75;
    let val: Vec<f32> = (0..n[2]).into_par_iter().flat_map_iter(|z| { let far = &far; (0..n[0] * n[1]).map(move |i| { let (x, y) = (i % n[0], i / n[0]); let b = far[(z / B * nb[1] + y / B) * nb[0] + x / B]; if b.abs() > safe { b } else { f(at(x, y, z)) } }) }).collect();
    let id = |x: usize, y: usize, z: usize| (z * n[1] + y) * n[0] + x;
    let mut cell = vec![u32::MAX; val.len()];
    let mut pos = vec![];
    for z in 0..n[2] - 1 { for y in 0..n[1] - 1 { for x in 0..n[0] - 1 {
        let c: [f32; 8] = std::array::from_fn(|i| val[id(x + (i & 1), y + (i >> 1 & 1), z + (i >> 2))]);
        let inside = c.iter().filter(|v| **v < 0.).count();
        if inside == 0 || inside == 8 { continue }
        let (mut s, mut m) = (V3::ZERO, 0.);
        for (a, b) in [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)] {
            if (c[a] < 0.) != (c[b] < 0.) { let t = c[a] / (c[a] - c[b]); let p = |i: usize| v3((i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2) as f32); s += p(a).mix(p(b), t); m += 1.; }
        }
        cell[id(x, y, z)] = pos.len() as u32;
        pos.push(at(x, y, z) + s * (step / m));
    } } }
    let mut tri = vec![];
    for z in 1..n[2] - 1 { for y in 1..n[1] - 1 { for x in 1..n[0] - 1 {
        let a = val[id(x, y, z)] < 0.;
        for (dir, b, q) in [(0, id(x + 1, y, z), [id(x, y - 1, z - 1), id(x, y, z - 1), id(x, y, z), id(x, y - 1, z)]), (1, id(x, y + 1, z), [id(x - 1, y, z - 1), id(x - 1, y, z), id(x, y, z), id(x, y, z - 1)]), (2, id(x, y, z + 1), [id(x - 1, y - 1, z), id(x, y - 1, z), id(x, y, z), id(x - 1, y, z)])] {
            let _ = dir;
            if a == (val[b] < 0.) { continue }
            let q = q.map(|i| cell[i]);
            if q.contains(&u32::MAX) { continue }
            let q = if a { q } else { [q[0], q[3], q[2], q[1]] };
            tri.extend([[q[0], q[1], q[2]], [q[0], q[2], q[3]]]);
        }
    } } }
    let e = step * 0.35;
    let slope = |p: V3| v3(f(p + V3::X * e) - f(p - V3::X * e), f(p + V3::Y * e) - f(p - V3::Y * e), f(p + V3::Z * e) - f(p - V3::Z * e)) / (2. * e);
    // onto the skin itself, and which way it looks there
    let (pos, nor) = pos.into_par_iter().map(|mut p| { for _ in 0..2 { let g = slope(p); let l = g.dot(g); if l > 1e-6 { p += g * (-f(p) / l).clamp(-step, step); } } (p, slope(p).unit()) }).unzip();
    (pos, nor, tri)
}

/// The skeleton: every joint's place as the body stands with its arms hanging away from it.
pub(super) struct Frame { at: Vec<V3>, pub h: f32, pub hh: f32, /// How high the trunk begins and how long it is.
    pub trunk: (f32, f32) }
impl Frame { pub fn get(&self, r: Role) -> V3 { self.at[r.0 as usize] } }
/// How far the arms hang down from level.
const DROOP: f32 = 0.75;

fn frame(b: &Build) -> Frame {
    use Role as R;
    let (h, w) = (b.height, b.woman);
    let mix = |a: f32, c: f32| a + (c - a) * w;
    // heads grow slower than bodies do
    let hh = h / mix(7.6, 7.45) * b.head;
    let body = h - hh * 0.86;
    // what the legs take of what is under the chin
    let leg = body * mix(0.612, 0.625) * b.legs.powf(0.6);
    let ankle = h * 0.046 * b.feet;
    let trunk = body - leg;
    let mut at = vec![V3::ZERO; super::rig::ROLES];
    let mut set = |r: Role, p: V3| at[r.0 as usize] = p;
    let y = |t: f32| leg + trunk * t;
    set(R::HIPS, v3(0., y(0.06), 0.));
    set(R::SPINE, v3(0., y(0.24), -0.004 * h));
    set(R::CHEST, v3(0., y(0.43), -0.006 * h));
    set(R::UPPER_CHEST, v3(0., y(0.62), -0.010 * h));
    set(R::NECK, v3(0., y(0.885), -0.012 * h));
    set(R::HEAD, v3(0., y(1.0) + hh * 0.06, 0.004 * h));
    let sh = h * mix(0.107, 0.095) * b.shoulders;
    for right in [false, true] {
        let x = if right { -1. } else { 1. };
        let mut s = |r: Role, p: V3| at[r.sided(right).0 as usize] = p;
        let shoulder = v3(x * sh, y(mix(0.778, 0.772)), -0.012 * h);
        s(R::SHOULDER, v3(x * 0.014 * h, y(0.835), 0.006 * h));
        s(R::UPPER_ARM, shoulder);
        let arm = v3(x * DROOP.cos(), -DROOP.sin(), 0.);
        let (l1, l2) = (h * mix(0.170, 0.165) * b.arms, h * mix(0.144, 0.138) * b.arms);
        let elbow = shoulder + arm * l1;
        // the forearm a little forward, as it hangs
        let fore = (arm + V3::Z * 0.10).unit();
        let wrist = elbow + fore * l2;
        s(R::LOWER_ARM, elbow);
        s(R::HAND, wrist);
        // the hand: its own axes, palm looking down and in
        let hl = h * mix(0.104, 0.101) * b.hands;
        let thumb = v3(0., 0., 1.).off(fore).unit();
        for f in 0..5u8 {
            if f == 0 {
                let d = (fore * 0.78 + thumb * 0.62 + v3(-x * 0.30 * DROOP.sin(), -0.30 * DROOP.cos(), 0.)).unit();
                let base = wrist + fore * (hl * 0.10) + thumb * (hl * 0.14);
                for (j, l) in [0., 0.235, 0.415].iter().enumerate() { s(R::finger(0, j as u8), base + d * (hl * l)); }
                continue;
            }
            let spread = [0.115, 0.03, -0.055, -0.15][f as usize - 1];
            let across = [0.155, 0.05, -0.052, -0.148][f as usize - 1] * hl;
            let out = [0.475, 0.49, 0.465, 0.425][f as usize - 1] * hl;
            let len = [0.42, 0.465, 0.43, 0.345][f as usize - 1] * hl;
            let d = (fore + thumb * spread).unit();
            let base = wrist + fore * out + thumb * across;
            for (j, l) in [0., 0.47, 0.76].iter().enumerate() { s(R::finger(f, j as u8), base + d * (len * l)); }
        }
        let hip = v3(x * h * mix(0.050, 0.053) * b.hips.sqrt(), leg + trunk * 0.015, 0.);
        let (knee, foot) = (v3(x * h * 0.049, ankle + (leg - ankle) * 0.507, 0.006 * h), v3(x * h * 0.046, ankle, -0.012 * h));
        s(R::UPPER_LEG, hip);
        s(R::LOWER_LEG, knee);
        s(R::FOOT, foot);
        s(R::TOES, foot + v3(x * 0.008 * h, -ankle * 0.68, h * 0.073 * b.feet));
    }
    Frame { at, h, hh, trunk: (leg, trunk) }
}

/// The left forearm to the wrist: the body's and the hand's both, so the two skins lie in one there.
pub(super) fn forearm(b: &Build, f: &Frame) -> Limb {
    let (h, w, m) = (f.h, b.woman, b.muscle);
    let by = h * (1. + b.weight * 0.12).sqrt() * (1. - 0.10 * w);
    let k = 1. + 0.14 * m;
    let t = [[-0.06, 0.0165, 0.0165, 0.0180, 0.0188], [0.06, 0.0180 * k, 0.0178 * k, 0.0212 * k, 0.0190], [0.22, 0.0186 * k, 0.0182 * k, 0.0222 * k, 0.0196 * k], [0.42, 0.0164 * k, 0.0163 * k, 0.0194 * k, 0.0180], [0.66, 0.0133, 0.0135, 0.0166, 0.0156], [0.88, 0.0112, 0.0116, 0.0152, 0.0146], [1.02, 0.0110, 0.0116, 0.0158, 0.0150]];
    Limb::new(f.get(Role::LOWER_ARM), f.get(Role::HAND), V3::Z, &t, by, 0.012 * h)
}
fn hand_of(b: &Build, f: &Frame, right: bool) -> Vec<Lump> {
    use Role as R;
    let g = |r: R| f.get(r.sided(right));
    let (wrist, elbow) = (g(R::HAND), g(R::LOWER_ARM));
    let fore = (wrist - elbow).unit();
    let s = f.h * b.hands * (1. - 0.07 * b.woman);
    let thumb = V3::Z.off(fore).unit();
    let mut v = vec![];
    let k = |f: u8| g(R::finger(f, 0));
    // the palm: a fan of four from the wrist, and the thumb's ball
    for i in 1..5u8 { let from = wrist + fore * (0.012 * s) + thumb * ([0.006, 0.002, -0.003, -0.007][i as usize - 1] * s); v.push(lump(from, k(i) - fore * (0.004 * s), 0.0112 * s, 0.0098 * s, thumb, 1.18, 0.98, 0.013 * s)); }
    v.push(lump(wrist + fore * (0.012 * s) + thumb * (0.006 * s), g(R::finger(0, 1)), 0.0115 * s, 0.0088 * s, thumb, 1.05, 1.05, 0.014 * s));
    v
}
/// The fingers past the palm, each on its own: they must not flow into one another.
fn fingers_of(b: &Build, f: &Frame, right: bool) -> Vec<Vec<Lump>> {
    use Role as R;
    let s = f.h * b.hands * (1. - 0.07 * b.woman);
    (0..5u8).map(|i| {
        let j = |n: u8| f.get(R::finger(i, n).sided(right));
        let (a, c, d) = (j(0), j(1), j(2));
        let r = [0.0082, 0.0066, 0.0069, 0.0065, 0.0056][i as usize] * s;
        let tip = d + (d - c).unit() * (d - c).len() * if i == 0 { 1.0 } else { 0.72 };
        vec![lump(if i == 0 { a.mix(c, 0.5) } else { a }, c, r * 1.10, r, V3::Y, 1., 1., 0.), lump(c, d, r, r * 0.92, V3::Y, 1., 1., 0.003 * s), lump(d, tip, r * 0.92, r * 0.80, V3::Y, 1., 1., 0.003 * s)]
    }).collect()
}
/// The neck: from its foot in the shoulders to where it goes into the skull, how thick there and there.
pub(super) fn neck_of(b: &Build, f: &Frame) -> (V3, V3, f32, f32) {
    let (h, w) = (f.h, b.woman);
    let full = (1. + b.weight * 0.13).sqrt();
    let slim = b.head.max(1.).powf(0.25);
    let mix = |a: f32, c: f32| (a + (c - a) * w) * h * full * slim;
    (f.get(Role::NECK) + v3(0., -0.030 * h, -0.004 * h), f.get(Role::HEAD) + v3(0., 0.012 * h, -0.006 * h), mix(0.0315, 0.0250) * (1. + b.muscle * 0.12), mix(0.0290, 0.0235))
}
/// A plain head: a skull, the face's wedge down to the chin, ears. The left half; the right is its mirror.
fn head_of(b: &Build, f: &Frame) -> Vec<Lump> {
    let (hh, w) = (f.hh, b.woman);
    let mix = |a: f32, c: f32| a + (c - a) * w;
    let at = |x: f32, y: f32, z: f32| v3(x, y, z) * hh + V3::Y * (b.height - hh);
    let jaw = 1. + b.weight.max(0.) * 0.12;
    vec![
        ball(at(0., 0.620, -0.050), v3(0.335, 0.380, 0.415) * hh, 0.),
        lump(at(0., 0.470, 0.060), at(0., mix(0.165, 0.155), 0.140), 0.285 * hh, mix(0.168, 0.148) * hh * jaw, V3::X, mix(0.98, 0.95), 0.98, 0.20 * hh),
        Lump { x: v3(0.94, 0., 0.34), z: v3(-0.34, 0., 0.94), ..ball(at(0.325, 0.470, -0.055), v3(0.026, 0.085, 0.052) * hh, 0.04 * hh) },
    ]
}

pub fn make(b: &Build) -> Model {
    use Role as R;
    let b = &b.held();
    let f = frame(b);
    // the skeleton, parents first; the helpers in the joints last
    let order: Vec<(Role, Option<Role>)> = Role::all().map(|r| (r, match r.left() {
        R::HIPS => None, R::SPINE => Some(R::HIPS), R::CHEST => Some(R::SPINE), R::UPPER_CHEST => Some(R::CHEST), R::NECK => Some(R::UPPER_CHEST), R::HEAD => Some(R::NECK),
        R::SHOULDER => Some(R::UPPER_CHEST), R::UPPER_ARM => Some(R::SHOULDER.sided(r.is_right())), R::LOWER_ARM => Some(R::UPPER_ARM.sided(r.is_right())), R::HAND => Some(R::LOWER_ARM.sided(r.is_right())),
        R::UPPER_LEG => Some(R::HIPS), R::LOWER_LEG => Some(R::UPPER_LEG.sided(r.is_right())), R::FOOT => Some(R::LOWER_LEG.sided(r.is_right())), R::TOES => Some(R::FOOT.sided(r.is_right())),
        l => Some(match l.as_finger() { Some((f, j)) if j > 0 => R::finger(f, j - 1), _ => R::HAND }.sided(r.is_right())),
    })).collect();
    // bone 0 is the ground the figure stands on
    let mut bones = vec![Bone { name: "root".into(), parent: None, t: V3::ZERO, r: Quat::ID, s: V3::ONE, ..Bone::default() }];
    for (r, p) in &order { bones.push(Bone { name: r.name(), parent: Some(p.map_or(0, |p| p.0 as usize + 1)), t: f.get(*r) - p.map_or(V3::ZERO, |p| f.get(p)), r: Quat::ID, s: V3::ONE, ..Bone::default() }); }
    let bent = [R::UPPER_ARM, R::LOWER_ARM, R::HAND, R::UPPER_LEG, R::LOWER_LEG, R::FOOT];
    let mut halves = vec![];
    for right in [false, true] {
        for r in bent { let j = r.sided(right).0 as usize + 1; let b = bones[j].clone(); halves.push((bones.len(), j)); bones.push(Bone { name: format!("half {}", b.name), ..b }); }
        for i in 1..5 { for n in 0..3 { let j = R::finger(i, n).sided(right).0 as usize + 1; let b = bones[j].clone(); halves.push((bones.len(), j)); bones.push(Bone { name: format!("half {}", b.name), ..b }); } }
    }
    let mut half = vec![0usize; bones.len()];
    for (h, j) in &halves { half[*j] = *h; }

    // each bone's line, for what hangs on it
    let end = |r: Role| -> V3 { let x = |a: Role| f.get(a.sided(r.is_right())); match r.left() {
        R::HIPS => f.get(R::SPINE), R::SPINE => f.get(R::CHEST), R::CHEST => f.get(R::UPPER_CHEST), R::UPPER_CHEST => f.get(R::NECK) - V3::Y * (0.02 * f.h), R::NECK => f.get(R::HEAD), R::HEAD => f.get(R::HEAD) + V3::Y * (f.hh * 0.7),
        R::SHOULDER => x(R::SHOULDER).mix(x(R::UPPER_ARM), 0.8), R::UPPER_ARM => x(R::LOWER_ARM), R::LOWER_ARM => x(R::HAND), R::HAND => x(R::finger(2, 0)), R::UPPER_LEG => x(R::LOWER_LEG), R::LOWER_LEG => x(R::FOOT), R::FOOT => x(R::TOES), R::TOES => x(R::TOES) + v3(0., 0., 0.05 * f.h),
        l => match l.as_finger() { Some((i, 2)) => { let (a, c) = (x(R::finger(i, 1)), x(R::finger(i, 2))); c + (c - a) } Some((i, j)) => x(R::finger(i, j + 1)), None => x(l) } } };
    let lines: Vec<(Role, V3, V3)> = Role::all().map(|r| (r, f.get(r), end(r))).collect();
    // how thick what hangs on it is: a belly's point is as near its spine as a finger's its bone
    let thick = |r: Role| (match r.left() { R::HIPS => 0.085, R::SPINE | R::CHEST | R::UPPER_CHEST => 0.075, R::NECK => 0.034, R::HEAD => 0.06, R::SHOULDER => 0.042, R::UPPER_ARM => 0.032, R::LOWER_ARM => 0.022, R::HAND => 0.022, R::UPPER_LEG => 0.052, R::LOWER_LEG => 0.032, R::FOOT => 0.022, R::TOES => 0.018, _ => 0.0075 }) * f.h;
    let near = |a: V3, b: V3, p: V3| { let d = b - a; let t = ((p - a).dot(d) / d.dot(d).max(1e-9)).clamp(0., 1.); (p - a - d * t).len() };
    // over (and under) which joint each bone moves: only neighbours share a point
    let over: Vec<Option<Role>> = order.iter().map(|o| o.1).collect();
    let nb = bones.len();
    let hang = |p: V3, only: &(dyn Fn(Role) -> bool + Sync)| -> (Vec<(usize, f32)>, [f32; 2]) {
        let d: Vec<f32> = lines.iter().map(|(r, a, b)| if only(*r) { (near(*a, *b, p) / thick(*r)).max(0.05) } else { f32::MAX }).collect();
        let first = (0..d.len()).min_by(|a, b| d[*a].total_cmp(&d[*b])).unwrap_or(0);
        let mut w: Vec<(usize, f32)> = vec![];
        for (i, d) in d.iter().enumerate() {
            let kin = i == first || over[i].is_some_and(|o| o.0 as usize == first) || over[first].is_some_and(|o| o.0 as usize == i);
            if kin && *d < f32::MAX { w.push((i, 1. / d.powi(4))); }
        }
        let sum: f32 = w.iter().map(|w| w.1).sum();
        // the lines a draughtsman wants: down the middle, and round each joint
        let r = Role(first as u8);
        let ring = |r: Role| { let i = r.0 as usize; let (a, b) = (lines[i].1, lines[i].2); (p - a).dot(if r.left() == R::FOOT { -V3::Y } else { (b - a).unit() }) };
        let mut g = 1f32;
        for k in Role::all().filter(|k| matches!(k.left(), R::UPPER_ARM | R::LOWER_ARM | R::HAND | R::UPPER_LEG | R::LOWER_LEG | R::FOOT)) {
            if k == r || over[k.0 as usize] == Some(r) { let v = ring(k); if v.abs() < g.abs() { g = v; } }
        }
        if r.left() == R::UPPER_LEG || r == R::HIPS { g = 1.; }
        if r == R::HEAD { g = p.y - (b.height - f.hh * 0.53); }
        (w.iter().map(|(i, v)| (*i, v / sum)).collect(), [if r.0 < 6 { p.x } else { 1. }, g])
    };
    let share = |mut left: Vec<(usize, f32)>| -> ([u16; 4], [f32; 4]) {
        // between two bones that bend against each other the helper takes the middle
        let mut out: Vec<(u16, f32)> = vec![];
        let mut add = |b: usize, v: f32| if v > 0.004 { match out.iter_mut().find(|o| o.0 as usize == b) { Some(o) => o.1 += v, None => out.push((b as u16, v)) } };
        for k in 0..left.len() {
            let (j, wj) = left[k];
            let h = half[j + 1];
            if h == 0 || wj <= 0. { continue }
            let Some(q) = over[j].and_then(|o| left.iter().position(|e| e.0 == o.0 as usize)) else { continue };
            let wp = left[q].1;
            if wp <= 0. { continue }
            let mid = 2. * wj.min(wp);
            (left[k].1, left[q].1) = (wj - mid / 2., wp - mid / 2.);
            add(h, mid);
        }
        for (i, v) in left { add(i + 1, v); }
        four(out)
    };

    let fine = f.h / 1.7;
    let part = |f: &(dyn Fn(V3) -> f32 + Sync), lo: V3, hi: V3, step: f32, ease: usize, only: &(dyn Fn(Role) -> bool + Sync)| -> (Part, Vec<Vec<(usize, f32)>>) {
        let (pos, nor, tri) = skin(f, lo, hi, step);
        let h: Vec<_> = pos.par_iter().with_min_len(256).map(|p| hang(*p, only)).collect();
        let uv = h.iter().map(|h| h.1).collect();
        // each point's holds eased into its neighbours', so no two beside each other go apart
        let mut hold: Vec<Vec<(usize, f32)>> = h.into_iter().map(|h| h.0).collect();
        let mut next: Vec<Vec<u32>> = vec![vec![]; pos.len()];
        for t in &tri { for k in 0..3 { next[t[k] as usize].push(t[(k + 1) % 3]); } }
        for _ in 0..ease {
            hold = (0..hold.len()).into_par_iter().with_min_len(256).map_init(|| vec![0f32; nb], |sum, i| {
                let k = next[i].len() as f32;
                for (b, w) in &hold[i] { sum[*b] += w * 0.5; }
                for n in &next[i] { for (b, w) in &hold[*n as usize] { sum[*b] += w * 0.5 / k; } }
                let v = sum.iter().enumerate().filter(|(_, w)| **w > 1e-4).map(|(b, w)| (b, *w)).collect();
                sum.fill(0.);
                v
            }).collect();
        }
        let j: Vec<_> = hold.par_iter().with_min_len(512).map(|h| share(h.clone())).collect();
        (Part { joints: j.iter().map(|h| h.0).collect(), weights: j.iter().map(|h| h.1).collect(), uv, pos, nor, tri, look: 0, bones: vec![] }, hold)
    };
    let whole = Body::new(b, &f);
    let wrist = f.get(R::HAND);
    let wide = (wrist.x + 0.05 * f.h).max(0.40 * f.hh);
    let (chin, crown) = (b.height - f.hh, b.height + 0.02 * f.h);
    let heads = head_of(b, &f);
    // the head flows into the neck, on both its sides alike
    let bare = |p: V3| { let (d, e, k) = (whole.far(p), flesh(&heads, v3(p.x.abs(), p.y, p.z)), 0.06 * f.hh); let h = (k - (d - e).abs()).max(0.) / k; if p.y < chin - 0.2 * f.hh { d } else { d.min(e) - h * h * k / 4. } };
    let (torso, hands) = rayon::join(
        || part(&bare, v3(-wide, -0.02 * f.h, (-0.13 * f.h - 0.03 * f.h * b.weight.max(0.)).min(-0.50 * f.hh)), v3(wide, crown, (0.16 * f.h * (1. + 0.4 * b.weight.max(0.)) * b.feet.max(1.)).max(0.42 * f.hh)), 0.0105 * fine, 9, &|r| r.as_finger().is_none()),
        || [false, true].into_par_iter().map(|right| {
            let palm = hand_of(b, &f, right);
            let arm = forearm(b, &f);
            let side = if right { -1. } else { 1. };
            let fingers = fingers_of(b, &f, right);
            let (wrist, elbow) = (f.get(R::HAND.sided(right)), f.get(R::LOWER_ARM.sided(right)));
            let fore = (wrist - elbow).unit();
            let from = wrist - fore * (0.022 * f.h);
            let k = 0.007 * f.h * b.hands;
            // where it ends it lies under the forearm's skin
            let dive = 0.0022 * f.h;
            let sdf = |p: V3| { let d = { let (d, e, k) = (arm.far(v3(p.x * side, p.y, p.z)), flesh(&palm, p), 0.013 * f.h * b.hands); let h = (k - (d - e).abs()).max(0.) / k; d.min(e) - h * h * k / 4. }; let mut o = d; for v in &fingers { let e = flesh(v, p); let h = (k - (d - e).abs()).max(0.) / k; o = o.min(d.min(e) - h * h * k / 4.); } let up = (p - from).dot(fore); (o + dive * (1. - up / (0.020 * f.h)).clamp(0., 1.)).max(-up) };
            let (mut lo, mut hi) = (from, from);
            for r in std::iter::once(R::HAND).chain((0..5).flat_map(|i| (0..3).map(move |j| R::finger(i, j)))) { let i = r.sided(right).0 as usize; for p in [lines[i].1, lines[i].2] { lo = lo.min(p); hi = hi.max(p); } }
            let m = V3::ONE * (0.026 * f.h * b.hands.max(1.));
            part(&sdf, lo - m, hi + m, 0.0038 * fine * b.hands.clamp(0.7, 1.3), 2, &|r| r.is_right() == right && (r.as_finger().is_some() || matches!(r.left(), R::HAND | R::LOWER_ARM))).0
        }).collect::<Vec<_>>());
    let mut m = Model { name: "Mannequin".into(), bones, looks: vec![
        Look { name: "body".into(), own: true, guides: true, ..Look::default() }], ..Model::default() };
    let rest = m.places(&[]);
    // each point's bones are the whole skeleton's
    let all: Vec<(usize, M4)> = rest.iter().enumerate().map(|(i, p)| (i, p.inv())).collect();
    m.parts = std::iter::once(torso.0).chain(hands).map(|p| Part { bones: all.clone(), ..p }).collect();
    m.rig = Rig::from_pairs(Role::all().map(|r| (r, r.0 as usize + 1)), &m.bones);
    m.halves = halves;
    // on the ground as it is: `settle` would only look for what is known here
    let low = m.reach(&rest).0.y;
    m.bones[0].t.y = -low;
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_build_is_a_whole_body() {
        for b in [Build::man(), Build::woman(), Build::hero(), Build::slim(), Build::child(), Build::chibi(), Build::heavy()] {
            let m = make(&b);
            assert!(m.rig.as_ref().is_some_and(|r| r.fits(m.bones.len())));
            let (lo, hi) = m.reach(&m.places(&[]));
            assert!(lo.y.abs() < 1e-3 && ((hi.y - lo.y) / b.height - 1.).abs() < 0.03, "{b:?}: {lo:?} {hi:?}");
            assert!((8_000..90_000).contains(&m.triangles()), "{}", m.triangles());
            for p in &m.parts {
                // closed: every edge has its other way about somewhere
                let mut e = std::collections::HashSet::new();
                for t in &p.tri { for k in 0..3 { e.insert((t[k], t[(k + 1) % 3])); } }
                assert!(e.iter().all(|(a, b)| e.contains(&(*b, *a))));
                assert!(p.weights.iter().all(|w| (w.iter().sum::<f32>() - 1.).abs() < 0.05));
                // outside out
                let good = p.tri.iter().filter(|t| { let [a, b, c] = t.map(|i| p.pos[i as usize]); (b - a).cross(c - a).dot(p.nor[t[0] as usize]) >= 0. }).count();
                assert!(good * 100 >= p.tri.len() * 98, "{good} of {}", p.tri.len());
            }
        }
    }
}
