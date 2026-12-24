//! What a mouse, a pen or a finger does on the canvas.

use super::pen::{Phase, Touch};
use super::*;
use moon_draw::bend::Bend;
use moon_draw::geom::Affine;
use moon_draw::guide::{Guide, Net};
use moon_draw::select::{self, Near};
use moon_draw::shape;
use super::room::Drop3;
use super::pieces::Span;
use moon_draw::stroke::Sample;

/// A finger on the canvas: where it is and where it went down.
#[derive(Clone, Copy)]
pub struct Finger { id: u32, at: (f32, f32), from: (f32, f32) }

/// One reading of whatever points: device pixels from the canvas pane's corner, milliseconds.
#[derive(Clone, Copy)]
pub struct Hit { pub x: f32, pub y: f32, p: f32, lean: f32, dir: f32, t: f64 }
#[derive(Clone, Copy, PartialEq, Eq)]
enum With { Mouse, Pen, Eraser, Barrel }

/// A handle of what is being moved: a side or corner (−1, 0, 1 each way), the turn, or all of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grip { Whole, Turn, Side(i8, i8), /** One of a bent picture's points. */ Point(usize) }

/// Whether a stroke follows a guide: not, the hand hasn't shown which way yet, or along one.
#[derive(Clone, Copy, PartialEq)]
pub enum Lead { Free, Asked, Along((f32, f32)) }

pub enum Gesture {
    Stroke {
        raw: Vec<Sample>,
        /// Where the hand came to rest, and when.
        rest: (f32, f32, f64),
        /// What the line became there: its points, the canvas point the hand held then, and as it was pulled since.
        meant: Option<(Vec<Sample>, (f32, f32), Vec<Sample>)>,
        /// Another brush than the tool's (the pen's other end).
        snaps: bool,
        lead: Lead,
    },
    /// A straight line on from the last stroke's end.
    Shape { a: (f32, f32), form: Form, tool: Tool, points: Vec<Sample>, p: f32 },
    /// Pulled sideways, the effect being set grows or shrinks.
    Amount { from: f32, id: Id, at: usize, field: usize, start: f32, span: Span },
    Region { a: (f32, f32), b: (f32, f32), points: Vec<(f32, f32)>, how: Join, held: bool },
    Carry { grip: Grip, from: (f32, f32), start: Affine, bend: Option<Bend> },
    /// A guide's vanishing point.
    Vanish(usize),
    Pan { last: (f32, f32) },
    Turn { last: (f32, f32), angle: f32 },
    Zoom { from: (f32, f32), last: f32 },
    Pick { was: [u8; 3] },
    /// A figure's part, a ring, the camera of a 3D layer.
    Pose(Box<super::pose::Drag>),
    /// Alt and the right button pull the brush's size (across) and softness (down).
    Size { from: (f32, f32), size: f32, hard: f32 },
}
impl Gesture {
    /// Goes on by itself between the hand's moves.
    pub fn runs(&self) -> bool { matches!(self, Gesture::Stroke { .. }) }
}

pub fn listeners(d: Stateful<Div>, cx: &mut Context<StudioView>) -> Stateful<Div> {
    d.on_mouse_down(MouseButton::Left, cx.listener(|me, ev: &MouseDownEvent, window, cx| { me.focus(window, cx); let h = me.mouse(ev.position); me.press(h, With::Mouse, ev.modifiers, ev.click_count, cx); }))
        .on_mouse_down(MouseButton::Middle, cx.listener(|me, ev: &MouseDownEvent, window, cx| { me.focus(window, cx); let at = me.local(ev.position); me.start_view(at, ev.modifiers); cx.notify(); }))
        .on_mouse_down(MouseButton::Right, cx.listener(|me, ev: &MouseDownEvent, window, cx| {
            me.focus(window, cx);
            let at = me.local(ev.position);
            if ev.modifiers.alt { me.gesture = Some(Gesture::Size { from: at, size: me.brush_of(me.brush_tool()).size, hard: me.brush_of(me.brush_tool()).hardness }); }
            else if me.tool == Tool::Pose && me.scene().is_some() && me.gesture.is_none() { me.pop = None; me.pose_press(at, ev.modifiers, true, cx); }
            else { me.pop = Some(Pop::Quick(ev.position)); }
            me.show(cx);
        }))
        .on_mouse_move(cx.listener(|me, ev: &MouseMoveEvent, _, cx| { me.pointer = Some(me.local(ev.position)); me.mods = ev.modifiers; cx.notify(); }))
        .on_hover(cx.listener(|me, on: &bool, _, cx| if !on && me.gesture.is_none() { me.pointer = None; cx.notify(); }))
        .on_scroll(cx.listener(|me, ev: &ScrollEvent, _, cx| {
            let (x, y) = me.local(ev.position);
            let (dx, dy, lines) = match ev.delta { ScrollDelta::Lines(p) => (p.x * 60., p.y * 60., true), ScrollDelta::Pixels(p) => (f32::from(p.x), f32::from(p.y), false) };
            let m = ev.modifiers;
            if m.shift && m.alt { me.view.turn_at(x, y, dy.signum() * 0.0873); }
            else if m.shift { me.view.pan(if dx != 0. { dx } else { dy } * me.scale, 0.); }
            else if me.tool == Tool::Pose && me.scene().is_some() && !m.control && !m.platform { me.pose_wheel(dy, cx); }
            else if m.alt { me.step_size(dy > 0., cx); }
            // a wheel zooms, two fingers on a touchpad move the page
            else if lines || m.control || m.platform { me.view.zoom_at(x, y, 1.0025f32.powf(dy * if lines { 1. } else { 2. })); }
            else { me.view.pan(dx * me.scale, dy * me.scale); }
            cx.notify();
        }))
        .on_pinch(cx.listener(|me, ev: &PinchEvent, _, cx| { let (x, y) = me.local(ev.position); me.view.zoom_at(x, y, (1. + ev.delta).max(0.1)); cx.notify(); }))
        .on_drop(cx.listener(|me, c: &Drop3, window, cx| { let p = me.canvas_point(me.local(window.mouse_position())); me.set_color(c.0, cx); me.pour(p, cx); }))
        .on_drop(cx.listener(|me, b: &models::Bring, window, cx| { let p = me.canvas_point(me.local(window.mouse_position())); me.base = None; me.bring(b.clone(), Some(p), cx); }))
        .on_drop(cx.listener(|me, f: &ExternalPaths, _, cx| { let f = f.paths().to_vec(); me.take_files(f, cx); }))
}

/// The pointer over the canvas. A brush shows its own ring (`overlay`).
pub fn cursor(me: &StudioView) -> CursorStyle {
    if !me.ready() { return CursorStyle::Arrow }
    match &me.gesture { Some(Gesture::Pan { .. } | Gesture::Pose(_)) => return CursorStyle::ClosedHand, Some(Gesture::Pick { .. } | Gesture::Size { .. }) => return CursorStyle::None, _ => {} }
    if me.turning.is_some() || (me.space && me.mods.control) || matches!(me.gesture, Some(Gesture::Turn { .. })) { return CursorStyle::ResizeUpDown }
    if (me.space && me.mods.shift) || matches!(me.gesture, Some(Gesture::Zoom { .. } | Gesture::Amount { .. })) || (me.adjusting.is_some() && !me.space) { return CursorStyle::ResizeLeftRight }
    if me.space { return CursorStyle::OpenHand }
    match me.held_tool(me.mods) {
        Tool::Brush | Tool::Eraser | Tool::Blend => CursorStyle::None,
        Tool::Hand => CursorStyle::OpenHand,
        Tool::Pose => if me.scene().is_none() { CursorStyle::Arrow } else if me.pointer.and_then(|p| me.pose_over(p)).is_some() { CursorStyle::PointingHand } else { CursorStyle::OpenHand },
        Tool::Move => match me.pointer.and_then(|p| me.grip_at(p)) {
            Some(Grip::Turn) => CursorStyle::Crosshair,
            Some(Grip::Point(_)) => CursorStyle::PointingHand,
            Some(Grip::Side(x, y)) => side_cursor(me, x, y),
            _ => CursorStyle::Move,
        },
        _ => CursorStyle::Crosshair,
    }
}
/// The double arrow a handle is pulled along, as it is turned on screen.
fn side_cursor(me: &StudioView, x: i8, y: i8) -> CursorStyle {
    let Some(l) = &me.s().lifted else { return CursorStyle::Move };
    let m = me.view.map().of(&l.picture.at);
    let (o, p) = (m.at(0., 0.), m.at(x as f32, y as f32));
    let g = (p.1 - o.1).atan2(p.0 - o.0).to_degrees().rem_euclid(180.);
    match g { g if !(22.5..157.5).contains(&g) => CursorStyle::ResizeLeftRight, g if g < 67.5 => CursorStyle::ResizeUpLeftDownRight, g if g < 112.5 => CursorStyle::ResizeUpDown, _ => CursorStyle::ResizeUpRightDownLeft }
}

impl StudioView {
    fn now(&self) -> f64 { self.start.elapsed().as_secs_f64() * 1000. }
    fn mouse(&self, p: Point<Pixels>) -> Hit { let (x, y) = self.local(p); Hit { x, y, p: if self.prefs.mouse_pressure { self.mouse_p } else { 1. }, lean: 0., dir: 0., t: self.now() } }
    pub(super) fn canvas_point(&self, h: (f32, f32)) -> (f32, f32) { self.view.to_canvas(h.0, h.1) }
    fn sample(&self, h: &Hit) -> Sample {
        let (x, y) = self.view.to_canvas(h.x, h.y);
        // where the pen leans on the page, not on the screen
        let dir = { let (a, b) = (self.view.to_canvas(0., 0.), self.view.to_canvas(h.dir.cos(), h.dir.sin())); (b.1 - a.1).atan2(b.0 - a.0) };
        Sample { x, y, p: self.prefs.press(h.p), lean: h.lean, dir, t: h.t }
    }
    /// The tool the keys held down make of the chosen one.
    pub(super) fn held_tool(&self, m: Modifiers) -> Tool {
        let paints = matches!(self.tool, Tool::Brush | Tool::Eraser | Tool::Blend | Tool::Bucket);
        if paints && m.alt && !m.control { return Tool::Picker }
        if paints && (m.control || m.platform) && !m.alt { return Tool::Move }
        self.tool
    }

    fn press(&mut self, h: Hit, with: With, m: Modifiers, clicks: usize, cx: &mut Context<Self>) {
        self.pointer = Some((h.x, h.y));
        self.end_typing(true, cx);
        // a mouse's press only shuts what is open; a pen's draws on at once
        let shut = self.pop.take().is_some() | self.base.take().is_some() | self.shut_base.as_ref().is_some_and(|s| s.1.elapsed() < Duration::from_millis(60));
        if shut { self.shut_base = None; self.show(cx); if with == With::Mouse { return } }
        if self.shaped.take().is_some() | self.poured.take().is_some() { self.show(cx); }
        if self.anim.playing() { self.play(cx); return }
        if !self.ready() || self.gesture.is_some() { return }
        let at = (h.x, h.y);
        let c = self.canvas_point(at);
        if let Some(used) = &mut self.turning { *used = true; self.gesture = Some(Gesture::Turn { last: at, angle: self.view.angle }); cx.notify(); return }
        if self.space { self.space_from = None; self.start_view(at, m); cx.notify(); return }
        if with != With::Barrel && let Some((id, i, field, start, span)) = self.amount() { self.gesture = Some(Gesture::Amount { from: at.0, id, at: i, field, start, span }); return }
        self.adjusting = None;
        if let Some(s) = &mut self.spring { s.used = true; }
        let tool = match with { _ if self.tool == Tool::Pose => Tool::Pose, With::Barrel => Tool::Picker, With::Eraser => Tool::Eraser, _ => self.held_tool(m) };
        if tool == Tool::Hand && let Some(i) = self.vanish_at(at) { self.gesture = Some(Gesture::Vanish(i)); return }
        if tool == Tool::Hand { self.start_view(at, m); cx.notify(); return }
        if tool == Tool::Picker { self.gesture = Some(Gesture::Pick { was: self.prefs.color }); self.pick_at(c, cx); return }
        if tool == Tool::Pose || self.tool == Tool::Pose { self.pose_press(at, m, with == With::Barrel, cx); return }
        if self.read_only { return }
        if self.s().lifted.is_some() && tool != Tool::Move { self.edit(cx, |s| s.finish()); }
        match tool {
            Tool::Brush | Tool::Eraser | Tool::Blend => {
                if m.shift && let Some(a) = self.last_end {
                    self.gesture = Some(Gesture::Shape { a, form: Form::Line, tool, points: vec![], p: 1. });
                    self.shape_to(c, Modifiers::default(), cx);
                    return
                }
                let s = self.sample(&h);
                let brush = self.brush_as(tool);
                let lead = if self.s().guide.leads && self.s().guide.net != Net::Off && !brush.act.bends() { Lead::Asked } else { Lead::Free };
                let snaps = self.prefs.snap && !brush.direct() && tool != Tool::Eraser && lead == Lead::Free;
                if !self.start_stroke(brush, s, cx) { return }
                self.gesture = Some(Gesture::Stroke { raw: vec![s], rest: (h.x, h.y, h.t), meant: None, snaps, lead });
                cx.notify();
            }
            Tool::Bucket => self.pour(c, cx),
            Tool::Select => {
                let how = if m.shift && m.alt { Join::Both } else if m.shift { Join::Add } else if m.alt { Join::Cut } else { self.joins };
                if self.prefs.marquee == Marquee::Wand {
                    let (x, y) = (c.0.floor() as i32, c.1.floor() as i32);
                    if !self.s().doc.rect().has(x, y) { return }
                    let (near, all) = (self.near(), self.prefs.all_layers);
                    self.edit(cx, |s| s.wand(x, y, &near, all, how));
                    return
                }
                if clicks >= 2 { self.edit(cx, |s| s.select_none()); return }
                self.gesture = Some(Gesture::Region { a: c, b: c, points: vec![c], how, held: m.shift });
                cx.notify();
            }
            Tool::Move => {
                let grip = if self.s().lifted.is_some() { self.grip_at(at) } else { Some(Grip::Whole) };
                let Some(grip) = grip else { self.edit(cx, |s| s.finish()); return };
                if let Err(no) = self.take_up() { self.refused(no, cx); return }
                // Ctrl pulls the one corner, whatever they do else
                let grip = match grip { Grip::Side(x, y) if x != 0 && y != 0 && (m.control || m.platform) => { self.set_pulls(Pulls::Corners, cx); Grip::Point(match (x, y) { (-1, -1) => 0, (1, -1) => 1, (1, 1) => 2, _ => 3 }) } g => g };
                let Some((start, bend)) = self.s().lifted.as_ref().map(|l| (l.picture.at, l.bend.clone())) else { return };
                self.gesture = Some(Gesture::Carry { grip, from: c, start, bend });
                self.show(cx);
            }
            Tool::Picker | Tool::Hand | Tool::Pose => {}
        }
    }
    /// The stroke starts, in the colour; false when the layer doesn't take it.
    fn start_stroke(&mut self, brush: Brush, s: Sample, cx: &mut Context<Self>) -> bool {
        if brush.act == moon_draw::brush::Act::Paint { self.used_color(); }
        let (color, weight) = (self.prefs.color, self.prefs.heavy(self.scale / self.view.zoom));
        let st = self.sm();
        (st.color, st.weight) = (color, weight);
        if let Err(no) = st.pen_down(brush, s) { self.refused(no, cx); return false }
        true
    }
    fn near(&self) -> Near { let p = &self.prefs; Near { tolerance: p.tolerance, gap: p.gap as i32, grow: p.grow as i32, touching: p.touching } }
    fn start_view(&mut self, at: (f32, f32), m: Modifiers) {
        self.gesture = Some(if m.control || m.platform { Gesture::Turn { last: at, angle: self.view.angle } } else if m.shift { Gesture::Zoom { from: at, last: at.0 - at.1 } } else { Gesture::Pan { last: at } });
    }
    fn pick_at(&mut self, c: (f32, f32), cx: &mut Context<Self>) {
        let (x, y) = (c.0.floor() as i32, c.1.floor() as i32);
        if self.s().doc.rect().has(x, y) { let p = self.composer.color(x, y); if p[3] > 0 { self.set_color([p[0], p[1], p[2]], cx); } }
        cx.notify();
    }

    fn drag(&mut self, hits: &[Hit], m: Modifiers, cx: &mut Context<Self>) {
        let Some(h) = hits.last().copied() else { return };
        self.pointer = Some((h.x, h.y));
        self.mods = m;
        let at = (h.x, h.y);
        let c = self.canvas_point(at);
        let Some(mut g) = self.gesture.take() else { return };
        match &mut g {
            Gesture::Stroke { raw, rest, meant, lead, .. } => {
                if let Some((points, held, shown)) = meant {
                    let v = pulled(points, *held, c);
                    let v = if m.shift { shape::even(&v) } else { v };
                    self.sm().pen_shape(&v);
                    *shown = v;
                } else {
                    for h in hits {
                        let mut s = self.sample(h);
                        let o = raw.first().map_or((s.x, s.y), |a| (a.x, a.y));
                        if *lead == Lead::Asked {
                            // too near yet to tell the way
                            if (s.x - o.0).hypot(s.y - o.1) * self.view.zoom < 7. * self.scale { continue }
                            *lead = self.s().guide.way(o, (s.x, s.y)).map_or(Lead::Free, Lead::Along);
                        }
                        if let Lead::Along(way) = *lead { (s.x, s.y) = Guide::onto(o, way, (s.x, s.y)); }
                        raw.push(s);
                        self.sm().pen_move(s);
                    }
                    if (h.x - rest.0).hypot(h.y - rest.1) > 5. * self.scale { *rest = (h.x, h.y, h.t); }
                }
            }
            Gesture::Shape { .. } => { self.gesture = Some(g); self.shape_to(c, m, cx); return }
            Gesture::Region { a, b, points, held, .. } => {
                *held &= m.shift;
                *b = if m.shift && !*held && self.prefs.marquee != Marquee::Lasso { let d = (c.0 - a.0).abs().max((c.1 - a.1).abs()); (a.0 + d.copysign(c.0 - a.0), a.1 + d.copysign(c.1 - a.1)) } else { c };
                for h in hits { let p = self.canvas_point((h.x, h.y)); if points.last().is_none_or(|l| (l.0 - p.0).hypot(l.1 - p.1) * self.view.zoom > 1.) { points.push(p); } }
            }
            Gesture::Carry { grip, from, bend: Some(b), .. } => {
                let mut to = b.clone();
                match *grip {
                    Grip::Point(i) => if let Some(p) = b.points().get(i) { to.pull(i, (p.0 + c.0 - from.0, p.1 + c.1 - from.1)); },
                    Grip::Turn => { let o = b.at(0.5, 0.5); let g = (c.1 - o.1).atan2(c.0 - o.0) - (from.1 - o.1).atan2(from.0 - o.0); to = to.moved(&Affine::shift(o.0, o.1).of(&Affine::turn(g)).of(&Affine::shift(-o.0, -o.1))); }
                    _ => to = to.moved(&Affine::shift(c.0 - from.0, c.1 - from.1)),
                }
                self.sm().bend(to);
            }
            Gesture::Vanish(i) => if let Some(p) = self.sm().guide.vanish.get_mut(*i) { *p = c; },
            Gesture::Carry { grip, from, start, .. } => {
                let Some(b) = self.s().lifted.as_ref().map(|l| l.bounds) else { return };
                let to = carried(*grip, *from, c, start, (b.w() as f32, b.h() as f32), m);
                self.sm().carry(to);
            }
            Gesture::Pan { last } => { self.view.pan(at.0 - last.0, at.1 - last.1); *last = at; }
            Gesture::Turn { last, angle } => {
                let o = (self.view.w / 2., self.view.h / 2.);
                let turn = (at.1 - o.1).atan2(at.0 - o.0) - (last.1 - o.1).atan2(last.0 - o.0);
                *angle += (turn + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                *last = at;
                // holds at every quarter
                let q = std::f32::consts::FRAC_PI_2;
                let near = (*angle / q).round() * q;
                let to = if (*angle - near).abs() < 0.05 { near } else { *angle };
                self.view.turn_at(o.0, o.1, to - self.view.angle);
            }
            Gesture::Zoom { from, last } => { self.view.zoom_at(from.0, from.1, 1.006f32.powf((at.0 - at.1 - *last) / self.scale)); *last = at.0 - at.1; }
            Gesture::Amount { from, id, at: i, field, start, span } => {
                let (id, i, field, span) = (*id, *i, *field, *span);
                let v = span.round(span.v(span.t(*start) + (at.0 - *from) / (420. * self.scale)));
                self.edit(cx, |s| s.set(id, "effect", true, |l| if let Some(e) = l.effects.get_mut(i) { fx::set(&mut e.fx, field, fx::Value::Number(v, span)); }));
            }
            Gesture::Pick { .. } => self.pick_at(c, cx),
            Gesture::Pose(d) => self.pose_to(d, at, m, cx),
            Gesture::Size { from, size, hard } => {
                let k = self.view.zoom;
                let (size, hard) = ((*size + (at.0 - from.0) * 2. / k).clamp(moon_draw::brush::SIZES.0, moon_draw::brush::SIZES.1), (*hard + (from.1 - at.1) / (200. * self.scale)).clamp(0., 1.));
                let t = self.brush_tool();
                let b = self.brush_mut(t);
                (b.size, b.hardness) = (size, hard);
            }
        }
        self.gesture = Some(g);
        cx.notify();
    }

    /// The shape being pulled reaches to `c`.
    fn shape_to(&mut self, c: (f32, f32), m: Modifiers, cx: &mut Context<Self>) {
        let turned = if self.view.flip { -self.view.angle } else { self.view.angle };
        let zoom = self.view.zoom;
        let Some(Gesture::Shape { a, form, tool, points, p }) = &mut self.gesture else { return };
        if points.is_empty() && (c.0 - a.0).hypot(c.1 - a.1) * zoom < 3. { return }
        let mut v = shape::outline(*form, *a, c, m.shift, m.alt, turned);
        for s in &mut v { s.p = *p; }
        let (first, tool) = (points.is_empty(), *tool);
        *points = v.clone();
        let brush = self.brush_as(tool);
        // a brush laid straight on the pixels starts anew each time
        if first || brush.direct() { if !first { self.sm().cancel(); } if !self.start_stroke(brush, v[0], cx) { self.gesture = None; return } }
        self.sm().pen_shape(&v);
        cx.notify();
    }

    fn release(&mut self, h: Option<Hit>, cx: &mut Context<Self>) {
        self.let_go(h, cx);
        if self.gesture.is_none() && self.spring.as_ref().is_some_and(|s| s.over) { self.spring_back(cx); }
    }
    fn let_go(&mut self, h: Option<Hit>, cx: &mut Context<Self>) {
        let Some(g) = self.gesture.take() else { return };
        match g {
            Gesture::Stroke { raw, meant, .. } => {
                let end = raw.last().map(|s| (s.x, s.y));
                self.last_end = end;
                if let Some((_, _, v)) = meant { self.sm().pen_shape_up(); self.last_end = v.last().map(|s| (s.x, s.y)); if self.brush_tool() == Tool::Brush { self.shaped = Some(Shaped { form: None, filled: false, tool: Tool::Brush, points: v }); } } else { self.sm().pen_up(); }
                self.changed(cx);
            }
            Gesture::Shape { points, .. } => {
                if points.is_empty() { cx.notify(); return }
                self.sm().pen_shape_up();
                self.last_end = points.last().map(|s| (s.x, s.y));
                self.changed(cx);
            }
            Gesture::Region { a, b, points, how, .. } => {
                let r = self.s().doc.rect();
                let small = (a.0 - b.0).hypot(a.1 - b.1) * self.view.zoom < 3. && points.len() < 4;
                if small { if how == Join::New { self.edit(cx, |s| s.select_none()); } cx.notify(); return }
                let m = match self.prefs.marquee { Marquee::Ellipse => select::ellipse(a, b, &r), Marquee::Lasso => select::polygon(&points, &r), _ => { let o = |p: (f32, f32)| (p.0.round(), p.1.round()); select::rectangle(o(a), o(b), &r) } };
                self.edit(cx, |s| s.select(m, how));
            }
            Gesture::Carry { .. } => self.changed(cx),
            Gesture::Pick { .. } => { self.used_color(); if self.tool == Tool::Picker && self.spring.is_none() { self.tool = self.before_pick; } self.show(cx); }
            Gesture::Amount { .. } => { self.sm().settle(); self.changed(cx); }
            Gesture::Pose(d) => self.pose_release(*d, h.map(|h| (h.x, h.y)), cx),
            Gesture::Size { .. } => self.show(cx),
            Gesture::Pan { .. } | Gesture::Turn { .. } | Gesture::Zoom { .. } | Gesture::Vanish(_) => cx.notify(),
        }
    }
    /// The gesture is dropped as if it never began.
    pub(super) fn abandon(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(g) = self.gesture.take() else { return false };
        match g {
            Gesture::Stroke { .. } | Gesture::Shape { .. } => { self.sm().cancel(); }
            Gesture::Carry { bend: Some(b), .. } => self.sm().bend(b),
            Gesture::Carry { start, .. } => self.sm().carry(start),
            Gesture::Pick { was } => self.set_color(was, cx),
            Gesture::Amount { id, at, field, start, span, .. } => { let s = self.sm(); s.set(id, "effect", true, |l| if let Some(e) = l.effects.get_mut(at) { fx::set(&mut e.fx, field, fx::Value::Number(start, span)); }); s.settle(); }
            Gesture::Pose(d) => self.pose_abandon(*d),
            _ => {}
        }
        self.show(cx);
        true
    }

    /// Before each frame: what goes on by itself.
    pub(super) fn frame(&mut self, cx: &mut Context<Self>) {
        let now = self.now();
        let Some(Gesture::Stroke { raw, rest, meant, snaps, .. }) = &mut self.gesture else { return };
        if meant.is_some() { return }
        if *snaps && now - rest.2 > 550. && raw.len() > 6 && let Some(v) = shape::meant(raw) {
            let held = raw.last().map_or((0., 0.), |s| (s.x, s.y));
            *meant = Some((v.clone(), held, v.clone()));
            self.sm().pen_shape(&v);
        } else { self.sm().pen_wait(now); }
        let _ = cx;
    }

    /// Fills from a point outwards with the colour in hand; how far can still be pulled afterwards.
    fn pour(&mut self, c: (f32, f32), cx: &mut Context<Self>) {
        let (x, y) = (c.0.floor() as i32, c.1.floor() as i32);
        if self.read_only || !self.s().doc.rect().has(x, y) { return }
        let (near, all) = (self.near(), self.prefs.all_layers);
        self.used_color();
        let color = self.prefs.color;
        self.sm().finish();
        let r = { let s = self.sm(); s.color = color; s.bucket(x, y, &near, all, 1.) };
        match r { Ok(()) => { (self.poured, self.shaped) = (Some((x, y)), None); self.changed(cx) } Err(no) => self.refused(no, cx) }
    }
    pub(super) fn pour_again(&mut self, at: (i32, i32), cx: &mut Context<Self>) { self.sm().undo(); self.pour((at.0 as f32 + 0.5, at.1 as f32 + 0.5), cx); }
    /// The shape just drawn as another one (none: as it was drawn), in the same place.
    pub(super) fn shape_as(&mut self, form: Option<(Form, bool)>, cx: &mut Context<Self>) {
        let Some(mut s) = self.shaped.take() else { return };
        let (Some(first), Some(last)) = (s.points.first().copied(), s.points.last().copied()) else { return };
        let (mut a, mut b) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        for p in &s.points { a = (a.0.min(p.x), a.1.min(p.y)); b = (b.0.max(p.x), b.1.max(p.y)); }
        let open = (first.x - last.x).hypot(first.y - last.y) > 0.35 * (b.0 - a.0).hypot(b.1 - a.1);
        let v = match form {
            None => s.points.clone(),
            Some((f @ (Form::Line | Form::Arrow), even)) => { let (p, q) = if open { ((first.x, first.y), (last.x, last.y)) } else { (a, b) }; shape::outline(f, p, q, even, false, 0.) }
            Some((f, even)) => {
                // about the same middle; a line has no height of its own
                let (o, mut r) = (((a.0 + b.0) / 2., (a.1 + b.1) / 2.), ((b.0 - a.0) / 2., (b.1 - a.1) / 2.));
                if open || r.0.min(r.1) < 0.08 * r.0.max(r.1) { let l = r.0.max(r.1); r = (l, l * 0.7); }
                if even { let l = (r.0 + r.1) / 2.; r = (l, l); }
                shape::outline(f, (o.0 - r.0, o.1 - r.1), (o.0 + r.0, o.1 + r.1), false, false, 0.)
            }
        };
        let press = s.points.iter().map(|p| p.p).sum::<f32>() / s.points.len() as f32;
        let v: Vec<Sample> = v.into_iter().map(|p| Sample { p: if form.is_some() { press } else { p.p }, ..p }).collect();
        self.sm().undo();
        let brush = self.brush_as(s.tool);
        if v.is_empty() || !self.start_stroke(brush, v[0], cx) { return }
        self.sm().pen_shape(&v);
        self.sm().pen_shape_up();
        if s.filled && !matches!(form, Some((Form::Line | Form::Arrow, _))) { let p: Vec<(f32, f32)> = v.iter().map(|s| (s.x, s.y)).collect(); let _ = self.sm().fill_shape(&p, true); }
        s.form = form;
        self.shaped = Some(s);
        self.changed(cx);
    }

    // ------------------------------------------------------------ moving pixels

    /// A lifted picture's corners on the screen (left top, right top, right bottom, left bottom).
    pub(super) fn lifted_corners(&self) -> Option<[(f32, f32); 4]> {
        let m = self.view.map();
        Some(self.s().lifted.as_ref()?.corners().map(|p| m.at(p.0, p.1)))
    }
    /// What pulling does from now on.
    pub(super) fn set_pulls(&mut self, to: Pulls, cx: &mut Context<Self>) {
        if self.read_only { return }
        if let Err(no) = self.take_up() { self.refused(no, cx); return }
        if to == self.pulls { return }
        self.pulls = to;
        let s = self.sm();
        if to != Pulls::Net { s.unbend(); }
        if to != Pulls::Whole && let Some(l) = &s.lifted {
            let b = l.bend.clone().unwrap_or_else(|| Bend::of(&l.picture.at, l.bounds.w() as f32, l.bounds.h() as f32));
            s.bend(if to == Pulls::Net { b.net() } else { b });
        }
        self.changed(cx);
    }
    /// The vanishing point under the pointer.
    fn vanish_at(&self, p: (f32, f32)) -> Option<usize> {
        let g = &self.s().guide;
        if g.net != Net::Perspective { return None }
        g.vanish.iter().position(|q| { let q = self.view.to_screen(q.0, q.1); (q.0 - p.0).hypot(q.1 - p.1) < 16. * self.scale })
    }
    /// The handles: where each is and what it does.
    pub(super) fn grips(&self) -> Vec<((f32, f32), Grip)> {
        if let Some(b) = self.s().lifted.as_ref().and_then(|l| l.bend.as_ref()) { return b.points().iter().enumerate().map(|(i, p)| (self.view.to_screen(p.0, p.1), Grip::Point(i))).collect() }
        let Some(q) = self.lifted_corners() else { return vec![] };
        let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2., (a.1 + b.1) / 2.);
        let long = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1) > 60. * self.scale;
        let mut v: Vec<((f32, f32), Grip)> = vec![(q[0], Grip::Side(-1, -1)), (q[1], Grip::Side(1, -1)), (q[2], Grip::Side(1, 1)), (q[3], Grip::Side(-1, 1))];
        if long(q[0], q[1]) { v.push((mid(q[0], q[1]), Grip::Side(0, -1))); v.push((mid(q[2], q[3]), Grip::Side(0, 1))); }
        if long(q[1], q[2]) { v.push((mid(q[1], q[2]), Grip::Side(1, 0))); v.push((mid(q[3], q[0]), Grip::Side(-1, 0))); }
        // the turn stands off the top side, outwards
        let (t, o) = (mid(q[0], q[1]), mid(mid(q[0], q[1]), mid(q[2], q[3])));
        let l = (t.0 - o.0).hypot(t.1 - o.1);
        let out = if l > 1. { ((t.0 - o.0) / l, (t.1 - o.1) / l) } else { (0., -1.) };
        v.push(((t.0 + out.0 * 28. * self.scale, t.1 + out.1 * 28. * self.scale), Grip::Turn));
        v
    }
    pub(super) fn grip_at(&self, p: (f32, f32)) -> Option<Grip> {
        let near = self.grips().into_iter().map(|(q, g)| ((q.0 - p.0).hypot(q.1 - p.1), g)).filter(|(d, _)| *d < 11. * self.scale).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, g)) = near { return Some(g) }
        let q = self.lifted_corners()?;
        let side = |a: (f32, f32), b: (f32, f32)| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
        let s = [side(q[0], q[1]), side(q[1], q[2]), side(q[2], q[3]), side(q[3], q[0])];
        if s.iter().all(|v| *v >= 0.) || s.iter().all(|v| *v <= 0.) { return Some(Grip::Whole) }
        // just outside turns, further away puts it down
        let far = (0..4).map(|i| { let (a, b) = (q[i], q[(i + 1) % 4]); let l = (b.0 - a.0).hypot(b.1 - a.1).max(1.); let t = (((p.0 - a.0) * (b.0 - a.0) + (p.1 - a.1) * (b.1 - a.1)) / (l * l)).clamp(0., 1.); (a.0 + (b.0 - a.0) * t - p.0).hypot(a.1 + (b.1 - a.1) * t - p.1) }).fold(f32::MAX, f32::min);
        (far < 40. * self.scale).then_some(Grip::Turn)
    }
    /// Changes what is lifted around its own middle.
    pub(super) fn carry_by(&mut self, m: Affine, cx: &mut Context<Self>) {
        if self.s().lifted.is_none() && let Err(no) = self.take_up() { self.refused(no, cx); return }
        let Some(l) = &self.s().lifted else { return };
        if let Some(b) = l.bend.clone() {
            let o = b.at(0.5, 0.5);
            let b = b.moved(&Affine::shift(o.0, o.1).of(&m).of(&Affine::shift(-o.0, -o.1)));
            self.sm().bend(b);
            self.changed(cx);
            return
        }
        let at = l.picture.at;
        let o = at.at(l.bounds.w() as f32 / 2., l.bounds.h() as f32 / 2.);
        let to = Affine::shift(o.0, o.1).of(&m).of(&Affine::shift(-o.0, -o.1)).of(&at);
        self.sm().carry(to);
        self.changed(cx);
    }

    /// What is lifted, as large as the canvas takes it whole.
    pub(super) fn fit_lifted(&mut self, cx: &mut Context<Self>) {
        self.set_pulls(Pulls::Whole, cx);
        let Some(b) = self.s().lifted.as_ref().map(|l| l.bounds) else { return };
        let (w, h) = (self.s().doc.w as f32, self.s().doc.h as f32);
        let k = (w / b.w() as f32).min(h / b.h() as f32);
        self.sm().carry(Affine::shift((w - b.w() as f32 * k) / 2., (h - b.h() as f32 * k) / 2.).of(&Affine::scale(k, k)));
        self.changed(cx);
    }

    /// Smaller or larger by a step.
    pub(super) fn step_size(&mut self, up: bool, cx: &mut Context<Self>) {
        let t = self.brush_tool();
        let b = self.brush_mut(t);
        let d = match b.size { s if s < 10. => 1., s if s < 40. => 2., s if s < 120. => 5., s if s < 300. => 10., _ => 25. };
        b.size = (if up { ((b.size / d).floor() + 1.) * d } else { ((b.size / d).ceil() - 1.) * d }).clamp(moon_draw::brush::SIZES.0, moon_draw::brush::SIZES.1);
        self.show(cx);
    }

    // ------------------------------------------------------------ the window's own events

    /// Moves and lifts go on outside the canvas, and bars are pulled outside theirs.
    pub(super) fn follow_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let me = cx.weak_entity();
        window.on_mouse_event({ let me = me.clone(); move |ev: &MouseMoveEvent, phase, _, cx| if phase == DispatchPhase::Capture { let _ = me.update(cx, |me, cx| me.moved_mouse(ev, cx)); } });
        window.on_mouse_event(move |ev: &MouseUpEvent, phase, _, cx| if phase == DispatchPhase::Capture { let _ = me.update(cx, |me, cx| me.lifted_mouse(ev, cx)); });
    }
    fn moved_mouse(&mut self, ev: &MouseMoveEvent, cx: &mut Context<Self>) {
        if self.slide.is_some() { self.slide_to(ev.position, false, cx); return }
        if self.is_picking() { self.pick_to(ev.position, cx); return }
        if self.refs_drag(ev.position, cx) { return }
        if self.gesture.is_none() || !self.fingers.is_empty() { return }
        // the slower the hand the harder it presses
        let (x, y) = self.local(ev.position);
        let now = self.now();
        if let (Some(p), Some(Gesture::Stroke { raw, .. })) = (self.pointer, &self.gesture) {
            let dt = raw.last().map_or(8., |s| now - s.t).clamp(1., 100.) as f32;
            let v = (x - p.0).hypot(y - p.1) / self.scale / dt;
            let to = 0.32 + 0.6 / (1. + (v / 0.9).powf(1.3));
            self.mouse_p += (to - self.mouse_p) * (1. - (-dt / 70.).exp());
        }
        let h = self.mouse(ev.position);
        self.drag(&[h], ev.modifiers, cx);
    }
    fn lifted_mouse(&mut self, ev: &MouseUpEvent, cx: &mut Context<Self>) {
        self.mouse_p = 0.3;
        if self.slide.is_some() { self.slide_to(ev.position, true, cx); return }
        if self.picked(cx) { return }
        if self.refs_let_go(cx) { return }
        if self.gesture.is_some() && self.fingers.is_empty() { let h = self.mouse(ev.position); self.release(Some(h), cx); }
    }

    // ------------------------------------------------------------ the pen and fingers

    pub(super) fn watch_pen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let k = self.scale;
        let px4 = |b: &Bounds<Pixels>| [(f32::from(b.left()) * k).floor() as i32, (f32::from(b.top()) * k).floor() as i32, (f32::from(b.right()) * k).ceil() as i32, (f32::from(b.bottom()) * k).ceil() as i32];
        let area = pen::Area { rect: if self.dialog.is_some() || !self.ready() { [0; 4] } else { px4(&self.bounds) }, holes: self.holes.borrow().iter().map(px4).collect() };
        let (me, ex, acx, win) = (cx.weak_entity(), cx.foreground_executor().clone(), cx.to_async(), window.window_handle());
        pen::place(window, cx.entity_id().as_u64(), area, Rc::new(move || {
            // out of the system's call first: the app may be in the middle of something
            let (me, mut acx) = (me.clone(), acx.clone());
            ex.spawn(async move { let _ = win.update(&mut acx, |_, window, cx| me.update(cx, |me, cx| me.touched(window, cx))); }).detach();
        }));
    }
    fn touched(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let all = pen::take(cx.entity_id().as_u64());
        let mut run: Vec<Hit> = vec![];
        for t in all {
            if t.phase == Phase::Down { self.focus(window, cx); }
            if !t.pen { self.finger(t, cx); continue }
            if t.phase == Phase::Down { self.pen_off = self.now() - t.t * 1000.; self.prefs.pen_seen = true; self.fingers.clear(); self.fingers_from = None; if self.gesture.is_some() { self.abandon(cx); } }
            let h = self.touch_hit(&t);
            match t.phase {
                Phase::Down => { let m = self.mods; self.press(h, if t.eraser { With::Eraser } else if t.barrel { With::Barrel } else { With::Pen }, m, 1, cx); }
                Phase::Move => run.push(h),
                Phase::Up | Phase::Cancel => {
                    if !run.is_empty() { let m = self.mods; self.drag(&std::mem::take(&mut run), m, cx); }
                    if t.phase == Phase::Up { self.release(Some(h), cx); } else { self.release(None, cx); }
                }
            }
        }
        if !run.is_empty() { let m = self.mods; self.drag(&run, m, cx); }
    }
    fn touch_hit(&self, t: &Touch) -> Hit {
        let o = (f32::from(self.bounds.origin.x) * self.scale, f32::from(self.bounds.origin.y) * self.scale);
        Hit { x: t.x - o.0, y: t.y - o.1, p: t.p, lean: t.lean, dir: t.dir, t: t.t * 1000. + self.pen_off }
    }
    /// One finger draws or moves the page, two zoom and turn it; a tap of two is undo, of three redo.
    fn finger(&mut self, t: Touch, cx: &mut Context<Self>) {
        let h = self.touch_hit(&t);
        let at = (h.x, h.y);
        let draws = self.prefs.finger_draws || !self.prefs.pen_seen;
        match t.phase {
            Phase::Down => {
                // a palm beside the pen
                if self.gesture.is_some() && self.fingers.is_empty() { return }
                if self.fingers.is_empty() { self.pen_off = self.now() - t.t * 1000.; self.fingers_from = Some((Instant::now(), 0, false)); }
                self.fingers.push(Finger { id: t.id, at, from: at });
                let n = self.fingers.len();
                if let Some(f) = &mut self.fingers_from { f.1 = f.1.max(n); }
                if n == 1 { let m = self.mods; if draws { let h = self.touch_hit(&t); self.press(Hit { p: 0.6, ..h }, With::Pen, m, 1, cx); } else { (self.pop, self.base) = (None, None); self.start_view(at, Modifiers::default()); } }
                // the second one makes it a move of the page: what the first began never was
                else if n == 2 { self.abandon(cx); }
            }
            Phase::Move => {
                let Some(i) = self.fingers.iter().position(|f| f.id == t.id) else { return };
                let old = self.fingers[i].at;
                self.fingers[i].at = at;
                let far = (at.0 - self.fingers[i].from.0).hypot(at.1 - self.fingers[i].from.1) > 12. * self.scale;
                if far && let Some(f) = &mut self.fingers_from { f.2 = true; }
                match self.fingers.len() {
                    1 => { let m = self.mods; self.drag(&[Hit { p: 0.6, ..h }], m, cx); }
                    2 if self.fingers_from.is_some_and(|f| f.2) => {
                        let o = self.fingers[1 - i].at;
                        let (a, b) = ((old.0 - o.0, old.1 - o.1), (at.0 - o.0, at.1 - o.1));
                        let mid = |p: (f32, f32)| ((p.0 + o.0) / 2., (p.1 + o.1) / 2.);
                        let (m0, m1) = (mid(old), mid(at));
                        self.view.pan(m1.0 - m0.0, m1.1 - m0.1);
                        self.view.zoom_at(m1.0, m1.1, (b.0.hypot(b.1) / a.0.hypot(a.1).max(1.)).clamp(0.5, 2.));
                        self.view.turn_at(m1.0, m1.1, (b.1.atan2(b.0) - a.1.atan2(a.0) + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI);
                        cx.notify();
                    }
                    _ => {}
                }
            }
            Phase::Up | Phase::Cancel => {
                self.fingers.retain(|f| f.id != t.id);
                if self.gesture.is_some() { self.release(Some(h), cx); }
                if self.fingers.is_empty() && let Some((when, most, moved)) = self.fingers_from.take() && !moved && when.elapsed() < Duration::from_millis(320) {
                    match most { 2 => self.undo(cx), 3 => self.redo(cx), _ => {} }
                }
            }
        }
    }
}

/// A shape held at its end and pulled from there: a line to the hand, a closed one larger and turned about its middle.
fn pulled(v: &[Sample], held: (f32, f32), to: (f32, f32)) -> Vec<Sample> {
    let (Some(a), Some(b)) = (v.first(), v.last()) else { return vec![] };
    let (dx, dy) = (to.0 - held.0, to.1 - held.1);
    let closed = (a.x - b.x).hypot(a.y - b.y) < 1.;
    let map = if closed {
        let n = v.len() as f32;
        let o = (v.iter().map(|s| s.x).sum::<f32>() / n, v.iter().map(|s| s.y).sum::<f32>() / n);
        let (p, q) = ((held.0 - o.0, held.1 - o.1), (to.0 - o.0, to.1 - o.1));
        let k = (q.0.hypot(q.1) / p.0.hypot(p.1).max(1.)).clamp(0.05, 40.);
        // a small slip of the hand turns nothing
        let g = q.1.atan2(q.0) - p.1.atan2(p.0);
        let g = if g.abs() < 0.12 { 0. } else { g };
        Affine::shift(o.0, o.1).of(&Affine::turn(g)).of(&Affine::scale(k, k)).of(&Affine::shift(-o.0, -o.1))
    } else {
        let (p, q) = ((b.x - a.x, b.y - a.y), (b.x + dx - a.x, b.y + dy - a.y));
        let k = q.0.hypot(q.1) / p.0.hypot(p.1).max(1.);
        Affine::shift(a.x, a.y).of(&Affine::turn(q.1.atan2(q.0) - p.1.atan2(p.0))).of(&Affine::scale(k, k)).of(&Affine::shift(-a.x, -a.y))
    };
    v.iter().map(|s| { let (x, y) = map.at(s.x, s.y); Sample { x, y, ..*s } }).collect()
}

/// Where a picture of `size` that lay at `start` goes when `grip` is pulled from `from` to `to`.
fn carried(grip: Grip, from: (f32, f32), to: (f32, f32), start: &Affine, size: (f32, f32), m: Modifiers) -> Affine {
    match grip {
        Grip::Whole | Grip::Point(_) => {
            let (mut dx, mut dy) = (to.0 - from.0, to.1 - from.1);
            if m.shift { if dx.abs() > dy.abs() { dy = 0. } else { dx = 0. } }
            // whole pixels: nothing is blurred by being moved
            Affine::shift(dx.round(), dy.round()).of(start)
        }
        Grip::Turn => {
            let o = start.at(size.0 / 2., size.1 / 2.);
            let mut g = (to.1 - o.1).atan2(to.0 - o.0) - (from.1 - o.1).atan2(from.0 - o.0);
            if m.shift { let k = std::f32::consts::PI / 12.; let is = start.b.atan2(start.a); g = ((is + g) / k).round() * k - is; }
            Affine::shift(o.0, o.1).of(&Affine::turn(g)).of(&Affine::shift(-o.0, -o.1)).of(start)
        }
        Grip::Side(x, y) => {
            if start.det().abs() < 1e-9 { return *start }
            let back = start.back();
            let (p, q) = (back.at(from.0, from.1), back.at(to.0, to.1));
            // the opposite side stays, with alt the middle
            let hold = |s: i8, l: f32| if m.alt { l / 2. } else { l / 2. - s as f32 * l / 2. };
            let o = (hold(x, size.0), hold(y, size.1));
            let k = |s: i8, p: f32, q: f32, o: f32| if s == 0 || (p - o).abs() < 1e-3 { 1. } else { let k = (q - o) / (p - o); if k.abs() < 0.01 { 0.01f32.copysign(k) } else { k } };
            let (mut kx, mut ky) = (k(x, p.0, q.0, o.0), k(y, p.1, q.1, o.1));
            // a corner keeps the picture's shape, unless ⇧ is held
            if x != 0 && y != 0 && !m.shift { let v = if (kx.abs() - 1.).abs() > (ky.abs() - 1.).abs() { kx.abs() } else { ky.abs() }; (kx, ky) = (v.copysign(kx), v.copysign(ky)); }
            start.of(&Affine::shift(o.0, o.1)).of(&Affine::scale(kx, ky)).of(&Affine::shift(-o.0, -o.1))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    const NONE: Modifiers = Modifiers { control: false, alt: false, shift: false, platform: false, function: false };
    fn near(a: (f32, f32), b: (f32, f32)) -> bool { (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01 }
    #[test]
    fn a_corner_is_pulled_from_the_other() {
        let at = Affine::shift(10., 20.);
        let m = carried(Grip::Side(1, 1), (110., 70.), (210., 120.), &at, (100., 50.), NONE);
        assert!(near(m.at(0., 0.), (10., 20.)) && near(m.at(100., 50.), (210., 120.)));
        let m = carried(Grip::Side(1, 0), (110., 45.), (60., 45.), &at, (100., 50.), Modifiers { alt: true, ..NONE });
        assert!(near(m.at(50., 0.), (60., 20.)) && near(m.at(100., 0.), (60.5, 20.)));
        let m = carried(Grip::Side(1, 1), (110., 70.), (210., 70.), &at, (100., 50.), Modifiers { shift: true, ..NONE });
        assert!(near(m.at(100., 50.), (210., 70.)));
    }
    #[test]
    fn a_turn_keeps_the_middle() {
        let m = carried(Grip::Turn, (50., -20.), (120., 25.), &Affine::ID, (100., 50.), NONE);
        assert!(near(m.at(50., 25.), (50., 25.)) && near(m.at(50., 0.), (75., 25.)));
    }
    #[test]
    fn a_held_line_follows_the_hand() {
        let s = |x: f32, y: f32| Sample { x, y, p: 1., ..Default::default() };
        let v = pulled(&[s(0., 0.), s(5., 0.), s(10., 0.)], (11., 1.), (1., 11.));
        assert!(near((v[0].x, v[0].y), (0., 0.)) && near((v[2].x, v[2].y), (0., 10.)) && near((v[1].x, v[1].y), (0., 5.)));
    }
}
