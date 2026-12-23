//! Points, turns and placings in space. Right-handed, up is +Y, a figure looks along +Z.

use serde::{Deserialize, Serialize};
use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "[f32; 3]", into = "[f32; 3]")]
pub struct V3 { pub x: f32, pub y: f32, pub z: f32 }
pub const fn v3(x: f32, y: f32, z: f32) -> V3 { V3 { x, y, z } }
impl From<[f32; 3]> for V3 { fn from(a: [f32; 3]) -> V3 { v3(a[0], a[1], a[2]) } }
impl From<V3> for [f32; 3] { fn from(v: V3) -> [f32; 3] { [v.x, v.y, v.z] } }
impl Add for V3 { type Output = V3; fn add(self, o: V3) -> V3 { v3(self.x + o.x, self.y + o.y, self.z + o.z) } }
impl AddAssign for V3 { fn add_assign(&mut self, o: V3) { *self = *self + o; } }
impl Sub for V3 { type Output = V3; fn sub(self, o: V3) -> V3 { v3(self.x - o.x, self.y - o.y, self.z - o.z) } }
impl Mul<f32> for V3 { type Output = V3; fn mul(self, k: f32) -> V3 { v3(self.x * k, self.y * k, self.z * k) } }
impl Div<f32> for V3 { type Output = V3; fn div(self, k: f32) -> V3 { self * (1. / k) } }
impl Neg for V3 { type Output = V3; fn neg(self) -> V3 { v3(-self.x, -self.y, -self.z) } }
impl V3 {
    pub const ZERO: V3 = v3(0., 0., 0.);
    pub const ONE: V3 = v3(1., 1., 1.);
    pub const X: V3 = v3(1., 0., 0.);
    pub const Y: V3 = v3(0., 1., 0.);
    pub const Z: V3 = v3(0., 0., 1.);
    pub fn dot(self, o: V3) -> f32 { self.x * o.x + self.y * o.y + self.z * o.z }
    pub fn cross(self, o: V3) -> V3 { v3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x) }
    pub fn len(self) -> f32 { self.dot(self).sqrt() }
    pub fn unit(self) -> V3 { let l = self.len(); if l > 1e-12 { self / l } else { V3::ZERO } }
    pub fn mix(self, o: V3, t: f32) -> V3 { self + (o - self) * t }
    pub fn each(self, o: V3) -> V3 { v3(self.x * o.x, self.y * o.y, self.z * o.z) }
    pub fn min(self, o: V3) -> V3 { v3(self.x.min(o.x), self.y.min(o.y), self.z.min(o.z)) }
    pub fn max(self, o: V3) -> V3 { v3(self.x.max(o.x), self.y.max(o.y), self.z.max(o.z)) }
    pub fn finite(self) -> bool { self.x.is_finite() && self.y.is_finite() && self.z.is_finite() }
    /// Some direction square to this one.
    pub fn aside(self) -> V3 { let u = self.unit(); (if u.x.abs() < 0.8 { V3::X } else { V3::Y }).cross(u).unit() }
    /// What of this is square to the unit `n`.
    pub fn off(self, n: V3) -> V3 { self - n * self.dot(n) }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "[f32; 4]", into = "[f32; 4]")]
pub struct Quat { pub x: f32, pub y: f32, pub z: f32, pub w: f32 }
impl From<[f32; 4]> for Quat { fn from(a: [f32; 4]) -> Quat { Quat { x: a[0], y: a[1], z: a[2], w: a[3] }.unit() } }
impl From<Quat> for [f32; 4] { fn from(q: Quat) -> [f32; 4] { [q.x, q.y, q.z, q.w] } }
impl Default for Quat { fn default() -> Quat { Quat::ID } }
/// `a * b`: `b` first, then `a`.
impl Mul for Quat {
    type Output = Quat;
    fn mul(self, o: Quat) -> Quat {
        let (a, b) = (self, o);
        Quat { x: a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y, y: a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x, z: a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w, w: a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z }
    }
}
impl Quat {
    pub const ID: Quat = Quat { x: 0., y: 0., z: 0., w: 1. };
    pub fn v(self) -> V3 { v3(self.x, self.y, self.z) }
    pub fn unit(self) -> Quat { let l = (self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w).sqrt(); if l > 1e-9 && l.is_finite() { Quat { x: self.x / l, y: self.y / l, z: self.z / l, w: self.w / l } } else { Quat::ID } }
    pub fn inv(self) -> Quat { Quat { x: -self.x, y: -self.y, z: -self.z, w: self.w } }
    /// A turn of `a` radians about `axis`, the right hand's way.
    pub fn about(axis: V3, a: f32) -> Quat { let (s, c) = (a / 2.).sin_cos(); let u = axis.unit() * s; Quat { x: u.x, y: u.y, z: u.z, w: c } }
    pub fn turn(self, v: V3) -> V3 { let u = self.v(); let t = u.cross(v) * 2.; v + t * self.w + u.cross(t) }
    /// The shortest turn that brings direction `a` to `b`.
    pub fn between(a: V3, b: V3) -> Quat {
        let (a, b) = (a.unit(), b.unit());
        let d = a.dot(b);
        if d < -0.99999 { return Quat::about(a.aside(), std::f32::consts::PI) }
        let c = a.cross(b);
        Quat { x: c.x, y: c.y, z: c.z, w: 1. + d }.unit()
    }
    pub fn slerp(self, o: Quat, t: f32) -> Quat {
        let mut d = self.x * o.x + self.y * o.y + self.z * o.z + self.w * o.w;
        let o = if d < 0. { d = -d; Quat { x: -o.x, y: -o.y, z: -o.z, w: -o.w } } else { o };
        let (a, b) = if d > 0.9995 { (1. - t, t) } else { let h = d.clamp(-1., 1.).acos(); let s = h.sin(); (((1. - t) * h).sin() / s, (t * h).sin() / s) };
        Quat { x: self.x * a + o.x * b, y: self.y * a + o.y * b, z: self.z * a + o.z * b, w: self.w * a + o.w * b }.unit()
    }
    /// How far it turns, 0–π.
    pub fn angle(self) -> f32 { 2. * self.v().len().atan2(self.w.abs()) }
    /// The part that turns about `axis`, and the rest: `self = swing * twist`.
    pub fn split(self, axis: V3) -> (Quat, Quat) {
        let p = axis * self.v().dot(axis);
        let t = Quat { x: p.x, y: p.y, z: p.z, w: self.w };
        let t = if t.v().len() + t.w.abs() < 1e-6 { Quat::ID } else { t.unit() };
        (self * t.inv(), t)
    }
    /// As degrees about X, then Y, then Z.
    pub fn euler(self) -> V3 {
        let q = self;
        let y = (2. * (q.w * q.y - q.z * q.x)).clamp(-1., 1.).asin();
        v3((2. * (q.w * q.x + q.y * q.z)).atan2(1. - 2. * (q.x * q.x + q.y * q.y)).to_degrees(), y.to_degrees(), (2. * (q.w * q.z + q.x * q.y)).atan2(1. - 2. * (q.y * q.y + q.z * q.z)).to_degrees())
    }
    pub fn from_euler(d: V3) -> Quat { Quat::about(V3::Z, d.z.to_radians()) * Quat::about(V3::Y, d.y.to_radians()) * Quat::about(V3::X, d.x.to_radians()) }
    /// Seen in a mirror across the figure's middle (the YZ plane).
    pub fn mirrored(self) -> Quat { Quat { x: self.x, y: -self.y, z: -self.z, w: self.w } }
}

/// A placing: three axes and where they start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct M4 { pub x: V3, pub y: V3, pub z: V3, pub t: V3 }
impl Default for M4 { fn default() -> M4 { M4::ID } }
/// `a * b`: `b` first, then `a`.
impl Mul for M4 { type Output = M4; fn mul(self, o: M4) -> M4 { M4 { x: self.dir(o.x), y: self.dir(o.y), z: self.dir(o.z), t: self.at(o.t) } } }
impl M4 {
    pub const ID: M4 = M4 { x: V3::X, y: V3::Y, z: V3::Z, t: V3::ZERO };
    pub fn of(t: V3, r: Quat, s: V3) -> M4 { M4 { x: r.turn(V3::X) * s.x, y: r.turn(V3::Y) * s.y, z: r.turn(V3::Z) * s.z, t } }
    /// From sixteen numbers, column after column.
    pub fn cols(m: &[f32]) -> M4 { M4 { x: v3(m[0], m[1], m[2]), y: v3(m[4], m[5], m[6]), z: v3(m[8], m[9], m[10]), t: v3(m[12], m[13], m[14]) } }
    pub fn at(&self, p: V3) -> V3 { self.x * p.x + self.y * p.y + self.z * p.z + self.t }
    pub fn dir(&self, v: V3) -> V3 { self.x * v.x + self.y * v.y + self.z * v.z }
    pub fn det(&self) -> f32 { self.x.cross(self.y).dot(self.z) }
    pub fn inv(&self) -> M4 {
        let d = self.det();
        if d.abs() < 1e-20 { return M4::ID }
        let (a, b, c) = (self.y.cross(self.z) / d, self.z.cross(self.x) / d, self.x.cross(self.y) / d);
        let m = M4 { x: v3(a.x, b.x, c.x), y: v3(a.y, b.y, c.y), z: v3(a.z, b.z, c.z), t: V3::ZERO };
        M4 { t: -m.dir(self.t), ..m }
    }
    /// Its place, turn and size (a mirroring goes into the size's X).
    pub fn parts(&self) -> (V3, Quat, V3) {
        let mut s = v3(self.x.len(), self.y.len(), self.z.len());
        if self.det() < 0. { s.x = -s.x; }
        let safe = |v: V3, k: f32, or: V3| if k.abs() > 1e-12 { v / k } else { or };
        (self.t, turn_of(safe(self.x, s.x, V3::X), safe(self.y, s.y, V3::Y), safe(self.z, s.z, V3::Z)), s)
    }
}
/// The turn that lays the axes on `x`, `y`, `z`.
/// 0 up to `a`, 1 from `b` on, eased in between.
pub fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) }
pub fn turn_of(x: V3, y: V3, z: V3) -> Quat {
    let t = x.x + y.y + z.z;
    (if t > 0. { let s = (t + 1.).sqrt() * 2.; Quat { w: s / 4., x: (y.z - z.y) / s, y: (z.x - x.z) / s, z: (x.y - y.x) / s } }
    else if x.x > y.y && x.x > z.z { let s = (1. + x.x - y.y - z.z).sqrt() * 2.; Quat { w: (y.z - z.y) / s, x: s / 4., y: (y.x + x.y) / s, z: (z.x + x.z) / s } }
    else if y.y > z.z { let s = (1. + y.y - x.x - z.z).sqrt() * 2.; Quat { w: (z.x - x.z) / s, x: (y.x + x.y) / s, y: s / 4., z: (z.y + y.z) / s } }
    else { let s = (1. + z.z - x.x - y.y).sqrt() * 2.; Quat { w: (x.y - y.x) / s, x: (z.x + x.z) / s, y: (z.y + y.z) / s, z: s / 4. } }).unit()
}

#[cfg(test)]
mod tests {
    use super::*;
    pub fn near(a: V3, b: V3) -> bool { (a - b).len() < 1e-4 }
    #[test]
    fn turns_add_up() {
        let q = Quat::about(V3::Z, std::f32::consts::FRAC_PI_2);
        assert!(near(q.turn(V3::X), V3::Y));
        let (a, b) = (Quat::about(v3(1., 2., 3.), 0.7), Quat::about(v3(-1., 0.5, 0.), 1.3));
        let p = v3(0.3, -2., 5.);
        assert!(near((a * b).turn(p), a.turn(b.turn(p))) && near(a.inv().turn(a.turn(p)), p));
        assert!(near(Quat::between(v3(1., 2., 0.), v3(0., 0., -3.)).turn(v3(1., 2., 0.).unit()), -V3::Z));
        assert!(near(Quat::between(V3::X, -V3::X).turn(V3::X), -V3::X));
        let (sw, tw) = (a * b).split(V3::Y);
        assert!(near((sw * tw).turn(p), (a * b).turn(p)) && tw.x.abs() + tw.z.abs() < 1e-5);
        let e = v3(20., -35., 110.);
        assert!(near(Quat::from_euler(e).euler(), e));
        assert!(near(Quat::ID.slerp(q, 0.5).turn(V3::X), v3(0.5f32.sqrt(), 0.5f32.sqrt(), 0.)));
    }
    #[test]
    fn placings_come_apart_and_back() {
        let m = M4::of(v3(1., 2., 3.), Quat::about(v3(1., 1., 0.), 2.), v3(2., 0.5, 1.5));
        let (t, r, s) = m.parts();
        let n = M4::of(t, r, s);
        let p = v3(0.2, 0.4, -0.7);
        assert!(near(m.at(p), n.at(p)) && near(m.inv().at(m.at(p)), p) && near((m * n.inv()).at(p), p));
    }
}
