//! How a very large drawing keeps up: `cargo run --release -p moon_draw --example big`.
//! Twelve painted layers of 8000 × 6000, each change followed by the picture on a 2560 × 1500 screen.

use moon_draw::brush::Brush;
use moon_draw::compose::Composer;
use moon_draw::doc::{Damage, Doc, Kind, Layer};
use moon_draw::geom::Rect;
use rayon::prelude::*;
use moon_draw::effects::Effect;
use moon_draw::stroke::Sample;
use moon_draw::studio::Studio;
use moon_draw::view::{Look, View, draw};
use std::sync::Arc;
use std::time::Instant;

fn main() {
    let mut d = Doc::new(8000, 6000);
    for i in 0..12 { d.layers.push(Arc::new(Layer::new(format!("{i}"), Kind::Paint))); }
    let ids: Vec<_> = d.layers.iter().map(|l| l.id).collect();
    let mut s = Studio::new(d);
    let find = |id: &str| Brush::builtin().into_iter().flat_map(|(_, v)| v).find(|b| b.id == id).unwrap();
    let at = |x: f32, y: f32, i: usize| Sample { x, y, p: 0.8, t: i as f64 * 7., ..Default::default() };
    for (n, id) in ids.iter().enumerate() {
        s.active = *id;
        s.color = [(n * 20) as u8, 120, 255 - (n * 20) as u8];
        let b = Brush { size: 700., opacity: 0.6, ..find("airbrush") };
        for k in 0..3 {
            let y = 500. + (n * 450 + k * 1500) as f32 % 5500.;
            s.pen_down(b.clone(), at(200., y, 0)).unwrap();
            for i in 1..40 { s.pen_move(at(200. + i as f32 * 195., y + (i as f32 * 0.4).sin() * 200., i)); }
            s.pen_up();
        }
    }
    let mut c = Composer::default();
    let mut v = View::new(2560., 1500.);
    // as the app's screen does it: only the squares that changed
    let cells: Vec<Rect> = (0..6).flat_map(|y| (0..10).map(move |x| Rect::sized(x * 256, y * 256, 256, 256))).collect();
    let show = |s: &Studio, c: &mut Composer, v: &View| {
        let t = Instant::now();
        let d = c.update(&s.doc);
        let n = v.level();
        let near: Option<std::collections::HashSet<_>> = match &d { Damage::Tiles(k) => Some(k.iter().map(|k| (k.0 >> n, k.1 >> n)).collect()), _ => None };
        let dirty: Vec<&Rect> = cells.iter().filter(|r| near.as_ref().is_none_or(|k| v.keys(r, &s.doc.rect()).into_iter().any(|q| k.contains(&q)))).collect();
        c.ready(n, dirty.iter().flat_map(|r| v.keys(r, &s.doc.rect())).collect::<std::collections::HashSet<_>>());
        dirty.par_iter().for_each(|r| { let mut o = vec![0u8; 256 * 256 * 4]; draw(c, v, r, &Look::default(), None, &mut o); std::hint::black_box(o); });
        t.elapsed().as_secs_f64() * 1000.
    };
    v.fit(8000, 6000, 28.);
    println!("whole picture, first time {:.0} ms", show(&s, &mut c, &v));
    println!("whole picture again {:.1} ms", show(&s, &mut c, &v));
    let stroke = |s: &mut Studio, c: &mut Composer, v: &View, name: &str, size: f32| {
        let b = Brush { size, ..find(name) };
        let (mut worst, mut all, n) = (0f64, 0f64, 60);
        for i in 0..n {
            let t = Instant::now();
            let p = at(1000. + i as f32 * 90., 3000. + (i as f32 * 0.3).sin() * 900., i);
            if i == 0 { s.pen_down(b.clone(), p).unwrap(); } else { s.pen_move(p); }
            show(s, c, v);
            let e = t.elapsed().as_secs_f64() * 1000.;
            worst = worst.max(e); all += e;
        }
        let t = Instant::now(); s.pen_up(); let up = t.elapsed().as_secs_f64() * 1000.;
        let shown = show(s, c, v);
        println!("{name} {size}: a move {:.1} ms, the slowest {worst:.1}, pen up {up:.1}, whole view after {shown:.0}", all / n as f64);
    };
    stroke(&mut s, &mut c, &v, "g-pen", 20.);
    stroke(&mut s, &mut c, &v, "airbrush", 600.);
    stroke(&mut s, &mut c, &v, "wet", 400.);
    stroke(&mut s, &mut c, &v, "smudge", 300.);
    for f in moon_draw::effects::Fx::all() {
        let name = f.name();
        let id = ids[6];
        s.set(id, "effect", false, |l| l.effects.push(Effect { fx: f, on: true }));
        println!("{name}: put on {:.0} ms", show(&s, &mut c, &v));
        s.undo();
        show(&s, &mut c, &v);
    }
    let t = Instant::now(); s.undo(); println!("undo {:.1} ms", t.elapsed().as_secs_f64() * 1000. + show(&s, &mut c, &v));
}
