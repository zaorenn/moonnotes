//! The studio's own controls, made of the app's (`crate::design`).

use super::*;
use crate::design::{self, color};
use crate::input::{TextField, TextFieldEvent};

/// What a control sets: the value, and whether that is the last of a pull.
pub type Set = Rc<dyn Fn(&mut StudioView, f32, bool, &mut Context<StudioView>)>;

/// How a number runs along its bar and is written.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Span { pub min: f32, pub max: f32, pub curve: f32, pub unit: &'static str, pub digits: usize, pub shown: f32 }
impl Span {
    pub const fn new(min: f32, max: f32, unit: &'static str) -> Span { Span { min, max, curve: 1., unit, digits: 0, shown: 1. } }
    /// 0–1 shown as a percentage.
    pub const PERCENT: Span = Span { min: 0., max: 1., curve: 1., unit: "%", digits: 0, shown: 100. };
    /// Finer at the small end.
    pub const fn fine(mut self, curve: f32) -> Span { self.curve = curve; self }
    pub const fn digits(mut self, n: usize) -> Span { self.digits = n; self }
    pub fn t(&self, v: f32) -> f32 { ((v - self.min) / (self.max - self.min)).clamp(0., 1.).powf(1. / self.curve) }
    pub fn v(&self, t: f32) -> f32 { self.min + (self.max - self.min) * t.clamp(0., 1.).powf(self.curve) }
    /// To the digits shown.
    pub fn round(&self, v: f32) -> f32 { let k = self.shown * 10f32.powi(self.digits as i32); (v * k).round() / k }
    pub fn text(&self, v: f32) -> String { let s = v * self.shown; if self.digits > 0 && s < 10. { format!("{s:.*}{}", self.digits, self.unit) } else { format!("{s:.0}{}", self.unit) } }
}

/// What an event does to the studio, without holding on to the context it was made in.
pub fn on<E: 'static, F: Fn(&mut StudioView, &E, &mut Window, &mut Context<StudioView>) + 'static>(w: &WeakEntity<StudioView>, f: F) -> impl Fn(&E, &mut Window, &mut App) + 'static + use<E, F> {
    let (w, f) = (w.clone(), f);
    move |e, window, cx| { let _ = w.update(cx, |me, cx| f(me, e, window, cx)); }
}

/// A bar being pulled.
pub struct Slide { pub id: SharedString, bounds: Bounds<Pixels>, span: Span, set: Set, pub last: f32, up: bool }
/// A bar's number being typed.
pub struct Typing { pub id: SharedString, field: Entity<TextField>, span: Span, set: Set, _subs: [Subscription; 2] }

impl StudioView {
    /// A number: a bar filled up to it with its name and value on it. Pulled anywhere along it; a
    /// double click types it in; the wheel moves it.
    pub fn bar(&self, id: impl Into<SharedString>, name: impl Into<SharedString>, v: f32, span: Span, cx: &mut Context<Self>, set: impl Fn(&mut Self, f32, bool, &mut Context<Self>) + 'static) -> Stateful<Div> {
        let id: SharedString = id.into();
        let set: Set = Rc::new(set);
        let bounds = Rc::new(Cell::new(Bounds::default()));
        let keep = bounds.clone();
        let live = self.slide.as_ref().is_some_and(|s| s.id == id);
        let base = div().id(ElementId::Name(id.clone())).relative().h(px(28.)).w_full().rounded(px(7.)).overflow_hidden().bg(design::alpha(color::foreground(), 0.06)).text_size(px(12.));
        if let Some(t) = self.typing.as_ref().filter(|t| t.id == id) {
            return base.border_1().border_color(color::ring()).bg(color::field()).px(px(8.)).flex().items_center().gap(px(6.)).child(div().flex_none().text_color(color::muted_foreground()).child(name.into())).child(div().flex_1().child(t.field.clone()))
        }
        let (wheel, id2, set2) = (set.clone(), id.clone(), set.clone());
        base.cursor(CursorStyle::ResizeLeftRight)
            .hover(|s| s.bg(design::alpha(color::foreground(), 0.09)))
            .child(div().absolute().left_0().top_0().bottom_0().w(relative(span.t(v))).bg(design::alpha(color::primary(), if live { 0.38 } else { 0.24 })))
            .child(div().absolute().inset_0().px(px(8.)).flex().items_center().justify_between().gap(px(6.))
                .child(div().min_w_0().truncate().text_color(color::foreground()).child(name.into()))
                .child(div().flex_none().text_color(color::muted_foreground()).child(span.text(v))))
            .child(canvas(move |b, _, _| keep.set(b), |_, _, _, _| {}).absolute().inset_0())
            .on_mouse_down(MouseButton::Left, cx.listener(move |me, ev: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                if ev.click_count >= 2 { me.type_in(id2.clone(), v, span, set2.clone(), window, cx); return }
                me.end_typing(true, cx);
                me.slide = Some(Slide { id: id2.clone(), bounds: bounds.get(), span, set: set2.clone(), last: v, up: false });
                me.slide_to(ev.position, false, cx);
            }))
            .on_scroll(cx.listener(move |me, ev: &ScrollEvent, _, cx| {
                cx.stop_propagation();
                let d = match ev.delta { ScrollDelta::Lines(p) => p.y, ScrollDelta::Pixels(p) => f32::from(p.y) / 40. };
                if d != 0. { let to = span.round(span.v(span.t(v) + d.signum() * 0.02)); wheel(me, if to == v { v + d.signum() / span.shown } else { to }.clamp(span.min, span.max), true, cx); }
            }))
    }
    /// An upright slider; `marks`: values it shows notches at.
    pub(super) fn fader(&self, id: impl Into<SharedString>, v: f32, span: Span, h: f32, marks: &[f32], cx: &mut Context<Self>, set: impl Fn(&mut Self, f32, bool, &mut Context<Self>) + 'static) -> Stateful<Div> {
        const KNOB: f32 = 14.;
        let id: SharedString = id.into();
        let set: Set = Rc::new(set);
        let bounds = Rc::new(Cell::new(Bounds::default()));
        let (keep, set2, id2) = (bounds.clone(), set.clone(), id.clone());
        let t = span.t(v);
        let live = self.slide.as_ref().is_some_and(|s| s.id == id);
        div().id(ElementId::Name(id.clone())).relative().w(px(32.)).h(px(h)).rounded(px(10.)).bg(design::alpha(color::foreground(), 0.08)).cursor(CursorStyle::ResizeUpDown).hover(|s| s.bg(design::alpha(color::foreground(), 0.11)))
            .child(div().absolute().left_0().right_0().bottom_0().h(relative(t)).rounded(px(10.)).bg(design::alpha(color::primary(), if live { 0.42 } else { 0.24 })))
            .children(marks.iter().map(|m| div().absolute().right(px(4.)).w(px(8.)).h(px(2.)).rounded_full().bg(design::alpha(color::foreground(), 0.45)).bottom(relative(span.t(*m)))))
            .child(div().absolute().left(px(3.)).right(px(3.)).h(px(KNOB)).bottom(px((h - KNOB) * t)).rounded(px(7.)).bg(color::popover()).shadow(design::shadow::popover()).border_1().border_color(if live { color::primary() } else { color::border() }))
            .child(canvas(move |b, _, _| keep.set(b), |_, _, _, _| {}).absolute().left_0().right_0().top(px(KNOB / 2.)).bottom(px(KNOB / 2.)))
            .on_mouse_down(MouseButton::Left, cx.listener(move |me, ev: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                me.end_typing(true, cx);
                me.slide = Some(Slide { id: id2.clone(), bounds: bounds.get(), span, set: set2.clone(), last: v, up: true });
                me.slide_to(ev.position, false, cx);
            }))
            .on_scroll(cx.listener(move |me, ev: &ScrollEvent, _, cx| {
                cx.stop_propagation();
                let d = match ev.delta { ScrollDelta::Lines(p) => p.y, ScrollDelta::Pixels(p) => f32::from(p.y) / 40. };
                if d != 0. { let to = span.round(span.v(span.t(v) + d.signum() * 0.02)); set(me, if to == v { v + d.signum() / span.shown } else { to }.clamp(span.min, span.max), true, cx); me.show(cx); }
            }))
    }
    pub(super) fn slide_to(&mut self, p: Point<Pixels>, done: bool, cx: &mut Context<Self>) {
        let Some(s) = &mut self.slide else { return };
        let t = if s.up { f32::from(s.bounds.bottom() - p.y) / f32::from(s.bounds.size.height).max(1.) } else { f32::from(p.x - s.bounds.left()) / f32::from(s.bounds.size.width).max(1.) };
        let v = s.span.round(s.span.v(t));
        let (set, moved) = (s.set.clone(), v != s.last);
        s.last = v;
        if done { self.slide = None; }
        if moved || done { set(self, v, done, cx); }
        self.show(cx);
    }
    fn type_in(&mut self, id: SharedString, v: f32, span: Span, set: Set, window: &mut Window, cx: &mut Context<Self>) {
        self.slide = None;
        let text = span.text(v).trim_end_matches(span.unit).to_string();
        let field = cx.new(|cx| { let mut t = TextField::new("", cx); t.size = 12.; t.line_height = 18.; t.max_len = Some(8); t.set_text(&text, cx); t.select_all_text(cx); t });
        let sub = cx.subscribe_in(&field, window, |me, _, ev: &TextFieldEvent, window, cx| match ev {
            TextFieldEvent::Submit => { me.end_typing(true, cx); me.focus(window, cx); }
            TextFieldEvent::Cancel => { me.end_typing(false, cx); me.focus(window, cx); }
            _ => {}
        });
        let h = field.focus_handle(cx);
        let blur = cx.on_blur(&h, window, |me, _, cx| me.end_typing(true, cx));
        window.focus(&h, cx);
        self.typing = Some(Typing { id, field, span, set, _subs: [sub, blur] });
        self.show(cx);
    }
    pub(super) fn end_typing(&mut self, keep: bool, cx: &mut Context<Self>) {
        let Some(t) = self.typing.take() else { return };
        let text = t.field.read(cx).text.trim().replace(',', ".");
        let number: String = text.chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | '-')).collect();
        if keep && let Ok(v) = number.parse::<f32>() { (t.set)(self, (v / t.span.shown).clamp(t.span.min, t.span.max), true, cx); }
        self.show(cx);
    }

    /// A tool or option button: an icon with its tip.
    pub(super) fn tool_button(&self, id: impl Into<ElementId>, icon: &str, tip: &str, keys: Option<&str>, on: bool, side: crate::ui::TipSide) -> Stateful<Div> {
        let label = match keys { Some(k) => format!("{tip} — {k}"), None => tip.to_string() };
        div().id(id).flex_none().size(px(34.)).rounded(px(9.)).flex().items_center().justify_center().cursor_control()
            .when(on, |d| d.bg(color::primary()))
            .when(!on, |d| d.hover(|s| s.bg(design::alpha(color::foreground(), 0.08))))
            .child(design::icon(icon, 18., if on { color::primary_foreground() } else { color::foreground() }))
            .tip_label(label, side)
    }
    /// A small icon button in a panel's row.
    pub(super) fn mini(&self, id: impl Into<ElementId>, icon: &str, tip: &str, on: bool) -> Stateful<Div> {
        div().id(id).flex_none().size(px(26.)).rounded(px(7.)).flex().items_center().justify_center().cursor_control()
            .when(on, |d| d.bg(design::alpha(color::primary(), 0.2)))
            .hover(|s| s.bg(design::alpha(color::foreground(), 0.1)))
            .child(design::icon(icon, 15., if on { color::primary() } else { color::foreground() }))
            .tip_label(tip.to_string(), crate::ui::TipSide::Above)
    }
    /// A row of choices of which one holds.
    pub(super) fn choose(&self, id: &'static str, items: &[(&str, &str)], at: usize, cx: &mut Context<Self>, pick: impl Fn(&mut Self, usize, &mut Context<Self>) + 'static) -> Div {
        let pick = Rc::new(pick);
        div().flex().gap(px(2.)).p(px(2.)).rounded(px(9.)).bg(design::alpha(color::foreground(), 0.06)).children(items.iter().enumerate().map(|(i, (icon, name))| {
            let pick = pick.clone();
            let on = i == at;
            div().id((id, i)).flex_1().h(px(24.)).px(px(7.)).rounded(px(7.)).flex().items_center().justify_center().gap(px(5.)).text_size(px(12.)).cursor_control().whitespace_nowrap()
                .when(on, |d| d.bg(color::popover()).shadow(design::shadow::sm_rest()))
                .when(!on, |d| d.text_color(color::muted_foreground()).hover(|s| s.text_color(color::foreground())))
                .map(|d| if icon.is_empty() { d.child(name.to_string()) } else { d.child(design::icon(icon, 15., if on { color::foreground() } else { color::muted_foreground() })).tip_label(name.to_string(), crate::ui::TipSide::Below) })
                .on_click(cx.listener(move |me, _, _, cx| { pick(me, i, cx); me.show(cx); }))
        }))
    }
    /// Choices that take as many lines as they need.
    pub(super) fn chips(&self, id: &'static str, names: &[&str], at: usize, cx: &mut Context<Self>, pick: impl Fn(&mut Self, usize, &mut Context<Self>) + 'static) -> Div {
        let pick = Rc::new(pick);
        div().flex().flex_wrap().gap(px(5.)).children(names.iter().enumerate().map(|(i, n)| {
            let pick = pick.clone();
            div().id((id, i)).h(px(26.)).px(px(9.)).rounded_full().flex().items_center().text_size(px(12.)).cursor_control().bg(design::alpha(if i == at { color::primary() } else { color::foreground() }, if i == at { 0.28 } else { 0.06 })).hover(|s| s.bg(design::alpha(color::primary(), 0.2))).child(n.to_string())
                .on_click(cx.listener(move |me, _, _, cx| { pick(me, i, cx); me.show(cx); }))
        }))
    }
    /// A switch with its name.
    pub(super) fn switch(&self, id: &'static str, name: &str, on: bool, cx: &mut Context<Self>, set: impl Fn(&mut Self, bool, &mut Context<Self>) + 'static) -> Stateful<Div> {
        div().id(id).h(px(28.)).px(px(8.)).flex().items_center().justify_between().gap(px(8.)).rounded(px(7.)).text_size(px(12.)).cursor_control().hover(|s| s.bg(design::alpha(color::foreground(), 0.05)))
            .child(name.to_string()).child(design::Switch::new((id, 1usize), on))
            .on_click(cx.listener(move |me, _, _, cx| { set(me, !on, cx); me.show(cx); }))
    }
    /// A popup's box, hung under the control that opened it.
    pub(super) fn popup(&self, id: &'static str, w: f32, cx: &mut Context<Self>) -> design::Popover {
        eat(design::Popover::new(id)).w(px(w)).occlude().child(self.hole()).on_mouse_down_out(cx.listener(|me, _, _, cx| if me.slide.is_none() { me.pop = None; me.show(cx); }))
    }
}
/// Presses here are not the canvas's.
pub fn eat<E: InteractiveElement>(e: E) -> E {
    e.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation()).on_mouse_down(MouseButton::Middle, |_, _, cx| cx.stop_propagation()).on_scroll(|_, _, cx| cx.stop_propagation())
}
pub fn heading(s: impl Into<SharedString>) -> Div { div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(color::muted_foreground()).child(s.into()) }
pub fn hue_color(c: [u8; 3]) -> Hsla { Rgba { r: c[0] as f32 / 255., g: c[1] as f32 / 255., b: c[2] as f32 / 255., a: 1. }.into() }
pub fn px_color(c: [u8; 4]) -> Hsla { let c = moon_draw::tile::straight(c); let mut h = hue_color([c[0], c[1], c[2]]); h.a = c[3] as f32 / 255.; h }

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    #[test]
    fn a_bar_goes_there_and_back() {
        let s = Span::new(0.5, 1000., " px").fine(3.).digits(1);
        for v in [0.5, 1., 12., 340., 1000.] { assert!((s.v(s.t(v)) - v).abs() < v * 1e-3, "{v}"); }
        assert_eq!((s.text(2.5).as_str(), s.text(250.).as_str(), Span::PERCENT.text(0.456).as_str()), ("2.5 px", "250 px", "46%"));
        assert_eq!(Span::PERCENT.round(0.4561), 0.46);
    }
}
