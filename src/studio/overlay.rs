//! What is drawn over the canvas and is no part of the drawing: the brush's ring, handles,
//! a selection being pulled, the mirrors, the colour under the dropper.

use super::hand::{Grip, Gesture};
use super::*;
use crate::design::{self, color};
use moon_draw::brush::Tip;
use moon_draw::stroke::Mirror;

fn at(me: &StudioView, p: (f32, f32)) -> Point<Pixels> { me.bounds.origin + point(px(p.0 / me.scale), px(p.1 / me.scale)) }
fn line(pts: &[Point<Pixels>], closed: bool, w: f32, dash: Option<f32>, c: Hsla, window: &mut Window) {
    if pts.len() < 2 { return }
    let mut b = PathBuilder::stroke(px(w));
    if let Some(d) = dash { b = b.dash_array(&[px(d), px(d)]); }
    b.move_to(pts[0]);
    for p in &pts[1..] { b.line_to(*p); }
    if closed { b.close(); }
    if let Ok(p) = b.build() { window.paint_path(p, c); }
}
/// Seen on light and on dark.
fn both(pts: &[Point<Pixels>], closed: bool, dash: Option<f32>, window: &mut Window) { line(pts, closed, 2.6, None, hsla(0., 0., 0., 0.35), window); line(pts, closed, 1.2, dash, white(), window); }
fn ring(c: Point<Pixels>, rx: f32, ry: f32, turn: f32) -> Vec<Point<Pixels>> {
    let n = ((rx.max(ry) * 1.6) as usize).clamp(20, 160);
    (0..n).map(|i| { let g = i as f32 / n as f32 * std::f32::consts::TAU; let (x, y) = moon_draw::geom::turn(rx * g.cos(), ry * g.sin(), turn); c + point(px(x), px(y)) }).collect()
}

pub fn paint(me: &mut StudioView, window: &mut Window, _: &mut Context<StudioView>) {
    if !me.ready() { return }
    let b = me.bounds;
    window.with_content_mask(Some(ContentMask { bounds: b, ..Default::default() }), |window| {
        guides(me, window);
        mirrors(me, window);
        moving(me, window);
        pose::paint(me, window);
        match &me.gesture {
            Some(Gesture::Region { a, b, points, .. }) => {
                let p = |c: (f32, f32)| me.window_point(c);
                match me.prefs.marquee {
                    Marquee::Lasso => { let v: Vec<_> = points.iter().map(|q| p(*q)).collect(); both(&v, true, Some(4.), window); }
                    Marquee::Ellipse => { let (o, r) = (((a.0 + b.0) / 2., (a.1 + b.1) / 2.), ((b.0 - a.0) / 2., (b.1 - a.1) / 2.)); let v: Vec<_> = (0..72).map(|i| { let g = i as f32 / 72. * std::f32::consts::TAU; p((o.0 + r.0 * g.cos(), o.1 + r.1 * g.sin())) }).collect(); both(&v, true, Some(4.), window); }
                    _ => both(&[p(*a), p((b.0, a.1)), p(*b), p((a.0, b.1))], true, Some(4.), window),
                }
            }
            Some(Gesture::Pick { was }) => {
                let Some(q) = me.pointer else { return };
                let c = at(me, q);
                let half = |c0: Hsla, up: bool, window: &mut Window| {
                    let mut b = PathBuilder::stroke(px(13.));
                    for i in 0..=30 { let g = std::f32::consts::PI * (i as f32 / 30.) + if up { std::f32::consts::PI } else { 0. }; let q = c + point(px(36. * g.cos()), px(36. * g.sin())); if i == 0 { b.move_to(q) } else { b.line_to(q) } }
                    if let Ok(p) = b.build() { window.paint_path(p, c0); }
                };
                line(&ring(c, 36., 36., 0.), true, 17., None, hsla(0., 0., 0.5, 0.9), window);
                half(hue_color(me.prefs.color), true, window);
                half(hue_color(*was), false, window);
                both(&[c - point(px(5.), px(0.)), c + point(px(5.), px(0.))], false, None, window);
                both(&[c - point(px(0.), px(5.)), c + point(px(0.), px(5.))], false, None, window);
            }
            Some(Gesture::Size { from, .. }) => brush_ring(me, *from, true, window),
            Some(Gesture::Pan { .. } | Gesture::Turn { .. } | Gesture::Zoom { .. } | Gesture::Carry { .. } | Gesture::Vanish(_)) => {}
            _ => if let Some(p) = me.pointer && !me.space && matches!(me.held_tool(me.mods), Tool::Brush | Tool::Eraser | Tool::Blend) { brush_ring(me, p, false, window) }
        }
    });
}

/// The brush's own outline, as large as it draws; a cross where that is too small to see.
fn brush_ring(me: &StudioView, p: (f32, f32), full: bool, window: &mut Window) {
    let b = me.brush_of(me.brush_tool());
    let r = b.size / 2. * me.view.zoom / me.scale;
    let c = at(me, p);
    if r < 2.5 {
        for (x, y) in [(1., 0.), (0., 1.)] { for s in [-1., 1.] { both(&[c + point(px(x * s * 4.), px(y * s * 4.)), c + point(px(x * s * 9.), px(y * s * 9.))], false, None, window); } }
        return
    }
    let turn = if me.view.flip { -1. } else { 1. } * (b.angle.to_radians() + me.view.angle);
    let ry = if b.tip == Tip::Flat || b.round < 0.95 { (r * b.round).max(1.) } else { r };
    if full { let mut f = PathBuilder::fill(); for (i, q) in ring(c, r, ry, turn).into_iter().enumerate() { if i == 0 { f.move_to(q) } else { f.line_to(q) } } f.close(); if let Ok(f) = f.build() { let mut k = hue_color(me.prefs.color); k.a = 0.25 + 0.4 * b.hardness; window.paint_path(f, k); } }
    line(&ring(c, r + 0.6, ry + 0.6, turn), true, 1.8, None, hsla(0., 0., 0., 0.4), window);
    line(&ring(c, r, ry, turn), true, 1., None, hsla(0., 0., 1., 0.95), window);
}

fn mirrors(me: &StudioView, window: &mut Window) {
    let (w, h) = (me.s().doc.w as f32, me.s().doc.h as f32);
    let c = design::alpha(color::primary(), 0.8);
    let mut l = |a: (f32, f32), b: (f32, f32)| line(&[me.window_point(a), me.window_point(b)], false, 1.2, Some(5.), c, window);
    match me.s().mirror {
        Mirror::Off => {}
        Mirror::Upright(x) => l((x, 0.), (x, h)),
        Mirror::Level(y) => l((0., y), (w, y)),
        Mirror::Both(x, y) => { l((x, 0.), (x, h)); l((0., y), (w, y)); }
        Mirror::Round { x, y, n } => for i in 0..n { let g = i as f32 / n as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2; let r = w.max(h) * 0.5; l((x, y), (x + r * g.cos(), y + r * g.sin())); },
    }
}
/// The guide's lines, and the points they run to.
fn guides(me: &StudioView, window: &mut Window) {
    let (g, d) = (&me.s().guide, &me.s().doc);
    if g.net == moon_draw::guide::Net::Off { return }
    let mut all = PathBuilder::stroke(px(1.));
    for (a, b) in g.lines(d.w as f32, d.h as f32) { all.move_to(me.window_point(a)); all.line_to(me.window_point(b)); }
    if let Ok(p) = all.build() { window.paint_path(p, hsla(0.57, 0.85, 0.5, 0.3)); }
    if g.net != moon_draw::guide::Net::Perspective { return }
    for p in &g.vanish {
        let c = me.window_point(*p);
        let k = if me.tool == Tool::Hand { 7. } else { 4. };
        window.paint_quad(quad(Bounds::new(c - point(px(k), px(k)), size(px(2. * k), px(2. * k))), px(k), white(), px(2.), hsla(0.57, 0.85, 0.5, 1.), BorderStyle::Solid));
    }
}
fn moving(me: &StudioView, window: &mut Window) {
    let Some(q) = me.lifted_corners() else { return };
    let bend = me.s().lifted.as_ref().and_then(|l| l.bend.as_ref());
    let v: Vec<Point<Pixels>> = match bend { Some(b) => b.rim(if me.pulls == Pulls::Net { 24 } else { 1 }).into_iter().map(|p| me.window_point(p)).collect(), None => q.iter().map(|p| at(me, *p)).collect() };
    if let (Some(b), Pulls::Net) = (bend, me.pulls) {
        for i in 1..3 { let k = i as f32 / 3.; for f in [|k: f32, t: f32| (k, t), |k: f32, t: f32| (t, k)] { let l: Vec<_> = (0..=24).map(|t| { let (u, v) = f(k, t as f32 / 24.); me.window_point(b.at(u, v)) }).collect(); line(&l, false, 1., None, design::alpha(color::primary(), 0.55), window); } }
    }
    line(&v, true, 2.4, None, hsla(0., 0., 0., 0.25), window);
    line(&v, true, 1.4, None, color::primary(), window);
    if matches!(me.gesture, Some(Gesture::Carry { grip: Grip::Whole, .. })) { return }
    let grips = me.grips();
    if let Some((t, _)) = grips.iter().find(|g| g.1 == Grip::Turn) { let top = ((q[0].0 + q[1].0) / 2., (q[0].1 + q[1].1) / 2.); line(&[at(me, top), at(me, *t)], false, 1.4, None, color::primary(), window); }
    for (p, g) in grips {
        let c = at(me, p);
        let k = if g == Grip::Turn { 5.5 } else { 5. };
        let b = Bounds::new(c - point(px(k), px(k)), size(px(2. * k), px(2. * k)));
        window.paint_quad(quad(b, if g == Grip::Turn { px(k) } else { px(2.5) }, white(), px(1.5), color::primary(), BorderStyle::Solid));
    }
}

/// Buttons over the canvas for what is in the hand: pixels being moved, a selection.
pub fn hud(me: &StudioView, cx: &mut Context<StudioView>) -> Option<AnyElement> {
    use keys::Do;
    if let Some(Gesture::Size { .. }) = me.gesture {
        let b = me.brush_of(me.brush_tool());
        let text = format!("{:.0} px · {} {:.0}%", b.size, tr("Hardness"), b.hardness * 100.);
        return Some(div().absolute().top(px(14.)).left_0().right_0().flex().justify_center().child(div().px(px(12.)).h(px(30.)).rounded_full().bg(color::popover()).shadow(design::shadow::popover()).flex().items_center().text_size(px(12.5)).child(text)).into_any_element())
    }
    if me.read_only || me.gesture.as_ref().is_some_and(|g| !matches!(g, Gesture::Pose(_))) { return None }
    if let Some(h) = me.pose_hud(cx) { return Some(h) }
    if me.gesture.is_some() { return None }
    let pulls = me.s().lifted.is_some().then(|| me.pulls_choice("hud-pulls", cx));
    let b = |id: &'static str, icon: &str, tip: &str, d: Do| me.mini(id, icon, tip, false).size(px(30.)).on_click(cx.listener(move |me, _, window, cx| me.run(d, window, cx)));
    let line = || div().w(px(1.)).h(px(16.)).mx(px(3.)).bg(color::border());
    let bar = eat(div().id("studio-hud")).relative().occlude().h(px(38.)).px(px(5.)).flex().items_center().gap(px(2.)).rounded_full().bg(color::popover()).shadow(design::shadow::popover()).child(me.hole());
    let bar = if let Some(pulls) = pulls {
        bar.child(pulls).child(line()).child(b("hud-cancel", "x", tr("Give up (Esc)"), Do::Escape))
            .child(design::Button::primary("hud-ok").sized(design::ButtonSize::Sm).icon("check").label(tr("Done")).on_click(cx.listener(|me, _, window, cx| me.run(Do::Enter, window, cx))))
    } else if me.s().selection.is_some() && matches!(me.tool, Tool::Select | Tool::Brush | Tool::Bucket) {
        bar.child(b("hud-none", "x", tr("Deselect (Ctrl+D)"), Do::SelectNone)).child(b("hud-invert", "studio/swap", tr("The rest instead (Ctrl+Shift+I)"), Do::Invert)).child(line())
            .child(b("hud-grow", "expand", tr("Wider"), Do::Grow)).child(b("hud-shrink", "chevrons-down-up", tr("Narrower"), Do::Shrink)).child(b("hud-soft", "studio/select-round", tr("Softer edge"), Do::Feather)).child(line())
            .child(b("hud-fill", "studio/bucket", tr("Fill (Alt+Backspace)"), Do::Fill)).child(b("hud-clear", "eraser", tr("Clear (Delete)"), Do::Delete)).child(b("hud-lift", "studio/move", tr("Move and transform (Ctrl+T)"), Do::Transform))
            .child(b("hud-layer", "studio/layer-add", tr("To a layer of its own (Ctrl+J)"), Do::Duplicate)).child(b("hud-mask", "studio/mask", tr("Into a mask"), Do::Mask))
    } else { return None };
    Some(div().absolute().top(px(12.)).left_0().right_0().flex().justify_center().child(bar).into_any_element())
}
