//! Photoshop's brush files (.abr): the old ones (1, 2) and those since version 7 (6 and up), whose
//! tips lie in a `samp` block and their names and settings in a `desc` one.

use crate::brush::{Brush, Tip};
use crate::stamp::Stamp;
use std::collections::HashMap;

/// A brush and its tip; round ones have none.
pub struct Found { pub brush: Brush, pub stamp: Option<Stamp> }

struct R<'a> { d: &'a [u8], at: usize }
impl<'a> R<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> { let s = self.d.get(self.at..self.at.checked_add(n)?)?; self.at += n; Some(s) }
    fn u8(&mut self) -> Option<u8> { Some(self.take(1)?[0]) }
    fn u16(&mut self) -> Option<u16> { Some(u16::from_be_bytes(self.take(2)?.try_into().ok()?)) }
    fn u32(&mut self) -> Option<u32> { Some(u32::from_be_bytes(self.take(4)?.try_into().ok()?)) }
    fn f64(&mut self) -> Option<f64> { Some(f64::from_be_bytes(self.take(8)?.try_into().ok()?)) }
    fn text(&mut self) -> Option<String> { let n = self.u32()? as usize; let b = self.take(n.checked_mul(2)?)?; let v: Vec<u16> = b.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect(); Some(String::from_utf16_lossy(&v).trim_end_matches('\0').to_string()) }
    /// A key: its letters, or four of them when it says no length.
    fn key(&mut self) -> Option<String> { let n = self.u32()? as usize; Some(String::from_utf8_lossy(self.take(if n == 0 { 4 } else { n })?).into_owned()) }
    /// Where it is, how deep, how packed, and its rows as 8 bits.
    fn picture(&mut self) -> Option<(usize, usize, Vec<u8>)> {
        let (t, l, b, r) = (self.u32()? as i32, self.u32()? as i32, self.u32()? as i32, self.u32()? as i32);
        let (w, h) = (r.checked_sub(l)?, b.checked_sub(t)?);
        if !(1..=8192).contains(&w) || !(1..=8192).contains(&h) { return None }
        let (w, h) = (w as usize, h as usize);
        let (depth, packed) = (self.u16()? as usize, self.u8()?);
        let line = w * depth.div_ceil(8);
        let raw = if packed == 0 { self.take(line * h)?.to_vec() } else {
            let long: Vec<usize> = (0..h).map(|_| self.u16().map(|v| v as usize)).collect::<Option<_>>()?;
            let mut out = Vec::with_capacity(line * h);
            for n in long {
                let mut p = R { d: self.take(n)?, at: 0 };
                let end = out.len() + line;
                while out.len() < end {
                    match p.u8()? as i8 { -128 => {} c if c >= 0 => out.extend_from_slice(p.take(c as usize + 1)?), c => { let v = p.u8()?; out.resize(out.len() + (1 - c as i32) as usize, v); } }
                }
                out.truncate(end);
            }
            out
        };
        Some((w, h, if depth == 16 { raw.chunks(2).map(|c| c[0]).collect() } else { raw }))
    }
}

/// A piece of a descriptor.
#[derive(Debug)]
enum D { Obj(Vec<(String, D)>), List(Vec<D>), Num(f64), Text(String), Flag(bool), Other }
impl D {
    fn get(&self, k: &str) -> Option<&D> { if let D::Obj(v) = self { v.iter().find(|(n, _)| n == k).map(|(_, d)| d) } else { None } }
    fn num(&self, k: &str) -> Option<f64> { if let Some(D::Num(n)) = self.get(k) { Some(*n) } else { None } }
    fn flag(&self, k: &str) -> bool { matches!(self.get(k), Some(D::Flag(true))) }
    fn text(&self, k: &str) -> Option<&str> { if let Some(D::Text(t)) = self.get(k) { Some(t) } else { None } }
}
fn object(r: &mut R, deep: usize) -> Option<D> {
    if deep > 24 { return None }
    r.text()?; r.key()?;
    let n = r.u32()?;
    let mut v = vec![];
    for _ in 0..n { let k = r.key()?; let d = piece(r, deep + 1)?; v.push((k, d)); }
    Some(D::Obj(v))
}
fn piece(r: &mut R, deep: usize) -> Option<D> {
    if deep > 24 { return None }
    let kind: [u8; 4] = r.take(4)?.try_into().ok()?;
    Some(match &kind {
        b"Objc" | b"GlbO" => object(r, deep)?,
        b"VlLs" => { let n = r.u32()?; let mut v = vec![]; for _ in 0..n { v.push(piece(r, deep + 1)?); } D::List(v) }
        b"doub" => D::Num(r.f64()?),
        b"UntF" => { r.take(4)?; D::Num(r.f64()?) }
        b"UnFl" => { r.take(4)?; let n = r.u32()? as usize; r.take(n.checked_mul(8)?)?; D::Other }
        b"TEXT" => D::Text(r.text()?),
        b"enum" => { r.key()?; r.key()?; D::Other }
        b"long" => D::Num(r.u32()? as i32 as f64),
        b"comp" => { r.take(8)?; D::Other }
        b"bool" => D::Flag(r.u8()? != 0),
        b"type" | b"GlbC" => { r.text()?; r.key()?; D::Other }
        b"tdta" | b"alis" => { let n = r.u32()? as usize; r.take(n)?; D::Other }
        _ => return None,
    })
}

fn made(name: String, stamp: Option<Stamp>, size: f32, spacing: f32) -> Found {
    let tip = if stamp.is_some() { Tip::Picture } else { Tip::Round };
    Found { brush: Brush { name, tip, size: size.clamp(1., 1000.), spacing: spacing.clamp(0.01, 3.), size_min: 0.3, smooth: 0.15, ..Brush::default() }, stamp }
}

pub fn read(data: &[u8], base: &str) -> Result<Vec<Found>, String> { crate::safely(|| found(data, base)) }
fn found(data: &[u8], base: &str) -> Result<Vec<Found>, String> {
    let mut r = R { d: data, at: 0 };
    let out = match r.u16() {
        Some(1 | 2) => old(data, base),
        Some(6..=10) => new(data, base),
        _ => return Err("this is no Photoshop brush file".into()),
    }.unwrap_or_default();
    if out.is_empty() { return Err("there is no brush in it that can be read".into()) }
    Ok(out)
}

fn old(data: &[u8], base: &str) -> Option<Vec<Found>> {
    let mut r = R { d: data, at: 0 };
    let (version, n) = (r.u16()?, r.u16()?);
    let mut out = vec![];
    for i in 0..n {
        let (Some(kind), Some(size)) = (r.u16(), r.u32()) else { break };
        let next = r.at + size as usize;
        let mut one = || -> Option<Found> {
            let name = |s: Option<String>| s.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| format!("{base} {}", i + 1));
            if kind == 1 {
                r.u32()?;
                let (spacing, size, round, angle, hard) = (r.u16()?, r.u16()?, r.u16()?, r.u16()? as i16, r.u16()?);
                let mut f = made(name(None), None, size as f32, spacing as f32 / 100.);
                (f.brush.round, f.brush.angle, f.brush.hardness) = ((round as f32 / 100.).clamp(0.02, 1.), -angle as f32, hard as f32 / 100.);
                return Some(f)
            }
            r.u32()?;
            let spacing = r.u16()?;
            let title = if version == 2 { Some(r.text()?) } else { None };
            r.u8()?;
            r.take(8)?;
            let (w, h, a) = r.picture()?;
            Some(made(name(title), Stamp::new(w, h, &a), w.max(h) as f32, spacing as f32 / 100.))
        };
        out.extend(one());
        r.at = next;
    }
    Some(out)
}

fn new(data: &[u8], base: &str) -> Option<Vec<Found>> {
    let mut r = R { d: data, at: 0 };
    let (_, sub) = (r.u16()?, r.u16()?);
    let mut tips: Vec<(String, usize, usize, Vec<u8>)> = vec![];
    let mut desc = None;
    while r.at + 12 <= data.len() {
        if r.take(4)? != b"8BIM" { break }
        let kind: [u8; 4] = r.take(4)?.try_into().ok()?;
        let n = r.u32()? as usize;
        let end = (r.at + n).min(data.len());
        let mut b = R { d: &data[r.at..end], at: 0 };
        match &kind {
            b"samp" => while let Some(n) = b.u32() {
                let next = b.at + (n as usize).next_multiple_of(4);
                let mut one = || -> Option<_> {
                    let k = b.u8()? as usize;
                    let id = String::from_utf8_lossy(b.take(k)?).trim_end_matches('\0').to_string();
                    // what comes between is not told anywhere; its length depends on the kind of file
                    b.at += (if sub == 1 { 47 } else { 301 }) - 1 - k;
                    let (w, h, a) = b.picture()?;
                    Some((id, w, h, a))
                };
                tips.extend(one());
                if next <= b.at.min(next) && next >= b.d.len() { break }
                b.at = next;
            },
            b"desc" => { b.u32()?; desc = object(&mut b, 0); }
            _ => {}
        }
        r.at = end;
        if !n.is_multiple_of(4) && data.get(r.at..r.at + 4) != Some(b"8BIM") { r.at += 4 - n % 4; }
    }
    let mut by: HashMap<&str, &(String, usize, usize, Vec<u8>)> = tips.iter().map(|t| (t.0.as_str(), t)).collect();
    let mut out = vec![];
    if let Some(D::List(all)) = desc.as_ref().and_then(|d| d.get("Brsh")) {
        for (i, d) in all.iter().enumerate() {
            let Some(tip) = d.get("Brsh") else { continue };
            let name = d.text("Nm  ").filter(|s| !s.trim().is_empty()).map(|s| s.rsplit('=').next().unwrap_or(s).to_string()).unwrap_or_else(|| format!("{base} {}", i + 1));
            let sampled = tip.text("sampledData").and_then(|id| by.get(id).copied());
            if sampled.is_none() && tip.text("sampledData").is_some() { continue }
            let stamp = sampled.and_then(|(_, w, h, a)| Stamp::new(*w, *h, a));
            let size = tip.num("Dmtr").map(|v| v as f32).or(sampled.map(|s| s.1.max(s.2) as f32)).unwrap_or(30.);
            let spacing = tip.num("Spcn").unwrap_or(25.) as f32 / 100.;
            let mut f = made(name, stamp, size, spacing);
            let b = &mut f.brush;
            b.round = (tip.num("Rndn").unwrap_or(100.) as f32 / 100.).clamp(0.02, 1.);
            b.angle = -tip.num("Angl").unwrap_or(0.) as f32;
            if b.tip == Tip::Round { b.hardness = (tip.num("Hrdn").unwrap_or(100.) as f32 / 100.).clamp(0., 1.); }
            // chance, and what the pen's pressure does
            let part = |k: &str| d.get(k).map(|v| (v.num("bVTy").unwrap_or(0.) as i32, v.num("jitter").unwrap_or(0.) as f32 / 100., v.num("Mnm ").unwrap_or(0.) as f32 / 100.));
            if d.flag("useTipDynamics") {
                if let Some((by, jitter, least)) = part("szVr") { b.size_jitter = jitter; b.size_min = if by == 2 { least } else { 1. }; }
                if let Some((by, jitter, _)) = part("angleDynamics") { b.angle_jitter = jitter; b.follow = matches!(by, 6 | 7); }
            } else { b.size_min = 1.; }
            if d.flag("useScatter") { if let Some((_, jitter, _)) = part("scatterDynamics") { b.scatter = jitter.min(3.); } b.count = (d.num("Cnt ").unwrap_or(1.) as u32).clamp(1, 16); }
            if d.flag("usePaintDynamics") && let Some((by, _, least)) = part("opVr") { if by == 2 { b.opacity_min = least; } }
            if let Some(id) = tip.text("sampledData") { by.remove(id); }
            out.push(f);
        }
    }
    // tips nobody told anything about
    let left: Vec<_> = tips.iter().filter(|t| by.contains_key(t.0.as_str())).collect();
    if out.is_empty() { for (i, (_, w, h, a)) in left.into_iter().enumerate() { out.push(made(format!("{base} {}", i + 1), Stamp::new(*w, *h, a), w.max(h).to_owned() as f32, 0.25)); } }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn be(v: &mut Vec<u8>, n: u32) { v.extend(n.to_be_bytes()); }
    fn text(v: &mut Vec<u8>, s: &str) { let u: Vec<u16> = s.encode_utf16().chain([0]).collect(); be(v, u.len() as u32); for c in u { v.extend(c.to_be_bytes()); } }
    fn key(v: &mut Vec<u8>, k: &str) { if k.len() == 4 { be(v, 0); } else { be(v, k.len() as u32); } v.extend(k.as_bytes()); }
    fn picture(v: &mut Vec<u8>, w: u32, h: u32, packed: bool) {
        for n in [0, 0, h, w] { be(v, n); }
        v.extend(8u16.to_be_bytes());
        v.push(packed as u8);
        if packed { for _ in 0..h { v.extend(2u16.to_be_bytes()); } for _ in 0..h { v.extend([(1 - w as i32) as i8 as u8, 200]); } } else { v.extend(vec![200; (w * h) as usize]); }
    }
    #[test]
    fn old_files_are_read() {
        let mut one = vec![];
        be(&mut one, 0);
        one.extend(40u16.to_be_bytes());
        text(&mut one, "Yaprak");
        one.push(1);
        one.extend([0; 8]);
        picture(&mut one, 60, 20, true);
        let mut f = vec![0, 2, 0, 1, 0, 2];
        be(&mut f, one.len() as u32);
        f.extend(one);
        let v = read(&f, "x").unwrap();
        assert_eq!((v.len(), v[0].brush.name.as_str(), v[0].brush.size, v[0].brush.spacing, v[0].brush.tip), (1, "Yaprak", 60., 0.4, Tip::Picture));
        assert!(v[0].stamp.as_ref().unwrap().at(0., 0., 30.) > 0.7);
        assert!(read(b"nothing", "x").is_err() && read(&f[..20], "x").is_err());
    }
    #[test]
    fn new_files_have_their_names_and_settings() {
        for (sub, gap) in [(1u16, 47usize), (2, 301)] {
            let id = "1234567890-uuid";
            let mut tip = vec![id.len() as u8];
            tip.extend(id.as_bytes());
            tip.resize(gap, 0);
            picture(&mut tip, 33, 32, true);
            let mut samp = vec![];
            be(&mut samp, tip.len() as u32);
            tip.resize(tip.len().next_multiple_of(4), 0);
            samp.extend(tip);
            // Brsh: [ { Nm, Brsh: { Dmtr, Spcn, sampledData } } ]
            let mut d = vec![];
            be(&mut d, 16);
            text(&mut d, ""); key(&mut d, "null"); be(&mut d, 1);
            key(&mut d, "Brsh"); d.extend(b"VlLs"); be(&mut d, 1); d.extend(b"Objc"); text(&mut d, ""); key(&mut d, "brushPreset"); be(&mut d, 2);
            key(&mut d, "Nm  "); d.extend(b"TEXT"); text(&mut d, "Kaya");
            key(&mut d, "Brsh"); d.extend(b"Objc"); text(&mut d, ""); key(&mut d, "sampledBrush"); be(&mut d, 3);
            key(&mut d, "Dmtr"); d.extend(b"UntF#Pxl"); d.extend(48f64.to_be_bytes());
            key(&mut d, "Spcn"); d.extend(b"UntF#Prc"); d.extend(12f64.to_be_bytes());
            key(&mut d, "sampledData"); d.extend(b"TEXT"); text(&mut d, id);
            let mut f = vec![0, 6];
            f.extend(sub.to_be_bytes());
            for (k, b) in [(b"samp", samp), (b"desc", d)] { f.extend(b"8BIM"); f.extend(k); be(&mut f, b.len() as u32); f.extend(b); }
            let v = read(&f, "x").unwrap();
            assert_eq!((v.len(), v[0].brush.name.as_str(), v[0].brush.size, v[0].brush.spacing), (1, "Kaya", 48., 0.12), "{sub}");
            assert!(v[0].stamp.is_some());
        }
    }
}
