//! Frame by frame: the pages are the frames. A strip of them along the bottom, the ones beside
//! this showing through, playing them, and the moving picture as a file.

use super::pieces::Span;
use super::*;
use crate::design::{self, ToastTone, color};
use crate::ui::TipSide;
use moon_draw::compose::{self, Opts};
use moon_draw::film::{self, Film};
use moon_draw::tile::Pixels;
use std::collections::HashMap;

/// The strip's height over the canvas.
pub const H: f32 = 132.;
/// What is shown of others is a layer no drawing has.
const GHOST: Id = Id::MAX - 100;
const BEFORE: [u8; 3] = [235, 70, 60];
const AFTER: [u8; 3] = [40, 150, 90];

type Skin = (u64, Pixels);
#[derive(Default)]
pub struct Anim {
    pub open: bool,
    pub film: Film,
    /// Pages flat, by their undo's own number: what shows through, and the ground.
    skins: HashMap<(u64, u8), Skin>,
    asked: Vec<(u64, u8, u64)>,
    thumbs: HashMap<u64, (u64, Arc<RenderImage>)>,
    thumbing: bool,
    play: Option<Play>,
    readying: bool,
    /// Deleted frames, to bring back.
    pub(super) bin: Vec<Binned>,
}
/// A deleted frame: where it stood, how long it stayed, and how far the drawing was then.
pub(super) struct Binned { rev: u64, at: usize, page: Studio, hold: u32 }
struct Play { frames: HashMap<usize, Arc<RenderImage>>, order: Vec<(usize, u32)>, from: Instant }
impl Anim {
    pub fn took(&mut self, f: Film) { *self = Anim { open: f.on, film: f, ..Anim::default() }; }
    pub fn playing(&self) -> bool { self.play.is_some() }
}

struct Frame(usize);
struct FrameGhost(usize);
impl Render for FrameGhost { fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement { div().px(px(10.)).h(px(28.)).flex().items_center().rounded(px(8.)).bg(color::popover()).shadow(design::shadow::popover()).text_size(px(12.5)).font_family(crate::theme::ui_family()).text_color(color::foreground()).child((self.0 + 1).to_string()) } }

impl StudioView {
    pub(super) fn toggle_film(&mut self, cx: &mut Context<Self>) {
        self.anim.open = !self.anim.open;
        self.anim.film.on = self.anim.open;
        self.anim.play = None;
        self.film_changed(cx);
    }
    fn film_changed(&mut self, cx: &mut Context<Self>) { self.saver.extra += 1; self.changed(cx); }

    // ------------------------------------------------------------ what shows through

    /// The page as it is looked at: over the ground, the frames beside it faint under it.
    pub(super) fn shown_doc(&mut self, cx: &mut Context<Self>) -> Doc {
        let mut d = self.s().doc.clone();
        if !self.anim.open || self.pages.len() < 2 { return d }
        let f = self.anim.film.clone();
        let mut want: Vec<(usize, u8, f32)> = vec![];
        if f.ground && self.at > 0 { want.push((0, 0, 1.)); }
        let first = f.ground as usize;
        if self.at >= first {
            for k in (1..=f.before as usize).rev() { if self.at >= first + k { want.push((self.at - k, 1, f.through / k as f32)); } }
            for k in (1..=f.after as usize).rev() { if self.at + k < self.pages.len() { want.push((self.at + k, 2, f.through / k as f32)); } }
        }
        let mut under = vec![];
        for (n, (page, kind, much)) in want.into_iter().enumerate() {
            let kind = if kind > 0 && !f.tinted { 0 } else { kind };
            let Some(px) = self.skin(page, kind, cx) else { continue };
            let mut l = Layer::new(String::new(), Kind::Paint);
            (l.id, l.opacity, l.pixels) = (GHOST + n as Id, much.min(1.), px);
            under.push(Arc::new(l));
        }
        if self.at > 0 && f.ground && d.paper.is_none() { d.paper = self.pages[0].doc.paper; }
        d.layers.splice(0..0, under);
        d
    }
    /// Page `page` flat (1, 2: in the colour of those before, after); the last one known while it is made again.
    fn skin(&mut self, page: usize, kind: u8, cx: &mut Context<Self>) -> Option<Pixels> {
        let p = &self.pages[page];
        let (key, v) = ((p.own, kind), p.version);
        let known = self.anim.skins.get(&key).cloned();
        if known.as_ref().is_none_or(|k| k.0 != v) && !self.anim.asked.contains(&(key.0, kind, v)) {
            self.anim.asked.push((key.0, kind, v));
            let doc = p.doc.clone();
            cx.spawn(async move |me, cx| {
                let px = cx.background_executor().spawn(async move { let p = film::flat(&doc); match kind { 1 => film::tinted(&p, BEFORE), 2 => film::tinted(&p, AFTER), _ => p } }).await;
                let _ = me.update(cx, |me, cx| {
                    me.anim.asked.retain(|a| *a != (key.0, kind, v));
                    me.anim.skins.insert(key, (v, px));
                    // a few at hand, not the whole film
                    if me.anim.skins.len() > 16 { let near: Vec<u64> = me.pages.iter().enumerate().filter(|(i, _)| i.abs_diff(me.at) < 5 || *i == 0).map(|(_, p)| p.own).collect(); me.anim.skins.retain(|k, _| near.contains(&k.0)); }
                    me.redraw(cx);
                });
            }).detach();
        }
        known.map(|k| k.1)
    }

    // ------------------------------------------------------------ frames

    /// Puts `s` in after this page and goes there.
    fn put_frame(&mut self, s: Studio, cx: &mut Context<Self>) {
        let at = self.at + 1;
        self.pages.insert(at, s);
        self.anim.film.put(at, 1);
        self.saver.extra += 1;
        self.turn_to(at, cx);
        self.changed(cx);
    }
    pub(super) fn new_frame(&mut self, cx: &mut Context<Self>) {
        if self.read_only { return }
        let d = &self.s().doc;
        let mut n = Doc { layers: vec![], ..d.clone() };
        n.layers.push(Arc::new(Layer::new(format!("{} 1", tr("Layer")), Kind::Paint)));
        self.put_frame(Studio::new(n), cx);
    }
    pub(super) fn twin_frame(&mut self, cx: &mut Context<Self>) {
        if self.read_only { return }
        self.sm().finish();
        let mut d = self.s().doc.clone();
        // layers of its own, so nothing done to one is taken for the other
        d.layers = d.layers.iter().map(|l| Arc::new(l.duplicate())).collect();
        self.put_frame(Studio::new(d), cx);
    }
    pub(super) fn drop_frame(&mut self, cx: &mut Context<Self>) {
        if self.read_only || self.pages.len() < 2 { return }
        self.sm().finish();
        let gone = self.pages.remove(self.at);
        let hold = self.anim.film.take(self.at);
        // counted on, so the drawing is known to have changed
        self.saver.extra += gone.version + 1;
        let at = self.at;
        self.at = self.at.min(self.pages.len() - 1);
        self.page_shown(cx);
        self.changed(cx);
        self.anim.bin.push(Binned { rev: self.rev(), at, page: gone, hold });
        if self.anim.bin.len() > 20 { self.anim.bin.remove(0); }
        self.toast(ToastTone::Info, tr("Deleted. Ctrl+Z brings it back"), cx);
    }
    /// The frame deleted last comes back: as the first thing undone after it, or once the page has nothing else to undo.
    pub(super) fn frame_back(&mut self, cx: &mut Context<Self>) -> bool {
        let rev = self.rev();
        if self.read_only || !self.anim.bin.last().is_some_and(|b| b.rev == rev || self.s().can_undo().is_none()) { return false }
        let Some(b) = self.anim.bin.pop() else { return false };
        let at = b.at.min(self.pages.len());
        self.pages.insert(at, b.page);
        self.anim.film.put(at, b.hold);
        self.saver.extra += 1;
        self.turn_to(at, cx);
        self.changed(cx);
        // the one deleted before it is next
        let rev = self.rev();
        if let Some(b) = self.anim.bin.last_mut() { b.rev = rev; }
        true
    }
    fn move_frame(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if self.read_only || from == to || from >= self.pages.len() || to >= self.pages.len() { return }
        let p = self.pages.remove(from);
        self.pages.insert(to, p);
        let h = self.anim.film.take(from);
        self.anim.film.put(to, h);
        self.at = to;
        self.page_shown(cx);
        self.film_changed(cx);
    }
    /// Another frame, seen from where this one was.
    pub(super) fn turn_to(&mut self, i: usize, cx: &mut Context<Self>) {
        // flipped through, the last is followed by the first
        let i = if self.anim.open && i >= self.pages.len() { 0 } else { i };
        let (view, size) = (self.view.clone(), (self.s().doc.w, self.s().doc.h));
        self.go_to_page(i, cx);
        if self.anim.open && size == (self.s().doc.w, self.s().doc.h) { self.view = view; self.fitted = true; }
    }

    // ------------------------------------------------------------ playing

    pub(super) fn play(&mut self, cx: &mut Context<Self>) {
        if self.anim.play.take().is_some() { self.show(cx); return }
        if self.pages.len() < 2 || self.anim.readying { return }
        self.sm().finish();
        self.settle_scenes();
        self.anim.readying = true;
        let film = self.anim.film.clone();
        let docs: Vec<Doc> = self.pages.iter().map(|p| p.doc.clone()).collect();
        // as large as it is seen, all of them within a quarter of a gigabyte
        let fits = ((256u64 << 20) as f32 / 4. / docs.len() as f32).sqrt();
        let side = (self.view.w.max(self.view.h)).min(fits * 1.3).clamp(160., 1920.) as i32;
        cx.spawn(async move |me, cx| {
            let order = film.order(docs.len());
            let o = order.clone();
            let made: Vec<(usize, usize, usize, Vec<[u8; 4]>)> = cx.background_executor().spawn(async move {
                let ground = film.ground.then(|| docs[0].clone());
                let mut need: Vec<usize> = o.iter().map(|o| o.0).collect();
                need.sort(); need.dedup();
                need.into_iter().map(|i| { let mut c = Composer::default(); c.update(&film::whole(&docs[i], ground.as_ref())); let (w, h, px) = c.small(side); (i, w, h, px) }).collect()
            }).await;
            let _ = me.update(cx, |me, cx| {
                me.anim.readying = false;
                let frames = made.into_iter().filter_map(|(i, w, h, px)| Some((i, screen::image_of(w, h, &px)?))).collect();
                me.anim.play = Some(Play { frames, order, from: Instant::now() });
                me.show(cx);
            });
        }).detach();
    }
    /// The frame that is on, over the canvas.
    pub(super) fn paint_play(&mut self, window: &mut Window) -> bool {
        let Some(p) = &self.anim.play else { return false };
        let beat = (p.from.elapsed().as_secs_f64() * self.anim.film.fps as f64) as u64;
        let Some(im) = p.frames.get(&Film::at(&p.order, beat)).cloned() else { return false };
        let (w, h) = (self.s().doc.w as f32, self.s().doc.h as f32);
        let o = self.window_point((w / 2., h / 2.));
        let k = self.view.zoom / self.scale;
        let b = Bounds::new(o - point(px(w * k / 2.), px(h * k / 2.)), size(px(w * k), px(h * k)));
        window.paint_quad(fill(self.bounds, { let l = look(); hue_color(l.desk) }));
        window.with_content_mask(Some(ContentMask { bounds: self.bounds, ..Default::default() }), |w| { let _ = w.paint_image(b, b, Corners::default(), im, 0, false); });
        window.request_animation_frame();
        true
    }

    // ------------------------------------------------------------ the strip

    fn frame_thumb(&mut self, i: usize, cx: &mut Context<Self>) -> Option<Arc<RenderImage>> {
        let p = &self.pages[i];
        let (own, v) = (p.own, p.version);
        let known = self.anim.thumbs.get(&own).cloned();
        let old = known.as_ref().is_none_or(|k| k.0 != v);
        if old && !self.anim.thumbing && !p.drawing() && self.gesture.is_none() {
            self.anim.thumbing = true;
            let doc = p.doc.clone();
            cx.spawn(async move |me, cx| {
                let (w, h, px) = cx.background_executor().spawn(async move { let mut c = Composer::default(); c.update(&doc); c.small(150) }).await;
                let _ = me.update(cx, |me, cx| { me.anim.thumbing = false; if let Some(im) = screen::image_of(w, h, &px) && let Some((_, o)) = me.anim.thumbs.insert(own, (v, im)) { me.screen.retire(vec![o]); } me.show(cx); });
            }).detach();
        }
        known.map(|k| k.1)
    }
    pub(super) fn strip(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let film = self.anim.film.clone();
        let playing = self.anim.playing();
        let b = |id: &'static str, icon: &str, tip: &str, on: bool| self.mini(id, icon, tip, on);
        let bar = |b: Stateful<Div>, w: f32| div().w(px(w)).flex_none().child(b);
        let hold = film.hold(self.at);
        let at = self.at;
        let head = div().h(px(34.)).flex_none().flex().items_center().gap(px(4.))
            .child(b("film-play", if playing { "studio/pause" } else { "studio/play" }, tr("Play (Space, short)"), playing).on_click(cx.listener(|me, _, _, cx| me.play(cx))))
            .child(b("film-back", "chevron-left", tr("Frame before (,)"), false).on_click(cx.listener(|me, _, _, cx| if me.at > 0 { me.turn_to(me.at - 1, cx) }))).child(b("film-on", "chevron-right", tr("Next frame (.)"), false).on_click(cx.listener(|me, _, _, cx| me.turn_to(me.at + 1, cx))))
            .child(bar(self.bar("film-fps", tr("Frames a second"), film.fps, Span::new(1., 60., ""), cx, |me, v, _, cx| { me.anim.film.fps = v; me.film_changed(cx); }), 170.))
            .child(bar(self.bar("film-hold", tr("This one stays"), hold as f32, Span::new(1., 24., "×"), cx, move |me, v, _, cx| { me.anim.film.set_hold(at, v as u32); me.film_changed(cx); }), 140.))
            .child(div().w(px(1.)).h(px(18.)).mx(px(3.)).bg(color::border()))
            .child(div().id("film-onion").child(design::icon("studio/onion", 15., color::muted_foreground())).tip_label(tr("Onion skin: the frames beside this one show through").to_string(), TipSide::Above))
            .child(bar(self.bar("film-before", tr("Before@@frames"), film.before as f32, Span::new(0., 6., ""), cx, |me, v, _, cx| { me.anim.film.before = v as u32; me.film_changed(cx); }), 100.)).child(bar(self.bar("film-after", tr("After@@frames"), film.after as f32, Span::new(0., 6., ""), cx, |me, v, _, cx| { me.anim.film.after = v as u32; me.film_changed(cx); }), 100.))
            .child(bar(self.bar("film-through", tr("Strength"), film.through, Span::PERCENT, cx, |me, v, _, cx| { me.anim.film.through = v; me.film_changed(cx); }), 110.))
            .child(b("film-tint", "palette", tr("Red before, green after"), film.tinted).on_click(cx.listener(|me, _, _, cx| { me.anim.film.tinted ^= true; me.film_changed(cx); })))
            .child(div().w(px(1.)).h(px(18.)).mx(px(3.)).bg(color::border()))
            .child(b("film-ground", "studio/ground", tr("The first frame lies under all the others (a background)"), film.ground).on_click(cx.listener(|me, _, _, cx| { me.anim.film.ground ^= true; me.film_changed(cx); })))
            .child(b("film-bounce", "studio/swap", tr("Back and forth"), film.bounce).on_click(cx.listener(|me, _, _, cx| { me.anim.film.bounce ^= true; me.film_changed(cx); })))
            .child(div().flex_1())
            .child(b("film-twin", "copy", tr("Another one like this"), false).on_click(cx.listener(|me, _, _, cx| me.twin_frame(cx)))).child(b("film-bin", "bin", tr("Delete the frame"), false).on_click(cx.listener(|me, _, _, cx| me.drop_frame(cx))))
            .child(b("film-shut", "x", tr("Close"), false).on_click(cx.listener(|me, _, _, cx| me.toggle_film(cx))));
        let shape = self.s().doc.w as f32 / self.s().doc.h as f32;
        let w = (72. * shape).clamp(44., 130.);
        let mut row = div().id("film-row").flex_1().min_h_0().flex().items_center().gap(px(5.)).overflow_x_scroll();
        for i in 0..self.pages.len() {
            let im = self.frame_thumb(i, cx);
            let (on, long) = (i == self.at, film.hold(i));
            row = row.child(div().id(("film-frame", i)).relative().flex_none().w(px(w + (long - 1) as f32 * 10.)).h(px(74.)).rounded(px(7.)).overflow_hidden().border_2().border_color(if on { color::primary() } else { design::alpha(color::foreground(), 0.14) }).bg(rgb(0xffffff)).cursor_control()
                .children(im.map(|im| img(ImageSource::Render(im)).size_full().object_fit(ObjectFit::Contain)))
                .child(div().absolute().left(px(2.)).top(px(2.)).px(px(4.)).rounded(px(5.)).bg(design::alpha(color::popover(), 0.85)).text_size(px(10.)).child(if long > 1 { format!("{} ×{long}", i + 1) } else { (i + 1).to_string() }))
                .on_click(cx.listener(move |me, _, _, cx| { me.anim.play = None; me.turn_to(i, cx); }))
                .on_drag(Frame(i), |f, _, _, cx| { let n = f.0; cx.new(|_| FrameGhost(n)) }).drag_over::<Frame>(|s, _, _, _| s.border_color(color::primary())).on_drop(cx.listener(move |me, f: &Frame, _, cx| me.move_frame(f.0, i, cx))));
        }
        row = row.child(div().id("film-add").flex_none().w(px(44.)).h(px(74.)).rounded(px(7.)).border_1().border_dashed().border_color(color::border()).flex().items_center().justify_center().cursor_control().hover(|s| s.bg(design::alpha(color::foreground(), 0.07))).child(design::icon("plus", 18., color::foreground())).tip_label(tr("New frame").to_string(), TipSide::Above).on_click(cx.listener(|me, _, _, cx| me.new_frame(cx))));
        let _ = window;
        eat(div().id("film")).occlude().relative().flex_none().mx(px(8.)).mb(px(8.)).h(px(H - 8.)).px(px(8.)).pt(px(3.)).pb(px(6.)).rounded(px(14.)).bg(color::popover()).border_1().border_color(color::border()).shadow(design::shadow::popover()).flex().flex_col().child(self.hole()).child(head).child(row)
    }

    // ------------------------------------------------------------ as a file

    /// The animation as one moving picture, or each frame as a picture.
    pub(super) fn export_film(&mut self, d: keys::Do, window: &mut Window, cx: &mut Context<Self>) {
        use keys::Do;
        let ext = match d { Do::ExportGif => "gif", Do::ExportMp4 => "mp4", _ => "png" };
        let name = format!("{}.{ext}", self.file_name());
        let picked = crate::devtools::take_pick().and_then(|p| p.into_iter().next());
        let dir = dirs::picture_dir().or_else(dirs::home_dir).unwrap_or_default();
        let rx = picked.is_none().then(|| cx.prompt_for_new_path(&dir, Some(&name)));
        self.sm().finish();
        self.settle_scenes();
        let docs: Vec<Doc> = self.pages.iter().map(|p| p.doc.clone()).collect();
        let film = self.anim.film.clone();
        cx.spawn_in(window, async move |me, cx| {
            let Some(path) = (match rx { Some(rx) => rx.await.ok().and_then(Result::ok).flatten(), None => picked }) else { return };
            let _ = me.update(cx, |me, cx| me.toast(ToastTone::Info, tr("The animation is being written…"), cx));
            let to = path.clone();
            let done = cx.background_executor().spawn(async move { write_film(&docs, &film, d, &to) }).await;
            let _ = me.update(cx, |me, cx| match done { Ok(()) => me.toast(ToastTone::Success, format!("{} {}", tr("Exported:"), path.file_name().unwrap_or_default().to_string_lossy()), cx), Err(e) => me.toast(ToastTone::Error, format!("{}: {e}", tr("It couldn't be exported")), cx) });
        }).detach();
    }
}

fn write_film(docs: &[Doc], film: &Film, d: keys::Do, to: &std::path::Path) -> std::io::Result<()> {
    use keys::Do;
    use std::io::{Error, Write};
    let ground = film.ground.then(|| &docs[0]);
    let (w, h) = (docs[0].w, docs[0].h);
    let paint = |i: usize| -> Vec<[u8; 4]> { let d = film::whole(&docs[i], ground.filter(|_| i > 0)); compose::region(&d, &moon_draw::geom::Rect::new(0, 0, w, h), Opts { paper: true, drafts: false }) };
    let order = film.order(docs.len());
    // told from the start on, so the small roundings never add up
    let mut beats = 0u32;
    let ms = |b: u32| (b as f64 * 1000. / film.fps.max(0.1) as f64).round() as u32;
    let timed: Vec<(usize, u32)> = order.iter().map(|(i, n)| { let a = ms(beats); beats += n; (*i, ms(beats) - a) }).collect();
    match d {
        Do::ExportGif => {
            // no longer side over 1200: a GIF much larger is one nothing plays smoothly
            let k = (w.max(h) as f32 / 1200.).max(1.);
            let (sw, sh) = (((w as f32 / k) as u32).max(1), ((h as f32 / k) as u32).max(1));
            let mut out = std::io::BufWriter::new(std::fs::File::create(to)?);
            let mut e = image::codecs::gif::GifEncoder::new_with_speed(&mut out, 10);
            e.set_repeat(image::codecs::gif::Repeat::Infinite).map_err(Error::other)?;
            for (i, t) in timed {
                let raw: Vec<u8> = paint(i).into_iter().flat_map(moon_draw::tile::straight).collect();
                let mut im = image::RgbaImage::from_raw(w as u32, h as u32, raw).ok_or_else(|| Error::other("size"))?;
                if k > 1. { im = image::imageops::resize(&im, sw, sh, image::imageops::FilterType::Triangle); }
                e.encode_frame(image::Frame::from_parts(im, 0, 0, image::Delay::from_numer_denom_ms(t, 1))).map_err(Error::other)?;
            }
            Ok(())
        }
        Do::ExportApng => std::fs::write(to, film::apng(w as u32, h as u32, &timed.into_iter().map(|(i, t)| (paint(i), t)).collect::<Vec<_>>())?),
        Do::ExportMp4 => {
            let tool = ffmpeg().ok_or_else(|| Error::other("ffmpeg"))?;
            let mut c = quiet(&tool);
            c.args(["-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{w}x{h}"), "-r", &film.fps.to_string(), "-i", "-", "-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2:color=white", "-pix_fmt", "yuv420p", "-c:v", "libx264", "-crf", "16"]).arg(to).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
            let mut p = c.spawn()?;
            let mut pipe = p.stdin.take().ok_or_else(|| Error::other("ffmpeg"))?;
            for (i, n) in order {
                // nothing is clear in a film: what is, is white
                let raw: Vec<u8> = paint(i).into_iter().flat_map(|q| { let s = 255 - q[3]; [q[0] + s, q[1] + s, q[2] + s] }).collect();
                for _ in 0..n { pipe.write_all(&raw)?; }
            }
            drop(pipe);
            if p.wait()?.success() { Ok(()) } else { Err(Error::other("ffmpeg")) }
        }
        _ => {
            let (dir, stem) = (to.parent().unwrap_or(std::path::Path::new("")), to.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
            let from = (film.ground && docs.len() > 1) as usize;
            // over nothing that is there: into a folder of their own then
            let name = |i: usize| format!("{stem} {:03}.png", i + 1 - from);
            let mut dir = dir.to_path_buf();
            if (from..docs.len()).any(|i| dir.join(name(i)).exists()) {
                dir = (1..).map(|n| dir.join(if n == 1 { stem.clone() } else { format!("{stem} {n}") })).find(|d| !d.exists()).unwrap_or(dir);
                std::fs::create_dir_all(&dir)?;
            }
            for i in from..docs.len() { std::fs::write(dir.join(name(i)), ora::png_of(w as u32, h as u32, &paint(i))?)?; }
            Ok(())
        }
    }
}
/// A program run without a window of its own.
pub(super) fn quiet(p: &std::path::Path) -> std::process::Command {
    let mut c = std::process::Command::new(p);
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    c
}
/// FFmpeg, where the user has it: films as MP4 need it.
pub(super) fn ffmpeg() -> Option<PathBuf> {
    static FOUND: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    FOUND.get_or_init(|| std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" })).find(|f| f.is_file()))).clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    #[test]
    fn a_film_is_written_with_its_frames_and_times() {
        let dir = std::env::temp_dir().join(format!("moonnotes-film-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let docs: Vec<Doc> = [[255, 0, 0], [0, 255, 0], [0, 0, 255]].map(|c| Doc { paper: Some(c), ..Doc::new(40, 30) }).to_vec();
        let film = Film { fps: 10., holds: vec![1, 3, 1], ..Film::default() };
        write_film(&docs, &film, keys::Do::ExportGif, &dir.join("a.gif")).unwrap();
        use image::AnimationDecoder;
        let g = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(std::fs::read(dir.join("a.gif")).unwrap())).unwrap().into_frames().collect_frames().unwrap();
        assert_eq!(g.iter().map(|f| f.delay().numer_denom_ms().0).collect::<Vec<_>>(), [100, 300, 100]);
        assert!(g[1].buffer().get_pixel(5, 5)[1] > 240);
        write_film(&docs, &film, keys::Do::ExportFrames, &dir.join("b.png")).unwrap();
        assert!(dir.join("b 003.png").is_file());
        // a second time: beside, not over them
        std::fs::write(dir.join("b 001.png"), "mine").unwrap();
        write_film(&docs, &film, keys::Do::ExportFrames, &dir.join("b.png")).unwrap();
        assert!(std::fs::read(dir.join("b 001.png")).unwrap() == b"mine" && dir.join("b").join("b 003.png").is_file());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
