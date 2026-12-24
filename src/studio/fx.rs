//! A layer's effects: what can be set of each, and the tab where it is.

use super::pieces::Span;
use super::*;
use crate::design::{self, color};
use moon_draw::effects::{Dots, Effect, Fx, Side as Rim};
use moon_draw::tile::Px;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Value { Number(f32, Span), Color(Px), Choice(usize, &'static [&'static str]) }
pub struct Set1 { pub name: &'static str, pub value: Value }

enum Slot<'a> { N(&'a mut f32, Span), C(&'a mut Px), Rim(&'a mut Rim), Dots(&'a mut Dots) }

const TURN: Span = Span::new(0., 360., "°");
const LEN: Span = Span::new(0., 200., " px").fine(2.).digits(1);
const RIMS: &[&str] = &["Outside", "Centre", "Inside"];
const DOTS: &[&str] = &["Dots", "Squares", "Lines", "Crossed"];

/// Every setting of an effect, in the order it is shown.
fn each<'a>(fx: &'a mut Fx) -> Vec<(&'static str, Slot<'a>)> {
    use Slot::*;
    let (size, angle, far, soft, colour, strength, amount) = (tr("Size"), tr("Angle"), tr("Distance"), tr("Softness"), tr("Colour"), tr("Strength"), tr("Amount"));
    let both = Span { min: -1., ..Span::PERCENT };
    let p = Span::PERCENT;
    match fx {
        Fx::Outline { size: s, color: c, side } => vec![(size, N(s, Span { min: 0.5, ..LEN })), (colour, C(c)), (tr("Place"), Rim(side))],
        Fx::Shadow { angle: a, far: f, blur, grow, color: c } => vec![(colour, C(c)), (angle, N(a, TURN)), (far, N(f, LEN)), (soft, N(blur, LEN)), (tr("Spread"), N(grow, LEN))],
        Fx::InnerShadow { angle: a, far: f, blur, color: c } => vec![(colour, C(c)), (angle, N(a, TURN)), (far, N(f, LEN)), (soft, N(blur, LEN))],
        Fx::Glow { size: s, color: c } | Fx::InnerGlow { size: s, color: c } => vec![(colour, C(c)), (size, N(s, LEN))],
        Fx::Bevel { size: s, angle: a, strength: k } => vec![(size, N(s, LEN)), (angle, N(a, TURN)), (strength, N(k, p))],
        Fx::LayerColor { dark, light } => vec![(tr("Dark becomes"), C(dark)), (tr("Light becomes"), C(light))],
        Fx::Overlay { color: c } => vec![(colour, C(c))],
        Fx::GradientOverlay { from, to, angle: a, strength: k } => vec![(tr("From"), C(from)), (tr("To"), C(to)), (angle, N(a, TURN)), (strength, N(k, p))],
        Fx::Blur { radius } => vec![(tr("Radius"), N(radius, LEN))],
        Fx::MotionBlur { angle: a, far: f } => vec![(far, N(f, LEN)), (angle, N(a, TURN))],
        Fx::Tone { size: s, angle: a, dots, color: c } => vec![(tr("Pattern"), Dots(dots)), (size, N(s, Span::new(3., 60., " px").fine(1.5).digits(1))), (angle, N(a, TURN)), (colour, C(c))],
        Fx::WaterEdge { size: s, strength: k } => vec![(size, N(s, LEN)), (strength, N(k, p))],
        Fx::Paper { strength: k, scale } => vec![(strength, N(k, p)), (tr("Grain size"), N(scale, Span::new(0.3, 6., "×").fine(1.6).digits(1)))],
        Fx::Lines { width, amount: a, color: c } => vec![(tr("Line width"), N(width, Span::new(0.5, 8., " px").digits(1))), (tr("Detail"), N(a, p)), (colour, C(c))],
        Fx::Adjust { bright, contrast, gamma, hue, sat, warm } => vec![(tr("Brightness"), N(bright, both)), (tr("Contrast"), N(contrast, both)), (tr("Midtones"), N(gamma, Span::new(0.2, 4., "").fine(1.6).digits(2))), (tr("Hue"), N(hue, Span::new(-180., 180., "°"))), (tr("Saturation"), N(sat, both)), (tr("Warmth"), N(warm, both))],
        Fx::Posterize { levels } => vec![(tr("Levels"), N(levels, Span::new(2., 16., "")))],
        Fx::Invert => vec![],
        Fx::Threshold { at } => vec![(tr("Limit"), N(at, p))],
        Fx::Pixelate { size: s } => vec![(size, N(s, Span::new(2., 200., " px").fine(2.)))],
        Fx::Shift { far: f, angle: a } => vec![(far, N(f, LEN)), (angle, N(a, TURN))],
        Fx::Noise { amount: a } => vec![(amount, N(a, p))],
        Fx::ColorTone { size: s, angle: a } => vec![(size, N(s, Span::new(3., 60., " px").fine(1.5).digits(1))), (angle, N(a, TURN))],
        Fx::Neon { size: s, color: c } => vec![(size, N(s, LEN)), (colour, C(c))],
        Fx::LongShadow { far: f, angle: a, color: c } => vec![(far, N(f, Span::new(0., 600., " px").fine(2.))), (angle, N(a, TURN)), (colour, C(c))],
        Fx::Emboss { far: f, angle: a, strength: k } => vec![(strength, N(k, p)), (far, N(f, Span::new(0.5, 20., " px").fine(1.5).digits(1))), (angle, N(a, TURN))],
        Fx::Bloom { size: s, amount: a, at } => vec![(amount, N(a, p)), (size, N(s, LEN)), (tr("Limit"), N(at, p))],
        Fx::Sharpen { amount: a, radius } => vec![(amount, N(a, p)), (tr("Radius"), N(radius, Span::new(0.5, 20., " px").fine(1.5).digits(1)))],
        Fx::Glitch { far: f, size: s, part } => vec![(far, N(f, LEN)), (tr("Band height"), N(s, Span::new(2., 200., " px").fine(2.))), (tr("Colours part"), N(part, Span::new(0., 60., " px").fine(1.6).digits(1)))],
        Fx::Scanlines { size: s, strength: k } => vec![(strength, N(k, p)), (size, N(s, Span::new(2., 60., " px").fine(1.6).digits(1)))],
        Fx::OilPaint { radius } => vec![(tr("Stroke size"), N(radius, Span::new(1., 16., " px")))],
        Fx::Crystal { size: s } => vec![(size, N(s, Span::new(4., 200., " px").fine(1.8)))],
        Fx::Vignette { strength: k, color: c } => vec![(strength, N(k, p)), (colour, C(c))],
        Fx::Dither { levels, size: s } => vec![(tr("Levels"), N(levels, Span::new(2., 12., ""))), (size, N(s, Span::new(1., 16., " px")))],
        Fx::Balance { red, green, blue, dark, light } => vec![(tr("Red"), N(red, both)), (tr("Green"), N(green, both)), (tr("Blue"), N(blue, both)), (tr("Darks"), N(dark, both)), (tr("Lights"), N(light, both))],
        Fx::Curves { dark, mid, light } => vec![(tr("Midtones"), N(mid, p)), (tr("Darks"), N(dark, p)), (tr("Lights"), N(light, p))],
        Fx::GradientMap { dark, mid, light } => vec![(tr("Darks"), C(dark)), (tr("Middle@@tones"), C(mid)), (tr("Lights"), C(light))],
        Fx::Ripple { far: f, size: s, angle: a } => vec![(far, N(f, LEN)), (tr("Wave length"), N(s, Span::new(4., 600., " px").fine(2.))), (angle, N(a, TURN))],
        Fx::Rainbow { size: s, angle: a, strength: k } => vec![(strength, N(k, p)), (size, N(s, Span::new(20., 2000., " px").fine(2.))), (angle, N(a, TURN))],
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
pub const GROUPS: [(&str, &[&str]); 6] = [
    ("Colour", &["adjust", "balance", "curves", "gradient-map", "layer-color", "overlay", "gradient-overlay", "rainbow", "posterize", "threshold", "invert"]),
    ("Edges and light", &["outline", "shadow", "long-shadow", "glow", "neon", "bloom", "inner-shadow", "inner-glow", "bevel", "emboss"]),
    ("Print and paper", &["tone", "color-tone", "lines", "dither", "paper", "noise", "scanlines"]),
    ("Paint@@filters", &["water-edge", "oil-paint", "crystal", "pixelate"]),
    ("Blur and sharpen", &["blur", "motion-blur", "sharpen"]),
    ("Distort", &["glitch", "shift", "ripple", "vignette"]),
];

impl StudioView {
    pub(super) fn add_effect(&mut self, id: Id, name: &str, cx: &mut Context<Self>) {
        let Some(mut fx) = Fx::all().into_iter().find(|f| f.name() == name) else { return };
        // a white outline on white paper would look as if nothing had come: the colour in hand then
        if let (Fx::Outline { color, .. }, Some(p)) = (&mut fx, self.s().doc.paper) && p.iter().all(|c| *c > 230) { let c = self.prefs.color; if c.iter().any(|c| *c < 200) { *color = [c[0], c[1], c[2], 255]; } }
        self.pop = None;
        let before = self.s().doc.get(id).map_or(0, |l| l.effects.len());
        self.edit(cx, |s| s.set(id, "effect", false, |l| l.effects.push(Effect { fx, on: true })));
        if self.s().doc.get(id).is_some_and(|l| l.effects.len() == before + 1) { self.fx_at = before; if self.base != Some(room::Base::Effects) { (self.base, self.adjusting) = (None, Some((id, before))); } }
        self.show(cx);
    }
    pub(super) fn effects_menu(&mut self, id: Id, cx: &mut Context<Self>) -> AnyElement { let cards = self.effect_cards(id, 82., cx); self.popup("studio-effects", 388., cx).padded().fit(560.).child(cards).into_any_element() }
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
                .when(n > 1 && i > 0, |d| d.child(self.mini(("studio-fx-up", i), "chevrons-up-down", tr("Earlier"), false).on_click(cx.listener(move |me, _, _, cx| { cx.stop_propagation(); me.fx_at = i - 1; me.edit(cx, |s| s.set(id, "effect", false, |l| l.effects.swap(i, i - 1))); }))))
                .child(self.mini(("studio-fx-eye", i), if e.on { "eye-open" } else { "studio/eye-off" }, tr("Show or hide"), false).on_click(cx.listener(move |me, _, _, cx| { cx.stop_propagation(); me.edit(cx, |s| s.set(id, "effect", false, |l| if let Some(e) = l.effects.get_mut(i) { e.on = !e.on; })); })))
                .child(self.mini(("studio-fx-bin", i), "bin", tr("Delete"), false).on_click(cx.listener(move |me, _, _, cx| { cx.stop_propagation(); me.edit(cx, |s| s.set(id, "effect", false, |l| if i < l.effects.len() { l.effects.remove(i); })); })))
                .on_click(cx.listener(move |me, _, _, cx| { me.fx_at = if open { usize::MAX } else { i }; me.show(cx); }));
            let mut card = div().rounded(px(9.)).bg(design::alpha(color::foreground(), 0.035)).border_1().border_color(color::border()).child(head);
            if open {
                let mut body = div().px(px(8.)).pb(px(8.)).flex().flex_col().gap(px(5.));
                for (k, f) in fields(&e.fx).into_iter().enumerate() { body = body.child(self.fx_field(id, i, k, f.value, f.name, cx)); }
                card = card.child(body);
            }
            list = list.child(card);
        }
        let add = design::Button::outline("studio-fx-add").sized(design::ButtonSize::Sm).icon("plus").label(tr("Add an effect")).relative().child(self.mark("fx-add")).on_click(cx.listener(move |me, _, _, cx| { me.pop_from = "fx-add".into(); me.pop = Some(Pop::Effects(id)); me.show(cx); }));
        div().flex().flex_col().gap(px(8.))
            .when(n == 0, |d| d.child(div().text_size(px(12.)).text_color(color::muted_foreground()).child(tr("Effects follow the layer as it changes; alter or remove them at any time."))))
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
        let mut menu: Vec<&str> = GROUPS.iter().flat_map(|g| g.1.iter().copied()).collect();
        all.sort(); menu.sort();
        assert_eq!(all, menu);
    }
}
