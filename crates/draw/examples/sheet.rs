//! Every brush with a pressed line, a crossing and a mouse's line, as a picture to look at:
//! `cargo run --release -p moon_draw --example sheet -- out.png`.

use moon_draw::brush::Brush;
use moon_draw::compose::{Composer, Opts, flatten};
use moon_draw::doc::{Doc, Kind, Layer};
use moon_draw::effects::{Effect, Fx};
use moon_draw::geom::Rect;
use moon_draw::stroke::Sample;
use moon_draw::studio::Studio;
use moon_draw::view::{Look, View, draw};
use std::sync::Arc;
use std::time::Instant;

fn save(path: &str, w: u32, h: u32, rgba: &[u8]) {
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), w, h);
    e.set_color(png::ColorType::Rgba);
    e.write_header().unwrap().write_image_data(rgba).unwrap();
}
fn line(s: &mut Studio, b: &Brush, x: f32, y: f32, w: f32, press: bool) {
    let n = 60;
    for i in 0..=n {
        let k = i as f32 / n as f32;
        let p = if press { (k * std::f32::consts::PI).sin().powf(0.8) } else { 1. };
        let q = Sample { x: x + w * k, y: y + (k * 9.).sin() * 22., p, t: i as f64 * 9., ..Default::default() };
        if i == 0 { s.pen_down(b.clone(), q).unwrap(); } else { s.pen_move(q); }
    }
    s.pen_up();
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "sheet.png".into());
    let all: Vec<Brush> = Brush::builtin().into_iter().flat_map(|(_, v)| v).collect();
    let cols = 3;
    let rows = all.len().div_ceil(cols);
    let mut d = Doc::new(cols as i32 * 620, rows as i32 * 170);
    d.layers.push(Arc::new(Layer::new("a", Kind::Paint)));
    let mut s = Studio::new(d);
    for (i, b) in all.iter().enumerate() {
        let (x, y) = ((i % cols) as f32 * 620. + 40., (i / cols) as f32 * 170. + 85.);
        let direct = b.act != moon_draw::brush::Act::Paint;
        if direct {
            s.color = [30, 90, 200];
            let bar = Brush { size: 40., smooth: 0., ..Brush::default() };
            for j in 0..6 { let u = x + 40. + j as f32 * 90.; s.pen_down(bar.clone(), Sample { x: u, y: y - 50., p: 1., ..Default::default() }).unwrap(); s.pen_move(Sample { x: u, y: y + 50., p: 1., t: 10., ..Default::default() }); s.pen_up(); }
        }
        s.color = [[26, 26, 34], [176, 38, 60], [20, 100, 90]][i % 3];
        let b = Brush { size: b.size.min(90.), ..b.clone() };
        let t = Instant::now();
        line(&mut s, &b, x, y, 330., true);
        line(&mut s, &b, x + 300., y, 240., false);
        eprintln!("{:<14} {:>6.2} ms a sample", b.id, t.elapsed().as_secs_f64() * 1000. / 120.);
    }
    let px = flatten(&s.doc, Opts::default());
    save(&out, s.doc.w as u32, s.doc.h as u32, &px.concat());

    // how long a big canvas takes: ten layers, an effect, a look at it all, a stroke
    let mut d = Doc::new(4960, 3508);
    for i in 0..10 {
        let mut l = Layer::new(format!("{i}"), Kind::Paint);
        let r = Rect::new(200 * i, 100 * i, 200 * i + 2600, 100 * i + 2400);
        l.pixels.write(&r, &vec![[40, 20 * i as u8, 90, 160]; (r.w() * r.h()) as usize]);
        if i == 5 { l.effects.push(Effect::new(Fx::Shadow { angle: 45., far: 20., blur: 30., grow: 0., color: [0, 0, 0, 160] })); }
        if i == 7 { l.blend = moon_draw::blend::Blend::Overlay; }
        d.layers.push(Arc::new(l));
    }
    let mut s = Studio::new(d);
    let mut c = Composer::default();
    let mut v = View::new(2560., 1440.);
    v.fit(4960, 3508, 40.);
    let show = |c: &mut Composer, v: &View, doc: &Doc| {
        use rayon::prelude::*;
        let rects: Vec<Rect> = (0..6).flat_map(|y| (0..10).map(move |x| Rect::sized(x * 256, y * 256, 256, 256))).collect();
        c.ready(v.level(), rects.iter().flat_map(|r| v.keys(r, &doc.rect())).collect::<std::collections::HashSet<_>>());
        rects.par_iter().for_each(|r| { let mut o = vec![0u8; 256 * 256 * 4]; draw(c, v, r, &Look::default(), None, &mut o); });
    };
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.;
    let t = Instant::now(); c.update(&s.doc); show(&mut c, &v, &s.doc); eprintln!("first look {:.1} ms (level {})", ms(t), v.level());
    let t = Instant::now(); v.pan(5., 5.); show(&mut c, &v, &s.doc); eprintln!("panned {:.1} ms", ms(t));
    v.angle = 0.4;
    let t = Instant::now(); show(&mut c, &v, &s.doc); eprintln!("turned {:.1} ms", ms(t));
    v.zoom = 1.; v.angle = 0.;
    let t = Instant::now(); show(&mut c, &v, &s.doc); eprintln!("whole size {:.1} ms", ms(t));
    s.pen_down(Brush { size: 300., hardness: 0., flow: 0.2, ..Brush::default() }, Sample { x: 1000., y: 1000., p: 1., ..Default::default() }).unwrap();
    let t = Instant::now();
    let (mut a, mut b, mut e) = (0., 0., 0.);
    for i in 0..50 {
        let q = Instant::now(); s.pen_move(Sample { x: 1000. + i as f32 * 20., y: 1000. + i as f32 * 9., p: 1., t: i as f64 * 8., ..Default::default() }); a += ms(q);
        let q = Instant::now(); let d = c.update(&s.doc); b += ms(q);
        let q = Instant::now(); if let moon_draw::doc::Damage::Tiles(k) = d { c.ready(0, k); } e += ms(q);
    }
    eprintln!("a 300 px soft stroke {:.2} ms a sample (pen {:.2}, difference {:.2}, layers {:.2})", ms(t) / 50., a / 50., b / 50., e / 50.);
}
