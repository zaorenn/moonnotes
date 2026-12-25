//! The drawing studio: an `.ora` drawing over the whole note pane (as a Board or a Database file
//! opens), with layers, a pen's pressure, references to draw after, a PDF's pages to draw on and
//! 3D figures to pose. What a drawing is and how it is drawn is `moon_draw` (`crates/draw`,
//! without a window); here is what one sees and touches:
//!
//! - `screen`: the canvas pane as tiles, only those a stroke touches drawn again.
//! - `pen`: pressure, tilt and fingers, from the system's own messages; `wintab`: from the tablet's driver where Windows Ink is off.
//! - `hand`: what the pointer does with each tool.
//! - `overlay`: what is drawn over the canvas (the brush's ring, handles, a shape being pulled).
//! - `room`: the bar on top, the sliders at the side, which panel is open, what stands at the bottom.
//! - `library`, `picker`, `panel`, `actions`, `fx`, `pieces`: the panels: brushes, colours, layers, all else, effects.
//! - `anim`: the pages as frames of an animation.
//! - `refs`, `pdf`, `pose`, `models`: references, a PDF under the drawing, 3D figures, the shelf of them and Blender.
//! - `keep`: opening, saving on its own, exports.
//!
//! The panes beside the canvas are views of their own (`Pane`), drawn again only when what they
//! show changes (`show`), not with every step of the pen (`redraw`).

mod actions;
mod anim;
mod dialogs;
mod export;
mod fx;
mod hand;
mod keep;
mod keys;
mod library;
mod models;
mod names;
mod overlay;
mod panel;
mod pdf;
pub mod pen;
mod picker;
mod pieces;
mod pose;
mod pose_tab;
pub mod prefs;
mod refs;
mod room;
mod screen;
#[cfg(windows)]
mod wintab;

pub use keys::bind_keys;

use crate::design::Pointer as _;
use crate::settings::tr;
use crate::ui::TipExt;
use gpui::prelude::FluentBuilder;
use gpui::*;
use hand::Gesture;
use moon_draw::brush::Brush;
use moon_draw::compose::Composer;
use moon_draw::doc::{Doc, Id, Kind, Layer};
use moon_draw::ora;
use moon_draw::select::Join;
use moon_draw::shape::Form;
use moon_draw::studio::{No, Studio};
use moon_draw::view::{Look, View};
use pieces::{eat, heading, hue_color, on};
use prefs::StudioPrefs;
use room::Base;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A new drawing's file: a clear sheet with white paper and one empty layer.
pub fn blank() -> anyhow::Result<Vec<u8>> { Ok(ora::write(&ora::blank(2400, 1700, 200, Some([255; 3]), &format!("{} 1", tr("Layer"))))?) }

pub enum StudioEvent {
    /// Out of the drawing.
    Close,
    /// Written to its file.
    Saved,
    /// Its earlier versions are asked for.
    History,
    Toast(crate::design::ToastTone, String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tool { #[default] Brush, Eraser, Blend, Bucket, Select, Move, Picker, Hand, Pose }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Marquee { #[default] Rect, Ellipse, Lasso, Wand }

/// What pulling at lifted pixels does: resizes them whole, sets their corners as if seen at an angle, or bends them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pulls { #[default] Whole, Corners, Net }

/// A tool held by its key: the one before comes back when the key is let go of, if it was used meanwhile.
struct Spring { key: String, before: Tool, used: bool, over: bool, from: Instant }

/// A line that became a shape: it can be made another one, or filled, until the next stroke.
struct Shaped { form: Option<(Form, bool)>, filled: bool, tool: Tool, points: Vec<moon_draw::stroke::Sample> }

/// The popup open, one at a time.
#[derive(Clone, Debug, PartialEq)]
pub enum Pop { Blend(Id), Effects(Id), AddLayer, LayerMenu(Id, Point<Pixels>), Brush(String, Point<Pixels>), Quick(Point<Pixels>), Color(picker::Target), PoseAdd, PosePack, PoseAbout, PoseMenu(Point<Pixels>) }

/// Which side of the studio a `Pane` shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side { Top, Side, Dock }

/// A part of the studio around the canvas, drawn again only when told.
struct Pane { studio: WeakEntity<StudioView>, side: Side }
impl Render for Pane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(s) = self.studio.upgrade() else { return div().into_any_element() };
        let side = self.side;
        s.update(cx, |me, cx| match side { Side::Top => room::top(me, window, cx).into_any_element(), Side::Side => room::side(me, window, cx).into_any_element(), Side::Dock => panel::dock(me, window, cx).into_any_element() })
    }
}

pub struct StudioView {
    pub focus: FocusHandle,
    path: PathBuf,
    title: SharedString,
    /// The file is still being read (or why it can't be).
    state: keep::State,
    /// A `Studio` for each page, each with its own undo.
    pub pages: Vec<Studio>,
    pub at: usize,
    pdf: Option<Arc<Vec<u8>>>,
    refs: Vec<refs::RefView>,
    ref_drag: Option<refs::RefDrag>,
    pdf_busy: bool,
    saver: keep::Saver,
    read_only: bool,

    composer: Composer,
    /// A picture that takes long, being made while the one before still shows; and one that is ready.
    baking: Option<Task<()>>,
    baked: Option<Composer>,
    screen: screen::Screen,
    view: View,
    fitted: bool,
    /// The canvas pane, and its corner in whole device pixels.
    bounds: Bounds<Pixels>,
    scale: f32,
    /// What lies over the canvas, for the pen's area.
    holes: Rc<RefCell<Vec<Bounds<Pixels>>>>,
    panes: Vec<(Side, Entity<Pane>)>,

    pub prefs: StudioPrefs,
    pub tool: Tool,
    /// The tool a held key or the pen's other end took the place of.
    gesture: Option<Gesture>,
    spring: Option<Spring>,
    pulls: Pulls,
    /// The pointer over the canvas, in its device pixels.
    pointer: Option<(f32, f32)>,
    mods: Modifiers,
    space: bool,
    /// Since when it is held, while nothing was done with it.
    space_from: Option<Instant>,
    /// R is held: a pull turns the page; and whether one did.
    turning: Option<bool>,
    /// Fingers down, and whether a pen has ever been used here: then a finger only moves the page.
    fingers: Vec<hand::Finger>,
    fingers_from: Option<(Instant, usize, bool)>,
    /// Where the last stroke ended (⇧ goes on from there with a straight line).
    last_end: Option<(f32, f32)>,
    /// The mouse's made-up pressure.
    mouse_p: f32,
    start: Instant,
    pen_off: f64,

    /// The panel that is open; the one a press has just shut.
    base: Option<Base>,
    shut_base: Option<(Base, Instant)>,
    /// The studio is the whole window: its bar holds the window's buttons and drags it.
    pub whole: bool,
    /// The effect being set right after it was put on.
    adjusting: Option<(Id, usize)>,
    before_pick: Tool,
    /// What a selection does with the one there is.
    joins: Join,
    /// Where a colour was let fall: how far it spreads can still be pulled.
    poured: Option<(i32, i32)>,
    shaped: Option<Shaped>,
    anim: anim::Anim,
    shelf: library::Shelf,
    shelf3: models::Models,
    samples: actions::Samples,
    act_tab: usize,
    pop: Option<Pop>,
    slide: Option<pieces::Slide>,
    typing: Option<pieces::Typing>,
    /// Where the popup's button is (`mark`).
    pop_from: SharedString,
    marks: Rc<RefCell<std::collections::HashMap<SharedString, Bounds<Pixels>>>>,
    picking: picker::Picking,
    /// The pen's colour as the picker has it: hue and saturation stay where the colour itself has none to tell.
    hsv: (f32, f32, f32),
    /// The same for another colour being picked, and whose.
    hsv2: (f32, f32, f32),
    hsv_of: picker::Target,
    /// The effect whose settings are open.
    fx_at: usize,
    renaming: Option<panel::Renaming>,
    drop_at: Option<panel::DropAt>,
    posing: pose::Posing,
    thumbs: panel::Thumbs,
    shots: library::Shots,
    dialog: Option<dialogs::Dialog>,
    dialog_focus: Option<crate::design::DialogFocus>,
    /// Only the canvas shows.
    alone: bool,
    ants: i32,
    crept: bool,
    ant_task: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl EventEmitter<StudioEvent> for StudioView {}
impl Focusable for StudioView { fn focus_handle(&self, _: &App) -> FocusHandle { self.focus.clone() } }

impl StudioView {
    pub fn new(path: PathBuf, title: impl Into<SharedString>, read_only: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let me = cx.weak_entity();
        let panes = [Side::Top, Side::Side, Side::Dock].map(|side| (side, cx.new(|_| Pane { studio: me.clone(), side }))).to_vec();
        let mut prefs = crate::settings::prefs().studio;
        prefs.kit.mend();
        let id = cx.entity_id().as_u64();
        let subs = vec![
            cx.on_release_in(window, move |me, window, _| { pen::leave(id); me.flush(); me.screen.drop_all(window); }),
            cx.on_app_quit(|me, _| { me.flush(); async {} }),
            cx.observe_window_activation(window, |me, window, cx| if window.is_window_active() { me.look_at_disk(cx); } else { (me.space, me.space_from, me.turning) = (false, None, None); me.spring = None; me.save_soon(0, cx); }),
        ];
        let mut me = StudioView {
            focus: cx.focus_handle(), path, title: title.into(), state: keep::State::Reading, pages: vec![Studio::new(Doc::new(1, 1))], at: 0, pdf: None, refs: vec![], ref_drag: None, pdf_busy: false, saver: keep::Saver::default(), read_only,
            composer: Composer::default(), baking: None, baked: None, screen: screen::Screen::default(), view: View::new(1., 1.), fitted: false, bounds: Bounds::default(), scale: 1., holes: Rc::default(), panes,
            tool: Tool::Brush, prefs, gesture: None, spring: None, pulls: Pulls::Whole, pointer: None, mods: Modifiers::default(), space: false, space_from: None, turning: None, fingers: vec![], fingers_from: None, last_end: None, mouse_p: 0.5, start: Instant::now(), pen_off: 0.,
            base: None, shut_base: None, whole: false, adjusting: None, before_pick: Tool::Brush, joins: Join::New, poured: None, shaped: None, anim: Default::default(), shelf: Default::default(), shelf3: Default::default(), samples: Default::default(), act_tab: 0,
            pop: None, slide: None, typing: None, pop_from: SharedString::default(), marks: Rc::default(), picking: Default::default(), hsv: (0., 0., 0.), hsv2: (0., 0., 0.), hsv_of: Default::default(), fx_at: 0, renaming: None, drop_at: None, posing: Default::default(), thumbs: Default::default(), shots: Default::default(), dialog: None, dialog_focus: None, alone: false, ants: 0, crept: false, ant_task: None, _subs: subs,
        };
        me.set_color(me.prefs.color, cx);
        me.read_tips(cx);
        me.read(cx);
        me
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) { window.focus(&self.focus, cx); }
    pub fn s(&self) -> &Studio { &self.pages[self.at] }
    pub fn sm(&mut self) -> &mut Studio { &mut self.pages[self.at] }
    fn ready(&self) -> bool { matches!(self.state, keep::State::Ready) }
    pub fn set_title(&mut self, t: impl Into<SharedString>, cx: &mut Context<Self>) { self.title = t.into(); cx.notify(); }
    pub fn set_read_only(&mut self, on: bool, cx: &mut Context<Self>) { self.read_only = on; self.show(cx); }

    pub fn set_whole(&mut self, on: bool, cx: &mut Context<Self>) { if self.whole != on { self.whole = on; self.show(cx); } }
    /// The canvas has changed.
    fn redraw(&mut self, cx: &mut Context<Self>) { cx.notify(); }
    /// So have the panes (a tool, a colour, a layer).
    fn show(&mut self, cx: &mut Context<Self>) {
        self.pose_follow();
        for (_, p) in &self.panes { p.update(cx, |_, cx| cx.notify()); }
        cx.notify();
    }
    /// The drawing changed: everything shows it and it will be saved.
    fn changed(&mut self, cx: &mut Context<Self>) { self.save_soon(1500, cx); self.show(cx); }
    /// Changes the drawing by `f` (nothing while it can only be looked at).
    fn edit<R: Default>(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Studio) -> R) -> R {
        if self.read_only || !self.ready() { return R::default() }
        let r = f(self.sm());
        self.changed(cx);
        r
    }
    fn toast(&self, tone: crate::design::ToastTone, s: impl Into<String>, cx: &mut Context<Self>) { cx.emit(StudioEvent::Toast(tone, s.into())); }
    fn refused(&self, no: No, cx: &mut Context<Self>) {
        let s = match no {
            No::Hidden => tr("The layer is hidden: show it to draw on it"),
            No::Locked => tr("The layer is locked"),
            No::NotPaint => tr("This kind of layer can't be drawn on"),
            No::Nothing => tr("There is nothing here"),
        };
        self.toast(crate::design::ToastTone::Info, s, cx);
    }

    // ------------------------------------------------------------ the kit

    /// The brush of tool `t` as it is set now.
    pub(crate) fn brush_of(&self, t: Tool) -> &Brush { let k = &self.prefs.kit; k.brush(k.picked[slot(t)].as_str()).unwrap_or(&k.brushes[0]) }
    fn brush_mut(&mut self, t: Tool) -> &mut Brush { let k = &mut self.prefs.kit; let id = k.picked[slot(t)].clone(); let i = k.brushes.iter().position(|b| b.id == id).unwrap_or(0); &mut k.brushes[i] }
    /// The tool whose brush the options are about.
    fn brush_tool(&self) -> Tool { match self.tool { Tool::Eraser | Tool::Blend => self.tool, _ => Tool::Brush } }
    pub fn set_tool(&mut self, t: Tool, cx: &mut Context<Self>) {
        // one draws beside the figures, not on them
        if matches!(t, Tool::Brush | Tool::Eraser | Tool::Blend | Tool::Bucket) && self.scene().is_some() && !self.read_only { self.draw_over(cx); }
        if self.tool != t && self.s().lifted.is_some() { self.edit(cx, |s| s.finish()); }
        if t == Tool::Picker && self.tool != Tool::Picker { self.before_pick = self.tool; }
        self.tool = t;
        (self.shaped, self.poured, self.adjusting) = (None, None, None);
        // what can be moved shows its handles right away
        if t == Tool::Move && !self.read_only && self.ready() && self.gesture.is_none() { let _ = self.take_up(); }
        self.show(cx);
    }
    /// Takes the selected pixels (or the layer's) into the hand.
    fn take_up(&mut self) -> Result<(), No> { if self.s().lifted.is_none() { self.pulls = Pulls::Whole; } self.sm().lift() }
    fn set_color(&mut self, c: [u8; 3], cx: &mut Context<Self>) {
        let (h, s, v) = picker::hsv(c);
        // grey has no hue of its own, black no saturation: the picker's stay where they were
        self.hsv = (if s < 0.004 || v < 0.004 { self.hsv.0 } else { h }, if v < 0.004 { self.hsv.1 } else { s }, v);
        self.prefs.color = c;
        self.show(cx);
    }
    /// The colour was drawn with: it is among the last ones.
    fn used_color(&mut self) {
        let c = self.prefs.color;
        if self.prefs.recent.first() == Some(&c) { return }
        self.prefs.recent.retain(|r| *r != c);
        self.prefs.recent.insert(0, c);
        self.prefs.recent.truncate(18);
    }
    /// Its options changed from outside (FoolMoon's Settings).
    pub fn set_prefs(&mut self, f: impl FnOnce(&mut StudioPrefs), cx: &mut Context<Self>) { f(&mut self.prefs); self.show(cx); }
    fn keep_prefs(&self) { let mut p = crate::settings::prefs(); if p.studio != self.prefs { p.studio = self.prefs.clone(); let _ = crate::settings::save(&p); } }

    // ------------------------------------------------------------ the page

    pub fn go_to_page(&mut self, i: usize, cx: &mut Context<Self>) {
        if i >= self.pages.len() || i == self.at { return }
        if let Some(p) = self.pages.get_mut(self.at) { p.finish(); }
        self.settle_scenes();
        self.at = i;
        self.fitted = false;
        self.page_shown(cx);
    }
    /// Another page is in front than before.
    fn page_shown(&mut self, cx: &mut Context<Self>) {
        self.at = self.at.min(self.pages.len() - 1);
        self.composer.clear();
        (self.baking, self.baked) = (None, None);
        self.screen.forget();
        self.last_end = None;
        (self.shaped, self.poured, self.adjusting) = (None, None, None);
        self.opened(cx);
        self.show(cx);
    }
    /// The title as a file may be called.
    fn file_name(&self) -> String { self.title.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '_' } else { c }).collect() }
    pub fn fit(&mut self, cx: &mut Context<Self>) { let (w, h) = (self.s().doc.w, self.s().doc.h); self.view.fit(w, h, 28. * self.scale); self.redraw(cx); }
    /// Zoom around the pane's middle (or the pointer).
    fn zoom_by(&mut self, by: f32, cx: &mut Context<Self>) { self.view.zoom_at(self.view.w / 2., self.view.h / 2., by); self.redraw(cx); }

    /// The canvas pane was laid out: its size, what it shows.
    fn lay_out(&mut self, b: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.scale = window.scale_factor();
        // tiles are shown pixel for pixel: from a whole device pixel on
        let snap = |v: Pixels| px((f32::from(v) * self.scale).round() / self.scale);
        self.bounds = Bounds::new(point(snap(b.origin.x), snap(b.origin.y)), b.size);
        (self.view.w, self.view.h) = ((f32::from(b.size.width) * self.scale).round(), (f32::from(b.size.height) * self.scale).round());
        if !self.ready() || self.view.w < 2. { return }
        if !self.fitted { self.fitted = true; let (w, h) = (self.s().doc.w, self.s().doc.h); self.view.fit(w, h, 28. * self.scale); }
        self.frame(cx);
        self.draw_scenes(cx);
        let look = look();
        let doc = self.shown_doc(cx);
        let mut fresh = false;
        if let Some(c) = self.baked.take() { (self.composer, fresh) = (c, true); }
        // never waited for: what shows stays until the slow one is there
        if self.baking.is_none() && self.composer.slow(&doc) { self.bake(doc.clone(), cx); }
        let StudioView { pages, at, composer, screen, view, ants, baking, .. } = self;
        let s = &pages[*at];
        let damage = if baking.is_some() { moon_draw::doc::Damage::None } else { composer.update(&doc) };
        let damage = if fresh { moon_draw::doc::Damage::All } else { damage };
        screen.refresh(composer, view, &look, &damage, s.selection.as_ref().map(|m| (m, *ants)), std::mem::take(&mut self.crept));
        self.creep(cx);
    }
    /// Makes the picture of `doc` aside.
    fn bake(&mut self, doc: Doc, cx: &mut Context<Self>) {
        let mut c = self.composer.clone();
        let (level, rect) = (self.view.level(), moon_draw::geom::Rect::sized(0, 0, self.view.w as i32, self.view.h as i32));
        let keys = self.view.keys(&rect, &doc.rect());
        self.baking = Some(cx.spawn(async move |me, cx| {
            let c = cx.background_executor().spawn(async move { c.update(&doc); c.ready(level, keys); c }).await;
            let _ = me.update(cx, |me, cx| { (me.baking, me.baked) = (None, Some(c)); cx.notify(); });
        }));
    }
    /// The selection's dashes creep while there is one.
    fn creep(&mut self, cx: &mut Context<Self>) {
        if self.s().selection.is_none() { self.ant_task = None; return }
        if self.ant_task.is_some() { return }
        self.ant_task = Some(cx.spawn(async move |me, cx| {
            cx.background_executor().timer(Duration::from_millis(110)).await;
            let _ = me.update(cx, |me, cx| { me.ant_task = None; me.ants = (me.ants + 1) % 8; me.crept = true; cx.notify(); });
        }));
    }
    fn paint(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.screen.paint(self.bounds.origin, self.scale, window);
        self.watch_pen(window, cx);
        self.follow_drag(window, cx);
        if !self.paint_play(window) { overlay::paint(self, window, cx); }
        if self.gesture.as_ref().is_some_and(|g| g.runs()) { window.request_animation_frame(); }
    }
    /// A window point in the canvas pane's device pixels.
    fn local(&self, p: Point<Pixels>) -> (f32, f32) { (f32::from(p.x - self.bounds.origin.x) * self.scale, f32::from(p.y - self.bounds.origin.y) * self.scale) }
    /// A canvas point in the window.
    fn window_point(&self, p: (f32, f32)) -> Point<Pixels> { let q = self.view.to_screen(p.0, p.1); self.bounds.origin + point(px(q.0 / self.scale), px(q.1 / self.scale)) }
    /// Marks an element that lies over the canvas, for the pen.
    fn hole(&self) -> impl IntoElement + use<> { let h = self.holes.clone(); canvas(move |b, _, _| h.borrow_mut().push(b), |_, _, _, _| {}).absolute().inset_0() }
    fn add_layer(&mut self, kind: Kind, name: String, cx: &mut Context<Self>, f: impl FnOnce(&mut Layer)) -> Id {
        let mut l = Layer::new(name, kind);
        f(&mut l);
        self.edit(cx, |s| s.add(l))
    }
    /// "Layer 3": a number no other has.
    fn next_name(&self, base: &str) -> String {
        let names: Vec<String> = self.s().doc.rows(true).iter().map(|(l, _)| l.name.clone()).collect();
        (1..).map(|i| format!("{base} {i}")).find(|n| !names.contains(n)).unwrap_or_default()
    }
}

fn slot(t: Tool) -> usize { match t { Tool::Eraser => 1, Tool::Blend => 2, _ => 0 } }
fn look() -> Look {
    let desk: Rgba = if crate::theme::dark() { rgb(0x1b1b1f) } else { rgb(0xd9dade) };
    let c = |v: f32| (v * 255.).round() as u8;
    Look { desk: [c(desk.r), c(desk.g), c(desk.b)], ..Look::default() }
}

impl Render for StudioView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.holes.borrow_mut().clear();
        self.mods = window.modifiers();
        let (a, b) = (cx.entity(), cx.entity());
        let surface = canvas(move |b, window, cx| a.update(cx, |me, cx| me.lay_out(b, window, cx)), move |_, _, window, cx| b.update(cx, |me, cx| me.paint(window, cx))).absolute().size_full();
        let panes: Vec<(Side, AnyView)> = self.panes.iter().map(|(s, p)| (*s, p.clone().into())).collect();
        let pane = |side: Side, style: StyleRefinement| panes.iter().find(|p| p.0 == side).map(|(_, p)| p.clone().cached(style));
        let bare = self.alone || !self.ready();
        let cursor = hand::cursor(self);
        let refs = refs::render(self, window, cx);
        let hud = overlay::hud(self, cx);
        let lower = self.lower(cx);
        let strip = (self.anim.open && self.ready() && !self.alone).then(|| self.strip(window, cx).into_any_element());
        let full = StyleRefinement::default().size_full();
        // what floats says where it is by itself, outside its kept picture
        let side = (!bare && !self.read_only).then(|| self.side_place().children(pane(Side::Side, full.clone())));
        let dock = (!bare && self.docked()).then(|| self.dock_place().children(pane(Side::Dock, full)));
        let popups = room::popups(self, window, cx);
        div().id("studio").key_context("Studio").track_focus(&self.focus).occlude().relative().size_full().flex().flex_col().overflow_hidden()
            .bg(crate::design::color::background()).font_family(crate::theme::ui_family()).text_size(px(13.)).text_color(crate::design::color::foreground())
            .map(|d| keys::listeners(d, cx))
            .when(!self.alone, |d| d.children(pane(Side::Top, StyleRefinement::default().flex_none().w_full().h(px(room::TOP_H)))))
            .child(div().id("studio-canvas").relative().flex_1().min_h_0().w_full().overflow_hidden().cursor(cursor)
                .map(|d| hand::listeners(d, cx))
                .child(surface)
                .children(refs)
                .children(hud)
                .children(side).children(dock).children(self.bubble())
                .children(self.pose_loading())
                .when(self.ready(), |d| d.child(room::footer(self, cx)))
                .children(lower)
                .children(keep::status(self)))
            .children(strip)
            .children(popups)
            .children(dialogs::render(self, window, cx))
    }
}
