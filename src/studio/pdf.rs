//! A PDF to draw on: each of its pages under a page of the drawing. Windows itself draws them
//! (`Windows.Data.Pdf`). Written out again, the PDF's own pages stay what they were (text that can
//! be selected, sharp at any size) with the drawing laid over them.

use super::*;
use crate::design::ToastTone;
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};
use moon_draw::compose::{self, Opts};
use moon_draw::doc::Picture;
use moon_draw::geom::{Affine, Rect};
use moon_draw::tile::{Pixels, Px, straight};
use std::io;

/// How finely a page is drawn.
const DPI: f32 = 200.;
const LONGEST: f32 = 6000.;
type Bytes = Arc<Vec<u8>>;

/// The pages' sizes in points.
#[cfg(windows)]
mod sys {
    use super::{Bytes, Pixels, Rect};
    use std::sync::{Arc, Mutex};
    use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
    use windows::Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream};
    /// The one last read stays open: its pages are asked for one after another.
    static OPEN: Mutex<Option<(Bytes, PdfDocument)>> = Mutex::new(None);
    fn open(pdf: &Bytes) -> windows::core::Result<PdfDocument> {
        let mut o = OPEN.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((b, d)) = &*o && Arc::ptr_eq(b, pdf) { return Ok(d.clone()) }
        let s = InMemoryRandomAccessStream::new()?;
        let w = DataWriter::CreateDataWriter(&s)?;
        w.WriteBytes(pdf)?;
        w.StoreAsync()?.get()?;
        w.DetachStream()?;
        s.Seek(0)?;
        let d = PdfDocument::LoadFromStreamAsync(&s)?.get()?;
        *o = Some((pdf.clone(), d.clone()));
        Ok(d)
    }
    pub fn sizes(pdf: &Bytes) -> Result<Vec<(f32, f32)>, String> {
        let go = || -> windows::core::Result<Vec<(f32, f32)>> { let d = open(pdf)?; (0..d.PageCount()?).map(|i| { let s = d.GetPage(i)?.Size()?; Ok((s.Width * 0.75, s.Height * 0.75)) }).collect() };
        go().map_err(|e| e.message())
    }
    pub fn draw(pdf: &Bytes, page: u32, w: i32, h: i32) -> Result<Pixels, String> {
        let go = || -> windows::core::Result<Vec<u8>> {
            let p = open(pdf)?.GetPage(page)?;
            let o = PdfPageRenderOptions::new()?;
            o.SetDestinationWidth(w as u32)?;
            o.SetDestinationHeight(h as u32)?;
            let s = InMemoryRandomAccessStream::new()?;
            p.RenderWithOptionsToStreamAsync(&s, &o)?.get()?;
            let n = s.Size()? as u32;
            let r = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
            r.LoadAsync(n)?.get()?;
            let mut out = vec![0; n as usize];
            r.ReadBytes(&mut out)?;
            Ok(out)
        };
        let p = super::refs::decode(&go().map_err(|e| e.message())?)?;
        let mut px = Pixels::default();
        px.write(&Rect::new(0, 0, p.w as i32, p.h as i32), &p.px);
        Ok(px)
    }
}
#[cfg(not(windows))]
mod sys {
    use super::{Bytes, Pixels};
    const NO: &str = "this system can't draw a PDF here";
    pub fn sizes(_: &Bytes) -> Result<Vec<(f32, f32)>, String> { Err(NO.into()) }
    pub fn draw(_: &Bytes, _: u32, _: i32, _: i32) -> Result<Pixels, String> { Err(NO.into()) }
}

impl StudioView {
    pub(super) fn ask_pdf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = crate::devtools::take_pick();
        let rx = picked.is_none().then(|| cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(tr("打开", "Open").into()), extensions: Some(vec!["pdf".into()]) }));
        cx.spawn_in(window, async move |me, cx| {
            let paths = match rx { Some(rx) => rx.await.ok().and_then(Result::ok).flatten(), None => picked };
            if let Some(p) = paths.and_then(|v| v.into_iter().next()) { let _ = me.update(cx, |me, cx| me.take_pdf(p, cx)); }
        }).detach();
    }
    /// The PDF's pages become pages of the drawing, after this one (or instead of it, when it is empty).
    pub(super) fn take_pdf(&mut self, p: PathBuf, cx: &mut Context<Self>) {
        self.toast(ToastTone::Info, tr("正在读取 PDF…", "Reading the PDF…"), cx);
        // a second one's pages come in as pictures: a drawing carries one PDF
        let own = self.pdf.is_none();
        cx.spawn(async move |me, cx| {
            let got = cx.background_executor().spawn(async move {
                let b: Bytes = Arc::new(std::fs::read(&p).map_err(|e| e.to_string())?);
                let sizes = sys::sizes(&b)?;
                if sizes.is_empty() { return Err(tr("里面没有页面", "It has no pages").to_string()) }
                let mut docs = vec![];
                for (i, (w, h)) in sizes.iter().enumerate() { docs.push(page_doc(&b, i as u32, *w, *h, own)?); }
                Ok((b, docs))
            }).await;
            let _ = me.update(cx, |me, cx| match got { Ok((b, d)) => me.took_pdf(b, d, own, cx), Err(e) => me.toast(ToastTone::Error, format!("{}: {e}", tr("无法打开 PDF", "The PDF can't be opened")), cx) });
        }).detach();
    }
    fn took_pdf(&mut self, b: Bytes, docs: Vec<Doc>, own: bool, cx: &mut Context<Self>) {
        if !self.ready() || self.read_only { return }
        if own { self.pdf = Some(b); }
        let new = docs.into_iter().map(|d| { let mut s = Studio::new(d); s.active = s.doc.layers.last().map_or(0, |l| l.id); s });
        let empty = self.pages.len() == 1 && self.s().can_undo().is_none() && self.s().doc.rows(true).iter().all(|(l, _)| l.kind.paintable() && l.pixels.tiles.is_empty());
        let at = if empty { self.saver.extra += self.pages[0].version; self.pages.clear(); 0 } else { self.at + 1 };
        self.pages.splice(at..at, new);
        self.saver.extra += 1;
        self.at = usize::MAX;
        self.go_to_page(at, cx);
        self.changed(cx);
    }
    /// Pages of the PDF that are seen now or next get their pixels; the others let go of theirs.
    pub(super) fn opened(&mut self, cx: &mut Context<Self>) {
        let Some(pdf) = self.pdf.clone() else { return };
        // the first one is the file's own picture
        let near = [self.at, self.at + 1, self.at.saturating_sub(1), 0];
        for (i, p) in self.pages.iter_mut().enumerate() { if !near.contains(&i) { for (id, _) in pdf_layers(&p.doc, false) { p.supply(id, &Pixels::default()); } } }
        let Some((i, id, page, w, h)) = near.iter().find_map(|i| { let d = &self.pages.get(*i)?.doc; pdf_layers(d, true).first().map(|(id, page)| (*i, *id, *page, d.w, d.h)) }) else { return };
        let _ = i;
        if std::mem::replace(&mut self.pdf_busy, true) { return }
        cx.spawn(async move |me, cx| {
            let got = cx.background_executor().spawn(async move { sys::draw(&pdf, page, w, h) }).await;
            let _ = me.update(cx, |me, cx| {
                me.pdf_busy = false;
                match got {
                    Ok(px) => { for p in &mut me.pages { if p.doc.get(id).is_some() { p.supply(id, &px); } } me.show(cx); me.opened(cx); }
                    Err(e) => me.toast(ToastTone::Error, format!("{}: {e}", tr("无法显示 PDF 页面", "A page of the PDF can't be shown")), cx),
                }
            });
        }).detach();
    }
}
/// The layers that show a page of the PDF; `bare`: those without their pixels.
fn pdf_layers(d: &Doc, bare: bool) -> Vec<(Id, u32)> { d.rows(true).iter().filter_map(|(l, _)| match l.kind { Kind::Page(n) if !bare || l.pixels.tiles.is_empty() => Some((l.id, n)), _ => None }).collect() }

fn page_doc(pdf: &Bytes, i: u32, w: f32, h: f32, own: bool) -> Result<Doc, String> {
    let k = (DPI / 72.).min(LONGEST / w.max(h).max(1.));
    let (pw, ph) = (((w * k).round() as i32).max(1), ((h * k).round() as i32).max(1));
    let name = format!("PDF {}", i + 1);
    let mut under = if own { Layer::new(name, Kind::Page(i)) } else {
        let r = Rect::new(0, 0, pw, ph);
        Layer::new(name, Kind::Picture(Picture { w: pw as u32, h: ph as u32, px: Arc::new(sys::draw(pdf, i, pw, ph)?.read(&r)), at: Affine::ID }))
    };
    under.locked = true;
    under.redraw(pw, ph);
    Ok(Doc { w: pw, h: ph, dpi: (k * 72.).round() as u32, paper: Some([255; 3]), layers: vec![Arc::new(under), Arc::new(Layer::new(format!("{} 1", tr("绘画层", "Layer")), Kind::Paint))] })
}

// ---------------------------------------------------------------- writing one

fn say(e: lopdf::Error) -> io::Error { io::Error::other(e.to_string()) }
fn packed(b: &[u8]) -> Vec<u8> { miniz_oxide::deflate::compress_to_vec_zlib(b, 6) }

/// The page's own layer, when nothing was done to it and it lies under everything: the PDF's own page serves then.
fn plain_page(d: &Doc) -> Option<(Id, u32)> {
    let l = d.layers.iter().find(|l| l.visible)?;
    match l.kind { Kind::Page(n) if l.opacity >= 0.999 && l.blend == moon_draw::blend::Blend::Normal && !l.has_effects() && l.mask.is_none() => Some((l.id, n)), _ => None }
}

/// Every page as one PDF.
pub fn write(f: &ora::File) -> io::Result<Vec<u8>> {
    let mut out = f.pdf.as_ref().and_then(|b| Document::load_mem(b).ok()).filter(|d| !d.is_encrypted()).unwrap_or_else(|| Document::with_version("1.5"));
    let old: Vec<ObjectId> = out.get_pages().into_values().collect();
    let root = out.new_object_id();
    let mut kids: Vec<ObjectId> = vec![];
    for d in &f.pages {
        let id = match plain_page(d).and_then(|(l, n)| Some((l, *old.get(n as usize)?))) {
            Some((layer, page)) => {
                let mut over = Doc { paper: None, ..d.clone() };
                over.layers.retain(|l| l.id != layer);
                let px = compose::region(&over, &over.rect(), Opts { paper: false, drafts: false });
                over_page(&mut out, page, root, d.w, d.h, &px)?
            }
            None => {
                // a page that is no longer as it was needs its pixels
                let mut d = d.clone();
                if let Some(pdf) = &f.pdf { for (id, n) in pdf_layers(&d, true) { if let (Ok(px), Some(l)) = (sys::draw(pdf, n, d.w, d.h), d.edit(id)) { l.pixels = px; } } }
                whole_page(&mut out, root, &d)?
            }
        };
        kids.push(id);
    }
    let n = kids.len() as i64;
    out.objects.insert(root, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids.into_iter().map(Object::Reference).collect::<Vec<_>>(), "Count" => n }));
    let catalog = match out.trailer.get(b"Root").and_then(|r| r.as_reference()) { Ok(c) => c, Err(_) => { let c = out.add_object(dictionary! { "Type" => "Catalog" }); out.trailer.set("Root", c); c } };
    out.get_object_mut(catalog).and_then(|o| o.as_dict_mut()).map_err(say)?.set("Pages", root);
    out.prune_objects();
    let mut b = vec![];
    out.save_to(&mut b)?;
    Ok(b)
}

/// What a page has itself or from the tree over it.
fn inherited(d: &Document, page: ObjectId, key: &[u8]) -> Option<Object> {
    let mut at = page;
    for _ in 0..32 {
        let q = d.get_object(at).ok()?.as_dict().ok()?;
        if let Ok(v) = q.get(key) { return Some(d.dereference(v).map(|(_, o)| o.clone()).unwrap_or_else(|_| v.clone())) }
        at = q.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}
fn number(d: &Document, o: &Object) -> Option<f32> { let o = d.dereference(o).ok()?.1; o.as_float().ok().or_else(|| o.as_i64().ok().map(|v| v as f32)) }

/// The unit square laid over a page's box as the page is shown, turned `r` degrees.
fn laid(b: [f32; 4], r: i64) -> [f32; 6] {
    let (x, y, w, h) = (b[0], b[1], b[2] - b[0], b[3] - b[1]);
    match r.rem_euclid(360) { 90 => [0., h, -w, 0., x + w, y], 180 => [-w, 0., 0., -h, x + w, y + h], 270 => [0., -h, w, 0., x, y + h], _ => [w, 0., 0., h, x, y] }
}

/// The page as it was, the drawing over it.
fn over_page(out: &mut Document, page: ObjectId, root: ObjectId, w: i32, h: i32, px: &[Px]) -> io::Result<ObjectId> {
    let mut q = out.get_object(page).and_then(|o| o.as_dict()).map_err(say)?.clone();
    for k in ["MediaBox", "CropBox", "Rotate", "Resources"] { if let Some(v) = inherited(out, page, k.as_bytes()) { q.set(k, v); } }
    q.set("Parent", root);
    let r = covered(px, w, h);
    if !r.is_empty() {
        let square: Option<Vec<f32>> = q.get(b"CropBox").or_else(|_| q.get(b"MediaBox")).ok().and_then(|o| o.as_array().ok()).map(|a| a.iter().filter_map(|v| number(out, v)).collect());
        let b = square.filter(|v| v.len() == 4).map_or([0., 0., 612., 792.], |v| [v[0].min(v[2]), v[1].min(v[3]), v[0].max(v[2]), v[1].max(v[3])]);
        let m = laid(b, q.get(b"Rotate").and_then(|o| o.as_i64()).unwrap_or(0));
        let im = image(out, px, w, &r, true)?;
        let mut res = q.get(b"Resources").and_then(|o| o.as_dict().or_else(|_| out.dereference(o)?.1.as_dict())).cloned().unwrap_or_default();
        let mut xs = res.get(b"XObject").ok().and_then(|o| out.dereference(o).ok()).and_then(|(_, o)| o.as_dict().ok().cloned()).unwrap_or_default();
        // a page written here before has a picture by that name already
        let name = (1..).map(|i| format!("MoonDrawing{i}")).find(|n| !xs.has(n.as_bytes())).expect("some number is free");
        let (fw, fh) = (w as f32, h as f32);
        let body = format!("Q q {} {} {} {} {} {} cm {} 0 0 {} {} {} cm /{name} Do Q", m[0], m[1], m[2], m[3], m[4], m[5], r.w() as f32 / fw, r.h() as f32 / fh, r.x0 as f32 / fw, 1. - r.y1 as f32 / fh);
        let (first, last) = (out.add_object(Stream::new(Dictionary::new(), b"q ".to_vec())), out.add_object(Stream::new(Dictionary::new(), body.into_bytes())));
        let mut all = vec![Object::Reference(first)];
        match q.get(b"Contents").ok().cloned() { Some(Object::Array(a)) => all.extend(a), Some(Object::Reference(c)) => match out.get_object(c) { Ok(Object::Array(a)) => all.extend(a.clone()), _ => all.push(Object::Reference(c)) }, _ => {} }
        all.push(Object::Reference(last));
        q.set("Contents", all);
        xs.set(name, im);
        res.set("XObject", xs);
        q.set("Resources", res);
    }
    Ok(out.add_object(q))
}
/// A page that is one picture.
fn whole_page(out: &mut Document, root: ObjectId, d: &Doc) -> io::Result<ObjectId> {
    let mut d = d.clone();
    d.paper.get_or_insert([255; 3]);
    let px = compose::region(&d, &d.rect(), Opts { paper: true, drafts: false });
    let im = image(out, &px, d.w, &d.rect(), false)?;
    let k = 72. / d.dpi.max(1) as f32;
    let (w, h) = (d.w as f32 * k, d.h as f32 * k);
    let body = out.add_object(Stream::new(Dictionary::new(), format!("q {w} 0 0 {h} 0 0 cm /MoonDrawing Do Q").into_bytes()));
    Ok(out.add_object(dictionary! { "Type" => "Page", "Parent" => root, "MediaBox" => vec![0.into(), 0.into(), Object::Real(w), Object::Real(h)], "Contents" => body, "Resources" => dictionary! { "XObject" => dictionary! { "MoonDrawing" => im } } }))
}
/// What of the canvas has anything on it.
fn covered(px: &[Px], w: i32, h: i32) -> Rect {
    let mut r = Rect::EMPTY;
    for y in 0..h { let row = &px[(y * w) as usize..((y + 1) * w) as usize]; if let Some(a) = row.iter().position(|p| p[3] > 0) { let b = row.iter().rposition(|p| p[3] > 0).unwrap_or(a); r = r.or(&Rect::new(a as i32, y, b as i32 + 1, y + 1)); } }
    r
}
/// `r` of `px` as a picture in the file, with how much it covers when `clear`.
fn image(out: &mut Document, px: &[Px], w: i32, r: &Rect, clear: bool) -> io::Result<ObjectId> {
    let (mut rgb, mut a) = (Vec::with_capacity((r.w() * r.h() * 3) as usize), vec![]);
    for y in r.y0..r.y1 { for x in r.x0..r.x1 { let p = straight(px[(y * w + x) as usize]); rgb.extend_from_slice(&p[..3]); if clear { a.push(p[3]); } } }
    let mut d = dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => r.w() as i64, "Height" => r.h() as i64, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8 };
    let exact = packed(&rgb);
    // a photo or a painting is far smaller as a JPEG; lines stay exact
    let photo = if clear { None } else { Some(export::jpg_of(r.w() as u32, r.h() as u32, &rgb)?).filter(|j| j.len() * 3 < exact.len()) };
    let data = match photo { Some(j) => { d.set("Filter", "DCTDecode"); j } None => { d.set("Filter", "FlateDecode"); exact } };
    if clear {
        let m = dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => r.w() as i64, "Height" => r.h() as i64, "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8, "Filter" => "FlateDecode" };
        let m = out.add_object(Stream::new(m, packed(&a)).with_compression(false));
        d.set("SMask", m);
    }
    Ok(out.add_object(Stream::new(d, data).with_compression(false)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    use moon_draw::tile::premul;
    fn doc(w: i32, h: i32, kind: Option<Kind>, dot: Rect) -> Doc {
        let mut l = Layer::new("a", Kind::Paint);
        l.pixels.write(&dot, &vec![premul([255, 0, 0, 255]); (dot.w() * dot.h()) as usize]);
        let mut layers: Vec<Arc<Layer>> = kind.map(|k| Arc::new(Layer::new("pdf", k))).into_iter().collect();
        layers.push(Arc::new(l));
        Doc { dpi: 72, layers, ..Doc::new(w, h) }
    }
    #[test]
    fn the_drawing_lies_as_the_page_is_shown() {
        // the unit square's corners land on the box's, turned
        let at = |m: [f32; 6], u: f32, v: f32| (m[0] * u + m[2] * v + m[4], m[1] * u + m[3] * v + m[5]);
        let b = [10., 20., 110., 220.];
        assert_eq!((at(laid(b, 0), 0., 0.), at(laid(b, 0), 1., 1.)), ((10., 20.), (110., 220.)));
        // shown a quarter to the right, the page's lower left is at the top left
        assert_eq!((at(laid(b, 90), 0., 1.), at(laid(b, 90), 1., 1.)), ((10., 20.), (10., 220.)));
        assert_eq!((at(laid(b, 180), 0., 1.), at(laid(b, 270), 0., 1.)), ((110., 20.), (110., 220.)));
    }
    #[cfg(windows)]
    #[test]
    fn a_pdf_is_drawn_on_and_written_again() {
        // a PDF made here: one tall page with a red square, one wide page
        let red = Rect::new(20, 30, 60, 70);
        let first = Arc::new(write(&ora::File { pages: vec![doc(200, 300, None, red), doc(300, 100, None, Rect::new(0, 0, 10, 10))], ..Default::default() }).unwrap());
        let s = sys::sizes(&first).unwrap();
        assert!(s.len() == 2 && (s[0].0 - 200.).abs() < 1. && (s[0].1 - 300.).abs() < 1. && s[1].0 > s[1].1);
        let px = sys::draw(&first, 0, 200, 300).unwrap();
        let near = |p: Px, c: [i32; 3]| (0..3).all(|i| (p[i] as i32 - c[i]).abs() < 12);
        assert!(near(px.at(40, 50), [255, 0, 0]) && near(px.at(100, 150), [255, 255, 255]), "{:?}", px.at(40, 50));
        // drawn on, turned sideways, and written: the old page stays, the new mark is where it was drawn
        let mut d = Document::load_mem(&first).unwrap();
        let p1 = *d.get_pages().get(&1).unwrap();
        d.get_object_mut(p1).unwrap().as_dict_mut().unwrap().set("Rotate", 90);
        let mut b = vec![];
        d.save_to(&mut b).unwrap();
        let turned = Arc::new(b);
        let f = ora::File { pages: vec![doc(300, 200, Some(Kind::Page(0)), Rect::new(200, 20, 240, 60)), doc(300, 100, Some(Kind::Page(1)), Rect::EMPTY)], pdf: Some(turned), ..Default::default() };
        let again = Arc::new(write(&f).unwrap());
        assert_eq!(sys::sizes(&again).unwrap().len(), 2);
        let px = sys::draw(&again, 0, 300, 200).unwrap();
        // turned right, (40, 50) of 200 × 300 is at (300 − 50, 40)
        assert!(near(px.at(250, 40), [255, 0, 0]), "the page's own: {:?}", px.at(250, 40));
        assert!(near(px.at(210, 30), [255, 0, 0]) && near(px.at(100, 150), [255, 255, 255]), "drawn: {:?}, the paper: {:?}, {:?}", px.at(210, 30), px.at(100, 150), px.at(100, 100));
    }
}
