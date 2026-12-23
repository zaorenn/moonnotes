//! A layer's effects: what can be set of each, and the tab where it is.

use super::pieces::{Span, px_color};
use super::*;
use crate::design::{self, color};
use moon_draw::effects::{Dots, Effect, Fx, Side as Rim};
use moon_draw::tile::Px;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Value { Number(f32, Span), Color(Px), Choice(usize, &'static [(&'static str, &'static str)]) }
pub struct Set1 { pub name: &'static str, pub value: Value }

enum Slot<'a> { N(&'a mut f32, Span), C(&'a mut Px), Rim(&'a mut Rim), Dots(&'a mut Dots) }

const TURN: Span = Span::new(0., 360., "°");
const LEN: Span = Span::new(0., 200., " px").fine(2.).digits(1);
const RIMS: &[(&str, &str)] = &[("外侧", "Outside"), ("居中", "Centre"), ("内侧", "Inside")];
const DOTS: &[(&str, &str)] = &[("圆点", "Dots"), ("方块", "Squares"), ("线条", "Lines"), ("交叉", "Crossed")];

/// Every setting of an effect, in the order it is shown.
fn each<'a>(fx: &'a mut Fx) -> Vec<(&'static str, Slot<'a>)> {
    use Slot::*;
    let (size, angle, far, soft, colour, strength, amount) = (tr("大小", "Size"), tr("角度", "Angle"), tr("距离", "Distance"), tr("柔和", "Softness"), tr("颜色", "Colour"), tr("强度", "Strength"), tr("数量", "Amount"));
    let both = Span { min: -1., ..Span::PERCENT };
    let p = Span::PERCENT;
    match fx {
        Fx::Outline { size: s, color: c, side } => vec![(size, N(s, Span { min: 0.5, ..LEN })), (colour, C(c)), (tr("位置", "Place"), Rim(side))],
        Fx::Shadow { angle: a, far: f, blur, grow, color: c } => vec![(colour, C(c)), (angle, N(a, TURN)), (far, N(f, LEN)), (soft, N(blur, LEN)), (tr("扩大", "Spread"), N(grow, LEN))],
        Fx::InnerShadow { angle: a, far: f, blur, color: c } => vec![(colour, C(c)), (angle, N(a, TURN)), (far, N(f, LEN)), (soft, N(blur, LEN))],
        Fx::Glow { size: s, color: c } | Fx::InnerGlow { size: s, color: c } => vec![(colour, C(c)), (size, N(s, LEN))],
        Fx::Bevel { size: s, angle: a, strength: k } => vec![(size, N(s, LEN)), (angle, N(a, TURN)), (strength, N(k, p))],
        Fx::LayerColor { dark, light } => vec![(tr("深色变为", "Dark becomes"), C(dark)), (tr("浅色变为", "Light becomes"), C(light))],
        Fx::Overlay { color: c } => vec![(colour, C(c))],
        Fx::GradientOverlay { from, to, angle: a, strength: k } => vec![(tr("起点", "From"), C(from)), (tr("终点", "To"), C(to)), (angle, N(a, TURN)), (strength, N(k, p))],
        Fx::Blur { radius } => vec![(tr("半径", "Radius"), N(radius, LEN))],
        Fx::MotionBlur { angle: a, far: f } => vec![(far, N(f, LEN)), (angle, N(a, TURN))],
        Fx::Tone { size: s, angle: a, dots, color: c } => vec![(tr("图案", "Pattern"), Dots(dots)), (size, N(s, Span::new(3., 60., " px").fine(1.5).digits(1))), (angle, N(a, TURN)), (colour, C(c))],
        Fx::WaterEdge { size: s, strength: k } => vec![(size, N(s, LEN)), (strength, N(k, p))],
        Fx::Paper { strength: k, scale } => vec![(strength, N(k, p)), (tr("纹理大小", "Grain size"), N(scale, Span::new(0.3, 6., "×").fine(1.6).digits(1)))],
        Fx::Lines { width, amount: a, color: c } => vec![(tr("线宽", "Line width"), N(width, Span::new(0.5, 8., " px").digits(1))), (tr("细节", "Detail"), N(a, p)), (colour, C(c))],
        Fx::Adjust { bright, contrast, gamma, hue, sat, warm } => vec![(tr("亮度", "Brightness"), N(bright, both)), (tr("对比度", "Contrast"), N(contrast, both)), (tr("中间调", "Midtones"), N(gamma, Span::new(0.2, 4., "").fine(1.6).digits(2))), (tr("色相", "Hue"), N(hue, Span::new(-180., 180., "°"))), (tr("饱和度", "Saturation"), N(sat, both)), (tr("色温", "Warmth"), N(warm, both))],
        Fx::Posterize { levels } => vec![(tr("色阶", "Levels"), N(levels, Span::new(2., 16., "")))],
        Fx::Invert => vec![],
        Fx::Threshold { at } => vec![(tr("界限", "Limit"), N(at, p))],
        Fx::Pixelate { size: s } => vec![(size, N(s, Span::new(2., 200., " px").fine(2.)))],
        Fx::Shift { far: f, angle: a } => vec![(far, N(f, LEN)), (angle, N(a, TURN))],
        Fx::Noise { amount: a } => vec![(amount, N(a, p))],
    }
}
pub fn fields(fx: &Fx) -> Vec<Set1> {
    let mut fx = fx.clone();
    each(&mut fx).into_iter().map(|(name, s)| Set1 { name, value: match s { Slot::N(v, span) => Value::Number(*v, span), Slot::C(c) => Value::Color(*c), Slot::Rim(r) => Value::Choice(*r as usize, RIMS), Slot::Dots(d) => Value::Choice(*d as usize, DOTS) } }).collect()
}
pub fn set(fx: &mut Fx, field: usize, v: Value) {
    let Some((_, s)) = each(fx).into_iter().nth(field) else { return };
    match (s, v) {
        (Slot::N(x, _), Value::Number(v, _)) => *x = v,
        (Slot::C(x), Value::Color(c)) => *x = c,
        (Slot::Rim(x), Value::Choice(i, _)) => *x = [Rim::Outside, Rim::Center, Rim::Inside][i.min(2)],
        (Slot::Dots(x), Value::Choice(i, _)) => *x = [Dots::Round, Dots::Square, Dots::Lines, Dots::Cross][i.min(3)],
        _ => {}
    }
}
/// The menu's groups.
const GROUPS: [(&str, &str, &[&str]); 4] = [
    ("边缘与光", "Edges and light", &["outline", "shadow", "glow", "inner-shadow", "inner-glow", "bevel"]),
    ("颜色", "Colour", &["layer-color", "overlay", "gradient-overlay", "adjust", "posterize", "threshold", "invert"]),
    ("绘画", "Drawing", &["tone", "lines", "water-edge", "paper"]),
    ("滤镜", "Filters", &["blur", "motion-blur", "pixelate", "shift", "noise"]),
];

impl StudioView {
    pub(super) fn add_effect(&mut self, id: Id, name: &str, cx: &mut Context<Self>) {
        let Some(fx) = Fx::all().into_iter().find(|f| f.name() == name) else { return };
        self.pop = None;
        self.tab = panel::Tab::Effects;
        self.fx_at = self.edit(cx, |s| { s.set(id, "effect", false, |l| l.effects.push(Effect { fx, on: true })); s.doc.get(id).map_or(0, |l| l.effects.len() - 1) });
        self.show(cx);
    }
    pub(super) fn effects_menu(&self, id: Id, cx: &mut Context<Self>) -> AnyElement {
        let adjust = self.s().doc.get(id).is_some_and(|l| matches!(l.kind, Kind::Adjust));
        let all = Fx::all();
        self.popup("studio-effects", 372., cx).padded().children(GROUPS.iter().map(|(zh, en, names)| {
            let names: Vec<&&str> = names.iter().filter(|n| !adjust || all.iter().any(|f| f.name() == **n && f.adjusts())).collect();
            div().flex().flex_col().gap(px(6.)).when(names.is_empty(), |d| d.hidden()).child(heading(tr(zh, en))).child(div().flex().flex_wrap().gap(px(6.)).children(names.into_iter().map(|n| {
                let n: &'static str = n;
                div().id(n).h(px(28.)).px(px(10.)).rounded(px(8.)).bg(design::alpha(color::foreground(), 0.06)).hover(|s| s.bg(design::alpha(color::primary(), 0.2))).flex().items_center().text_size(px(12.)).cursor_control().child(names::effect(n))
                    .on_click(cx.listener(move |me, _, _, cx| me.add_effect(id, n, cx)))
            })))
        })).into_any_element()
    }
    /// The tab: the layer's effects, the open one's settings under it.
    pub(super) fn effects_tab(&mut self, cx: &mut Context<Self>) -> Div {
        let Some(l) = self.s().layer().cloned() else { return div() };
        let id = l.id;
        let n = l.effects.len();
        let mut list = div().flex().flex_col().gap(px(6.));
        for (i, e) in l.effects.iter().enumerate() {
            let open = i == self.fx_at;
            let head = div().id(("studio-fx", i)).h(px(30.)).pl(px(8.)).pr(px(2.)).flex().items_center().gap(px(6.)).cursor_control()
                .child(design::icon(if open { "chevron-down" } else { "chevron-right" }, 14., color::muted_foreground()))
                .child(div().flex_1().truncate().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).when(!e.on, |d| d.text_color(color::muted_foreground())).child(names::effect(e.fx.name())))
                .when(n > 1 && i > 0, |d| d.child(self.mini(("studio-fx-up", i), "chevrons-up-down", tr("上移", "Earlier"), false).on_click(cx.listener(move |me, _, _, cx| { cx.stop_propagation(); me.fx_at = i - 1; me.edit(cx, |s| s.set(id, "effect", false, |l| l.effects.swap(i, i - 1))); }))))
                .child(self.mini(("studio-fx-eye", i), if e.on { "eye-open" } else { "studio/eye-off" }, tr("显示或隐藏", "Show or hide"), false).on_click(cx.listener(move |me, _, _, cx| { cx.stop_propagation(); me.edit(cx, |s| s.set(id, "effect", false, |l| if let Some(e) = l.effects.get_mut(i) { e.on = !e.on; })); })))
                .child(self.mini(("studio-fx-bin", i), "bin", tr("删除", "Delete"), false).on_click(cx.listener(move |me, _, _, cx| { cx.stop_propagation(); me.edit(cx, |s| s.set(id, "effect", false, |l| if i < l.effects.len() { l.effects.remove(i); })); })))
                .on_click(cx.listener(move |me, _, _, cx| { me.fx_at = if open { usize::MAX } else { i }; me.show(cx); }));
            let mut card = div().rounded(px(9.)).bg(design::alpha(color::foreground(), 0.035)).border_1().border_color(color::border()).child(head);
            if open {
                let mut body = div().px(px(8.)).pb(px(8.)).flex().flex_col().gap(px(5.));
                for (k, f) in fields(&e.fx).into_iter().enumerate() {
                    body = match f.value {
                        Value::Number(v, span) => body.child(self.bar(format!("studio-fx-{i}-{k}"), f.name, v, span, cx, move |me, v, done, cx| { me.edit(cx, |s| { s.set(id, "effect", true, |l| if let Some(e) = l.effects.get_mut(i) { set(&mut e.fx, k, Value::Number(v, span)); }); if done { s.settle(); } }); })),
                        Value::Color(c) => body.child(div().id(("studio-fx-colour", k)).h(px(28.)).px(px(8.)).flex().items_center().justify_between().rounded(px(7.)).bg(design::alpha(color::foreground(), 0.06)).text_size(px(12.)).cursor_control().relative().child(f.name)
                            .child(div().w(px(44.)).h(px(18.)).rounded(px(5.)).border_1().border_color(color::border()).bg(px_color(moon_draw::tile::premul(c))))
                            .child(self.mark(format!("fx-{i}-{k}")))
                            .on_click(cx.listener(move |me, _, _, cx| { me.pop_from = format!("fx-{i}-{k}").into(); me.ask_colour(picker::Target::Effect { layer: id, at: i, field: k }, cx); }))),
                        Value::Choice(at, names) => { let items: Vec<(&str, &str)> = names.iter().map(|(zh, en)| ("", tr(zh, en))).collect(); body.child(self.choose("studio-fx-choice", &items, at, cx, move |me, to, cx| { me.edit(cx, |s| s.set(id, "effect", false, |l| if let Some(e) = l.effects.get_mut(i) { set(&mut e.fx, k, Value::Choice(to, names)); })); })) }
                    };
                }
                card = card.child(body);
            }
            list = list.child(card);
        }
        let add = design::Button::outline("studio-fx-add").sized(design::ButtonSize::Sm).icon("plus").label(tr("添加效果", "Add an effect")).relative().child(self.mark("fx-add")).on_click(cx.listener(move |me, _, _, cx| { me.pop_from = "fx-add".into(); me.pop = Some(Pop::Effects(id)); me.show(cx); }));
        div().flex().flex_col().gap(px(8.))
            .when(n == 0, |d| d.child(div().text_size(px(12.)).text_color(color::muted_foreground()).child(tr("效果随图层实时变化，随时可以修改或删除。", "Effects follow the layer as it changes; alter or remove them at any time."))))
            .child(list).child(div().flex().child(add))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    #[test]
    fn every_setting_can_be_set() {
        for mut fx in Fx::all() {
            for (i, f) in fields(&fx).into_iter().enumerate() {
                let v = match f.value { Value::Number(_, s) => Value::Number(s.max, s), Value::Color(_) => Value::Color([1, 2, 3, 4]), Value::Choice(_, n) => Value::Choice(n.len() - 1, n) };
                set(&mut fx, i, v);
                assert!(fields(&fx)[i].value == v, "{} {i}", fx.name());
            }
        }
    }
    #[test]
    fn every_effect_is_in_the_menu() {
        let mut all: Vec<&str> = Fx::all().iter().map(|f| f.name()).collect();
        let mut menu: Vec<&str> = GROUPS.iter().flat_map(|g| g.2.iter().copied()).collect();
        all.sort(); menu.sort();
        assert_eq!(all, menu);
    }
}
