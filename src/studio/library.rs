//! The brushes: the library they are chosen from, the studio where one is made one's own, and
//! brushes brought in (Photoshop's `.abr`, a picture as a tip).

use super::pieces::Span;
use super::room::{Base, SIZE};
use super::*;
use crate::design::{self, ToastTone, color};
use crate::input::{TextField, TextFieldEvent};
use moon_draw::abr;
use moon_draw::blend::Blend;
use moon_draw::brush::{Act, Grain, Tip};
use moon_draw::geom::Rect;
use moon_draw::stamp::{self, Stamp};
use moon_draw::stroke::{Mirror, Paint, Sample, Stroke};
use moon_draw::tile::Pixels;
use std::collections::HashMap;

/// Each brush's stroke, drawn by the brush itself; made again when it is set differently.
#[derive(Default)]
pub struct Shots { made: HashMap<String, (Brush, bool, bool, Arc<RenderImage>)> }
const SHOT: (i32, i32) = (264, 64);
impl Shots {
    pub fn of(&mut self, b: &Brush) -> Option<Arc<RenderImage>> {
        let dark = crate::theme::dark();
        // its size doesn't show; a tip's picture may come later than the brush
        let key = Brush { size: 0., opacity: 1., name: String::new(), ..b.clone() };
        let tip = b.tip != Tip::Picture || stamp::get(&b.picture).is_some();
        if let Some((k, d, t, im)) = self.made.get(&b.id) && *k == key && *d == dark && *t == tip { return Some(im.clone()) }
        let im = screen::image_of(SHOT.0 as usize, SHOT.1 as usize, &shot(b, dark))?;
        self.made.insert(b.id.clone(), (key, dark, tip, im.clone()));
        Some(im)
    }
}
fn shot(b: &Brush, dark: bool) -> Vec<[u8; 4]> {
    let (w, h) = SHOT;
    let r = Rect::new(0, 0, w, h);
    let ink = if dark { [236, 236, 240] } else { [28, 28, 34] };
    let mut px = Pixels::default();
    // an eraser needs something to erase, a blender something to blend
    match b.act {
        Act::Paint => {}
        Act::Erase => px.write(&Rect::new(8, 12, w - 8, h - 12), &vec![moon_draw::tile::premul([ink[0], ink[1], ink[2], 120]); ((w - 16) * (h - 24)) as usize]),
        _ => { let v: Vec<[u8; 4]> = (0..w * (h - 24)).map(|i| if (i % w) / 22 % 2 == 0 { [142, 81, 255, 255] } else { [0, 184, 219, 255] }).collect(); px.write(&Rect::new(0, 12, w, h - 12), &v); }
    }
    let size = match b.tip { Tip::Pixel => 4., Tip::Round | Tip::Flat | Tip::Bristle => (b.size.sqrt() * 3.6).clamp(4., 30.), _ => (b.size.sqrt() * 4.).clamp(14., 40.) };
    let b = Brush { size, smooth: 0., opacity: 1., grain_scale: b.grain_scale.min(1.4), ..b.clone() };
    let mut s = Stroke::new(b, Paint { color: ink, lock_alpha: false, selection: None, mirror: Mirror::Off }, &px, 7);
    for i in 0..=60 {
        let t = i as f32 / 60.;
        s.add(Sample { x: 22. + t * (w as f32 - 44.), y: h as f32 / 2. + (t * std::f32::consts::TAU).sin() * 13., p: (t * std::f32::consts::PI).sin().max(0.04).powf(0.8), t: i as f64 * 9., ..Default::default() }, &mut px);
    }
    s.end(&mut px);
    px.read(&r)
}

/// Which set is open, what is looked for, the brush studio's part, a name being typed.
#[derive(Default)]
pub struct Shelf { pub set: Option<String>, find: Option<(Entity<TextField>, Subscription)>, part: usize, naming: Option<(Entity<TextField>, Subscription)> }

/// A set's name on the shelf: `>` before those there are always.
const RECENT: &str = ">recent";
const MINE: &str = ">mine";
const FOUND: &str = ">found";
fn set_icon(k: &str) -> &'static str {
    match k { RECENT => "restore", MINE => "star", "sketch" => "studio/draft", "charcoal" => "studio/alpha", "ink" => "pen-line", "letter" => "italic", "marker" => "underline", "water" => "studio/smudge", "paint" => "studio/brush", "air" => "studio/select-round", "spray" => "studio/fx", "texture" => "view-grid", "comic" => "studio/grid", "nature" => "studio/ground", "light" => "studio/light", "blend" => "studio/finger", "liquify" => "studio/orbit", "erasers" => "eraser", _ => "import" }
}
/// The tips' pictures, beside the preferences.
fn tips_dir() -> PathBuf { crate::store::Store::settings_dir().join("brush-tips") }

impl StudioView {
    /// Which sets tool `t` begins with: its own kind first; the painting ones serve all three.
    fn sets_for(&self, t: Tool) -> Vec<(String, String, Vec<Brush>)> {
        let fits = |b: &Brush| match t { Tool::Eraser => matches!(b.act, Act::Erase | Act::Paint), Tool::Blend => !matches!(b.act, Act::Erase), _ => b.act == Act::Paint };
        let own = |b: &Brush| match t { Tool::Eraser => b.act == Act::Erase, Tool::Blend => !matches!(b.act, Act::Erase | Act::Paint), _ => true };
        let mut v: Vec<(String, String, Vec<Brush>)> = Brush::builtin().into_iter().map(|(g, v)| (g.to_string(), names::brush_group(g).to_string(), v.into_iter().filter(fits).filter_map(|b| self.prefs.kit.brush(&b.id).cloned()).collect())).collect();
        v.sort_by_key(|(_, _, b)| b.first().is_none_or(|b| !own(b)));
        for (name, ids) in &self.prefs.sets { v.push((name.clone(), name.clone(), ids.iter().filter_map(|i| self.prefs.kit.brush(i).cloned()).filter(fits).collect())); }
        let mine: Vec<Brush> = self.prefs.kit.brushes.iter().filter(|b| !prefs::Kit::builtin(&b.id) && !self.prefs.sets.iter().any(|s| s.1.contains(&b.id))).filter(|b| fits(b)).cloned().collect();
        let used: Vec<Brush> = self.prefs.used.iter().filter_map(|i| self.prefs.kit.brush(i).cloned()).filter(fits).collect();
        v.insert(0, (MINE.into(), tr("My brushes").into(), mine));
        v.insert(0, (RECENT.into(), tr("Recent").into(), used));
        v.retain(|s| !s.2.is_empty());
        v
    }
    pub(super) fn pick_brush(&mut self, id: &str, cx: &mut Context<Self>) {
        let t = self.brush_tool();
        self.prefs.pick(t, id);
        if self.tool != t { self.set_tool(t, cx); }
        self.show(cx);
    }
    /// The brush as tool `t` uses it: one made to paint erases or smudges with its own tip.
    pub(super) fn brush_as(&self, t: Tool) -> Brush {
        let b = self.brush_of(t).clone();
        match (t, b.act) { (Tool::Eraser, a) if a != Act::Erase => Brush { act: Act::Erase, mix: 0., edge: 0., color_jitter: 0., mode: Blend::Normal, ..b }, (Tool::Blend, Act::Paint | Act::Erase) => Brush { act: Act::Smudge, drag: 0.8, mix: 0., edge: 0., color_jitter: 0., mode: Blend::Normal, spacing: b.spacing.min(0.2), ..b }, _ => b }
    }

    pub(super) fn library(&mut self, h: f32, cx: &mut Context<Self>) -> Div {
        let t = self.brush_tool();
        let now = self.brush_of(t).id.clone();
        let sets = self.sets_for(t);
        let want = self.shelf.find.as_ref().map(|(f, _)| f.read(cx).text.trim().to_lowercase()).unwrap_or_default();
        let open = if !want.is_empty() { FOUND.to_string() } else { self.shelf.set.clone().filter(|s| sets.iter().any(|x| x.0 == *s)).or_else(|| sets.iter().find(|s| s.0 != RECENT && s.2.iter().any(|b| b.id == now)).map(|s| s.0.clone())).or(sets.first().map(|s| s.0.clone())).unwrap_or_default() };
        let list: Vec<Brush> = if open == FOUND { let mut v: Vec<Brush> = vec![]; for (_, name, b) in sets.iter().filter(|s| s.0 != RECENT) { for b in b { if names::brush(b).to_lowercase().contains(&want) || name.to_lowercase().contains(&want) { v.push(b.clone()); } } } v } else { sets.iter().find(|s| s.0 == open).map(|s| s.2.clone()).unwrap_or_default() };
        let title = match t { Tool::Eraser => tr("Erase with"), Tool::Blend => tr("Smudge with"), _ => tr("Brushes") };
        let left = div().id("lib-sets").w(px(158.)).flex_none().h_full().overflow_y_scroll().p(px(6.)).border_r_1().border_color(color::border()).flex().flex_col().gap(px(1.)).children(sets.iter().enumerate().map(|(i, (key, name, b))| {
            let on = *key == open;
            let k = key.clone();
            div().id(("lib-set", i)).flex_none().h(px(32.)).px(px(8.)).rounded(px(8.)).flex().items_center().gap(px(8.)).text_size(px(12.5)).cursor_control().when(on, |d| d.bg(design::alpha(color::primary(), 0.22)).font_weight(FontWeight::MEDIUM)).when(!on, |d| d.hover(|s| s.bg(design::alpha(color::foreground(), 0.06))))
                .child(design::icon(set_icon(key), 15., if on { color::primary() } else { color::muted_foreground() })).child(div().flex_1().min_w_0().truncate().child(name.clone())).child(div().text_size(px(10.5)).text_color(color::muted_foreground()).child(b.len().to_string()))
                .on_click(cx.listener(move |me, _, _, cx| { me.shelf.set = Some(k.clone()); me.shelf.find = None; me.show(cx); }))
        }));
        let rows: Vec<AnyElement> = list.into_iter().map(|b| {
            let shot = self.shots.of(&b);
            let on = b.id == now;
            let (id, id2) = (b.id.clone(), b.id.clone());
            div().id(SharedString::from(format!("lib-{}", b.id))).flex_none().h(px(62.)).rounded(px(10.)).px(px(10.)).flex().flex_col().justify_center().cursor_control().when(on, |d| d.bg(design::alpha(color::primary(), 0.2))).when(!on, |d| d.hover(|s| s.bg(design::alpha(color::foreground(), 0.05))))
                .child(div().flex().items_center().child(div().flex_1().truncate().text_size(px(12.)).when(!on, |d| d.text_color(color::muted_foreground())).child(names::brush(&b)))
                    .when(on, |d| d.child(self.mini("lib-edit", "studio/adjust", tr("Brush studio: change this brush"), false).size(px(22.)).on_click(cx.listener(|me, _, _, cx| { cx.stop_propagation(); me.base = Some(Base::Brush); me.show(cx); })))))
                .child(div().h(px(36.)).flex().items_center().children(shot.map(|im| img(ImageSource::Render(im)).w(px(238.)).h(px(36.)).object_fit(ObjectFit::Contain))))
                .on_mouse_down(MouseButton::Right, cx.listener(move |me, ev: &MouseDownEvent, _, cx| { cx.stop_propagation(); me.pop = Some(Pop::Brush(id2.clone(), ev.position)); me.show(cx); }))
                .on_click(cx.listener(move |me, _, _, cx| if me.brush_of(me.brush_tool()).id == id { me.base = Some(Base::Brush); me.show(cx); } else { me.pick_brush(&id, cx) })).into_any_element()
        }).collect();
        let none = rows.is_empty();
        let find = self.shelf.find.as_ref().map(|(f, _)| f.clone());
        let head = div().flex_none().h(px(46.)).px(px(12.)).flex().items_center().gap(px(3.)).border_b_1().border_color(color::border())
            .map(|d| match find { Some(f) => d.child(div().flex_1().h(px(28.)).px(px(8.)).rounded(px(8.)).bg(color::field()).border_1().border_color(color::ring()).flex().items_center().child(f)), None => d.child(div().flex_1().font_weight(FontWeight::SEMIBOLD).child(title)) })
            .child(self.mini("lib-find", "search", tr("Look for a brush"), !want.is_empty()).on_click(cx.listener(|me, _, window, cx| me.find_brush(window, cx))))
            .child(self.mini("lib-tip", "studio/picture", tr("A brush from this layer (or what is selected of it)"), false).on_click(cx.listener(|me, _, _, cx| me.brush_from_layer(cx))))
            .child(self.mini("lib-in", "import", tr("Bring in Photoshop brushes (.abr) or a picture as a tip"), false).on_click(cx.listener(|me, _, window, cx| me.ask_brushes(window, cx))));
        div().h(px(h)).flex().flex_col().child(head).child(div().flex_1().min_h_0().flex().child(left).child(div().id("lib-list").flex_1().min_w_0().h_full().overflow_y_scroll().p(px(6.)).flex().flex_col().gap(px(2.)).children(rows).when(none, |d| d.child(div().p(px(12.)).text_color(color::muted_foreground()).child(tr("No brush of that name"))))))
    }
    fn find_brush(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.shelf.find.take().is_some() { self.focus(window, cx); self.show(cx); return }
        let f = cx.new(|cx| { let mut t = TextField::new(tr("Look for a brush"), cx); t.size = 12.5; t.line_height = 18.; t.max_len = Some(40); t });
        let sub = cx.subscribe_in(&f, window, |me, _, ev: &TextFieldEvent, window, cx| match ev { TextFieldEvent::Cancel => { me.shelf.find = None; me.focus(window, cx); me.show(cx); } _ => me.show(cx) });
        window.focus(&f.focus_handle(cx), cx);
        self.shelf.find = Some((f, sub));
        self.show(cx);
    }
    pub(super) fn brush_menu(&mut self, id: String, cx: &mut Context<Self>) -> AnyElement {
        let Some(b) = self.prefs.kit.brush(&id).cloned() else { return div().into_any_element() };
        let own = !prefs::Kit::builtin(&id);
        let changed = prefs::Kit::original(&id).is_some_and(|o| o != b);
        let (a, c, d, e) = (id.clone(), id.clone(), id.clone(), id.clone());
        self.popup("brush-menu", 220., cx).menu()
            .child(design::MenuItem::new("bm-edit").icon("studio/adjust").label(tr("Brush studio")).on_click(cx.listener(move |me, _, _, cx| { me.pop = None; me.pick_brush(&a, cx); me.base = Some(Base::Brush); me.show(cx); })))
            .child(design::MenuItem::new("bm-copy").icon("copy").label(tr("Duplicate@@brush")).on_click(cx.listener(move |me, _, _, cx| { me.pop = None; me.copy_brush(&c, cx); })))
            .when(changed, |m| m.child(design::MenuItem::new("bm-reset").icon("restore").label(tr("As it came")).on_click(cx.listener(move |me, _, _, cx| { me.pop = None; me.reset_brush(&d); me.show(cx); }))))
            .when(own, |m| m.child(design::MenuSeparator::new()).child(design::MenuItem::new("bm-bin").icon("bin").label(tr("Delete")).destructive(true).on_click(cx.listener(move |me, _, _, cx| { me.pop = None; me.drop_brush(&e, cx); }))))
            .into_any_element()
    }
    fn reset_brush(&mut self, id: &str) { if let Some(o) = prefs::Kit::original(id) && let Some(b) = self.prefs.kit.brushes.iter_mut().find(|b| b.id == id) { *b = o; } }
    fn drop_brush(&mut self, id: &str, cx: &mut Context<Self>) {
        self.prefs.kit.brushes.retain(|b| b.id != id);
        for s in &mut self.prefs.sets { s.1.retain(|i| i != id); }
        self.prefs.sets.retain(|s| !s.1.is_empty());
        self.prefs.used.retain(|i| i != id);
        self.prefs.kit.mend();
        self.show(cx);
    }
    fn copy_brush(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(b) = self.prefs.kit.brush(id).cloned() else { return };
        let base = names::brush(&b);
        let name = (2..).map(|i| format!("{base} {i}")).find(|n| !self.prefs.kit.brushes.iter().any(|b| b.name == *n)).unwrap_or(base);
        let new = format!("my-{}", uuid::Uuid::new_v4().simple());
        self.prefs.kit.brushes.push(Brush { id: new.clone(), name, ..b });
        self.shelf.set = Some(MINE.into());
        self.pick_brush(&new, cx);
    }

    // ------------------------------------------------------------ the brush studio

    pub(super) fn brush_studio(&mut self, h: f32, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let t = self.brush_tool();
        let b = self.brush_of(t).clone();
        let changed = prefs::Kit::original(&b.id).is_some_and(|o| o != b);
        let own = !prefs::Kit::builtin(&b.id);
        let shot = self.shots.of(&b);
        macro_rules! bar { ($id:literal, $name:expr, $span:expr, $f:ident) => { self.bar(concat!("studio-b-", $id), $name, b.$f, $span, cx, move |me, v, _, _| me.brush_mut(t).$f = v) }; (inv $id:literal, $name:expr, $f:ident) => { self.bar(concat!("studio-b-", $id), $name, 1. - b.$f, Span::PERCENT, cx, move |me, v, _, _| me.brush_mut(t).$f = 1. - v) }; }
        let p = Span::PERCENT;
        let parts = [("studio/draft", tr("Stroke@@brush")), ("studio/shapes", tr("Shape@@tip")), ("view-grid", tr("Texture")), ("studio/pressure", tr("Pen")), ("studio/fx", tr("Chance")), ("studio/bucket", tr("Paint@@brush")), ("info", tr("About this brush"))];
        let part = self.shelf.part.min(parts.len() - 1);
        let say = |s: &str| div().text_size(px(11.5)).line_height(px(16.)).text_color(color::muted_foreground()).child(s.to_string());
        let d = div().flex().flex_col().gap(px(8.));
        let body = match part {
            0 => d.child(bar!("size", tr("Size"), SIZE, size)).child(bar!("opacity", tr("Opacity"), p, opacity)).child(bar!("flow", tr("Flow"), p, flow)).child(bar!("spacing", tr("Spacing"), Span { min: 0.01, max: 3., ..p }.fine(2.), spacing))
                .child(heading(tr("Stabilization"))).child(bar!("smooth", tr("Smoothing"), p, smooth)).child(self.bar("studio-b-weight", tr("Pen weight (all brushes)"), self.prefs.weight, p, cx, |me, v, _, _| me.prefs.weight = v))
                .child(heading(tr("Ends"))).child(bar!("in", tr("Thin start"), Span::new(0., 20., "×").fine(2.).digits(1), taper_in)).child(bar!("out", tr("Thin end"), Span::new(0., 20., "×").fine(2.).digits(1), taper_out)),
            1 => { let kinds: Vec<Tip> = Tip::ALL.into_iter().filter(|k| *k != Tip::Picture || b.tip == Tip::Picture || !b.picture.is_empty()).collect(); let names: Vec<&str> = kinds.iter().map(|k| names::tip(*k)).collect(); let at = kinds.iter().position(|k| *k == b.tip).unwrap_or(0);
                d.child(self.chips("studio-b-tip", &names, at, cx, move |me, i, _| me.brush_mut(t).tip = kinds[i])).child(bar!("hard", tr("Hardness"), p, hardness)).child(bar!("round", tr("Roundness"), Span { min: 0.05, ..p }, round)).child(bar!("angle", tr("Angle"), Span::new(-180., 180., "°"), angle)).child(self.switch("studio-b-follow", tr("Turns with the stroke"), b.follow, cx, move |me, on, _| me.brush_mut(t).follow = on)) }
            2 => { let names: Vec<&str> = Grain::ALL.iter().map(|g| names::grain(*g)).collect(); let at = Grain::ALL.iter().position(|g| *g == b.grain).unwrap_or(0);
                d.child(self.chips("studio-b-grain", &names, at, cx, move |me, i, _| { let b = me.brush_mut(t); b.grain = Grain::ALL[i]; if i > 0 && b.grain_strength == 0. { b.grain_strength = 0.6; } })).child(bar!("g-strength", tr("Strength"), p, grain_strength)).child(bar!("g-scale", tr("Grain size"), Span::new(0.3, 6., "×").fine(1.6).digits(1), grain_scale)) }
            3 => d.child(heading(tr("Pressure changes"))).child(bar!(inv "p-size", tr("Size"), size_min)).child(bar!(inv "p-opacity", tr("Opacity"), opacity_min)).child(bar!(inv "p-flow", tr("Flow"), flow_min)).child(heading(tr("Laying the pen down"))).child(bar!("tilt", tr("Tilt"), p, tilt)),
            4 => d.child(bar!("j-size", tr("Size"), p, size_jitter)).child(bar!("j-angle", tr("Angle"), p, angle_jitter)).child(bar!("j-place", tr("Scatter"), Span { max: 3., ..p }, scatter)).child(self.bar("studio-b-count", tr("Dabs at once"), b.count as f32, Span::new(1., 16., ""), cx, move |me, v, _, _| me.brush_mut(t).count = v as u32)).child(bar!("j-colour", tr("Colour"), p, color_jitter)),
            5 => { const MODES: [Blend; 8] = [Blend::Normal, Blend::Multiply, Blend::Darken, Blend::Screen, Blend::Add, Blend::ColorDodge, Blend::Overlay, Blend::SoftLight]; let names: Vec<&str> = MODES.iter().map(|m| names::blend(*m)).collect(); let at = MODES.iter().position(|m| *m == b.mode).unwrap_or(0);
                d.when(b.act == Act::Smudge, |d| d.child(bar!("drag", tr("Carry"), p, drag))).child(bar!("mix", tr("Mixes with what is under it"), p, mix)).child(bar!("edge", tr("Watercolour edge"), p, edge)).child(heading(tr("How it goes on"))).child(self.chips("studio-b-mode", &names, at, cx, move |me, i, _| me.brush_mut(t).mode = MODES[i])) }
            _ => {
                let id = b.id.clone();
                let naming = self.shelf.naming.as_ref().map(|n| n.0.clone());
                d.child(match naming { Some(f) => div().h(px(30.)).px(px(8.)).rounded(px(8.)).bg(color::field()).border_1().border_color(color::ring()).flex().items_center().child(f).into_any_element(), None => div().flex().items_center().gap(px(6.)).child(div().flex_1().font_weight(FontWeight::MEDIUM).child(names::brush(&b))).when(own, |d| d.child(self.mini("studio-b-name", "pen-line", tr("Rename"), false).on_click(cx.listener(|me, _, window, cx| me.name_brush(window, cx))))).into_any_element() })
                    .child(say(if own { tr("One of your own brushes.") } else { tr("It came with MoonNotes: change it freely, it can always go back to how it came.") }))
                    .child(div().flex().flex_wrap().gap(px(6.))
                        .child(design::Button::outline("studio-b-copy").sized(design::ButtonSize::Sm).icon("copy").label(tr("Keep as a brush of mine")).on_click({ let id = id.clone(); cx.listener(move |me, _, _, cx| me.copy_brush(&id, cx)) }))
                        .when(changed, |d| { let id = id.clone(); d.child(design::Button::outline("studio-b-reset").sized(design::ButtonSize::Sm).icon("restore").label(tr("As it came")).on_click(cx.listener(move |me, _, _, cx| { me.reset_brush(&id); me.show(cx); }))) })
                        .when(own, |d| { let id = id.clone(); d.child(design::Button::outline("studio-b-bin").sized(design::ButtonSize::Sm).icon("bin").label(tr("Delete")).on_click(cx.listener(move |me, _, _, cx| { me.drop_brush(&id, cx); me.base = Some(Base::Library); me.show(cx); }))) }))
            }
        };
        let _ = window;
        let left = div().w(px(150.)).flex_none().h_full().p(px(6.)).border_r_1().border_color(color::border()).flex().flex_col().gap(px(1.)).children(parts.into_iter().enumerate().map(|(i, (icon, name))| { let on = i == part;
            div().id(("brush-part", i)).h(px(34.)).px(px(8.)).rounded(px(8.)).flex().items_center().gap(px(8.)).text_size(px(12.5)).cursor_control().when(on, |d| d.bg(design::alpha(color::primary(), 0.22)).font_weight(FontWeight::MEDIUM)).when(!on, |d| d.hover(|s| s.bg(design::alpha(color::foreground(), 0.06)))).child(design::icon(icon, 15., if on { color::primary() } else { color::muted_foreground() })).child(name)
                .on_click(cx.listener(move |me, _, _, cx| { me.shelf.part = i; me.show(cx); })) }));
        div().h(px(h)).flex().flex_col().child(div().flex_none().px(px(10.)).py(px(8.)).border_b_1().border_color(color::border()).child(self.back_row(&names::brush(&b), Base::Library, cx))
                .child(div().h(px(74.)).mt(px(6.)).rounded(px(10.)).bg(design::alpha(color::foreground(), 0.04)).flex().items_center().justify_center().children(shot.map(|im| img(ImageSource::Render(im)).w(px(290.)).h(px(70.)).object_fit(ObjectFit::Contain)))))
            .child(div().flex_1().min_h_0().flex().child(left).child(div().id("brush-body").flex_1().min_w_0().h_full().overflow_y_scroll().p(px(12.)).child(body)))
    }
    fn name_brush(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = names::brush(self.brush_of(self.brush_tool()));
        let f = cx.new(|cx| { let mut t = TextField::new("", cx); t.size = 12.5; t.line_height = 18.; t.max_len = Some(60); t.set_text(&name, cx); t.select_all_text(cx); t });
        let sub = cx.subscribe_in(&f, window, |me, f, ev: &TextFieldEvent, window, cx| match ev {
            TextFieldEvent::Submit => { let n = f.read(cx).text.trim().to_string(); if !n.is_empty() { let t = me.brush_tool(); me.brush_mut(t).name = n; } me.shelf.naming = None; me.focus(window, cx); me.show(cx); }
            TextFieldEvent::Cancel => { me.shelf.naming = None; me.focus(window, cx); me.show(cx); }
            _ => {}
        });
        window.focus(&f.focus_handle(cx), cx);
        self.shelf.naming = Some((f, sub));
        self.show(cx);
    }

    // ------------------------------------------------------------ brushes from elsewhere

    /// The pictures of the tips that were brought in, read when a drawing opens.
    pub(super) fn read_tips(&self, cx: &mut Context<Self>) {
        let want: Vec<String> = self.prefs.kit.brushes.iter().filter(|b| b.tip == Tip::Picture && stamp::get(&b.picture).is_none()).map(|b| b.picture.clone()).collect();
        if want.is_empty() { return }
        cx.spawn(async move |me, cx| {
            cx.background_executor().spawn(async move { for n in want { if let Ok(b) = std::fs::read(tips_dir().join(format!("{n}.png"))) && let Ok((w, h, px)) = ora::png_read(&b) && let Some(s) = Stamp::new(w as usize, h as usize, &px.iter().map(|p| p[0]).collect::<Vec<_>>()) { stamp::put(&n, s); } } }).await;
            let _ = me.update(cx, |me, cx| me.show(cx));
        }).detach();
    }
    fn ask_brushes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = crate::devtools::take_pick();
        let kinds = ["abr"].into_iter().chain(refs::PICTURES).map(|s| s.to_string().into()).collect();
        let rx = picked.is_none().then(|| cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some(tr("Open").into()), extensions: Some(kinds) }));
        cx.spawn_in(window, async move |me, cx| {
            let paths = match rx { Some(rx) => rx.await.ok().and_then(Result::ok).flatten(), None => picked };
            for p in paths.unwrap_or_default() { let _ = me.update(cx, |me, cx| me.take_brushes(p, cx)); }
        }).detach();
    }
    /// A brush file's brushes, or a picture as a tip: dark places lay down (or, on nothing, what there is).
    pub(super) fn take_brushes(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let base = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let set = base.clone();
        cx.spawn(async move |me, cx| {
            let got: Result<Vec<Brush>, String> = cx.background_executor().spawn(async move {
                let data = std::fs::read(&path).map_err(|e| e.to_string())?;
                let found = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("abr")) { abr::read(&data, &base)? } else {
                    let p = refs::decode(&data)?;
                    vec![abr::Found { brush: Brush { name: base.clone(), tip: Tip::Picture, size: 80., spacing: 0.25, ..Brush::default() }, stamp: tip_of(p.w as usize, p.h as usize, &p.px) }]
                };
                Ok(found.into_iter().filter_map(keep).collect())
            }).await;
            let _ = me.update(cx, |me, cx| match got {
                Ok(v) if !v.is_empty() => { let n = v.len(); me.put_brushes(set, v, cx); me.toast(ToastTone::Success, crate::localized_format!("{} brushes were added", n), cx); }
                Ok(_) => me.toast(ToastTone::Error, tr("There is no brush in this file"), cx),
                Err(e) => me.toast(ToastTone::Error, format!("{}: {e}", tr("The brushes can't be read")), cx),
            });
        }).detach();
    }
    fn put_brushes(&mut self, set: String, v: Vec<Brush>, cx: &mut Context<Self>) {
        let ids: Vec<String> = v.iter().map(|b| b.id.clone()).collect();
        self.prefs.kit.brushes.extend(v);
        let name = std::iter::once(set.clone()).chain((2..).map(|i| format!("{set} {i}"))).find(|n| !self.prefs.sets.iter().any(|s| s.0 == *n)).unwrap_or(set);
        let first = ids[0].clone();
        self.prefs.sets.push((name.clone(), ids));
        self.shelf.set = Some(name);
        self.base = Some(Base::Library);
        self.pick_brush(&first, cx);
        self.keep_prefs();
    }
    fn brush_from_layer(&mut self, cx: &mut Context<Self>) {
        let px = keys::picked_up(self.s());
        let r = px.bounds();
        if r.is_empty() { self.refused(No::Nothing, cx); return }
        let name = (1..).map(|i| format!("{} {i}", tr("Brush"))).find(|n| !self.prefs.kit.brushes.iter().any(|b| b.name == *n)).unwrap_or_default();
        let f = abr::Found { stamp: tip_of(r.w() as usize, r.h() as usize, &px.read(&r)), brush: Brush { name, tip: Tip::Picture, size: (r.w().max(r.h()) as f32).clamp(8., 400.), spacing: 0.25, ..Brush::default() } };
        let Some(b) = keep(f) else { self.toast(ToastTone::Error, tr("There is nothing here"), cx); return };
        let id = b.id.clone();
        self.prefs.kit.brushes.push(b);
        self.shelf.set = Some(MINE.into());
        self.pick_brush(&id, cx);
        self.keep_prefs();
        self.toast(ToastTone::Success, tr("The brush is among your own"), cx);
    }
}

/// What a picture lays down as a tip: what is there of it, or how dark it is where nothing is clear.
fn tip_of(w: usize, h: usize, px: &[[u8; 4]]) -> Option<Stamp> {
    let clear = px.iter().any(|p| p[3] < 250);
    let a: Vec<u8> = px.iter().map(|p| if clear { p[3] } else { 255 - ((p[0] as u32 * 77 + p[1] as u32 * 150 + p[2] as u32 * 29) >> 8) as u8 }).collect();
    if a.iter().all(|a| *a < 8) { return None }
    Stamp::new(w, h, &a)
}
/// Gives it a name of its own and keeps its tip's picture as a file.
fn keep(f: abr::Found) -> Option<Brush> {
    let id = format!("my-{}", uuid::Uuid::new_v4().simple());
    let mut b = Brush { id: id.clone(), ..f.brush };
    if b.tip == Tip::Picture {
        let s = f.stamp?;
        let (n, a) = s.whole();
        let px: Vec<[u8; 4]> = a.iter().map(|v| [*v, *v, *v, 255]).collect();
        let png = ora::png_of(n as u32, n as u32, &px).ok()?;
        std::fs::create_dir_all(tips_dir()).ok()?;
        std::fs::write(tips_dir().join(format!("{id}.png")), png).ok()?;
        b.picture = id.clone();
        stamp::put(&id, s);
    }
    Some(b)
}
