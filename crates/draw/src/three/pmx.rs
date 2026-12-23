//! PMX and PMD, the models of MikuMikuDance: what most game studios and artists give their
//! characters out in. Left-handed there, a unit about 8 cm; here right-handed and in metres.

use super::math::*;
use super::model::*;

use rustc_hash::FxHashMap;

type R<T> = Result<T, String>;
const UNIT: f32 = 0.08;

struct Read<'a> { b: &'a [u8], at: usize }
impl<'a> Read<'a> {
    fn take(&mut self, n: usize) -> R<&'a [u8]> { let v = self.at.checked_add(n).and_then(|to| self.b.get(self.at..to)).ok_or("the file is cut short")?; self.at += n; Ok(v) }
    fn u8(&mut self) -> R<u8> { Ok(self.take(1)?[0]) }
    fn u16(&mut self) -> R<u16> { let b = self.take(2)?; Ok(u16::from_le_bytes([b[0], b[1]])) }
    fn i32(&mut self) -> R<i32> { let b = self.take(4)?; Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]])) }
    fn f32(&mut self) -> R<f32> { let v = f32::from_bits(self.i32()? as u32); Ok(if v.is_finite() { v } else { 0. }) }
    /// How many follow, each at least `size` long: no more than the file has room for.
    fn count(&mut self, size: usize) -> R<usize> { let n = self.i32()?; let n = usize::try_from(n).map_err(|_| "the file is broken")?; if n.saturating_mul(size) > self.b.len() - self.at { return Err("the file is cut short".into()) } Ok(n) }
    /// A place in some list; none when below nothing.
    fn index(&mut self, size: u8, whole: bool) -> R<Option<usize>> { Ok(match size {
        1 => { let v = self.u8()?; if whole { Some(v as usize) } else { usize::try_from(v as i8).ok() } }
        2 => { let v = self.u16()?; if whole { Some(v as usize) } else { usize::try_from(v as i16).ok() } }
        _ => usize::try_from(self.i32()?).ok() }) }
    fn v3(&mut self) -> R<V3> { Ok(v3(self.f32()?, self.f32()?, self.f32()?)) }
    /// A place or a direction, turned to look our way.
    fn way(&mut self) -> R<V3> { let v = self.v3()?; Ok(v3(v.x, v.y, -v.z)) }
    fn text(&mut self, wide: bool) -> R<String> {
        let n = self.count(1)?;
        let b = self.take(n)?;
        Ok(if wide { String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) } else { String::from_utf8_lossy(b).into_owned() }.trim_matches('\0').trim().to_string())
    }
    /// PMD's: so many bytes, up to the first nought.
    fn short(&mut self, n: usize) -> R<String> { let b = self.take(n)?; let b = &b[..b.iter().position(|c| *c == 0).unwrap_or(n)]; Ok(encoding_rs::SHIFT_JIS.decode(b).0.trim().to_string()) }
}

#[derive(Default)]
struct Mat { name: String, color: [f32; 4], both: bool, texture: Option<String>, tris: usize }
#[derive(Default)]
struct Point { pos: V3, nor: V3, uv: [f32; 2], hold: Vec<(u16, f32)> }
#[derive(Default)]
struct Raw { name: String, about: String, points: Vec<Point>, tri: Vec<[u32; 3]>, mats: Vec<Mat>, bones: Vec<(Bone, V3)>, morphs: Vec<Way> }
/// An expression as the file has it: its own points and materials, and others it is made of.
#[derive(Default)]
struct Way { name: String, kind: Kind, moves: Vec<(u32, V3)>, shows: Vec<(Option<usize>, bool, f32)>, of: Vec<(usize, f32)> }

pub fn read(bytes: &[u8], beside: &dyn Fn(&str) -> Option<Vec<u8>>) -> R<Model> { build(if bytes.starts_with(b"PMX ") { pmx(bytes)? } else { pmd(bytes)? }, beside) }

fn pmx(bytes: &[u8]) -> R<Raw> {
    let mut r = Read { b: bytes, at: 4 };
    if !(1.99..2.2).contains(&r.f32()?) { return Err("a PMX of a version this doesn't read".into()) }
    let n = r.u8()? as usize;
    let g = r.take(n)?;
    let &[enc, more, vs, ts, ms, bs, fs, ..] = g else { return Err("the file is broken".into()) };
    let wide = enc == 0;
    let mut o = Raw::default();
    let (jp, en) = (r.text(wide)?, r.text(wide)?);
    o.name = if jp.is_empty() { en } else { jp };
    let (jp, en) = (r.text(wide)?, r.text(wide)?);
    o.about = if jp.is_empty() { en } else { jp };
    let n = r.count(38)?;
    o.points.reserve(n);
    for _ in 0..n {
        let (pos, nor) = (r.way()? * UNIT, r.way()?);
        let uv = [r.f32()?, r.f32()?];
        r.take(more as usize * 16)?;
        let mut hold: Vec<(u16, f32)> = vec![];
        let kind = r.u8()?;
        let bone = |r: &mut Read| -> R<u16> { Ok(r.index(bs, false)?.map_or(0, |b| b.min(u16::MAX as usize) as u16)) };
        match kind {
            0 => hold.push((bone(&mut r)?, 1.)),
            1 | 3 => { let (a, b, w) = (bone(&mut r)?, bone(&mut r)?, r.f32()?); hold = vec![(a, w), (b, 1. - w)]; if kind == 3 { r.take(36)?; } }
            2 | 4 => { let b = [bone(&mut r)?, bone(&mut r)?, bone(&mut r)?, bone(&mut r)?]; for b in b { hold.push((b, r.f32()?)); } }
            _ => return Err("the file is broken".into()),
        }
        r.take(4)?;
        o.points.push(Point { pos, nor, uv, hold });
    }
    let n = r.count(vs as usize)?;
    for _ in 0..n / 3 { let mut t = [0u32; 3]; for v in &mut t { *v = r.index(vs, true)?.unwrap_or(0) as u32; } o.tri.push([t[0], t[2], t[1]]); }
    let n = r.count(4)?;
    let pics = (0..n).map(|_| r.text(wide)).collect::<R<Vec<_>>>()?;
    let n = r.count(60)?;
    for _ in 0..n {
        let (jp, en) = (r.text(wide)?, r.text(wide)?);
        let color = [r.f32()?, r.f32()?, r.f32()?, r.f32()?];
        r.take(28)?;
        let flags = r.u8()?;
        r.take(20)?;
        let texture = r.index(ts, false)?.and_then(|i| pics.get(i).cloned());
        r.index(ts, false)?;
        r.u8()?;
        if r.u8()? == 0 { r.index(ts, false)?; } else { r.u8()?; }
        r.text(wide)?;
        o.mats.push(Mat { name: if jp.is_empty() { en } else { jp }, color, both: flags & 1 != 0, texture, tris: r.i32()?.max(0) as usize / 3 });
    }
    let n = r.count(20)?;
    for _ in 0..n {
        let (jp, en) = (r.text(wide)?, r.text(wide)?);
        let at = r.way()? * UNIT;
        let parent = r.index(bs, false)?.filter(|p| *p < n);
        r.i32()?;
        let f = r.u16()?;
        if f & 1 != 0 { r.index(bs, false)?; } else { r.take(12)?; }
        let follow = if f & 0x300 != 0 { let (b, k) = (r.index(bs, false)?, r.f32()?); b.filter(|b| f & 0x100 != 0 && *b < n).map(|b| (b, k)) } else { None };
        if f & 0x400 != 0 { r.take(12)?; }
        if f & 0x800 != 0 { r.take(24)?; }
        if f & 0x2000 != 0 { r.take(4)?; }
        if f & 0x20 != 0 { r.index(bs, false)?; r.take(8)?; let k = r.count(2)?; for _ in 0..k { r.index(bs, false)?; if r.u8()? != 0 { r.take(24)?; } } }
        o.bones.push((Bone { name: if jp.is_empty() { en } else { jp }, parent, follow, ..Bone::default() }, at));
    }
    // what comes now is not needed to stand there: a file broken here is still a figure
    let _ = rest(&mut r, &mut o, wide, [vs, ts, ms, bs, fs, g.get(7).copied().unwrap_or(bs)]);
    Ok(o)
}
fn rest(r: &mut Read, o: &mut Raw, wide: bool, [vs, ts, ms, bs, fs, rs]: [u8; 6]) -> R<()> {
    let _ = ts;
    let n = r.count(14)?;
    for _ in 0..n {
        let (jp, en) = (r.text(wide)?, r.text(wide)?);
        let kind = match r.u8()? { 1 => Kind::Brow, 2 => Kind::Eye, 3 => Kind::Mouth, _ => Kind::Other };
        let mut w = Way { name: if jp.is_empty() { en } else { jp }, kind, ..Way::default() };
        let t = r.u8()?;
        let k = r.count(1)?;
        for _ in 0..k { match t {
            0 | 9 => { let (i, v) = (r.index(fs, false)?, r.f32()?); if let (0, Some(i)) = (t, i) { w.of.push((i, v)); } }
            1 => { let (i, v) = (r.index(vs, true)?, r.way()?); if let Some(i) = i { w.moves.push((i as u32, v * UNIT)); } }
            2 => { r.index(bs, false)?; r.take(28)?; }
            3..=7 => { r.index(vs, true)?; r.take(16)?; }
            8 => { let i = r.index(ms, false)?; let add = r.u8()? == 1; r.take(12)?; let a = r.f32()?; r.take(96)?; w.shows.push((i, add, a)); }
            _ => { r.index(rs, false)?; r.take(25)?; }
        } }
        o.morphs.push(w);
    }
    // the frames its own program lists things in
    let n = r.count(9)?;
    for _ in 0..n { r.text(wide)?; r.text(wide)?; r.u8()?; let k = r.count(2)?; for _ in 0..k { if r.u8()? == 0 { r.index(bs, false)?; } else { r.index(fs, false)?; } } }
    // the solid bodies: those that swing carry hair and clothes
    let n = r.count(60)?;
    for _ in 0..n {
        r.text(wide)?; r.text(wide)?;
        let b = r.index(bs, false)?;
        r.take(1 + 2 + 1 + 12 + 12 + 12 + 20)?;
        if r.u8()? != 0 && let Some(b) = b.and_then(|b| o.bones.get_mut(b)) { b.0.loose = !["胸", "乳"].iter().any(|k| b.0.name.contains(k)); }
    }
    Ok(())
}

fn pmd(bytes: &[u8]) -> R<Raw> {
    let mut r = Read { b: bytes, at: 7 };
    let mut o = Raw { name: r.short(20)?, about: r.short(256)?, ..Raw::default() };
    let n = r.count(38)?;
    for _ in 0..n { let (pos, nor, uv) = (r.way()? * UNIT, r.way()?, [r.f32()?, r.f32()?]); let (a, b, w) = (r.u16()?, r.u16()?, r.u8()? as f32 / 100.); r.u8()?; o.points.push(Point { pos, nor, uv, hold: vec![(a, w), (b, 1. - w)] }); }
    let n = r.count(2)?;
    for _ in 0..n / 3 { let t = [r.u16()? as u32, r.u16()? as u32, r.u16()? as u32]; o.tri.push([t[0], t[2], t[1]]); }
    let n = r.count(70)?;
    for i in 0..n {
        let color = [r.f32()?, r.f32()?, r.f32()?, r.f32()?];
        r.take(30)?;
        let tris = r.i32()?.max(0) as usize / 3;
        // "skin.bmp*shine.sph": the first is the skin
        let t = r.short(20)?;
        let t = t.split('*').find(|t| !t.is_empty() && !matches!(t.rsplit('.').next().map(str::to_lowercase).as_deref(), Some("sph" | "spa"))).map(str::to_string);
        o.mats.push(Mat { name: (i + 1).to_string(), color, both: color[3] < 1., texture: t, tris });
    }
    let n = r.u16()? as usize;
    for _ in 0..n { let name = r.short(20)?; let p = r.u16()? as usize; r.take(5)?; let at = r.way()? * UNIT; o.bones.push((Bone { name, parent: (p < n).then_some(p), ..Bone::default() }, at)); }
    let mut faces = || -> R<()> {
        let n = r.u16()?;
        for _ in 0..n { r.take(4)?; let k = r.u8()? as usize; r.take(6 + k * 2)?; }
        let n = r.u16()?;
        let mut base: Vec<u32> = vec![];
        for _ in 0..n {
            let name = r.short(20)?;
            let k = r.count(16)?;
            let kind = r.u8()?;
            let v = (0..k).map(|_| Ok((r.i32()?.max(0) as u32, r.way()? * UNIT))).collect::<R<Vec<_>>>()?;
            // the first lists the points, the others count in it
            if kind == 0 { base = v.iter().map(|v| v.0).collect(); continue }
            o.morphs.push(Way { name, kind: match kind { 1 => Kind::Brow, 2 => Kind::Eye, 3 => Kind::Mouth, _ => Kind::Other }, moves: v.iter().filter_map(|(i, d)| Some((*base.get(*i as usize)?, *d))).collect(), ..Way::default() });
        }
        Ok(())
    };
    let _ = faces();
    Ok(o)
}

/// Bones after those they hang on, and, where it can be, after those they follow. New places by old.
fn order(b: &[(Bone, V3)]) -> Vec<usize> {
    let mut out = vec![];
    let mut done = vec![0u8; b.len()];
    for i in 0..b.len() {
        let mut stack = vec![i];
        while let Some(&k) = stack.last() {
            if done[k] == 2 { stack.pop(); continue }
            done[k] = 1;
            match b[k].0.parent.into_iter().chain(b[k].0.follow.map(|f| f.0)).find(|d| done[*d] == 0) { Some(d) => stack.push(d), None => { done[k] = 2; out.push(k); stack.pop(); } }
        }
    }
    out
}

fn build(mut o: Raw, beside: &dyn Fn(&str) -> Option<Vec<u8>>) -> R<Model> {
    let by_name: FxHashMap<String, usize> = o.bones.iter().enumerate().rev().map(|(i, b)| (b.0.name.clone(), i)).collect();
    let find = |n: &str| by_name.get(n).copied();
    // its middle bone lies anywhere between the knees and the navel; one turns about the hips
    if let (Some(c), Some(l), Some(r)) = (find("センター"), find("左足"), find("右足")) { o.bones[c].1 = (o.bones[l].1 + o.bones[r].1) / 2.; }
    for side in ["左", "右"] {
        let limb = |n: &str| find(&format!("{side}{n}"));
        // the toes the skin hangs on, not those one aims with
        if limb("足先EX").is_some() && let Some(i) = limb("つま先") { o.bones[i].0.name.push_str(" (IK)"); }
        for (twist, of, from, to, over) in [("腕捩", "腕", "腕", "ひじ", true), ("手捩", "手首", "ひじ", "手首", false)] {
            let (Some(t), Some(of), Some(a), Some(b)) = (limb(twist), limb(of), limb(from), limb(to)) else { continue };
            if o.bones[t].0.parent == Some(a) && o.bones[b].0.parent == Some(t) { let axis = (o.bones[b].1 - o.bones[a].1).unit(); o.bones[t].0.twist = Some(Twist { of, axis, over }); }
        }
    }
    let order = order(&o.bones);
    let mut place = vec![0usize; o.bones.len()];
    for (new, old) in order.iter().enumerate() { place[*old] = new; }
    let mut bones: Vec<Bone> = vec![];
    for (new, old) in order.iter().enumerate() {
        let (b, at) = &o.bones[*old];
        // two that hang on each other: the first of them on nothing
        let parent = b.parent.filter(|p| place[*p] < new);
        bones.push(Bone { parent: parent.map(|p| place[p]), t: *at - parent.map_or(V3::ZERO, |p| o.bones[p].1), follow: b.follow.filter(|f| f.0 != *old).map(|f| (place[f.0], f.1)), twist: b.twist.map(|t| Twist { of: place[t.of], ..t }), ..b.clone() });
    }
    if bones.is_empty() { bones.push(Bone::default()); o.bones.push(Default::default()); place.push(0); }

    // the pictures, each once, side by side
    let mut names: Vec<String> = vec![];
    for m in &o.mats { if let Some(t) = &m.texture && m.tris > 0 && !names.contains(t) { names.push(t.clone()); } }
    let files: Vec<Option<Vec<u8>>> = names.iter().map(|n| beside(&n.replace('\\', "/"))).collect();
    let made: Vec<Option<Texture>> = { use rayon::prelude::*; files.into_par_iter().map(|f| f.and_then(Texture::new)).collect() };
    let mut textures = vec![];
    let mut of: FxHashMap<String, (usize, (f32, f32))> = FxHashMap::default();
    for (n, t) in names.into_iter().zip(made) { if let Some(t) = t { of.insert(n, (textures.len(), t.clearness())); textures.push(t); } }

    let (mut looks, mut parts) = (vec![], vec![]);
    let mut went: FxHashMap<u32, Vec<(u32, u32)>> = FxHashMap::default();
    let moving: rustc_hash::FxHashSet<u32> = o.morphs.iter().flat_map(|m| m.moves.iter().map(|v| v.0)).collect();
    let mut from = 0;
    for m in &o.mats {
        let tri = &o.tri[from.min(o.tri.len())..(from + m.tris).min(o.tri.len())];
        from += m.tris;
        let t = m.texture.as_ref().and_then(|t| of.get(t));
        let (clear, half) = t.map_or((0., 0.), |t| t.1);
        // a texture some of which is clear cuts holes; one that is thin is seen through
        let through = m.color[3] < 0.99 || half > 0.012;
        looks.push(Look { name: m.name.clone(), color: m.color, texture: t.map(|t| t.0), cut: (!through && clear > 0.0005).then_some(0.5), clear: through, both_sides: m.both, ..Look::default() });
        let mut p = Part { look: looks.len() - 1, ..Part::default() };
        let mut had: FxHashMap<u32, u32> = FxHashMap::default();
        let mut hang: FxHashMap<u16, u16> = FxHashMap::default();
        for t in tri {
            if t.iter().any(|i| *i as usize >= o.points.len()) { continue }
            p.tri.push(t.map(|i| *had.entry(i).or_insert_with(|| {
                let q = &o.points[i as usize];
                let n = p.pos.len() as u32;
                if moving.contains(&i) { went.entry(i).or_default().push((parts.len() as u32, n)); }
                p.pos.push(q.pos);
                p.nor.push(q.nor);
                p.uv.push(q.uv);
                let (j, w) = four(q.hold.iter().filter(|h| h.1 > 0.).map(|(b, w)| { let b = if (*b as usize) < place.len() { *b } else { 0 }; let k = hang.len() as u16; (*hang.entry(b).or_insert(k), *w) }).collect());
                p.joints.push(j);
                p.weights.push(w);
                n
            })));
        }
        let mut list: Vec<(u16, u16)> = hang.into_iter().map(|(b, k)| (k, b)).collect();
        list.sort_unstable();
        p.bones = list.iter().map(|(_, b)| { let b = *b as usize; (place[b], M4::of(-o.bones[b].1, Quat::ID, V3::ONE)) }).collect();
        parts.push(p);
    }
    // each expression whole: those made of others take their points
    let morphs = o.morphs.iter().map(|m| {
        let mut out = Morph { name: m.name.clone(), kind: m.kind, ..Morph::default() };
        for (w, k) in std::iter::once((m, 1.)).chain(m.of.iter().filter_map(|(i, k)| Some((o.morphs.get(*i)?, *k)))) {
            for (i, v) in &w.moves { for (p, n) in went.get(i).into_iter().flatten() { out.moves.push((*p, *n, *v * k)); } }
            for (l, add, a) in &w.shows { for i in l.map_or(0..o.mats.len(), |l| l..(l + 1).min(o.mats.len())) { let d = if *add { *a } else { o.mats[i].color[3] * (a - 1.) } * k; if d.abs() > 1e-4 { out.shows.push((i as u32, d)); } } }
        }
        out
    }).filter(|m| !m.moves.is_empty() || !m.shows.is_empty()).collect();
    Ok(Model { name: o.name, about: o.about.replace("\r\n", "\n"), bones, parts, looks, textures, morphs, ..Model::default() })
}

/// A small figure of boxes as such a file, for trying: `bones` its names, parents and places.
#[cfg(test)]
pub fn sample() -> Vec<u8> {
    let mut o = b"PMX ".to_vec();
    let f = |o: &mut Vec<u8>, v: &[f32]| for v in v { o.extend(v.to_le_bytes()); };
    let i = |o: &mut Vec<u8>, v: i32| o.extend(v.to_le_bytes());
    let t = |o: &mut Vec<u8>, s: &str| { let b: Vec<u8> = s.encode_utf16().flat_map(u16::to_le_bytes).collect(); o.extend((b.len() as i32).to_le_bytes()); o.extend(b); };
    f(&mut o, &[2.]);
    o.extend([8, 0, 0, 2, 1, 1, 2, 1, 1]);
    for s in ["人形", "Doll", "作者", ""] { t(&mut o, s); }
    let mut b: Vec<(String, i32, [f32; 3], Option<(i32, f32)>)> = vec![("全ての親".into(), -1, [0., 0., 0.], None), ("センター".into(), 0, [0., 8., 0.], None), ("下半身".into(), 1, [0., 12., 0.], None), ("上半身".into(), 1, [0., 12.2, 0.], None), ("上半身2".into(), 3, [0., 14., 0.], None), ("首".into(), 4, [0., 16.8, 0.], None), ("頭".into(), 5, [0., 17.6, 0.], None)];
    for (s, x) in [("左", 1.), ("右", -1.)] {
        let n = b.len() as i32;
        // the copy that carries the leg's skin comes first in the file, though it follows
        for (name, p, at, g) in [("足D", 2, [0.9, 11.4, 0.], Some((n + 7, 1.))), ("肩", 4, [0.4, 16.2, 0.], None), ("腕", n + 1, [1.4, 16.2, 0.], None), ("腕捩", n + 2, [2.4, 15.4, 0.], None), ("ひじ", n + 3, [3.3, 14.6, 0.], None), ("手捩", n + 4, [4.1, 13.9, 0.], None), ("手首", n + 5, [4.9, 13.2, 0.], None), ("足", 2, [0.9, 11.4, 0.], None), ("ひざ", n + 7, [0.9, 6.2, 0.], None), ("足首", n + 8, [0.9, 1.2, 0.], None), ("つま先", n + 9, [0.9, 0.2, -1.4], None)] { b.push((format!("{s}{name}"), p, [at[0] * x, at[1], at[2]], g)); }
    }
    b.push(("髪".into(), 6, [0., 18., 0.8], None));
    // a cube to every bone
    let half = 0.3f32;
    i(&mut o, b.len() as i32 * 8);
    for (n, (_, _, p, _)) in b.iter().enumerate() { for c in 0..8 { let d: [f32; 3] = std::array::from_fn(|k| if c >> k & 1 == 1 { half } else { -half }); f(&mut o, &[p[0] + d[0], p[1] + d[1], p[2] + d[2], d[0], d[1], d[2], 0.5, 0.5]); o.push(0); o.extend((n as i16).to_le_bytes()); f(&mut o, &[1.]); } }
    // clockwise from outside, as there
    const CUBE: [[u16; 3]; 12] = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
    i(&mut o, b.len() as i32 * 36);
    for n in 0..b.len() as u16 { for v in CUBE.iter().flatten() { o.extend((n * 8 + v).to_le_bytes()); } }
    i(&mut o, 1);
    t(&mut o, "tex\\肌.png");
    i(&mut o, 2);
    for (name, a, n) in [("肌", 1f32, b.len() as i32 * 36 - 36), ("照れ", 0., 36)] { t(&mut o, name); t(&mut o, ""); f(&mut o, &[0.5, 1., 1., a, 0., 0., 0., 0., 0.4, 0.4, 0.4]); o.push(0); f(&mut o, &[0.; 5]); o.extend([0, 255, 0, 1, 0]); t(&mut o, ""); i(&mut o, n); }
    i(&mut o, b.len() as i32);
    for (n, p, at, g) in &b { t(&mut o, n); t(&mut o, ""); f(&mut o, at); o.extend((*p as i16).to_le_bytes()); i(&mut o, 0); o.extend((if g.is_some() { 0x11eu16 } else { 0x1e }).to_le_bytes()); f(&mut o, &[0.; 3]); if let Some((b, k)) = g { o.extend((*b as i16).to_le_bytes()); f(&mut o, &[*k]); } }
    i(&mut o, 3);
    t(&mut o, "あ"); t(&mut o, ""); o.extend([3, 1]); i(&mut o, 1); o.extend(48u16.to_le_bytes()); f(&mut o, &[0., 1., -2.]);
    t(&mut o, "笑い"); t(&mut o, ""); o.extend([2, 0]); i(&mut o, 1); o.push(0); f(&mut o, &[0.5]);
    t(&mut o, "照れ"); t(&mut o, ""); o.extend([4, 8]); i(&mut o, 1); o.extend([1, 1]); f(&mut o, &[0., 0., 0., 1.]); f(&mut o, &[0.; 24]);
    i(&mut o, 0);
    i(&mut o, 1);
    t(&mut o, "髪"); t(&mut o, ""); o.extend((b.len() as i16 - 1).to_le_bytes()); o.extend([0, 0, 0, 0]); f(&mut o, &[0.; 14]); o.push(1);
    i(&mut o, 0);
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::rig::Role;
    use super::super::{Kept, pose::Pose};
    fn png() -> Vec<u8> { let mut v = vec![]; let mut e = ::png::Encoder::new(&mut v, 1, 1); e.set_color(::png::ColorType::Rgb); let mut w = e.write_header().unwrap(); w.write_image_data(&[200, 100, 50]).unwrap(); w.finish().unwrap(); v }
    fn doll() -> Model { open("人形.pmx", &sample(), &|n| (n == "tex/肌.png").then(png)).unwrap() }
    #[test]
    fn a_dancer_stands_up_looking_at_us() {
        let m = doll();
        let rig = m.rig.as_ref().expect("a figure");
        assert_eq!((m.name.as_str(), m.about.as_str(), m.textures.len(), m.looks[0].texture), ("人形", "作者", 1, Some(0)));
        let p = m.places(&[]);
        let at = |r: Role| p[rig.get(r).unwrap()].t;
        assert!(at(Role::HAND).x > 0.3 && at(Role::HAND.right()).x < -0.3, "its left is on our right");
        assert!(at(Role::TOES).z > at(Role::FOOT).z + 0.05, "toes toward us");
        assert!((at(Role::HIPS).y - at(Role::UPPER_LEG).y).abs() < 1e-3 && m.reach(&p).0.y.abs() < 1e-3);
        // outside out
        for q in &m.parts { for t in &q.tri { let [a, b, c] = t.map(|i| q.pos[i as usize]); assert!((b - a).cross(c - a).dot(q.nor[t[0] as usize] + q.nor[t[1] as usize] + q.nor[t[2] as usize]) > 0.); } }
        assert_eq!(m.bones.iter().filter(|b| b.loose).map(|b| b.name.as_str()).collect::<Vec<_>>(), ["髪"]);
        assert_eq!(m.morphs.iter().map(|k| (k.name.as_str(), k.kind, k.moves.len(), k.shows.len())).collect::<Vec<_>>(), [("あ", Kind::Mouth, 1, 0), ("笑い", Kind::Eye, 1, 0), ("照れ", Kind::Other, 0, 1)]);
        assert!((m.morphs[1].moves[0].2 - v3(0., 0.5, 1.) * UNIT).len() < 1e-6);
    }
    #[test]
    fn what_follows_a_leg_goes_with_it_and_a_twist_winds_along_the_arm() {
        let k = Kept::new(doll());
        let (m, body) = (&k.model, k.body());
        let by = |n: &str| m.bones.iter().position(|b| b.name == n).unwrap();
        let mut p = Pose { turns: k.stance.pose(m, &m.rest()), shift: V3::ZERO };
        let was = body.posed(&p);
        for (a, b) in was.places.iter().zip(m.places(&[])) { assert!((a.t - b.t).len() < 1e-4); }
        body.turn(&mut p, by("左足"), Quat::about(V3::X, -1.));
        let now = body.posed(&p);
        assert!((now.places[by("左足D")].y - now.places[by("左足")].y).len() < 1e-4 && (now.places[by("左足D")].y - was.places[by("左足D")].y).len() > 0.5);
        let axis = m.bones[by("左手捩")].twist.unwrap().axis;
        body.turn(&mut p, by("左手首"), Quat::about(axis, 1.));
        let then = body.posed(&p);
        let turned = |a: &super::super::pose::Posed, b: &super::super::pose::Posed, n: &str| (a.turned[by(n)] * b.turned[by(n)].inv()).angle();
        assert!((turned(&then, &now, "左手首") - 1.).abs() < 1e-3 && (turned(&then, &now, "左手捩") - 1.).abs() < 1e-3 && turned(&then, &now, "左ひじ") < 1e-3);
        body.turn(&mut p, by("左腕"), Quat::about((m.places(&[])[by("左ひじ")].t - m.places(&[])[by("左腕")].t).unit(), 1.));
        let last = body.posed(&p);
        assert!(turned(&last, &then, "左腕") < 1e-2 && (turned(&last, &then, "左腕捩") - 1.).abs() < 1e-2, "{} {}", turned(&last, &then, "左腕"), turned(&last, &then, "左腕捩"));
        // taken by the copy, the leg itself comes; hair taken bends alone
        let mut q = p.clone();
        body.pull(&mut q, by("左足D"), v3(0., -0.4, 0.), v3(0.4, 0.6, 0.3), &[], true);
        assert!(q.turns[by("左足")] != p.turns[by("左足")] && q.turns[by("左足D")] == p.turns[by("左足D")]);
        let mut q = p.clone();
        body.pull(&mut q, by("髪"), v3(0., 0.1, 0.), v3(1., 1.4, 0.), &[], true);
        assert_eq!(q.turns.iter().zip(&p.turns).enumerate().filter(|(_, (a, b))| a != b).map(|(i, _)| i).collect::<Vec<_>>(), [by("髪")]);
    }
    #[test]
    fn it_is_kept_whole_and_a_broken_one_harms_nothing() {
        let m = doll();
        let n = Model::unpack(&m.pack().unwrap()).unwrap();
        assert_eq!((&n.bones, n.morphs.len(), &n.morphs[0].moves, &n.morphs[2].shows), (&m.bones, 3, &m.morphs[0].moves, &m.morphs[2].shows));
        let s = sample();
        for cut in (0..s.len()).step_by(97) { let _ = open("a.pmx", &s[..cut], &|_| None); }
        for i in (0..s.len()).step_by(31) { let mut b = s.clone(); b[i] ^= 0xff; let _ = open("a.pmx", &b, &|_| None); }
    }
}
