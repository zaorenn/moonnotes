//! A model: its bones, its skin and how that looks; the same whatever file it came from.
//! Kept in a drawing in its own form (`pack`): the bones as JSON, the rest as plain numbers.

use super::math::*;
use super::rig::{Rig, find_rig};
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
use std::sync::Arc;

/// A bone (or any part others hang from): where it is from its parent, before any posing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bone { pub name: String, pub parent: Option<usize>, pub t: V3, pub r: Quat, pub s: V3,
    /// Turns along with another bone, by so much of its turn (the bones a skin hangs on beside those one moves).
    #[serde(default, skip_serializing_if = "Option::is_none")] pub follow: Option<(usize, f32)>,
    /// Takes the twist of an arm upon itself, so the skin winds along it instead of at a joint.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub twist: Option<Twist>,
    /// Hangs freely: hair, a skirt, a tail.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")] pub loose: bool }
impl Default for Bone { fn default() -> Bone { Bone { name: String::new(), parent: None, t: V3::ZERO, r: Quat::ID, s: V3::ONE, follow: None, twist: None, loose: false } } }
/// The twist of bone `of` about `axis`. `over`: that bone lies over this one (the upper arm's twist goes outward), else under it (the hand's comes inward).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Twist { pub of: usize, pub axis: V3, pub over: bool }

/// An expression: points of the skin moved, or a part of it seen or gone.
#[derive(Clone, Debug, Default)]
pub struct Morph { pub name: String, pub kind: Kind, /// Part, point, how far.
    pub moves: Vec<(u32, u32, V3)>, /// Look, and what is added to how much it covers.
    pub shows: Vec<(u32, f32)> }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind { Brow, Eye, Mouth, #[default] Other }

/// Triangles of one look. `bones`: those its points hang on, each with the way from the model at
/// rest into that bone's own space; a point's `joints` are places in that list.
#[derive(Clone, Default)]
pub struct Part { pub pos: Vec<V3>, pub nor: Vec<V3>, pub uv: Vec<[f32; 2]>, pub joints: Vec<[u16; 4]>, pub weights: Vec<[f32; 4]>, pub tri: Vec<[u32; 3]>, pub look: usize, pub bones: Vec<(usize, M4)> }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub name: String,
    /// Straight, 0–1.
    pub color: [f32; 4],
    pub texture: Option<usize>,
    /// Less covering than this is not there at all.
    pub cut: Option<f32>,
    /// Seen through where its texture is clear.
    pub clear: bool,
    pub both_sides: bool,
    /// Not shaded (painted lashes, a sky).
    pub flat: bool,
    pub hidden: bool,
    /// In the figure's own colour (a mannequin's skin).
    pub own: bool,
    /// Its `uv` say how far each point is from the body's middle line and its joints' rings.
    pub guides: bool,
}
impl Default for Look { fn default() -> Look { Look { name: String::new(), color: [1.; 4], texture: None, cut: None, clear: false, both_sides: false, flat: false, hidden: false, own: false, guides: false } } }

/// A picture on the skin: the file it came as, and its pixels in halves down to one.
#[derive(Clone)]
pub struct Texture { pub file: Arc<Vec<u8>>, pub mips: Vec<Mip> }
#[derive(Clone)]
pub struct Mip { pub w: usize, pub h: usize, pub px: Vec<[u8; 4]> }
fn small(im: &image::RgbaImage) -> Option<Vec<u8>> {
    let mut out = vec![];
    let solid = im.pixels().all(|p| p.0[3] == 255);
    let mut e = png::Encoder::new(&mut out, im.width(), im.height());
    e.set_color(if solid { png::ColorType::Rgb } else { png::ColorType::Rgba });
    e.set_compression(png::Compression::Fast);
    let mut w = e.write_header().ok()?;
    if solid { w.write_image_data(&im.pixels().flat_map(|p| [p.0[0], p.0[1], p.0[2]]).collect::<Vec<u8>>()).ok()? } else { w.write_image_data(im.as_raw()).ok()? };
    w.finish().ok()?;
    Some(out)
}
/// Wider than this a texture only costs.
const WIDEST: u32 = 2048;
impl Texture {
    pub fn new(file: Vec<u8>) -> Option<Texture> {
        let im = image::load_from_memory(&file).or_else(|_| image::load_from_memory_with_format(&file, image::ImageFormat::Tga)).ok()?;
        let large = im.width().max(im.height()) > WIDEST;
        let im = if large { im.resize(WIDEST, WIDEST, image::imageops::FilterType::Triangle) } else { im }.into_rgba8();
        // what is kept is what is shown: made smaller, and not in a form that packs nothing
        let file = if large || !(file.starts_with(b"\x89PNG") || file.starts_with(b"\xff\xd8") || file.starts_with(b"RIFF")) { small(&im).unwrap_or(file) } else { file };
        let (w, h) = (im.width() as usize, im.height() as usize);
        if w == 0 || h == 0 { return None }
        let mut mips = vec![Mip { w, h, px: im.pixels().map(|p| p.0).collect() }];
        while let Some(m) = mips.last().filter(|m| m.w > 1 || m.h > 1) {
            let (w, h) = ((m.w / 2).max(1), (m.h / 2).max(1));
            let px = (0..w * h).map(|i| {
                let (x, y) = (i % w * 2, i / w * 2);
                let (mut c, mut a) = ([0u32; 3], 0u32);
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] { let p = m.px[(y + dy).min(m.h - 1) * m.w + (x + dx).min(m.w - 1)]; for k in 0..3 { c[k] += p[k] as u32 * p[3] as u32; } a += p[3] as u32; }
                if a == 0 { let p = m.px[y.min(m.h - 1) * m.w + x.min(m.w - 1)]; [p[0], p[1], p[2], 0] } else { [(c[0] / a) as u8, (c[1] / a) as u8, (c[2] / a) as u8, (a / 4) as u8] }
            }).collect();
            mips.push(Mip { w, h, px });
        }
        Some(Texture { file: Arc::new(file), mips })
    }
    /// How much of it is clear, and how much between clear and solid: 0–1.
    pub fn clearness(&self) -> (f32, f32) { let px = &self.mips[0].px; let n = px.len().max(1) as f32; (px.iter().filter(|p| p[3] < 12).count() as f32 / n, px.iter().filter(|p| (12..244).contains(&p[3])).count() as f32 / n) }
}

#[derive(Clone, Default)]
pub struct Model {
    pub name: String,
    /// Parents before their children.
    pub bones: Vec<Bone>,
    pub parts: Vec<Part>,
    pub looks: Vec<Look>,
    pub textures: Vec<Texture>,
    /// Which bone is the hips, the left hand …, when it is a figure.
    pub rig: Option<Rig>,
    /// Who made it and under what terms, when the file says.
    pub about: String,
    /// Helpers (first) that turn half as far as the joints they sit in: skin round an elbow keeps its bulk.
    pub halves: Vec<(usize, usize)>,
    pub morphs: Vec<Morph>,
}

/// What kind of file: by its first bytes, then its name.
pub fn open(name: &str, bytes: &[u8], beside: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<Model, String> { crate::safely(|| opened(name, bytes, beside)) }
fn opened(name: &str, bytes: &[u8], beside: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<Model, String> {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    let mut m = if bytes.starts_with(b"PMX ") || bytes.starts_with(b"Pmd") { super::pmx::read(bytes, beside)? }
        else if bytes.starts_with(b"glTF") || ext == "gltf" || ext == "vrm" || ext == "glb" { super::gltf::read(bytes, beside)? }
        else { super::fbx::read(bytes, beside)? };
    if m.name.is_empty() { m.name = name.rsplit(['/', '\\']).next().unwrap_or(name).rsplit_once('.').map_or(name, |n| n.0).to_string(); }
    m.settle()?;
    Ok(m)
}

impl Model {
    /// Put in order after reading: numbers that hold, a sensible size, standing on the ground, looking at us.
    pub fn settle(&mut self) -> Result<(), String> {
        if self.looks.is_empty() { self.looks.push(Look::default()); }
        let (bones, looks) = (self.bones.len(), self.looks.len());
        for l in &mut self.looks { if l.texture.is_some_and(|t| t >= self.textures.len()) { l.texture = None; } }
        for p in &mut self.parts { p.mend(bones, looks); }
        if self.morphs.is_empty() { self.parts.retain(|p| !p.tri.is_empty() && !p.bones.is_empty()); }
        let mut morphs = std::mem::take(&mut self.morphs);
        for m in &mut morphs { m.mend(&self.parts, looks); }
        self.morphs = morphs;
        if self.parts.is_empty() { return Err("there is no shape in it".into()) }
        if self.rig.is_none() { self.rig = find_rig(&self.bones); }
        self.stand();
        Ok(())
    }
    /// What a note beside the file says, after what the file itself says.
    pub fn noted(&mut self, t: &str) { let t: String = t.trim().chars().take(12_000).collect(); if !t.is_empty() && !self.about.contains(&t) { if !self.about.is_empty() { self.about.push_str("\n\n"); } self.about.push_str(&t); } }
    pub fn points(&self) -> usize { self.parts.iter().map(|p| p.pos.len()).sum() }
    pub fn triangles(&self) -> usize { self.parts.iter().map(|p| p.tri.len()).sum() }
    /// Every bone's place in the model, by `turns` (its own turn from its parent).
    pub fn places(&self, turns: &[Quat]) -> Vec<M4> {
        let mut out: Vec<M4> = Vec::with_capacity(self.bones.len());
        for (i, b) in self.bones.iter().enumerate() {
            let m = M4::of(b.t, turns.get(i).copied().unwrap_or(b.r), b.s);
            out.push(match b.parent { Some(p) => out[p] * m, None => m });
        }
        out
    }
    pub fn rest(&self) -> Vec<Quat> { self.bones.iter().map(|b| b.r).collect() }
    /// The corners of a box around the model as its bones stand in `places`.
    pub fn reach(&self, places: &[M4]) -> (V3, V3) {
        let mut b = (V3::ONE * f32::MAX, V3::ONE * f32::MIN);
        for p in &self.parts {
            let ms: Vec<M4> = p.bones.iter().map(|(i, m)| places[*i] * *m).collect();
            for (v, (j, w)) in p.pos.iter().zip(p.joints.iter().zip(&p.weights)) {
                let q = (0..4).filter(|k| w[*k] > 0.).fold(V3::ZERO, |a, k| a + ms[j[k] as usize].at(*v) * w[k]);
                b = (b.0.min(q), b.1.max(q));
            }
        }
        b
    }
    /// How low the body itself comes: a skirt's hem or a tail does not stand on the ground.
    pub fn sole(&self, places: &[M4]) -> f32 {
        let mut hung = vec![false; self.bones.len()];
        for (i, b) in self.bones.iter().enumerate() { hung[i] = b.loose || b.parent.is_some_and(|p| hung[p]); }
        let low = |loose: bool| self.parts.iter().map(|p| {
            let ms: Vec<M4> = p.bones.iter().map(|(i, m)| places[*i] * *m).collect();
            p.pos.iter().zip(p.joints.iter().zip(&p.weights)).filter(|(_, (j, w))| loose || (0..4).all(|k| w[k] <= 0. || !hung[p.bones[j[k] as usize].0])).map(|(v, (j, w))| (0..4).filter(|k| w[*k] > 0.).map(|k| ms[j[k] as usize].at(*v).y * w[k]).sum::<f32>()).fold(f32::MAX, f32::min)
        }).fold(f32::MAX, f32::min);
        let l = low(false);
        if l < f32::MAX { l } else { low(true) }
    }
    /// A root over all that turns it to look at us, sizes it (a figure is 1.7 m tall unless it is
    /// some sensible size already) and sets it on the ground.
    fn stand(&mut self) {
        let places = self.places(&[]);
        let (lo, hi) = self.reach(&places);
        let size = hi - lo;
        let tall = size.y.max(1e-6);
        let k = match &self.rig { Some(_) if !(0.4..3.5).contains(&tall) => 1.7 / tall, None if !(0.02..60.).contains(&size.x.max(tall).max(size.z)) => 1. / size.x.max(tall).max(size.z).max(1e-6), _ => 1. };
        let turn = self.rig.as_ref().map_or(Quat::ID, |r| r.facing(&places));
        let mid = (lo + hi) / 2.;
        // over its feet (its hips), not over a tail or a sword
        let mid = self.rig.as_ref().map_or(mid, |r| places[r.hips()].t);
        let root = M4::of(V3::ZERO, turn, V3::ONE * k);
        let t = root.at(v3(mid.x, lo.y, mid.z));
        let same = turn == Quat::ID && k == 1. && t.len() < 1e-4;
        if same && self.bones.iter().filter(|b| b.parent.is_none()).count() == 1 { return }
        for b in &mut self.bones { b.parent = Some(b.parent.map_or(0, |p| p + 1)); if let Some(f) = &mut b.follow { f.0 += 1; } if let Some(t) = &mut b.twist { t.of += 1; } }
        self.bones.insert(0, Bone { name: "moonnotes root".into(), parent: None, t: -t, r: turn, s: V3::ONE * k, ..Bone::default() });
        for p in &mut self.parts { for b in &mut p.bones { b.0 += 1; } }
        if let Some(r) = &mut self.rig { r.shifted(); }
    }

    // -------------------------------------------------------- kept in a drawing

    pub fn pack(&self) -> io::Result<Vec<u8>> {
        let head = Head { name: self.name.clone(), about: self.about.clone(), bones: self.bones.clone(), looks: self.looks.clone(), rig: self.rig.clone(), textures: self.textures.iter().map(|t| t.file.len()).collect(),
            parts: self.parts.iter().map(|p| (p.pos.len(), p.tri.len(), p.look, p.bones.iter().map(|b| b.0).collect())).collect(), morphs: self.morphs.iter().map(|m| (m.name.clone(), m.kind, m.moves.len(), m.shows.len())).collect() };
        let head = serde_json::to_vec(&head)?;
        let mut out = Vec::with_capacity(self.points() * 52 + self.triangles() * 12);
        out.extend_from_slice(&(head.len() as u32).to_le_bytes());
        out.extend_from_slice(&head);
        let mut put = |v: f32| out.extend_from_slice(&v.to_le_bytes());
        for p in &self.parts {
            for (_, m) in &p.bones { for v in [m.x, m.y, m.z, m.t] { for c in <[f32; 3]>::from(v) { put(c); } } }
            for v in p.pos.iter().chain(&p.nor) { for c in <[f32; 3]>::from(*v) { put(c); } }
            for v in &p.uv { put(v[0]); put(v[1]); }
            for v in &p.weights { for c in v { put(*c); } }
        }
        for p in &self.parts {
            for j in p.joints.iter().flatten() { out.extend_from_slice(&j.to_le_bytes()); }
            for t in p.tri.iter().flatten() { out.extend_from_slice(&t.to_le_bytes()); }
        }
        for m in &self.morphs {
            for (p, i, v) in &m.moves { for n in [*p, *i] { out.extend_from_slice(&n.to_le_bytes()); } for c in <[f32; 3]>::from(*v) { out.extend_from_slice(&c.to_le_bytes()); } }
            for (l, a) in &m.shows { out.extend_from_slice(&l.to_le_bytes()); out.extend_from_slice(&a.to_le_bytes()); }
        }
        let mut z = flate2::write::ZlibEncoder::new(b"MOON3D1\n".to_vec(), flate2::Compression::new(5));
        z.write_all(&out)?;
        let mut out = z.finish()?;
        // the numbers' length, then the pictures as they came: packed already
        let n = out.len() as u64;
        for t in &self.textures { out.extend_from_slice(&t.file); }
        out.extend_from_slice(&n.to_le_bytes());
        Ok(out)
    }
    pub fn unpack(data: &[u8]) -> io::Result<Model> {
        let bad = || io::Error::other("a 3D model in the drawing is damaged");
        if !data.starts_with(b"MOON3D1\n") || data.len() < 16 { return Err(bad()) }
        let end = u64::from_le_bytes(data[data.len() - 8..].try_into().map_err(|_| bad())?) as usize;
        if end < 8 || end > data.len() - 8 { return Err(bad()) }
        let mut raw = vec![];
        flate2::read::ZlibDecoder::new(&data[8..end]).take(2_000_000_000).read_to_end(&mut raw)?;
        let n = raw.get(..4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).ok_or_else(bad)?;
        let head: Head = serde_json::from_slice(raw.get(4..4 + n).ok_or_else(bad)?)?;
        let mut at = 4 + n;
        let mut take = |n: usize| -> io::Result<&[u8]> { let b = raw.get(at..at.checked_add(n).ok_or_else(bad)?).ok_or_else(bad)?; at += n; Ok(b) };
        let floats = |b: &[u8]| -> Vec<f32> { b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect() };
        let vecs = |f: &[f32]| -> Vec<V3> { f.chunks_exact(3).map(|c| v3(c[0], c[1], c[2])).collect() };
        let mut parts = vec![];
        for (n, _, look, bones) in &head.parts {
            let m = vecs(&floats(take(bones.len() * 48)?));
            let (pos, nor) = (vecs(&floats(take(n * 12)?)), vecs(&floats(take(n * 12)?)));
            let uv = floats(take(n * 8)?).chunks_exact(2).map(|c| [c[0], c[1]]).collect();
            let weights = floats(take(n * 16)?).chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect();
            parts.push(Part { pos, nor, uv, weights, look: *look, bones: bones.iter().zip(m.chunks_exact(4)).map(|(b, m)| (*b, M4 { x: m[0], y: m[1], z: m[2], t: m[3] })).collect(), ..Default::default() });
        }
        for (p, (n, t, ..)) in parts.iter_mut().zip(&head.parts) {
            p.joints = take(n * 8)?.chunks_exact(8).map(|c| std::array::from_fn(|i| u16::from_le_bytes([c[i * 2], c[i * 2 + 1]]))).collect();
            p.tri = take(t * 12)?.chunks_exact(12).map(|c| std::array::from_fn(|i| u32::from_le_bytes([c[i * 4], c[i * 4 + 1], c[i * 4 + 2], c[i * 4 + 3]]))).collect();
        }
        let mut morphs = vec![];
        for (name, kind, n, k) in head.morphs {
            let word = |c: &[u8], i: usize| [c[i], c[i + 1], c[i + 2], c[i + 3]];
            let (num, real) = (|c: &[u8], i: usize| u32::from_le_bytes(word(c, i)), |c: &[u8], i: usize| f32::from_le_bytes(word(c, i)));
            let moves = take(n.checked_mul(20).ok_or_else(bad)?)?.chunks_exact(20).map(|c| (num(c, 0), num(c, 4), v3(real(c, 8), real(c, 12), real(c, 16)))).collect();
            let shows = take(k.checked_mul(8).ok_or_else(bad)?)?.chunks_exact(8).map(|c| (num(c, 0), real(c, 4))).collect();
            morphs.push(Morph { name, kind, moves, shows });
        }
        let mut at = end;
        let mut textures = vec![];
        for n in &head.textures { let b = data.get(at..at + n).ok_or_else(bad)?; at += n; textures.push(b.to_vec()); }
        let textures: Vec<Texture> = rayon::iter::ParallelIterator::collect::<Option<Vec<_>>>(rayon::iter::ParallelIterator::map(rayon::iter::IntoParallelIterator::into_par_iter(textures), Texture::new)).ok_or_else(bad)?;
        let (bones, looks) = (head.bones.len(), head.looks.len());
        if head.bones.iter().enumerate().any(|(i, b)| b.parent.is_some_and(|p| p >= i) || b.follow.is_some_and(|f| f.0 >= bones) || b.twist.is_some_and(|t| t.of >= bones)) || looks == 0 || head.rig.as_ref().is_some_and(|r| !r.fits(bones)) { return Err(bad()) }
        for p in &mut parts { p.mend(bones, looks); }
        for m in &mut morphs { m.mend(&parts, looks); }
        Ok(Model { morphs, name: head.name, about: head.about, bones: head.bones, looks: head.looks, rig: head.rig, parts, textures, halves: vec![] })
    }
}

#[derive(Serialize, Deserialize)]
struct Head { name: String, #[serde(default)] about: String, bones: Vec<Bone>, looks: Vec<Look>, #[serde(default)] rig: Option<Rig>, textures: Vec<usize>, parts: Vec<(usize, usize, usize, Vec<usize>)>, #[serde(default)] morphs: Vec<(String, Kind, usize, usize)> }

impl Morph { fn mend(&mut self, parts: &[Part], looks: usize) { self.moves.retain(|(p, i, v)| v.finite() && parts.get(*p as usize).is_some_and(|p| (*i as usize) < p.pos.len())); self.shows.retain(|(l, a)| (*l as usize) < looks && a.is_finite()); } }

impl Part {
    /// Whatever the file said, every number points at something afterwards.
    fn mend(&mut self, bones: usize, looks: usize) {
        let n = self.pos.len();
        for p in &mut self.pos { if !p.finite() { *p = V3::ZERO; } }
        self.tri.retain(|t| t.iter().all(|i| (*i as usize) < n));
        if self.bones.is_empty() && bones > 0 { self.bones.push((0, M4::ID)); }
        self.bones.iter_mut().for_each(|b| if b.0 >= bones { b.0 = 0; });
        self.uv.resize(n, [0.; 2]);
        self.joints.resize(n, [0; 4]);
        self.weights.resize(n, [1., 0., 0., 0.]);
        let b = self.bones.len();
        for (j, w) in self.joints.iter_mut().zip(&mut self.weights) {
            for k in 0..4 { if j[k] as usize >= b || !w[k].is_finite() || w[k] < 0. { (j[k], w[k]) = (0, 0.); } }
            let s: f32 = w.iter().sum();
            if s > 1e-6 { for v in w.iter_mut() { *v /= s; } } else { *w = [1., 0., 0., 0.]; }
        }
        if self.nor.len() != n || self.nor.iter().any(|v| !v.finite()) { self.smooth(); }
        if self.look >= looks { self.look = 0; }
    }
    /// Normals from the triangles around each point.
    pub fn smooth(&mut self) {
        self.nor = vec![V3::ZERO; self.pos.len()];
        for t in &self.tri {
            let [a, b, c] = t.map(|i| self.pos[i as usize]);
            let f = (b - a).cross(c - a);
            for i in t { self.nor[*i as usize] += f; }
        }
        for v in &mut self.nor { *v = v.unit(); }
    }
}
/// The four strongest of a point's bones.
pub fn four(mut v: Vec<(u16, f32)>) -> ([u16; 4], [f32; 4]) {
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    // the four hold it whole: anything less draws the point toward the origin
    let sum: f32 = v.iter().take(4).map(|e| e.1).sum();
    if sum <= 1e-6 { return ([0; 4], [1., 0., 0., 0.]) }
    (std::array::from_fn(|i| v.get(i).map_or(0, |e| e.0)), std::array::from_fn(|i| v.get(i).map_or(0., |e| e.1 / sum)))
}
