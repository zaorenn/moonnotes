//! The tools at the left, their options on top, the view at the bottom, and the popups they open.

use super::pieces::Span;
use super::*;
use crate::design::{self, color};
use crate::ui::TipSide;
use keys::Do;
use moon_draw::brush::{Act, Grain, SIZES, Tip};
use moon_draw::geom::{Affine, Rect};
use moon_draw::guide::{Guide, Net};
use moon_draw::stroke::{Mirror, Paint, Sample, Stroke};
use moon_draw::tile::Pixels;
use std::collections::HashMap;

pub const TOP_H: f32 = 48.;
pub const TOOLS_W: f32 = 50.;

const SIZE: Span = Span::new(SIZES.0, SIZES.1, " px").fine(3.).digits(1);

/// Each brush's stroke, drawn by the brush itself; made again when it is set differently.
#[derive(Default)]
pub struct Shots { made: HashMap<String, (Brush, bool, Arc<RenderImage>)> }
const SHOT: (i32, i32) = (264, 64);
impl Shots {
    pub fn of(&mut self, b: &Brush) -> Option<Arc<RenderImage>> {
        let dark = crate::theme::dark();
        // its size doesn't show
        let key = Brush { size: 0., opacity: 1., ..b.clone() };
        if let Some((k, d, im)) = self.made.get(&b.id) && *k == key && *d == dark { return Some(im.clone()) }
        let im = screen::image_of(SHOT.0 as usize, SHOT.1 as usize, &shot(b, dark))?;
        self.made.insert(b.id.clone(), (key, dark, im.clone()));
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
    let size = if b.tip == Tip::Pixel { 4. } else { (b.size.sqrt() * 3.6).clamp(4., 30.) };
    let b = Brush { size, smooth: 0., opacity: 1., grain_scale: b.grain_scale.min(1.4), ..b.clone() };
    let mut s = Stroke::new(b, Paint { color: ink, lock_alpha: false, selection: None, mirror: Mirror::Off }, &px, 7);
    for i in 0..=60 {
        let t = i as f32 / 60.;
        s.add(Sample { x: 22. + t * (w as f32 - 44.), y: h as f32 / 2. + (t * std::f32::consts::TAU).sin() * 13., p: (t * std::f32::consts::PI).sin().max(0.04).powf(0.8), t: i as f64 * 9., ..Default::default() }, &mut px);
    }
    s.end(&mut px);
    px.read(&r)
}

const TOOLS: [(Tool, &str, &str, &str); 10] = [
    (Tool::Brush, "studio/brush", "Brush", "B"), (Tool::Eraser, "eraser", "Eraser", "E"), (Tool::Blend, "studio/smudge", "Blend", "N"), (Tool::Bucket, "studio/bucket", "Bucket", "G"),
    (Tool::Shape, "studio/shapes", "Shapes", "U"), (Tool::Select, "studio/select", "Select", "M"), (Tool::Move, "studio/move", "Move and transform", "V"),
    (Tool::Picker, "studio/dropper", "Pick a colour", "I"), (Tool::Hand, "hand", "Move the page", "H"), (Tool::Pose, "studio/pose", "Pose a 3D figure", "P"),
];

pub fn tools(me: &mut StudioView, cx: &mut Context<StudioView>) -> impl IntoElement + use<> {
    let marquee = match me.prefs.marquee { Marquee::Rect => "studio/select", Marquee::Ellipse => "studio/select-round", Marquee::Lasso => "lasso", Marquee::Wand => "studio/wand" };
    div().id("studio-tools").size_full().occlude().flex().flex_col().items_center().gap(px(3.)).py(px(8.)).bg(color::background()).border_r_1().border_color(color::border())
        .children(TOOLS.iter().enumerate().map(|(i, (t, icon, name, key))| {
            let t = *t;
            me.tool_button(("studio-tool", i), if t == Tool::Select { marquee } else { icon }, tr(name), Some(key), me.tool == t, TipSide::Right).on_click(cx.listener(move |me, _, _, cx| if t == Tool::Pose { me.pose_tool(cx) } else { me.set_tool(t, cx) }))
        }))
        .child(div().flex_1())
        .child(me.two_colours(32., cx))
}

pub fn top(me: &mut StudioView, _: &mut Window, cx: &mut Context<StudioView>) -> impl IntoElement + use<> {
    let s = me.s();
    let (undo, redo) = (s.can_undo(), s.can_redo());
    let say = |a: &str, w: Option<&'static str>| match w { Some(w) => format!("{a}: {}", names::step(w)), None => a.to_string() };
    let line = || div().w(px(1.)).h(px(22.)).flex_none().bg(color::border());
    let w = cx.weak_entity();
    let run = |d: Do| on(&w, move |me, _: &ClickEvent, window, cx| me.run(d, window, cx));
    let menu = |id: &'static str, icon: &str, tip: &str, pop: Pop| me.tool_button(id, icon, tip, None, me.pop.as_ref() == Some(&pop), TipSide::Below).relative().child(me.mark(id)).on_click(cx.listener(move |me, _, _, cx| { me.pop_from = id.into(); me.pop = Some(pop.clone()); me.show(cx); }));
    let undo = me.tool_button("studio-undo", "arrow-undo", &say(tr("Undo"), undo), Some("Ctrl+Z"), false, TipSide::Below).when(undo.is_none(), |d| d.opacity(0.4)).on_click(run(Do::Undo));
    let redo = me.tool_button("studio-redo", "arrow-redo", &say(tr("Redo"), redo), Some("Ctrl+Y"), false, TipSide::Below).when(redo.is_none(), |d| d.opacity(0.4)).on_click(run(Do::Redo));
    let (import, page, export) = (menu("studio-import", "import", tr("Bring in: pictures, references, PDF, 3D"), Pop::Import), menu("studio-canvas-menu", "studio/fit", tr("Canvas"), Pop::Canvas), menu("studio-export", "export", tr("Export"), Pop::Export));
    let full = me.tool_button("studio-alone", "studio/full", tr("Only the canvas"), Some("Tab"), false, TipSide::Below).on_click(run(Do::Alone));
    let options = me.options(cx);
    div().id("studio-topbar").size_full().occlude().flex().items_center().gap(px(6.)).px(px(8.)).bg(color::background()).border_b_1().border_color(color::border())
        .font_family(crate::theme::ui_family()).text_size(px(13.)).text_color(color::foreground())
        .child(undo).child(redo).child(line()).child(options).child(line()).child(import).child(page).child(export).child(full)
}

impl StudioView {
    /// Notes where an element is, for the popup it opens.
    pub(super) fn mark(&self, name: impl Into<SharedString>) -> AnyElement { let (m, n) = (self.marks.clone(), name.into()); canvas(move |b, _, _| { m.borrow_mut().insert(n, b); }, |_, _, _, _| {}).absolute().inset_0().into_any_element() }

    /// What the chosen tool can be set to.
    fn options(&mut self, cx: &mut Context<Self>) -> Div {
        let d = div().flex_1().min_w_0().overflow_hidden().flex().items_center().gap(px(8.));
        let w = |b: Stateful<Div>, w: f32| div().w(px(w)).min_w(px(84.)).flex_shrink_1().child(b);
        match self.tool {
            Tool::Brush | Tool::Eraser | Tool::Blend | Tool::Shape => {
                let t = self.brush_tool();
                let b = self.brush_of(t).clone();
                let shot = self.shots.of(&b);
                let pick = div().id("studio-brush").relative().h(px(34.)).pl(px(4.)).pr(px(8.)).flex_none().rounded(px(9.)).bg(design::alpha(color::foreground(), 0.06)).hover(|s| s.bg(design::alpha(color::foreground(), 0.1))).flex().items_center().gap(px(8.)).cursor_control()
                    .children(shot.map(|im| img(ImageSource::Render(im)).w(px(76.)).h(px(26.)).object_fit(ObjectFit::Contain)))
                    .child(div().max_w(px(110.)).truncate().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).child(names::brush(&b))).child(design::icon("chevron-down", 13., color::muted_foreground())).child(self.mark("brush"))
                    .on_click(cx.listener(|me, _, _, cx| { me.pop_from = "brush".into(); me.pop = Some(Pop::Brushes); me.show(cx); }));
                let shape = self.tool == Tool::Shape;
                let forms: Vec<(&str, &str)> = FORMS.iter().map(|&(_, i, name)| (i, tr(name))).collect();
                let at = FORMS.iter().position(|f| f.0 == self.prefs.form).unwrap_or(0);
                let mirrored = self.s().mirror != Mirror::Off;
                d.when(shape, |d| d.child(self.choose("studio-forms", &forms, at, cx, |me, i, _| me.prefs.form = FORMS[i].0).flex_none()).child(div().flex_none().child(self.switch("studio-filled", tr("Filled"), self.prefs.filled, cx, |me, on, _| me.prefs.filled = on))))
                    .child(pick)
                    .child(w(self.bar("studio-size", tr("Size"), b.size, SIZE, cx, move |me, v, _, _| me.brush_mut(t).size = v), 140.))
                    .child(w(self.bar("studio-opacity", tr("Opacity"), b.opacity, Span::PERCENT, cx, move |me, v, _, _| me.brush_mut(t).opacity = v.max(0.01)), 130.))
                    .when(!shape, |d| d.child(w(self.bar("studio-smooth", tr("Smoothing"), b.smooth, Span::PERCENT, cx, move |me, v, _, _| me.brush_mut(t).smooth = v), 130.)))
                    .child(self.tool_button("studio-pressure", "studio/pressure", tr("Pen pressure"), None, self.pop == Some(Pop::Pressure), TipSide::Below).relative().child(self.mark("pressure")).on_click(cx.listener(|me, _, _, cx| { me.pop_from = "pressure".into(); me.pop = Some(Pop::Pressure); me.show(cx); })))
                    .child(self.tool_button("studio-mirror", "studio/symmetry", tr("Symmetry and guide lines"), None, mirrored || self.s().guide.net != Net::Off, TipSide::Below).relative().child(self.mark("mirror")).on_click(cx.listener(|me, _, _, cx| { me.pop_from = "mirror".into(); me.pop = Some(Pop::Mirror); me.show(cx); })))
            }
            Tool::Bucket => { let near = self.near_options(true, cx); d.children(near) }
            Tool::Select => {
                let kinds = [(Marquee::Rect, "studio/select", tr("Rectangle")), (Marquee::Ellipse, "studio/select-round", tr("Ellipse")), (Marquee::Lasso, "lasso", tr("Lasso")), (Marquee::Wand, "studio/wand", tr("Magic wand"))];
                let items: Vec<(&str, &str)> = kinds.iter().map(|k| (k.1, k.2)).collect();
                let at = kinds.iter().position(|k| k.0 == self.prefs.marquee).unwrap_or(0);
                let d = d.child(self.choose("studio-marquee", &items, at, cx, move |me, i, _| me.prefs.marquee = kinds[i].0).flex_none());
                if self.prefs.marquee == Marquee::Wand { let near = self.near_options(false, cx); d.children(near) } else { d.child(hint(tr("Drag to select; Shift adds, Alt takes away"))) }
            }
            Tool::Move => d.child(self.pulls_choice("studio-pulls", cx).flex_none()).children(self.move_buttons(cx)).child(hint(match self.pulls { Pulls::Whole => tr("Pull a corner to resize, outside it to turn; Shift: freely, or by 15°"), Pulls::Corners => tr("Pull each corner where it belongs"), Pulls::Net => tr("Pull the points: the picture follows") })),
            Tool::Picker => d.child(hint(tr("Click the canvas for its colour. While drawing, hold Alt."))),
            Tool::Pose => self.pose_options(d, cx),
            Tool::Hand => d.child(hint(tr("Drag to move the page; the wheel zooms, Shift+Space turns"))),
        }
    }
    fn near_options(&self, bucket: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let w = |b: Stateful<Div>| div().w(px(140.)).min_w(px(84.)).flex_shrink_1().child(b).into_any_element();
        let p = &self.prefs;
        let mut v = vec![
            w(self.bar("studio-tolerance", tr("Tolerance"), p.tolerance, Span::PERCENT, cx, |me, v, _, _| me.prefs.tolerance = v)),
            w(self.bar("studio-gap", tr("Close gaps"), p.gap, Span::new(0., 24., " px"), cx, |me, v, _, _| me.prefs.gap = v)),
        ];
        if bucket { v.push(w(self.bar("studio-grow", tr("Grow"), p.grow, Span::new(0., 12., " px"), cx, |me, v, _, _| me.prefs.grow = v))); }
        v.push(div().flex_none().child(self.switch("studio-touching", tr("Touching only"), p.touching, cx, |me, on, _| me.prefs.touching = on)).into_any_element());
        v.push(div().flex_none().child(self.switch("studio-all", tr("All layers"), p.all_layers, cx, |me, on, _| me.prefs.all_layers = on)).into_any_element());
        v
    }
    /// What pulling at moved pixels does.
    pub(super) fn pulls_choice(&self, id: &'static str, cx: &mut Context<Self>) -> Div {
        const ALL: [Pulls; 3] = [Pulls::Whole, Pulls::Corners, Pulls::Net];
        self.choose(id, &[("", tr("Resize")), ("", tr("Perspective")), ("", tr("Warp"))], ALL.iter().position(|p| *p == self.pulls).unwrap_or(0), cx, |me, i, cx| me.set_pulls(ALL[i], cx))
    }
    /// Turning and mirroring what is moved.
    pub(super) fn move_buttons(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        use std::f32::consts::FRAC_PI_2;
        let b = |id: &'static str, icon: &str, tip: &str, m: Affine| self.tool_button(id, icon, tip, None, false, TipSide::Below).on_click(cx.listener(move |me, _, _, cx| me.carry_by(m, cx))).into_any_element();
        vec![b("studio-flip-h", "studio/flip-h", tr("Flip sideways"), Affine::scale(-1., 1.)), b("studio-flip-v", "studio/flip-v", tr("Flip upside down"), Affine::scale(1., -1.)),
            b("studio-left", "studio/turn-left", tr("Turn left 90°"), Affine::turn(-FRAC_PI_2)), b("studio-right", "studio/turn-right", tr("Turn right 90°"), Affine::turn(FRAC_PI_2))]
    }

    /// The tab with everything of the brush in the hand.
    pub(super) fn brush_tab(&mut self, cx: &mut Context<Self>) -> Div {
        let t = self.brush_tool();
        let b = self.brush_of(t).clone();
        let changed = prefs::Kit::original(&b.id).is_some_and(|o| o != b);
        let mine = !prefs::Kit::builtin(&b.id);
        let shot = self.shots.of(&b);
        macro_rules! bar { ($id:literal, $name:expr, $span:expr, $f:ident) => { self.bar(concat!("studio-b-", $id), $name, b.$f, $span, cx, move |me, v, _, _| me.brush_mut(t).$f = v) }; (inv $id:literal, $name:expr, $f:ident) => { self.bar(concat!("studio-b-", $id), $name, 1. - b.$f, Span::PERCENT, cx, move |me, v, _, _| me.brush_mut(t).$f = 1. - v) }; }
        let p = Span::PERCENT;
        let tips: Vec<(&str, &str)> = vec![("", tr("Round")), ("", tr("Flat")), ("", tr("Bristle")), ("", tr("Pixel"))];
        let grains: Vec<(&str, &str)> = vec![("", tr("None")), ("", tr("Paper")), ("", tr("Canvas")), ("", tr("Rough"))];
        let part = |s: &str| heading(s.to_string()).pt(px(6.));
        let d = div().flex().flex_col().gap(px(5.))
            .child(div().h(px(52.)).rounded(px(9.)).bg(design::alpha(color::foreground(), 0.04)).flex().items_center().justify_center().children(shot.map(|im| img(ImageSource::Render(im)).w(px(170.)).h(px(42.)).object_fit(ObjectFit::Contain))))
            .child(div().flex().items_center().gap(px(4.)).child(div().flex_1().truncate().font_weight(FontWeight::MEDIUM).text_size(px(12.5)).child(names::brush(&b)))
                .when(changed, |d| d.child(self.mini("studio-b-reset", "restore", tr("As it came"), false).on_click(cx.listener(move |me, _, _, cx| { let id = me.brush_of(t).id.clone(); if let Some(o) = prefs::Kit::original(&id) { *me.brush_mut(t) = o; } me.show(cx); }))))
                .child(self.mini("studio-b-copy", "copy", tr("Keep as a brush of mine"), false).on_click(cx.listener(move |me, _, _, cx| me.copy_brush(t, cx))))
                .when(mine, |d| d.child(self.mini("studio-b-bin", "bin", tr("Delete this brush"), false).on_click(cx.listener(move |me, _, _, cx| { let id = me.brush_of(t).id.clone(); me.prefs.kit.brushes.retain(|b| b.id != id); me.prefs.kit.mend(); me.show(cx); })))))
            .child(bar!("size", tr("Size"), SIZE, size)).child(bar!("hard", tr("Hardness"), p, hardness)).child(bar!("opacity", tr("Opacity"), p, opacity)).child(bar!("flow", tr("Flow"), p, flow)).child(bar!("smooth", tr("Smoothing"), p, smooth))
            .child(part(tr("Pressure changes"))).child(bar!(inv "p-size", tr("Size"), size_min)).child(bar!(inv "p-opacity", tr("Opacity"), opacity_min)).child(bar!(inv "p-flow", tr("Flow"), flow_min)).child(bar!("tilt", tr("Tilt"), p, tilt));
        if b.act != Act::Paint { return d.when(b.act == Act::Smudge, |d| d.child(bar!("drag", tr("Carry"), p, drag))) }
        d.child(part(tr("Tip"))).child(self.choose("studio-b-tip", &tips, b.tip as usize, cx, move |me, i, _| me.brush_mut(t).tip = [Tip::Round, Tip::Flat, Tip::Bristle, Tip::Pixel][i]))
            .child(bar!("round", tr("Roundness"), Span { min: 0.05, ..p }, round)).child(bar!("angle", tr("Angle"), Span::new(-180., 180., "°"), angle)).child(bar!("spacing", tr("Spacing"), Span { min: 0.01, max: 3., ..p }.fine(2.), spacing))
            .child(self.switch("studio-b-follow", tr("Turns with the stroke"), b.follow, cx, move |me, on, _| me.brush_mut(t).follow = on))
            .child(part(tr("Ends"))).child(bar!("in", tr("Thin start"), Span::new(0., 20., "×").fine(2.).digits(1), taper_in)).child(bar!("out", tr("Thin end"), Span::new(0., 20., "×").fine(2.).digits(1), taper_out))
            .child(part(tr("Texture"))).child(self.choose("studio-b-grain", &grains, b.grain as usize, cx, move |me, i, _| { let b = me.brush_mut(t); b.grain = [Grain::None, Grain::Paper, Grain::Canvas, Grain::Rough][i]; if i > 0 && b.grain_strength == 0. { b.grain_strength = 0.6; } }))
            .child(bar!("g-strength", tr("Strength"), p, grain_strength)).child(bar!("g-scale", tr("Grain size"), Span::new(0.3, 6., "×").fine(1.6).digits(1), grain_scale))
            .child(part(tr("Chance"))).child(bar!("j-size", tr("Size"), p, size_jitter)).child(bar!("j-angle", tr("Angle"), p, angle_jitter)).child(bar!("j-place", tr("Scatter"), Span { max: 3., ..p }, scatter)).child(bar!("j-colour", tr("Colour"), p, color_jitter))
            .child(part(tr("Paint"))).child(bar!("mix", tr("Mixes with what is under it"), p, mix)).child(bar!("edge", tr("Watercolour edge"), p, edge))
    }
    fn copy_brush(&mut self, t: Tool, cx: &mut Context<Self>) {
        let b = self.brush_of(t).clone();
        let base = names::brush(&b);
        let name = (2..).map(|i| format!("{base} {i}")).find(|n| !self.prefs.kit.brushes.iter().any(|b| b.name == *n)).unwrap_or(base);
        let id = format!("my-{}", uuid::Uuid::new_v4().simple());
        let i = self.prefs.kit.brushes.iter().position(|x| x.id == b.id).unwrap_or(0);
        self.prefs.kit.brushes.insert(i + 1, Brush { id: id.clone(), name, ..b });
        self.prefs.pick(t, &id);
        self.show(cx);
    }

    fn brushes_popup(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.brush_tool();
        let now = self.brush_of(t).id.clone();
        let mut groups: Vec<(&str, Vec<Brush>)> = Brush::builtin().into_iter().map(|(g, v)| (g, v.into_iter().filter_map(|b| self.prefs.kit.brush(&b.id).cloned()).collect())).collect();
        let mine: Vec<Brush> = self.prefs.kit.brushes.iter().filter(|b| !prefs::Kit::builtin(&b.id)).cloned().collect();
        if !mine.is_empty() { groups.insert(0, ("", mine)); }
        // the tool's own kind first; a brush of another kind takes its tool with it
        let kind = |b: &Brush| match b.act { Act::Erase => Tool::Eraser, Act::Paint => Tool::Brush, _ => Tool::Blend };
        groups.sort_by_key(|(_, v)| v.first().is_none_or(|b| kind(b) != t));
        let mut list = div().flex().flex_col().gap(px(10.));
        for (g, v) in groups {
            let cards: Vec<AnyElement> = v.into_iter().map(|b| {
                let shot = self.shots.of(&b);
                let (on, id, to) = (b.id == now, b.id.clone(), kind(&b));
                div().id(SharedString::from(format!("studio-pick-{}", b.id))).w(px(150.)).h(px(62.)).rounded(px(10.)).border_1().border_color(if on { color::primary() } else { color::border() }).when(on, |d| d.bg(design::alpha(color::primary(), 0.12))).hover(|s| s.bg(design::alpha(color::foreground(), 0.05))).flex().flex_col().items_center().justify_center().gap(px(2.)).cursor_control()
                    .children(shot.map(|im| img(ImageSource::Render(im)).w(px(132.)).h(px(32.)).object_fit(ObjectFit::Contain)))
                    .child(div().max_w(px(140.)).truncate().text_size(px(11.5)).text_color(if on { color::foreground() } else { color::muted_foreground() }).child(names::brush(&b)))
                    .on_click(cx.listener(move |me, _, _, cx| { me.prefs.pick(to, &id); if me.tool != Tool::Shape || to != Tool::Brush { me.tool = to; } me.pop = None; me.show(cx); })).into_any_element()
            }).collect();
            list = list.child(div().flex().flex_col().gap(px(6.)).child(heading(names::brush_group(g))).child(div().flex().flex_wrap().gap(px(6.)).children(cards)));
        }
        self.popup("studio-brushes", 338., cx).padded().fit(520.).child(list).into_any_element()
    }
    fn pressure_popup(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.prefs.clone();
        let curve = canvas(|_, _, _| {}, move |b, _, window, _| {
            let mut l = PathBuilder::stroke(px(2.));
            for i in 0..=40 { let t = i as f32 / 40.; let q = b.origin + point(b.size.width * t, b.size.height * (1. - p.press(t))); if i == 0 { l.move_to(q) } else { l.line_to(q) } }
            if let Ok(l) = l.build() { window.paint_path(l, color::primary()); }
        }).size_full();
        self.popup("studio-feel", 260., cx).padded().child(heading(tr("How the pen feels")))
            .child(div().h(px(90.)).p(px(8.)).rounded(px(9.)).bg(design::alpha(color::foreground(), 0.05)).child(curve))
            .child(self.bar("studio-feel-bar", if self.prefs.feel < -0.02 { tr("Soft") } else if self.prefs.feel > 0.02 { tr("Firm") } else { tr("Natural") }, self.prefs.feel, Span { min: -1., ..Span::PERCENT }, cx, |me, v, _, _| me.prefs.feel = v))
            .child(self.press_test(cx))
            .child(div().flex().flex_col()
                .child(self.switch("studio-mouse-p", tr("A mouse's speed makes its pressure"), self.prefs.mouse_pressure, cx, |me, on, _| me.prefs.mouse_pressure = on))
                .child(self.switch("studio-snap", tr("Hold still to straighten a shape"), self.prefs.snap, cx, |me, on, _| me.prefs.snap = on))
                .child(self.switch("studio-finger", tr("Fingers draw too"), self.prefs.finger_draws, cx, |me, on, _| me.prefs.finger_draws = on)))
            .into_any_element()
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
    fn mirror_popup(&self, cx: &mut Context<Self>) -> AnyElement {
        let now = self.s().mirror;
        let (cx0, cy0) = (self.s().doc.w as f32 / 2., self.s().doc.h as f32 / 2.);
        let n = if let Mirror::Round { n, .. } = now { n as f32 } else { 6. };
        let kinds = [(tr("Off"), Mirror::Off), (tr("Left and right"), Mirror::Upright(cx0)), (tr("Up and down"), Mirror::Level(cy0)), (tr("Four ways"), Mirror::Both(cx0, cy0)), (tr("Round@@around"), Mirror::Round { x: cx0, y: cy0, n: n as u32 })];
        let mut m = self.popup("studio-mirrors", 300., cx).menu().child(div().px(px(8.)).pt(px(4.)).child(heading(tr("Symmetry"))));
        for (i, (name, k)) in kinds.into_iter().enumerate() { m = m.child(design::MenuItem::new(("studio-mirror-kind", i)).label(name).checked(std::mem::discriminant(&k) == std::mem::discriminant(&now)).on_click(cx.listener(move |me, _, _, cx| { me.sm().mirror = k; if !matches!(k, Mirror::Round { .. }) { me.pop = None; } me.show(cx); }))); }
        if matches!(now, Mirror::Round { .. }) { m = m.child(div().px(px(8.)).py(px(4.)).child(self.bar("studio-mirror-n", tr("Parts"), n, Span::new(2., 24., ""), cx, move |me, v, _, _| me.sm().mirror = Mirror::Round { x: cx0, y: cy0, n: v as u32 }))); }
        // lines to draw by
        const NETS: [Net; 4] = [Net::Off, Net::Squares, Net::Isometric, Net::Perspective];
        let g = self.s().guide.clone();
        let (w, h) = (cx0 * 2., cy0 * 2.);
        let mut d = div().px(px(8.)).py(px(4.)).flex().flex_col().gap(px(6.)).child(heading(tr("Guide lines")))
            .child(self.choose("studio-guide", &[("", tr("None@@lines")), ("", tr("Grid@@lines")), ("", tr("Isometric")), ("", tr("Perspective"))], NETS.iter().position(|n| *n == g.net).unwrap_or(0), cx, move |me, i, _| {
                let g = &mut me.sm().guide;
                g.net = NETS[i];
                if g.net == Net::Perspective && g.vanish.is_empty() { g.vanish = Guide::points_for(1, w, h); }
            }));
        if matches!(g.net, Net::Squares | Net::Isometric) { d = d.child(self.bar("studio-guide-step", tr("Spacing"), g.step, Span::new(10., 600., " px").fine(1.6), cx, |me, v, _, _| me.sm().guide.step = v)); }
        if g.net == Net::Perspective {
            d = d.child(self.choose("studio-vanish", &[("", tr("1 point")), ("", tr("2 points")), ("", tr("3 points"))], g.vanish.len().clamp(1, 3) - 1, cx, move |me, i, _| me.sm().guide.vanish = Guide::points_for(i + 1, w, h)))
                .child(div().text_size(px(11.5)).whitespace_normal().text_color(color::muted_foreground()).child(tr("The points are pulled with the hand (H)")));
        }
        if g.net != Net::Off { d = d.child(self.switch("studio-leads", tr("Strokes follow the lines"), g.leads, cx, |me, on, _| me.sm().guide.leads = on)); }
        m.child(design::MenuSeparator::new()).child(d).into_any_element()
    }
    /// What one reaches for most, at the pointer: the last colours, the brushes used, size, undo.
    fn quick(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = self.brush_tool();
        let b = self.brush_of(t).clone();
        let picker = self.picker(picker::Target::Pen, 120., false, window, cx);
        let w = cx.weak_entity();
        let run = |d: Do| on(&w, move |me, _: &ClickEvent, window, cx| me.run(d, window, cx));
        self.popup("studio-quick", 236., cx).p(px(12.)).flex().flex_col().gap(px(10.)).child(picker)
            .child(self.bar("studio-q-size", tr("Size"), b.size, SIZE, cx, move |me, v, _, _| me.brush_mut(t).size = v))
            .child(self.bar("studio-q-opacity", tr("Opacity"), b.opacity, Span::PERCENT, cx, move |me, v, _, _| me.brush_mut(t).opacity = v.max(0.01)))
            .child(div().flex().justify_between()
                .children(TOOLS.iter().take(4).enumerate().map(|(i, (t, icon, name, key))| { let t = *t; self.tool_button(("studio-q-tool", i), icon, tr(name), Some(key), self.tool == t, TipSide::Below).on_click(cx.listener(move |me, _, _, cx| { me.pop = None; me.set_tool(t, cx); })) }))
                .child(self.tool_button("studio-q-undo", "arrow-undo", tr("Undo"), Some("Ctrl+Z"), false, TipSide::Below).on_click(run(Do::Undo)))
                .child(self.tool_button("studio-q-flip", "studio/flip-h", tr("See it mirrored"), None, self.view.flip, TipSide::Below).on_click(run(Do::Flip))))
            .into_any_element()
    }
    fn import_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let w = cx.weak_entity();
        let item = |id: &'static str, icon: &str, name: &str, say: &str, d: Do| design::MenuItem::new(id).icon(icon.to_string()).label(name.to_string()).description(say.to_string()).on_click(on(&w, move |me, _: &ClickEvent, window, cx| me.run(d, window, cx)));
        self.popup("studio-import-menu", 320., cx).menu()
            .child(item("im-trace", "studio/trace", tr("Picture to trace…"), tr("Faint under your drawing, never exported"), Do::Trace))
            .child(item("im-ref", "studio/target", tr("Reference window…"), tr("Floats by the canvas; zoom it, pick its colours"), Do::Reference))
            .child(item("im-picture", "studio/picture", tr("Picture…"), tr("Into the drawing, as a layer"), Do::Picture))
            .child(design::MenuSeparator::new())
            .child(item("im-model", "studio/cube", tr("3D model…"), tr("PMX, VRM, GLB, FBX, OBJ or a zip: pose it, draw over it"), Do::Model))
            .child(item("im-doll", "studio/person", tr("3D figure"), tr("A mannequin to pose"), Do::Doll))
            .child(design::MenuSeparator::new())
            .child(item("im-pdf", "studio/pdf", tr("PDF…"), tr("Draw on each of its pages"), Do::Pdf))
            .into_any_element()
    }
    fn canvas_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let w = cx.weak_entity();
        let item = |id: &'static str, icon: &str, name: &str, d: Do| design::MenuItem::new(id).icon(icon.to_string()).label(name.to_string()).on_click(on(&w, move |me, _: &ClickEvent, window, cx| me.run(d, window, cx)));
        self.popup("studio-page-menu", 250., cx).menu()
            .child(item("cv-size", "studio/fit", tr("Canvas size…"), Do::CanvasSize)).child(item("cv-scale", "studio/picture", tr("Picture size…"), Do::PictureSize))
            .when(self.s().selection.is_some(), |m| m.child(item("cv-crop", "studio/select", tr("Crop to the selection"), Do::Crop)))
            .child(design::MenuSeparator::new())
            .child(item("cv-left", "studio/turn-left", tr("Turn the canvas left"), Do::TurnLeft)).child(item("cv-right", "studio/turn-right", tr("Turn the canvas right"), Do::TurnRight))
            .child(item("cv-mirror", "studio/flip-h", tr("Mirror the canvas"), Do::MirrorCanvas))
            .child(design::MenuSeparator::new())
            .child(item("cv-page", "plus", tr("Add a page"), Do::NewPage))
            .when(self.pages.len() > 1, |m| m.child(item("cv-page-bin", "bin", tr("Delete this page"), Do::DeletePage)))
            .into_any_element()
    }
    fn export_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let w = cx.weak_entity();
        let item = |id: &'static str, icon: &str, name: &str, say: &str, d: Do| design::MenuItem::new(id).icon(icon.to_string()).label(name.to_string()).description(say.to_string()).on_click(on(&w, move |me, _: &ClickEvent, window, cx| me.run(d, window, cx)));
        self.popup("studio-export-menu", 300., cx).menu()
            .child(item("ex-png", "studio/picture", "PNG…", tr("Keeps what is clear"), Do::ExportPng)).child(item("ex-jpg", "studio/picture", "JPG…", tr("Smaller, to share"), Do::ExportJpg))
            .child(item("ex-pdf", "studio/pdf", "PDF…", tr("Every page"), Do::ExportPdf)).child(item("ex-ora", "studio/layers", tr("OpenRaster copy…"), tr("With its layers, for Krita and others"), Do::ExportOra))
            .child(design::MenuSeparator::new()).child(item("ex-copy", "copy", tr("Copy the picture"), tr("To paste anywhere"), Do::CopyAll))
            .into_any_element()
    }
}
const FORMS: [(Form, &str, &str); 7] = [(Form::Line, "shape-line", "Line"), (Form::Arrow, "studio/arrow", "Arrow"), (Form::Rect, "shape-square", "Rectangle"), (Form::Ellipse, "shape-circle", "Ellipse"), (Form::Triangle, "studio/triangle", "Triangle"), (Form::Diamond, "diamond", "Diamond"), (Form::Star, "star", "Star")];
fn hint(s: &str) -> Div { div().min_w_0().truncate().text_size(px(12.)).text_color(color::muted_foreground()).child(s.to_string()) }

/// Zoom, turn and pages, floating at the bottom.
pub fn footer(me: &StudioView, cx: &mut Context<StudioView>) -> impl IntoElement + use<> {
    let b = |id: &'static str, icon: &str, tip: &str, d: Do| me.mini(id, icon, tip, false).on_click(cx.listener(move |me, _, window, cx| me.run(d, window, cx)));
    let line = || div().w(px(1.)).h(px(16.)).mx(px(3.)).bg(color::border());
    let turned = me.view.angle.abs() > 0.002;
    let n = me.pages.len();
    let say = |id: &'static str, s: String, w: f32| div().id(id).min_w(px(w)).h(px(26.)).px(px(6.)).rounded(px(7.)).flex().items_center().justify_center().text_size(px(12.)).cursor_control().hover(|s| s.bg(design::alpha(color::foreground(), 0.08))).child(s);
    div().absolute().bottom(px(12.)).left_0().right_0().flex().justify_center().child(eat(div().id("studio-footer")).relative().occlude().h(px(36.)).px(px(5.)).flex().items_center().gap(px(1.)).rounded_full().bg(color::popover()).shadow(design::shadow::popover())
        .child(me.hole())
        .when(n > 1, |d| d.child(b("studio-prev", "chevron-left", tr("Previous page (PageUp)"), Do::PrevPage)).child(say("studio-page", format!("{} / {n}", me.at + 1), 44.)).child(b("studio-next", "chevron-right", tr("Next page (PageDown)"), Do::NextPage)).child(line()))
        .child(b("studio-out", "minus", tr("Smaller (Ctrl −)"), Do::ZoomOut))
        .child(say("studio-zoom", format!("{:.0}%", me.view.zoom * 100.), 50.).tip_label(tr("Real size (Ctrl+1)").to_string(), TipSide::Above).on_click(cx.listener(|me, _, window, cx| me.run(Do::Real, window, cx))))
        .child(b("studio-in", "plus", tr("Larger (Ctrl +)"), Do::ZoomIn))
        .child(b("studio-fit", "studio/fit", tr("Fit the window (Ctrl+0)"), Do::Fit))
        .child(line())
        .child(me.mini("studio-view-flip", "studio/flip-h", tr("See it mirrored (Y)"), me.view.flip).on_click(cx.listener(|me, _, window, cx| me.run(Do::Flip, window, cx))))
        .when(turned, |d| d.child(say("studio-angle", format!("{:.0}°", me.view.angle.to_degrees()), 40.).tip_label(tr("Turn it straight (R)").to_string(), TipSide::Above).on_click(cx.listener(|me, _, window, cx| me.run(Do::Straight, window, cx)))))
        .when(me.alone, |d| d.child(line()).child(b("studio-back", "studio/full", tr("Show the tools (Tab)"), Do::Alone))))
}

/// The popup that is open.
pub fn popups(me: &mut StudioView, window: &mut Window, cx: &mut Context<StudioView>) -> Option<AnyElement> {
    let pop = me.pop.clone()?;
    let el = match &pop {
        Pop::Brushes => me.brushes_popup(cx), Pop::Pressure => me.pressure_popup(cx), Pop::Mirror => me.mirror_popup(cx), Pop::Blend(id) => me.blend_menu(*id, cx), Pop::Effects(id) => me.effects_menu(*id, cx),
        Pop::AddLayer => me.add_menu(cx), Pop::LayerMenu(id, _) => me.layer_menu(*id, cx), Pop::Import => me.import_menu(cx), Pop::Canvas => me.canvas_menu(cx), Pop::Export => me.export_menu(cx), Pop::Quick(_) => me.quick(window, cx),
        Pop::PoseAdd => me.pose_add_popup(cx), Pop::PosePack => me.pose_pack_popup(cx), Pop::PoseAbout => me.pose_about_popup(cx), Pop::PoseMenu(_) => me.pose_menu(cx),
        Pop::Color(t) => { let (t, alpha) = (*t, !matches!(t, picker::Target::Paper)); let p = me.picker(t, 140., alpha, window, cx); me.popup("studio-colour", 236., cx).p(px(12.)).child(p).into_any_element() }
    };
    let (pos, corner) = match &pop {
        Pop::Quick(p) | Pop::LayerMenu(_, p) | Pop::PoseMenu(p) => (design::menu::at_pointer(*p), Anchor::TopLeft),
        _ => {
            let b = me.marks.borrow().get(&me.pop_from).copied().unwrap_or_default();
            // from the right panel it opens beside it, over the canvas
            let beside = b.left() > me.bounds.right() && matches!(pop, Pop::Color(_) | Pop::Effects(_) | Pop::PoseAdd | Pop::PoseAbout);
            if beside { (point(me.bounds.right() - px(8.), b.top() - px(8.)), Anchor::TopRight) } else { design::hang(b, if b.left() > me.bounds.center().x { design::Align::End } else { design::Align::Start }, None) }
        }
    };
    Some(deferred(anchored().position(pos).anchor(corner).snap_to_window_with_margin(design::menu::margin()).child(el)).with_priority(1).into_any_element())
}
