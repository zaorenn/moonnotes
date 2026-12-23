//! The colour picker: a square of saturation and brightness over a bar of hues, the code, the last colours.
//! It sets the pen's colour, or whatever colour asked for it (`Target`).

use super::*;
use crate::design::{self, color};
use crate::input::{TextField, TextFieldEvent};
use moon_draw::doc::Kind;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part { Square, Hue, Alpha }

/// Whose colour is picked.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Target { #[default] Pen, Effect { layer: Id, at: usize, field: usize }, Fill(Id), From(Id), To(Id), Paper }

/// The picker's own state: which part is pulled, the parts' places, the code being typed.
#[derive(Default)]
pub struct Picking { part: Option<Part>, bounds: Rc<RefCell<[Bounds<Pixels>; 3]>>, code: Option<(Entity<TextField>, Subscription)> }

/// Hue 0–1, saturation, brightness of a colour, and back.
pub fn hsv(c: [u8; 3]) -> (f32, f32, f32) {
    let [r, g, b] = c.map(|v| v as f32 / 255.);
    let (x, n) = (r.max(g).max(b), r.min(g).min(b));
    let d = x - n;
    let h = if d <= 0. { 0. } else if x == r { ((g - b) / d).rem_euclid(6.) } else if x == g { (b - r) / d + 2. } else { (r - g) / d + 4. };
    (h / 6., if x <= 0. { 0. } else { d / x }, x)
}
pub fn rgb_of(h: f32, s: f32, v: f32) -> [u8; 3] {
    let f = |n: f32| { let k = (n + h * 6.).rem_euclid(6.); ((v - v * s * k.min(4. - k).clamp(0., 1.)) * 255. + 0.5) as u8 };
    [f(5.), f(3.), f(1.)]
}
fn code(c: [u8; 4]) -> String { if c[3] == 255 { format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2]) } else { format!("{:02X}{:02X}{:02X}{:02X}", c[0], c[1], c[2], c[3]) } }
fn read_code(s: &str) -> Option<[u8; 4]> {
    let s: Vec<u8> = s.trim().trim_start_matches('#').chars().map(|c| c.to_digit(16).map(|v| v as u8)).collect::<Option<_>>()?;
    let two = |i: usize| s[i] * 16 + s[i + 1];
    match s.len() { 3 => Some([s[0] * 17, s[1] * 17, s[2] * 17, 255]), 6 => Some([two(0), two(2), two(4), 255]), 8 => Some([two(0), two(2), two(4), two(6)]), _ => None }
}

impl StudioView {
    /// The colour `t` has now.
    pub(super) fn colour_of(&self, t: Target) -> [u8; 4] {
        let c = &self.prefs.color;
        let pen = [c[0], c[1], c[2], 255];
        let l = |id: Id| self.s().doc.get(id);
        match t {
            Target::Pen => pen,
            Target::Paper => self.s().doc.paper.map_or(pen, |p| [p[0], p[1], p[2], 255]),
            Target::Fill(id) => match l(id).map(|l| &l.kind) { Some(Kind::Fill(c)) => *c, _ => pen },
            Target::From(id) => match l(id).map(|l| &l.kind) { Some(Kind::Gradient(g)) => g.from, _ => pen },
            Target::To(id) => match l(id).map(|l| &l.kind) { Some(Kind::Gradient(g)) => g.to, _ => pen },
            Target::Effect { layer, at, field } => l(layer).and_then(|l| l.effects.get(at)).and_then(|e| fx::fields(&e.fx).into_iter().nth(field)).and_then(|f| if let fx::Value::Color(c) = f.value { Some(c) } else { None }).unwrap_or(pen),
        }
    }
    /// Gives it `c`; `live` while it is still being pulled.
    pub(super) fn put_colour(&mut self, t: Target, c: [u8; 4], live: bool, cx: &mut Context<Self>) {
        match t {
            Target::Pen => self.prefs.color = [c[0], c[1], c[2]],
            Target::Paper => { self.edit(cx, |s| { let f = |s: &mut Studio| { s.doc.paper = Some([c[0], c[1], c[2]]); true }; if live { s.pull("crop", f) } else { s.change("crop", f) } }); }
            Target::Fill(id) => { self.edit(cx, |s| s.set(id, "colour", live, |l| l.kind = Kind::Fill(c))); }
            Target::From(id) | Target::To(id) => { self.edit(cx, |s| s.set(id, "colour", live, |l| if let Kind::Gradient(g) = &mut l.kind { if matches!(t, Target::From(_)) { g.from = c } else { g.to = c } })); }
            Target::Effect { layer, at, field } => { self.edit(cx, |s| s.set(layer, "effect", live, |l| if let Some(e) = l.effects.get_mut(at) { fx::set(&mut e.fx, field, fx::Value::Color(c)); })); }
        }
        self.show(cx);
    }
    /// Opens the picker for `t`, over what asked for it.
    pub(super) fn ask_colour(&mut self, t: Target, cx: &mut Context<Self>) {
        let c = self.colour_of(t);
        self.hsv_of = t;
        let (h, s, v) = hsv([c[0], c[1], c[2]]);
        self.hsv2 = (h, s, v);
        self.pop = Some(Pop::Color(t));
        self.show(cx);
    }
    fn hsv_now(&self, t: Target) -> (f32, f32, f32) { if t == Target::Pen { self.hsv } else { self.hsv2 } }
    pub(super) fn pick_to(&mut self, p: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(part) = self.picking.part else { return };
        let t = if matches!(self.pop, Some(Pop::Color(_))) { self.hsv_of } else { Target::Pen };
        let b = self.picking.bounds.borrow()[part as usize];
        let (x, y) = ((f32::from(p.x - b.left()) / f32::from(b.size.width).max(1.)).clamp(0., 1.), (f32::from(p.y - b.top()) / f32::from(b.size.height).max(1.)).clamp(0., 1.));
        let (mut h, mut s, mut v) = self.hsv_now(t);
        let mut a = self.colour_of(t)[3];
        match part { Part::Square => (s, v) = (x, 1. - y), Part::Hue => h = x.min(0.9999), Part::Alpha => a = (x * 255. + 0.5) as u8 }
        if t == Target::Pen { self.hsv = (h, s, v); } else { self.hsv2 = (h, s, v); }
        let c = rgb_of(h, s, v);
        self.put_colour(t, [c[0], c[1], c[2], a], true, cx);
    }
    pub(super) fn picked(&mut self, cx: &mut Context<Self>) -> bool {
        if self.picking.part.take().is_none() { return false }
        self.sm().settle();
        self.show(cx);
        true
    }
    pub(super) fn is_picking(&self) -> bool { self.picking.part.is_some() }

    fn code_field(&mut self, t: Target, window: &mut Window, cx: &mut Context<Self>) -> (Entity<TextField>, bool) {
        if self.picking.code.is_none() {
            let f = cx.new(|cx| { let mut t = TextField::new("", cx); t.size = 12.; t.line_height = 18.; t.max_len = Some(9); t });
            let sub = cx.subscribe_in(&f, window, |me, f, ev: &TextFieldEvent, window, cx| match ev {
                TextFieldEvent::Changed => if let Some(c) = read_code(&f.read(cx).text) {
                    if !f.focus_handle(cx).is_focused(window) { return }
                    let t = if matches!(me.pop, Some(Pop::Color(_))) { me.hsv_of } else { Target::Pen };
                    if t == Target::Pen { me.set_color([c[0], c[1], c[2]], cx); } else { me.hsv2 = hsv([c[0], c[1], c[2]]); me.put_colour(t, c, false, cx); }
                },
                TextFieldEvent::Submit | TextFieldEvent::Cancel => me.focus(window, cx),
                _ => {}
            });
            self.picking.code = Some((f, sub));
        }
        let f = self.picking.code.as_ref().unwrap().0.clone();
        let on = f.focus_handle(cx).is_focused(window);
        let want = code(self.colour_of(t));
        if !on && f.read(cx).text != want { f.update(cx, |f, cx| f.set_text(&want, cx)); }
        (f, on)
    }

    /// `alpha`: how much it covers can be set too.
    pub(super) fn picker(&mut self, t: Target, height: f32, alpha: bool, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let (h, s, v) = self.hsv_now(t);
        let now = self.colour_of(t);
        let pure = hue_color(rgb_of(h, 1., 1.));
        let place = |i: usize, me: &Self| { let b = me.picking.bounds.clone(); canvas(move |r, _, _| b.borrow_mut()[i] = r, |_, _, _, _| {}).absolute().inset_0() };
        let w = cx.weak_entity();
        let pull = |part: Part| on(&w, move |me, ev: &MouseDownEvent, window, cx| { cx.stop_propagation(); me.focus(window, cx); me.picking.part = Some(part); me.pick_to(ev.position, cx); });
        let knob = |c: Hsla| div().absolute().size(px(14.)).rounded_full().border_2().border_color(white()).bg(c).shadow(design::shadow::sm_rest());
        let clear = |c: Hsla| design::alpha(c, 0.);
        let square = div().id("studio-sv").relative().w_full().h(px(height)).rounded(px(8.)).overflow_hidden().cursor(CursorStyle::Crosshair).bg(pure)
            .child(div().absolute().inset_0().bg(linear_gradient(90., linear_color_stop(white(), 0.), linear_color_stop(clear(white()), 1.))))
            .child(div().absolute().inset_0().bg(linear_gradient(180., linear_color_stop(clear(black()), 0.), linear_color_stop(black(), 1.))))
            .child(place(0, self))
            .child(knob(hue_color(rgb_of(h, s, v))).left(relative(s)).top(relative(1. - v)).ml(px(-7.)).mt(px(-7.)))
            .on_mouse_down(MouseButton::Left, pull(Part::Square));
        // six pieces: a gradient has two ends
        let hues = div().absolute().inset_0().flex().rounded_full().overflow_hidden().children((0..6).map(|i| div().flex_1().h_full().bg(linear_gradient(90., linear_color_stop(hue_color(rgb_of(i as f32 / 6., 1., 1.)), 0.), linear_color_stop(hue_color(rgb_of((i + 1) as f32 / 6., 1., 1.)), 1.)))));
        let bar = |id: &'static str| div().id(id).relative().w_full().h(px(12.)).rounded_full().cursor(CursorStyle::ResizeLeftRight);
        let hue = bar("studio-hue").child(hues).child(place(1, self)).child(knob(pure).left(relative(h)).ml(px(-7.)).top(px(-1.))).on_mouse_down(MouseButton::Left, pull(Part::Hue));
        let solid = hue_color([now[0], now[1], now[2]]);
        let clearness = alpha.then(|| bar("studio-alpha").bg(design::alpha(color::foreground(), 0.12)).child(div().absolute().inset_0().rounded_full().bg(linear_gradient(90., linear_color_stop(clear(solid), 0.), linear_color_stop(solid, 1.)))).child(place(2, self)).child(knob(solid).left(relative(now[3] as f32 / 255.)).ml(px(-7.)).top(px(-1.))).on_mouse_down(MouseButton::Left, pull(Part::Alpha)));
        let (field, on) = self.code_field(t, window, cx);
        let code = div().id("studio-code").h(px(28.)).flex_1().px(px(8.)).rounded(px(7.)).border_1().border_color(if on { color::ring() } else { color::border() }).bg(color::field()).flex().items_center().gap(px(4.)).text_size(px(12.))
            .child(div().text_color(color::muted_foreground()).child("#")).child(div().flex_1().child(field));
        let recent: Vec<[u8; 3]> = self.prefs.recent.iter().take(9).copied().collect();
        let free = recent.len()..9;
        div().flex().flex_col().gap(px(10.)).child(square).child(hue).children(clearness)
            .child(div().flex().items_center().gap(px(8.))
                .when(t == Target::Pen, |d| d.child(self.two_colours(28., cx)))
                .when(t != Target::Pen, |d| d.child(div().size(px(28.)).flex_none().rounded(px(7.)).border_1().border_color(color::border()).bg({ let mut c = solid; c.a = now[3] as f32 / 255.; c })))
                .child(code)
                .child(self.mini("studio-dropper", "studio/dropper", tr("Pick from the canvas (I)"), self.tool == Tool::Picker).on_click(cx.listener(|me, _, _, cx| me.set_tool(Tool::Picker, cx)))))
            .child(div().flex().gap(px(5.)).children(recent.into_iter().enumerate().map(|(i, c)| {
                div().id(("studio-recent", i)).flex_1().h(px(20.)).rounded(px(5.)).border_1().border_color(color::border()).bg(hue_color(c)).cursor_control()
                    .on_click(cx.listener(move |me, _, _, cx| if t == Target::Pen { me.set_color(c, cx) } else { me.hsv2 = hsv(c); me.put_colour(t, [c[0], c[1], c[2], now[3]], false, cx) }))
            })).children(free.map(|_| div().flex_1().h(px(20.)).rounded(px(5.)).bg(design::alpha(color::foreground(), 0.05)))))
    }
    /// The colour drawn with over the other one; a click changes them over.
    pub(super) fn two_colours(&self, size: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let k = size * 0.68;
        let one = |c: [u8; 3]| div().absolute().size(px(k)).rounded(px(k * 0.28)).border_1().border_color(color::popover()).bg(hue_color(c)).shadow(vec![design::shadow::ring(color::border(), 1.)]);
        div().id("studio-two").relative().size(px(size)).flex_none().cursor_control().child(one(self.prefs.back).right_0().bottom_0()).child(one(self.prefs.color).left_0().top_0())
            .tip_label(format!("{} — X", tr("Swap the two colours")), crate::ui::TipSide::Right)
            .on_click(cx.listener(|me, _, _, cx| me.swap_colours(cx)))
    }
    pub(super) fn swap_colours(&mut self, cx: &mut Context<Self>) { let c = self.prefs.color; let b = std::mem::replace(&mut self.prefs.back, c); self.set_color(b, cx); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    #[test]
    fn a_colour_goes_there_and_back() {
        for c in [[0, 0, 0], [255, 255, 255], [255, 0, 0], [12, 200, 90], [77, 77, 200], [250, 128, 3]] { let (h, s, v) = hsv(c); assert_eq!(rgb_of(h, s, v), c); }
        assert_eq!(rgb_of(0.5, 1., 1.), [0, 255, 255]);
    }
    #[test]
    fn codes_are_read_short_and_long() {
        assert_eq!(read_code("#0af"), Some([0, 170, 255, 255]));
        assert_eq!(read_code("0AFF1080"), Some([10, 255, 16, 128]));
        assert_eq!(code([10, 255, 16, 128]), "0AFF1080");
        assert!(read_code("12").is_none() && read_code("zzz").is_none());
    }
}
