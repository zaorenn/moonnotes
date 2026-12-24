//! Everything a figure can be set to, beside the canvas: who stands there, ready poses, hands, the
//! body or a model's face, the camera and the light. And the menus figures are brought in from.

use super::pieces::Span;
use super::pose::Cam;
use super::*;
use crate::design::{self, color};
use crate::ui::TipSide;
use moon_draw::three::doll::{self, Build};
use moon_draw::three::model::Kind as Feel;
use moon_draw::three::props::{self, PROPS, Prop};
use moon_draw::three::ready::{self, HANDS, READY};
use moon_draw::three::rig::Role;
use moon_draw::three::{Camera, Kept, Scene, Shade, Source, terms};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Part { #[default] Pose, Hands, Body, Scene }

/// Little pictures of what can be chosen.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Shot { Ready(usize), Hand(usize), Prop(usize), Doll(usize), Mine(String) }

#[derive(Default)]
pub struct Ui { pub part: Part, /** Both hands, the left, the right. */ hand: usize, shots: HashMap<Shot, Arc<RenderImage>>, asked: bool, face: usize }

const CARD: (usize, usize) = (57, 74);
const FINE: usize = 2;

pub fn dolls() -> [(Build, &'static str); 7] {
    [(Build::man(), tr("Man")), (Build::woman(), tr("Woman")), (Build::hero(), tr("Hero")), (Build::slim(), tr("Slim")), (Build::child(), tr("Child")), (Build::chibi(), tr("Chibi")), (Build::heavy(), tr("Heavy"))]
}

fn draw_shot(k: &Shot, man: &Arc<Kept>, mine: &[prefs::OwnPose]) -> Option<Scene> {
    let mut s = Scene::default();
    (s.style.grid, s.style.floor) = (false, false);
    let shape = CARD.0 as f32 / CARD.1 as f32;
    let doll = |s: &mut Scene| s.add(Source::Doll(Build::man()), man.clone(), String::new());
    s.camera = Camera { yaw: 28., pitch: 6., ..Camera::default() };
    match k {
        Shot::Ready(i) => { let id = doll(&mut s); let f = s.get_mut(id)?; f.pose = ready::pose(&man.body(), READY[*i]); }
        Shot::Mine(n) => { let id = doll(&mut s); let p = mine.iter().find(|p| p.name == *n)?; let parts = p.roles(); let f = s.get_mut(id)?; f.pose = man.body().wear(&parts, p.shift); }
        Shot::Hand(i) => {
            let id = doll(&mut s);
            let f = s.get_mut(id)?;
            let (c, sp) = ready::hand(HANDS[*i]);
            f.pose = ready::pose(&man.body(), ready::Ready::TPose);
            man.body().fingers(&mut f.pose, false, c, sp);
            let at = f.joints().into_iter().find(|j| j.0 == Role::finger(2, 0))?.2;
            // into the palm, the fingers up; a thumb held up points there
            let up = HANDS[*i] == ready::Hand::ThumbUp;
            s.camera = Camera { mid: at, yaw: 0., pitch: -50., roll: if up { 0. } else { -90. }, far: 0.56, ..s.camera };
            (s.light.yaw, s.light.pitch) = (35., -20.);
            return Some(s)
        }
        Shot::Prop(i) => { s.add(Source::Prop(PROPS[*i]), Arc::new(Kept::new(props::make(PROPS[*i]))), String::new()); s.camera.pitch = 20.; s.style.lines = 1.; }
        Shot::Doll(i) => { let b = dolls()[*i].0; s.add(Source::Doll(b), Arc::new(Kept::new(doll::make(&b))), String::new()); }
    }
    s.frame(None, shape);
    Some(s)
}

impl StudioView {
    /// The pictures, made in the background the first time they are looked for.
    fn shot(&mut self, k: Shot, cx: &mut Context<Self>) -> Option<Arc<RenderImage>> {
        if let Some(i) = self.posing.ui.shots.get(&k) { return Some(i.clone()) }
        if !std::mem::replace(&mut self.posing.ui.asked, true) {
            let mine = self.prefs.poses.clone();
            let have: Vec<Shot> = self.posing.ui.shots.keys().cloned().collect();
            let all = (0..READY.len()).map(Shot::Ready).chain((0..HANDS.len()).map(Shot::Hand)).chain((0..7).map(Shot::Doll)).chain((0..PROPS.len()).map(Shot::Prop)).chain(mine.iter().map(|p| Shot::Mine(p.name.clone()))).filter(|k| !have.contains(k)).collect::<Vec<_>>();
            cx.spawn(async move |me, cx| {
                let man = cx.background_executor().spawn(async move { Arc::new(Kept::new(doll::make(&Build::man()))) }).await;
                // a few at a time, so the first ones show at once
                for some in all.chunks(9) {
                    let (some, man, mine) = (some.to_vec(), man.clone(), mine.clone());
                    let got = cx.background_executor().spawn(async move { some.into_iter().filter_map(|k| { let (w, h) = (CARD.0 * FINE, CARD.1 * FINE); let px = draw_shot(&k, &man, &mine)?.draw(w, h, 2); Some((k, w, h, px)) }).collect::<Vec<_>>() }).await;
                    let r = me.update(cx, |me, cx| { for (k, w, h, px) in got { if let Some(i) = screen::image_of(w, h, &px) { me.posing.ui.shots.insert(k, i); } } me.show(cx); });
                    if r.is_err() { return }
                }
                let _ = me.update(cx, |me, _| me.posing.ui.asked = false);
            }).detach();
        }
        None
    }
    /// A picture with its name, to choose.
    pub(super) fn card(&mut self, k: Shot, name: &str, wide: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let im = self.shot(k.clone(), cx);
        let (bring, ghost) = (models::Bring::Shot(k.clone()), im.clone());
        div().id(SharedString::from(format!("pose-card-{k:?}"))).w(px(wide)).rounded(px(9.)).py(px(3.)).flex().flex_col().items_center().gap(px(1.)).cursor_control()
            .hover(|s| s.bg(design::alpha(color::foreground(), 0.08))).active(|s| s.bg(design::alpha(color::primary(), 0.2)))
            .child(div().h(px(CARD.1 as f32)).w(px(CARD.0 as f32)).children(im.map(|i| img(ImageSource::Render(i)).size_full().object_fit(ObjectFit::Contain))))
            .child(div().max_w(px(wide - 4.)).truncate().text_size(px(10.5)).text_color(color::muted_foreground()).child(name.to_string()))
            // dragged onto the canvas (a hand's shape belongs to the figure on hand)
            .when(!matches!(k, Shot::Hand(_)), |d| d.on_drag(bring, move |_, _, _, cx| { let g = ghost.clone(); cx.new(|_| models::BringGhost(g)) }))
    }

    pub(super) fn pose_tab(&mut self, cx: &mut Context<Self>) -> Div {
        let Some((_, s)) = self.scene() else { return div() };
        let d = div().flex().flex_col().gap(px(7.)).child(self.who(&s, cx));
        let parts = [(Part::Pose, tr("Pose")), (Part::Hands, tr("Hands")), (Part::Body, tr("Body")), (Part::Scene, tr("Scene"))];
        let at = parts.iter().position(|p| p.0 == self.posing.ui.part).unwrap_or(0);
        let names: Vec<(&str, &str)> = parts.iter().map(|p| ("", p.1)).collect();
        let d = d.child(self.choose("pose-parts", &names, at, cx, move |me, i, _| me.posing.ui.part = parts[i].0));
        let figure = self.figure(&s).cloned();
        let say = |t: &str| div().py(px(10.)).px(px(4.)).text_size(px(12.)).text_color(color::muted_foreground()).child(t.to_string());
        match (self.posing.ui.part, figure) {
            (Part::Scene, _) => d.child(self.scene_part(&s, cx)),
            (_, None) => d.child(say(tr("Click a figure on the canvas, or choose one above."))),
            (Part::Pose, Some(f)) if f.is_figure() => d.child(self.poses_part(cx)),
            (Part::Hands, Some(f)) if f.is_figure() && f.kept.model.rig.as_ref().is_some_and(|r| r.get(Role::finger(1, 0)).is_some()) => d.child(self.hands_part(&f, cx)),
            (Part::Body, Some(f)) => d.child(self.body_part(&f, cx)),
            (Part::Hands, Some(f)) if f.is_figure() => d.child(say(tr("This model has no finger bones."))),
            _ => d.child(say(tr("A thing without joints: drag it on the canvas, turn it by its rings."))),
        }
    }

    /// Who stands there.
    fn who(&mut self, s: &Arc<Scene>, cx: &mut Context<Self>) -> Div {
        let mut d = div().flex().flex_wrap().gap(px(4.));
        for f in &s.figures {
            let (id, on, hidden) = (f.id, self.posing.figure == Some(f.id), f.hidden);
            d = d.child(div().id(("pose-who", id as usize)).h(px(26.)).max_w(px(168.)).pl(px(9.)).pr(px(3.)).rounded(px(8.)).flex().items_center().gap(px(4.)).text_size(px(12.)).cursor_control()
                .when(on, |d| d.bg(design::alpha(color::primary(), 0.2)).font_weight(FontWeight::MEDIUM)).when(!on, |d| d.bg(design::alpha(color::foreground(), 0.06)).hover(|s| s.bg(design::alpha(color::foreground(), 0.1))))
                .child(div().min_w_0().truncate().when(hidden, |d| d.opacity(0.5)).child(f.name.clone()))
                .child(self.mini(("pose-who-eye", id as usize), if hidden { "studio/eye-off" } else { "eye-open" }, tr("Show or hide"), false).size(px(20.)).on_click(cx.listener(move |me, _, _, cx| { cx.stop_propagation(); me.scene_pull(true, cx, |s| if let Some(f) = s.get_mut(id) { f.hidden ^= true; }); })))
                .on_click(cx.listener(move |me, _, _, cx| { (me.posing.figure, me.posing.bone) = (Some(id), None); me.show(cx); })));
        }
        d.child(self.mini("pose-add", "plus", tr("Add a mannequin, a thing or a model"), false).relative().child(self.mark("pose-add")).on_click(cx.listener(|me, _, _, cx| { me.pop_from = "pose-add".into(); me.pop = Some(Pop::PoseAdd); me.show(cx); })))
    }

    fn poses_part(&mut self, cx: &mut Context<Self>) -> Div {
        let b = |me: &Self, id: &'static str, icon: &str, tip: &str, f: fn(&mut StudioView, &mut Context<StudioView>)| me.mini(id, icon, tip, false).size(px(28.)).on_click(cx.listener(move |me, _, _, cx| f(me, cx)));
        let row = div().flex().items_center().justify_between()
            .child(b(self, "pose-mirror", "studio/flip-h", tr("Mirror the whole pose"), |me, cx| me.pose_pull(true, cx, |f, p| *p = f.body().mirror(p, None))))
            .child(b(self, "pose-to-right", "studio/to-right", tr("The left side's pose on the right"), |me, cx| me.pose_pull(true, cx, |f, p| *p = f.body().mirror(p, Some(false)))))
            .child(b(self, "pose-to-left", "studio/to-left", tr("The right side's pose on the left"), |me, cx| me.pose_pull(true, cx, |f, p| *p = f.body().mirror(p, Some(true)))))
            .child(b(self, "pose-ground", "studio/ground", tr("Down on the ground"), |me, cx| me.figure_pull(true, cx, |f| { f.at.y = 0.; let mut p = f.pose.clone(); f.body().ground(&mut p); f.pose = p; })))
            .child(b(self, "pose-copy", "copy", tr("Copy the pose (Ctrl+C)"), |me, cx| me.pose_copy(cx)))
            .child(b(self, "pose-paste", "import", tr("Paste the pose (Ctrl+V)"), |me, cx| me.pose_paste(cx)))
            .child(b(self, "pose-keep", "star", tr("Keep as a pose of mine"), |me, cx| me.keep_pose(cx)));
        let mut d = div().flex().flex_col().gap(px(6.)).child(row);
        let mine: Vec<String> = self.prefs.poses.iter().map(|p| p.name.clone()).collect();
        if !mine.is_empty() {
            let mut g = div().flex().flex_wrap();
            for n in mine {
                let (a, c) = (n.clone(), n.clone());
                let card = self.card(Shot::Mine(n.clone()), &n, 62., cx).relative().group("own-pose")
                    .child(div().absolute().top(px(1.)).right(px(1.)).invisible().group_hover("own-pose", |s| s.visible()).child(self.mini(SharedString::from(format!("pose-bin-{n}")), "x", tr("Delete this pose"), false).size(px(18.)).on_click(cx.listener(move |me, _, _, cx| { cx.stop_propagation(); me.prefs.poses.retain(|p| p.name != c); me.keep_prefs(); me.show(cx); }))))
                    .on_click(cx.listener(move |me, _, _, cx| if let Some(p) = me.prefs.poses.iter().find(|p| p.name == a).cloned() { me.pose_wear(&p.roles(), p.shift, cx); }));
                g = g.child(card);
            }
            d = d.child(heading(tr("Poses of mine"))).child(g).child(heading(tr("Ready poses")));
        }
        let mut g = div().flex().flex_wrap();
        for (i, r) in READY.iter().enumerate() { let card = self.card(Shot::Ready(i), names::ready(*r), 62., cx).on_click(cx.listener(move |me, _, _, cx| me.pose_pull(true, cx, |f, p| *p = ready::pose(&f.body(), *r)))); g = g.child(card); }
        d.child(g)
    }
    fn keep_pose(&mut self, cx: &mut Context<Self>) {
        let Some((parts, shift)) = self.scene().and_then(|(_, s)| self.figure(&s).filter(|f| f.is_figure()).map(|f| f.body().named(&f.pose))) else { return };
        let base = tr("Poses of mine");
        let Some(name) = (1..).map(|i| format!("{base} {i}")).find(|n| !self.prefs.poses.iter().any(|p| p.name == *n)) else { return };
        self.prefs.poses.insert(0, prefs::OwnPose { name, parts: parts.into_iter().map(|(r, q)| (r.name(), q)).collect(), shift });
        self.prefs.poses.truncate(60);
        self.keep_prefs();
        self.show(cx);
    }

    fn hands_part(&mut self, f: &moon_draw::three::Figure, cx: &mut Context<Self>) -> Div {
        let side = self.posing.ui.hand;
        let sides = move || -> &'static [bool] { match side { 0 => &[false, true], 1 => &[false], _ => &[true] } };
        let (curl, spread) = f.body().curls(&f.pose, side == 2);
        let mut g = div().flex().flex_wrap();
        for (i, h) in HANDS.iter().enumerate() { let card = self.card(Shot::Hand(i), names::hand(*h), 62., cx).on_click(cx.listener(move |me, _, _, cx| me.pose_pull(true, cx, |f, p| { let (c, s) = ready::hand(*h); for r in sides() { f.body().fingers(p, *r, c, s); } }))); g = g.child(card); }
        let fingers = [tr("Thumb"), tr("Index"), tr("Middle"), tr("Ring"), tr("Little")];
        let bars: Vec<Stateful<Div>> = fingers.iter().enumerate().map(|(i, n)| self.bar(format!("pose-finger-{i}"), *n, curl[i].clamp(0., 1.), Span::PERCENT, cx, move |me, v, done, cx| me.pose_pull(done, cx, |f, p| for r in sides() { let (mut c, s) = f.body().curls(p, *r); c[i] = v; f.body().fingers(p, *r, c, s); }))).collect();
        let all = curl.iter().sum::<f32>() / 5.;
        div().flex().flex_col().gap(px(5.))
            .child(self.choose("pose-hand", &[("", tr("Both")), ("", tr("Left@@hand")), ("", tr("Right@@hand"))], side, cx, |me, i, _| me.posing.ui.hand = i))
            .child(g)
            .child(self.bar("pose-fist", tr("Fist@@make"), all.clamp(0., 1.), Span::PERCENT, cx, move |me, v, done, cx| me.pose_pull(done, cx, |f, p| for r in sides() { let (_, s) = f.body().curls(p, *r); f.body().fingers(p, *r, [v * 0.9, v, v, v, v], s); })))
            .children(bars)
            .child(self.bar("pose-spread", tr("Spread@@fingers"), spread, Span { max: 1.6, ..Span::PERCENT }, cx, move |me, v, done, cx| me.pose_pull(done, cx, |f, p| for r in sides() { let (c, _) = f.body().curls(p, *r); f.body().fingers(p, *r, c, v); })))
    }

    fn body_part(&mut self, f: &moon_draw::three::Figure, cx: &mut Context<Self>) -> Div {
        let mut d = div().flex().flex_col().gap(px(5.));
        let size = |me: &Self, cx: &mut Context<Self>| me.bar("pose-size", tr("Size"), f.size.y, Span { min: 0.05, max: 8., ..Span::PERCENT }.fine(2.6), cx, |me, v, done, cx| me.figure_pull(done, cx, |f| f.size = f.size * (v / f.size.y.max(1e-3))));
        match &f.source {
            Source::Doll(b) => {
                let b = *b;
                let id = f.id;
                let mut g = div().flex().flex_wrap();
                for (i, (to, name)) in dolls().into_iter().enumerate() { let card = self.card(Shot::Doll(i), name, 62., cx).on_click(cx.listener(move |me, _, _, cx| me.scene_pull(true, cx, |s| s.rebuild(id, to)))); g = g.child(card); }
                d = d.child(g);
                macro_rules! m { ($($k:literal, $n:expr, $f:ident, $s:expr;)*) => { $( d = d.child(self.bar(concat!("pose-b-", $k), $n, b.$f, $s, cx, move |me, v, done, cx| me.scene_pull(done, cx, |s| { let Some(Source::Doll(mut to)) = s.get(id).map(|f| f.source.clone()) else { return }; to.$f = v; s.rebuild(id, to.held()); }))); )* } }
                let times = Span { min: 0.6, max: 1.5, ..Span::PERCENT };
                m! {
                    "woman", tr("Feminine"), woman, Span::PERCENT; "height", tr("Height@@body"), height, Span { min: 0.6, max: 2.4, curve: 1., unit: " cm", digits: 0, shown: 100. };
                    "head", tr("Head@@size"), head, Span { max: 2.6, ..times }; "legs", tr("Leg length"), legs, times; "arms", tr("Arm length"), arms, times; "shoulders", tr("Shoulders"), shoulders, times;
                    "chest", tr("Chest@@size"), chest, times; "waist", tr("Waist@@size"), waist, times; "hips", tr("Hips@@size"), hips, times; "muscle", tr("Muscle"), muscle, Span::PERCENT;
                    "weight", tr("Weight"), weight, Span { min: -1., ..Span::PERCENT }; "hands", tr("Hand size"), hands, times; "feet", tr("Foot size"), feet, times;
                }
                let mut row = div().flex().items_center().gap(px(6.)).pt(px(3.)).child(div().flex_1().text_size(px(12.)).child(tr("Colour")));
                for c in moon_draw::three::COLORS { let on = f.color == c; row = row.child(div().id(SharedString::from(format!("pose-colour-{c:?}"))).size(px(20.)).rounded_full().bg(hue_color(c)).border_2().border_color(if on { color::primary() } else { design::alpha(color::foreground(), 0.15) }).cursor_control().on_click(cx.listener(move |me, _, _, cx| me.figure_pull(true, cx, |f| f.color = c)))); }
                d.child(row)
            }
            Source::Prop(_) => {
                let axes = [("pose-w", tr("Width"), 0usize), ("pose-h", tr("Height"), 1), ("pose-d", tr("Depth"), 2)];
                d = d.child(size(self, cx));
                for (id, n, i) in axes { let v = [f.size.x, f.size.y, f.size.z][i]; d = d.child(self.bar(id, n, v, Span { min: 0.05, max: 8., ..Span::PERCENT }.fine(2.6), cx, move |me, v, done, cx| me.figure_pull(done, cx, |f| match i { 0 => f.size.x = v, 1 => f.size.y = v, _ => f.size.z = v }))); }
                d
            }
            Source::File(_) => {
                let m = f.kept.model.clone_face();
                if !f.kept.model.about.trim().is_empty() { d = d.child(div().id("pose-about").h(px(28.)).px(px(8.)).rounded(px(7.)).bg(design::alpha(color::foreground(), 0.06)).hover(|s| s.bg(design::alpha(color::foreground(), 0.1))).flex().items_center().gap(px(7.)).text_size(px(12.)).cursor_control().relative().child(design::icon("info", 14., color::muted_foreground())).child(tr("The maker's note and terms")).child(self.mark("pose-about"))
                    .on_click(cx.listener(|me, _, _, cx| { me.pop_from = "pose-about".into(); me.pop = Some(Pop::PoseAbout); me.show(cx); }))); }
                d = d.child(size(self, cx));
                if !f.kept.drape.is_empty() { d = d.child(self.bar("pose-hang", tr("Hair and cloth hang by themselves"), f.hang, Span::PERCENT, cx, |me, v, done, cx| me.figure_pull(done, cx, |f| f.hang = v))); }
                if m.is_empty() { return d }
                let kinds = [(Feel::Eye, tr("Eyes")), (Feel::Brow, tr("Brows")), (Feel::Mouth, tr("Mouth")), (Feel::Other, tr("Other"))];
                let there: Vec<(Feel, &str)> = kinds.into_iter().filter(|k| m.iter().any(|x| x.1 == k.0)).collect();
                let at = self.posing.ui.face.min(there.len() - 1);
                let tabs: Vec<(&str, &str)> = there.iter().map(|k| ("", k.1)).collect();
                d = d.child(div().pt(px(4.)).flex().items_center().justify_between().child(heading(tr("Expression"))).when(!f.face.is_empty(), |d| d.child(self.mini("pose-face-reset", "restore", tr("No expression"), false).on_click(cx.listener(|me, _, _, cx| me.figure_pull(true, cx, |f| f.face.clear()))))));
                d = d.child(self.choose("pose-face", &tabs, at, cx, |me, i, _| me.posing.ui.face = i));
                for (i, kind, name) in m { if kind == there[at].0 { let v = f.feels(i); d = d.child(self.bar(format!("pose-feel-{i}"), names::feel(&name), v, Span::PERCENT, cx, move |me, v, done, cx| me.figure_pull(done, cx, |f| f.feel(i, v)))); } }
                d
            }
        }
    }

    fn scene_part(&mut self, s: &Arc<Scene>, cx: &mut Context<Self>) -> Div {
        let looks = [("pose-front", tr("Front"), 0., 2.), ("pose-half", tr("Three-quarter"), 35., 8.), ("pose-side", tr("Side"), 90., 2.), ("pose-back", tr("Back@@figure"), 180., 2.), ("pose-high", tr("From above"), 30., 48.), ("pose-low", tr("From below"), 25., -28.)];
        let w = cx.weak_entity();
        let views = div().flex().flex_wrap().gap(px(4.)).children(looks.into_iter().map(|(id, n, yaw, pitch)| div().id(id).h(px(26.)).w(px(80.)).rounded(px(7.)).bg(design::alpha(color::foreground(), 0.06)).hover(|s| s.bg(design::alpha(color::foreground(), 0.11))).flex().items_center().justify_center().text_size(px(12.)).cursor_control().child(n).on_click(on(&w, move |me, _: &ClickEvent, _, cx| me.pose_look(yaw, pitch, cx)))));
        let (c, l, st) = (s.camera, s.light, s.style);
        let shades = [(Shade::Color, tr("Painted")), (Shade::Clay, tr("Clay")), (Shade::Toon, tr("Toon")), (Shade::Flat, tr("Flat@@shading")), (Shade::Lines, tr("Lines"))];
        let names: Vec<(&str, &str)> = shades.iter().map(|x| ("", x.1)).collect();
        let at = shades.iter().position(|x| x.0 == st.shade).unwrap_or(0);
        let deg = Span::new(-180., 180., "°");
        div().flex().flex_col().gap(px(5.))
            .child(heading(tr("Camera"))).child(views)
            .child(self.bar("pose-lens", tr("Lens"), c.millimetres(), Span::new(12., 300., " mm").fine(2.2), cx, |me, v, done, cx| me.scene_pull(done, cx, |s| s.camera.lens(Camera::of_millimetres(v)))))
            .child(self.bar("pose-yaw", tr("Round@@camera"), c.yaw, deg, cx, |me, v, done, cx| me.scene_pull(done, cx, |s| s.camera.yaw = v)))
            .child(self.bar("pose-pitch", tr("Height of view"), c.pitch, Span::new(-89., 89., "°"), cx, |me, v, done, cx| me.scene_pull(done, cx, |s| s.camera.pitch = v)))
            .child(self.bar("pose-roll", tr("Tilted"), c.roll, deg, cx, |me, v, done, cx| me.scene_pull(done, cx, |s| s.camera.roll = v)))
            .child(heading(tr("Look")).pt(px(5.))).child(self.choose("pose-shade", &names, at, cx, move |me, i, cx| me.scene_pull(true, cx, |s| { s.style.shade = shades[i].0; if s.style.shade == Shade::Lines && s.style.lines < 0.5 { s.style.lines = 2.; } })))
            .child(self.bar("pose-lines", tr("Contours"), st.lines, Span::new(0., 12., " px").fine(1.6).digits(1), cx, |me, v, done, cx| me.scene_pull(done, cx, |s| s.style.lines = v)))
            .child(self.switch("pose-guides", tr("The mannequin's guide lines"), st.guides, cx, |me, on, cx| me.scene_pull(true, cx, |s| s.style.guides = on)))
            .child(self.switch("pose-grid", tr("Grid on the ground"), st.grid, cx, |me, on, cx| me.scene_pull(true, cx, |s| s.style.grid = on)))
            .child(self.switch("pose-floor", tr("Shadow on the ground"), st.floor, cx, |me, on, cx| me.scene_pull(true, cx, |s| s.style.floor = on)))
            .child(heading(tr("Light@@scene")).pt(px(5.)))
            .child(self.bar("pose-l-yaw", tr("From the side"), l.yaw, deg, cx, |me, v, done, cx| me.scene_pull(done, cx, |s| s.light.yaw = v)))
            .child(self.bar("pose-l-pitch", tr("From how high"), l.pitch, Span::new(-85., 89., "°"), cx, |me, v, done, cx| me.scene_pull(done, cx, |s| s.light.pitch = v)))
            .child(self.bar("pose-l-power", tr("Strength"), l.power, Span { max: 2., ..Span::PERCENT }, cx, |me, v, done, cx| me.scene_pull(done, cx, |s| s.light.power = v)))
            .child(self.bar("pose-l-fill", tr("Light all round"), l.fill, Span { max: 2., ..Span::PERCENT }, cx, |me, v, done, cx| me.scene_pull(done, cx, |s| s.light.fill = v)))
            .child(self.switch("pose-shadow", tr("Casts shadows"), l.shadow, cx, |me, on, cx| me.scene_pull(true, cx, |s| s.light.shadow = on)))
            .child(self.switch("pose-l-with", tr("Light goes with the camera"), l.with_camera, cx, |me, on, cx| me.scene_pull(true, cx, |s| s.light.with_camera = on)))
    }

    // ------------------------------------------------------------ popups

    /// What can be put beside those in the scene.
    pub(super) fn pose_add_popup(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut d = div().flex().flex_col().gap(px(8.));
        let file = design::Button::primary("pose-add-file").sized(design::ButtonSize::Sm).icon("studio/cube").label(tr("A model from a file…")).on_click(cx.listener(|me, _, window, cx| me.ask_model(true, window, cx)));
        d = d.child(file).child(div().text_size(px(11.)).text_color(color::muted_foreground()).child("PMX · PMD · VRM · GLB · GLTF · FBX · OBJ · ZIP"));
        let mut g = div().flex().flex_wrap();
        for (i, (b, name)) in dolls().into_iter().enumerate() { let card = self.card(Shot::Doll(i), name, 66., cx).on_click(cx.listener(move |me, _, _, cx| { me.pop = None; me.add_figure(Source::Doll(b), Arc::new(Kept::new(doll::make(&b))), tr("Mannequin").into(), true, cx); })); g = g.child(card); }
        d = d.child(heading(tr("Mannequin"))).child(g);
        let mut g = div().flex().flex_wrap();
        for (i, p) in PROPS.iter().enumerate() { let name = names::prop(*p); let p: Prop = *p; let card = self.card(Shot::Prop(i), name, 66., cx).on_click(cx.listener(move |me, _, _, cx| { me.pop = None; me.add_figure(Source::Prop(p), Arc::new(Kept::new(props::make(p))), name.into(), true, cx); })); g = g.child(card); }
        d = d.child(heading(tr("Things"))).child(g);
        self.popup("pose-add-popup", 296., cx).padded().fit(560.).child(d).into_any_element()
    }
    /// Which of a zip's models.
    pub(super) fn pose_pack_popup(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some((pack, here)) = self.posing.pack.clone() else { return div().into_any_element() };
        let mut m = self.popup("pose-pack", 380., cx).menu().fit(440.).child(design::MenuLabel::new(tr("There are several models in this zip")));
        for (i, path) in pack.models().into_iter().enumerate() {
            let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
            let (pack, path) = (pack.clone(), path.to_string());
            m = m.child(design::MenuItem::new(("pose-pack-item", i)).icon("studio/person").label(name.to_string()).description(folder.to_string()).on_click(cx.listener(move |me, _, _, cx| { me.pop = None; me.posing.pack = None; me.take_packed(pack.clone(), path.clone(), here, cx); })));
        }
        m.into_any_element()
    }
    /// Who made the model and what may be done with it.
    pub(super) fn pose_about_popup(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some((name, about)) = self.scene().and_then(|(_, s)| { let f = self.figure(&s).or(s.figures.last())?; Some((f.name.clone(), f.kept.model.about.clone())) }) else { return div().into_any_element() };
        let said = terms::terms(&about);
        let short = (!said.is_empty()).then(|| {
            let (ask, no): (Vec<_>, Vec<_>) = said.into_iter().partition(|t| *t == terms::Term::Credit);
            let line = |icon: &str, c: Hsla, t: String| div().flex().gap(px(7.)).text_size(px(12.5)).child(design::icon(icon, 15., c)).child(div().flex_1().min_w_0().child(t));
            div().flex().flex_col().gap(px(5.))
                .children((!ask.is_empty()).then(|| line("info", color::primary(), tr("It asks you to name the maker and the source.").to_string())))
                .children((!no.is_empty()).then(|| line("x", color::primary(), crate::localized_format!("It seems to forbid: {}", no.iter().map(|t| names::term(*t)).collect::<Vec<_>>().join(", ")))))
                .child(div().text_size(px(11.)).text_color(color::muted_foreground()).child(tr("Found by known words in the note; what the note itself says is what counts.")))
        });
        self.popup("pose-about-popup", 400., cx).padded().child(div().flex().flex_col().gap(px(8.))
            .child(div().flex().items_center().gap(px(8.)).child(design::icon("info", 16., color::primary())).child(div().flex_1().truncate().font_weight(FontWeight::SEMIBOLD).child(name)))
            .child(div().text_size(px(12.)).text_color(color::muted_foreground()).child(tr("This is what its maker wrote. The model is theirs: see what they allow before you use it.")))
            .children(short)
            .child(div().id("pose-about-text").max_h(px(300.)).overflow_y_scroll().p(px(10.)).rounded(px(9.)).bg(design::alpha(color::foreground(), 0.05)).text_size(px(12.)).child(about))
            .child(div().flex().justify_end().child(design::Button::primary("pose-about-ok").sized(design::ButtonSize::Sm).label(tr("Understood")).on_click(cx.listener(|me, _, _, cx| { me.pop = None; me.show(cx); }))))).into_any_element()
    }
    /// The right button on a figure.
    pub(super) fn pose_menu(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let w = cx.weak_entity();
        let item = |id: &'static str, icon: &str, name: &str, keys: Option<&str>, f: fn(&mut StudioView, &mut Context<StudioView>)| { let m = design::MenuItem::new(id).icon(icon.to_string()).label(name.to_string()); let m = match keys { Some(k) => m.shortcut(k.to_string()), None => m }; m.on_click(on(&w, move |me, _: &ClickEvent, _, cx| { me.pop = None; f(me, cx); me.show(cx); })) };
        let f = self.scene().and_then(|(_, s)| self.figure(&s).cloned());
        let figure = f.as_ref().is_some_and(|f| f.is_figure());
        self.popup("pose-menu", 250., cx).menu()
            .child(item("pm-frame", "studio/fit", tr("All of it in the picture"), Some("F"), |me, cx| me.pose_frame(cx)))
            .when(figure, |m| m.child(design::MenuSeparator::new())
                .child(item("pm-copy", "copy", tr("Copy the pose"), Some("Ctrl+C"), |me, cx| me.pose_copy(cx)))
                .when(self.posing.copied.is_some(), |m| m.child(item("pm-paste", "import", tr("Paste the pose"), Some("Ctrl+V"), |me, cx| me.pose_paste(cx))))
                .child(item("pm-mirror", "studio/flip-h", tr("Mirror the pose"), None, |me, cx| me.pose_pull(true, cx, |f, p| *p = f.body().mirror(p, None))))
                .child(item("pm-reset", "restore", if self.posing.bone.is_some() { tr("This part as it was") } else { tr("Standing again") }, None, |me, cx| me.pose_reset(cx))))
            .when(f.is_some(), |m| m.child(design::MenuSeparator::new())
                .child(item("pm-twin", "studio/layer-add", tr("Another one like it"), Some("Ctrl+J"), |me, cx| me.pose_twin(cx)))
                .child(item("pm-bin", "bin", tr("Take it away"), Some("Delete"), |me, cx| me.pose_remove(cx)).destructive(true)))
            .child(design::MenuSeparator::new())
            .child(item("pm-draw", "studio/brush", tr("Draw over it"), None, |me, cx| me.draw_over(cx)))
            .into_any_element()
    }

    /// Over the canvas while figures are posed: the camera, the part in the hand, on to drawing.
    pub(super) fn pose_hud(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (_, s) = self.scene()?;
        if self.tool != Tool::Pose || self.read_only { return None }
        let line = || div().w(px(1.)).h(px(16.)).mx(px(3.)).flex_none().bg(color::border());
        let cam = |id: &'static str, icon: &str, tip: &str, c: Cam| self.mini(id, icon, tip, false).size(px(30.)).on_mouse_down(MouseButton::Left, cx.listener(move |me, ev: &MouseDownEvent, window, cx| { cx.stop_propagation(); me.focus(window, cx); me.cam_press(c, ev.position, cx); }));
        let b = |id: &'static str, icon: &str, tip: &str, on: bool, f: fn(&mut StudioView, &mut Context<StudioView>)| self.mini(id, icon, tip, on).size(px(30.)).on_click(cx.listener(move |me, _, _, cx| f(me, cx)));
        let f = self.figure(&s);
        let role = f.and_then(|f| self.role(f));
        let end = f.and_then(|f| self.pose_end(f));
        let bar = eat(div().id("pose-hud")).relative().occlude().h(px(38.)).px(px(5.)).flex().items_center().gap(px(1.)).rounded_full().bg(color::popover()).shadow(design::shadow::popover()).child(self.hole())
            .child(cam("pose-cam-orbit", "studio/orbit", tr("Hold and pull: walk round (or drag beside the figure)"), Cam::Orbit))
            .child(cam("pose-cam-slide", "studio/move", tr("Hold and pull: slide the view (or drag with the right button)"), Cam::Slide))
            .child(cam("pose-cam-near", "search", tr("Hold and pull: nearer or further (or the wheel)"), Cam::Near))
            .child(b("pose-hud-frame", "studio/fit", tr("All of it in the picture (F)"), false, |me, cx| me.pose_frame(cx)))
            .when_some(f, |d, f| d.child(line())
                .child(div().max_w(px(130.)).px(px(5.)).truncate().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).child(role.map_or(f.name.clone(), |r| names::part(r))))
                .when_some(end, |d, e| d.child(b("pose-hud-pin", if f.held.contains(&e) { "pin-filled" } else { "pin" }, tr("This hand or foot stays where it is"), f.held.contains(&e), |me, cx| { let e = me.scene().and_then(|(_, s)| me.figure(&s).and_then(|f| me.pose_end(f))); if let Some(e) = e { me.pose_hold(e, cx); } })))
                .when(f.is_figure(), |d| d.child(b("pose-hud-reset", "restore", if role.is_some() { tr("This part as it was") } else { tr("Standing again") }, false, |me, cx| me.pose_reset(cx))))
                .child(b("pose-hud-twin", "copy", tr("Another one like it (Ctrl+J)"), false, |me, cx| me.pose_twin(cx)))
                .child(b("pose-hud-bin", "bin", tr("Take it away (Delete)"), false, |me, cx| me.pose_remove(cx))))
            .child(line())
            .child(design::Button::primary("pose-hud-draw").sized(design::ButtonSize::Sm).icon("studio/brush").label(tr("Draw over it")).on_click(cx.listener(|me, _, _, cx| me.draw_over(cx))));
        Some(div().absolute().top(px(12.)).left_0().right_0().flex().justify_center().child(bar).into_any_element())
    }
    pub(super) fn pose_loading(&self) -> Option<AnyElement> {
        (self.posing.loading > 0).then(|| div().absolute().bottom(px(60.)).left_0().right_0().flex().justify_center().child(div().h(px(32.)).px(px(14.)).rounded_full().bg(color::popover()).shadow(design::shadow::popover()).flex().items_center().gap(px(8.)).text_size(px(12.5)).child(design::icon("studio/cube", 15., color::primary())).child(tr("Opening the 3D model…"))).into_any_element())
    }
    /// Beside the tools, for the pose tool.
    pub(super) fn pose_options(&self, d: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        d.child(div().flex_none().child(self.switch("pose-feet", tr("Feet stay"), self.prefs.pose_feet, cx, |me, on, _| me.prefs.pose_feet = on)))
            .child(div().flex_none().child(self.switch("pose-limits", tr("Joint limits"), self.prefs.pose_limits, cx, |me, on, _| me.prefs.pose_limits = on)))
            .child(div().min_w_0().truncate().text_size(px(12.)).text_color(color::muted_foreground()).child(tr("Pull the body to pose it; drag beside it to walk round; Shift turns this part alone")))
            .child(self.tool_button("pose-opt-add", "plus", tr("Add a mannequin, a thing or a model"), None, self.pop == Some(Pop::PoseAdd), TipSide::Below).relative().child(self.mark("pose-opt-add")).on_click(cx.listener(|me, _, _, cx| { me.pop_from = "pose-opt-add".into(); me.pop = Some(Pop::PoseAdd); me.show(cx); })))
    }
}

/// A model's expressions, without the points they move.
trait Face { fn clone_face(&self) -> Vec<(usize, Feel, String)>; }
impl Face for moon_draw::three::model::Model { fn clone_face(&self) -> Vec<(usize, Feel, String)> { self.morphs.iter().enumerate().map(|(i, m)| (i, m.kind, m.name.clone())).collect() } }

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    #[test]
    fn every_card_has_its_picture() {
        let man = Arc::new(Kept::new(doll::make(&Build::man())));
        let mine = [prefs::OwnPose { name: "A".into(), parts: vec![("leftUpperArm".into(), moon_draw::three::math::Quat::about(moon_draw::three::math::V3::Z, 0.4))], shift: moon_draw::three::math::V3::ZERO }];
        for k in [Shot::Ready(0), Shot::Ready(READY.len() - 1), Shot::Hand(2), Shot::Prop(0), Shot::Doll(5), Shot::Mine("A".into())] {
            let px = draw_shot(&k, &man, &mine).unwrap().draw(CARD.0, CARD.1, 1);
            assert!(px.iter().filter(|p| p[3] > 200).count() > 150, "{k:?}");
        }
        assert!(draw_shot(&Shot::Mine("B".into()), &man, &mine).is_none());
    }
}
