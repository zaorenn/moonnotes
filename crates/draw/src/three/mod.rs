//! 3D to draw from: figures (a ready mannequin, or a model from a file) posed by hand, simple
//! things for them to sit on and hold, a camera and a light; drawn into a layer's pixels.

mod body;
pub mod doll;
pub mod drape;
pub mod draw;
mod fbx;
mod gltf;
pub mod math;
pub mod model;
pub mod pack;
mod pmx;
pub mod pose;
pub mod props;
pub mod ready;
pub mod rig;
pub mod terms;

use doll::Build;
use draw::{Hit, Job, Shape, Stood};
use math::*;
use model::Model;
use pose::{Body, Pose};
use props::Prop;
use rig::{Role, Stance};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io, sync::{Arc, OnceLock}};

// ---------------------------------------------------------------- looking

/// Looks at `mid` from `far` metres away, `yaw` degrees round to its left and `pitch` above.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Camera { pub mid: V3, pub yaw: f32, pub pitch: f32, pub roll: f32, pub far: f32, /// How much is seen from top to bottom, in degrees.
    pub fov: f32 }
impl Default for Camera { fn default() -> Camera { Camera { mid: v3(0., 0.88, 0.), yaw: 25., pitch: 8., roll: 0., far: 4.4, fov: 27. } } }

/// The camera as numbers for one picture.
#[derive(Clone, Copy, Debug)]
pub struct Eye { pub at: V3, pub right: V3, pub up: V3, pub fwd: V3, /// Pixels to a metre, a metre away.
    pub k: f32, cx: f32, cy: f32 }
impl Eye {
    /// For a picture `k` times as large.
    pub fn finer(&self, k: f32) -> Eye { Eye { k: self.k * k, cx: self.cx * k, cy: self.cy * k, ..*self } }
    /// Where on the picture a point is, and how far.
    pub fn to(&self, p: V3) -> (f32, f32, f32) { let q = p - self.at; let z = q.dot(self.fwd); let s = self.k / z; (self.cx + q.dot(self.right) * s, self.cy - q.dot(self.up) * s, z) }
    pub fn ray(&self, x: f32, y: f32) -> (V3, V3) { (self.at, (self.fwd + self.right * ((x - self.cx) / self.k) + self.up * ((self.cy - y) / self.k)).unit()) }
    /// What is under (x, y) on the plane through `p` that faces the camera.
    pub fn beside(&self, p: V3, x: f32, y: f32) -> V3 { let z = (p - self.at).dot(self.fwd); self.at + self.fwd * z + self.right * ((x - self.cx) / self.k * z) + self.up * ((self.cy - y) / self.k * z) }
    /// … on the plane through `p` square to `n`.
    pub fn on(&self, p: V3, n: V3, x: f32, y: f32) -> Option<V3> { let (o, d) = self.ray(x, y); let c = d.dot(n); if c.abs() < 0.02 { return None } let t = (p - o).dot(n) / c; (t > 0.01 && t < 300.).then(|| o + d * t) }
}
impl Camera {
    fn back(&self) -> V3 { let (y, p) = (self.yaw.to_radians(), self.pitch.to_radians()); v3(y.sin() * p.cos(), p.sin(), y.cos() * p.cos()) }
    pub fn eye(&self, w: f32, h: f32) -> Eye {
        let back = self.back();
        // from straight above "up" is away from us
        let (y, p) = (self.yaw.to_radians(), self.pitch.to_radians());
        let up = v3(-y.sin() * p.sin(), p.cos(), -y.cos() * p.sin());
        let q = Quat::about(back, self.roll.to_radians());
        let up = q.turn(up);
        Eye { at: self.mid + back * self.far, right: up.cross(back).unit(), up, fwd: -back, k: h / 2. / (self.fov.to_radians() / 2.).tan(), cx: w / 2., cy: h / 2. }
    }
    pub fn orbit(&mut self, dx: f32, dy: f32) { self.yaw = (self.yaw - dx + 540.).rem_euclid(360.) - 180.; self.pitch = (self.pitch + dy).clamp(-89.9, 89.9); }
    /// Slid so that what is at the middle's depth moves by so many pixels of an `h` pixel high picture.
    pub fn pan(&mut self, dx: f32, dy: f32, h: f32) { let e = self.eye(h, h); let m = self.far / e.k; self.mid += e.right * (-dx * m) + e.up * (dy * m); }
    pub fn zoom(&mut self, by: f32) { self.far = (self.far / by).clamp(0.05, 200.); }
    /// Another lens, the figure as large as before.
    pub fn lens(&mut self, fov: f32) { let fov = fov.clamp(3., 110.); self.far *= (self.fov.to_radians() / 2.).tan() / (fov.to_radians() / 2.).tan(); self.fov = fov; }
    /// As a lens on a small-picture camera, in millimetres.
    pub fn millimetres(&self) -> f32 { 12. / (self.fov.to_radians() / 2.).tan() }
    pub fn of_millimetres(mm: f32) -> f32 { ((12. / mm.max(1.)).atan() * 2.).to_degrees() }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Light { pub yaw: f32, pub pitch: f32, pub power: f32, pub fill: f32, pub shadow: bool, /// Goes round with the camera.
    pub with_camera: bool }
impl Default for Light { fn default() -> Light { Light { yaw: -38., pitch: 48., power: 1., fill: 1., shadow: true, with_camera: false } } }
impl Light { pub fn toward(&self, c: &Camera) -> V3 { let (y, p) = ((self.yaw + if self.with_camera { c.yaw } else { 0. }).to_radians(), self.pitch.to_radians()); v3(y.sin() * p.cos(), p.sin(), y.cos() * p.cos()) } }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shade { /// All of one matter, to see the shape.
    Clay, /// As the model is painted.
    #[default] Color, /// Two tones.
    Toon, /// Its colours without light.
    Flat, /// Contours only.
    Lines }
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style { pub shade: Shade, /// How wide the contours are, in pixels; 0 for none.
    pub lines: f32, pub line_color: [u8; 3], pub grid: bool, /// The shadow on the ground.
    pub floor: bool, /// The mannequin's middle and joint lines.
    pub guides: bool }
impl Default for Style { fn default() -> Style { Style { shade: Shade::Color, lines: 0., line_color: [30, 32, 40], grid: true, floor: true, guides: true } } }

// ---------------------------------------------------------------- what stands there

/// A model kept once, however many figures and steps back stand by it.
pub struct Kept { pub model: Model, pub stance: Stance, pub drape: drape::Drape, file: OnceLock<(String, Arc<Vec<u8>>)> }
impl Kept {
    pub fn new(model: Model) -> Kept { Kept { stance: Stance::of(&model), drape: drape::Drape::of(&model), model, file: OnceLock::new() } }
    pub fn body(&self) -> Body<'_> { Body { model: &self.model, stance: &self.stance } }
    /// Its name and bytes in a drawing.
    fn file(&self) -> &(String, Arc<Vec<u8>>) { self.file.get_or_init(|| { let b = self.model.pack().unwrap_or_default(); (format!("moonnotes/model-{:08x}-{:x}.moon3d", crc32fast::hash(&b), b.len()), Arc::new(b)) }) }
}

/// Where a figure came from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source { Doll(Build), Prop(Prop), File(String) }

#[derive(Clone)]
pub struct Figure {
    pub id: u32, pub name: String, pub source: Source, pub kept: Arc<Kept>,
    pub at: V3, pub turn: Quat, pub size: V3, pub pose: Pose,
    pub color: [u8; 3], pub hidden: bool,
    /// Hands and feet that stay where they are whatever else is pulled.
    pub held: Vec<Role>,
    /// Its expressions, each so far (0–1).
    pub face: Vec<(usize, f32)>,
    /// How much hair and clothes hang by themselves (0–1).
    pub hang: f32,
}
impl Figure {
    pub fn feels(&self, i: usize) -> f32 { self.face.iter().find(|f| f.0 == i).map_or(0., |f| f.1) }
    pub fn feel(&mut self, i: usize, k: f32) { self.face.retain(|f| f.0 != i); if k > 0.001 { self.face.push((i, k)); } }
}
impl Figure {
    pub fn place(&self) -> M4 { M4::of(self.at, self.turn, self.size) }
    pub fn body(&self) -> Body<'_> { self.kept.body() }
    pub fn is_figure(&self) -> bool { self.kept.model.rig.is_some() }
    /// As it stands, hair and clothes let down.
    pub fn stands(&self) -> pose::Posed { self.kept.drape.hang(&self.body(), &self.pose, self.hang) }
    /// Every bone's place in the world.
    pub fn places(&self) -> Vec<M4> { let base = self.place(); self.stands().places.iter().map(|p| base * *p).collect() }
    /// The joints one takes hold of: which part, which bone, where.
    pub fn joints(&self) -> Vec<(Role, usize, V3)> { let Some(rig) = &self.kept.model.rig else { return vec![] }; let p = self.places(); Role::all().filter_map(|r| { let b = rig.get(r)?; Some((r, b, p[b].t)) }).collect() }
}

#[derive(Clone, Default)]
pub struct Scene { pub figures: Vec<Figure>, pub camera: Camera, pub light: Light, pub style: Style,
    /// Where the camera's middle lies on the canvas and how high its picture is there, in pixels; none: it fills the canvas.
    pub at: Option<(f32, f32, f32)> }

/// The mannequins' colours, one after another.
pub const COLORS: [[u8; 3]; 6] = [[226, 217, 207], [150, 178, 214], [222, 164, 146], [161, 196, 168], [214, 190, 132], [186, 168, 208]];

impl Scene {
    /// One mannequin standing at ease.
    pub fn new(build: Build, name: String) -> Scene { let mut s = Scene::default(); s.add(Source::Doll(build), Arc::new(Kept::new(doll::make(&build))), name); s.frame(None, 1.); s }
    pub fn get(&self, id: u32) -> Option<&Figure> { self.figures.iter().find(|f| f.id == id) }
    pub fn get_mut(&mut self, id: u32) -> Option<&mut Figure> { self.figures.iter_mut().find(|f| f.id == id) }
    /// Put beside those that stand already; a figure in a relaxed pose.
    pub fn add(&mut self, source: Source, kept: Arc<Kept>, name: String) -> u32 {
        let id = self.figures.iter().map(|f| f.id).max().unwrap_or(0) + 1;
        let wide = |k: &Kept, p: &Pose| { let (a, b) = k.model.reach(&k.body().posed(p).places); (a.x, b.x) };
        let doll = matches!(source, Source::Doll(_));
        let pose = if doll { ready::pose(&kept.body(), ready::Ready::Stand) } else if kept.model.rig.is_some() { Pose { turns: kept.stance.pose(&kept.model, &kept.model.rest()), shift: V3::ZERO } } else { Pose::default() };
        let (l, _) = wide(&kept, &pose);
        let right = self.figures.iter().filter(|f| !f.hidden).map(|f| f.at.x + wide(&f.kept, &f.pose).1 * f.size.x).fold(f32::MIN, f32::max);
        let at = if right > f32::MIN { v3(right + 0.15 - l, 0., 0.) } else { V3::ZERO };
        let color = COLORS[self.figures.iter().filter(|f| matches!(f.source, Source::Doll(_)) == doll).count() % COLORS.len()];
        self.figures.push(Figure { id, name, source, kept, at, turn: Quat::ID, size: V3::ONE, pose, color: if doll { color } else { COLORS[0] }, hidden: false, held: vec![], face: vec![], hang: 1. });
        id
    }
    pub fn duplicate(&mut self, id: u32) -> Option<u32> {
        let mut f = self.get(id)?.clone();
        f.id = self.figures.iter().map(|f| f.id).max().unwrap_or(0) + 1;
        f.at.x += 0.7;
        let id = f.id;
        self.figures.push(f);
        Some(id)
    }
    /// Another body for a mannequin, in the pose it was in.
    pub fn rebuild(&mut self, id: u32, build: Build) { self.rebuilt(id, build, Arc::new(Kept::new(doll::make(&build)))); }
    /// … with the body `kept` made of it already.
    pub fn rebuilt(&mut self, id: u32, build: Build, kept: Arc<Kept>) {
        let Some(f) = self.get_mut(id) else { return };
        let (parts, shift) = f.body().named(&f.pose);
        f.kept = kept;
        f.pose = f.body().wear(&parts, shift);
        f.source = Source::Doll(build);
    }

    /// The camera over a canvas `w` × `h`.
    pub fn eye(&self, w: f32, h: f32) -> Eye { let (cx, cy, tall) = self.at.unwrap_or((w / 2., h / 2., h)); Eye { cx, cy, ..self.camera.eye(tall, tall) } }
    /// Where its picture lies on such a canvas.
    pub fn lies(&self, w: f32, h: f32) -> (f32, f32, f32) { self.at.unwrap_or((w / 2., h / 2., h)) }
    /// The canvas goes through `m`. False when a camera can't follow (mirrored, squeezed): then only its picture can.
    pub fn moved(&mut self, m: &crate::geom::Affine, w: f32, h: f32) -> bool {
        let (sx, sy) = (m.a.hypot(m.b), m.c.hypot(m.d));
        if m.det() <= 0. || (sx - sy).abs() > 0.004 * sx.max(sy) || (m.a * m.c + m.b * m.d).abs() > 0.004 * sx * sy { return false }
        let (cx, cy, tall) = self.lies(w, h);
        let (x, y) = m.at(cx, cy);
        self.at = Some((x, y, tall * sx));
        let r = self.camera.roll + m.b.atan2(m.a).to_degrees();
        self.camera.roll = (r + 540.).rem_euclid(360.) - 180.;
        true
    }
    pub fn stood(&self) -> Vec<Stood<'_>> { self.figures.iter().filter(|f| !f.hidden).map(|f| Stood::new(&f.kept.model, f.places(), f.color, &f.face)).collect() }
    /// The whole scene as premultiplied pixels.
    pub fn draw(&self, w: usize, h: usize, fine: usize) -> Vec<crate::tile::Px> { self.draw_by(w, h, 1., fine) }
    /// … `by` times smaller than the canvas `w` × `h` it is for.
    fn draw_by(&self, w: usize, h: usize, by: f32, fine: usize) -> Vec<crate::tile::Px> {
        let v = self.stood();
        let style = Style { lines: self.style.lines / by, ..self.style };
        let small = |n: usize| ((n as f32 / by).ceil() as usize).max(1);
        draw::draw(&Job { v: &v, camera: &self.camera, eye: self.eye(w as f32, h as f32).finer(1. / by), light: &self.light, style: &style, w: small(w), h: small(h), fine }, &mut Shape::of(&v))
    }
    /// As a layer's pixels, drawn `by` times smaller (1 for good). Tiles that come out as in `old` are the same ones.
    pub fn tiles(&self, w: i32, h: i32, by: usize, fine: usize, old: &crate::tile::Pixels) -> crate::tile::Pixels {
        use crate::{geom::Rect, tile::*};
        use rayon::prelude::*;
        let by = by.max(1);
        let (sw, sh) = ((w as usize).div_ceil(by), (h as usize).div_ceil(by));
        let px = self.draw_by(w as usize, h as usize, by as f32, fine);
        let mut out = Pixels::default();
        let keys: Vec<Key> = keys_in(&Rect::new(0, 0, w, h)).collect();
        out.tiles = keys.into_par_iter().filter_map(|k| {
            let r = rect_of(k);
            let mut t = Tile::of([0u8; 4]);
            let mut any = false;
            for y in 0..T.min(h - r.y0) as usize {
                let row = t.row_mut(y);
                let n = T.min(w - r.x0) as usize;
                let gy = r.y0 as usize + y;
                if by == 1 { let at = gy * sw + r.x0 as usize; row[..n].copy_from_slice(&px[at..at + n]); any = any || row[..n].iter().any(|p| p[3] > 0); continue }
                // between the four nearest
                let (fy, half) = ((gy * 2 + 1) as i32 * 128 / by as i32 - 128, sw as i32 - 1);
                let (y0, ty) = ((fy >> 8).max(0) as usize, if fy < 0 { 0 } else { fy as u32 & 255 });
                let (a, b) = (&px[y0.min(sh - 1) * sw..][..sw], &px[(y0 + 1).min(sh - 1) * sw..][..sw]);
                for (x, o) in row[..n].iter_mut().enumerate() {
                    let fx = ((r.x0 as usize + x) * 2 + 1) as i32 * 128 / by as i32 - 128;
                    let (x0, tx) = ((fx >> 8).clamp(0, half) as usize, if fx < 0 { 0 } else { fx as u32 & 255 });
                    let x1 = (x0 + 1).min(sw - 1);
                    let (p, q, u, v) = (a[x0], a[x1], b[x0], b[x1]);
                    if (p[3] | q[3] | u[3] | v[3]) == 0 { continue }
                    any = true;
                    *o = std::array::from_fn(|c| { let up = p[c] as u32 * (256 - tx) + q[c] as u32 * tx; let dn = u[c] as u32 * (256 - tx) + v[c] as u32 * tx; ((up * (256 - ty) + dn * ty + 32768) >> 16) as u8 });
                }
            }
            any.then(|| (k, match old.get(k) { Some(o) if **o == t => o.clone(), _ => Arc::new(t) }))
        }).collect();
        out
    }
    /// Whose bone is seen at (x, y) of a picture `w` × `h`.
    pub fn hit(&self, x: f32, y: f32, w: f32, h: f32) -> Option<(u32, Hit)> {
        let v = self.stood();
        let (from, dir) = self.eye(w, h).ray(x, y);
        let hit = Shape::of(&v).hit(&v, from, dir)?;
        let f = self.figures.iter().filter(|f| !f.hidden).nth(hit.figure)?;
        Some((f.id, hit))
    }
    /// A figure's box, or everything's.
    pub fn reach(&self, id: Option<u32>) -> Option<(V3, V3)> {
        let v: Vec<Stood> = self.figures.iter().filter(|f| !f.hidden && id.is_none_or(|i| f.id == i)).map(|f| Stood::new(&f.kept.model, f.places(), f.color, &f.face)).collect();
        let s = Shape::of(&v);
        (!s.is_empty()).then_some((s.lo, s.hi))
    }
    /// The camera moved, not turned, so that all of it (or one figure) is in the picture, `shape` its width over its height.
    pub fn frame(&mut self, id: Option<u32>, shape: f32) {
        let Some((lo, hi)) = self.reach(id) else { return };
        let e = self.camera.eye(shape, 1.);
        let mid = (lo + hi) / 2.;
        let half = 0.5 / e.k;
        let mut far = 0.1f32;
        for i in 0..8 {
            let c = v3(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z }) - mid;
            let near = -c.dot(e.fwd);
            far = far.max(near + (c.dot(e.up).abs() / half).max(c.dot(e.right).abs() / (half * shape)) * 1.1);
        }
        (self.camera.mid, self.camera.far) = (mid, far);
    }

    // -------------------------------------------------------- kept in a drawing

    /// Its state; the models' bytes go into `parts`.
    pub fn json(&self, parts: &mut BTreeMap<String, Arc<Vec<u8>>>) -> SceneJson {
        SceneJson { camera: self.camera, light: self.light, style: self.style, at: self.at, figures: self.figures.iter().map(|f| {
            let source = match &f.source { Source::File(_) => { let (n, b) = f.kept.file(); parts.insert(n.clone(), b.clone()); Source::File(n.clone()) } s => s.clone() };
            FigureJson { id: f.id, name: f.name.clone(), source, at: f.at, turn: f.turn, size: f.size, shift: f.pose.shift, turns: f.pose.turns.iter().enumerate().filter(|(_, q)| q.angle() > 1e-5).map(|(i, q)| (i, *q)).collect(), color: f.color, hidden: f.hidden, held: f.held.iter().map(|r| r.name()).collect(), face: f.face.clone(), hang: f.hang }
        }).collect() }
    }
    pub fn from_json(j: SceneJson, read: &dyn Fn(&str) -> io::Result<Vec<u8>>) -> io::Result<Scene> {
        let mut had: BTreeMap<String, Arc<Kept>> = BTreeMap::new();
        let mut s = Scene { figures: vec![], camera: j.camera, light: j.light, style: j.style, at: j.at };
        for f in j.figures {
            // figures of one model share it
            let key = serde_json::to_string(&f.source)?;
            let kept = match had.get(&key) { Some(k) => k.clone(), None => {
                let k = Arc::new(match &f.source {
                    Source::Doll(b) => Kept::new(doll::make(b)),
                    Source::Prop(p) => Kept::new(props::make(*p)),
                    Source::File(n) => { let b = read(n)?; let k = Kept::new(Model::unpack(&b)?); let _ = k.file.set((n.clone(), Arc::new(b))); k }
                });
                had.insert(key, k.clone());
                k
            } };
            let mut turns = vec![Quat::ID; kept.model.bones.len()];
            for (i, q) in f.turns { if let Some(t) = turns.get_mut(i) { *t = q; } }
            s.figures.push(Figure { id: f.id, name: f.name, source: f.source, kept, at: f.at, turn: f.turn, size: f.size, pose: Pose { turns, shift: f.shift }, color: f.color, hidden: f.hidden, held: f.held.iter().filter_map(|n| Role::of_name(n)).collect(), face: f.face, hang: f.hang });
        }
        Ok(s)
    }
}

#[derive(Serialize, Deserialize)]
pub struct SceneJson { #[serde(default)] camera: Camera, #[serde(default)] light: Light, #[serde(default)] style: Style, #[serde(default, skip_serializing_if = "Option::is_none")] at: Option<(f32, f32, f32)>, #[serde(default)] figures: Vec<FigureJson> }
#[derive(Serialize, Deserialize)]
struct FigureJson { id: u32, #[serde(default)] name: String, source: Source, at: V3, turn: Quat, size: V3, #[serde(default)] shift: V3, #[serde(default)] turns: Vec<(usize, Quat)>, #[serde(default)] color: [u8; 3], #[serde(default)] hidden: bool, #[serde(default)] held: Vec<String>, #[serde(default)] face: Vec<(usize, f32)>, #[serde(default = "one")] hang: f32 }
fn one() -> f32 { 1. }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_point_on_the_picture_and_its_ray_agree() {
        let c = Camera { yaw: 40., pitch: 25., roll: 15., ..Camera::default() };
        let e = c.eye(800., 600.);
        let p = v3(0.3, 1.2, -0.2);
        let (x, y, z) = e.to(p);
        let (o, d) = e.ray(x, y);
        assert!((o + d * (p - o).len() - p).len() < 1e-3 && z > 0. && (e.beside(p, x, y) - p).len() < 1e-3);
        let m = e.to(c.mid);
        assert!((m.0 - 400.).abs() < 1e-2 && (m.1 - 300.).abs() < 1e-2);
        assert!((Camera::of_millimetres(50.) - 27.).abs() < 0.1);
        let mut l = c;
        l.lens(60.);
        let q = c.mid + e.up * 0.5;
        assert!((l.eye(800., 600.).to(q).1 - e.to(q).1).abs() < 0.5, "as large as before");
    }
    #[test]
    fn a_scene_comes_back_as_it_was_and_the_same_dots_are_drawn() {
        let mut s = Scene::new(Build::default(), "A".into());
        let kept = Arc::new(Kept::new(props::make(Prop::Box)));
        s.add(Source::Prop(Prop::Box), kept, "B".into());
        // as if from a file: its model goes along
        let m = model::open("t.obj", b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n", &|_| None).unwrap();
        let id = s.add(Source::File(String::new()), Arc::new(Kept::new(m)), "C".into());
        s.get_mut(id).unwrap().size = v3(0.5, 0.5, 0.5);
        s.get_mut(1).unwrap().held = vec![Role::FOOT, Role::FOOT.right()];
        let mut parts = BTreeMap::new();
        let j = serde_json::to_string(&s.json(&mut parts)).unwrap();
        assert_eq!(parts.len(), 1);
        let t = Scene::from_json(serde_json::from_str(&j).unwrap(), &|n| Ok(parts[n].to_vec())).unwrap();
        assert_eq!((t.figures.len(), &t.figures[0].held, t.camera), (3, &s.figures[0].held, s.camera));
        let (a, b) = (s.draw(120, 160, 1), t.draw(120, 160, 1));
        assert!(a == b && a.iter().filter(|p| p[3] == 255).count() > 500);
    }
    #[test]
    fn a_cut_or_turned_canvas_keeps_it_posable() {
        use crate::geom::Affine;
        let mut s = Scene::new(Build::default(), "A".into());
        s.style.grid = false;
        s.style.floor = false;
        let (w, h) = (200., 300.);
        let p = v3(0.2, 1.3, 0.1);
        let was = s.eye(w, h).to(p);
        // cut, turned to the right, made twice as large
        for m in [Affine::shift(-30., -20.), Affine { a: 0., b: 1., c: -1., d: 0., e: h, f: 0. }, Affine::scale(2., 2.)] {
            let mut t = s.clone();
            assert!(t.moved(&m, w, h));
            let (a, b) = (t.eye(999., 999.).to(p), m.at(was.0, was.1));
            assert!((a.0 - b.0).abs() < 0.05 && (a.1 - b.1).abs() < 0.05, "{a:?} {b:?}");
        }
        assert!(!s.clone().moved(&Affine::scale(-1., 1.), w, h) && !s.clone().moved(&Affine::scale(2., 1.), w, h));
        // tiles are the picture, and the same picture is the same tiles
        let r = crate::geom::Rect::new(0, 0, 300, 400);
        let t = s.tiles(300, 400, 1, 1, &Default::default());
        assert!(t.read(&r) == s.draw(300, 400, 1));
        assert!(s.tiles(300, 400, 1, 1, &t).same(&t));
        let small = s.tiles(300, 400, 2, 1, &t).read(&r);
        let off = small.iter().zip(t.read(&r)).filter(|(a, b)| a[3].abs_diff(b[3]) > 128).count();
        assert!(off < 900, "{off}");
    }
    #[test]
    fn what_is_seen_is_what_is_hit() {
        let mut s = Scene::new(Build::default(), "A".into());
        s.style.grid = false;
        s.style.floor = false;
        let (w, h) = (150usize, 200usize);
        let px = s.draw(w, h, 1);
        let mut n = [0; 2];
        for y in (0..h).step_by(7) { for x in (0..w).step_by(7) { let seen = px[y * w + x][3] > 0; let hit = s.hit(x as f32 + 0.5, y as f32 + 0.5, w as f32, h as f32).is_some(); n[(seen != hit) as usize] += 1; } }
        assert!(n[1] <= 2, "{n:?}");
        // the head is hit where the head is
        let f = &s.figures[0];
        let (_, _, p) = f.joints().into_iter().find(|j| j.0 == Role::HEAD).unwrap();
        let (x, y, _) = s.camera.eye(w as f32, h as f32).to(p + v3(0., 0.1, 0.));
        let (_, hit) = s.hit(x, y, w as f32, h as f32).unwrap();
        assert_eq!(f.kept.model.rig.as_ref().unwrap().role(hit.bone), Some(Role::HEAD));
        // a finer look costs edges only
        let fine = s.draw(w, h, 2);
        let off = px.iter().zip(&fine).filter(|(a, b)| a[3].abs_diff(b[3]) > 200).count();
        assert!(off < 150, "{off}");
        s.style.lines = 2.;
        s.style.shade = Shade::Lines;
        let l = s.draw(w, h, 2);
        let c = l.iter().filter(|p| p[3] > 100).count();
        assert!((300..6000).contains(&c), "{c}");
    }
}
