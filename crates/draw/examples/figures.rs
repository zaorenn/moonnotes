//! A sheet of the mannequin in every ready pose, for looking at: `cargo run --release -p moon_draw --example figures -- out.png [builds|poses|hands|styles]`.
use moon_draw::three::{doll::Build, math::*, props, ready, *};
use std::sync::Arc;

fn main() {
    let mut a = std::env::args().skip(1);
    let (out, what) = (a.next().unwrap_or("figures.png".into()), a.next().unwrap_or("poses".into()));
    let (cw, ch) = (300usize, 380usize);
    let mut cells: Vec<Scene> = vec![];
    let look = |s: &mut Scene, yaw: f32| { s.camera.yaw = yaw; s.camera.pitch = 6.; s.frame(None, cw as f32 / ch as f32); };
    match what.as_str() {
        "builds" => for b in [Build::man(), Build::woman(), Build::hero(), Build::slim(), Build::child(), Build::chibi(), Build::heavy()] { for yaw in [0., 90., 200.] { let mut s = Scene::new(b, "".into()); if yaw == 0. { let f = &mut s.figures[0]; f.pose = ready::pose(&f.kept.body(), ready::Ready::APose); } look(&mut s, yaw); cells.push(s); } },
        "head" => for b in [Build::man(), Build::woman(), Build::chibi()] { for yaw in [0., 45., 90.] { let mut s = Scene::new(b, "".into()); let top = b.height; look(&mut s, yaw); let hh = b.height / 7.5 * b.head; s.camera.mid = v3(0., top - hh * 0.5, 0.); s.camera.far = hh * 3.4; cells.push(s); } },
        "hands" => for h in ready::HANDS { for yaw in [20., 110.] { let mut s = Scene::new(Build::man(), "".into()); let f = &mut s.figures[0]; let (c, sp) = ready::hand(*h); let kept = f.kept.clone(); kept.body().reach(&mut f.pose, rig::Role::HAND, v3(0.35, 1.5, 0.3), false, None); kept.body().fingers(&mut f.pose, false, c, sp); let at = f.joints().into_iter().find(|j| j.0 == rig::Role::finger(2, 0)).unwrap().2; s.camera = Camera { mid: at, yaw, pitch: 10., far: 0.75, ..s.camera }; cells.push(s); } },
        "props" => for p in props::PROPS { let mut s = Scene::default(); s.add(Source::Prop(p), Arc::new(Kept::new(props::make(p))), "".into()); s.camera.pitch = 20.; s.frame(None, 0.8); s.style.lines = 1.5; cells.push(s); },
        "styles" => for sh in [Shade::Clay, Shade::Color, Shade::Toon, Shade::Flat, Shade::Lines] { for l in [0., 2.] { let mut s = Scene::new(Build::woman(), "".into()); let f = &mut s.figures[0]; f.pose = ready::pose(&f.kept.body(), ready::Ready::Sit); let id = s.add(Source::Prop(props::Prop::Chair), Arc::new(Kept::new(props::make(props::Prop::Chair))), "".into()); s.get_mut(id).unwrap().at = v3(0., 0., 0.); s.style.shade = sh; s.style.lines = if sh == Shade::Lines { 1.5 + l } else { l }; look(&mut s, 35.); cells.push(s); } },
        "file" => {
            let p = a.next().expect("a model");
            let want = a.next();
            let dir = std::path::Path::new(&p).parent().unwrap().to_path_buf();
            let t = std::time::Instant::now();
            let m = match pack::open(&p, std::fs::read(&p).unwrap(), &|n| std::fs::read(dir.join(n)).ok()).unwrap() { pack::Got::One(m) => *m, pack::Got::Many(k) => { println!("{:?}", k.models()); k.read(k.models()[0]).unwrap() } };
            println!("{}: {} points, {} triangles, {} bones, {} looks, {} textures, {} expressions, read in {:?}", m.name, m.points(), m.triangles(), m.bones.len(), m.looks.len(), m.textures.len(), m.morphs.len(), t.elapsed());
            if let Some(r) = &m.rig { println!("lacks {:?}", rig::Role::all().filter(|k| r.get(*k).is_none()).map(|k| k.name()).collect::<Vec<_>>()); } else { println!("no figure"); }
            for r in rig::Role::all().take(14) { if let Some(b) = m.rig.as_ref().and_then(|k| k.get(r)) { print!("{}={} ", r.name(), m.bones[b].name); } }
            println!();
            let t = std::time::Instant::now();
            println!("packed {} kB in {:?}", m.pack().unwrap().len() / 1024, t.elapsed());
            let k = Arc::new(Kept::new(m));
            let new = || { let mut s = Scene::default(); s.add(Source::File(String::new()), k.clone(), String::new()); s.style.grid = false; s };
            if want.as_deref() == Some("face") {
                for i in 0..14 {
                    let mut s = new();
                    s.style.shade = [Shade::Color, Shade::Color, Shade::Toon, Shade::Flat][i.min(3)];
                    if i > 3 { let n = (i - 4) * 9 + 27; if n < k.model.morphs.len() { println!("{i}: {}", k.model.morphs[n].name); s.figures[0].feel(n, 1.); } }
                    s.camera.yaw = if i == 1 { 40. } else { 12. };
                    s.camera.pitch = 3.;
                    let at = s.figures[0].joints().into_iter().find(|j| j.0 == rig::Role::HEAD).unwrap().2;
                    s.camera.mid = at + v3(0., 0.09, 0.);
                    s.camera.far = 0.9;
                    cells.push(s);
                }
            } else {
                for yaw in [0., 90., 180.] { let mut s = new(); look(&mut s, yaw); cells.push(s); }
                for r in ready::READY.iter().take(18) { let mut s = new(); let f = &mut s.figures[0]; f.pose = ready::pose(&k.body(), *r); look(&mut s, 25.); cells.push(s); }
            }
        }
        _ => for r in ready::READY { let mut s = Scene::new(if cells.len() % 2 == 0 { Build::man() } else { Build::woman() }, "".into()); let f = &mut s.figures[0]; f.pose = ready::pose(&f.kept.body(), *r); if *r == ready::Ready::Sit { s.add(Source::Prop(props::Prop::Box), Arc::new(Kept::new(props::make(props::Prop::Box))), "".into()); let b = &mut s.figures[1]; b.at = v3(0., 0., -0.05); b.size = v3(1., 0.84, 1.); } look(&mut s, 28.); cells.push(s); },
    }
    let cols = 7.min(cells.len());
    let rows = cells.len().div_ceil(cols);
    let mut px = vec![255u8; cols * cw * rows * ch * 4];
    let t = std::time::Instant::now();
    for (i, s) in cells.iter().enumerate() {
        let c = s.draw(cw, ch, 2);
        for y in 0..ch { for x in 0..cw { let p = c[y * cw + x]; let o = ((i / cols * ch + y) * cols * cw + i % cols * cw + x) * 4; for k in 0..3 { px[o + k] = (p[k] as u32 + 246 * (255 - p[3] as u32) / 255) as u8; } } }
    }
    println!("{} pictures in {:?}", cells.len(), t.elapsed());
    // how long one large drawing takes
    let s = &cells[0];
    for (w, h, f) in [(2400, 1700, 1), (2400, 1700, 2), (4960, 3508, 1), (4960, 3508, 2)] { let t = std::time::Instant::now(); s.draw(w, h, f); println!("{w}×{h} fine {f}: {:?}", t.elapsed()); }
    let t = std::time::Instant::now();
    doll::make(&Build::man());
    println!("a mannequin: {:?}", t.elapsed());
    let mut e = png::Encoder::new(std::fs::File::create(out).unwrap(), (cols * cw) as u32, (rows * ch) as u32);
    e.set_color(png::ColorType::Rgba);
    e.write_header().unwrap().write_image_data(&px).unwrap();
}
