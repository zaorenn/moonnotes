//! FBX and OBJ, through ufbx (https://github.com/ufbx/ufbx, MIT).

use super::math::*;
use super::model::*;
use rustc_hash::FxHashMap;

fn m4(m: &ufbx::Matrix) -> M4 { let c = |x: f64, y: f64, z: f64| v3(x as f32, y as f32, z as f32); M4 { x: c(m.m00, m.m10, m.m20), y: c(m.m01, m.m11, m.m21), z: c(m.m02, m.m12, m.m22), t: c(m.m03, m.m13, m.m23) } }
fn vec(v: ufbx::Vec3) -> V3 { v3(v.x as f32, v.y as f32, v.z as f32) }

pub fn read(bytes: &[u8], beside: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<Model, String> {
    // an OBJ's materials are a file of their own
    let mtl = std::str::from_utf8(&bytes[..bytes.len().min(65536)]).ok().or(Some("")).and_then(|s| s.lines().find_map(|l| l.trim().strip_prefix("mtllib ")).map(|n| n.trim().to_string())).and_then(|n| beside(&n));
    let mut o = ufbx::LoadOpts { target_axes: ufbx::axes_right_handed_y_up(), target_unit_meters: 1., space_conversion: ufbx::SpaceConversion::ModifyGeometry, inherit_mode_handling: ufbx::InheritModeHandling::Compensate, generate_missing_normals: true, clean_skin_weights: true, ignore_animation: true, ..Default::default() };
    if let Some(m) = &mtl { o.obj_mtl_data = ufbx::BlobOpt::Ref(m); }
    let s = ufbx::load_memory(bytes, o).map_err(|e| { let d: &str = &e.description; if d.is_empty() { "the file can't be read".to_string() } else { d.to_string() } })?;

    // parents first: ufbx keeps the nodes so
    let mut place: FxHashMap<u32, usize> = FxHashMap::default();
    let mut bones = vec![];
    for n in &s.nodes {
        let t = &n.local_transform;
        place.insert(n.element.typed_id, bones.len());
        bones.push(Bone { name: n.element.name.to_string(), parent: n.parent.as_ref().and_then(|p| place.get(&p.element.typed_id).copied()), t: vec(t.translation), r: Quat { x: t.rotation.x as f32, y: t.rotation.y as f32, z: t.rotation.z as f32, w: t.rotation.w as f32 }.unit(), s: vec(t.scale), ..Bone::default() });
    }
    let mut textures: Vec<Texture> = vec![];
    let mut seen: FxHashMap<String, Option<usize>> = FxHashMap::default();
    let mut texture = |t: &ufbx::Texture| -> Option<usize> {
        let name = t.relative_filename.to_string();
        let name = if name.is_empty() { t.filename.to_string() } else { name };
        let content: &[u8] = &t.content;
        let key = if name.is_empty() { format!("#{}", t.element.typed_id) } else { name.clone() };
        if let Some(i) = seen.get(&key) { return *i }
        let short = name.rsplit(['/', '\\']).next().unwrap_or(&name).to_string();
        // inside the file, where it says, or beside it (many keep them in a folder of their own)
        let b = if content.is_empty() { beside(&name.replace('\\', "/")).or_else(|| beside(&short)).or_else(|| beside(&format!("textures/{short}"))).or_else(|| beside(&format!("../textures/{short}"))) } else { Some(content.to_vec()) };
        let i = b.and_then(Texture::new).map(|t| { textures.push(t); textures.len() - 1 });
        seen.insert(key, i);
        i
    };
    let mut looks = vec![Look { color: [0.8, 0.8, 0.8, 1.], ..Look::default() }];
    let mut look_of: FxHashMap<u32, usize> = FxHashMap::default();
    for m in &s.materials {
        let (d, a) = (&m.pbr.base_color, &m.pbr.opacity);
        let c = |v: f64| { let v = v as f32; if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.max(0.).powf(1. / 2.4) - 0.055 } };
        let tex = d.texture.as_ref().and_then(|t| if t.has_file { texture(t) } else { t.file_textures.iter().next().and_then(|t| texture(t)) });
        let v = &d.value_vec4;
        let k = if m.pbr.base_factor.has_value { m.pbr.base_factor.value_vec4.x } else { 1. };
        let alpha = if a.has_value { a.value_vec4.x as f32 } else { 1. };
        // where a texture is, the colour under it is often left black
        let color = if tex.is_some() { [1., 1., 1., alpha] } else { [c(v.x * k), c(v.y * k), c(v.z * k), alpha] };
        look_of.insert(m.element.typed_id, looks.len());
        looks.push(Look { name: m.element.name.to_string(), color, texture: tex, cut: (tex.is_some() && a.texture.is_some()).then_some(0.4), clear: alpha < 0.99, both_sides: true, ..Look::default() });
    }
    let mut parts = vec![];
    for n in &s.nodes {
        let (Some(mesh), Some(own)) = (n.mesh.as_ref(), place.get(&n.element.typed_id).copied()) else { continue };
        if !n.visible { continue }
        let skin = mesh.skin_deformers.iter().next().filter(|d| !d.clusters.is_empty());
        let hang: Vec<(usize, M4)> = match skin { Some(d) => d.clusters.iter().map(|c| (c.bone_node.as_ref().and_then(|b| place.get(&b.element.typed_id).copied()).unwrap_or(own), m4(&c.geometry_to_bone))).collect(), None => vec![(own, m4(&n.geometry_to_node))] };
        let mut tri = vec![0u32; mesh.max_face_triangles * 3];
        for (k, part) in mesh.material_parts.iter().enumerate() {
            if part.num_triangles == 0 { continue }
            let mut p = Part { look: n.materials.get(k).or_else(|| mesh.materials.get(k)).and_then(|m| look_of.get(&m.element.typed_id).copied()).unwrap_or(0), bones: hang.clone(), ..Part::default() };
            // points that share a place, a normal and a spot on the texture are one
            let mut points: FxHashMap<(u32, [i32; 3], [u32; 2]), u32> = FxHashMap::default();
            for f in &part.face_indices {
                let t = mesh.triangulate_face(&mut tri, mesh.faces[*f as usize]) as usize;
                for c in tri[..t * 3].chunks_exact(3) {
                    let ids: [u32; 3] = std::array::from_fn(|i| {
                        let i = c[i] as usize;
                        let v = mesh.vertex_indices[i];
                        let nor = if mesh.vertex_normal.exists { vec(mesh.vertex_normal[i]) } else { V3::ZERO };
                        let uv = if mesh.vertex_uv.exists { let q = mesh.vertex_uv[i]; [q.x as f32, 1. - q.y as f32] } else { [0.; 2] };
                        *points.entry((v, [(nor.x * 512.) as i32, (nor.y * 512.) as i32, (nor.z * 512.) as i32], uv.map(f32::to_bits))).or_insert_with(|| {
                            p.pos.push(vec(mesh.vertices[v as usize]));
                            p.nor.push(nor);
                            p.uv.push(uv);
                            let w = skin.and_then(|d| d.vertices.get(v as usize).map(|q| (d, q))).map(|(d, q)| d.weights.iter().skip(q.weight_begin as usize).take(q.num_weights as usize).map(|w| (w.cluster_index as u16, w.weight as f32)).collect::<Vec<_>>()).filter(|w| !w.is_empty());
                            let (j, w) = four(w.unwrap_or_else(|| vec![(0, 1.)]));
                            p.joints.push(j);
                            p.weights.push(w);
                            p.pos.len() as u32 - 1
                        })
                    });
                    p.tri.push(ids);
                }
            }
            if !mesh.vertex_normal.exists { p.nor.clear(); }
            parts.push(p);
        }
    }
    let about = s.metadata.creator.to_string();
    let _ = about;
    Ok(Model { bones, parts, looks, textures, ..Model::default() })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_obj_with_its_colours() {
        let obj = "mtllib a.mtl\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nv 0 0 1\nusemtl red\nf 1 2 3 4\nusemtl blue\nf 1 2 5\n";
        let m = open("box.obj", obj.as_bytes(), &|n| (n == "a.mtl").then(|| b"newmtl red\nKd 1 0 0\nnewmtl blue\nKd 0 0 1\n".to_vec())).unwrap();
        assert_eq!((m.triangles(), m.parts.len(), m.name.as_str()), (3, 2, "box"));
        let c = m.looks[m.parts[0].look].color;
        assert!(c[0] > 0.99 && c[1] < 0.01, "{c:?} {:?}", m.looks);
        assert!(m.bones.len() >= 2);
    }
}
