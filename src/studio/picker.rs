//! The colour picker: a disc in a ring of hues, the classic square, colours that go together, exact
//! values and palettes for the pen; the square alone for whatever else asks for a colour (`Target`).

use super::*;
use crate::design::{self, color};
use crate::input::{TextField, TextFieldEvent};
use moon_draw::doc::Kind;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part { Square, Hue, Alpha, Ring, Disc, Wheel, Bright }
const PARTS: usize = 7;

/// How the pen's colour is chosen.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Way { #[default] Disc, Classic, Harmony, Values, Palettes }
/// Which colours are offered beside the one chosen: turns around the wheel.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Accord { #[default] Complement, Split, Near, Three, Four }
impl Accord {
    const ALL: [Accord; 5] = [Accord::Complement, Accord::Split, Accord::Near, Accord::Three, Accord::Four];
    fn turns(self) -> &'static [f32] { match self { Accord::Complement => &[0.5], Accord::Split => &[5. / 12., 7. / 12.], Accord::Near => &[1. / 12., 11. / 12.], Accord::Three => &[1. / 3., 2. / 3.], Accord::Four => &[0.25, 0.5, 0.75] } }
    fn name(self) -> &'static str { match self { Accord::Complement => tr("Complementary"), Accord::Split => tr("Split"), Accord::Near => tr("Analogous"), Accord::Three => tr("Triadic"), Accord::Four => tr("Tetradic") } }
}
#[derive(Clone, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Palette { pub name: String, pub colours: Vec<[u8; 3]> }
/// The ones there are to begin with; their names are the app's.
fn ready() -> Vec<(&'static str, Vec<[u8; 3]>)> {
    let c = |v: &[u32]| v.iter().map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8]).collect::<Vec<_>>();
    vec![
        (tr("Basic"), c(&[0x000000, 0x3a3a40, 0x77777f, 0xb5b5bc, 0xffffff, 0xe5262d, 0xff7a1a, 0xffc71f, 0xfff06a, 0x8fd14f, 0x1f9d55, 0x12b5a6, 0x23a6f0, 0x2457d6, 0x5b2bd0, 0x9b3fe0, 0xe23fae, 0xff8fb7, 0x7a4a2b, 0xc99a6b])),
        (tr("Skin"), c(&[0xfff0e4, 0xffe0cc, 0xffd0b3, 0xf7bd9b, 0xeaa57f, 0xd98f68, 0xc27850, 0xa8623e, 0x8a4c2f, 0x6b3823, 0x4d281a, 0x331a12, 0xff9f8e, 0xe87367, 0xc24d4b, 0x8c2f38, 0xf6c7c0, 0xd9a0a6, 0xa77088, 0x6e4a69])),
        (tr("Hair and eyes"), c(&[0x15131a, 0x2c2430, 0x4a3328, 0x6d4a2f, 0x93683d, 0xc49a5a, 0xecc987, 0xf7e7bf, 0xb9402e, 0xe06a3b, 0xf29bb8, 0xb78be8, 0x7fb4f5, 0x8fe0d1, 0xe8ecf4, 0x2b5f9e, 0x2f8f6b, 0x9a6a2f, 0xc23a4c, 0x7345b8])),
        (tr("Pastel colours"), c(&[0xffd6e0, 0xffc4b8, 0xffe3b8, 0xfff6bf, 0xddf5c4, 0xc2f0dc, 0xc2ecf5, 0xc7d9ff, 0xdccbff, 0xf4c8f2, 0xf7efe6, 0xe8dff0, 0xd6e6e2, 0xf0d9c8, 0xcfd4e6, 0xffb3c7, 0xb5e3c0, 0xa9d6f0, 0xc4b0ee, 0xffcf9f])),
        (tr("Sunset"), c(&[0x1b1035, 0x35175a, 0x5a1f73, 0x8c2a7a, 0xbd3a73, 0xe25563, 0xf67c55, 0xffa54f, 0xffcf62, 0xffeea3, 0x2a2350, 0x4a3f7e, 0x7a6aa8, 0xb596c4, 0xe6c1d0, 0x0e2036, 0x1d3d5c, 0x37698a, 0x6aa3b5, 0xb7dbd6])),
        (tr("Forest"), c(&[0x0f1f17, 0x1b3626, 0x2a5238, 0x3f7350, 0x5f966a, 0x8ab887, 0xbcd8ad, 0xe9f2cf, 0x2f2417, 0x523d24, 0x7a5c35, 0xa4824f, 0xcfb27c, 0xefdcb0, 0x3d4a52, 0x667680, 0x96a7ad, 0xc8d5d5, 0xd98b3a, 0xb0492a])),
        (tr("Neon night"), c(&[0x07060f, 0x120d2b, 0x1d1450, 0x2c1b82, 0x4a27c4, 0x7b3bff, 0xb84dff, 0xff4dd8, 0xff2f8a, 0xff5a5a, 0xff9a3d, 0xffe14a, 0xb6ff4a, 0x3dff9b, 0x2ff7ea, 0x33b4ff, 0x2b6cff, 0xe6e4ff, 0x8a86c9, 0x3e3a6b])),
        (tr("Manga greys"), c(&[0x000000, 0x141414, 0x282828, 0x3c3c3c, 0x505050, 0x646464, 0x787878, 0x8c8c8c, 0xa0a0a0, 0xb4b4b4, 0xc8c8c8, 0xd7d7d7, 0xe6e6e6, 0xf2f2f2, 0xffffff, 0x1a1c24, 0x3b404f, 0x6d7488, 0xa6adbf, 0xdcdfe8])),
    ]
}
const CELLS: usize = 30;

/// The disc's place as saturation and brightness, and back: a square bent into a circle.
fn unbent(u: f32, v: f32) -> (f32, f32) {
    let l = u.hypot(v).max(1.);
    let (u, v) = (u / l, v / l);
    let k = 2. * std::f32::consts::SQRT_2;
    let f = |a: f32, b: f32| { let t = 2. + a * a - b * b; 0.5 * ((t + k * a).max(0.).sqrt() - (t - k * a).max(0.).sqrt()) };
    (f(u, v).clamp(-1., 1.), f(v, u).clamp(-1., 1.))
}
fn bent(x: f32, y: f32) -> (f32, f32) { (x * (1. - y * y / 2.).sqrt(), y * (1. - x * x / 2.).sqrt()) }
/// A round picture `n` wide, its rim soft; `f`: the colour at −1…1 and whether there is any (0–1).
fn round_picture(n: usize, f: impl Fn(f32, f32) -> ([u8; 3], f32)) -> Option<Arc<RenderImage>> {
    let r = n as f32 / 2.;
    let px: Vec<[u8; 4]> = (0..n * n).map(|i| { let (c, a) = f(((i % n) as f32 + 0.5 - r) / r, ((i / n) as f32 + 0.5 - r) / r); moon_draw::tile::premul([c[0], c[1], c[2], (a.clamp(0., 1.) * 255.) as u8]) }).collect();
    screen::image_of(n, n, &px)
}
/// The ring of hues and the wheel are drawn once, the disc again for each hue.
#[derive(Default)]
pub struct Rounds { ring: Option<Arc<RenderImage>>, wheel: Option<Arc<RenderImage>>, disc: Option<(u16, Arc<RenderImage>)> }
const RING: f32 = 0.84;
impl Rounds {
    fn ring(&mut self) -> Option<Arc<RenderImage>> {
        if self.ring.is_none() { let n = 480; let k = n as f32 / 2.; self.ring = round_picture(n, |x, y| { let e = x.hypot(y); (rgb_of((y.atan2(x) / std::f32::consts::TAU + 0.25).rem_euclid(1.), 1., 1.), ((1. - e) * k).min((e - RING) * k)) }); }
        self.ring.clone()
    }
    fn wheel(&mut self) -> Option<Arc<RenderImage>> {
        if self.wheel.is_none() { let n = 440; let k = n as f32 / 2.; self.wheel = round_picture(n, |x, y| { let e = x.hypot(y); (rgb_of((y.atan2(x) / std::f32::consts::TAU + 0.25).rem_euclid(1.), e.min(1.), 1.), (1. - e) * k) }); }
        self.wheel.clone()
    }
    fn disc(&mut self, hue: f32, old: &mut Vec<Arc<RenderImage>>) -> Option<Arc<RenderImage>> {
        let h = (hue * 720.) as u16;
        if self.disc.as_ref().is_none_or(|d| d.0 != h) {
            let n = 300; let k = n as f32 / 2.;
            let im = round_picture(n, |x, y| { let (s, v) = unbent(x, y); (rgb_of(hue, (s + 1.) / 2., (1. - v) / 2.), (1. - x.hypot(y)) * k) })?;
            if let Some((_, o)) = self.disc.replace((h, im)) { old.push(o); }
        }
        self.disc.as_ref().map(|d| d.1.clone())
    }
}

/// Whose colour is picked.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Target { #[default] Pen, Effect { layer: Id, at: usize, field: usize }, Fill(Id), From(Id), To(Id), Paper }

/// The picker's own state: which part is pulled, the parts' places, the code being typed.
#[derive(Default)]
pub struct Picking {
    part: Option<(Part, Target)>,
    /// The pen's picker's parts and another's: both can be there at once.
    bounds: Rc<RefCell<[[Bounds<Pixels>; PARTS]; 2]>>,
    code: [Option<(Entity<TextField>, Subscription)>; 2],
    rounds: Rounds,
}
fn bank(t: Target) -> usize { (t != Target::Pen) as usize }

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
        let Some((part, t)) = self.picking.part else { return };
        let b = self.picking.bounds.borrow()[bank(t)][part as usize];
        let (x, y) = ((f32::from(p.x - b.left()) / f32::from(b.size.width).max(1.)).clamp(0., 1.), (f32::from(p.y - b.top()) / f32::from(b.size.height).max(1.)).clamp(0., 1.));
        // from the middle, unheld
        let c = b.center();
        let r = f32::from(b.size.width).max(1.) / 2.;
        let (u, w) = (f32::from(p.x - c.x) / r, f32::from(p.y - c.y) / r);
        let turn = (w.atan2(u) / std::f32::consts::TAU + 0.25).rem_euclid(1.);
        let (mut h, mut s, mut v) = self.hsv_now(t);
        let mut a = self.colour_of(t)[3];
        match part {
            Part::Square => (s, v) = (x, 1. - y), Part::Hue => h = x.min(0.9999), Part::Alpha => a = (x * 255. + 0.5) as u8, Part::Bright => v = x,
            Part::Ring => h = turn.min(0.9999),
            Part::Disc => { let (x, y) = unbent(u, w); (s, v) = ((x + 1.) / 2., (1. - y) / 2.); }
            Part::Wheel => { h = turn.min(0.9999); s = u.hypot(w).min(1.); }
        }
        self.put_hsv(t, (h, s, v), a, true, cx);
    }
    fn put_hsv(&mut self, t: Target, (h, s, v): (f32, f32, f32), a: u8, live: bool, cx: &mut Context<Self>) {
        if t == Target::Pen { self.hsv = (h, s, v); } else { self.hsv2 = (h, s, v); }
        let c = rgb_of(h, s, v);
        self.put_colour(t, [c[0], c[1], c[2], a], live, cx);
    }
    pub(super) fn picked(&mut self, cx: &mut Context<Self>) -> bool {
        if self.picking.part.take().is_none() { return false }
        self.sm().settle();
        self.show(cx);
        true
    }
    pub(super) fn is_picking(&self) -> bool { self.picking.part.is_some() }

    fn code_field(&mut self, t: Target, window: &mut Window, cx: &mut Context<Self>) -> (Entity<TextField>, bool) {
        let i = bank(t);
        if self.picking.code[i].is_none() {
            let f = cx.new(|cx| { let mut t = TextField::new("", cx); t.size = 12.; t.line_height = 18.; t.max_len = Some(9); t });
            let sub = cx.subscribe_in(&f, window, move |me, f, ev: &TextFieldEvent, window, cx| match ev {
                TextFieldEvent::Changed => if let Some(c) = read_code(&f.read(cx).text) {
                    if !f.focus_handle(cx).is_focused(window) { return }
                    let t = if i == 0 { Target::Pen } else { me.hsv_of };
                    if t == Target::Pen { me.set_color([c[0], c[1], c[2]], cx); } else { me.hsv2 = hsv([c[0], c[1], c[2]]); me.put_colour(t, c, false, cx); }
                },
                TextFieldEvent::Submit | TextFieldEvent::Cancel => me.focus(window, cx),
                _ => {}
            });
            self.picking.code[i] = Some((f, sub));
        }
        let f = self.picking.code[i].as_ref().unwrap().0.clone();
        let on = f.focus_handle(cx).is_focused(window);
        let want = code(self.colour_of(t));
        if !on && f.read(cx).text != want { f.update(cx, |f, cx| f.set_text(&want, cx)); }
        (f, on)
    }
    fn place(&self, t: Target, part: Part) -> impl IntoElement + use<> { let b = self.picking.bounds.clone(); canvas(move |r, _, _| b.borrow_mut()[bank(t)][part as usize] = r, |_, _, _, _| {}).absolute().inset_0() }
    fn pull(&self, t: Target, part: Part, cx: &mut Context<Self>) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
        let w = cx.weak_entity();
        on(&w, move |me, ev: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            me.focus(window, cx);
            // the ring is around the disc: what is pressed says which
            let part = if matches!(part, Part::Disc | Part::Ring) { let b = me.picking.bounds.borrow()[bank(t)][Part::Ring as usize]; let d = ev.position - b.center(); if f32::from(d.x).hypot(f32::from(d.y)) > f32::from(b.size.width) / 2. * (RING - 0.02) { Part::Ring } else { Part::Disc } } else { part };
            me.picking.part = Some((part, t));
            me.pick_to(ev.position, cx);
        })
    }
    fn code_box(&mut self, t: Target, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (field, on) = self.code_field(t, window, cx);
        div().id("studio-code").h(px(28.)).flex_1().px(px(8.)).rounded(px(7.)).border_1().border_color(if on { color::ring() } else { color::border() }).bg(color::field()).flex().items_center().gap(px(4.)).text_size(px(12.))
            .child(div().text_color(color::muted_foreground()).child("#")).child(div().flex_1().child(field))
    }
    fn cell(&self, id: impl Into<ElementId>, c: [u8; 3], h: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        div().id(id).h(px(h)).rounded(px(5.)).border_1().border_color(if c == self.prefs.color { color::foreground() } else { color::border() }).bg(hue_color(c)).cursor_control().on_click(cx.listener(move |me, _, _, cx| me.set_color(c, cx)))
    }

    /// The pen's colour, chosen as one likes best.
    pub(super) fn colour_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        const W: f32 = 270.;
        let t = Target::Pen;
        let (h, s, v) = self.hsv;
        let now = self.prefs.color;
        let knob = |c: Hsla, k: f32| div().absolute().size(px(k)).ml(px(-k / 2.)).mt(px(-k / 2.)).rounded_full().border_2().border_color(white()).bg(c).shadow(design::shadow::sm_rest());
        let turned = |h: f32, r: f32| { let g = (h - 0.25) * std::f32::consts::TAU; ((1. + r * g.cos()) / 2., (1. + r * g.sin()) / 2.) };
        let picture = |im: Option<Arc<RenderImage>>, k: f32| div().absolute().left(px(W * (1. - k) / 2.)).top(px(W * (1. - k) / 2.)).size(px(W * k)).children(im.map(|im| img(ImageSource::Render(im)).size_full()));
        let mut old = vec![];
        let body: AnyElement = match self.prefs.way {
            Way::Disc => {
                let (ring, disc) = (self.picking.rounds.ring(), self.picking.rounds.disc(h, &mut old));
                let k = RING - 0.08;
                let a = turned(h, (1. + RING) / 2.);
                let (dx, dy) = bent(s * 2. - 1., 1. - v * 2.);
                div().id("colour-disc").relative().size(px(W)).mx_auto().cursor(CursorStyle::Crosshair)
                    .child(picture(ring, 1.).child(self.place(t, Part::Ring))).child(picture(disc, k).child(self.place(t, Part::Disc)))
                    .child(knob(hue_color(rgb_of(h, 1., 1.)), 24.).left(relative(a.0)).top(relative(a.1)))
                    .child(knob(hue_color(now), 24.).left(relative(0.5 + dx * k / 2.)).top(relative(0.5 + dy * k / 2.)))
                    .on_mouse_down(MouseButton::Left, self.pull(t, Part::Disc, cx)).into_any_element()
            }
            Way::Classic => {
                div().flex().flex_col().gap(px(12.)).child(self.square(t, 200., cx)).child(self.hue_bar(t, cx)).child(self.bright_bar(t, cx)).into_any_element()
            }
            Way::Harmony => {
                let wheel = self.picking.rounds.wheel();
                let accord = self.prefs.accord;
                let others: Vec<[u8; 3]> = accord.turns().iter().map(|d| rgb_of((h + d).rem_euclid(1.), s, v)).collect();
                let k = 0.86;
                let place = |h: f32| { let p = turned(h, s); (0.5 + (p.0 - 0.5) * k, 0.5 + (p.1 - 0.5) * k) };
                let here = place(h);
                let names: Vec<(&str, &str)> = Accord::ALL.iter().map(|a| ("", a.name())).collect();
                div().flex().flex_col().gap(px(8.))
                    .child(div().id("colour-wheel").relative().w(px(W)).h(px(W * 0.9)).mt(px(-W * 0.05)).mx_auto().cursor(CursorStyle::Crosshair)
                        .child(picture(wheel, k).child(self.place(t, Part::Wheel)).child(div().absolute().inset_0().rounded_full().bg(hsla(0., 0., 0., 1. - v))))
                        .children(accord.turns().iter().zip(&others).map(|(d, c)| { let p = place((h + d).rem_euclid(1.)); knob(hue_color(*c), 18.).left(relative(p.0)).top(px(p.1 * W)) }))
                        .child(knob(hue_color(now), 26.).left(relative(here.0)).top(px(here.1 * W)))
                        .on_mouse_down(MouseButton::Left, self.pull(t, Part::Wheel, cx)))
                    .child(self.bright_bar(t, cx))
                    .child(div().flex().gap(px(6.)).child(div().flex_1().child(self.cell("accord-own", now, 28., cx))).children(others.into_iter().enumerate().map(|(i, c)| div().flex_1().child(self.cell(("accord", i), c, 28., cx)))))
                    .child(div().flex().flex_wrap().gap(px(4.)).children(names.into_iter().enumerate().map(|(i, (_, n))| {
                        let on = Accord::ALL[i] == accord;
                        div().id(("accord-name", i)).h(px(24.)).px(px(8.)).rounded_full().flex().items_center().text_size(px(11.5)).cursor_control().bg(design::alpha(if on { color::primary() } else { color::foreground() }, if on { 0.25 } else { 0.06 })).child(n.to_string()).on_click(cx.listener(move |me, _, _, cx| { me.prefs.accord = Accord::ALL[i]; me.show(cx); }))
                    }))).into_any_element()
            }
            Way::Values => {
                let deg = pieces::Span::new(0., 360., "°");
                let p = pieces::Span::PERCENT;
                let byte = pieces::Span::new(0., 255., "");
                let set = move |me: &mut Self, i: usize, x: f32, cx: &mut Context<Self>| { let (h, s, v) = me.hsv; let to = match i { 0 => ((x / 360.).min(0.9999), s, v), 1 => (h, x, v), _ => (h, s, x) }; me.put_hsv(Target::Pen, to, 255, true, cx); };
                let chan = move |me: &mut Self, i: usize, x: f32, cx: &mut Context<Self>| { let mut c = me.prefs.color; c[i] = x.round() as u8; me.set_color(c, cx); };
                div().flex().flex_col().gap(px(6.)).child(div().h(px(44.)).rounded(px(9.)).border_1().border_color(color::border()).bg(hue_color(now)))
                    .child(self.bar("col-h", tr("Hue"), h * 360., deg, cx, move |me, v, _, cx| set(me, 0, v, cx))).child(self.bar("col-s", tr("Saturation"), s, p, cx, move |me, v, _, cx| set(me, 1, v, cx))).child(self.bar("col-v", tr("Brightness"), v, p, cx, move |me, v, _, cx| set(me, 2, v, cx)))
                    .child(div().h(px(4.)))
                    .child(self.bar("col-r", tr("Red"), now[0] as f32, byte, cx, move |me, v, _, cx| chan(me, 0, v, cx))).child(self.bar("col-g", tr("Green"), now[1] as f32, byte, cx, move |me, v, _, cx| chan(me, 1, v, cx))).child(self.bar("col-b", tr("Blue"), now[2] as f32, byte, cx, move |me, v, _, cx| chan(me, 2, v, cx)))
                    .child(div().flex().child(self.code_box(t, window, cx))).into_any_element()
            }
            Way::Palettes => self.palettes(cx).into_any_element(),
        };
        self.screen.retire(old);
        let ways = [(Way::Disc, tr("Disc")), (Way::Classic, tr("Classic")), (Way::Harmony, tr("Harmony")), (Way::Values, tr("Values")), (Way::Palettes, tr("Palettes"))];
        let names: Vec<(&str, &str)> = ways.iter().map(|w| ("", w.1)).collect();
        let at = ways.iter().position(|w| w.0 == self.prefs.way).unwrap_or(0);
        let recent: Vec<[u8; 3]> = self.prefs.recent.iter().take(10).copied().collect();
        let free = recent.len()..10;
        let back = self.prefs.back;
        let mine = self.palette_now();
        let slim = self.prefs.way != Way::Palettes;
        div().flex().flex_col().gap(px(10.))
            .child(div().flex().items_center().gap(px(6.))
                .child(div().flex_1().h(px(26.)).rounded(px(7.)).overflow_hidden().border_1().border_color(color::border()).flex()
                    .child(div().id("col-now").flex_1().h_full().bg(hue_color(now)))
                    .child(div().id("col-back").w(px(46.)).h_full().bg(hue_color(back)).cursor_control().tip_label(format!("{} — X", tr("Swap the two colours")), crate::ui::TipSide::Below).on_click(cx.listener(|me, _, _, cx| me.swap_colours(cx)))))
                .child(self.mini("studio-dropper", "studio/dropper", tr("Pick from the canvas (I)"), self.tool == Tool::Picker).on_click(cx.listener(|me, _, _, cx| { me.base = None; me.set_tool(Tool::Picker, cx) }))))
            .child(body)
            .when(slim, |d| d
                .child(div().flex().items_center().justify_between().child(heading(tr("Last ones"))).child(div().id("col-clear").text_size(px(11.)).text_color(color::muted_foreground()).cursor_control().hover(|s| s.text_color(color::foreground())).child(tr("Clear")).on_click(cx.listener(|me, _, _, cx| { me.prefs.recent.clear(); me.show(cx); }))))
                .child(div().flex().gap(px(4.)).children(recent.into_iter().enumerate().map(|(i, c)| self.cell(("studio-recent", i), c, 22., cx).flex_1())).children(free.map(|_| div().flex_1().h(px(22.)).rounded(px(5.)).bg(design::alpha(color::foreground(), 0.05)))))
                .child(heading(mine.0)).child(div().flex().flex_col().gap(px(3.)).children(mine.1.chunks(10).enumerate().map(|(r, row)| div().flex().gap(px(3.)).children(row.iter().enumerate().map(|(i, c)| self.cell(("col-mine", r * 10 + i), *c, 20., cx).flex_1())).children((row.len()..10).map(|_| div().flex_1()))).collect::<Vec<_>>())))
            .child(self.choose("colour-ways", &names, at, cx, move |me, i, _| me.prefs.way = ways[i].0))
    }
    /// The palette shown beside every way of choosing.
    fn palette_now(&self) -> (String, Vec<[u8; 3]>) {
        let own = self.prefs.palettes.len();
        if let Some(p) = self.prefs.palettes.get(self.prefs.palette) { return (p.name.clone(), p.colours.clone()) }
        let r = ready();
        let (n, c) = &r[(self.prefs.palette - own).min(r.len() - 1)];
        (n.to_string(), c.clone())
    }
    fn palettes(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let own = self.prefs.palettes.len();
        let all: Vec<(String, Vec<[u8; 3]>)> = self.prefs.palettes.iter().map(|p| (p.name.clone(), p.colours.clone())).chain(ready().into_iter().map(|(n, c)| (n.to_string(), c))).collect();
        let tool = |id: &'static str, icon: &str, name: &str| div().id(id).h(px(28.)).flex_1().rounded(px(8.)).bg(design::alpha(color::foreground(), 0.06)).hover(|s| s.bg(design::alpha(color::foreground(), 0.11))).flex().items_center().justify_center().gap(px(5.)).text_size(px(12.)).cursor_control().child(design::icon(icon, 14., color::foreground())).child(name.to_string());
        let mut list = div().flex().flex_col().gap(px(10.));
        for (k, (name, colours)) in all.into_iter().enumerate() {
            let mine = k < own;
            let on = k == self.prefs.palette;
            let head = div().id(("palette-head", k)).h(px(24.)).flex().items_center().gap(px(6.)).cursor_control().child(div().flex_1().truncate().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).child(name))
                .when(on, |d| d.child(design::icon("check", 14., color::primary())))
                .when(mine, |d| d.child(self.mini(("palette-bin", k), "bin", tr("Delete"), false).on_click(cx.listener(move |me, _, _, cx| { cx.stop_propagation(); if k < me.prefs.palettes.len() { me.prefs.palettes.remove(k); } me.prefs.palette = me.prefs.palette.saturating_sub((me.prefs.palette > k) as usize); me.show(cx); }))))
                .on_click(cx.listener(move |me, _, _, cx| { me.prefs.palette = k; me.show(cx); }));
            let cells = if mine { CELLS.max(colours.len()) } else { colours.len() };
            let rows = (0..cells.div_ceil(10)).map(|r| div().flex().gap(px(3.)).children((0..10).map(|i| { let n = r * 10 + i; match colours.get(n) {
                Some(c) => self.cell(SharedString::from(format!("palette-{k}-{n}")), *c, 22., cx).flex_1().when(mine, |d| d.on_mouse_down(MouseButton::Right, cx.listener(move |me, _, _, cx| { cx.stop_propagation(); if let Some(p) = me.prefs.palettes.get_mut(k) && n < p.colours.len() { p.colours.remove(n); } me.show(cx); }))),
                None if mine => div().id(SharedString::from(format!("palette-{k}-{n}"))).flex_1().h(px(22.)).rounded(px(5.)).bg(design::alpha(color::foreground(), 0.06)).cursor_control().hover(|s| s.bg(design::alpha(color::primary(), 0.3))).on_click(cx.listener(move |me, _, _, cx| { let c = me.prefs.color; if let Some(p) = me.prefs.palettes.get_mut(k) { p.colours.push(c); } me.show(cx); })),
                None => div().id(SharedString::from(format!("palette-{k}-{n}"))).flex_1(),
            } }))).collect::<Vec<_>>();
            list = list.child(div().flex().flex_col().gap(px(3.)).child(head).children(rows));
        }
        div().flex().flex_col().gap(px(10.))
            .child(div().flex().gap(px(6.))
                .child(tool("palette-new", "plus", tr("New palette")).on_click(cx.listener(|me, _, _, cx| { let c = me.prefs.color; me.new_palette(vec![c], cx); })))
                .child(tool("palette-from", "studio/picture", tr("From the drawing")).tip_label(tr("The colours this drawing is made of").to_string(), crate::ui::TipSide::Below).on_click(cx.listener(|me, _, _, cx| { let v = me.drawn_colours(); if !v.is_empty() { me.new_palette(v, cx); } }))))
            .child(div().id("palette-list").h(px(330.)).overflow_y_scroll().child(list))
            .child(div().text_size(px(11.)).text_color(color::muted_foreground()).child(tr("An empty cell keeps the colour in hand; the right button takes one out.")))
    }
    fn new_palette(&mut self, colours: Vec<[u8; 3]>, cx: &mut Context<Self>) {
        let name = (1..).map(|i| format!("{} {i}", tr("Palette"))).find(|n| !self.prefs.palettes.iter().any(|p| p.name == *n)).unwrap_or_default();
        self.prefs.palettes.insert(0, Palette { name, colours });
        self.prefs.palette = 0;
        self.show(cx);
    }
    /// The colours the drawing is mostly made of, dark to light.
    fn drawn_colours(&mut self) -> Vec<[u8; 3]> { let (_, _, px) = self.composer.small(160); mostly(&px, 20) }

    /// Saturation across, brightness up.
    fn square(&self, t: Target, height: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let (h, s, v) = self.hsv_now(t);
        let clear = |c: Hsla| design::alpha(c, 0.);
        div().id(("studio-sv", bank(t))).relative().w_full().h(px(height)).rounded(px(8.)).overflow_hidden().cursor(CursorStyle::Crosshair).bg(hue_color(rgb_of(h, 1., 1.)))
            .child(div().absolute().inset_0().bg(linear_gradient(90., linear_color_stop(white(), 0.), linear_color_stop(clear(white()), 1.))))
            .child(div().absolute().inset_0().bg(linear_gradient(180., linear_color_stop(clear(black()), 0.), linear_color_stop(black(), 1.))))
            .child(self.place(t, Part::Square)).child(round_knob(hue_color(rgb_of(h, s, v))).left(relative(s)).top(relative(1. - v)).ml(px(-7.)).mt(px(-7.)))
            .on_mouse_down(MouseButton::Left, self.pull(t, Part::Square, cx))
    }
    fn hue_bar(&self, t: Target, cx: &mut Context<Self>) -> Stateful<Div> {
        let h = self.hsv_now(t).0;
        // six pieces: a gradient has two ends
        let hues = div().absolute().inset_0().flex().rounded_full().overflow_hidden().children((0..6).map(|i| div().flex_1().h_full().bg(linear_gradient(90., linear_color_stop(hue_color(rgb_of(i as f32 / 6., 1., 1.)), 0.), linear_color_stop(hue_color(rgb_of((i + 1) as f32 / 6., 1., 1.)), 1.)))));
        thin("studio-hue").child(hues).child(self.place(t, Part::Hue)).child(round_knob(hue_color(rgb_of(h, 1., 1.))).left(relative(h)).ml(px(-7.)).top(px(-1.))).on_mouse_down(MouseButton::Left, self.pull(t, Part::Hue, cx))
    }
    fn bright_bar(&self, t: Target, cx: &mut Context<Self>) -> Stateful<Div> {
        let (h, s, v) = self.hsv_now(t);
        thin("studio-bright").child(div().absolute().inset_0().rounded_full().bg(linear_gradient(90., linear_color_stop(black(), 0.), linear_color_stop(hue_color(rgb_of(h, s, 1.)), 1.)))).child(self.place(t, Part::Bright)).child(round_knob(hue_color(rgb_of(h, s, v))).left(relative(v)).ml(px(-7.)).top(px(-1.))).on_mouse_down(MouseButton::Left, self.pull(t, Part::Bright, cx))
    }

    /// `alpha`: how much it covers can be set too.
    pub(super) fn picker(&mut self, t: Target, height: f32, alpha: bool, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let now = self.colour_of(t);
        let clear = |c: Hsla| design::alpha(c, 0.);
        let solid = hue_color([now[0], now[1], now[2]]);
        let (square, hue) = (self.square(t, height, cx), self.hue_bar(t, cx));
        let clearness = alpha.then(|| thin("studio-alpha").bg(design::alpha(color::foreground(), 0.12)).child(div().absolute().inset_0().rounded_full().bg(linear_gradient(90., linear_color_stop(clear(solid), 0.), linear_color_stop(solid, 1.)))).child(self.place(t, Part::Alpha)).child(round_knob(solid).left(relative(now[3] as f32 / 255.)).ml(px(-7.)).top(px(-1.))).on_mouse_down(MouseButton::Left, self.pull(t, Part::Alpha, cx)));
        let code = self.code_box(t, window, cx);
        let recent: Vec<[u8; 3]> = self.prefs.recent.iter().take(9).copied().collect();
        let free = recent.len()..9;
        div().flex().flex_col().gap(px(10.)).child(square).child(hue).children(clearness)
            .child(div().flex().items_center().gap(px(8.))
                .when(t == Target::Pen, |d| d.child(self.two_colours(28., cx)))
                .when(t != Target::Pen, |d| d.child(div().size(px(28.)).flex_none().rounded(px(7.)).border_1().border_color(color::border()).bg({ let mut c = solid; c.a = now[3] as f32 / 255.; c })))
                .child(code)
                .when(t == Target::Pen, |d| d.child(self.mini("studio-dropper", "studio/dropper", tr("Pick from the canvas (I)"), self.tool == Tool::Picker).on_click(cx.listener(|me, _, _, cx| me.set_tool(Tool::Picker, cx)))))
                .when(t != Target::Pen, |d| d.child(self.mini("studio-use-pen", "studio/brush", tr("The pen's colour"), false).on_click(cx.listener(move |me, _, _, cx| { let c = me.prefs.color; me.hsv2 = hsv(c); me.put_colour(t, [c[0], c[1], c[2], now[3]], false, cx); })))))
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

fn round_knob(c: Hsla) -> Div { div().absolute().size(px(14.)).rounded_full().border_2().border_color(white()).bg(c).shadow(design::shadow::sm_rest()) }
fn thin(id: &'static str) -> Stateful<Div> { div().id(id).relative().w_full().h(px(12.)).rounded_full().cursor(CursorStyle::ResizeLeftRight) }
/// The `n` colours `px` is mostly made of: the crowd is halved again and again where it is widest.
fn mostly(px: &[[u8; 4]], n: usize) -> Vec<[u8; 3]> {
    let all: Vec<[u8; 3]> = px.iter().filter(|p| p[3] > 128).map(|p| { let q = moon_draw::tile::straight(*p); [q[0], q[1], q[2]] }).collect();
    if all.is_empty() { return vec![] }
    let wide = |v: &[[u8; 3]]| (0..3).map(|i| { let (a, b) = v.iter().fold((255, 0), |(a, b), c| (c[i].min(a), c[i].max(b))); (b as i32 - a as i32, i) }).max().unwrap_or((0, 0));
    let mut sets = vec![all];
    while sets.len() < n {
        let Some((k, (w, i))) = sets.iter().enumerate().map(|(k, v)| (k, wide(v))).max_by_key(|(_, (w, _))| *w) else { break };
        if w < 14 { break }
        let mut v = sets.swap_remove(k);
        v.sort_unstable_by_key(|c| c[i]);
        // where the crowd is parted, not in the middle of one colour
        let (a, b) = (v[0][i] as u32, v[v.len() - 1][i] as u32);
        let at = v.partition_point(|c| (c[i] as u32) <= (a + b) / 2).clamp(1, v.len() - 1);
        let rest = v.split_off(at);
        sets.push(v); sets.push(rest);
    }
    let mut out: Vec<[u8; 3]> = sets.iter().map(|v| std::array::from_fn(|i| (v.iter().map(|c| c[i] as u64).sum::<u64>() / v.len() as u64) as u8)).collect();
    out.sort_by_key(|c| c[0] as u32 * 3 + c[1] as u32 * 6 + c[2] as u32);
    out.dedup();
    out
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
    fn the_disc_holds_the_whole_square() {
        for (x, y) in [(0., 0.), (1., 1.), (-1., 0.4), (0.3, -0.8)] { let (u, v) = bent(x, y); assert!(u.hypot(v) <= 1.0001); let (a, b) = unbent(u, v); assert!((a - x).abs() < 2e-3 && (b - y).abs() < 2e-3, "{x} {y} {a} {b}"); }
    }
    #[test]
    fn a_drawing_gives_its_own_colours() {
        let px: Vec<[u8; 4]> = (0..900).map(|i| if i < 100 { [200, 20, 20, 255] } else if i < 300 { [20, 30, 200, 255] } else if i < 400 { [0; 4] } else { [255; 4] }).collect();
        assert_eq!(mostly(&px, 20), [[20, 30, 200], [200, 20, 20], [255; 3]]);
    }
    #[test]
    fn codes_are_read_short_and_long() {
        assert_eq!(read_code("#0af"), Some([0, 170, 255, 255]));
        assert_eq!(read_code("0AFF1080"), Some([10, 255, 16, 128]));
        assert_eq!(code([10, 255, 16, 128]), "0AFF1080");
        assert!(read_code("12").is_none() && read_code("zzz").is_none());
    }
}
