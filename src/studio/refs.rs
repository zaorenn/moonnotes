//! Pictures to draw after: under the drawing, faint, to trace; or in little windows over the
//! canvas, to look at, zoom and pick colours from. And pictures brought in as layers.

use super::*;
use crate::design::{self, ToastTone, color};
use moon_draw::doc::Picture;
use moon_draw::ora::{Place, Reference};
use moon_draw::tile::{Px, premul};

/// What a picture is brought in for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Use { Trace, Layer, Pixels, Window }

/// A reference's window: its picture small enough to show, as it is mirrored or greyed now.
pub struct RefView { pub picture: Picture, pub place: Place, shown: Option<((bool, bool), Arc<RenderImage>, (f32, f32))>, body: Rc<Cell<Bounds<Pixels>>> }
#[derive(Clone, Copy, PartialEq)]
enum Part { Move, Pan, Size }
/// One being dragged.
pub struct RefDrag { at: usize, part: Part, from: Point<Pixels>, start: Place }

const HEAD: f32 = 30.;
/// More pixels than this a side are not shown in so small a window.
const SHOWN: usize = 2048;

impl RefView {
    pub fn new(r: Reference) -> RefView { RefView { picture: r.picture, place: r.place, shown: None, body: Rc::default() } }
    pub fn kept(&self) -> Reference { Reference { picture: self.picture.clone(), place: self.place.clone() } }
    fn image(&mut self) -> Option<(Arc<RenderImage>, (f32, f32))> {
        let how = (self.place.flip, self.place.grey);
        if let Some((h, im, s)) = &self.shown && *h == how { return Some((im.clone(), *s)) }
        let (w, h) = (self.picture.w as usize, self.picture.h as usize);
        let k = w.max(h).div_ceil(SHOWN).max(1);
        let (sw, sh) = ((w / k).max(1), (h / k).max(1));
        let px: Vec<Px> = (0..sw * sh).map(|i| {
            let (x, y) = (if how.0 { sw - 1 - i % sw } else { i % sw }, i / sw);
            let mut s = [0u32; 4];
            let mut n = 0;
            for dy in 0..k { for dx in 0..k { if let Some(p) = self.picture.px.get((y * k + dy) * w + x * k + dx) { for c in 0..4 { s[c] += p[c] as u32; } n += 1; } } }
            let p = s.map(|v| (v / n.max(1)) as u8);
            if how.1 { let g = ((p[0] as u32 * 77 + p[1] as u32 * 150 + p[2] as u32 * 29) >> 8) as u8; [g, g, g, p[3]] } else { p }
        }).collect();
        let im = screen::image_of(sw, sh, &px)?;
        self.shown = Some((how, im.clone(), (w as f32, h as f32)));
        Some((im, (w as f32, h as f32)))
    }
    /// Where the whole picture lies when its window's inside is `b`.
    fn lie(&self, b: Bounds<Pixels>) -> Bounds<Pixels> {
        let (w, h) = (self.picture.w.max(1) as f32, self.picture.h.max(1) as f32);
        let k = (f32::from(b.size.width) / w).min(f32::from(b.size.height) / h) * self.place.zoom;
        Bounds::new(b.center() - point(px(self.place.cx * w * k), px(self.place.cy * h * k)), size(px(w * k), px(h * k)))
    }
    fn zoom_at(&mut self, p: Point<Pixels>, by: f32) {
        let b = self.body.get();
        let l = self.lie(b);
        let t = (f32::from(p.x - l.left()) / f32::from(l.size.width).max(1.), f32::from(p.y - l.top()) / f32::from(l.size.height).max(1.));
        self.place.zoom = (self.place.zoom * by).clamp(0.2, 40.);
        let l2 = self.lie(b);
        // the point under the pointer stays there
        self.place.cx += t.0 - f32::from(p.x - l2.left()) / f32::from(l2.size.width).max(1.);
        self.place.cy += t.1 - f32::from(p.y - l2.top()) / f32::from(l2.size.height).max(1.);
    }
    fn color_at(&self, p: Point<Pixels>) -> Option<[u8; 3]> {
        let l = self.lie(self.body.get());
        let (mut u, v) = (f32::from(p.x - l.left()) / f32::from(l.size.width), f32::from(p.y - l.top()) / f32::from(l.size.height));
        if self.place.flip { u = 1. - u; }
        if !(0. ..1.).contains(&u) || !(0. ..1.).contains(&v) { return None }
        let c = moon_draw::tile::straight(*self.picture.px.get((v * self.picture.h as f32) as usize * self.picture.w as usize + (u * self.picture.w as f32) as usize)?);
        (c[3] > 0).then_some([c[0], c[1], c[2]])
    }
}

/// The windows over the canvas.
pub fn render(me: &mut StudioView, _: &mut Window, cx: &mut Context<StudioView>) -> Vec<AnyElement> {
    let picking = me.tool == Tool::Picker || me.mods.alt;
    let mut out = vec![];
    for i in 0..me.refs.len() {
        let Some((im, _)) = me.refs[i].image() else { continue };
        let p = me.refs[i].place.clone();
        if !p.shown { continue }
        let (area, body) = (me.bounds.size, me.refs[i].body.clone());
        // kept within reach when the window got smaller
        let (x, y) = (p.x.min(f32::from(area.width) - 60.).max(0.), p.y.min(f32::from(area.height) - HEAD).max(0.));
        let lie = { let r = &me.refs[i]; let b = body.get(); r.lie(b) };
        let w = cx.weak_entity();
        let grab = |part: Part| on(&w, move |me, ev: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            me.focus(window, cx);
            if part == Part::Pan && (me.tool == Tool::Picker || ev.modifiers.alt) { if let Some(c) = me.refs[i].color_at(ev.position) { me.set_color(c, cx); me.used_color(); } return }
            me.ref_drag = Some(RefDrag { at: i, part, from: ev.position, start: me.refs[i].place.clone() });
            cx.notify();
        });
        let set = |f: fn(&mut Place)| on(&w, move |me, _: &ClickEvent, _, cx| { if let Some(r) = me.refs.get_mut(i) { f(&mut r.place); } me.refs_changed(cx); });
        let head = div().id(("ref-head", i)).h(px(HEAD)).pl(px(10.)).pr(px(2.)).flex().items_center().gap(px(1.)).cursor(CursorStyle::OpenHand).on_mouse_down(MouseButton::Left, grab(Part::Move))
            .child(design::icon("studio/target", 13., color::muted_foreground())).child(div().flex_1())
            .child(me.mini(("ref-flip", i), "studio/flip-h", tr("Mirror"), p.flip).on_click(set(|p| p.flip = !p.flip)))
            .child(me.mini(("ref-grey", i), "studio/adjust", tr("Grey (to see the tones)"), p.grey).on_click(set(|p| p.grey = !p.grey)))
            .child(me.mini(("ref-fit", i), "studio/fit", tr("All of it"), false).on_click(set(|p| (p.zoom, p.cx, p.cy) = (1., 0.5, 0.5))))
            .child(me.mini(("ref-under", i), "studio/trace", tr("Lay it under, to trace"), false).on_click(cx.listener(move |me, _, _, cx| { if i < me.refs.len() { let r = me.refs.remove(i); me.trace(r.picture, tr("Trace").into(), cx); me.refs_changed(cx); } })))
            .child(me.mini(("ref-shut", i), "x", tr("Close"), false).on_click(cx.listener(move |me, _, _, cx| { if i < me.refs.len() { me.refs.remove(i); } me.refs_changed(cx); })));
        let picture = canvas(move |b, _, _| { let was = body.replace(b); (was != b).then_some(b) }, move |b, moved, window, cx| {
            // laid out for the first time: once more, now that it is known where it is
            if moved.is_some() { cx.notify(window.current_view()); }
            window.with_content_mask(Some(ContentMask { bounds: b, ..Default::default() }), |w| { let _ = w.paint_image(lie, lie, Corners::default(), im, 0, false); });
        }).absolute().inset_0();
        out.push(eat(div().id(("ref", i))).absolute().left(px(x)).top(px(y)).w(px(p.w)).h(px(p.h)).occlude().rounded(px(12.)).overflow_hidden().bg(color::popover()).shadow(design::shadow::popover()).border_1().border_color(color::border()).opacity(p.opacity)
            .flex().flex_col().child(me.hole()).child(head)
            .child(div().id(("ref-body", i)).relative().flex_1().min_h_0().bg(design::alpha(color::foreground(), 0.05)).cursor(if picking { CursorStyle::Crosshair } else { CursorStyle::OpenHand }).child(picture)
                .on_mouse_down(MouseButton::Left, grab(Part::Pan))
                .on_scroll(cx.listener(move |me, ev: &ScrollEvent, _, cx| { cx.stop_propagation(); let d = match ev.delta { ScrollDelta::Lines(p) => p.y * 60., ScrollDelta::Pixels(p) => f32::from(p.y) }; if let Some(r) = me.refs.get_mut(i) { r.zoom_at(ev.position, 1.0025f32.powf(d)); } me.refs_changed(cx); }))
                .child(div().id(("ref-size", i)).absolute().right_0().bottom_0().size(px(18.)).cursor(CursorStyle::ResizeUpLeftDownRight).on_mouse_down(MouseButton::Left, grab(Part::Size))
                    .child(div().absolute().right(px(4.)).bottom(px(4.)).size(px(8.)).border_r_2().border_b_2().border_color(design::alpha(color::foreground(), 0.35)).rounded_br(px(3.)))))
            .into_any_element());
    }
    out
}

impl StudioView {
    fn refs_changed(&mut self, cx: &mut Context<Self>) { self.saver.extra += 1; self.save_soon(1500, cx); cx.notify(); }
    pub(super) fn refs_drag(&mut self, p: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        let Some(d) = &self.ref_drag else { return false };
        let (dx, dy) = (f32::from(p.x - d.from.x), f32::from(p.y - d.from.y));
        let Some(r) = self.refs.get_mut(d.at) else { self.ref_drag = None; return false };
        match d.part {
            Part::Move => { let a = self.bounds.size; r.place.x = (d.start.x + dx).clamp(40. - r.place.w, (f32::from(a.width) - 40.).max(0.)).max(0.); r.place.y = (d.start.y + dy).clamp(0., (f32::from(a.height) - HEAD).max(0.)); }
            Part::Size => { r.place.w = (d.start.w + dx).clamp(150., 1400.); r.place.h = (d.start.h + dy).clamp(120., 1200.); }
            Part::Pan => { let l = r.lie(r.body.get()); r.place.cx = (d.start.cx - dx / f32::from(l.size.width).max(1.)).clamp(-0.5, 1.5); r.place.cy = (d.start.cy - dy / f32::from(l.size.height).max(1.)).clamp(-0.5, 1.5); }
        }
        cx.notify();
        true
    }
    pub(super) fn refs_let_go(&mut self, cx: &mut Context<Self>) -> bool { if self.ref_drag.take().is_none() { return false } self.refs_changed(cx); true }

    /// Asks for a picture's file, then brings it in as `d` says.
    pub(super) fn ask_picture(&mut self, d: keys::Do, window: &mut Window, cx: &mut Context<Self>) {
        let how = match d { keys::Do::Trace => Use::Trace, keys::Do::Reference => Use::Window, _ => Use::Layer };
        let picked = crate::devtools::take_pick();
        let rx = picked.is_none().then(|| cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: how == Use::Window, prompt: Some(tr("Open").into()), extensions: Some(PICTURES.iter().map(|s| s.to_string().into()).collect()) }));
        cx.spawn_in(window, async move |me, cx| {
            let paths = match rx { Some(rx) => rx.await.ok().and_then(Result::ok).flatten(), None => picked };
            for p in paths.unwrap_or_default() { let _ = me.update(cx, |me, cx| me.take_picture_file(p, how, cx)); }
        }).detach();
    }
    fn take_picture_file(&mut self, p: PathBuf, how: Use, cx: &mut Context<Self>) {
        let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        cx.spawn(async move |me, cx| {
            let got = cx.background_executor().spawn(async move { std::fs::read(&p).map_err(|e| e.to_string()).and_then(|b| decode(&b)) }).await;
            let _ = me.update(cx, |me, cx| me.took(got, name, how, cx));
        }).detach();
    }
    pub(super) fn take_picture(&mut self, bytes: Vec<u8>, name: String, how: Use, cx: &mut Context<Self>) {
        cx.spawn(async move |me, cx| {
            let got = cx.background_executor().spawn(async move { decode(&bytes) }).await;
            let _ = me.update(cx, |me, cx| me.took(got, name, how, cx));
        }).detach();
    }
    fn took(&mut self, got: Result<Picture, String>, name: String, how: Use, cx: &mut Context<Self>) {
        let p = match got { Ok(p) => p, Err(e) => { self.toast(ToastTone::Error, format!("{}: {e}", tr("The picture can't be opened")), cx); return } };
        if !self.ready() || self.read_only { return }
        match how {
            Use::Trace => self.trace(p, name, cx),
            Use::Window => {
                let k = 300. / p.w.max(p.h) as f32;
                let n = self.refs.len() as f32;
                let place = Place { x: 16. + n * 26., y: 16. + n * 26., w: (p.w as f32 * k).max(180.), h: (p.h as f32 * k).max(120.) + HEAD, ..Default::default() };
                self.refs.push(RefView::new(Reference { picture: p, place }));
                self.refs_changed(cx);
            }
            Use::Layer | Use::Pixels => {
                let r = self.s().doc.rect();
                // whole on the canvas, at its own size when that fits
                let p = if p.w as i32 > r.w() || p.h as i32 > r.h() { p.fit(&r) } else { let (x, y) = (((r.w() - p.w as i32) / 2) as f32, ((r.h() - p.h as i32) / 2) as f32); Picture { at: moon_draw::geom::Affine::shift(x, y), ..p } };
                if how == Use::Pixels { let px = p.lay(); self.add_layer(Kind::Paint, name, cx, |l| l.pixels = px); } else { self.add_layer(Kind::Picture(p), name, cx, |_| {}); }
                self.set_tool(Tool::Move, cx);
            }
        }
    }
    /// The picture faint under everything, to draw over; the pen stays on its layer.
    pub(super) fn trace(&mut self, p: Picture, name: String, cx: &mut Context<Self>) {
        let p = p.fit(&self.s().doc.rect());
        self.edit(cx, |s| s.change("add-layer", |s| {
            let mut l = Layer::new(name, Kind::Picture(p));
            (l.opacity, l.draft) = (0.45, true);
            l.redraw(s.doc.w, s.doc.h);
            s.doc.insert(None, 0, Arc::new(l));
            true
        }));
        self.toast(ToastTone::Success, tr("The picture lies under the drawing and won't be exported. Choose its layer to move it or change how faint it is."), cx);
    }
    /// Files dropped on the canvas.
    pub(super) fn take_files(&mut self, files: Vec<PathBuf>, cx: &mut Context<Self>) {
        for f in files {
            let ext = f.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            if PICTURES.contains(&ext.as_str()) { self.take_picture_file(f, Use::Layer, cx); }
            else if ext == "pdf" { self.take_pdf(f, cx); }
            else if ext == "blend" { self.take_blend(f, None, cx); }
            else if ext == "abr" { self.take_brushes(f, cx); }
            else if moon_draw::three::pack::KINDS.contains(&ext.as_str()) { let here = self.scene().is_some(); self.take_model(f, here, cx); }
            else { self.toast(ToastTone::Info, tr("This kind of file can't go into a drawing"), cx); }
        }
    }
}

pub const PICTURES: [&str; 9] = ["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff", "jfif"];

/// A picture's file as pixels, the right way up (a phone turns its photos by a note in the file).
pub fn decode(bytes: &[u8]) -> Result<Picture, String> {
    use image::ImageDecoder;
    let say = |e: image::ImageError| e.to_string();
    let mut d = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?.into_decoder().map_err(say)?;
    let (w, h) = d.dimensions();
    if w.max(h) > ora::MOST as u32 { return Err(tr("The picture is too large").into()) }
    let turn = d.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut im = image::DynamicImage::from_decoder(d).map_err(say)?;
    im.apply_orientation(turn);
    let im = im.into_rgba8();
    let (w, h) = im.dimensions();
    Ok(Picture::new(w, h, im.pixels().map(|p| premul(p.0)).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    fn view() -> RefView {
        let r = RefView::new(Reference { picture: Picture::new(200, 100, (0..20_000).map(|i| if i % 200 < 100 { [255, 0, 0, 255] } else { [0, 0, 255, 255] }).collect()), place: Place::default() });
        r.body.set(Bounds::new(point(px(10.), px(10.)), size(px(100.), px(100.))));
        r
    }
    #[test]
    fn a_reference_shows_whole_and_gives_its_colours() {
        let mut r = view();
        assert_eq!(r.lie(r.body.get()), Bounds::new(point(px(10.), px(35.)), size(px(100.), px(50.))));
        assert_eq!((r.color_at(point(px(20.), px(60.))), r.color_at(point(px(20.), px(12.)))), (Some([255, 0, 0]), None));
        r.place.flip = true;
        assert_eq!(r.color_at(point(px(20.), px(60.))), Some([0, 0, 255]));
    }
    #[test]
    fn it_zooms_where_the_pointer_is() {
        let mut r = view();
        let p = point(px(30.), px(50.));
        let t = |r: &RefView| { let l = r.lie(r.body.get()); (f32::from(p.x - l.left()) / f32::from(l.size.width), f32::from(p.y - l.top()) / f32::from(l.size.height)) };
        let a = t(&r);
        r.zoom_at(p, 3.);
        let b = t(&r);
        assert!((a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3 && r.place.zoom == 3.);
    }
}
