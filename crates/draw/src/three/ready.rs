//! Ready poses and hands. A pose is told as one would to a model ("left hand to the hip, weight on
//! the right leg") and worked out on the body at hand, so it fits a giant and a chibi alike.

use super::math::*;
use super::pose::{Body, Pose};
use super::rig::Role;

macro_rules! kinds { ($n:ident, $all:ident, $($k:ident),*) => { #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] pub enum $n { $($k),* } pub const $all: &[$n] = &[$($n::$k),*]; } }
kinds!(Ready, READY, Stand, Weight, Hips, Crossed, Think, Wave, Point, Cheer, Walk, Run, Jump, Sit, SitFloor, Lotus, Kneel, OneKnee, Crouch, Lie, Guard, Punch, Kick, Sword, Dance, Fly, Back, TPose, APose);
kinds!(Hand, HANDS, Relaxed, Open, Fist, Point, Peace, ThumbUp, Ok, Grip, Claw);

/// How far each finger is curled in a hand, and how far they are spread.
pub fn hand(h: Hand) -> ([f32; 5], f32) {
    match h {
        Hand::Relaxed => ([0.18, 0.24, 0.30, 0.36, 0.42], 0.25), Hand::Open => ([0., 0.02, 0., 0.02, 0.04], 0.8), Hand::Fist => ([0.92, 1., 1., 1., 1.], 0.), Hand::Point => ([0.85, 0., 0.92, 0.95, 0.95], 0.1),
        Hand::Peace => ([0.95, 0., 0., 0.95, 0.95], 1.4), Hand::ThumbUp => ([-0.25, 1., 1., 1., 1.], 0.), Hand::Ok => ([0.62, 0.56, 0.12, 0.06, 0.02], 0.9), Hand::Grip => ([0.70, 0.74, 0.78, 0.82, 0.86], 0.1), Hand::Claw => ([0.30, 0.46, 0.44, 0.46, 0.50], 0.9),
    }
}

struct Maker<'a> { b: Body<'a>, p: Pose, /// Hip to ankle, shoulder to wrist.
    leg: f32, arm: f32, ankle: f32, hip: V3 }
impl Maker<'_> {
    fn bone(&self, r: Role) -> Option<usize> { self.b.model.rig.as_ref()?.get(r) }
    fn at(&self, r: Role) -> V3 { self.bone(r).map_or(V3::ZERO, |b| self.b.posed(&self.p).places[b].t) }
    fn turned(&self, r: Role) -> Quat { self.bone(r).map_or(Quat::ID, |b| self.b.posed(&self.p).turned[b]) }
    fn set(&mut self, r: Role, e: V3) { if let Some(b) = self.bone(r) { self.p.turns[b] = Quat::from_euler(e); } }
    /// The hips: lowered by `y` legs, moved, turned (forward, to its left, leaning to its right).
    fn hips(&mut self, shift: V3, turn: V3) { self.p.shift = shift * self.leg; self.set(Role::HIPS, turn); }
    /// The back bent forward, turned to its left, leaning to its right, in all.
    fn back(&mut self, e: V3) { let v: Vec<Role> = [Role::SPINE, Role::CHEST, Role::UPPER_CHEST].into_iter().filter(|r| self.bone(*r).is_some()).collect(); for r in &v { self.set(*r, e / v.len() as f32); } }
    fn head(&mut self, e: V3) { let n = self.bone(Role::NECK).is_some(); if n { self.set(Role::NECK, e * 0.4); } self.set(Role::HEAD, e * if n { 0.6 } else { 1. }); }
    /// The hand to a place counted in arm lengths from its shoulder, out / up / forward as the chest is turned; the elbow toward `pole`.
    fn hand(&mut self, right: bool, v: V3, pole: V3) {
        let s = if right { -1. } else { 1. };
        let chest = [Role::UPPER_CHEST, Role::CHEST, Role::SPINE, Role::HIPS].into_iter().find(|r| self.bone(*r).is_some()).map_or(Quat::ID, |r| self.turned(r));
        let from = self.at(Role::UPPER_ARM.sided(right));
        let to = from + chest.turn(v3(v.x * s, v.y, v.z)) * self.arm;
        self.hand_at(right, to, chest.turn(v3(pole.x * s, pole.y, pole.z)));
    }
    fn hand_at(&mut self, right: bool, to: V3, pole: V3) { self.b.shrug(&mut self.p, right, to); let from = self.at(Role::UPPER_ARM.sided(right)); self.b.reach(&mut self.p, Role::HAND.sided(right), to, false, Some((from + to) / 2. + pole)); }
    /// The hand itself: bent toward its palm, toward its thumb, and turned about the forearm (palm up is +90 from down).
    fn wrist(&mut self, right: bool, e: V3) { let q = Quat::about(V3::X, e.z.to_radians()) * Quat::about(V3::Y, -e.y.to_radians()) * Quat::about(V3::Z, -e.x.to_radians()); if let Some(b) = self.bone(Role::HAND.sided(right)) { self.p.turns[b] = if right { q.mirrored() } else { q }; } }
    /// The forearm turned about itself, the hand with it.
    fn twist(&mut self, right: bool, d: f32) { if let Some(b) = self.bone(Role::LOWER_ARM.sided(right)) { let q = Quat::about(V3::X, d.to_radians()); self.p.turns[b] = self.p.turns[b] * if right { q.mirrored() } else { q }; } }
    fn fingers(&mut self, right: bool, h: Hand) { let (c, s) = hand(h); self.b.fingers(&mut self.p, right, c, s); }
    /// The ankle to a place on the ground: out from the middle, forward, how high its sole is, in legs; the foot turned out and tipped (toes down).
    fn foot(&mut self, right: bool, x: f32, z: f32, lift: f32, out: f32, tip: f32) {
        let s = if right { -1. } else { 1. };
        self.foot_at(right, v3(self.hip.x + x * s * self.leg, self.ankle + lift * self.leg, self.hip.z + z * self.leg), v3(0.12 * s, 0.9, 1.), V3::ZERO);
        self.sole(right, out, tip);
    }
    fn foot_at(&mut self, right: bool, to: V3, pole: V3, _: V3) { let from = self.at(Role::UPPER_LEG.sided(right)); self.b.reach(&mut self.p, Role::FOOT.sided(right), to, false, Some((from + to) / 2. + pole)); }
    fn sole(&mut self, right: bool, out: f32, tip: f32) {
        let s = if right { -1. } else { 1. };
        let want = Quat::about(V3::Y, (out * s).to_radians()) * Quat::about(V3::X, tip.to_radians());
        if let Some(b) = self.bone(Role::FOOT.sided(right)) { let up = self.turned(Role::LOWER_LEG.sided(right)); self.p.turns[b] = super::pose::limit(Role::FOOT.sided(right), (up.inv() * want).unit()); }
    }
    fn toes(&mut self, right: bool, up: f32) { self.set(Role::TOES.sided(right), v3(-up, 0., 0.)); }
}

pub fn pose(b: &Body, kind: Ready) -> Pose {
    let mut m = Maker { b: Body { model: b.model, stance: b.stance }, p: Pose { turns: vec![Quat::ID; b.model.bones.len()], shift: V3::ZERO }, leg: 1., arm: 1., ankle: 0., hip: V3::ZERO };
    if b.model.rig.is_none() { return m.p }
    let (hip, knee, foot) = (m.at(Role::UPPER_LEG), m.at(Role::LOWER_LEG), m.at(Role::FOOT));
    (m.leg, m.ankle) = ((hip - knee).len() + (knee - foot).len(), foot.y);
    m.arm = (m.at(Role::UPPER_ARM) - m.at(Role::LOWER_ARM)).len() + (m.at(Role::LOWER_ARM) - m.at(Role::HAND)).len();
    m.hip = m.at(Role::HIPS);
    let (l, r) = (false, true);
    let n = v3;
    let down = n(0.3, 0., -1.);
    for s in [l, r] { m.fingers(s, Hand::Relaxed); }
    let easy = |m: &mut Maker, s: bool| { m.hand(s, n(0.20, -0.955, 0.06), n(0.4, 0., -1.)); m.wrist(s, n(6., 0., 0.)); };
    let mut ground = true;
    match kind {
        Ready::TPose => { for s in [l, r] { m.fingers(s, Hand::Open); } ground = false; }
        Ready::APose => { for s in [l, r] { m.hand(s, n(0.70, -0.71, 0.), n(0.2, 0., -1.)); m.fingers(s, Hand::Open); m.foot(s, 0.11, 0., 0., 4., 0.); } }
        Ready::Stand => { m.hips(n(0., -0.004, 0.), V3::ZERO); m.head(n(2., 0., 0.)); for s in [l, r] { m.foot(s, 0.10, 0., 0., 9., 0.); easy(&mut m, s); } }
        Ready::Weight => {
            // the weight on its right leg: that hip up, the shoulders the other way
            m.hips(n(-0.075, -0.012, 0.), n(0., 8., 6.5)); m.back(n(1., -8., -11.)); m.head(n(3., -10., 5.));
            m.foot(r, 0.055, -0.01, 0., 8., 0.); m.foot(l, 0.20, 0.10, 0., 24., 0.);
            easy(&mut m, l); m.hand(r, n(0.17, -0.94, 0.08), down); m.wrist(r, n(8., 0., 0.));
        }
        Ready::Hips => {
            m.hips(n(0., -0.008, 0.), n(0., 0., 2.5)); m.back(n(-3., 0., -3.)); m.head(n(-2., 8., 0.));
            for s in [l, r] {
                m.foot(s, 0.17, 0., 0., 14., 0.);
                let x = if s { -1. } else { 1. };
                let w = m.at(Role::HIPS) + n(x * 0.245 * m.leg, 0.135 * m.leg, -0.015 * m.leg);
                m.hand_at(s, w, n(x, 0., -0.45)); m.twist(s, 30.); m.wrist(s, n(-38., 0., 0.)); m.fingers(s, Hand::Relaxed);
            }
        }
        Ready::Crossed => {
            m.hips(n(0., -0.01, 0.), V3::ZERO); m.back(n(-3., 0., 0.)); m.head(n(4., 0., 3.));
            for s in [l, r] { m.foot(s, 0.13, 0., 0., 12., 0.); }
            m.hand(l, n(-0.40, -0.44, 0.40), n(0.75, -0.8, 0.)); m.wrist(l, n(8., 0., 0.)); m.fingers(l, Hand::Relaxed);
            m.hand(r, n(-0.44, -0.36, 0.30), n(0.75, -0.8, 0.)); m.wrist(r, n(12., 0., 0.)); m.fingers(r, Hand::Relaxed);
        }
        Ready::Think => {
            m.hips(n(-0.05, -0.012, 0.), n(0., 6., 5.)); m.back(n(6., -4., -6.)); m.head(n(12., -10., 5.));
            m.foot(r, 0.07, 0., 0., 8., 0.); m.foot(l, 0.18, 0.08, 0., 20., 0.);
            let chin = m.at(Role::HEAD) + m.turned(Role::HEAD).turn(n(-0.02, -0.02, 0.145)) * m.leg;
            m.hand_at(r, chin + n(-0.05, -0.115, 0.01) * m.leg, n(-0.35, -1., 0.15)); m.fingers(r, Hand::Relaxed); m.wrist(r, n(18., 0., 0.));
            let elbow = m.at(Role::LOWER_ARM.right());
            m.hand_at(l, elbow + n(0.03, -0.035, 0.03) * m.leg, n(0.8, -0.7, -0.1)); m.twist(l, 40.);
        }
        Ready::Wave => {
            m.hips(n(-0.03, -0.006, 0.), n(0., 5., 3.)); m.back(n(-2., 0., -5.)); m.head(n(-3., -8., -6.));
            m.foot(r, 0.07, 0., 0., 8., 0.); m.foot(l, 0.17, 0.05, 0., 18., 0.);
            easy(&mut m, l);
            m.hand(r, n(0.42, 0.52, 0.20), n(0.85, -0.7, -0.2)); m.fingers(r, Hand::Open); m.twist(r, -62.); m.wrist(r, n(-8., 10., 0.));
        }
        Ready::Point => {
            m.hips(n(0., -0.03, 0.05), n(3., 14., 0.)); m.back(n(4., 12., 0.)); m.head(n(0., -26., 0.));
            m.foot(r, 0.12, 0.26, 0., 6., 0.); m.foot(l, 0.12, -0.20, 0., 32., 0.);
            let s = m.at(Role::UPPER_ARM.right()); m.hand_at(r, s + n(-0.12, 0.10, 0.97) * m.arm, n(-0.8, -0.6, 0.)); m.fingers(r, Hand::Point); m.twist(r, 10.);
            easy(&mut m, l);
        }
        Ready::Cheer => {
            m.hips(n(0., -0.004, 0.02), n(-3., 0., 0.)); m.back(n(-12., 0., 0.)); m.head(n(-20., 0., 0.));
            for s in [l, r] { m.foot(s, 0.17, 0., 0., 14., 0.); m.hand(s, n(0.42, 0.86, 0.05), n(1., 0., -0.4)); m.fingers(s, Hand::Fist); m.twist(s, -25.); }
        }
        Ready::Walk => {
            m.hips(n(0., -0.035, 0.), n(3., -7., 1.)); m.back(n(2., 14., -1.)); m.head(n(0., -6., 0.));
            m.foot(l, 0.035, 0.34, 0.012, 5., -14.); m.toes(l, 8.);
            m.foot(r, 0.035, -0.36, 0.115, 6., 42.); m.toes(r, 34.);
            m.hand(r, n(0.12, -0.80, 0.42), n(0.35, 0., -1.)); m.hand(l, n(0.18, -0.85, -0.36), n(0.4, 0., -1.));
        }
        Ready::Run => {
            m.hips(n(0., -0.055, 0.06), n(14., -12., 0.)); m.back(n(8., 24., 0.)); m.head(n(-14., -10., 0.));
            m.foot(l, 0.03, 0.40, 0.34, 2., 8.);
            m.foot(r, 0.03, -0.66, 0.36, 2., 78.); m.toes(r, 14.);
            m.hand(r, n(-0.02, -0.18, 0.62), n(0.5, -1., -0.6)); m.hand(l, n(0.22, -0.46, -0.24), n(0.35, 0.1, -1.));
            for s in [l, r] { m.fingers(s, Hand::Fist); }
            ground = false;
            m.p.shift.y += 0.02 * m.leg;
        }
        Ready::Jump => {
            m.hips(n(0., 0.42, 0.), n(4., 8., 0.)); m.back(n(-10., 4., 0.)); m.head(n(-12., 0., 0.));
            let h = m.hip.y / m.leg;
            m.foot(l, 0.10, 0.10, 0.42 - 0.92 * h + 0.58, 4., 48.); m.foot(r, 0.08, -0.40, 0.42 + 0.34, 4., 74.);
            m.hand(l, n(0.55, 0.78, 0.12), n(1., 0., -0.5)); m.hand(r, n(0.72, 0.52, -0.12), n(1., -0.2, -0.6));
            for s in [l, r] { m.fingers(s, Hand::Open); }
            ground = false;
        }
        Ready::Sit => {
            // on a chair's height
            let seat = m.ankle + m.leg * 0.50;
            m.hips(n(0., 0., 0.), n(-4., 0., 0.)); m.p.shift.y = seat + 0.075 * m.leg - m.hip.y; m.back(n(8., 0., 0.)); m.head(n(2., 0., 0.));
            for s in [l, r] { m.foot(s, 0.13, 0.50, 0., 8., 0.); let k = m.at(Role::LOWER_LEG.sided(s)); let x = if s { -1. } else { 1. }; m.hand_at(s, k + n(0., 0.085, -0.17) * m.leg, n(x * 0.5, -0.2, -1.)); m.wrist(s, n(20., 0., 0.)); m.twist(s, 20.); }
            ground = false;
        }
        Ready::SitFloor => {
            m.hips(V3::ZERO, n(-24., 0., 0.)); m.p.shift.y = 0.115 * m.leg - m.hip.y + 0.02 * m.leg; m.back(n(20., 0., 0.)); m.head(n(8., 8., 0.));
            m.foot(l, 0.12, 0.60, 0., 8., 0.); m.foot(r, 0.13, 0.92, 0.0, 14., -62.);
            m.hand_at(l, m.at(Role::LOWER_LEG) + n(-0.02, 0.06, 0.06) * m.leg, n(1., 0.1, -0.4)); m.wrist(l, n(40., 0., 0.));
            let w = m.at(Role::UPPER_ARM.right()); m.hand_at(r, n(w.x - 0.18 * m.leg, 0.055 * m.leg, w.z - 0.30 * m.leg), n(-0.3, 0.2, -1.)); m.wrist(r, n(-70., 0., 0.)); m.twist(r, 80.); m.fingers(r, Hand::Open);
        }
        Ready::Lotus => {
            m.hips(V3::ZERO, n(-6., 0., 0.)); m.p.shift.y = 0.155 * m.leg - m.hip.y; m.back(n(4., 0., 0.)); m.head(n(4., 0., 0.));
            for s in [l, r] {
                let x = if s { -1. } else { 1. };
                let to = n(-x * 0.12 * m.leg, if s { 0.075 } else { 0.05 } * m.leg, m.hip.z + if s { 0.34 } else { 0.24 } * m.leg);
                m.foot_at(s, to, n(x * 2.4, 0.95, 0.6), V3::ZERO); m.sole(s, -60., 48.);
                let k = m.at(Role::LOWER_LEG.sided(s)); m.hand_at(s, k + n(-x * 0.03, 0.075, -0.09) * m.leg, n(x * 0.7, -0.3, -0.7)); m.twist(s, 118.); m.fingers(s, Hand::Ok);
            }
        }
        Ready::Kneel => {
            m.hips(V3::ZERO, n(-3., 0., 0.)); m.p.shift.y = 0.30 * m.leg - m.hip.y; m.back(n(5., 0., 0.)); m.head(n(6., 0., 0.));
            for s in [l, r] {
                let x = if s { -1. } else { 1. };
                m.foot_at(s, n(x * 0.075 * m.leg, 0.05 * m.leg, m.hip.z - 0.12 * m.leg), n(x * 0.3, -0.4, 1.4), V3::ZERO); m.sole(s, -8., 150.);
                let k = m.at(Role::LOWER_LEG.sided(s)); m.hand_at(s, k + n(-x * 0.01, 0.085, -0.22) * m.leg, n(x * 0.7, -0.1, -1.)); m.wrist(s, n(20., 0., 0.));
            }
        }
        Ready::OneKnee => {
            m.hips(V3::ZERO, n(2., 0., 0.)); m.p.shift.y = 0.575 * m.leg - m.hip.y; m.back(n(8., -4., 0.)); m.head(n(-2., 0., 0.));
            m.foot(l, 0.10, 0.44, 0., 6., 0.);
            m.foot_at(r, n(-0.09 * m.leg, 0.12 * m.leg, m.hip.z - 0.46 * m.leg), n(-0.05, -1.6, 0.8), V3::ZERO); m.sole(r, 0., 62.); m.toes(r, 40.);
            m.hand_at(l, m.at(Role::LOWER_LEG) + n(0., 0.075, -0.05) * m.leg, n(1., 0.2, -0.3)); m.wrist(l, n(35., 0., 0.));
            easy(&mut m, r);
        }
        Ready::Crouch => {
            m.hips(V3::ZERO, n(18., 0., 0.)); m.p.shift.y = 0.36 * m.leg - m.hip.y; m.p.shift.z = -0.10 * m.leg; m.back(n(30., 0., 0.)); m.head(n(-34., 0., 0.));
            for s in [l, r] { let x = if s { -1. } else { 1. }; m.foot(s, 0.17, 0.07, 0.07, 22., 28.); m.toes(s, 26.); let k = m.at(Role::LOWER_LEG.sided(s)); m.hand_at(s, k + n(-x * 0.10, -0.12, 0.13) * m.leg, n(x, -0.3, -0.2)); m.wrist(s, n(24., 0., 0.)); }
        }
        Ready::Lie => {
            m.hips(V3::ZERO, n(-90., 0., 0.)); m.p.shift.y = 0.125 * m.leg - m.hip.y; m.back(n(3., 0., 0.)); m.head(n(6., 12., 0.));
            let hip = m.at(Role::HIPS);
            m.foot_at(l, n(0.13 * m.leg, 0.06 * m.leg, hip.z + 0.98 * m.leg), n(0.4, 1.6, 0.), V3::ZERO); m.sole(l, 24., -70.);
            m.foot_at(r, n(-0.11 * m.leg, 0.05 * m.leg, hip.z + 0.62 * m.leg), n(-0.3, 1.6, 0.), V3::ZERO); m.sole(r, 6., 0.);
            let w = m.at(Role::UPPER_ARM); m.hand_at(l, n(w.x + 0.26 * m.leg, 0.045 * m.leg, w.z + 0.50 * m.leg), n(1., 0., 0.1)); m.twist(l, 90.);
            let c = m.at(Role::UPPER_CHEST).mix(m.at(Role::HIPS), 0.62); m.hand_at(r, c + n(0.02, 0.165, 0.) * m.leg, n(-1., -0.1, 0.4)); m.wrist(r, n(20., 0., 0.));
        }
        Ready::Guard => {
            m.hips(n(0., -0.075, 0.), n(4., -34., 0.)); m.back(n(12., -10., 0.)); m.head(n(-4., 40., 0.));
            m.foot(l, 0.13, 0.24, 0., -14., 0.); m.foot(r, 0.15, -0.24, 0.03, 48., 12.); m.toes(r, 10.);
            m.hand(l, n(-0.22, 0.10, 0.60), n(0.5, -1., 0.)); m.hand(r, n(-0.24, 0.02, 0.34), n(0.7, -1., 0.));
            for s in [l, r] { m.fingers(s, Hand::Fist); m.twist(s, -30.); }
        }
        Ready::Punch => {
            m.hips(n(0., -0.13, 0.10), n(5., 34., 0.)); m.back(n(9., 26., 0.)); m.head(n(-4., -46., 0.));
            m.foot(l, 0.15, 0.36, 0., 6., 0.); m.foot(r, 0.13, -0.42, 0.06, 26., 30.); m.toes(r, 26.);
            let s = m.at(Role::UPPER_ARM.right()); m.hand_at(r, s + n(0.10, 0.02, 0.985) * m.arm, n(-0.6, -0.8, 0.)); m.twist(r, 32.);
            m.hand(l, n(-0.20, -0.02, 0.32), n(0.7, -1., 0.));
            for s in [l, r] { m.fingers(s, Hand::Fist); }
        }
        Ready::Kick => {
            m.hips(n(0.02, -0.03, 0.), n(-14., 44., 28.)); m.back(n(10., -12., -20.)); m.head(n(0., -30., -12.));
            m.foot(l, 0.02, -0.02, 0., 62., 0.);
            let hip = m.at(Role::UPPER_LEG.right()); m.foot_at(r, hip + n(-0.46, 0.34, 0.80) * m.leg, n(-0.8, 1., 0.), V3::ZERO); m.set(Role::FOOT.right(), n(42., 0., 0.));
            m.hand(l, n(0.05, -0.05, 0.46), n(0.7, -1., 0.)); m.hand(r, n(0.46, -0.60, -0.14), n(0.6, 0., -1.));
            for s in [l, r] { m.fingers(s, Hand::Fist); }
        }
        Ready::Sword => {
            m.hips(n(0., -0.10, 0.), n(4., -28., 0.)); m.back(n(8., 6., 0.)); m.head(n(-4., 20., 0.));
            m.foot(l, 0.14, 0.32, 0., 0., 0.); m.foot(r, 0.15, -0.30, 0.02, 44., 8.);
            let c = m.at(Role::UPPER_CHEST) + n(-0.02, -0.14, 0.42) * m.leg;
            m.hand_at(r, c + n(0., 0.03, 0.02) * m.leg, n(-0.8, -0.8, 0.)); m.hand_at(l, c + n(0.02, -0.055, -0.01) * m.leg, n(0.8, -0.8, 0.));
            for s in [l, r] { m.fingers(s, Hand::Grip); m.wrist(s, n(0., -14., 0.)); }
        }
        Ready::Dance => {
            m.hips(n(0., 0.055, 0.), n(0., 12., -4.)); m.back(n(-8., -6., 12.)); m.head(n(-10., 18., 8.));
            m.foot(r, 0.0, 0., 0.10, 24., 50.); m.toes(r, 46.);
            m.foot_at(l, n(0.40 * m.leg, 0.42 * m.leg, m.hip.z - 0.38 * m.leg), n(1.6, 0.2, 0.6), V3::ZERO); m.set(Role::FOOT, n(46., 0., 0.));
            m.hand(l, n(0.34, 0.88, 0.16), n(1., 0., -0.2)); m.hand(r, n(0.90, 0.10, 0.30), n(0.3, -0.6, -0.8));
            for s in [l, r] { m.fingers(s, Hand::Relaxed); m.wrist(s, n(16., 0., 0.)); }
        }
        Ready::Fly => {
            m.hips(n(0., 0.35, 0.), n(72., 0., 0.)); m.back(n(-14., 0., 0.)); m.head(n(-42., 0., 0.));
            let hip = m.at(Role::HIPS);
            m.foot_at(l, hip + n(0.07, 0.26, -0.93) * m.leg, n(0., -1., 0.4), V3::ZERO); m.foot_at(r, hip + n(-0.10, 0.06, -0.80) * m.leg, n(-0.1, -1., 0.4), V3::ZERO);
            for s in [l, r] { m.set(Role::FOOT.sided(s), n(50., 0., 0.)); }
            let s = m.at(Role::UPPER_ARM); m.hand_at(l, s + n(0.04, 0.10, 0.98) * m.arm, n(1., -0.4, 0.)); m.fingers(l, Hand::Fist);
            m.hand(r, n(0.25, -0.86, 0.10), n(1., 0., -0.6)); m.fingers(r, Hand::Fist);
            ground = false;
        }
        Ready::Back => {
            // seen from behind, looking over its shoulder
            m.hips(n(0.04, -0.01, 0.), n(0., 172., -5.)); m.back(n(-2., 14., 6.)); m.head(n(4., 62., -4.));
            for s in [l, r] {
                let x = if s { 1. } else { -1. };
                m.foot_at(s, n(m.hip.x + x * if s { 0.13 } else { 0.05 } * m.leg, m.ankle, m.hip.z - if s { 0.10 } else { 0. } * m.leg), n(x * 0.1, 0., -1.), V3::ZERO); m.sole(s, if s { 194. } else { 188. }, 0.);
                easy(&mut m, s);
            }
        }
    }
    if ground { m.b.ground(&mut m.p); }
    m.p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::three::{Kept, doll};
    #[test]
    fn every_pose_holds_on_every_build() {
        for b in [doll::Build::man(), doll::Build::chibi(), doll::Build::hero()] {
            let k = Kept::new(doll::make(&b));
            let body = k.body();
            for r in READY {
                let p = pose(&body, *r);
                let at = body.posed(&p);
                assert!(at.places.iter().all(|m| m.t.finite() && m.x.finite()), "{r:?}");
                let (lo, hi) = k.model.reach(&at.places);
                assert!(lo.y > -0.06 * b.height && hi.y < 2. * b.height, "{r:?} {lo:?} {hi:?}");
                // no limb grew or shrank
                let g = |r: Role| at.places[k.model.rig.as_ref().unwrap().get(r).unwrap()].t;
                let rest = k.model.places(&[]);
                let q = |r: Role| rest[k.model.rig.as_ref().unwrap().get(r).unwrap()].t;
                assert!(((g(Role::HAND) - g(Role::LOWER_ARM)).len() - (q(Role::HAND) - q(Role::LOWER_ARM)).len()).abs() < 1e-3);
            }
        }
    }
}
