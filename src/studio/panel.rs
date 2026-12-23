//! The right side: colour, brush, effects or pose on top, the layers under it.

use super::pieces::Span;
use super::*;
use crate::design::{self, color};
use crate::input::{TextField, TextFieldEvent};
use moon_draw::blend::Blend;
use moon_draw::compose;
use moon_draw::doc::Gradient;
use moon_draw::tile::Pixels;
use std::collections::HashMap;

pub const W: f32 = 276.;
const ROW: f32 = 46.;
const TOP: f32 = 330.;
/// The colours a layer can be marked with.
const TAGS: [u32; 7] = [0, 0xef4444, 0xf59e0b, 0x22c55e, 0x06b6d4, 0x3b82f6, 0xa855f7];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tab { #[default] Color, Brush, Effects, Pose }

pub struct Renaming { id: Id, field: Entity<TextField>, _subs: [Subscription; 2] }
/// Where a layer being dragged would land: in `group`, over the one at `at` (counted without it).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct DropAt { row: usize, place: Lands }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Lands { Over, Into, Under }
/// A layer in the hand.
struct Held { id: Id, name: SharedString }
struct Ghost(SharedString);
impl Render for Ghost { fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement { div().px(px(10.)).h(px(28.)).flex().items_center().rounded(px(8.)).bg(color::popover()).shadow(design::shadow::popover()).text_size(px(12.5)).font_family(crate::theme::ui_family()).text_color(color::foreground()).child(self.0.clone()) } }

/// Layers small, made again only when their pixels changed.
#[derive(Default)]
pub struct Thumbs { made: HashMap<(usize, Id), (Pixels, (i32, i32), Arc<RenderImage>)>, }
impl Thumbs {
    fn of(&mut self, page: usize, doc: &Doc, l: &Layer) -> Option<Arc<RenderImage>> {
        let key = (page, l.id);
        if let Some((p, s, im)) = self.made.get(&key) && *s == (doc.w, doc.h) && p.same(&l.pixels) { return Some(im.clone()) }
        let (w, h, px) = compose::thumb(doc, l, 72);
        let im = screen::image_of(w, h, &px)?;
        self.made.insert(key, (l.pixels.clone(), (doc.w, doc.h), im.clone()));
        Some(im)
    }
}

pub fn render(me: &mut StudioView, window: &mut Window, cx: &mut Context<StudioView>) -> impl IntoElement {
    let l = me.s().layer().cloned();
    let fx = l.as_ref().map_or(0, |l| l.effects.len());
    let names = [(Tab::Color, "palette", tr("Colour")), (Tab::Brush, "studio/brush", tr("Brush")), (Tab::Effects, "studio/fx", tr("Effects")), (Tab::Pose, "studio/pose", tr("Pose"))];
    let scene = me.scene().is_some();
    let tabs = div().flex_none().h(px(40.)).px(px(8.)).flex().items_center().gap(px(2.)).children(names.into_iter().filter(|n| scene || n.0 != Tab::Pose).enumerate().map(|(i, (t, icon, name))| {
        let on = me.tab == t;
        div().id(("studio-tab", i)).h(px(28.)).px(px(9.)).rounded(px(8.)).flex().items_center().gap(px(6.)).text_size(px(12.5)).cursor_control()
            .when(on, |d| d.bg(design::alpha(color::foreground(), 0.08)).font_weight(FontWeight::MEDIUM))
            .when(!on, |d| d.text_color(color::muted_foreground()).hover(|s| s.text_color(color::foreground())))
            .child(design::icon(icon, 15., if on { color::primary() } else { color::muted_foreground() }))
            // with a fourth there is room for the open one's name
            .map(|d| if on || !scene { d.child(name) } else { d.tip_label(name.to_string(), crate::ui::TipSide::Below) })
            .when(t == Tab::Effects && fx > 0, |d| d.child(div().px(px(5.)).rounded_full().bg(design::alpha(color::primary(), 0.22)).text_size(px(10.5)).child(fx.to_string())))
            .on_click(cx.listener(move |me, _, _, cx| { me.tab = t; me.show(cx); }))
    }));
    let body = match me.tab { Tab::Color => me.picker(picker::Target::Pen, 178., false, window, cx), Tab::Brush => me.brush_tab(cx), Tab::Effects => me.effects_tab(cx), Tab::Pose => me.pose_tab(cx) };
    let top = if me.tab == Tab::Pose { 430. } else { TOP };
    div().id("studio-right").size_full().occlude().flex().flex_col().bg(color::background()).border_l_1().border_color(color::border())
        .font_family(crate::theme::ui_family()).text_size(px(13.)).text_color(color::foreground())
        .child(tabs)
        .child(div().id("studio-top-scroll").flex_none().max_h(px(top)).px(px(12.)).pb(px(12.)).overflow_y_scroll().child(body))
        .child(div().h(px(1.)).flex_none().bg(color::border()))
        .child(me.layers(l, window, cx))
}

impl StudioView {
    fn layers(&mut self, active: Option<Arc<Layer>>, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let button = |id: &'static str, icon: &str, tip: &str| self.mini(id, icon, tip, false);
        let head = div().flex_none().h(px(40.)).pl(px(12.)).pr(px(6.)).flex().items_center().gap(px(2.))
            .child(div().flex_1().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(tr("Layers")))
            .child(button("studio-new", "studio/layer-add", tr("New layer (Ctrl+Shift+N)")).on_click(cx.listener(|me, _, _, cx| me.new_layer(cx))))
            .child(button("studio-new-group", "folder-plus", tr("Put the layer in a group (Ctrl+G)")).on_click(cx.listener(|me, _, window, cx| me.run(keys::Do::Group, window, cx))))
            .child(button("studio-more", "plus", tr("More kinds of layers")).relative().child(self.mark("add-layer")).on_click(cx.listener(|me, _, _, cx| { me.pop_from = "add-layer".into(); me.pop = Some(Pop::AddLayer); me.show(cx); })))
            .child(button("studio-bin", "bin", tr("Delete the layer")).on_click(cx.listener(|me, _, _, cx| { let id = me.s().active; me.edit(cx, |s| s.remove(id)); })));
        let options = active.map(|l| self.layer_options(&l, cx));
        let rows = self.s().doc.rows(false);
        let mut list = div().flex().flex_col().pb(px(40.));
        for (i, (l, depth)) in rows.iter().enumerate() { list = list.child(self.row(i, l, *depth, window, cx)); }
        // the paper lies under everything
        let paper = self.s().doc.paper;
        list = list.child(div().id("studio-paper").h(px(34.)).mx(px(6.)).px(px(8.)).rounded(px(8.)).flex().items_center().gap(px(8.)).text_size(px(12.)).text_color(color::muted_foreground())
            .child(div().id("studio-paper-colour").relative().size(px(18.)).rounded(px(5.)).border_1().border_color(color::border()).cursor_control().map(|d| match paper { Some(c) => d.bg(hue_color(c)), None => d }).child(self.mark("paper"))
                .on_click(cx.listener(|me, _, _, cx| { me.pop_from = "paper".into(); me.ask_colour(picker::Target::Paper, cx); })))
            .child(div().flex_1().child(tr("Paper")))
            .child(self.mini("studio-paper-eye", if paper.is_some() { "eye-open" } else { "studio/eye-off" }, tr("Clear background"), false).on_click(cx.listener(|me, _, _, cx| { me.edit(cx, |s| s.change("crop", |s| { s.doc.paper = if s.doc.paper.is_some() { None } else { Some([255; 3]) }; true })); }))));
        div().flex_1().min_h_0().flex().flex_col().child(head).children(options)
            .child(div().id("studio-layers").flex_1().min_h_0().overflow_y_scroll().on_drag_move::<Held>(cx.listener(|me, _: &DragMoveEvent<Held>, _, _| { let _ = me; })).child(list))
    }

    fn layer_options(&self, l: &Arc<Layer>, cx: &mut Context<Self>) -> Div {
        let id = l.id;
        let flag = |key: &'static str, icon: &str, tip: &str, on: bool| self.mini(key, icon, tip, on);
        let w = cx.weak_entity();
        let set = |f: fn(&mut Layer)| on(&w, move |me, _: &ClickEvent, _, cx| { me.edit(cx, |s| s.set(id, "layer", false, f)); });
        div().flex_none().px(px(8.)).pb(px(8.)).flex().flex_col().gap(px(6.))
            .child(div().flex().gap(px(6.))
                .child(div().id("studio-blend").relative().h(px(28.)).w(px(112.)).flex_none().px(px(8.)).rounded(px(7.)).bg(design::alpha(color::foreground(), 0.06)).hover(|s| s.bg(design::alpha(color::foreground(), 0.09))).flex().items_center().justify_between().gap(px(4.)).text_size(px(12.)).cursor_control()
                    .child(div().truncate().child(names::blend(l.blend))).child(design::icon("chevron-down", 13., color::muted_foreground())).child(self.mark("blend"))
                    .on_click(cx.listener(move |me, _, _, cx| { me.pop_from = "blend".into(); me.pop = Some(Pop::Blend(id)); me.show(cx); })))
                .child(div().flex_1().child(self.bar("studio-layer-opacity", tr("Opacity"), l.opacity, Span::PERCENT, cx, move |me, v, done, cx| { me.edit(cx, |s| { s.set(id, "opacity", true, |l| l.opacity = v); if done { s.settle(); } }); }))))
            .child(div().flex().items_center().justify_between()
                .child(flag("studio-clip", "studio/clip", tr("Clip to the layer under it"), l.clip).on_click(set(|l| l.clip = !l.clip)))
                .child(flag("studio-alpha", "studio/alpha", tr("Lock what is clear"), l.lock_alpha).on_click(set(|l| l.lock_alpha = !l.lock_alpha)))
                .child(flag("studio-lock", if l.locked { "lock" } else { "lock-open" }, tr("Lock the layer"), l.locked).on_click(set(|l| l.locked = !l.locked)))
                .child(flag("studio-mask", "studio/mask", tr("Mask (from the selection)"), l.mask.is_some()).on_click(cx.listener(move |me, _, _, cx| { if me.s().doc.get(id).is_some_and(|l| l.mask.is_some()) { me.sm().on_mask ^= true; me.show(cx); } else { me.edit(cx, |s| s.add_mask(id)); } })))
                .child(flag("studio-ref", "studio/target", tr("The bucket and wand follow this layer"), l.reference).on_click(set(|l| l.reference = !l.reference)))
                .child(flag("studio-draft", "studio/draft", tr("Draft: left out of exports"), l.draft).on_click(set(|l| l.draft = !l.draft)))
                .child(flag("studio-layer-colour", "studio/adjust", tr("Layer colour (blue sketch)"), l.effects.iter().any(|e| e.fx.name() == "layer-color")).on_click(cx.listener(move |me, _, _, cx| { me.edit(cx, |s| s.set(id, "effect", false, |l| match l.effects.iter().position(|e| e.fx.name() == "layer-color") { Some(i) => { l.effects.remove(i); } None => l.effects.push(moon_draw::effects::Effect { fx: moon_draw::effects::Fx::LayerColor { dark: [43, 127, 255, 255], light: [255; 4] }, on: true }) })); }))))
            .children(self.colour_options(l, cx))
    }

    /// A filled layer's colour, or a gradient's two, its angle and shape.
    fn colour_options(&self, l: &Layer, cx: &mut Context<Self>) -> Option<Div> {
        let id = l.id;
        let swatch = |key: &'static str, tip: &str, c: [u8; 4], to: picker::Target, cx: &mut Context<Self>| div().id(key).relative().flex_1().h(px(24.)).rounded(px(7.)).border_1().border_color(color::border()).bg(pieces::px_color(moon_draw::tile::premul(c))).cursor_control()
            .tip_label(tip.to_string(), crate::ui::TipSide::Above).child(self.mark(key)).on_click(cx.listener(move |me, _, _, cx| { me.pop_from = key.into(); me.ask_colour(to, cx); }));
        let row = div().flex().items_center().gap(px(6.));
        Some(match &l.kind {
            Kind::Fill(c) => row.child(swatch("studio-fill", tr("Colour"), *c, picker::Target::Fill(id), cx)),
            Kind::Gradient(g) => {
                let (round, angle) = (g.round, g.angle);
                let change = move |me: &mut Self, cx: &mut Context<Self>, f: fn(&mut Gradient)| { me.edit(cx, |s| s.set(id, "colour", false, |l| if let Kind::Gradient(g) = &mut l.kind { f(g) })); };
                let row = row.child(swatch("studio-from", tr("First colour"), g.from, picker::Target::From(id), cx))
                    .child(self.mini("studio-gradient-swap", "studio/swap", tr("Swap the two colours"), false).on_click(cx.listener(move |me, _, _, cx| change(me, cx, |g| std::mem::swap(&mut g.from, &mut g.to)))))
                    .child(swatch("studio-to", tr("Second colour"), g.to, picker::Target::To(id), cx))
                    .child(self.mini("studio-gradient-round", "studio/select-round", tr("Round"), round).on_click(cx.listener(move |me, _, _, cx| change(me, cx, |g| g.round = !g.round))));
                div().flex().flex_col().gap(px(6.)).child(row)
                    .when(!round, |d| d.child(self.bar("studio-gradient-angle", tr("Angle"), angle, Span::new(0., 360., "°"), cx, move |me, v, done, cx| { me.edit(cx, |s| { s.set(id, "colour", true, |l| if let Kind::Gradient(g) = &mut l.kind { g.angle = v }); if done { s.settle(); } }); })))
            }
            _ => return None,
        })
    }

    fn row(&mut self, i: usize, l: &Arc<Layer>, depth: usize, window: &mut Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let id = l.id;
        let s = self.s();
        let on = s.active == id;
        let on_mask = on && s.on_mask;
        let seen = s.doc.seen(id);
        let group = l.kind.is_group();
        let (page, doc) = (self.at, s.doc.clone());
        let landing = self.drop_at.filter(|d| d.row == i).map(|d| d.place);
        let checks = || div().absolute().inset_0().bg(if crate::theme::dark() { rgb(0xc8c8cc) } else { rgb(0xffffff) });
        let thumb = div().relative().size(px(34.)).flex_none().rounded(px(6.)).overflow_hidden().border_1().border_color(if on && !on_mask { color::primary() } else { color::border() });
        let sign = |icon: &str| thumb_sign(icon);
        let thumb = match &l.kind {
            Kind::Group => thumb.child(sign(if l.open { "folder-open" } else { "folder" })),
            Kind::Adjust => thumb.child(sign("studio/adjust")),
            Kind::Fill(c) => thumb.bg(pieces::px_color(moon_draw::tile::premul(*c))),
            _ => thumb.child(checks()).children(self.thumbs.of(page, &doc, l).map(|im| img(ImageSource::Render(im)).absolute().inset_0().size_full().object_fit(ObjectFit::Contain))),
        };
        let thumb = thumb.id(("studio-thumb", id)).on_click(cx.listener(move |me, ev: &ClickEvent, _, cx| {
            cx.stop_propagation();
            if ev.modifiers().control || ev.modifiers().platform { let how = if ev.modifiers().shift { Join::Add } else { Join::New }; me.edit(cx, |s| s.select_layer(id, how)); return }
            me.choose_layer(id, cx);
            match me.s().doc.get(id).map(|l| l.kind.clone()) { Some(Kind::Group) => { me.edit(cx, |s| { if let Some(l) = s.doc.edit(id) { l.open ^= true; } s.version += 1; }); } Some(Kind::Fill(_)) => { me.pop_from = format!("layer-{id}").into(); me.ask_colour(picker::Target::Fill(id), cx); } Some(Kind::Gradient(_)) => { me.pop_from = format!("layer-{id}").into(); me.ask_colour(picker::Target::From(id), cx); } _ => {} }
        }));
        let mask = l.mask.is_some().then(|| div().id(("studio-row-mask", id)).size(px(20.)).flex_none().rounded(px(5.)).border_1().border_color(if on_mask { color::primary() } else { color::border() }).when(on_mask, |d| d.bg(design::alpha(color::primary(), 0.2))).when(!l.mask_on, |d| d.opacity(0.4)).flex().items_center().justify_center().cursor_control()
            .child(design::icon("studio/mask", 12., color::foreground())).tip_label(tr("Draw on the mask: black hides, white shows").to_string(), crate::ui::TipSide::Above)
            .on_click(cx.listener(move |me, _, _, cx| { cx.stop_propagation(); me.choose_layer(id, cx); me.sm().on_mask = true; me.show(cx); })));
        let name: AnyElement = match self.renaming.as_ref().filter(|r| r.id == id) {
            Some(r) => div().flex_1().h(px(24.)).px(px(6.)).rounded(px(6.)).border_1().border_color(color::ring()).bg(color::field()).flex().items_center().child(r.field.clone()).into_any_element(),
            None => {
                let mut notes: Vec<String> = vec![];
                if l.blend != Blend::Normal && l.blend != Blend::Through { notes.push(names::blend(l.blend).into()); }
                if l.opacity < 0.995 { notes.push(Span::PERCENT.text(l.opacity)); }
                if l.draft { notes.push(tr("Draft").into()); }
                div().flex_1().min_w_0().flex().flex_col().justify_center()
                    .child(div().truncate().text_size(px(12.5)).when(on, |d| d.font_weight(FontWeight::MEDIUM)).when(!seen, |d| d.text_color(color::muted_foreground())).child(l.name.clone()))
                    .when(!notes.is_empty(), |d| d.child(div().truncate().text_size(px(10.5)).text_color(color::muted_foreground()).child(notes.join(" · "))))
                    .into_any_element()
            }
        };
        let fx = l.has_effects().then(|| self.mini(("studio-row-fx", id), "studio/fx", tr("Effects"), false).on_click(cx.listener(move |me, _, _, cx| { cx.stop_propagation(); me.choose_layer(id, cx); me.tab = Tab::Effects; me.show(cx); })));
        let held = Held { id, name: l.name.clone().into() };
        let _ = window;
        div().id(("studio-row", id)).relative().h(px(ROW)).mx(px(6.)).pl(px(4. + depth as f32 * 14.)).pr(px(4.)).rounded(px(9.)).flex().items_center().gap(px(7.))
            .when(on, |d| d.bg(design::alpha(color::primary(), 0.16))).when(!on, |d| d.hover(|s| s.bg(design::alpha(color::foreground(), 0.05))))
            .when(l.tag > 0, |d| d.child(div().absolute().left(px(-3.)).top(px(9.)).bottom(px(9.)).w(px(3.)).rounded_full().bg(rgb(TAGS[l.tag as usize % TAGS.len()]))))
            .when(l.clip, |d| d.child(div().w(px(3.)).h(px(30.)).flex_none().rounded_full().bg(color::primary())))
            .child(self.mini(("studio-eye", id), if l.visible { "eye-open" } else { "studio/eye-off" }, tr("Show or hide (Alt: this one alone)"), false).when(!l.visible, |d| d.opacity(0.55)).on_click(cx.listener(move |me, ev: &ClickEvent, _, cx| { cx.stop_propagation(); if ev.modifiers().alt { me.alone_layer(id, cx) } else { me.edit(cx, |s| s.set(id, "layer", false, |l| l.visible = !l.visible)); } })))
            .child(thumb).children(mask).child(name).children(fx)
            .when(l.locked, |d| d.child(design::icon("lock", 13., color::muted_foreground())))
            .when(l.reference, |d| d.child(design::icon("studio/target", 13., color::muted_foreground())))
            .child(self.mark(format!("layer-{id}")))
            .when(landing == Some(Lands::Into), |d| d.border_2().border_color(color::primary()))
            .when(landing == Some(Lands::Over), |d| d.child(div().absolute().left_0().right_0().top(px(-1.)).h(px(2.)).rounded_full().bg(color::primary())))
            .when(landing == Some(Lands::Under), |d| d.child(div().absolute().left_0().right_0().bottom(px(-1.)).h(px(2.)).rounded_full().bg(color::primary())))
            .on_click(cx.listener(move |me, ev: &ClickEvent, window, cx| { me.focus(window, cx); if ev.click_count() >= 2 { me.rename(id, window, cx); } else { me.choose_layer(id, cx); } }))
            .on_mouse_down(MouseButton::Right, cx.listener(move |me, ev: &MouseDownEvent, _, cx| { cx.stop_propagation(); me.choose_layer(id, cx); me.pop = Some(Pop::LayerMenu(id, ev.position)); me.show(cx); }))
            .on_drag(held, |h, _, _, cx| { let n = h.name.clone(); cx.new(|_| Ghost(n)) })
            .on_drag_move::<Held>(cx.listener(move |me, ev: &DragMoveEvent<Held>, _, cx| {
                let (p, b) = (ev.event.position, ev.bounds);
                if !b.contains(&p) { return }
                let t = f32::from(p.y - b.top()) / f32::from(b.size.height);
                let place = if group && (0.28..0.72).contains(&t) { Lands::Into } else if t < 0.5 { Lands::Over } else { Lands::Under };
                let to = Some(DropAt { row: i, place });
                if me.drop_at != to { me.drop_at = to; me.show(cx); }
            }))
            .on_drop(cx.listener(move |me, h: &Held, _, cx| { let to = me.drop_at.take(); if let Some(to) = to { me.land(h.id, id, to.place, cx); } me.show(cx); }))
    }
    pub(super) fn choose_layer(&mut self, id: Id, cx: &mut Context<Self>) {
        if self.s().active == id && !self.s().on_mask { return }
        self.renaming = None;
        let s = self.sm();
        s.finish();
        (s.active, s.on_mask) = (id, false);
        self.fx_at = 0;
        self.show(cx);
    }
    /// The layer dropped at `place` of the row of `at`.
    fn land(&mut self, id: Id, at: Id, place: Lands, cx: &mut Context<Self>) {
        if id == at { return }
        let doc = &self.s().doc;
        let (Some((g, i)), Some((from, was))) = (doc.place(at), doc.place(id)) else { return };
        let (group, mut to) = match place { Lands::Into => (Some(at), doc.get(at).map_or(0, |l| l.kids.len())), Lands::Over => (g, i + 1), Lands::Under => (g, i) };
        // counted as the list is without it
        if group == from && was < to { to -= 1; }
        self.edit(cx, |s| s.move_to(id, group, to));
    }
    fn alone_layer(&mut self, id: Id, cx: &mut Context<Self>) {
        self.edit(cx, |s| {
            let (g, _) = s.doc.place(id)?;
            let others: Vec<Id> = s.doc.list(g)?.iter().filter(|l| l.id != id).map(|l| l.id).collect();
            let to = !others.iter().any(|o| s.doc.get(*o).is_some_and(|l| l.visible));
            s.change("layer", |s| { for o in &others { if let Some(l) = s.doc.edit(*o) { l.visible = to; } } if let Some(l) = s.doc.edit(id) { l.visible = true; } true });
            Some(())
        });
    }
    pub(super) fn rename(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.s().doc.get(id).map(|l| l.name.clone()) else { return };
        let field = cx.new(|cx| { let mut t = TextField::new("", cx); t.size = 12.5; t.line_height = 18.; t.max_len = Some(80); t.set_text(&name, cx); t.select_all_text(cx); t });
        let sub = cx.subscribe_in(&field, window, |me, _, ev: &TextFieldEvent, window, cx| match ev { TextFieldEvent::Submit => { me.renamed(true, cx); me.focus(window, cx); } TextFieldEvent::Cancel => { me.renamed(false, cx); me.focus(window, cx); } _ => {} });
        let h = field.focus_handle(cx);
        let blur = cx.on_blur(&h, window, |me, _, cx| me.renamed(true, cx));
        window.focus(&h, cx);
        self.renaming = Some(Renaming { id, field, _subs: [sub, blur] });
        self.show(cx);
    }
    fn renamed(&mut self, keep: bool, cx: &mut Context<Self>) {
        let Some(r) = self.renaming.take() else { return };
        let name = r.field.read(cx).text.trim().to_string();
        if keep && !name.is_empty() && self.s().doc.get(r.id).is_some_and(|l| l.name != name) { self.edit(cx, |s| s.set(r.id, "layer", false, |l| l.name = name)); }
        self.show(cx);
    }
    pub(super) fn new_layer(&mut self, cx: &mut Context<Self>) { let n = self.next_name(tr("Layer")); self.add_layer(Kind::Paint, n, cx, |_| {}); }

    pub(super) fn blend_menu(&self, id: Id, cx: &mut Context<Self>) -> AnyElement {
        let Some(l) = self.s().doc.get(id) else { return div().into_any_element() };
        let (now, group) = (l.blend, l.kind.is_group());
        let mut m = self.popup("studio-blends", 200., cx).menu().fit(420.);
        for b in Blend::ALL {
            if b == Blend::Through && !group { continue }
            if matches!(b, Blend::Darken | Blend::Lighten | Blend::Overlay | Blend::Difference | Blend::Hue) { m = m.child(design::MenuSeparator::new()); }
            m = m.child(design::MenuItem::new(("studio-blend", b as usize)).label(names::blend(b)).checked(b == now)
                // seen on the canvas while the pointer is over it
                .on_click(cx.listener(move |me, _, _, cx| { me.pop = None; me.edit(cx, |s| s.set(id, "layer", false, |l| l.blend = b)); })));
        }
        m.into_any_element()
    }
    pub(super) fn add_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let item = |id: &'static str, icon: &str, name: &str| design::MenuItem::new(id).icon(icon.to_string()).label(name.to_string());
        self.popup("studio-add", 250., cx).menu()
            .child(item("add-paint", "studio/layer-add", tr("Drawing layer")).on_click(cx.listener(|me, _, _, cx| { me.pop = None; me.new_layer(cx); })))
            .child(item("add-group", "folder-plus", tr("Empty group")).on_click(cx.listener(|me, _, _, cx| { me.pop = None; let n = me.next_name(tr("Group@@name")); me.add_layer(Kind::Group, n, cx, |_| {}); })))
            .child(design::MenuSeparator::new())
            .child(item("add-trace", "studio/trace", tr("Picture to trace…")).on_click(cx.listener(|me, _, window, cx| me.run(keys::Do::Trace, window, cx))))
            .child(item("add-picture", "studio/picture", tr("Picture…")).on_click(cx.listener(|me, _, window, cx| me.run(keys::Do::Picture, window, cx))))
            .child(design::MenuSeparator::new())
            .child(item("add-doll", "studio/person", tr("3D figure")).on_click(cx.listener(|me, _, window, cx| me.run(keys::Do::Doll, window, cx))))
            .child(item("add-model", "studio/cube", tr("3D model…")).on_click(cx.listener(|me, _, window, cx| me.run(keys::Do::Model, window, cx))))
            .child(design::MenuSeparator::new())
            .child(item("add-fill", "studio/fill", tr("One colour")).on_click(cx.listener(|me, _, _, cx| { me.pop = None; let c = me.prefs.color; let n = me.next_name(tr("Colour")); me.add_layer(Kind::Fill([c[0], c[1], c[2], 255]), n, cx, |_| {}); })))
            .child(item("add-gradient", "studio/gradient", tr("Gradient@@layer")).on_click(cx.listener(|me, _, _, cx| { me.pop = None; let (a, b) = (me.prefs.color, me.prefs.back); let n = me.next_name(tr("Gradient@@layer")); me.add_layer(Kind::Gradient(Gradient { from: [a[0], a[1], a[2], 255], to: [b[0], b[1], b[2], 255], angle: 90., round: false }), n, cx, |_| {}); })))
            .child(item("add-adjust", "studio/adjust", tr("Adjust the colours under it")).on_click(cx.listener(|me, _, _, cx| {
                me.pop = None;
                let n = me.next_name(tr("Adjustment"));
                me.add_layer(Kind::Adjust, n, cx, |l| l.effects.push(moon_draw::effects::Effect { fx: moon_draw::effects::Fx::all().into_iter().find(|f| f.name() == "adjust").unwrap(), on: true }));
                (me.tab, me.fx_at) = (Tab::Effects, 0);
                me.show(cx);
            })))
            .into_any_element()
    }
    pub(super) fn layer_menu(&self, id: Id, cx: &mut Context<Self>) -> AnyElement {
        let Some(l) = self.s().doc.get(id).cloned() else { return div().into_any_element() };
        let under = self.s().doc.place(id).is_some_and(|(_, i)| i > 0);
        let w = cx.weak_entity();
        let act = |key: &'static str, icon: &str, name: &str, keys: Option<&str>, f: fn(&mut StudioView, Id, &mut Context<StudioView>)| { let m = design::MenuItem::new(key).icon(icon.to_string()).label(name.to_string()); let m = match keys { Some(k) => m.shortcut(k.to_string()), None => m }; m.on_click(on(&w, move |me, _: &ClickEvent, _, cx| { me.pop = None; f(me, id, cx); me.show(cx); })) };
        let tags = div().px(px(12.)).h(px(32.)).flex().items_center().justify_between().children(TAGS.iter().enumerate().map(|(i, c)| div().id(("studio-tag", i)).size(px(18.)).rounded_full().cursor_control().border_2().border_color(if l.tag as usize == i { color::foreground() } else { design::alpha(color::border(), 0.) })
            .map(|d| if i == 0 { d.border_color(color::border()) } else { d.bg(rgb(*c)) }).on_click(cx.listener(move |me, _, _, cx| { me.pop = None; me.edit(cx, |s| s.set(id, "layer", false, |l| l.tag = i as u8)); }))));
        self.popup("studio-layer-menu", 256., cx).menu()
            .child(design::MenuItem::new("lm-rename").icon("pen-line").label(tr("Rename")).on_click(cx.listener(move |me, _, window, cx| { me.pop = None; me.rename(id, window, cx); })))
            .child(act("lm-copy", "copy", tr("Duplicate@@layer"), Some("Ctrl+J"), |me, id, cx| { let n = me.s().doc.get(id).map(|l| l.name.clone()).unwrap_or_default(); let n = me.next_name(&n); me.edit(cx, |s| s.duplicate(id, n)); }))
            .child(act("lm-fx", "studio/fx", tr("Add an effect…"), None, |me, id, _| { me.tab = Tab::Effects; me.pop_from = format!("layer-{id}").into(); me.pop = Some(Pop::Effects(id)); }))
            .child(act("lm-select", "studio/select", tr("Select what it covers"), None, |me, id, cx| { me.edit(cx, |s| s.select_layer(id, Join::New)); }))
            .when(l.mask.is_some(), |m| m
                .child(act("lm-mask-off", "studio/mask", if l.mask_on { tr("Turn the mask off") } else { tr("Turn the mask on") }, None, |me, id, cx| { me.edit(cx, |s| s.set(id, "mask", false, |l| l.mask_on = !l.mask_on)); }))
                .child(act("lm-mask-bin", "bin", tr("Remove the mask"), None, |me, id, cx| { me.edit(cx, |s| { s.on_mask = false; s.set(id, "mask", false, |l| l.mask = None) }); })))
            .child(design::MenuSeparator::new())
            .when(l.kind.is_group(), |m| m.child(act("lm-ungroup", "folder-open", tr("Ungroup"), Some("Ctrl+Shift+G"), |me, id, cx| { me.edit(cx, |s| s.ungroup(id)); })))
            .when(!l.kind.is_group(), |m| m.child(act("lm-group", "folder-plus", tr("Put in a group"), Some("Ctrl+G"), |me, id, cx| { let n = me.next_name(tr("Group@@name")); me.edit(cx, |s| s.group(id, n)); })))
            .when(under, |m| m.child(act("lm-merge", "studio/merge", tr("Merge with the one under it"), Some("Ctrl+E"), |me, id, cx| { me.edit(cx, |s| s.merge_down(id)); })))
            .when(l.has_effects() || l.mask.is_some() || !l.kind.paintable(), |m| m.child(act("lm-flat", "studio/layers", tr("Turn into plain pixels"), None, |me, id, cx| { me.edit(cx, |s| s.flatten_layer(id)); })))
            .child(act("lm-stamp", "studio/layer-add", tr("All that shows as a new layer"), Some("Ctrl+Shift+E"), |me, _, cx| { let n = me.next_name(tr("Merged")); me.edit(cx, |s| s.stamp_all(n)); }))
            .child(design::MenuSeparator::new()).child(tags).child(design::MenuSeparator::new())
            .child(design::MenuItem::new("lm-bin").icon("bin").label(tr("Delete")).destructive(true).on_click(cx.listener(move |me, _, _, cx| { me.pop = None; me.edit(cx, |s| s.remove(id)); })))
            .into_any_element()
    }
}
fn thumb_sign(icon: &str) -> Div { div().absolute().inset_0().flex().items_center().justify_center().bg(design::alpha(color::foreground(), 0.06)).child(design::icon(icon, 18., color::muted_foreground())) }
