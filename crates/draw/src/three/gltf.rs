//! glTF 2 (`.glb`, `.gltf`) and VRM (`.vrm`, both versions), read as they are written:
//! https://registry.khronos.org/glTF/specs/2.0 and https://github.com/vrm-c/vrm-specification.

use super::math::*;
use super::model::*;
use super::rig::{Rig, Role};
use serde_json::Value;

type R<T> = Result<T, String>;

struct File<'a> { j: Value, buffers: Vec<std::borrow::Cow<'a, [u8]>> }

fn u(v: &Value) -> Option<usize> { v.as_u64().map(|n| n as usize).or_else(|| v.as_f64().map(|f| f as usize)) }
fn nums<const N: usize>(v: &Value, or: [f32; N]) -> [f32; N] { match v.as_array() { Some(a) if a.len() >= N => std::array::from_fn(|i| a[i].as_f64().unwrap_or(or[i] as f64) as f32), _ => or } }
fn list(v: &Value) -> &[Value] { v.as_array().map_or(&[], |a| a) }

fn base64(s: &str) -> Vec<u8> {
    let (mut out, mut n, mut bits) = (Vec::with_capacity(s.len() * 3 / 4), 0u32, 0);
    for c in s.bytes() {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' | b'-' => 62, b'/' | b'_' => 63, _ => continue };
        n = n << 6 | v as u32;
        bits += 6;
        if bits >= 8 { bits -= 8; out.push((n >> bits) as u8); }
    }
    out
}
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() { if b[i] == b'%' && let Some(v) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { out.push(v); i += 3; } else { out.push(b[i]); i += 1; } }
    String::from_utf8_lossy(&out).into_owned()
}

impl File<'_> {
    fn view(&self, i: usize) -> Option<(&[u8], usize)> {
        let v = self.j["bufferViews"].get(i)?;
        let b = self.buffers.get(u(&v["buffer"])?)?;
        let at = u(&v["byteOffset"]).unwrap_or(0);
        Some((b.get(at..at.checked_add(u(&v["byteLength"])?)?)?, u(&v["byteStride"]).unwrap_or(0)))
    }
    /// An accessor's numbers, `n` to each, as floats (whole ones stretched to 0–1 when it says so).
    fn floats(&self, i: usize) -> Option<(Vec<f32>, usize)> {
        let a = self.j["accessors"].get(i)?;
        let n = match a["type"].as_str()? { "SCALAR" => 1, "VEC2" => 2, "VEC3" => 3, "VEC4" | "MAT2" => 4, "MAT3" => 9, "MAT4" => 16, _ => return None };
        let count = u(&a["count"])?;
        if count > 50_000_000 { return None }
        let norm = a["normalized"].as_bool().unwrap_or(false);
        let kind = u(&a["componentType"])?;
        let mut out = vec![0f32; count * n];
        if let Some(v) = u(&a["bufferView"]) { let (b, stride) = self.view(v)?; numbers(b.get(u(&a["byteOffset"]).unwrap_or(0)..)?, stride, kind, norm, n, &mut out)?; }
        let s = &a["sparse"];
        if let Some(c) = u(&s["count"]) {
            let (ib, _) = self.view(u(&s["indices"]["bufferView"])?)?;
            let (vb, _) = self.view(u(&s["values"]["bufferView"])?)?;
            let (mut at, mut val) = (vec![0f32; c], vec![0f32; c * n]);
            numbers(ib.get(u(&s["indices"]["byteOffset"]).unwrap_or(0)..)?, 0, u(&s["indices"]["componentType"])?, false, 1, &mut at)?;
            numbers(vb.get(u(&s["values"]["byteOffset"]).unwrap_or(0)..)?, 0, kind, norm, n, &mut val)?;
            for (k, i) in at.iter().enumerate() { let i = *i as usize * n; if let Some(o) = out.get_mut(i..i + n) { o.copy_from_slice(&val[k * n..(k + 1) * n]); } }
        }
        Some((out, n))
    }
    fn indices(&self, i: usize) -> Option<Vec<u32>> {
        let a = self.j["accessors"].get(i)?;
        let (b, stride) = self.view(u(&a["bufferView"])?)?;
        let b = b.get(u(&a["byteOffset"]).unwrap_or(0)..)?;
        let size = match u(&a["componentType"])? { 5121 => 1, 5123 => 2, 5125 => 4, _ => return None };
        let step = if stride == 0 { size } else { stride };
        (0..u(&a["count"])?).map(|k| { let c = b.get(k * step..k * step + size)?; Some(match size { 1 => c[0] as u32, 2 => u16::from_le_bytes([c[0], c[1]]) as u32, _ => u32::from_le_bytes([c[0], c[1], c[2], c[3]]) }) }).collect()
    }
}
fn numbers(b: &[u8], stride: usize, kind: usize, norm: bool, n: usize, out: &mut [f32]) -> Option<()> {
    let size = match kind { 5120 | 5121 => 1, 5122 | 5123 => 2, 5125 | 5126 => 4, _ => return None };
    let step = if stride == 0 { size * n } else { stride };
    for (k, o) in out.chunks_exact_mut(n).enumerate() {
        let c = b.get(k * step..k * step + size * n)?;
        for (i, o) in o.iter_mut().enumerate() {
            let c = &c[i * size..];
            *o = match kind {
                5120 => { let v = c[0] as i8 as f32; if norm { (v / 127.).max(-1.) } else { v } }
                5121 => { let v = c[0] as f32; if norm { v / 255. } else { v } }
                5122 => { let v = i16::from_le_bytes([c[0], c[1]]) as f32; if norm { (v / 32767.).max(-1.) } else { v } }
                5123 => { let v = u16::from_le_bytes([c[0], c[1]]) as f32; if norm { v / 65535. } else { v } }
                5125 => u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f32,
                _ => f32::from_le_bytes([c[0], c[1], c[2], c[3]]),
            };
        }
    }
    Some(())
}

pub fn read(bytes: &[u8], beside: &dyn Fn(&str) -> Option<Vec<u8>>) -> R<Model> {
    let word = |i: usize| bytes.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let (json, bin): (&[u8], Option<&[u8]>) = if bytes.starts_with(b"glTF") {
        if word(4) != Some(2) { return Err("glTF 1 is too old a version".into()) }
        let n = word(12).ok_or("the file is cut")?;
        let json = bytes.get(20..20 + n).ok_or("the file is cut")?;
        let at = 20 + n;
        (json, word(at).and_then(|n| bytes.get(at + 8..(at + 8 + n).min(bytes.len()))))
    } else { (bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes), None) };
    let j: Value = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    for e in list(&j["extensionsRequired"]) { if let Some(e) = e.as_str() && ["KHR_draco_mesh_compression", "EXT_meshopt_compression", "KHR_texture_basisu"].contains(&e) { return Err(format!("it is packed with {e}; export it without compression")) } }
    let load = |uri: &str| match uri.strip_prefix("data:") { Some(d) => d.split_once(',').map(|d| base64(d.1)), None => beside(&unescape(uri)) };
    let buffers = list(&j["buffers"]).iter().enumerate().map(|(i, b)| match (b["uri"].as_str(), bin) {
        (Some(uri), _) => load(uri).map(Into::into).ok_or_else(|| format!("“{}” should lie beside it", unescape(uri))),
        (None, Some(b)) if i == 0 => Ok(b.into()),
        _ => Ok(vec![].into()),
    }).collect::<R<Vec<_>>>()?;
    let f = File { j, buffers };
    let j = &f.j;

    // the nodes, parents first
    let nodes = list(&j["nodes"]);
    let mut parent = vec![None; nodes.len()];
    for (i, n) in nodes.iter().enumerate() { for c in list(&n["children"]).iter().filter_map(u) { if c < nodes.len() && c != i { parent[c] = Some(i); } } }
    let mut bones: Vec<Bone> = vec![];
    let mut place = vec![usize::MAX; nodes.len()];
    let mut todo: Vec<usize> = (0..nodes.len()).rev().filter(|i| parent[*i].is_none()).collect();
    while let Some(i) = todo.pop() {
        if place[i] != usize::MAX { continue }
        let n = &nodes[i];
        let (t, r, s) = if n["matrix"].is_array() { M4::cols(&nums(&n["matrix"], [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.])).parts() }
            else { (nums(&n["translation"], [0.; 3]).into(), Quat::from(nums(&n["rotation"], [0., 0., 0., 1.])), nums(&n["scale"], [1.; 3]).into()) };
        place[i] = bones.len();
        bones.push(Bone { name: n["name"].as_str().unwrap_or("").into(), parent: parent[i].map(|p| place[p]), t, r, s, ..Bone::default() });
        todo.extend(list(&n["children"]).iter().rev().filter_map(u).filter(|c| *c < nodes.len()));
    }
    let bone = |n: usize| place.get(n).copied().filter(|p| *p != usize::MAX);

    let textures: Vec<Option<Texture>> = { use rayon::prelude::*; list(&j["images"]).par_iter().map(|im| {
        let b = match (im["uri"].as_str(), u(&im["bufferView"])) { (Some(uri), _) => if uri.starts_with("data:") { uri.split_once(',').map(|d| base64(d.1)) } else { None }, (None, Some(v)) => f.view(v).map(|v| v.0.to_vec()), _ => None };
        b.and_then(Texture::new)
    }).collect() };
    let mut kept = vec![];
    let mut at = vec![None; textures.len()];
    for (i, t) in textures.into_iter().enumerate() {
        let t = t.or_else(|| { let uri = j["images"][i]["uri"].as_str().filter(|u| !u.starts_with("data:"))?; Texture::new(beside(&unescape(uri))?) });
        if let Some(t) = t { at[i] = Some(kept.len()); kept.push(t); }
    }
    let image = |t: &Value| { let t = j["textures"].get(u(&t["index"])?)?; u(&t["source"]).or_else(|| u(&t["extensions"]["EXT_texture_webp"]["source"])).and_then(|i| at.get(i).copied().flatten()) };
    let mut looks: Vec<Look> = list(&j["materials"]).iter().map(|m| {
        let p = &m["pbrMetallicRoughness"];
        let old = &m["extensions"]["KHR_materials_pbrSpecularGlossiness"];
        let mode = m["alphaMode"].as_str().unwrap_or("OPAQUE");
        let linear = nums(if old.is_object() { &old["diffuseFactor"] } else { &p["baseColorFactor"] }, [1.; 4]);
        let c = |v: f32| if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.max(0.).powf(1. / 2.4) - 0.055 };
        Look {
            name: m["name"].as_str().unwrap_or("").into(), color: [c(linear[0]), c(linear[1]), c(linear[2]), linear[3]],
            texture: image(if old.is_object() { &old["diffuseTexture"] } else { &p["baseColorTexture"] }),
            cut: (mode == "MASK").then(|| m["alphaCutoff"].as_f64().unwrap_or(0.5) as f32), clear: mode == "BLEND", both_sides: m["doubleSided"].as_bool().unwrap_or(false),
            flat: m["extensions"]["KHR_materials_unlit"].is_object() && !m["extensions"]["VRMC_materials_mtoon"].is_object() && !j["extensions"]["VRM"].is_object(), ..Look::default()
        }
    }).collect();
    looks.push(Look { color: [0.8, 0.8, 0.8, 1.], ..Look::default() });

    let mut parts = vec![];
    for (i, n) in nodes.iter().enumerate() {
        let (Some(mesh), Some(own)) = (u(&n["mesh"]).and_then(|m| j["meshes"].get(m)), bone(i)) else { continue };
        let skin = u(&n["skin"]).and_then(|s| j["skins"].get(s));
        let hang: Vec<(usize, M4)> = match skin {
            Some(s) => {
                let inv = u(&s["inverseBindMatrices"]).and_then(|a| f.floats(a)).filter(|a| a.1 == 16).map(|a| a.0).unwrap_or_default();
                list(&s["joints"]).iter().enumerate().map(|(k, b)| (u(b).and_then(bone).unwrap_or(0), inv.get(k * 16..k * 16 + 16).map_or(M4::ID, M4::cols))).collect()
            }
            None => vec![(own, M4::ID)],
        };
        // shapes already pulled somewhat as the file comes
        let pulls: Vec<f32> = list(if n["weights"].is_array() { &n["weights"] } else { &mesh["weights"] }).iter().map(|v| v.as_f64().unwrap_or(0.) as f32).collect();
        for p in list(&mesh["primitives"]) {
            let a = &p["attributes"];
            let get = |k: &str, want: usize| u(&a[k]).and_then(|i| f.floats(i)).filter(|v| v.1 == want || (k.starts_with("TEXCOORD") && v.1 == 2)).map(|v| v.0);
            let Some(pos) = get("POSITION", 3) else { continue };
            let vecs = |v: Vec<f32>| -> Vec<V3> { v.chunks_exact(3).map(|c| v3(c[0], c[1], c[2])).collect() };
            let mut pos = vecs(pos);
            for (t, w) in list(&p["targets"]).iter().zip(&pulls) { if *w != 0. && let Some((d, 3)) = u(&t["POSITION"]).and_then(|i| f.floats(i)) { for (q, d) in pos.iter_mut().zip(d.chunks_exact(3)) { *q += v3(d[0], d[1], d[2]) * *w; } } }
            let idx: Vec<u32> = match u(&p["indices"]) { Some(i) => f.indices(i).ok_or("its triangles can't be read")?, None => (0..pos.len() as u32).collect() };
            let tri: Vec<[u32; 3]> = match u(&p["mode"]).unwrap_or(4) {
                4 => idx.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(),
                5 => idx.windows(3).enumerate().map(|(i, c)| if i % 2 == 0 { [c[0], c[1], c[2]] } else { [c[1], c[0], c[2]] }).collect(),
                6 => idx.windows(2).skip(1).map(|c| [idx[0], c[0], c[1]]).collect(),
                _ => continue,
            };
            // up to eight bones to a point: the four strongest
            let (mut joints, mut weights) = (vec![], vec![]);
            if skin.is_some() && let (Some(j0), Some(w0)) = (get("JOINTS_0", 4), get("WEIGHTS_0", 4)) {
                let more = get("JOINTS_1", 4).zip(get("WEIGHTS_1", 4));
                for k in 0..pos.len().min(j0.len() / 4).min(w0.len() / 4) {
                    let mut v: Vec<(u16, f32)> = (0..4).map(|c| (j0[k * 4 + c] as u16, w0[k * 4 + c])).collect();
                    if let Some((j1, w1)) = &more { v.extend((0..4).filter_map(|c| Some((*j1.get(k * 4 + c)? as u16, *w1.get(k * 4 + c)?)))); }
                    let (a, b) = four(v);
                    joints.push(a);
                    weights.push(b);
                }
            }
            let coord = u(&j["materials"][u(&p["material"]).unwrap_or(usize::MAX)]["pbrMetallicRoughness"]["baseColorTexture"]["texCoord"]).unwrap_or(0);
            parts.push(Part {
                nor: get("NORMAL", 3).map(vecs).unwrap_or_default(), uv: get(&format!("TEXCOORD_{coord}"), 2).or_else(|| get("TEXCOORD_0", 2)).map(|v| v.chunks_exact(2).map(|c| [c[0], c[1]]).collect()).unwrap_or_default(),
                joints, weights, tri, look: u(&p["material"]).filter(|m| *m + 1 < looks.len()).unwrap_or(looks.len() - 1), bones: hang.clone(), pos,
            });
        }
    }
    // a VRM says itself which bone is which
    let (old, new) = (&j["extensions"]["VRM"], &j["extensions"]["VRMC_vrm"]);
    let pairs: Vec<(Role, usize)> = if let Some(h) = new["humanoid"]["humanBones"].as_object() { h.iter().filter_map(|(k, b)| Some((Role::of_name(k)?, bone(u(&b["node"])?)?))).collect() }
        else { list(&old["humanoid"]["humanBones"]).iter().filter_map(|b| Some((thumb(b["bone"].as_str()?)?, bone(u(&b["node"])?)?))).collect() };
    let rig = if pairs.is_empty() { None } else { Rig::from_pairs(pairs, &bones) };
    // and what hangs by itself
    let new_springs: Vec<usize> = list(&j["extensions"]["VRMC_springBone"]["springs"]).iter().flat_map(|s| list(&s["joints"])).filter_map(|n| bone(u(&n["node"])?)).collect();
    let mut hung: Vec<bool> = vec![false; bones.len()];
    for b in list(&old["secondaryAnimation"]["boneGroups"]).iter().flat_map(|g| list(&g["bones"])).filter_map(|n| bone(u(n)?)) { hung[b] = true; }
    for i in 0..bones.len() { hung[i] |= bones[i].parent.is_some_and(|p| hung[p]); }
    for b in new_springs { hung[b] = true; }
    for (b, h) in bones.iter_mut().zip(hung) { b.loose = h && !["bust", "breast"].iter().any(|k| b.name.to_lowercase().contains(k)); }
    let meta = |k: &[&str]| k.iter().find_map(|k| old["meta"][*k].as_str().or(new["meta"][*k].as_str()).filter(|s| !s.is_empty())).unwrap_or("").to_string();
    let who = match new["meta"]["authors"].as_array() { Some(a) => a.iter().filter_map(|s| s.as_str()).collect::<Vec<_>>().join(", "), None => meta(&["author"]) };
    let terms = meta(&["licenseName", "licenseUrl"]);
    let about = [who, terms, j["asset"]["copyright"].as_str().unwrap_or("").into()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
    Ok(Model { name: meta(&["title", "name"]), about, bones, parts, looks, textures: kept, rig, ..Model::default() })
}
/// VRM 0 has the thumb's first joint as "ThumbProximal"; VRM 1 calls it "ThumbMetacarpal" and the second "ThumbProximal".
fn thumb(n: &str) -> Option<Role> { Role::all().find(|r| r.name() == n) }

#[cfg(test)]
pub mod tests {
    use super::*;
    /// A small `.glb`: `json` with its numbers in one buffer.
    pub fn glb(mut json: Value, bin: &[u8]) -> Vec<u8> {
        json["asset"] = serde_json::json!({ "version": "2.0" });
        json["buffers"] = serde_json::json!([{ "byteLength": bin.len() }]);
        let mut j = serde_json::to_vec(&json).unwrap();
        while j.len() % 4 != 0 { j.push(b' '); }
        let mut out = b"glTF".to_vec();
        for v in [2, (28 + j.len() + bin.len()) as u32, j.len() as u32] { out.extend_from_slice(&v.to_le_bytes()); }
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(&j);
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(bin);
        out
    }
    #[test]
    fn a_skinned_strip_bends_with_its_bone() {
        // four points up a strip, the upper two on the second bone
        let pos: [[f32; 3]; 4] = [[-0.1, 0., 0.], [0.1, 0., 0.], [-0.1, 1., 0.], [0.1, 1., 0.]];
        let mut bin: Vec<u8> = pos.iter().flatten().flat_map(|f| f.to_le_bytes()).collect();
        for j in [[0u8, 0, 0, 0], [0; 4], [1, 0, 0, 0], [1, 0, 0, 0]] { bin.extend(j); }
        for _ in 0..4 { bin.extend([255u8, 0, 0, 0]); }
        for i in [0u16, 1, 2, 2, 1, 3] { bin.extend(i.to_le_bytes()); }
        for y in [0f32, -0.5] { for v in [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., y, 0., 1f32] { bin.extend(v.to_le_bytes()); } }
        let m = open("strip.glb", &glb(serde_json::json!({
            "nodes": [{ "mesh": 0, "skin": 0, "name": "mesh" }, { "name": "tip", "translation": [0, 0.5, 0] }, { "name": "base", "children": [1] }],
            "skins": [{ "joints": [2, 1], "inverseBindMatrices": 4 }],
            "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0, "JOINTS_0": 1, "WEIGHTS_0": 2 }, "indices": 3 }] }],
            "accessors": [
                { "bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3" }, { "bufferView": 1, "componentType": 5121, "count": 4, "type": "VEC4" },
                { "bufferView": 2, "componentType": 5121, "normalized": true, "count": 4, "type": "VEC4" }, { "bufferView": 3, "componentType": 5123, "count": 6, "type": "SCALAR" }, { "bufferView": 4, "componentType": 5126, "count": 2, "type": "MAT4" }],
            "bufferViews": [{ "buffer": 0, "byteLength": 48 }, { "buffer": 0, "byteOffset": 48, "byteLength": 16 }, { "buffer": 0, "byteOffset": 64, "byteLength": 16 }, { "buffer": 0, "byteOffset": 80, "byteLength": 12 }, { "buffer": 0, "byteOffset": 92, "byteLength": 128 }]
        }), &bin), &|_| None).unwrap();
        assert_eq!((m.name.as_str(), m.points(), m.triangles(), m.rig.is_none()), ("strip", 4, 2, true));
        let tip = m.bones.iter().position(|b| b.name == "tip").unwrap();
        assert_eq!(m.bones[m.bones[tip].parent.unwrap()].name, "base");
        let mut turns = m.rest();
        turns[tip] = Quat::about(V3::Z, std::f32::consts::FRAC_PI_2);
        let (lo, hi) = m.reach(&m.places(&turns));
        assert!((lo.x + 0.5).abs() < 1e-4 && (hi.y - 0.6).abs() < 1e-4, "{lo:?} {hi:?}");
        // and kept in a drawing it is the same
        let n = Model::unpack(&m.pack().unwrap()).unwrap();
        assert!(n.bones == m.bones && n.parts[0].pos == m.parts[0].pos && n.parts[0].tri == m.parts[0].tri && n.parts[0].joints == m.parts[0].joints && n.parts[0].bones == m.parts[0].bones);
        assert!(Model::unpack(&m.pack().unwrap()[..200]).is_err());
    }
    #[test]
    fn odds_and_ends() {
        assert_eq!(base64("aGVsbG8="), b"hello");
        assert_eq!(unescape("a%20b.png"), "a b.png");
        assert!(open("x.glb", b"glTF\x02\0\0\0", &|_| None).is_err() && open("x.gltf", b"{}", &|_| None).is_err() && open("x.fbx", b"nothing", &|_| None).is_err());
    }
}
