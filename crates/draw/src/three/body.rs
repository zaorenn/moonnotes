//! A mannequin's body without head and hands: trunk and limbs told by their outlines from the front
//! and from the side, muscles and bones laid on them, and the furrows between.
//!
//! Only the left half is told; the right one is its mirror. Lengths are parts of the whole height.

use super::doll::{Build, Frame, Lump, ball, forearm, lump, neck_of};
use super::math::*;
use super::rig::Role;

/// A piece of a body along an axis: how far its skin is from there outwards, inwards, in front and
/// behind, from one end to the other.
pub struct Limb { a: V3, x: V3, y: V3, z: V3, len: f32, from: f32, to: f32, round: f32, soft: f32, table: Vec<[f32; 4]> }
const STEPS: usize = 72;
/// Smoothly through `v`'s rows, whose first number says where they are.
fn along<const N: usize>(v: &[[f32; N]], t: f32) -> [f32; N] {
    let i = v.windows(2).position(|w| t <= w[1][0]).unwrap_or(v.len() - 2);
    let (b, c) = (&v[i], &v[i + 1]);
    let (a, d) = (if i > 0 { &v[i - 1] } else { b }, v.get(i + 2).unwrap_or(c));
    let w = (c[0] - b[0]).max(1e-6);
    let s = ((t - b[0]) / w).clamp(0., 1.);
    let (s2, s3) = (s * s, s * s * s);
    std::array::from_fn(|k| { let (m0, m1) = ((c[k] - a[k]) / (c[0] - a[0]).max(1e-6) * w, (d[k] - b[k]) / (d[0] - b[0]).max(1e-6) * w); b[k] * (2. * s3 - 3. * s2 + 1.) + m0 * (s3 - 2. * s2 + s) + c[k] * (3. * s2 - 2. * s3) + m1 * (s3 - s2) })
}
impl Limb {
    /// `front` is where its front looks; the rows of `v`: how far along (0–1), out, in, front, back.
    pub fn new(a: V3, b: V3, front: V3, v: &[[f32; 5]], by: f32, soft: f32) -> Limb {
        let y = (b - a).unit();
        let z = front.off(y).unit();
        let x = y.cross(z).unit();
        let x = if x.dot(V3::X) < 0. { -x } else { x };
        let (from, to) = (v[0][0], v[v.len() - 1][0]);
        let table = (0..=STEPS).map(|i| { let r = along(v, from + (to - from) * i as f32 / STEPS as f32); [r[1] * by, r[2] * by, r[3] * by, r[4] * by] }).collect();
        Limb { a, x, y, z, len: (b - a).len(), from, to, round: 2., soft, table }
    }
    pub fn far(&self, p: V3) -> f32 {
        let q = p - self.a;
        let h = q.dot(self.y) / self.len;
        let t = h.clamp(self.from, self.to);
        let i = (t - self.from) / (self.to - self.from) * STEPS as f32;
        let k = (i as usize).min(STEPS - 1);
        let (f, a, b) = (i - k as f32, &self.table[k], &self.table[k + 1]);
        let r = |n: usize| (a[n] + (b[n] - a[n]) * f).max(1e-4);
        let (x, z) = (q.dot(self.x), q.dot(self.z));
        let (rx, rz) = (r((x < 0.) as usize), r(2 + (z < 0.) as usize));
        let (u, w) = ((x / rx).abs(), (z / rz).abs());
        let k = if self.round == 2. { (u * u + w * w).sqrt() } else { (u.powf(self.round) + w.powf(self.round)).powf(1. / self.round) };
        let least = rx.min(rz);
        let over = (h - t) * self.len / least;
        ((k * k + over * over).sqrt() - 1.) * least
    }
}

pub struct Body { limbs: Vec<Limb>, lumps: Vec<Lump>, h: f32, leg: f32, trunk: f32, muscle: f32, woman: f32, lean: f32, drawn: f32, sh: V3 }
impl Body {
    pub fn new(b: &Build, f: &Frame) -> Body {
        use Role as R;
        let (h, w, m) = (f.h, b.woman, b.muscle);
        let mix = |a: f32, c: f32| a + (c - a) * w;
        let fat = b.weight.max(0.);
        let full = 1. + b.weight * 0.12;
        let thin = full.sqrt();
        let g = |r: R| f.get(r);
        let (hip, knee, foot, toes, shoulder, elbow) = (g(R::UPPER_LEG), g(R::LOWER_LEG), g(R::FOOT), g(R::TOES), g(R::UPPER_ARM), g(R::LOWER_ARM));
        let (leg, trunk) = f.trunk;
        let y = |t: f32| leg + trunk * t;
        // ---- the trunk: half its width, its front and its back at each height
        const MAN: [[f32; 4]; 13] = [[-0.20, 0.020, 0.012, 0.022], [-0.11, 0.060, 0.038, 0.044], [-0.02, 0.0820, 0.046, 0.054], [0.08, 0.0850, 0.051, 0.052], [0.18, 0.0820, 0.053, 0.046], [0.28, 0.0765, 0.0520, 0.041], [0.38, 0.0750, 0.0510, 0.040], [0.48, 0.0790, 0.054, 0.046], [0.60, 0.0890, 0.061, 0.056], [0.72, 0.0965, 0.063, 0.064], [0.82, 0.0890, 0.048, 0.062], [0.90, 0.0600, 0.026, 0.050], [0.98, 0.0340, 0.012, 0.038]];
        const WOMAN: [[f32; 4]; 13] = [[-0.20, 0.018, 0.010, 0.022], [-0.11, 0.060, 0.034, 0.044], [-0.02, 0.0890, 0.045, 0.055], [0.08, 0.0905, 0.051, 0.054], [0.18, 0.0820, 0.052, 0.045], [0.28, 0.0690, 0.0490, 0.037], [0.38, 0.0605, 0.0450, 0.033], [0.48, 0.0630, 0.046, 0.037], [0.60, 0.0715, 0.050, 0.047], [0.72, 0.0755, 0.050, 0.055], [0.82, 0.0680, 0.037, 0.054], [0.90, 0.0470, 0.021, 0.045], [0.98, 0.0270, 0.010, 0.034]];
        let rows: Vec<[f32; 5]> = MAN.iter().zip(&WOMAN).map(|(a, c)| {
            let r: [f32; 4] = std::array::from_fn(|k| mix(a[k], c[k]));
            let t = r[0];
            let low = smooth(0.30, 0.10, t);
            let high = smooth(0.42, 0.62, t);
            let mid = 1. - low - high;
            let k = (low * b.hips + mid * b.waist + high * b.chest) * full;
            let belly = fat * 0.045 * (-((t - 0.20) / 0.20).powi(2)).exp();
            let deep = k.sqrt() * full.sqrt();
            [t, r[1] * k * (1. + fat * 0.10 * mid), r[1] * k * (1. + fat * 0.10 * mid), r[2] * deep + belly, r[3] * deep]
        }).collect();
        let mut chest = Limb::new(v3(0., y(0.), 0.), v3(0., y(1.), 0.), V3::Z, &rows, h, 0.);
        chest.round = 2.35;
        let mut limbs = vec![chest];
        // ---- the leg
        let by = h * thin * (1. + 0.05 * m);
        let hi = b.hips.sqrt();
        let thigh = |v: [f32; 5]| [v[0], v[1] * hi, v[2] * hi, v[3], v[4]];
        let t: Vec<[f32; 5]> = [[-0.10, mix(0.040, 0.043), 0.038, 0.040, 0.044], [0.02, mix(0.0455, 0.0480), 0.0440, mix(0.0500, 0.0490), 0.0500], [0.15, mix(0.0475, 0.0500), 0.0440, mix(0.0525, 0.0520), 0.0500], [0.32, mix(0.0455, 0.0465), 0.0420, mix(0.0515, 0.0500), 0.0455], [0.55, mix(0.0385, 0.0380), 0.0365, mix(0.0450, 0.0420), 0.0380], [0.78, mix(0.0315, 0.0300), 0.0320, mix(0.0355, 0.0330), 0.0305], [0.92, mix(0.0285, 0.0268), 0.0290, mix(0.0310, 0.0290), 0.0270], [1.02, mix(0.0275, 0.0260), 0.0270, mix(0.0300, 0.0285), 0.0255]].into_iter().map(thigh).collect();
        limbs.push(Limb::new(hip, knee, V3::Z, &t, by, 0.022 * h));
        let calf = 1. + 0.10 * m;
        let t: Vec<[f32; 5]> = vec![[-0.02, mix(0.0270, 0.0255), 0.0265, mix(0.0290, 0.0275), 0.0260], [0.08, mix(0.0262, 0.0245), 0.0265, mix(0.0265, 0.0250), 0.0285 * calf], [0.24, mix(0.0275, 0.0255) * calf, 0.0290 * calf, mix(0.0250, 0.0235), mix(0.0365, 0.0340) * calf], [0.42, mix(0.0250, 0.0228) * calf, 0.0262 * calf, mix(0.0232, 0.0215), mix(0.0325, 0.0300) * calf], [0.62, mix(0.0195, 0.0175), 0.0195, mix(0.0205, 0.0188), mix(0.0235, 0.0212)], [0.82, mix(0.0160, 0.0140), 0.0158, mix(0.0185, 0.0168), 0.0170], [0.95, mix(0.0165, 0.0145), 0.0168, mix(0.0195, 0.0180), 0.0168], [1.04, 0.0160, 0.0165, 0.0200, 0.0180]];
        limbs.push(Limb::new(knee, foot, V3::Z, &t, by, 0.012 * h));
        // ---- the arm
        let by = h * thin * (1. + 0.16 * m);
        let t: Vec<[f32; 5]> = [[-0.04, 0.0230, 0.0230, 0.0262, 0.0265], [0.14, 0.0245, 0.0240, 0.0278, 0.0272], [0.36, 0.0225, 0.0222, 0.0262, 0.0252], [0.60, 0.0205, 0.0205, 0.0240, 0.0230], [0.82, 0.0182, 0.0180, 0.0195, 0.0196], [1.00, 0.0168, 0.0168, 0.0178, 0.0188]].into_iter().map(|v: [f32; 5]| [v[0], v[1] * mix(1.10, 0.92), v[2] * mix(1.10, 0.92), v[3] * mix(1.10, 0.92), v[4] * mix(1.10, 0.92)]).collect();
        limbs.push(Limb::new(shoulder, elbow, V3::Z, &t, by, 0.022 * h));
        limbs.push(forearm(b, f));

        // ---- what lies on them
        let neck = g(R::NECK);
        let mut v = vec![];
        let (na, nb, ra, rb) = neck_of(b, f);
        v.push(lump(na, nb, ra, rb, V3::X, 1., 1.05, 0.030 * h));
        // the shoulder's top from the neck out, before and behind
        let bulk = 1. + 0.40 * m;
        v.push(lump(neck + v3(0.006 * h, 0.020 * h, -0.012 * h), shoulder + v3(-0.020 * h, 0.012 * h, -0.004 * h), 0.0120 * h * bulk, mix(0.0165, 0.0145) * h, V3::Z, 1.2, 1., 0.032 * h));
        v.push(lump(v3(0.012 * h, y(0.80), -0.040 * h), shoulder + v3(-0.012 * h, 0.002 * h, -0.010 * h), 0.022 * h, mix(0.0250, 0.0210) * h * thin, V3::Y, 1.2, 1., 0.035 * h));
        // chest
        let ch = b.chest * full;
        {
            let man = 1. - w;
            let r = (0.0165 + 0.0085 * m) * h * ch;
            v.push(lump(v3(0.026 * h * ch, y(0.655), (0.0400 + 0.004 * m) * h * ch), shoulder + v3(-0.020 * h, -0.016 * h, 0.012 * h), r * (1. - 0.25 * w), (0.015 + 0.006 * m) * h, V3::Y, 1.55, 0.90, (0.020 - 0.008 * m * man) * h));
            if man > 0.3 { v.push(lump(v3(0.022 * h * ch, y(0.735), 0.034 * h * ch), shoulder + v3(-0.020 * h, 0.002 * h, 0.012 * h), r * 0.9 * man, 0.014 * h, V3::Y, 1.4, 0.9, 0.016 * h)); }
        }
        if w > 0.45 {
            let r = 0.0315 * smooth(0.40, 1., w) * h * ch * (1. + fat * 0.25) * 0.86;
            let (x, z) = (0.0365 * h * ch, 0.040 * h * ch);
            v.push(lump(v3(x * 0.98, y(0.735), z - 0.010 * h), v3(x * 1.06, y(0.615), z + 0.006 * h), r * 0.55, r, V3::X, 1.04, 0.98, 0.016 * h));
        }
        // the back's side down from the arm, the shoulder blade
        v.push(lump(v3(0.056 * h * ch, y(0.50), -0.022 * h), v3(shoulder.x * 0.84, y(0.735), -0.022 * h), 0.017 * h, (0.021 + 0.012 * m) * h, V3::Z, 1., 1., 0.034 * h));
        v.push(lump(v3(0.030 * h * ch, y(0.64), -0.046 * h * ch), v3(0.052 * h * ch, y(0.775), -0.044 * h * ch), 0.013 * h, 0.016 * h, V3::X, 1.2, 0.8, 0.016 * h));
        // the arm's cap and its muscles
        let dir = (elbow - shoulder).unit();
        let arm = thin * mix(1.06, 0.90);
        let cap = 0.0268 * h * arm * (1. + 0.24 * m);
        v.push(lump(shoulder + v3(0.002 * h, 0.004 * h, -0.001 * h), shoulder + dir * (0.052 * h) + v3(0.004 * h, 0.003 * h, 0.), cap, cap * 0.62, V3::Z, 1.08, 1., 0.016 * h));
        if m > 0.1 {
            v.push(lump(shoulder.mix(elbow, 0.40) + V3::Z * (0.010 * h), shoulder.mix(elbow, 0.74) + V3::Z * (0.008 * h), (0.0150 + 0.0085 * m) * h * arm, (0.013 + 0.004 * m) * h * arm, V3::Z, 1., 0.95, 0.010 * h));
            v.push(lump(shoulder.mix(elbow, 0.30) - V3::Z * (0.011 * h), shoulder.mix(elbow, 0.62) - V3::Z * (0.008 * h), (0.0150 + 0.0070 * m) * h * arm, 0.013 * h * arm, V3::Z, 1., 0.95, 0.010 * h));
        }
        // seat, the thigh's front and outside, kneecap
        let seat = mix(0.0405, 0.0450) * h * b.hips * full;
        v.push(Lump { ..lump(v3(0.0400 * h * hi, y(0.03), -0.026 * h * hi), v3(0.0430 * h * hi, y(-0.085), -0.030 * h * hi), seat * 0.82, seat, V3::X, 1.02, 0.92, 0.016 * h) });
        if m > 0.1 {
            v.push(lump(hip.mix(knee, 0.34) + v3(0.010 * h, 0., 0.020 * h), hip.mix(knee, 0.80) + v3(0.008 * h, 0., 0.010 * h), (0.024 + 0.010 * m) * h * thin, 0.0170 * h * thin, V3::X, 1., 1., 0.014 * h));
            v.push(lump(hip.mix(knee, 0.52) + v3(-0.012 * h, 0., 0.014 * h), hip.mix(knee, 0.90) + v3(-0.010 * h, 0., 0.008 * h), (0.019 + 0.008 * m) * h * thin, 0.0165 * h * thin, V3::X, 1., 1., 0.012 * h));
        }
        v.push(ball(knee + v3(0., 0.003 * h, 0.0125 * h), v3(0.0158, 0.0195, 0.0165) * (h * thin), 0.010 * h));
        // collar bones
        let bone = mix(0.0062, 0.0056) * h;
        v.push(lump(v3(0.010 * h, y(0.842), 0.026 * h), v3(shoulder.x * 0.46, y(0.850), 0.026 * h), bone, bone * 0.95, V3::Y, 1., 1., 0.009 * h));
        v.push(lump(v3(shoulder.x * 0.46, y(0.850), 0.026 * h), shoulder + v3(-0.010 * h, 0.021 * h, 0.006 * h), bone * 0.95, bone, V3::Y, 1., 1., 0.009 * h));
        // the foot: ankle, heel, instep, ball, toes
        let s = h * b.feet;
        let fwd = (toes - foot).off(V3::Y).unit();
        let low = |z: f32, y: f32| v3(foot.x, 0., foot.z) + fwd * (z * s) + V3::Y * (y * s);
        let a = mix(1., 0.90) * thin;
        v.push(ball(foot + v3(0., 0.003 * h, 0.001 * h), v3(0.0205 * a, 0.018, 0.0195 * a) * h, 0.010 * h));
        v.push(ball(low(-0.018, 0.019), v3(0.0172 * a, 0.0195, 0.0205) * s, 0.016 * s));
        v.push(lump(low(0.004, 0.032), low(0.062, 0.0140), 0.0190 * s * a, 0.0120 * s, V3::X, 1.15, 1., 0.022 * s));
        v.push(lump(low(-0.008, 0.012), low(0.070, 0.0115), 0.0125 * s, 0.0118 * s, V3::X, 1.62 * a, 1., 0.012 * s));
        v.push(lump(low(0.070, 0.0105), low(0.106, 0.0082), 0.0108 * s, 0.0080 * s, V3::X, 2.25 * a, 1., 0.012 * s));
        Body { limbs, lumps: v, h, leg, trunk, muscle: m, woman: w, lean: (1. - fat).max(0.) * (1. - b.weight.min(0.) * 0.4), drawn: 0.55, sh: shoulder }
    }

    /// Small furrows and rises, outward.
    fn relief(&self, p: V3) -> f32 {
        let h = self.h;
        let (x, t) = (p.x / h, (p.y - self.leg) / self.trunk);
        if !(-0.16..0.95).contains(&t) || x > 0.12 { return 0. }
        let v = |d: f32, w: f32| (-(d / w).powi(2)).exp();
        let within = |a: f32, b: f32, e: f32| smooth(a - e, a + e, t) * smooth(b + e, b - e, t);
        let mut z = 0.;
        // seen from the side: where the arm hangs there are none
        let body = smooth(self.sh.x / h * 0.95, self.sh.x / h * 0.72, x);
        if p.z > 0. {
            let k = smooth(0.004, 0.022, p.z / h) * body;
            let m = self.muscle;
            // down the middle, along the ribs' arch, at the navel, the groins' lines
            z -= k * 0.0020 * (0.6 + 0.7 * m) * v(x, 0.0060) * within(0.27, 0.80, 0.03);
            let arch = 0.565 - 3.1 * x.powf(1.25);
            z += k * 0.0015 * (v(t - arch - 0.035, 0.036) - v(t - arch + 0.035, 0.040)) * smooth(0.066, 0.030, x) * (0.5 + 0.7 * m);
            z -= k * 0.0042 * v(x, 0.0050) * v(t - 0.235, 0.014);
            let groin = -0.105 + 2.45 * x;
            z -= k * 0.0012 * (0.7 + 0.5 * m) * v((t - groin) * 0.32, 0.0075) * smooth(0.090, 0.066, x) * smooth(0.010, 0.026, x);
            // the belly's muscles
            if m > 0.25 {
                let s = k * (m - 0.25) * 1.33 * (1. - 0.45 * self.woman);
                for a in [0.315, 0.405, 0.490] { z -= s * 0.0022 * v(t - a + 0.4 * x, 0.012) * smooth(0.036, 0.026, x) * smooth(0.002, 0.008, x); }
                z -= s * 0.0026 * v(x - 0.034 - 0.02 * (t - 0.3), 0.0065) * within(0.16, 0.50, 0.05);
                z += s * 0.0016 * within(0.18, 0.52, 0.04) * smooth(0.032, 0.022, x) * smooth(0.002, 0.010, x);
            }
            // the pit of the neck
            z -= k * 0.0040 * v(x, 0.0085) * v(t - 0.862, 0.030);
        } else {
            let k = smooth(0.004, 0.020, -p.z / h) * body;
            z -= k * 0.0042 * v(x, 0.0085) * within(0.10, 0.82, 0.05);
            z += k * 0.0020 * v(x - 0.020, 0.011) * within(0.12, 0.56, 0.06);
            z -= k * 0.0026 * v(x - 0.021, 0.008) * v(t - 0.095, 0.030);
        }
        z * h * self.drawn * self.lean
    }
    /// How far a point is out of the skin.
    pub fn far(&self, p: V3) -> f32 {
        let p = v3(p.x.abs(), p.y, p.z);
        let mut d = f32::MAX;
        let mut join = |e: f32, k: f32| if k <= 0. || d == f32::MAX { d = d.min(e); } else { let h = (k - (d - e).abs()).max(0.) / k; d = d.min(e) - h * h * k / 4.; };
        for l in &self.limbs { join(l.far(p), l.soft); }
        for l in &self.lumps { join(l.far(p), l.soft); }
        if d.abs() < 0.03 * self.h { d - self.relief(p) } else { d }
    }
}
