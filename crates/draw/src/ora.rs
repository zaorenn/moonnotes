//! The drawing's file: OpenRaster (`.ora`), which Krita, GIMP and others open as
//! layers, with what they have no words for (effects, masks, 3D figures, further
//! pages, the PDF drawn on) in a folder of our own beside it. Saved by one of
//! them, that folder is gone and the layers are read as they left them.

use crate::blend::Blend;
use crate::compose::{self, Composer, Opts};
use crate::doc::{Doc, Gradient, Id, Kind, Layer, Picture, seen_id};
use crate::effects::Effect;
use crate::film::Film;
use crate::geom::{Affine, Rect};
use crate::tile::{Mask, Pixels, Px, premul, straight};
use crate::zip;
use rayon::prelude::*;
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A picture kept beside the canvas to look at while drawing.
#[derive(Clone)]
pub struct Reference { pub picture: Picture, pub place: Place }
/// Where it hangs: in the canvas view, as a share of it; how it looks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place { pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub opacity: f32, pub flip: bool, pub grey: bool, pub cx: f32, pub cy: f32, pub zoom: f32, pub shown: bool }
impl Default for Place { fn default() -> Self { Place { x: 0.02, y: 0.02, w: 280., h: 280., opacity: 1., flip: false, grey: false, cx: 0.5, cy: 0.5, zoom: 1., shown: true } } }

/// Everything in one file.
#[derive(Clone, Default)]
pub struct File {
    pub pages: Vec<Doc>,
    /// The active layer of each page, and the page in front.
    pub active: Vec<Id>,
    pub at: usize,
    /// The PDF whose pages `Kind::Page` layers show.
    pub pdf: Option<Arc<Vec<u8>>>,
    pub references: Vec<Reference>,
    pub film: Film,
    /// How many pictures in it could not be read; they are blank here.
    pub hurt: usize,
}

const OURS: &str = "moonnotes/drawing.json";

#[derive(Serialize, Deserialize)]
struct DrawingJson { version: u32, at: usize, pages: Vec<PageJson>, #[serde(default)] pdf: bool, #[serde(default)] references: Vec<RefJson>, #[serde(default, skip_serializing_if = "plain")] film: Film }
fn plain(f: &Film) -> bool { *f == Film::default() }
#[derive(Serialize, Deserialize)]
struct RefJson { src: String, place: Place }
#[derive(Serialize, Deserialize)]
struct PageJson { w: i32, h: i32, dpi: u32, paper: Option<[u8; 3]>, #[serde(default)] active: Id, layers: Vec<LayerJson> }
#[derive(Serialize, Deserialize)]
struct MaskJson { blank: u8, #[serde(default)] src: Option<String>, #[serde(default)] x: i32, #[serde(default)] y: i32 }
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum KindJson { Paint, Group, Fill { color: Px }, Gradient(Gradient), Adjust, Picture { file: String, at: Affine }, Scene { scene: crate::three::SceneJson }, Page { page: u32 } }
fn one() -> f32 { 1. }
fn yes() -> bool { true }
#[derive(Serialize, Deserialize)]
struct LayerJson {
    id: Id, name: String, #[serde(flatten)] kind: KindJson,
    #[serde(default = "yes")] visible: bool, #[serde(default = "one")] opacity: f32, #[serde(default)] blend: Blend,
    #[serde(default)] clip: bool, #[serde(default)] locked: bool, #[serde(default)] lock_alpha: bool, #[serde(default)] reference: bool, #[serde(default)] draft: bool, #[serde(default)] tag: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] effects: Vec<Effect>,
    #[serde(default, skip_serializing_if = "Option::is_none")] mask: Option<MaskJson>, #[serde(default = "yes")] mask_on: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")] src: Option<String>, #[serde(default)] x: i32, #[serde(default)] y: i32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] kids: Vec<LayerJson>, #[serde(default = "yes")] open: bool,
}

// ---------------------------------------------------------------- PNG

fn png_bytes(w: u32, h: u32, color: png::ColorType, data: &[u8], small: bool) -> io::Result<Vec<u8>> {
    let mut out = vec![];
    let mut e = png::Encoder::new(&mut out, w.max(1), h.max(1));
    e.set_color(color);
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(if small { png::Compression::Balanced } else { png::Compression::Fast });
    let mut w = e.write_header().map_err(io::Error::other)?;
    w.write_image_data(data).map_err(io::Error::other)?;
    w.finish().map_err(io::Error::other)?;
    Ok(out)
}
/// Premultiplied pixels as a PNG.
pub fn png_of(w: u32, h: u32, px: &[Px]) -> io::Result<Vec<u8>> {
    let solid = px.iter().all(|p| p[3] == 255);
    if solid { return png_bytes(w, h, png::ColorType::Rgb, &px.iter().flat_map(|p| [p[0], p[1], p[2]]).collect::<Vec<u8>>(), false) }
    png_bytes(w, h, png::ColorType::Rgba, &px.par_iter().map(|p| straight(*p)).collect::<Vec<_>>().concat(), false)
}
/// A PNG of any kind as premultiplied pixels.
pub fn png_read(data: &[u8]) -> io::Result<(u32, u32, Vec<Px>)> {
    let mut d = png::Decoder::new(io::Cursor::new(data));
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = d.read_info().map_err(io::Error::other)?;
    let size = r.output_buffer_size().filter(|n| *n <= 4 << 30).ok_or_else(|| io::Error::other("the picture is too big"))?;
    let mut buf = vec![0; size];
    let i = r.next_frame(&mut buf).map_err(io::Error::other)?;
    let buf = &buf[..i.buffer_size()];
    let px: Vec<Px> = match i.color_type {
        png::ColorType::Rgba => buf.chunks_exact(4).map(|p| premul([p[0], p[1], p[2], p[3]])).collect(),
        png::ColorType::Rgb => buf.chunks_exact(3).map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf.chunks_exact(2).map(|p| premul([p[0], p[0], p[0], p[1]])).collect(),
        _ => buf.iter().map(|g| [*g, *g, *g, 255]).collect(),
    };
    if px.len() != i.width as usize * i.height as usize { return Err(io::Error::other("the picture is cut")) }
    Ok((i.width, i.height, px))
}

// ---------------------------------------------------------------- writing

/// What is to be written, gathered first and packed on every core.
/// The files of the last writing: what hasn't changed since is not packed again.
#[derive(Default)]
pub struct Kept { px: FxHashMap<String, (Pixels, Arc<Vec<u8>>)>, whole: FxHashMap<usize, (Arc<Vec<Px>>, Arc<Vec<u8>>)> }

#[derive(Default)]
struct Parts { png: Vec<(String, Todo)>, plain: BTreeMap<String, Arc<Vec<u8>>> }
enum Todo { Tiles(Pixels, Rect), Px(u32, u32, Vec<Px>), Whole(u32, u32, Arc<Vec<Px>>), Grey(u32, u32, Vec<u8>) }
impl Parts {
    /// The pixels as a file cut to what there is; its name and place.
    fn pixels(&mut self, name: String, px: &Pixels) -> Option<(String, i32, i32)> {
        let r = px.bounds();
        if r.is_empty() { return None }
        self.png.push((name.clone(), Todo::Tiles(px.clone(), r)));
        Some((name, r.x0, r.y0))
    }
}

fn layer_json(l: &Layer, parts: &mut Parts, page: usize) -> LayerJson {
    let kind = match &l.kind {
        Kind::Paint => KindJson::Paint, Kind::Group => KindJson::Group, Kind::Adjust => KindJson::Adjust, Kind::Page(page) => KindJson::Page { page: *page },
        Kind::Fill(color) => KindJson::Fill { color: *color }, Kind::Gradient(g) => KindJson::Gradient(g.clone()),
        Kind::Picture(p) => { let file = format!("moonnotes/picture-{}.png", l.id); parts.png.push((file.clone(), Todo::Whole(p.w, p.h, p.px.clone()))); KindJson::Picture { file, at: p.at } }
        Kind::Scene(s) => KindJson::Scene { scene: s.json(&mut parts.plain) },
    };
    let src = match &l.kind {
        Kind::Paint => parts.pixels(if page == 0 { format!("data/layer{}.png", l.id) } else { format!("moonnotes/page{page}/layer{}.png", l.id) }, &l.pixels),
        // worked out again would take a moment: as it was last drawn
        Kind::Scene(_) => parts.pixels(format!("moonnotes/scene-{}.png", l.id), &l.pixels),
        _ => None,
    };
    let mask = l.mask.as_ref().map(|m| {
        let r = m.bounds();
        if r.is_empty() { return MaskJson { blank: m.blank, src: None, x: 0, y: 0 } }
        let name = format!("moonnotes/mask-{}.png", l.id);
        parts.png.push((name.clone(), Todo::Grey(r.w() as u32, r.h() as u32, m.read(&r))));
        MaskJson { blank: m.blank, src: Some(name), x: r.x0, y: r.y0 }
    });
    let (x, y) = src.as_ref().map_or((0, 0), |s| (s.1, s.2));
    LayerJson { id: l.id, name: l.name.clone(), kind, visible: l.visible, opacity: l.opacity, blend: l.blend, clip: l.clip, locked: l.locked, lock_alpha: l.lock_alpha, reference: l.reference, draft: l.draft, tag: l.tag,
        effects: l.effects.clone(), mask, mask_on: l.mask_on, src: src.map(|s| s.0), x, y, kids: l.kids.iter().map(|k| layer_json(k, parts, page)).collect(), open: l.open }
}

fn esc(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).fold(String::new(), |mut o, c| { match c { '&' => o.push_str("&amp;"), '<' => o.push_str("&lt;"), '>' => o.push_str("&gt;"), '"' => o.push_str("&quot;"), c => o.push(c) } o })
}
/// The first page's layers in OpenRaster's words, top first.
fn stack_xml(doc: &Doc, v: &[Arc<Layer>], parts: &mut Parts, out: &mut String) {
    for l in v.iter().rev() {
        let look = format!("name=\"{}\" opacity=\"{:.4}\" visibility=\"{}\" composite-op=\"{}\"", esc(&l.name), l.opacity, if l.visible { "visible" } else { "hidden" }, l.blend.ora());
        if l.kind.is_group() && !l.has_effects() && l.mask.is_none() {
            out.push_str(&format!("<stack {look} isolation=\"{}\">", if l.blend == Blend::Through { "auto" } else { "isolate" }));
            stack_xml(doc, &l.kids, parts, out);
            out.push_str("</stack>");
            continue
        }
        // what others can't work out themselves is given to them as it looks
        let plain = matches!(l.kind, Kind::Paint) && !l.has_effects() && l.mask.is_none();
        if matches!(l.kind, Kind::Adjust) { continue }
        let name = format!("data/layer{}.png", l.id);
        let place = if plain { let r = l.pixels.bounds(); if r.is_empty() { None } else { Some((r.x0, r.y0)) } } else {
            let seen = format!("data/look{}.png", l.id);
            let px = compose::alone(doc, l);
            // only what is on the canvas: an effect or a fill has no end of its own
            let r = px.bounds().and(&doc.rect());
            if r.is_empty() { None } else { parts.png.push((seen.clone(), Todo::Px(r.w() as u32, r.h() as u32, px.read(&r)))); out.push_str(&format!("<layer {look} src=\"{seen}\" x=\"{}\" y=\"{}\"/>", r.x0, r.y0)); continue }
        };
        if let Some((x, y)) = place { out.push_str(&format!("<layer {look} src=\"{name}\" x=\"{x}\" y=\"{y}\"/>")); }
    }
}

pub fn write(f: &File) -> io::Result<Vec<u8>> { write_kept(f, &mut Kept::default()) }
/// `write`, with what the last one packed.
pub fn write_kept(f: &File, kept: &mut Kept) -> io::Result<Vec<u8>> {
    let mut parts = Parts::default();
    let pages = f.pages.iter().enumerate().map(|(i, d)| PageJson { w: d.w, h: d.h, dpi: d.dpi, paper: d.paper, active: f.active.get(i).copied().unwrap_or(0), layers: d.layers.iter().map(|l| layer_json(l, &mut parts, i)).collect() }).collect();
    let references = f.references.iter().enumerate().map(|(i, r)| { let src = format!("moonnotes/reference-{i}.png"); parts.png.push((src.clone(), Todo::Whole(r.picture.w, r.picture.h, r.picture.px.clone()))); RefJson { src, place: r.place.clone() } }).collect();
    let json = serde_json::to_vec(&DrawingJson { version: 1, at: f.at, pages, pdf: f.pdf.is_some(), references, film: f.film.clone() })?;
    let first = f.pages.first().ok_or_else(|| io::Error::other("a drawing has a page"))?;
    let mut xml = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<image version=\"0.0.3\" w=\"{}\" h=\"{}\" xres=\"{}\" yres=\"{}\"><stack>", first.w, first.h, first.dpi, first.dpi);
    stack_xml(first, &first.layers, &mut parts, &mut xml);
    if let Some(c) = first.paper {
        parts.png.push(("data/paper.png".into(), Todo::Px(first.w as u32, first.h as u32, vec![[c[0], c[1], c[2], 255]; (first.w * first.h) as usize])));
        xml.push_str("<layer name=\"Paper\" src=\"data/paper.png\" x=\"0\" y=\"0\" opacity=\"1\" visibility=\"visible\" composite-op=\"svg:src-over\"/>");
    }
    xml.push_str("</stack></image>");
    let whole = compose::flatten(first, Opts { paper: true, drafts: false });
    let (tw, th, thumb) = thumbnail(first, 256);
    parts.png.push(("mergedimage.png".into(), Todo::Px(first.w as u32, first.h as u32, whole)));
    parts.png.push(("Thumbnails/thumbnail.png".into(), Todo::Px(tw as u32, th as u32, thumb)));
    enum Keep { Px(Pixels), Whole(Arc<Vec<Px>>) }
    let old = &*kept;
    let made = parts.png.into_par_iter().map(|(n, t)| {
        let (d, k) = match t {
            Todo::Tiles(px, r) => (match old.px.get(&n) { Some((p, d)) if p.same(&px) => d.clone(), _ => Arc::new(png_of(r.w() as u32, r.h() as u32, &px.read(&r))?) }, Some(Keep::Px(px))),
            Todo::Whole(w, h, px) => (match old.whole.get(&(Arc::as_ptr(&px) as usize)) { Some((_, d)) => d.clone(), None => Arc::new(png_of(w, h, &px)?) }, Some(Keep::Whole(px))),
            Todo::Px(w, h, px) => (Arc::new(png_of(w, h, &px)?), None),
            Todo::Grey(w, h, g) => (Arc::new(png_bytes(w, h, png::ColorType::Grayscale, &g, true)?), None),
        };
        Ok((n, d, k))
    }).collect::<io::Result<Vec<_>>>()?;
    let mut now = Kept::default();
    let made: Vec<(String, Arc<Vec<u8>>)> = made.into_iter().map(|(n, d, k)| { match k { Some(Keep::Px(p)) => { now.px.insert(n.clone(), (p, d.clone())); } Some(Keep::Whole(p)) => { now.whole.insert(Arc::as_ptr(&p) as usize, (p, d.clone())); } None => {} } (n, d) }).collect();
    *kept = now;
    let mut z = zip::Writer::default();
    z.add("mimetype", b"image/openraster", false);
    z.add("stack.xml", xml.as_bytes(), true);
    z.add(OURS, &json, true);
    for (n, d) in &made { z.add(n, d, false); }
    for (n, d) in &parts.plain { z.add(n, d, true); }
    if let Some(p) = &f.pdf { z.add("moonnotes/source.pdf", p, false); }
    z.end()
}
/// A page small, smooth.
pub fn thumbnail(doc: &Doc, side: i32) -> (usize, usize, Vec<Px>) { let mut c = Composer::default(); c.update(doc); c.small(side) }

// ---------------------------------------------------------------- reading

fn put(z: &zip::Reader, name: &str, x: i32, y: i32) -> io::Result<Pixels> {
    let (w, h, px) = png_read(&z.get(name)?)?;
    let mut out = Pixels::default();
    out.write(&Rect::sized(x, y, w as i32, h as i32), &px);
    Ok(out)
}
fn layer_of(j: LayerJson, z: &zip::Reader, w: i32, h: i32, hurt: &AtomicUsize) -> io::Result<Arc<Layer>> {
    // one broken picture is a blank one, not the end of the drawing
    let bad = |_: io::Error| { hurt.fetch_add(1, Ordering::Relaxed); };
    seen_id(j.id);
    let kind = match j.kind {
        KindJson::Paint => Kind::Paint, KindJson::Group => Kind::Group, KindJson::Adjust => Kind::Adjust, KindJson::Page { page } => Kind::Page(page), KindJson::Fill { color } => Kind::Fill(color), KindJson::Gradient(g) => Kind::Gradient(g),
        KindJson::Picture { file, at } => { let (w, h, px) = z.get(&file).and_then(|b| png_read(&b)).map_err(bad).unwrap_or((1, 1, vec![[0; 4]])); Kind::Picture(Picture { w, h, px: Arc::new(px), at }) }
        KindJson::Scene { scene } => crate::safely(|| crate::three::Scene::from_json(scene, &|n| z.get(n)).map_err(|e| e.to_string())).map_or_else(|e| { bad(io::Error::other(e)); Kind::Paint }, |s| Kind::Scene(Arc::new(s))),
    };
    let mask = j.mask.map(|m| -> io::Result<Mask> {
        let mut out = Mask::new(m.blank);
        if let Some((w, h, px)) = m.src.and_then(|s| z.get(&s).and_then(|b| png_read(&b)).map_err(bad).ok()) { out.write(&Rect::sized(m.x, m.y, w as i32, h as i32), &px.iter().map(|p| p[0]).collect::<Vec<_>>()); }
        Ok(out)
    }).transpose()?;
    let pixels = match &j.src { Some(s) => put(z, s, j.x, j.y).map_err(bad).unwrap_or_default(), None => Pixels::default() };
    let kids = j.kids.into_par_iter().map(|k| layer_of(k, z, w, h, hurt)).collect::<io::Result<Vec<_>>>()?;
    let mut l = Layer { id: j.id, name: j.name, kind, visible: j.visible, opacity: j.opacity, blend: j.blend, clip: j.clip, locked: j.locked, lock_alpha: j.lock_alpha, reference: j.reference, draft: j.draft, tag: j.tag, effects: j.effects, mask, mask_on: j.mask_on, pixels, kids, open: j.open };
    l.redraw(w, h);
    Ok(Arc::new(l))
}

pub fn read(data: &[u8]) -> io::Result<File> {
    let z = zip::Reader::new(data)?;
    if !z.has(OURS) { return foreign(&z) }
    let j: DrawingJson = serde_json::from_slice(&z.get(OURS)?)?;
    let pdf = j.pdf.then(|| z.get("moonnotes/source.pdf").map(Arc::new)).transpose()?;
    let active = j.pages.iter().map(|p| p.active).collect();
    let hurt = AtomicUsize::new(0);
    let pages = j.pages.into_par_iter().map(|p| {
        if p.w < 1 || p.h < 1 || p.w > MOST || p.h > MOST { return Err(io::Error::other("the drawing's size is wrong")) }
        Ok(Doc { w: p.w, h: p.h, dpi: p.dpi, paper: p.paper, layers: p.layers.into_par_iter().map(|l| layer_of(l, &z, p.w, p.h, &hurt)).collect::<io::Result<_>>()? })
    }).collect::<io::Result<Vec<_>>>()?;
    if pages.is_empty() { return Err(io::Error::other("the drawing has no page")) }
    let references = j.references.into_iter().filter_map(|r| { let (w, h, px) = png_read(&z.get(&r.src).ok()?).ok()?; Some(Reference { picture: Picture { w, h, px: Arc::new(px), at: Affine::ID }, place: r.place }) }).collect();
    Ok(File { at: j.at.min(pages.len() - 1), pages, active, pdf, references, film: j.film, hurt: hurt.into_inner() })
}
/// A canvas's longest side.
pub const MOST: i32 = 20_000;

/// One written by another program.
fn foreign(z: &zip::Reader) -> io::Result<File> {
    use quick_xml::events::Event;
    let xml = z.get("stack.xml")?;
    let mut r = quick_xml::Reader::from_reader(xml.as_slice());
    let (mut w, mut h, mut dpi) = (0, 0, 72);
    let mut open: Vec<Layer> = vec![];
    let mut top: Vec<Arc<Layer>> = vec![];
    let attr = |e: &quick_xml::events::BytesStart, n: &str| e.attributes().with_checks(false).flatten().find(|a| a.key.as_ref() == n.as_bytes()).and_then(|a| a.unescape_value().ok().map(|v| v.into_owned()));
    let look = |l: &mut Layer, e: &quick_xml::events::BytesStart| {
        l.opacity = attr(e, "opacity").and_then(|v| v.parse().ok()).unwrap_or(1f32).clamp(0., 1.);
        l.visible = attr(e, "visibility").as_deref() != Some("hidden");
        let op = Blend::from_ora(attr(e, "composite-op").as_deref().unwrap_or(""));
        l.blend = if l.kind.is_group() && op == Blend::Normal && attr(e, "isolation").as_deref() != Some("isolate") { Blend::Through } else { op };
    };
    loop {
        let ev = r.read_event().map_err(io::Error::other)?;
        match &ev {
            Event::Start(e) | Event::Empty(e) => match e.name().as_ref() {
                b"image" => { let n = |k: &str| attr(e, k).and_then(|v| v.parse::<i32>().ok()); (w, h, dpi) = (n("w").unwrap_or(0), n("h").unwrap_or(0), n("xres").unwrap_or(72).max(1) as u32); }
                b"stack" => { let mut g = Layer::new(attr(e, "name").unwrap_or_default(), Kind::Group); look(&mut g, e); if matches!(ev, Event::Start(_)) { open.push(g); } }
                b"layer" => {
                    let n = |k: &str| attr(e, k).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.) as i32;
                    let mut l = Layer::new(attr(e, "name").unwrap_or_default(), Kind::Paint);
                    look(&mut l, e);
                    if let Some(p) = attr(e, "src").and_then(|s| put(z, &s, n("x"), n("y")).ok()) { l.pixels = p; }
                    match open.last_mut() { Some(g) => g.kids.push(Arc::new(l)), None => top.push(Arc::new(l)) }
                }
                _ => {}
            },
            Event::End(e) if e.name().as_ref() == b"stack" => {
                let Some(mut g) = open.pop() else { continue };
                // listed top first there
                g.kids.reverse();
                match open.last_mut() { Some(up) => up.kids.push(Arc::new(g)), None => top = g.kids }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if w < 1 || h < 1 || w > MOST || h > MOST { return Err(io::Error::other("the drawing's size is wrong")) }
    let doc = Doc { w, h, dpi, paper: None, layers: top };
    Ok(File { active: vec![doc.first_paint().unwrap_or(0)], pages: vec![doc], ..File::default() })
}

/// The picture of the whole drawing in a file, as a PNG, without reading its layers.
pub fn merged(data: &[u8]) -> io::Result<Vec<u8>> { zip::Reader::new(data)?.get("mergedimage.png") }

/// A new drawing with one empty layer.
pub fn blank(w: i32, h: i32, dpi: u32, paper: Option<[u8; 3]>, layer: &str) -> File {
    let l = Layer::new(layer, Kind::Paint);
    File { active: vec![l.id], pages: vec![Doc { w, h, dpi, paper, layers: vec![Arc::new(l)] }], ..File::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::Fx;
    fn drawing() -> File {
        let mut f = blank(500, 300, 144, Some([250, 245, 235]), "Çizgi \"1\" <a>");
        let d = &mut f.pages[0];
        let a = f.active[0];
        d.edit(a).unwrap().pixels.write(&Rect::new(-20, 30, 280, 90), &(0..300 * 60).map(|i| premul([(i % 255) as u8, 40, 200, (i % 200) as u8 + 55])).collect::<Vec<_>>());
        let mut g = Layer::new("grup", Kind::Group);
        g.blend = Blend::Multiply;
        let mut l = Layer::new("maske", Kind::Paint);
        l.pixels.write(&Rect::new(100, 100, 200, 200), &[[90, 0, 0, 255]; 10_000]);
        let mut m = Mask::new(255);
        m.write(&Rect::new(120, 120, 140, 140), &[0; 400]);
        l.mask = Some(m);
        l.effects.push(Effect::new(Fx::all()[0].clone()));
        l.clip = true;
        g.kids.push(Arc::new(l));
        d.layers.push(Arc::new(g));
        let mut p = Layer::new("resim", Kind::Picture(Picture::new(20, 10, vec![[0, 255, 0, 255]; 200]).fit(&Rect::new(300, 100, 400, 200))));
        p.redraw(500, 300);
        d.layers.push(Arc::new(p));
        let mut c = Layer::new("renk", Kind::Fill([255, 0, 0, 20]));
        c.redraw(500, 300);
        d.layers.push(Arc::new(c));
        f.pages.push(Doc::new(80, 80));
        f.pdf = Some(Arc::new(b"%PDF-1.4 test".to_vec()));
        f.references.push(Reference { picture: Picture::new(2, 1, vec![[1, 2, 3, 255]; 2]), place: Place { x: 0.5, ..Place::default() } });
        f
    }
    #[test]
    fn a_drawing_comes_back_whole() {
        let f = drawing();
        let bytes = write(&f).unwrap();
        let g = read(&bytes).unwrap();
        assert_eq!((g.pages.len(), g.pages[0].dpi, g.active.clone()), (2, 144, vec![f.active[0], 0]));
        assert!(compose::flatten(&f.pages[0], Opts::default()) == compose::flatten(&g.pages[0], Opts::default()));
        assert_eq!(g.pdf.as_deref().map(|p| p.len()), Some(13));
        assert_eq!(g.references[0].place.x, 0.5);
        let names = |f: &File| f.pages[0].rows(true).iter().map(|(l, d)| (l.id, l.name.clone(), *d, l.clip, l.effects.len(), l.mask.is_some())).collect::<Vec<_>>();
        assert_eq!(names(&f), names(&g));
        // pixels past the canvas are kept
        assert_ne!(g.pages[0].get(f.active[0]).unwrap().pixels.at(-10, 40)[3], 0);
        let mut kept = Kept::default();
        assert!(write_kept(&f, &mut kept).unwrap() == bytes && !kept.px.is_empty() && write_kept(&f, &mut kept).unwrap() == bytes);
        let (w, h, px) = png_read(&merged(&bytes).unwrap()).unwrap();
        assert_eq!((w, h), (500, 300));
        assert!(px == compose::flatten(&f.pages[0], Opts::default()));
    }
    #[test]
    fn others_see_the_layers_and_theirs_are_read() {
        let f = drawing();
        let bytes = write(&f).unwrap();
        // as another program would save it: without our folder
        let z = zip::Reader::new(&bytes).unwrap();
        let mut w = zip::Writer::default();
        for n in z.names().filter(|n| !n.starts_with("moonnotes/")) { w.add(n, &z.get(n).unwrap(), false); }
        let g = read(&w.end().unwrap()).unwrap();
        let d = &g.pages[0];
        assert_eq!(d.rows(true).iter().map(|(l, _)| l.name.clone()).collect::<Vec<_>>(), ["renk", "resim", "grup", "maske", "Çizgi \"1\" <a>", "Paper"]);
        let (a, b) = (compose::flatten(&f.pages[0], Opts::default()), compose::flatten(d, Opts::default()));
        let worst = a.iter().zip(&b).flat_map(|(p, q)| (0..4).map(move |i| (p[i] as i32 - q[i] as i32).abs())).max().unwrap();
        assert!(worst <= 1, "{worst}");
    }
    #[test]
    fn one_broken_picture_is_not_the_end_of_the_drawing() {
        let f = drawing();
        let bytes = write(&f).unwrap();
        let z = zip::Reader::new(&bytes).unwrap();
        let pictures: Vec<String> = z.names().filter(|n| n.starts_with("data/layer")).map(String::from).collect();
        assert!(!pictures.is_empty());
        for bad in &pictures {
            let mut w = zip::Writer::default();
            for n in z.names() { w.add(n, if n == bad { b"broken" } else { &*Box::leak(z.get(n).unwrap().into_boxed_slice()) }, false); }
            let g = read(&w.end().unwrap()).unwrap();
            assert_eq!((g.hurt, g.pages.len(), g.pages[0].rows(true).len()), (1, 2, f.pages[0].rows(true).len()), "{bad}");
            compose::flatten(&g.pages[0], Opts::default());
        }
        assert_eq!(read(&bytes).unwrap().hurt, 0);
    }
    #[test]
    fn a_broken_file_is_an_error_not_a_crash() {
        let bytes = write(&drawing()).unwrap();
        assert!(read(b"nothing").is_err());
        for cut in [100, bytes.len() / 2, bytes.len() - 10] { assert!(read(&bytes[..cut]).is_err()); }
        let mut b = bytes.clone();
        for i in (200..b.len()).step_by(977) { b[i] ^= 0x55; }
        let _ = read(&b);
    }
}
