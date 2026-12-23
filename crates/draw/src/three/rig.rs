//! Which bone is the hips, the left hand …: found by the bones' names whichever program made them,
//! and the pose they all share: standing with the arms out to the sides (`Stance`). A pose is kept
//! as turns from there in the model's own axes, so one figure's pose fits any other.

use super::math::*;
use super::model::{Bone, Model};
use serde::{Deserialize, Serialize};

/// A place in the body. Six in the middle, then the left side's, then the right's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Role(pub u8);
pub const SIDE: u8 = 23;
pub const ROLES: usize = 6 + 2 * SIDE as usize;
impl Role {
    pub const HIPS: Role = Role(0);
    pub const SPINE: Role = Role(1);
    pub const CHEST: Role = Role(2);
    pub const UPPER_CHEST: Role = Role(3);
    pub const NECK: Role = Role(4);
    pub const HEAD: Role = Role(5);
    // the left side's
    pub const SHOULDER: Role = Role(6);
    pub const UPPER_ARM: Role = Role(7);
    pub const LOWER_ARM: Role = Role(8);
    pub const HAND: Role = Role(9);
    pub const UPPER_LEG: Role = Role(10);
    pub const LOWER_LEG: Role = Role(11);
    pub const FOOT: Role = Role(12);
    pub const TOES: Role = Role(13);
    /// The left hand's finger `f` (0 the thumb), its joint `j` (0–2).
    pub const fn finger(f: u8, j: u8) -> Role { Role(14 + f * 3 + j) }
    pub const fn right(self) -> Role { if self.0 >= 6 && self.0 < 6 + SIDE { Role(self.0 + SIDE) } else { self } }
    pub const fn left(self) -> Role { if self.0 >= 6 + SIDE { Role(self.0 - SIDE) } else { self } }
    pub const fn other(self) -> Role { if self.0 < 6 { self } else if self.0 < 6 + SIDE { self.right() } else { self.left() } }
    pub const fn is_right(self) -> bool { self.0 >= 6 + SIDE }
    pub const fn sided(self, right: bool) -> Role { if right { self.right() } else { self } }
    pub fn all() -> impl Iterator<Item = Role> { (0..ROLES as u8).map(Role) }
    /// Its finger and joint.
    pub fn as_finger(self) -> Option<(u8, u8)> { let l = self.left().0; (l >= 14 && self.0 >= 6).then(|| ((l - 14) / 3, (l - 14) % 3)) }
    /// The name VRM and others know it by, without the side.
    pub fn key(self) -> &'static str { KEYS[self.left().0 as usize] }
    pub fn name(self) -> String { let k = self.key(); if self.0 < 6 { k.into() } else { format!("{}{}{}", if self.is_right() { "right" } else { "left" }, k[..1].to_uppercase(), &k[1..]) } }
    pub fn of_name(n: &str) -> Option<Role> {
        // VRM 0 counts the thumb's joints one further out
        let n = n.replace("ThumbMetacarpal", "ThumbProximal0");
        let n = n.strip_suffix('0').unwrap_or(&n);
        Role::all().find(|r| r.name() == n)
    }
}
const KEYS: [&str; 6 + SIDE as usize] = ["hips", "spine", "chest", "upperChest", "neck", "head", "shoulder", "upperArm", "lowerArm", "hand", "upperLeg", "lowerLeg", "foot", "toes",
    "thumbProximal", "thumbIntermediate", "thumbDistal", "indexProximal", "indexIntermediate", "indexDistal", "middleProximal", "middleIntermediate", "middleDistal", "ringProximal", "ringIntermediate", "ringDistal", "littleProximal", "littleIntermediate", "littleDistal"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "std::collections::BTreeMap<String, usize>", into = "std::collections::BTreeMap<String, usize>")]
pub struct Rig { bones: Vec<Option<usize>> }
impl From<Rig> for std::collections::BTreeMap<String, usize> { fn from(r: Rig) -> Self { Role::all().filter_map(|k| Some((k.name(), r.get(k)?))).collect() } }
impl From<std::collections::BTreeMap<String, usize>> for Rig { fn from(m: std::collections::BTreeMap<String, usize>) -> Rig { let mut r = Rig { bones: vec![None; ROLES] }; for (k, b) in m { if let Some(k) = Role::of_name(&k) { r.bones[k.0 as usize] = Some(b); } } r } }

/// Without these it is no figure.
const NEEDED: [Role; 14] = { use Role as R; [R::HIPS, R::HEAD, R::UPPER_ARM, R::LOWER_ARM, R::HAND, R::UPPER_LEG, R::LOWER_LEG, R::FOOT, R::UPPER_ARM.right(), R::LOWER_ARM.right(), R::HAND.right(), R::UPPER_LEG.right(), R::LOWER_LEG.right(), R::FOOT.right()] };

impl Rig {
    pub fn get(&self, r: Role) -> Option<usize> { self.bones[r.0 as usize] }
    pub fn hips(&self) -> usize { self.get(Role::HIPS).unwrap_or(0) }
    pub fn role(&self, bone: usize) -> Option<Role> { Role::all().find(|r| self.get(*r) == Some(bone)) }
    pub fn fits(&self, bones: usize) -> bool { self.bones.len() == ROLES && self.bones.iter().flatten().all(|b| *b < bones) && NEEDED.iter().all(|r| self.get(*r).is_some()) }
    /// A bone was put before all.
    pub fn shifted(&mut self) { for b in self.bones.iter_mut().flatten() { *b += 1; } }
    /// From pairs a file gives itself (VRM). None when something needed is missing or hangs wrong.
    pub fn from_pairs(v: impl IntoIterator<Item = (Role, usize)>, bones: &[Bone]) -> Option<Rig> { let mut r = Rig { bones: vec![None; ROLES] }; for (k, b) in v { r.bones[k.0 as usize] = Some(b); } r.checked(bones) }

    fn checked(mut self, bones: &[Bone]) -> Option<Rig> {
        let under = |a: usize, b: usize| { let mut i = bones.get(a).and_then(|x| x.parent); while let Some(p) = i { if p == b { return true } if let Some((f, k)) = bones[p].follow && k > 0.99 && f < p && f == b { return true } i = bones[p].parent; } false };
        // a finger or shoulder found in a wrong place is only left out
        for r in Role::all() {
            let Some(b) = self.get(r) else { continue };
            let over = match r.left() { Role::HIPS => None, Role::SHOULDER | Role::UPPER_ARM | Role::UPPER_LEG | Role::SPINE => Some(Role::HIPS), Role::CHEST | Role::UPPER_CHEST | Role::NECK | Role::HEAD => Some(Role::HIPS), Role::LOWER_ARM => Some(Role::UPPER_ARM), Role::HAND => Some(Role::LOWER_ARM), Role::LOWER_LEG => Some(Role::UPPER_LEG), Role::FOOT => Some(Role::LOWER_LEG), Role::TOES => Some(Role::FOOT), _ => Some(Role::HAND) };
            if b >= bones.len() || over.and_then(|o| self.get(o.sided(r.is_right()))).is_some_and(|o| !under(b, o)) { if r.left() != Role::UPPER_ARM && r.left() != Role::UPPER_LEG { self.bones[r.0 as usize] = None; } }
        }
        self.fits(bones.len()).then_some(self)
    }

    /// The turn that stands the figure up looking along +Z, its left at +X. Small leanings are its own.
    pub fn facing(&self, places: &[M4]) -> Quat {
        let at = |r: Role| self.get(r).map(|b| places[b].t);
        let (Some(h), Some(top), Some(l), Some(r)) = (at(Role::HIPS), at(Role::HEAD), at(Role::UPPER_LEG), at(Role::UPPER_LEG.right())) else { return Quat::ID };
        let (al, ar) = (at(Role::UPPER_ARM).unwrap_or(l), at(Role::UPPER_ARM.right()).unwrap_or(r));
        let axis = |v: V3| { let a: [f32; 3] = v.into(); let i = (0..3).max_by(|i, j| a[*i].abs().total_cmp(&a[*j].abs())).unwrap_or(0); let mut o = [0.; 3]; o[i] = a[i].signum(); V3::from(o) };
        let up = axis(top - h);
        let side = ((al - ar) + (l - r)).off(up);
        if side.len() < 1e-9 { return Quat::ID }
        // turned by some odd angle stays exact; nearly straight counts as straight
        let snapped = axis(side.unit());
        let side = if snapped.dot(side.unit()) > 0.97 && snapped.dot(up).abs() < 0.5 { snapped } else { side.unit() };
        turn_of(side, up, side.cross(up)).inv()
    }
}

// ---------------------------------------------------------------- finding one

struct Word { side: Option<bool>, key: String, num: Option<u32>, skip: bool }

/// "mixamorig:LeftForeArm", "upperarm_l", "DEF-forearm.L.001", "J_Bip_R_LowerLeg", "Bip01 L Calf" taken apart.
fn read_name(name: &str) -> Word {
    let name = name.rsplit([':', '|']).next().unwrap_or(name);
    if let Some(w) = japanese(name) { return w }
    let mut words: Vec<String> = vec![];
    let mut was = ' ';
    for c in name.chars() {
        let new = !c.is_alphanumeric() || !was.is_alphanumeric() || (c.is_uppercase() && was.is_lowercase()) || c.is_ascii_digit() != was.is_ascii_digit();
        if c.is_alphanumeric() { if new || words.is_empty() { words.push(String::new()); } if let Some(w) = words.last_mut() { w.extend(c.to_lowercase()); } }
        was = c;
    }
    let mut w = Word { side: None, key: String::new(), num: None, skip: false };
    for (i, s) in words.iter().enumerate() {
        match s.as_str() {
            "left" | "lft" => w.side = Some(false),
            "right" | "rgt" => w.side = Some(true),
            "l" if w.side.is_none() => w.side = Some(false),
            "r" if w.side.is_none() => w.side = Some(true),
            "def" | "bip" | "biped" | "bip001" | "j" | "f" | "bone" | "b" | "c" | "cc" | "base" | "mixamorig" | "character" | "rig" | "sec" | "bend" | "jnt" | "joint" | "skel" | "g" | "human" | "humanoid" | "ch" | "valvebiped" => {}
            "twist" | "roll" | "ik" | "pole" | "target" | "ctrl" | "control" | "helper" | "mch" | "org" | "end" | "nub" | "twst" | "effector" | "tip" | "share" | "dummy" | "socket" | "corrective" | "metacarpal" | "carpal" => w.skip = true,
            n if n.chars().all(|c| c.is_ascii_digit()) => { if i > 0 { w.num = n.parse().ok().or(w.num); } }
            s => {
                // "leftarm", "rhand" written as one
                let s = match (w.side, s) { (None, s) if s.starts_with("left") => { w.side = Some(false); &s[4..] } (None, s) if s.starts_with("right") => { w.side = Some(true); &s[5..] } (_, s) => s };
                w.key.push_str(s);
            }
        }
    }
    w
}

fn japanese(n: &str) -> Option<Word> {
    if !n.chars().any(|c| ('\u{3040}'..'\u{a000}').contains(&c)) { return None }
    let (side, rest) = match n.chars().next() { Some('左') => (Some(false), &n[3..]), Some('右') => (Some(true), &n[3..]), _ => (None, n) };
    let digit = rest.chars().last().and_then(|c| match c { '０'..='９' => Some(c as u32 - '０' as u32), c => c.to_digit(10) });
    let body: String = rest.chars().filter(|c| !matches!(c, '０'..='９' | '0'..='9')).collect();
    let key = match body.as_str() { "センター" | "下半身" | "腰" => "hips", "上半身" => "spine", "首" => "neck", "頭" => "head", "肩" => "clavicle", "腕" => "upperarm", "ひじ" | "肘" => "elbow", "手首" => "hand", "足" => "thigh", "ひざ" | "膝" => "calf", "足首" => "foot", "つま先" | "足先EX" => "toe",
        "親指" => "thumb", "人指" | "人差指" => "index", "中指" => "middle", "薬指" => "ring", "小指" => "pinky", _ => "" };
    Some(Word { side, key: key.into(), num: digit, skip: key.is_empty() || body == "下半身" })
}

pub fn find_rig(bones: &[Bone]) -> Option<Rig> {
    let words: Vec<Word> = bones.iter().map(|b| read_name(&b.name)).collect();
    let mut found: Vec<Vec<usize>> = vec![vec![]; ROLES];
    let mut spine = vec![];
    for (i, w) in words.iter().enumerate() {
        if w.skip || w.key.is_empty() { continue }
        let k = w.key.as_str();
        // on no side: the middle ones
        let mid = match k { "hips" | "hip" | "pelvis" if w.side.is_none() => Some(Role::HIPS), "neck" => Some(Role::NECK), "head" => Some(Role::HEAD), _ => None };
        if let Some(r) = mid { found[r.0 as usize].push(i); continue }
        if w.side.is_none() { if ["spine", "chest", "upperchest", "abdomen", "abdomenlower", "abdomenupper", "chestlower", "chestupper", "torso", "waist"].contains(&k) { spine.push(i); } continue }
        let finger = ["thumb", "index", "middle", "ring", "pinky"].iter().position(|f| k.contains(f) || (*f == "pinky" && (k.contains("little") || k.contains("pinkie")))).or_else(|| (k.contains("mid") && !k.contains("foot")).then_some(2));
        let r = if let Some(f) = finger {
            let j = if k.contains("proximal") { Some(0) } else if k.contains("intermediate") || k.contains("middlemiddle") { Some(1) } else if k.contains("distal") { Some(2) } else { None };
            // counted from 0 or 1: put in order below
            let _ = j;
            Role::finger(f as u8, j.unwrap_or(0))
        } else { match k {
            "shoulder" | "clavicle" | "collar" | "collarbone" | "clav" => Role::SHOULDER,
            "arm" | "upperarm" | "uparm" | "shldr" | "bicep" | "armupper" => Role::UPPER_ARM,
            "forearm" | "lowerarm" | "elbow" | "lowarm" | "armlower" | "loarm" => Role::LOWER_ARM,
            "hand" | "wrist" | "palm" => Role::HAND,
            "thigh" | "upleg" | "upperleg" | "legupper" | "hip" | "femur" => Role::UPPER_LEG,
            "leg" | "calf" | "shin" | "lowerleg" | "knee" | "lowleg" | "leglower" | "loleg" => Role::LOWER_LEG,
            "foot" | "ankle" => Role::FOOT,
            "toe" | "toes" | "ball" | "toebase" | "toe0" => Role::TOES,
            _ => continue,
        } };
        found[r.sided(w.side == Some(true)).0 as usize].push(i);
    }
    // a dancer's body has its own language: what else is named there is its clothes
    let foreign = |i: &usize| bones[*i].name.chars().any(|c| ('\u{3040}'..'\u{a000}').contains(&c));
    if found[Role::HEAD.0 as usize].iter().any(foreign) { for f in &mut found { if f.iter().any(foreign) { f.retain(foreign); } } if spine.iter().any(foreign) { spine.retain(foreign); } }
    let depth = |mut i: usize| { let mut n = 0; while let Some(p) = bones[i].parent { n += 1; i = p; } n };
    let under = |a: usize, b: usize| { let mut i = Some(a); while let Some(p) = i { if p == b { return true } i = bones[p].parent; } false };
    let mut rig = Rig { bones: vec![None; ROLES] };
    // of several with one name the nearest to the root that others hang on
    for r in Role::all().filter(|r| r.as_finger().is_none()) { rig.bones[r.0 as usize] = found[r.0 as usize].iter().copied().min_by_key(|i| (depth(*i), *i)); }
    // a rig whose "shoulder" is the arm's own joint, a two-boned leg called "leg" and "knee"
    for right in [false, true] {
        let at = |r: Role| r.sided(right).0 as usize;
        if rig.bones[at(Role::UPPER_ARM)].is_none() { rig.bones[at(Role::UPPER_ARM)] = rig.bones[at(Role::SHOULDER)].take(); }
        if rig.bones[at(Role::UPPER_LEG)].is_none() {
            let legs = &found[at(Role::LOWER_LEG)];
            let mut v: Vec<usize> = legs.clone();
            v.sort_by_key(|i| depth(*i));
            if let [a, b, ..] = v[..] { rig.bones[at(Role::UPPER_LEG)] = Some(a); rig.bones[at(Role::LOWER_LEG)] = Some(b); }
        }
        // each finger's joints, from the palm out
        for f in 0..5 {
            let mut v: Vec<usize> = (0..3).flat_map(|j| found[at(Role::finger(f, j))].iter().copied()).collect();
            v.sort_by_key(|i| depth(*i));
            v.dedup();
            // four: the first is inside the palm
            let v = if v.len() > 3 && f > 0 { &v[1..] } else { &v[..] };
            for (j, b) in v.iter().take(3).enumerate() { rig.bones[at(Role::finger(f, j as u8))] = Some(*b); }
        }
    }
    // what the legs hang on is the hips, whatever it is called
    let common = |a: usize, b: usize| { let mut i = Some(a); while let Some(p) = i { if under(b, p) { return Some(p) } i = bones[p].parent; } None };
    if let (Some(l), Some(r)) = (rig.get(Role::UPPER_LEG), rig.get(Role::UPPER_LEG.right())) { let c = common(l, r); if rig.get(Role::HIPS).is_none_or(|h| !under(l, h)) { rig.bones[0] = c; } }
    let (hips, top) = (rig.get(Role::HIPS)?, rig.get(Role::NECK).or(rig.get(Role::HEAD))?);
    // from the hips to the neck
    let mut way = vec![];
    let mut i = bones[top].parent;
    while let Some(p) = i { if p == hips || under(hips, p) { break } way.push(p); i = bones[p].parent; }
    way.reverse();
    let way: Vec<usize> = if way.iter().any(|b| spine.contains(b)) { way.into_iter().filter(|b| spine.contains(b)).collect() } else { way };
    for (r, b) in [Role::SPINE, Role::CHEST].iter().zip(&way) { rig.bones[r.0 as usize] = Some(*b); }
    if way.len() > 2 { rig.bones[Role::UPPER_CHEST.0 as usize] = way.last().copied(); }
    rig.checked(bones)
}

// ---------------------------------------------------------------- the common pose

/// The bones' turns in the model as it stands straight with its arms out: what poses count from.
#[derive(Clone, Debug, Default)]
pub struct Stance { pub world: Vec<Quat> }

impl Stance {
    pub fn of(m: &Model) -> Stance {
        let mut turns = m.rest();
        if let Some(rig) = &m.rig {
            let mut lay = |r: Role, to: Option<Role>, dir: V3| {
                let (Some(b), Some(c)) = (rig.get(r), to.and_then(|t| rig.get(t))) else { return };
                let places = m.places(&turns);
                let now = places[c].t - places[b].t;
                if now.len() < 1e-6 { return }
                let by = Quat::between(now, dir);
                let world = world_turns(m, &turns);
                let up = m.bones[b].parent.map_or(Quat::ID, |p| world[p]);
                turns[b] = up.inv() * by * world[b];
            };
            for right in [false, true] {
                let out = if right { -V3::X } else { V3::X };
                let s = |r: Role| r.sided(right);
                lay(s(Role::UPPER_ARM), Some(s(Role::LOWER_ARM)), out);
                lay(s(Role::LOWER_ARM), Some(s(Role::HAND)), out);
                lay(s(Role::HAND), Some(s(Role::finger(2, 0))), out);
                for f in 1..5 { lay(s(Role::finger(f, 0)), Some(s(Role::finger(f, 1))), out); lay(s(Role::finger(f, 1)), Some(s(Role::finger(f, 2))), out); }
                lay(s(Role::UPPER_LEG), Some(s(Role::LOWER_LEG)), -V3::Y);
                lay(s(Role::LOWER_LEG), Some(s(Role::FOOT)), -V3::Y);
            }
            // the feet stand as they stood
            let (rest, now) = (world_turns(m, &m.rest()), world_turns(m, &turns));
            for r in [Role::FOOT, Role::FOOT.right()] { if let Some(b) = rig.get(r) { let up = m.bones[b].parent.map_or(Quat::ID, |p| now[p]); turns[b] = up.inv() * rest[b]; } }
        }
        Stance { world: world_turns(m, &turns) }
    }
    /// The bones' own turns for a pose counted from here.
    pub fn turns(&self, m: &Model, pose: &[Quat]) -> Vec<Quat> {
        m.bones.iter().enumerate().map(|(i, b)| (b.parent.map_or(Quat::ID, |p| self.world[p]).inv() * pose.get(i).copied().unwrap_or(Quat::ID) * self.world[i]).unit()).collect()
    }
    /// The pose in which the bones have their own `turns`.
    pub fn pose(&self, m: &Model, turns: &[Quat]) -> Vec<Quat> { m.bones.iter().enumerate().map(|(i, b)| (b.parent.map_or(Quat::ID, |p| self.world[p]) * turns[i] * self.world[i].inv()).unit()).collect() }
}
pub fn world_turns(m: &Model, turns: &[Quat]) -> Vec<Quat> { let mut out: Vec<Quat> = Vec::with_capacity(turns.len()); for (i, b) in m.bones.iter().enumerate() { out.push(match b.parent { Some(p) => out[p] * turns[i], None => turns[i] }.unit()); } out }

#[cfg(test)]
pub mod tests {
    use super::*;
    /// A figure's bones named by `name`, arms hanging by `droop` radians.
    pub fn bones(name: impl Fn(Role) -> String, droop: f32) -> Vec<Bone> {
        use Role as R;
        let mut v: Vec<(Role, Option<Role>, V3)> = vec![(R::HIPS, None, v3(0., 0.95, 0.)), (R::SPINE, Some(R::HIPS), v3(0., 0.1, 0.)), (R::CHEST, Some(R::SPINE), v3(0., 0.12, 0.)), (R::UPPER_CHEST, Some(R::CHEST), v3(0., 0.12, 0.)), (R::NECK, Some(R::UPPER_CHEST), v3(0., 0.14, 0.)), (R::HEAD, Some(R::NECK), v3(0., 0.09, 0.))];
        for right in [false, true] {
            let (s, x) = (|r: Role| r.sided(right), if right { -1. } else { 1. });
            let arm = |l: f32| v3(x * l * droop.cos(), -l * droop.sin(), 0.);
            v.extend([(s(R::SHOULDER), Some(R::UPPER_CHEST), v3(x * 0.03, 0.09, 0.)), (s(R::UPPER_ARM), Some(s(R::SHOULDER)), v3(x * 0.13, 0., 0.)), (s(R::LOWER_ARM), Some(s(R::UPPER_ARM)), arm(0.27)), (s(R::HAND), Some(s(R::LOWER_ARM)), arm(0.25)),
                (s(R::UPPER_LEG), Some(R::HIPS), v3(x * 0.09, -0.05, 0.)), (s(R::LOWER_LEG), Some(s(R::UPPER_LEG)), v3(0., -0.42, 0.)), (s(R::FOOT), Some(s(R::LOWER_LEG)), v3(0., -0.4, 0.)), (s(R::TOES), Some(s(R::FOOT)), v3(0., -0.06, 0.13))]);
            for f in 0..5u8 { for j in 0..3u8 { v.push((s(R::finger(f, j)), Some(s(if j == 0 { R::HAND } else { R::finger(f, j - 1) })), if j == 0 { arm(0.09) + v3(0., 0., 0.03 - f as f32 * 0.02) } else { arm(0.03) })); } }
        }
        v.iter().map(|(r, p, t)| Bone { name: name(*r), parent: p.map(|p| v.iter().position(|e| e.0 == p).unwrap()), t: *t, ..Bone::default() }).collect()
    }
    fn full(b: &[Bone], but: &[Role]) { let r = find_rig(b).expect("a figure"); let v: Vec<Role> = Role::all().filter(|k| r.get(*k).is_none()).collect(); assert_eq!(v, but, "not found"); for k in Role::all() { if let Some(i) = r.get(k) { assert_eq!(bones(|r| r.name(), 0.)[i].name, k.name(), "{} taken for {}", b[i].name, k.name()); } } }

    #[test]
    fn known_programs_names_are_understood() {
        let fingers = ["Thumb", "Index", "Middle", "Ring", "Pinky"];
        full(&bones(|r| r.name(), 0.), &[]);
        full(&bones(|r| {
            let s = if r.is_right() { "Right" } else { "Left" };
            format!("mixamorig:{}", match r.left() { Role::HIPS => "Hips".into(), Role::SPINE => "Spine".into(), Role::CHEST => "Spine1".into(), Role::UPPER_CHEST => "Spine2".into(), Role::NECK => "Neck".into(), Role::HEAD => "Head".into(), Role::SHOULDER => format!("{s}Shoulder"), Role::UPPER_ARM => format!("{s}Arm"), Role::LOWER_ARM => format!("{s}ForeArm"), Role::HAND => format!("{s}Hand"), Role::UPPER_LEG => format!("{s}UpLeg"), Role::LOWER_LEG => format!("{s}Leg"), Role::FOOT => format!("{s}Foot"), Role::TOES => format!("{s}ToeBase"), f => { let (f, j) = f.as_finger().unwrap(); format!("{s}Hand{}{}", fingers[f as usize], j + 1) } })
        }, 0.), &[]);
        full(&bones(|r| {
            let s = if r.is_right() { "r" } else { "l" };
            match r.left() { Role::HIPS => "pelvis".into(), Role::SPINE => "spine_01".into(), Role::CHEST => "spine_02".into(), Role::UPPER_CHEST => "spine_03".into(), Role::NECK => "neck_01".into(), Role::HEAD => "head".into(), Role::SHOULDER => format!("clavicle_{s}"), Role::UPPER_ARM => format!("upperarm_{s}"), Role::LOWER_ARM => format!("lowerarm_{s}"), Role::HAND => format!("hand_{s}"), Role::UPPER_LEG => format!("thigh_{s}"), Role::LOWER_LEG => format!("calf_{s}"), Role::FOOT => format!("foot_{s}"), Role::TOES => format!("ball_{s}"), f => { let (f, j) = f.as_finger().unwrap(); format!("{}_0{}_{s}", fingers[f as usize].to_lowercase(), j + 1) } }
        }, 0.8), &[]);
        full(&bones(|r| {
            let s = if r.is_right() { "R" } else { "L" };
            match r.left() { Role::HIPS => "J_Bip_C_Hips".into(), Role::SPINE => "J_Bip_C_Spine".into(), Role::CHEST => "J_Bip_C_Chest".into(), Role::UPPER_CHEST => "J_Bip_C_UpperChest".into(), Role::NECK => "J_Bip_C_Neck".into(), Role::HEAD => "J_Bip_C_Head".into(), Role::SHOULDER => format!("J_Bip_{s}_Shoulder"), Role::UPPER_ARM => format!("J_Bip_{s}_UpperArm"), Role::LOWER_ARM => format!("J_Bip_{s}_LowerArm"), Role::HAND => format!("J_Bip_{s}_Hand"), Role::UPPER_LEG => format!("J_Bip_{s}_UpperLeg"), Role::LOWER_LEG => format!("J_Bip_{s}_LowerLeg"), Role::FOOT => format!("J_Bip_{s}_Foot"), Role::TOES => format!("J_Bip_{s}_ToeBase"), f => { let (f, j) = f.as_finger().unwrap(); format!("J_Bip_{s}_{}{}", ["Thumb", "Index", "Middle", "Ring", "Little"][f as usize], j + 1) } }
        }, 0.), &[]);
        full(&bones(|r| {
            let s = if r.is_right() { "R" } else { "L" };
            match r.left() { Role::HIPS => "DEF-spine".into(), Role::SPINE => "DEF-spine.001".into(), Role::CHEST => "DEF-spine.002".into(), Role::UPPER_CHEST => "DEF-spine.003".into(), Role::NECK => "DEF-neck".into(), Role::HEAD => "DEF-head".into(), Role::SHOULDER => format!("DEF-shoulder.{s}"), Role::UPPER_ARM => format!("DEF-upper_arm.{s}"), Role::LOWER_ARM => format!("DEF-forearm.{s}"), Role::HAND => format!("DEF-hand.{s}"), Role::UPPER_LEG => format!("DEF-thigh.{s}"), Role::LOWER_LEG => format!("DEF-shin.{s}"), Role::FOOT => format!("DEF-foot.{s}"), Role::TOES => format!("DEF-toe.{s}"), f => { let (f, j) = f.as_finger().unwrap(); let n = ["thumb", "f_index", "f_middle", "f_ring", "f_pinky"][f as usize]; format!("DEF-{n}.0{}.{s}", j + 1) } }
        }, 0.), &[]);
        full(&bones(|r| {
            let s = if r.is_right() { "右" } else { "左" };
            match r.left() { Role::HIPS => "センター".into(), Role::SPINE => "上半身".into(), Role::CHEST => "上半身2".into(), Role::UPPER_CHEST => "上半身3".into(), Role::NECK => "首".into(), Role::HEAD => "頭".into(), Role::SHOULDER => format!("{s}肩"), Role::UPPER_ARM => format!("{s}腕"), Role::LOWER_ARM => format!("{s}ひじ"), Role::HAND => format!("{s}手首"), Role::UPPER_LEG => format!("{s}足"), Role::LOWER_LEG => format!("{s}ひざ"), Role::FOOT => format!("{s}足首"), Role::TOES => format!("{s}つま先"), f => { let (f, j) = f.as_finger().unwrap(); format!("{s}{}{}", ["親指", "人指", "中指", "薬指", "小指"][f as usize], ["０", "１", "２"][j as usize]) } }
        }, 0.6), &[]);
        assert!(find_rig(&bones(|r| format!("part{}", r.0), 0.)).is_none());
    }
    #[test]
    fn every_rest_counts_from_the_arms_out() {
        // hanging arms, and the whole figure looking the other way
        for droop in [0., 0.8] {
            let m = Model { bones: bones(|r| r.name(), droop), rig: find_rig(&bones(|r| r.name(), droop)), ..Default::default() };
            let s = Stance::of(&m);
            let at = m.places(&s.turns(&m, &[]));
            let r = m.rig.as_ref().unwrap();
            let p = |k: Role| at[r.get(k).unwrap()].t;
            let arm = (p(Role::HAND) - p(Role::UPPER_ARM)).unit();
            assert!((arm - V3::X).len() < 1e-3 && ((p(Role::HAND.right()) - p(Role::UPPER_ARM.right())).unit() + V3::X).len() < 1e-3, "{arm:?}");
            // its rest as a pose, and back
            let pose = s.pose(&m, &m.rest());
            let (a, b) = (m.places(&s.turns(&m, &pose)), m.places(&[]));
            assert!(a.iter().zip(&b).all(|(a, b)| (a.t - b.t).len() < 1e-4));
        }
        let m = Model { bones: bones(|r| r.name(), 0.), ..Default::default() };
        let r = find_rig(&m.bones).unwrap();
        let back = Quat::about(V3::Y, std::f32::consts::PI);
        let lying = Quat::about(V3::X, -std::f32::consts::FRAC_PI_2);
        for q in [Quat::ID, back, lying, back * lying] {
            let turned: Vec<M4> = m.places(&[]).iter().map(|p| M4::of(V3::ZERO, q, V3::ONE) * *p).collect();
            let f = r.facing(&turned) * q;
            assert!((f.turn(V3::Z) - V3::Z).len() < 1e-3 && (f.turn(V3::Y) - V3::Y).len() < 1e-3);
        }
    }
}
