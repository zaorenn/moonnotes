//! What is done to the drawing as a whole: things brought in, the canvas, sharing, how the pen and
//! the app behave, help. And the effects, chosen by their picture and set by a pull on the canvas.

use super::fx::{GROUPS, Value, fields, set};
use super::pieces::{Span, px_color};
use super::room::Base;
use super::*;
use crate::design::{self, color};
use keys::Do;
use moon_draw::compose::{self, Opts};
use moon_draw::effects::{Effect, Fx};
use moon_draw::geom::Rect;
use moon_draw::tile::Pixels;
use std::collections::HashMap;

/// The effects' sample pictures.
#[derive(Default)]
pub struct Samples { made: HashMap<&'static str, Arc<RenderImage>>, asked: bool }
const SAMPLE: (i32, i32) = (168, 104);

/// A small drawing every effect shows on: hills, a sun, a dark line.
fn sample(fx: Fx) -> Vec<[u8; 4]> {
    let (w, h) = SAMPLE;
    let mut l = Layer::new("", Kind::Paint);
    let flat = matches!(fx.name(), "outline" | "overlay" | "gradient-overlay" | "shadow" | "inner-shadow" | "glow" | "inner-glow" | "bevel" | "neon" | "long-shadow" | "emboss" | "water-edge");
    let mut v = Vec::with_capacity((w * h) as usize);
    for y in 0..h { for x in 0..w {
        let (fx, fy) = (x as f32, y as f32);
        let d = |cx: f32, cy: f32| (fx - cx).hypot(fy - cy);
        v.push(if flat {
            // a moon by itself, clear around it
            let a = ((31. - d(84., 52.)).clamp(0., 1.) * (d(98., 44.) - 25.).clamp(0., 1.) * 255.) as u8;
            moon_draw::tile::premul([142, 81, 255, a])
        } else {
            let hill = 66. + 13. * (fx / 26.).sin();
            let near = 82. + 9. * (fx / 17. + 2.).cos();
            let c = if fy > near { [38, 70, 83] } else if fy > hill { [42, 157, 143] } else if d(118., 34.) < 17. { [255, 214, 102] } else { let t = fy / h as f32; [(120. + 120. * t) as u8, (170. + 10. * t) as u8, (240. - 60. * t) as u8] };
            let c = if (fy - hill).abs() < 1.4 && fy < near { [20, 30, 44] } else { c };
            [c[0], c[1], c[2], 255]
        });
    } }
    let r = Rect::new(0, 0, w, h);
    let mut p = Pixels::default();
    p.write(&r, &v);
    l.pixels = p;
    // shown at a third of the size, so an effect is set a little stronger than it comes
    let fx = match fx { Fx::Adjust { .. } => Fx::Adjust { bright: 0.05, contrast: 0.25, gamma: 1., hue: 40., sat: 0.4, warm: 0.2 }, Fx::Balance { .. } => Fx::Balance { red: 0.5, green: -0.1, blue: -0.3, dark: 0., light: 0. }, Fx::Curves { .. } => Fx::Curves { dark: 0.1, mid: 0.68, light: 1. }, Fx::Outline { side, .. } => Fx::Outline { size: 6., color: [255, 214, 102, 255], side }, f => f };
    l.effects.push(Effect { fx, on: true });
    let doc = Doc { paper: flat.then_some([238, 238, 244]), layers: vec![Arc::new(l)], ..Doc::new(w, h) };
    compose::region(&doc, &r, Opts { paper: true, drafts: true })
}

impl StudioView {
    // ------------------------------------------------------------ actions

    pub(super) fn actions(&mut self, h: f32, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let _ = window;
        let tabs = [("plus", tr("Add")), ("studio/fit", tr("Canvas")), ("share", tr("Share")), ("studio/adjust", tr("Settings@@drawing")), ("info", tr("Help"))];
        let at = self.act_tab.min(tabs.len() - 1);
        let head = div().flex_none().p(px(8.)).flex().gap(px(4.)).border_b_1().border_color(color::border()).children(tabs.into_iter().enumerate().map(|(i, (icon, name))| { let on = i == at;
            div().id(("act-tab", i)).flex_1().h(px(50.)).rounded(px(10.)).flex().flex_col().items_center().justify_center().gap(px(3.)).cursor_control().when(on, |d| d.bg(design::alpha(color::primary(), 0.2))).when(!on, |d| d.hover(|s| s.bg(design::alpha(color::foreground(), 0.06)))).child(design::icon(icon, 17., if on { color::primary() } else { color::foreground() })).child(div().text_size(px(10.5)).child(name))
                .on_click(cx.listener(move |me, _, _, cx| { me.act_tab = i; me.show(cx); })) }));
        let body = match at { 0 => self.act_add(cx), 1 => self.act_canvas(cx), 2 => self.act_share(cx), 3 => self.act_settings(cx), _ => self.act_help() };
        div().max_h(px(h)).flex().flex_col().child(head).child(div().id("act-body").flex_1().min_h_0().overflow_y_scroll().p(px(8.)).child(body))
    }
    /// A row that does one thing.
    fn act(&self, id: &'static str, icon: &str, name: &str, say: &str, cx: &mut Context<Self>, f: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static) -> Stateful<Div> {
        div().id(id).min_h(px(40.)).px(px(10.)).py(px(6.)).rounded(px(9.)).flex().items_center().gap(px(11.)).cursor_control().hover(|s| s.bg(design::alpha(color::foreground(), 0.07))).child(design::icon(icon, 17., color::foreground()))
            .child(div().flex_1().min_w_0().flex().flex_col().child(name.to_string()).when(!say.is_empty(), |d| d.child(div().text_size(px(11.)).text_color(color::muted_foreground()).child(say.to_string()))))
            .on_click(cx.listener(move |me, _, window, cx| f(me, window, cx)))
    }
    fn act_do(&self, id: &'static str, icon: &str, name: &str, say: &str, d: Do, cx: &mut Context<Self>) -> Stateful<Div> { self.act(id, icon, name, say, cx, move |me, window, cx| { me.base = None; me.run(d, window, cx); }) }
    fn act_add(&self, cx: &mut Context<Self>) -> Div {
        div().flex().flex_col()
            .child(self.act_do("im-picture", "studio/picture", tr("Picture…"), tr("Into the drawing, as a layer"), Do::Picture, cx))
            .child(self.act_do("im-trace", "studio/trace", tr("Picture to trace…"), tr("Faint under your drawing, never exported"), Do::Trace, cx))
            .child(self.act_do("im-ref", "studio/target", tr("Reference window…"), tr("Floats by the canvas; zoom it, pick its colours"), Do::Reference, cx))
            .child(line())
            .child(self.act("im-models", "studio/cube", tr("Models and poses"), tr("Yours, mannequins, things and poses: drag one onto the canvas"), cx, |me, _, cx| { me.base = Some(Base::Models); me.show(cx); }))
            .child(self.act_do("im-model", "import", tr("3D model…"), tr("PMX, VRM, GLB, FBX, OBJ or a zip: pose it, draw over it"), Do::Model, cx))
            .child(self.act("im-blend", "studio/blender", tr("From Blender…"), tr("A .blend file; it follows as you change it there"), cx, |me, window, cx| { me.base = None; me.ask_blend(window, cx); }))
            .child(line())
            .child(self.act_do("im-pdf", "studio/pdf", tr("PDF…"), tr("Draw on each of its pages"), Do::Pdf, cx))
            .child(self.act_do("im-paste", "copy", tr("Paste"), "", Do::Paste, cx))
    }
    fn act_canvas(&self, cx: &mut Context<Self>) -> Div {
        let d = &self.s().doc;
        let size = format!("{} × {} px · {} dpi", d.w, d.h, d.dpi);
        let n = self.pages.len();
        div().flex().flex_col()
            .child(self.act("cv-film", "studio/film", tr("Animation"), tr("The pages as frames, one after another"), cx, |me, _, cx| { me.base = None; me.toggle_film(cx); }).child(design::Switch::new("cv-film-on", self.anim.open)))
            .child(self.act("cv-guide", "studio/symmetry", tr("Symmetry and guide lines"), tr("Mirrors, a grid, perspective"), cx, |me, _, cx| { me.base = Some(Base::Guide); me.show(cx); }))
            .child(line())
            .when(!self.read_only, |d| d.child(self.act("cv-past", "restore", tr("Earlier versions"), tr("Look at how it was and bring it back"), cx, |me, _, cx| { me.base = None; me.show(cx); cx.emit(StudioEvent::History); })))
            .child(self.act_do("cv-size", "studio/fit", tr("Canvas size…"), &size, Do::CanvasSize, cx)).child(self.act_do("cv-scale", "studio/picture", tr("Picture size…"), "", Do::PictureSize, cx))
            .when(self.s().selection.is_some(), |m| m.child(self.act_do("cv-crop", "studio/select", tr("Crop to the selection"), "", Do::Crop, cx)))
            .child(self.act_do("cv-left", "studio/turn-left", tr("Turn the canvas left"), "", Do::TurnLeft, cx)).child(self.act_do("cv-right", "studio/turn-right", tr("Turn the canvas right"), "", Do::TurnRight, cx))
            .child(self.act_do("cv-mirror", "studio/flip-h", tr("Mirror the canvas"), "", Do::MirrorCanvas, cx))
            .child(line())
            .child(self.act_do("cv-page", "plus", tr("Add a page"), "", Do::NewPage, cx))
            .when(n > 1, |m| m.child(self.act_do("cv-page-bin", "bin", tr("Delete this page"), "", Do::DeletePage, cx)))
    }
    fn act_share(&self, cx: &mut Context<Self>) -> Div {
        let film = self.pages.len() > 1;
        let d = div().flex().flex_col()
            .child(self.act_do("ex-png", "studio/picture", "PNG…", tr("Keeps what is clear"), Do::ExportPng, cx)).child(self.act_do("ex-jpg", "studio/picture", "JPG…", tr("Smaller, to share"), Do::ExportJpg, cx))
            .child(self.act_do("ex-pdf", "studio/pdf", "PDF…", tr("Every page"), Do::ExportPdf, cx)).child(self.act_do("ex-ora", "studio/layers", tr("OpenRaster copy…"), tr("With its layers, for Krita and others"), Do::ExportOra, cx))
            .child(self.act_do("ex-copy", "copy", tr("Copy the picture"), tr("To paste anywhere"), Do::CopyAll, cx));
        if !film { return d }
        d.child(line()).child(heading(tr("Animation")).px(px(10.)).py(px(4.)))
            .child(self.act_do("ex-gif", "studio/film", "GIF…", tr("Plays everywhere"), Do::ExportGif, cx)).child(self.act_do("ex-apng", "studio/film", tr("Moving PNG…"), tr("Every colour, clear places too"), Do::ExportApng, cx))
            .when(anim::ffmpeg().is_some(), |d| d.child(self.act_do("ex-mp4", "studio/film", "MP4…", tr("A film"), Do::ExportMp4, cx)))
            .child(self.act_do("ex-frames", "studio/picture", tr("Each frame as a PNG…"), tr("For another program"), Do::ExportFrames, cx))
    }
    fn act_settings(&self, cx: &mut Context<Self>) -> Div {
        let p = self.prefs.clone();
        let q = p.clone();
        let curve = canvas(|_, _, _| {}, move |b, _, window, _| {
            let mut l = PathBuilder::stroke(px(2.));
            for i in 0..=60 { let t = i as f32 / 60.; let at = b.origin + point(b.size.width * t, b.size.height * (1. - q.press(t))); if i == 0 { l.move_to(at) } else { l.line_to(at) } }
            if let Ok(l) = l.build() { window.paint_path(l, color::primary()); }
        }).size_full();
        let say = |s: &str| div().text_size(px(11.)).line_height(px(15.)).text_color(color::muted_foreground()).child(s.to_string());
        div().p(px(4.)).flex().flex_col().gap(px(7.))
            .child(heading(tr("Pen weight"))).child(self.bar("set-weight", tr("Weight@@pen"), p.weight, Span::PERCENT, cx, |me, v, _, _| me.prefs.weight = v)).child(say(tr("The heavier it is, the calmer and straighter its lines.")))
            .child(heading(tr("Pen pressure"))).child(self.press_test(cx))
            .child(div().h(px(96.)).p(px(8.)).rounded(px(9.)).bg(design::alpha(color::foreground(), 0.05)).child(curve))
            .child(self.bar("set-feel", if p.feel < -0.02 { tr("Soft") } else if p.feel > 0.02 { tr("Firm") } else { tr("Natural") }, p.feel, Span { min: -1., ..Span::PERCENT }, cx, |me, v, _, _| me.prefs.feel = v))
            .child(self.bar("set-from", tr("Starts at"), p.press_from, Span { max: 0.5, ..Span::PERCENT }, cx, |me, v, _, _| me.prefs.press_from = v)).child(self.bar("set-to", tr("Full at"), p.press_to, Span { min: 0.3, ..Span::PERCENT }, cx, |me, v, _, _| me.prefs.press_to = v.max(me.prefs.press_from + 0.05)))
            .child(self.bar("set-calm", tr("Pressure smoothing"), p.press_calm, Span::new(0., 150., " ms"), cx, |me, v, _, _| me.prefs.press_calm = v))
            .child(div().flex().flex_col()
                .child(self.switch("studio-mouse-p", tr("A mouse's speed makes its pressure"), p.mouse_pressure, cx, |me, on, _| me.prefs.mouse_pressure = on))
                .child(self.switch("studio-snap", tr("Hold still to straighten a shape"), p.snap, cx, |me, on, _| me.prefs.snap = on))
                .child(self.switch("studio-finger", tr("Fingers draw too"), p.finger_draws, cx, |me, on, _| me.prefs.finger_draws = on))
                .child(self.switch("set-lefty", tr("Sliders at the right, for the left hand"), p.lefty, cx, |me, on, _| me.prefs.lefty = on))
                .child(self.switch("set-pin-layers", tr("Layers stay open at the side"), p.pin_layers, cx, |me, on, _| me.prefs.pin_layers = on))
                .child(self.switch("set-pin-colour", tr("Colours stay open at the side"), p.pin_colour, cx, |me, on, _| me.prefs.pin_colour = on)))
    }
    fn act_help(&self) -> Div {
        let mut d = div().p(px(4.)).flex().flex_col();
        for (title, rows) in help() {
            d = d.child(heading(title).pt(px(9.)).pb(px(3.)));
            for (k, what) in rows { d = d.child(div().min_h(px(25.)).py(px(2.)).flex().items_center().gap(px(10.)).text_size(px(12.)).child(div().flex_1().min_w_0().child(what)).child(div().flex_none().px(px(6.)).py(px(1.)).rounded(px(5.)).bg(design::alpha(color::foreground(), 0.08)).text_size(px(11.)).child(k))); }
        }
        d
    }
    /// A place to press the pen on: how hard it does, and who says so.
    fn press_test(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let now = pen::pressure();
        let say = match pen::source() {
            pen::Source::System => tr("The pen's pressure arrives (Windows Ink)"),
            pen::Source::Driver => tr("The pen's pressure arrives (tablet driver)"),
            pen::Source::Nobody => tr("No pen pressure so far. Press here with the pen; if nothing moves, turn on Windows Ink in the tablet's settings."),
        };
        let again = cx.listener(|me, _: &MouseMoveEvent, _, cx| me.show(cx));
        div().id("studio-press-test").relative().overflow_hidden().rounded(px(9.)).bg(design::alpha(color::foreground(), 0.05)).px(px(10.)).py(px(9.))
            .on_mouse_move(again).on_mouse_down(MouseButton::Left, cx.listener(|me, _, _, cx| me.show(cx))).on_mouse_up(MouseButton::Left, cx.listener(|me, _, _, cx| me.show(cx)))
            .child(div().absolute().left_0().top_0().bottom_0().w(relative(now.unwrap_or(0.))).bg(design::alpha(color::primary(), 0.3)))
            .child(div().relative().flex().items_center().gap(px(8.)).text_size(px(11.5)).line_height(px(16.)).text_color(color::muted_foreground()).child(div().flex_1().min_w_0().whitespace_normal().child(say)).children(now.map(|p| div().flex_none().text_color(color::foreground()).child(format!("{:.0}%", p * 100.)))))
    }

    // ------------------------------------------------------------ adjustments

    fn samples(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.samples.asked, true) { return }
        cx.spawn(async move |me, cx| {
            for some in Fx::all().chunks(8) {
                let some = some.to_vec();
                let got: Vec<(&'static str, Vec<[u8; 4]>)> = cx.background_executor().spawn(async move { some.into_iter().map(|f| (f.name(), sample(f))).collect() }).await;
                if me.update(cx, |me, cx| { for (n, px) in got { if let Some(i) = screen::image_of(SAMPLE.0 as usize, SAMPLE.1 as usize, &px) { me.samples.made.insert(n, i); } } me.show(cx); }).is_err() { return }
            }
        }).detach();
    }
    /// Every effect with what it looks like. `id`: the layer it goes to.
    pub(super) fn effect_cards(&mut self, id: Id, wide: f32, cx: &mut Context<Self>) -> Div {
        self.samples(cx);
        let only = self.s().doc.get(id).is_some_and(|l| matches!(l.kind, Kind::Adjust));
        let all = Fx::all();
        let mut d = div().flex().flex_col().gap(px(10.));
        for (title, names) in GROUPS {
            let there: Vec<&'static str> = names.iter().copied().filter(|n| !only || all.iter().any(|f| f.name() == *n && f.adjusts())).collect();
            if there.is_empty() { continue }
            d = d.child(div().flex().flex_col().gap(px(5.)).child(heading(tr(title))).child(div().flex().flex_wrap().gap(px(6.)).children(there.into_iter().map(|n| {
                let im = self.samples.made.get(n).cloned();
                div().id(n).w(px(wide)).rounded(px(9.)).overflow_hidden().bg(design::alpha(color::foreground(), 0.05)).hover(|s| s.bg(design::alpha(color::primary(), 0.22))).flex().flex_col().cursor_control()
                    .child(div().w_full().h(px(wide * SAMPLE.1 as f32 / SAMPLE.0 as f32)).children(im.map(|i| img(ImageSource::Render(i)).size_full().object_fit(ObjectFit::Cover))))
                    .child(div().px(px(6.)).py(px(4.)).truncate().text_size(px(11.)).child(names::effect(n)))
                    .on_click(cx.listener(move |me, _, _, cx| me.add_effect(id, n, cx)))
            }))));
        }
        d
    }
    pub(super) fn adjust_list(&mut self, h: f32, cx: &mut Context<Self>) -> Div {
        let id = self.s().active;
        let name = self.s().layer().map(|l| l.name.clone()).unwrap_or_default();
        let has = self.s().layer().is_some_and(|l| !l.effects.is_empty());
        let cards = self.effect_cards(id, 94., cx);
        div().max_h(px(h)).flex().flex_col()
            .child(div().flex_none().px(px(14.)).pt(px(12.)).pb(px(8.)).flex().items_center().gap(px(8.)).child(div().font_weight(FontWeight::SEMIBOLD).child(tr("Adjustments"))).child(div().flex_1().min_w_0().truncate().text_size(px(12.)).text_color(color::muted_foreground()).child(name))
                .when(has, |d| d.child(design::Button::outline("adj-now").sized(design::ButtonSize::Sm).label(tr("Those on this layer")).on_click(cx.listener(|me, _, _, cx| { me.base = Some(Base::Effects); me.show(cx); })))))
            .child(div().id("adj-list").flex_1().min_h_0().overflow_y_scroll().px(px(14.)).pb(px(14.)).child(cards))
    }
    /// One setting of effect `i` of layer `id`.
    pub(super) fn fx_field(&self, id: Id, i: usize, k: usize, value: Value, name: &'static str, cx: &mut Context<Self>) -> AnyElement {
        match value {
            Value::Number(v, span) => self.bar(format!("studio-fx-{i}-{k}"), name, v, span, cx, move |me, v, done, cx| { me.edit(cx, |s| { s.set(id, "effect", true, |l| if let Some(e) = l.effects.get_mut(i) { set(&mut e.fx, k, Value::Number(v, span)); }); if done { s.settle(); } }); }).into_any_element(),
            Value::Color(c) => div().id(("studio-fx-colour", k)).h(px(28.)).px(px(8.)).flex().items_center().justify_between().gap(px(8.)).rounded(px(7.)).bg(design::alpha(color::foreground(), 0.06)).text_size(px(12.)).cursor_control().relative().child(name)
                .child(div().w(px(44.)).h(px(18.)).rounded(px(5.)).border_1().border_color(color::border()).bg(px_color(moon_draw::tile::premul(c)))).child(self.mark(format!("fx-{i}-{k}")))
                .on_click(cx.listener(move |me, _, _, cx| { me.pop_from = format!("fx-{i}-{k}").into(); me.ask_colour(picker::Target::Effect { layer: id, at: i, field: k }, cx); })).into_any_element(),
            Value::Choice(at, names) => { let items: Vec<(&str, &str)> = names.iter().map(|name| ("", tr(name))).collect(); self.choose("studio-fx-choice", &items, at, cx, move |me, to, cx| { me.edit(cx, |s| s.set(id, "effect", false, |l| if let Some(e) = l.effects.get_mut(i) { set(&mut e.fx, k, Value::Choice(to, names)); })); }).into_any_element() }
        }
    }
    /// What the effect just put on can be set to, under the canvas.
    pub(super) fn adjust_bar(&self, bar: Stateful<Div>, id: Id, i: usize, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let e = self.s().doc.get(id)?.effects.get(i)?.clone();
        let all = fields(&e.fx);
        let numbers = all.iter().any(|f| matches!(f.value, Value::Number(..)));
        let rows = div().flex().flex_wrap().justify_center().gap(px(6.)).max_w(px(560.)).children(all.into_iter().enumerate().map(|(k, f)| div().min_w(px(134.)).flex_1().child(self.fx_field(id, i, k, f.value, f.name, cx))));
        Some(bar.child(div().flex().flex_col().gap(px(7.))
            .child(div().flex().items_center().gap(px(8.)).child(div().font_weight(FontWeight::SEMIBOLD).child(names::effect(e.fx.name()))).child(div().flex_1().min_w_0().truncate().text_size(px(11.5)).text_color(color::muted_foreground()).child(if numbers { tr("Pull sideways on the canvas") } else { "" }))
                .child(self.mini("adj-see", "eye-open", tr("With and without it"), !e.on).size(px(30.)).on_click(cx.listener(move |me, _, _, cx| { me.edit(cx, |s| s.set(id, "effect", false, |l| if let Some(e) = l.effects.get_mut(i) { e.on = !e.on; })); })))
                .child(self.mini("adj-cancel", "x", tr("Give up (Esc)"), false).size(px(30.)).on_click(cx.listener(|me, _, _, cx| me.adjust_drop(cx))))
                .child(self.mini("adj-flat", "studio/layers", tr("Into the pixels (it can't be changed later)"), false).size(px(30.)).on_click(cx.listener(move |me, _, _, cx| { me.adjusting = None; me.edit(cx, |s| s.flatten_layer(id)); })))
                .child(design::Button::primary("adj-ok").sized(design::ButtonSize::Sm).icon("check").label(tr("Done")).on_click(cx.listener(|me, _, _, cx| { me.adjusting = None; me.show(cx); }))))
            .child(rows)))
    }
    pub(super) fn adjust_drop(&mut self, cx: &mut Context<Self>) {
        let Some((id, i)) = self.adjusting.take() else { return };
        self.edit(cx, |s| s.set(id, "effect", false, |l| if i < l.effects.len() { l.effects.remove(i); }));
        self.show(cx);
    }
    /// The number a pull across the canvas changes: the effect's first.
    pub(super) fn amount(&self) -> Option<(Id, usize, usize, f32, Span)> {
        let (id, i) = self.adjusting?;
        fields(&self.s().doc.get(id)?.effects.get(i)?.fx).into_iter().enumerate().find_map(|(k, f)| match f.value { Value::Number(v, span) => Some((id, i, k, v, span)), _ => None })
    }
}
fn line() -> Div { div().h(px(1.)).mx(px(8.)).my(px(5.)).bg(color::border()) }

/// The keys, as the help tells them.
fn help() -> Vec<(&'static str, Vec<(&'static str, &'static str)>)> {
    vec![
        (tr("The page"), vec![(tr("Space + drag"), tr("Move the page")), (tr("Ctrl+Space + drag"), tr("Turn the page")), (tr("Shift+Space + drag"), tr("Nearer and further")), (tr("R + drag"), tr("Turn; R alone: straight again")), (tr("Wheel"), tr("Nearer and further")), ("Ctrl+0 · Ctrl+1", tr("Fit the window · real size")), ("Y", tr("See it mirrored")), ("Tab", tr("Only the canvas"))]),
        (tr("Tools"), vec![("B", tr("Brush")), ("E", tr("Eraser")), ("N", tr("Smudge")), ("G", tr("Bucket")), ("M · L · W", tr("Select: shape · freehand · automatic")), ("V · Ctrl+T", tr("Move and transform")), (tr("I, or hold Alt"), tr("Pick a colour from the canvas")), ("H", tr("Move the page")), ("P", tr("Pose a 3D figure")), (tr("Hold a tool's key"), tr("Only while it is held; then back to the one before"))]),
        (tr("Brush"), vec![("[ · ]", tr("Smaller · larger")), ("{ · }", tr("Softer · harder")), (tr("Alt + right button"), tr("Pull its size and hardness")), ("1 … 9, 0", tr("Opacity 10–90, 100%")), ("Q", tr("The brushes")), (tr("Shift + click"), tr("A straight line from the last stroke")), (tr("Hold at the end"), tr("The line becomes a clean shape")), ("C · X · D", tr("Colours · the other colour · black and white"))]),
        (tr("Layers"), vec![("K", tr("Layers")), ("Ctrl+Shift+N", tr("New layer")), ("Alt+↑ · Alt+↓", tr("The layer above · below")), ("Ctrl+J", tr("Duplicate, or the selection to a layer of its own")), ("Ctrl+E · Ctrl+G", tr("Merge down · group")), (tr("Ctrl + click its picture"), tr("Select what it covers"))]),
        (tr("Selection@@help"), vec![("Ctrl+A · Ctrl+D", tr("All · nothing")), ("Ctrl+Shift+I", tr("The rest instead")), (tr("Shift · Alt while selecting"), tr("Add · take away")), ("Delete", tr("Clear")), ("Alt+Backspace", tr("Fill"))]),
        (tr("Animation"), vec![(tr("Space, short"), tr("Play")), (", · .", tr("Frame before · next")), ("PageUp · PageDown", tr("Frame before · next"))]),
        (tr("Fingers"), vec![(tr("Two fingers"), tr("Move, turn, nearer")), (tr("Tap with two · three"), tr("Undo · redo"))]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    #[test]
    fn every_effect_shows_in_its_sample() {
        let plain = |flat: &str| { let f = Fx::all().into_iter().find(|f| f.name() == flat).unwrap(); sample(f) };
        let same = plain("noise").len();
        for f in Fx::all() { let n = f.name(); let px = sample(f); assert_eq!(px.len(), same); let first = px[0]; assert!(px.iter().any(|p| *p != first), "{n}"); }
    }
}
