//! The drawing room: the bar on top, the two sliders at the side, and the panels they open.
//! One panel is open at a time (`Base`); what is chosen in it can open a small menu over it (`Pop`).

use super::pieces::Span;
use super::*;
use crate::design::{self, color};
use crate::ui::{TipSide, TitleBarExt};
use keys::Do;
use moon_draw::brush::SIZES;
use moon_draw::geom::Affine;
use moon_draw::guide::{Guide, Net};
use moon_draw::stroke::Mirror;

pub const TOP_H: f32 = 48.;
/// The sliders' strip, and how far it stands from the edge.
const SIDE_W: f32 = 48.;
const OFF: f32 = 8.;

pub const SIZE: Span = Span::new(SIZES.0, SIZES.1, " px").fine(3.).digits(1);

/// The panel that is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base { Library, Brush, Colour, Layers, Actions, Adjust, Size, Effects, Guide, Models }
impl Base {
    fn size(self) -> (f32, f32) { match self { Base::Library => (460., 640.), Base::Brush => (500., 640.), Base::Colour => (298., 720.), Base::Layers => (318., 640.), Base::Actions => (356., 680.), Base::Adjust => (432., 680.), Base::Size => (264., 560.), Base::Effects => (300., 600.), Base::Guide => (312., 560.), Base::Models => (520., 660.) } }
    /// Opened by a button of the bar, it hangs under it.
    fn from(self) -> &'static str { match self { Base::Library | Base::Brush => "room-library", Base::Colour => "room-colour", Base::Layers | Base::Effects => "room-layers", Base::Actions | Base::Guide | Base::Models => "room-actions", Base::Adjust => "room-adjust", Base::Size => "room-size" } }
}

/// The colour in the hand on its way to the canvas.
#[derive(Clone)]
pub struct Drop3(pub [u8; 3]);
pub struct DropGhost([u8; 3]);
impl Render for DropGhost { fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement { div().size(px(34.)).rounded_full().border_2().border_color(white()).bg(hue_color(self.0)).shadow(design::shadow::popover()) } }

pub fn top(me: &mut StudioView, _: &mut Window, cx: &mut Context<StudioView>) -> impl IntoElement + use<> {
    let base = me.base;
    let b = |id: &'static str, icon: &str, tip: &str, keys: Option<&str>, on: bool| me.tool_button(id, icon, tip, keys, on, TipSide::Below).relative().child(me.mark(id));
    let open = |b: Base| cx.listener(move |me, _: &ClickEvent, _, cx| me.toggle(b, cx));
    let tool = |t: Tool| cx.listener(move |me, _: &ClickEvent, _, cx| me.tool_pressed(t, cx));
    let set = |t: Tool| cx.listener(move |me, _: &ClickEvent, _, cx| { me.base = None; me.set_tool(if me.tool == t { Tool::Brush } else { t }, cx) });
    let marquee = match me.prefs.marquee { Marquee::Rect => "studio/select", Marquee::Ellipse => "studio/select-round", Marquee::Lasso => "lasso", Marquee::Wand => "studio/wand" };
    let gallery = div().id("room-gallery").h(px(34.)).pl(px(6.)).pr(px(12.)).rounded(px(9.)).flex().items_center().gap(px(4.)).font_weight(FontWeight::MEDIUM).cursor_control().hover(|s| s.bg(design::alpha(color::foreground(), 0.08))).child(design::icon("chevron-left", 18., color::foreground())).child(tr("Gallery")).on_click(cx.listener(|_, _, _, cx| cx.emit(StudioEvent::Close)));
    let left = div().flex_none().flex().items_center().gap(px(3.)).child(gallery)
        .child(b("room-actions", "studio/wrench", tr("Actions: add, canvas, share, settings"), None, matches!(base, Some(Base::Actions | Base::Guide | Base::Models))).on_click(open(Base::Actions)))
        .child(b("room-adjust", "studio/magic", tr("Adjustments and effects"), None, base == Some(Base::Adjust) || me.adjusting.is_some()).on_click(open(Base::Adjust)))
        .child(b("room-select", marquee, tr("Select"), Some("M"), me.tool == Tool::Select).on_click(set(Tool::Select)))
        .child(b("room-move", "studio/move", tr("Move and transform"), Some("V"), me.tool == Tool::Move).on_click(set(Tool::Move)));
    let pages = (me.pages.len() > 1).then(|| format!("{} / {}", me.at + 1, me.pages.len()));
    let title = div().flex_1().min_w_0().h_full().flex().items_center().justify_center().gap(px(8.)).title_bar().child(div().min_w_0().truncate().text_size(px(12.5)).text_color(color::muted_foreground()).child(me.title.clone())).children(pages.map(|p| div().flex_none().text_size(px(11.5)).text_color(color::muted_foreground()).child(p)));
    let c = me.prefs.color;
    let ring = if base == Some(Base::Colour) { color::primary() } else { design::alpha(color::foreground(), 0.22) };
    let colour = div().id("room-colour").relative().ml(px(5.)).size(px(30.)).rounded_full().border_2().border_color(ring).p(px(2.)).cursor_control().child(div().size_full().rounded_full().bg(hue_color(c))).child(me.mark("room-colour"))
        .tip_label(format!("{} — C", tr("Colour; drag it onto the canvas to fill")), TipSide::Below).on_click(open(Base::Colour)).on_drag(Drop3(c), |c, _, _, cx| { let c = c.0; cx.new(|_| DropGhost(c)) });
    let right = div().flex_none().flex().items_center().gap(px(3.))
        .child(b("room-brush", "studio/brush", tr("Paint; again: the brushes"), Some("B"), me.tool == Tool::Brush).child(me.mark("room-library")).on_click(tool(Tool::Brush)))
        .child(b("room-blend", "studio/smudge", tr("Smudge; again: the brushes"), Some("N"), me.tool == Tool::Blend).on_click(tool(Tool::Blend)))
        .child(b("room-eraser", "eraser", tr("Erase; again: the brushes"), Some("E"), me.tool == Tool::Eraser).on_click(tool(Tool::Eraser)))
        .child(b("room-layers", "studio/layers", tr("Layers"), Some("K"), base == Some(Base::Layers) || (me.prefs.pin_layers && base.is_none())).on_click(open(Base::Layers)))
        .child(colour);
    div().id("studio-topbar").size_full().occlude().flex().items_center().gap(px(6.)).pl(px(8.)).pr(px(if me.whole { crate::ui::header_right_inset() } else { 10. })).bg(color::background()).border_b_1().border_color(color::border())
        .font_family(crate::theme::ui_family()).text_size(px(13.)).text_color(color::foreground())
        .child(left).child(title).child(right)
}

/// Size, what is under the pen, opacity, undo and redo.
pub fn side(me: &mut StudioView, _: &mut Window, cx: &mut Context<StudioView>) -> impl IntoElement + use<> {
    let t = me.brush_tool();
    let b = me.brush_of(t).clone();
    let s = me.s();
    let (undo, redo) = (s.can_undo(), s.can_redo());
    let say = |a: &str, w: Option<&'static str>| match w { Some(w) => format!("{a}: {}", names::step(w)), None => a.to_string() };
    let tip = if me.prefs.lefty { TipSide::Above } else { TipSide::Right };
    let run = |d: Do| cx.listener(move |me, _: &ClickEvent, window, cx| me.run(d, window, cx));
    let h = me.fader_h();
    let marks = me.prefs.sizes.clone();
    let small = |s: String| div().text_size(px(10.5)).text_color(color::muted_foreground()).child(s);
    let number = if b.size < 10. { format!("{:.1}", b.size) } else { format!("{:.0}", b.size) };
    let undo_b = me.tool_button("room-undo", "arrow-undo", &say(tr("Undo"), undo), Some("Ctrl+Z"), false, tip).size(px(32.)).when(undo.is_none(), |d| d.opacity(0.35)).on_click(run(Do::Undo));
    let redo_b = me.tool_button("room-redo", "arrow-redo", &say(tr("Redo"), redo), Some("Ctrl+Y"), false, tip).size(px(32.)).when(redo.is_none(), |d| d.opacity(0.35)).on_click(run(Do::Redo));
    let modify = div().id("room-pick").size(px(30.)).rounded(px(8.)).border_2().border_color(if me.tool == Tool::Picker { color::primary() } else { design::alpha(color::foreground(), 0.28) }).flex().items_center().justify_center().cursor_control().hover(|s| s.bg(design::alpha(color::foreground(), 0.08))).child(design::icon("studio/dropper", 14., color::foreground()))
        .tip_label(format!("{} — I, Alt", tr("Pick a colour from the canvas")), tip).on_click(cx.listener(|me, _, _, cx| { let to = if me.tool == Tool::Picker { me.before_pick } else { Tool::Picker }; me.set_tool(to, cx) }));
    div().id("studio-side").size_full().occlude().flex().flex_col().items_center().justify_between().py(px(8.)).rounded(px(14.)).bg(color::popover()).border_1().border_color(color::border())
        .font_family(crate::theme::ui_family()).text_color(color::foreground())
        .child(div().flex().flex_col().items_center().gap(px(3.)).child(me.fader("room-size-fader", b.size, SIZE, h, &marks, cx, move |me, v, _, _| me.brush_mut(t).size = v))
            .child(small(number).id("room-size").relative().px(px(3.)).py(px(2.)).rounded(px(5.)).cursor_control().hover(|s| s.bg(design::alpha(color::foreground(), 0.1))).child(me.mark("room-size")).tip_label(tr("Exact size, sizes kept").to_string(), tip).on_click(cx.listener(|me, _, _, cx| me.toggle(Base::Size, cx)))))
        .child(modify)
        .child(div().flex().flex_col().items_center().gap(px(3.)).child(me.fader("room-opacity-fader", b.opacity, Span::PERCENT, h, &[], cx, move |me, v, _, _| me.brush_mut(t).opacity = v.max(0.01))).child(small(format!("{:.0}%", b.opacity * 100.))))
        .child(div().flex().flex_col().child(undo_b).child(redo_b))
}

impl StudioView {
    /// Notes where an element is, for the popup it opens.
    pub(super) fn mark(&self, name: impl Into<SharedString>) -> AnyElement { let (m, n) = (self.marks.clone(), name.into()); canvas(move |b, _, _| { m.borrow_mut().insert(n, b); }, |_, _, _, _| {}).absolute().inset_0().into_any_element() }

    fn side_h(&self) -> f32 { (f32::from(self.bounds.size.height) - 2. * OFF).clamp(270., 500.) }
    fn fader_h(&self) -> f32 { ((self.side_h() - 176.) / 2.).max(44.) }
    /// Where the sliders stand over the canvas.
    pub(super) fn side_place(&self) -> Div {
        let h = self.side_h();
        let top = ((f32::from(self.bounds.size.height) - h) / 2.).max(OFF);
        let d = div().absolute().top(px(top)).w(px(SIDE_W)).h(px(h)).occlude().rounded(px(14.)).shadow(design::shadow::sm_rest()).child(self.hole());
        if self.prefs.lefty { d.right(px(OFF)) } else { d.left(px(OFF)) }
    }
    /// What stays open at the right: the figure being posed, what was pinned.
    pub(super) fn docked(&self) -> bool { self.ready() && !self.alone && (self.scene().is_some() || self.prefs.pin_layers || self.prefs.pin_colour) }
    pub(super) fn dock_place(&self) -> Div {
        let d = div().absolute().top(px(OFF)).bottom(px(OFF)).w(px(panel::W)).occlude().rounded(px(14.)).shadow(design::shadow::popover()).child(self.hole()).child(self.mark("dock"));
        if self.prefs.lefty { d.left(px(OFF)) } else { d.right(px(OFF)) }
    }

    pub(super) fn toggle(&mut self, b: Base, cx: &mut Context<Self>) {
        // the press that got here has just shut it
        let shut = self.shut_base.take().is_some_and(|(s, t)| s == b && t.elapsed() < Duration::from_millis(900));
        self.pop = None;
        // the panel is there already
        if b == Base::Layers && self.prefs.pin_layers { self.prefs.pin_layers = false; self.base = None; self.show(cx); return }
        if b == Base::Colour && self.prefs.pin_colour { self.prefs.pin_colour = false; self.base = None; self.show(cx); return }
        self.base = if shut || self.base == Some(b) { None } else { Some(b) };
        self.show(cx);
    }
    /// A painting tool's button: chosen already, it opens the brushes.
    fn tool_pressed(&mut self, t: Tool, cx: &mut Context<Self>) { if self.tool == t { self.toggle(Base::Library, cx) } else { self.base = None; self.set_tool(t, cx) } }

    /// The panel that is open, under its button.
    fn base_el(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let b = self.base?;
        let (w, most) = b.size();
        let room = f32::from(window.viewport_size().height) - TOP_H - 20.;
        let h = most.min(room);
        let body: AnyElement = match b {
            Base::Library => self.library(h, cx).into_any_element(), Base::Brush => self.brush_studio(h, window, cx).into_any_element(), Base::Models => self.models(h, cx).into_any_element(),
            Base::Colour => div().p(px(14.)).child(self.pin_row(tr("Colours"), false, cx)).child(self.colour_panel(window, cx)).into_any_element(),
            Base::Layers => { let l = self.s().layer().cloned(); let list = self.layers(l, window, cx); let tall = self.s().doc.rows(false).len() as f32 * 48. + 200.; div().h(px(h.min(tall))).flex().flex_col().child(list).into_any_element() }
            Base::Actions => self.actions(h, window, cx).into_any_element(), Base::Adjust => self.adjust_list(h, cx).into_any_element(), Base::Size => self.size_panel(cx).into_any_element(),
            Base::Effects => div().p(px(14.)).flex().flex_col().gap(px(10.)).child(self.back_row(tr("Effects"), Base::Layers, cx)).child(self.effects_tab(cx)).into_any_element(),
            Base::Guide => self.guide_panel(cx).into_any_element(),
        };
        let mark = self.marks.borrow().get(b.from()).copied().unwrap_or_default();
        let (pos, corner) = if b == Base::Size { let y = mark.center().y; if self.prefs.lefty { (point(mark.left() - px(14.), y), Anchor::RightCenter) } else { (point(mark.right() + px(14.), y), Anchor::LeftCenter) } }
            else { let end = mark.center().x > window.viewport_size().width / 2.; (point(if end { mark.right() + px(6.) } else { mark.left() - px(6.) }, mark.bottom() + px(9.)), if end { Anchor::TopRight } else { Anchor::TopLeft }) };
        let sheet = eat(div().id("room-base")).w(px(w)).max_h(px(room)).occlude().rounded(px(16.)).bg(color::popover()).shadow(design::shadow::popover()).border_1().border_color(color::border()).overflow_hidden().relative()
            .font_family(crate::theme::ui_family()).text_size(px(13.)).text_color(color::foreground()).child(self.hole()).child(self.mark("base"))
            .on_mouse_down_out(cx.listener(|me, _, _, cx| {
                // a menu opened from it, a slider or a layer in the hand are its own
                if me.pop.is_some() || me.slide.is_some() || me.is_picking() { return }
                if let Some(b) = me.base.take() { me.shut_base = Some((b, Instant::now())); me.show(cx); }
            }))
            .child(div().id("room-base-scroll").size_full().max_h(px(room)).overflow_y_scroll().child(body));
        Some(deferred(anchored().position(pos).anchor(corner).snap_to_window_with_margin(design::menu::margin()).child(sheet)).with_priority(1).into_any_element())
    }
    pub(super) fn back_row(&self, name: &str, to: Base, cx: &mut Context<Self>) -> Div {
        div().flex().items_center().gap(px(4.)).child(self.mini("room-back", "chevron-left", tr("Back"), false).on_click(cx.listener(move |me, _, _, cx| { me.pop = None; me.base = Some(to); me.show(cx); }))).child(div().flex_1().font_weight(FontWeight::SEMIBOLD).child(name.to_string()))
    }
    /// A panel's name, and the pin that keeps it open.
    pub(super) fn pin_row(&self, name: &str, layers: bool, cx: &mut Context<Self>) -> Div {
        let on = if layers { self.prefs.pin_layers } else { self.prefs.pin_colour };
        div().flex().items_center().pb(px(8.)).child(div().flex_1().font_weight(FontWeight::SEMIBOLD).child(name.to_string()))
            .child(self.mini(("room-pin", layers as usize), if on { "pin-filled" } else { "pin" }, if on { tr("Let it close") } else { tr("Keep it open at the side") }, on).on_click(cx.listener(move |me, _, _, cx| { if layers { me.prefs.pin_layers = !on; } else { me.prefs.pin_colour = !on; } me.base = None; me.show(cx); })))
    }
    fn size_panel(&mut self, cx: &mut Context<Self>) -> Div {
        const QUICK: [f32; 14] = [1., 2., 3., 5., 8., 12., 20., 30., 50., 80., 120., 200., 350., 600.];
        let t = self.brush_tool();
        let b = self.brush_of(t).clone();
        let kept = self.prefs.sizes.iter().any(|s| (s - b.size).abs() < 0.05);
        let one = |id: &'static str, i: usize, v: f32| div().id((id, i)).w(px(44.)).h(px(48.)).rounded(px(9.)).flex().flex_col().items_center().justify_end().gap(px(2.)).pb(px(3.)).cursor_control().bg(design::alpha(if (v - b.size).abs() < 0.05 { color::primary() } else { color::foreground() }, if (v - b.size).abs() < 0.05 { 0.25 } else { 0.04 })).hover(|s| s.bg(design::alpha(color::primary(), 0.16)))
            .child(div().flex_1().flex().items_center().child(div().size(px(v.powf(0.62).clamp(2., 26.))).rounded_full().bg(color::foreground()))).child(div().text_size(px(10.5)).text_color(color::muted_foreground()).child(format!("{v:.0}")));
        div().p(px(14.)).flex().flex_col().gap(px(9.)).child(div().font_weight(FontWeight::SEMIBOLD).child(names::brush(&b)))
            .child(self.bar("room-exact", tr("Size"), b.size, SIZE, cx, move |me, v, _, _| me.brush_mut(t).size = v)).child(self.bar("room-exact-o", tr("Opacity"), b.opacity, Span::PERCENT, cx, move |me, v, _, _| me.brush_mut(t).opacity = v.max(0.01)))
            .child(self.bar("room-exact-s", tr("Smoothing"), b.smooth, Span::PERCENT, cx, move |me, v, _, _| me.brush_mut(t).smooth = v)).child(self.bar("room-exact-w", tr("Pen weight"), self.prefs.weight, Span::PERCENT, cx, |me, v, _, _| me.prefs.weight = v))
            .child(div().text_size(px(11.)).text_color(color::muted_foreground()).child(tr("Double-click a bar to type the number")))
            .child(heading(tr("Quick sizes"))).child(div().flex().flex_wrap().gap(px(4.)).children(QUICK.iter().enumerate().map(|(i, v)| { let v = *v; one("room-quick", i, v).on_click(cx.listener(move |me, _, _, cx| { me.brush_mut(t).size = v; me.show(cx); })) })))
            .child(div().flex().items_center().justify_between().child(heading(tr("Kept"))).child(self.mini("room-keep", if kept { "minus" } else { "plus" }, if kept { tr("Forget this size") } else { tr("Keep this size") }, false).on_click(cx.listener(move |me, _, _, cx| { let v = b.size; if kept { me.prefs.sizes.retain(|s| (s - v).abs() >= 0.05); } else { me.prefs.sizes.push(v); me.prefs.sizes.sort_by(f32::total_cmp); me.prefs.sizes.truncate(10); } me.show(cx); }))))
            .child(div().flex().flex_wrap().gap(px(4.)).children(self.prefs.sizes.clone().into_iter().enumerate().map(|(i, v)| one("room-kept", i, v).on_click(cx.listener(move |me, _, _, cx| { me.brush_mut(t).size = v; me.show(cx); })))))
    }
    /// Mirrors and lines to draw by.
    fn guide_panel(&self, cx: &mut Context<Self>) -> Div {
        let now = self.s().mirror;
        let (cx0, cy0) = (self.s().doc.w as f32 / 2., self.s().doc.h as f32 / 2.);
        let n = if let Mirror::Round { n, .. } = now { n as f32 } else { 6. };
        let kinds = [Mirror::Off, Mirror::Upright(cx0), Mirror::Level(cy0), Mirror::Both(cx0, cy0), Mirror::Round { x: cx0, y: cy0, n: n as u32 }];
        let at = kinds.iter().position(|k| std::mem::discriminant(k) == std::mem::discriminant(&now)).unwrap_or(0);
        let mut d = div().p(px(14.)).flex().flex_col().gap(px(9.)).child(self.back_row(tr("Symmetry and guide lines"), Base::Actions, cx)).child(heading(tr("Symmetry")))
            .child(self.chips("room-mirror", &[tr("Off"), tr("Left and right"), tr("Up and down"), tr("Four ways"), tr("Round@@around")], at, cx, move |me, i, _| me.sm().mirror = kinds[i]));
        if matches!(now, Mirror::Round { .. }) { d = d.child(self.bar("room-mirror-n", tr("Parts"), n, Span::new(2., 24., ""), cx, move |me, v, _, _| me.sm().mirror = Mirror::Round { x: cx0, y: cy0, n: v as u32 })); }
        const NETS: [Net; 4] = [Net::Off, Net::Squares, Net::Isometric, Net::Perspective];
        let g = self.s().guide.clone();
        let (w, h) = (cx0 * 2., cy0 * 2.);
        d = d.child(heading(tr("Guide lines"))).child(self.chips("room-guide", &[tr("None@@lines"), tr("Grid@@lines"), tr("Isometric"), tr("Perspective")], NETS.iter().position(|n| *n == g.net).unwrap_or(0), cx, move |me, i, _| { let g = &mut me.sm().guide; g.net = NETS[i]; if g.net == Net::Perspective && g.vanish.is_empty() { g.vanish = Guide::points_for(1, w, h); } }));
        if matches!(g.net, Net::Squares | Net::Isometric) { d = d.child(self.bar("studio-guide-step", tr("Spacing"), g.step, Span::new(10., 600., " px").fine(1.6), cx, |me, v, _, _| me.sm().guide.step = v)); }
        if g.net == Net::Perspective { d = d.child(self.choose("studio-vanish", &[("", tr("1 point")), ("", tr("2 points")), ("", tr("3 points"))], g.vanish.len().clamp(1, 3) - 1, cx, move |me, i, _| me.sm().guide.vanish = Guide::points_for(i + 1, w, h))).child(div().text_size(px(11.5)).text_color(color::muted_foreground()).child(tr("The points are pulled with the hand (H)"))); }
        d.when(g.net != Net::Off, |d| d.child(self.switch("studio-leads", tr("Strokes follow the lines"), g.leads, cx, |me, on, _| me.sm().guide.leads = on)))
    }

    // ------------------------------------------------------------ the bar below, by what is at work

    pub(super) fn lower(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.read_only || !self.ready() || self.gesture.as_ref().is_some_and(|g| !matches!(g, Gesture::Pose(_) | Gesture::Amount { .. })) { return None }
        let line = || div().w(px(1.)).h(px(20.)).mx(px(3.)).flex_none().bg(color::border());
        let to = cx.weak_entity();
        let b = |id: &'static str, icon: &str, tip: &str, d: Do| self.mini(id, icon, tip, false).size(px(32.)).on_click(on(&to, move |me, _: &ClickEvent, window, cx| me.run(d, window, cx)));
        let w = |b: Stateful<Div>, w: f32| div().w(px(w)).flex_none().child(b);
        let bar = eat(div().id("room-lower")).relative().occlude().p(px(7.)).flex().items_center().gap(px(4.)).rounded(px(16.)).bg(color::popover()).shadow(design::shadow::popover()).border_1().border_color(color::border()).child(self.hole());
        let bar = if let Some((id, i)) = self.adjusting { self.adjust_bar(bar, id, i, cx)? }
        else if self.s().lifted.is_some() {
            bar.child(self.pulls_choice("hud-pulls", cx)).child(line()).children(self.move_buttons(cx)).child(self.mini("move-fit", "studio/fit", tr("Fit the canvas"), false).size(px(32.)).on_click(cx.listener(|me, _, _, cx| me.fit_lifted(cx)))).child(line()).child(b("hud-cancel", "x", tr("Give up (Esc)"), Do::Escape))
                .child(design::Button::primary("hud-ok").sized(design::ButtonSize::Sm).icon("check").label(tr("Done")).on_click(cx.listener(|me, _, window, cx| me.run(Do::Enter, window, cx))))
        } else if self.tool == Tool::Select {
            let kinds = [(Marquee::Wand, "studio/wand", tr("Automatic")), (Marquee::Lasso, "lasso", tr("Freehand")), (Marquee::Rect, "studio/select", tr("Rectangle")), (Marquee::Ellipse, "studio/select-round", tr("Ellipse"))];
            let names: Vec<(&str, &str)> = kinds.iter().map(|k| (k.1, k.2)).collect();
            let at = kinds.iter().position(|k| k.0 == self.prefs.marquee).unwrap_or(0);
            const HOW: [Join; 4] = [Join::New, Join::Add, Join::Cut, Join::Both];
            let how = HOW.iter().position(|j| *j == self.joins).unwrap_or(0);
            let some = self.s().selection.is_some();
            let mut col = div().flex().flex_col().items_center().gap(px(6.)).child(div().flex().items_center().gap(px(6.)).child(self.choose("room-marquee", &names, at, cx, move |me, i, _| me.prefs.marquee = kinds[i].0))
                .child(self.choose("room-join", &[("", tr("New@@selection")), ("", tr("Add")), ("", tr("Take away")), ("", tr("Overlap"))], how, cx, |me, i, _| me.joins = HOW[i])));
            if self.prefs.marquee == Marquee::Wand { let near = self.near_options(false, cx); col = col.child(div().flex().items_center().gap(px(6.)).children(near)); }
            if some { col = col.child(div().flex().items_center().gap(px(1.)).children(self.selection_buttons(cx))); }
            bar.child(col)
        } else if self.tool == Tool::Bucket { let near = self.near_options(true, cx); bar.children(near) }
        else if let Some(at) = self.poured {
            bar.child(w(self.bar("room-pour", tr("Spread@@fill"), self.prefs.tolerance, Span::PERCENT, cx, move |me, v, _, cx| { me.prefs.tolerance = v; me.pour_again(at, cx); }), 260.)).child(self.mini("room-pour-ok", "check", tr("Done"), false).on_click(cx.listener(|me, _, _, cx| { me.poured = None; me.show(cx); })))
        } else if self.tool == Tool::Pose && self.scene().is_some() { self.pose_options(bar, cx) }
        else if self.s().selection.is_some() { bar.children(self.selection_buttons(cx)) }
        else if let Some(s) = &self.shaped {
            const FORMS: [(Form, bool); 9] = [(Form::Line, false), (Form::Arrow, false), (Form::Ellipse, false), (Form::Ellipse, true), (Form::Rect, false), (Form::Rect, true), (Form::Triangle, false), (Form::Diamond, false), (Form::Star, false)];
            let names = [tr("Line"), tr("Arrow"), tr("Ellipse"), tr("Circle"), tr("Rectangle"), tr("Square"), tr("Triangle"), tr("Diamond"), tr("Star")];
            let filled = s.filled;
            bar.child(div().px(px(6.)).flex_none().text_size(px(12.)).text_color(color::muted_foreground()).child(tr("Make it"))).child(self.chips("room-forms", &names, s.form.map_or(99, |f| FORMS.iter().position(|g| *g == f).unwrap_or(99)), cx, |me, i, cx| me.shape_as(Some(FORMS[i]), cx)))
                .child(div().flex_none().child(self.switch("room-filled", tr("Filled"), filled, cx, |me, on, cx| { if let Some(s) = &mut me.shaped { s.filled = on; } let f = me.shaped.as_ref().and_then(|s| s.form); me.shape_as(f, cx); })))
        } else { return None };
        let up = 14.;
        // beside what stands open at the side, over what tells the page's size
        let (near, far) = if self.docked() { (100., panel::W + 2. * OFF) } else { (100., 100.) };
        let (l, r) = if self.prefs.lefty { (far, near) } else { (near, far) };
        Some(div().absolute().bottom(px(up)).left(px(l)).right(px(r)).flex().justify_center().child(bar.max_w_full()).into_any_element())
    }
    fn selection_buttons(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let b = |id: &'static str, icon: &str, tip: &str, d: Do| self.mini(id, icon, tip, false).size(px(32.)).on_click(cx.listener(move |me, _, window, cx| me.run(d, window, cx))).into_any_element();
        vec![b("hud-none", "x", tr("Deselect (Ctrl+D)"), Do::SelectNone), b("hud-invert", "studio/swap", tr("The rest instead (Ctrl+Shift+I)"), Do::Invert), b("hud-grow", "expand", tr("Wider"), Do::Grow), b("hud-shrink", "chevrons-down-up", tr("Narrower"), Do::Shrink), b("hud-soft", "studio/select-round", tr("Softer edge"), Do::Feather),
            b("hud-fill", "studio/bucket", tr("Fill (Alt+Backspace)"), Do::Fill), b("hud-clear", "eraser", tr("Clear (Delete)"), Do::Delete), b("hud-lift", "studio/move", tr("Move and transform (Ctrl+T)"), Do::Transform), b("hud-layer", "studio/layer-add", tr("To a layer of its own (Ctrl+J)"), Do::Duplicate), b("hud-mask", "studio/mask", tr("Into a mask"), Do::Mask)]
    }
    fn near_options(&self, bucket: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let w = |b: Stateful<Div>| div().w(px(132.)).flex_none().child(b).into_any_element();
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
        let b = |id: &'static str, icon: &str, tip: &str, m: Affine| self.mini(id, icon, tip, false).size(px(32.)).on_click(cx.listener(move |me, _, _, cx| me.carry_by(m, cx))).into_any_element();
        vec![b("studio-flip-h", "studio/flip-h", tr("Flip sideways"), Affine::scale(-1., 1.)), b("studio-flip-v", "studio/flip-v", tr("Flip upside down"), Affine::scale(1., -1.)),
            b("studio-left", "studio/turn-left", tr("Turn left 90°"), Affine::turn(-FRAC_PI_2)), b("studio-right", "studio/turn-right", tr("Turn right 90°"), Affine::turn(FRAC_PI_2))]
    }
    /// How large or strong the brush gets, shown beside the slider while it is pulled.
    pub(super) fn bubble(&self) -> Option<AnyElement> {
        let s = self.slide.as_ref()?;
        let size = s.id == "room-size-fader" || s.id == "room-exact";
        if !size && s.id != "room-opacity-fader" { return None }
        let b = self.brush_of(self.brush_tool());
        let d = (b.size * self.view.zoom / self.scale).clamp(1., 700.);
        let mut c = hue_color(self.prefs.color);
        c.a = b.opacity;
        const BOX: f32 = 150.;
        let el = div().absolute().top(px((f32::from(self.bounds.size.height) - BOX) / 2.)).w(px(BOX)).h(px(BOX)).rounded(px(18.)).overflow_hidden().bg(color::popover()).shadow(design::shadow::popover()).border_1().border_color(color::border()).flex().items_center().justify_center()
            .child(div().flex_none().size(px(d)).rounded_full().border_1().border_color(design::alpha(color::foreground(), 0.4)).bg(c))
            .child(div().absolute().bottom(px(8.)).px(px(8.)).py(px(2.)).rounded_full().bg(color::popover()).text_size(px(12.5)).font_weight(FontWeight::MEDIUM).child(if size { SIZE.text(b.size) } else { Span::PERCENT.text(b.opacity) }));
        let x = px(OFF + SIDE_W + 12.);
        Some(if self.prefs.lefty { el.right(x) } else { el.left(x) }.into_any_element())
    }
    /// What one reaches for most, at the pointer: colours, brushes used last, undo.
    fn quick(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = self.brush_tool();
        let used: Vec<Brush> = self.prefs.used.iter().filter_map(|id| self.prefs.kit.brush(id).cloned()).take(6).collect();
        let picker = self.picker(picker::Target::Pen, 120., false, window, cx);
        let to = cx.weak_entity();
        let run = |d: Do| on(&to, move |me, _: &ClickEvent, window, cx| me.run(d, window, cx));
        let now = self.brush_of(t).id.clone();
        let cards: Vec<AnyElement> = used.into_iter().enumerate().map(|(i, b)| { let shot = self.shots.of(&b); let id = b.id.clone(); div().id(("quick-brush", i)).w(px(66.)).h(px(40.)).rounded(px(8.)).flex().items_center().justify_center().cursor_control().bg(design::alpha(if b.id == now { color::primary() } else { color::foreground() }, if b.id == now { 0.2 } else { 0.05 })).children(shot.map(|im| img(ImageSource::Render(im)).w(px(58.)).h(px(26.)).object_fit(ObjectFit::Contain))).tip_label(names::brush(&b), TipSide::Below).on_click(cx.listener(move |me, _, _, cx| { me.pop = None; me.pick_brush(&id, cx); })).into_any_element() }).collect();
        self.popup("studio-quick", 236., cx).p(px(12.)).flex().flex_col().gap(px(10.)).child(picker).child(div().flex().flex_wrap().gap(px(6.)).children(cards))
            .child(div().flex().justify_between()
                .child(self.tool_button("q-fill", "studio/bucket", tr("Bucket"), Some("G"), self.tool == Tool::Bucket, TipSide::Below).on_click(cx.listener(|me, _, _, cx| { me.pop = None; me.set_tool(Tool::Bucket, cx); })))
                .child(self.tool_button("q-hand", "hand", tr("Move the page"), Some("H"), self.tool == Tool::Hand, TipSide::Below).on_click(cx.listener(|me, _, _, cx| { me.pop = None; me.set_tool(Tool::Hand, cx); })))
                .child(self.tool_button("studio-q-undo", "arrow-undo", tr("Undo"), Some("Ctrl+Z"), false, TipSide::Below).on_click(run(Do::Undo)))
                .child(self.tool_button("studio-q-redo", "arrow-redo", tr("Redo"), Some("Ctrl+Y"), false, TipSide::Below).on_click(run(Do::Redo)))
                .child(self.tool_button("studio-q-flip", "studio/flip-h", tr("See it mirrored"), Some("Y"), self.view.flip, TipSide::Below).on_click(run(Do::Flip))))
            .into_any_element()
    }
}

/// Zoom, turn and pages, small in the corner.
pub fn footer(me: &StudioView, cx: &mut Context<StudioView>) -> impl IntoElement + use<> {
    let b = |id: &'static str, icon: &str, tip: &str, d: Do| me.mini(id, icon, tip, false).size(px(24.)).on_click(cx.listener(move |me, _, window, cx| me.run(d, window, cx)));
    let line = || div().w(px(1.)).h(px(14.)).mx(px(2.)).bg(color::border());
    let turned = me.view.angle.abs() > 0.002;
    let n = me.pages.len();
    let say = |id: &'static str, s: String, w: f32| div().id(id).min_w(px(w)).h(px(24.)).px(px(4.)).rounded(px(7.)).flex().items_center().justify_center().text_size(px(11.5)).cursor_control().hover(|s| s.bg(design::alpha(color::foreground(), 0.08))).child(s);
    let up = 10.;
    let d = div().absolute().bottom(px(up)).child(eat(div().id("studio-footer")).relative().occlude().h(px(30.)).px(px(4.)).flex().items_center().rounded_full().bg(color::popover()).shadow(design::shadow::sm_rest()).border_1().border_color(color::border())
        .child(me.hole())
        .when(n > 1 && !me.anim.open, |d| d.child(b("studio-prev", "chevron-left", tr("Previous page (PageUp)"), Do::PrevPage)).child(say("studio-page", format!("{} / {n}", me.at + 1), 36.)).child(b("studio-next", "chevron-right", tr("Next page (PageDown)"), Do::NextPage)).child(line()))
        .child(say("studio-zoom", format!("{:.0}%", me.view.zoom * 100.), 44.).tip_label(tr("Real size (Ctrl+1)").to_string(), TipSide::Above).on_click(cx.listener(|me, _, window, cx| me.run(Do::Real, window, cx))))
        .child(b("studio-fit", "studio/fit", tr("Fit the window (Ctrl+0)"), Do::Fit))
        .when(me.view.flip, |d| d.child(me.mini("studio-view-flip", "studio/flip-h", tr("See it mirrored (Y)"), true).size(px(24.)).on_click(cx.listener(|me, _, window, cx| me.run(Do::Flip, window, cx)))))
        .when(turned, |d| d.child(say("studio-angle", format!("{:.0}°", me.view.angle.to_degrees()), 36.).tip_label(tr("Turn it straight (R)").to_string(), TipSide::Above).on_click(cx.listener(|me, _, window, cx| me.run(Do::Straight, window, cx)))))
        .when(me.alone, |d| d.child(line()).child(b("studio-back", "studio/full", tr("Show the tools (Tab)"), Do::Alone))));
    // out of the way of the hand that draws
    if me.prefs.lefty { d.right(px(OFF)) } else { d.left(px(OFF)) }
}

/// The panel that is open, and the menu over it.
pub fn popups(me: &mut StudioView, window: &mut Window, cx: &mut Context<StudioView>) -> Vec<AnyElement> {
    let mut out: Vec<AnyElement> = me.base_el(window, cx).into_iter().collect();
    let Some(pop) = me.pop.clone() else { return out };
    let el = match &pop {
        Pop::Blend(id) => me.blend_menu(*id, cx), Pop::Effects(id) => me.effects_menu(*id, cx),
        Pop::AddLayer => me.add_menu(cx), Pop::LayerMenu(id, _) => me.layer_menu(*id, cx), Pop::Quick(_) => me.quick(window, cx), Pop::Brush(id, _) => me.brush_menu(id.clone(), cx),
        Pop::PoseAdd => me.pose_add_popup(cx), Pop::PosePack => me.pose_pack_popup(cx), Pop::PoseAbout => me.pose_about_popup(cx), Pop::PoseMenu(_) => me.pose_menu(cx),
        Pop::Color(t) => { let (t, alpha) = (*t, !matches!(t, picker::Target::Paper)); let p = me.picker(t, 140., alpha, window, cx); me.popup("studio-colour", 236., cx).p(px(12.)).child(p).into_any_element() }
    };
    let (pos, corner) = match &pop {
        Pop::Quick(p) | Pop::LayerMenu(_, p) | Pop::PoseMenu(p) | Pop::Brush(_, p) => (design::menu::at_pointer(*p), Anchor::TopLeft),
        _ => {
            let marks = me.marks.borrow();
            let b = marks.get(&me.pop_from).copied().unwrap_or_default();
            // out of a panel it opens beside it
            let panel = [("base", me.base.is_some()), ("dock", me.docked())].into_iter().filter(|p| p.1).filter_map(|p| marks.get(p.0).copied()).find(|p| p.contains(&b.center()));
            match panel {
                Some(p) if p.center().x > window.viewport_size().width / 2. => (point(p.left() - px(8.), b.top() - px(8.)), Anchor::TopRight),
                Some(p) => (point(p.right() + px(8.), b.top() - px(8.)), Anchor::TopLeft),
                None => design::hang(b, if b.left() > me.bounds.center().x { design::Align::End } else { design::Align::Start }, None),
            }
        }
    };
    out.push(deferred(anchored().position(pos).anchor(corner).snap_to_window_with_margin(design::menu::margin()).child(el)).with_priority(2).into_any_element());
    out
}
