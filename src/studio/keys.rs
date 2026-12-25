//! The studio's keys, and everything a key or a menu can ask for.

use super::*;
use crate::design::ToastTone;
use moon_draw::geom::Rect;
use moon_draw::tile::Pixels;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Do {
    Undo, Redo, SelectAll, SelectNone, Invert, Grow, Shrink, Feather, Cut, Copy, CopyAll, Paste, Duplicate, Delete, Merge, Stamp, Group, Ungroup, NewLayer, Transform, Mask, Fill, FillBack,
    ZoomIn, ZoomOut, Fit, Real, Flip, Straight, Escape, Enter, Alone, Save, Up, Down, Left, Right, UpFar, DownFar, LeftFar, RightFar, LayerUp, LayerDown, NextPage, PrevPage, NewPage, DeletePage,
    Trace, Reference, Picture, Pdf, Doll, Model, CanvasSize, PictureSize, Crop, TurnLeft, TurnRight, MirrorCanvas, ExportPng, ExportJpg, ExportPdf, ExportOra, ExportGif, ExportApng, ExportMp4, ExportFrames,
}

#[derive(Clone, PartialEq, Action)]
#[action(namespace = studio, no_json)]
pub struct Key(pub Do);

pub fn bind_keys(cx: &mut App) {
    // a text field, a menu and a dialog keep theirs
    let c = Some("Studio && !TextField && !Menu && !Dialog");
    let keys: &[(&str, Do)] = &[
        ("cmd-z", Do::Undo), ("cmd-shift-z", Do::Redo), ("cmd-y", Do::Redo), ("cmd-a", Do::SelectAll), ("cmd-d", Do::SelectNone), ("cmd-shift-i", Do::Invert), ("cmd-x", Do::Cut), ("cmd-c", Do::Copy), ("cmd-shift-c", Do::CopyAll), ("cmd-v", Do::Paste),
        ("cmd-j", Do::Duplicate), ("delete", Do::Delete), ("backspace", Do::Delete), ("cmd-e", Do::Merge), ("cmd-shift-e", Do::Stamp), ("cmd-g", Do::Group), ("cmd-shift-g", Do::Ungroup), ("cmd-shift-n", Do::NewLayer), ("cmd-t", Do::Transform),
        ("alt-backspace", Do::Fill), ("cmd-backspace", Do::FillBack), ("cmd-=", Do::ZoomIn), ("cmd-+", Do::ZoomIn), ("cmd--", Do::ZoomOut), ("cmd-0", Do::Fit), ("cmd-1", Do::Real), ("escape", Do::Escape), ("enter", Do::Enter), ("tab", Do::Alone), ("cmd-s", Do::Save),
        ("up", Do::Up), ("down", Do::Down), ("left", Do::Left), ("right", Do::Right), ("shift-up", Do::UpFar), ("shift-down", Do::DownFar), ("shift-left", Do::LeftFar), ("shift-right", Do::RightFar),
        ("alt-up", Do::LayerUp), ("alt-down", Do::LayerDown), ("pageup", Do::PrevPage), ("pagedown", Do::NextPage),
    ];
    cx.bind_keys(keys.iter().map(|(k, d)| KeyBinding::new(k, Key(*d), c)));
}

pub fn listeners(d: Stateful<Div>, cx: &mut Context<StudioView>) -> Stateful<Div> {
    d.on_action(cx.listener(|me, k: &Key, window, cx| me.run(k.0, window, cx)))
        .on_modifiers_changed(cx.listener(|me, ev: &ModifiersChangedEvent, _, cx| { me.mods = ev.modifiers; cx.notify(); }))
        // letters by what they write, on whatever keyboard; those with ctrl are bound above
        .on_key_down(cx.listener(|me, ev: &KeyDownEvent, window, cx| {
            let k = &ev.keystroke;
            if window.context_stack().iter().any(|c| c.contains("TextField") || c.contains("Menu") || c.contains("Dialog")) { return }
            if k.key == "space" { if !me.space { me.space = true; me.space_from = Some(Instant::now()); cx.notify(); } cx.stop_propagation(); return }
            let c = k.key_char.as_deref().unwrap_or(&k.key).to_lowercase();
            let m = k.modifiers;
            // a key held on is the same press
            if ev.is_held && !matches!(c.as_str(), "[" | "]" | "{" | "}" | "," | ".") { if me.spring.is_some() { cx.stop_propagation(); } return }
            // AltGr writes [ and ] on many keyboards
            if (m.control || m.platform || m.alt) && !matches!(c.as_str(), "[" | "]" | "{" | "}") { return }
            if c == "r" { me.turning = Some(false); cx.notify(); cx.stop_propagation(); return }
            let before = me.tool;
            if me.letter(&c, window, cx) {
                if me.tool != before { me.spring = Some(Spring { key: k.key.clone(), before, used: false, over: false, from: Instant::now() }); }
                cx.stop_propagation();
            }
        }))
        .on_key_up(cx.listener(|me, ev: &KeyUpEvent, window, cx| {
            if ev.keystroke.key == "space" {
                me.space = false;
                // a short press by itself plays the animation
                if me.space_from.take().is_some_and(|t| t.elapsed() < Duration::from_millis(260)) && me.anim.open && me.gesture.is_none() { me.play(cx); }
                cx.notify();
            }
            if ev.keystroke.key == "r" && let Some(used) = me.turning.take() { if !used { me.run(Do::Straight, window, cx); } cx.notify(); }
            if me.spring.as_ref().is_some_and(|s| s.key == ev.keystroke.key) { me.spring_back(cx); }
        }))
}

impl StudioView {
    /// The key of a held tool was let go of: what the hand is doing is still ended with it.
    pub(super) fn spring_back(&mut self, cx: &mut Context<Self>) {
        let Some(s) = &mut self.spring else { return };
        if s.used && self.gesture.is_some() { s.over = true; return }
        let Some(s) = self.spring.take() else { return };
        // used, or held as long as one holds a key to use it: only while it was held
        if (s.used || s.from.elapsed() > Duration::from_millis(300)) && s.before != Tool::Pose && self.s().lifted.is_none() { self.set_tool(s.before, cx); }
    }
    fn letter(&mut self, c: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let t = self.brush_tool();
        match c {
            "b" => self.set_tool(Tool::Brush, cx), "e" => self.set_tool(Tool::Eraser, cx), "n" => self.set_tool(Tool::Blend, cx), "g" => self.set_tool(Tool::Bucket, cx), 
            "c" => self.toggle(Base::Colour, cx), "k" => self.toggle(Base::Layers, cx), "q" => self.toggle(Base::Library, cx),
            "v" => self.set_tool(Tool::Move, cx), "i" | "ı" => self.set_tool(Tool::Picker, cx), "h" => self.set_tool(Tool::Hand, cx),
            // the kind used last; pressed again the next one
            "m" => { self.prefs.marquee = match (self.tool == Tool::Select, self.prefs.marquee) { (_, Marquee::Wand) | (true, Marquee::Lasso) => Marquee::Rect, (true, Marquee::Rect) => Marquee::Ellipse, (true, Marquee::Ellipse) => Marquee::Lasso, (false, m) => m }; self.set_tool(Tool::Select, cx) }
            "l" => { self.prefs.marquee = Marquee::Lasso; self.set_tool(Tool::Select, cx) }
            "w" => { self.prefs.marquee = Marquee::Wand; self.set_tool(Tool::Select, cx) }
            "p" => self.pose_tool(cx),
            "f" if self.tool == Tool::Pose => self.pose_frame(cx),
            "x" => self.swap_colours(cx),
            "d" => { self.prefs.back = [255; 3]; self.set_color([24, 24, 32], cx) }
            "y" => self.run(Do::Flip, window, cx),
            "," if self.anim.open => if self.at > 0 { self.turn_to(self.at - 1, cx) }, "." if self.anim.open => self.turn_to(self.at + 1, cx),
            "[" | "," => self.step_size(false, cx), "]" | "." => self.step_size(true, cx),
            "{" | "}" => { let b = self.brush_mut(t); b.hardness = (b.hardness + if c == "}" { 0.1 } else { -0.1 }).clamp(0., 1.); self.show(cx) }
            _ => match c.parse::<u8>() { Ok(n) => { self.brush_mut(t).opacity = if n == 0 { 1. } else { n as f32 / 10. }; self.show(cx) } Err(_) => return false },
        }
        true
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) { if self.gesture.is_some() { self.abandon(cx); return } (self.shaped, self.poured) = (None, None); if self.frame_back(cx) { return } self.edit(cx, |s| s.undo()); if self.adjusting.is_some_and(|(id, i)| self.s().doc.get(id).is_none_or(|l| l.effects.len() <= i)) { self.adjusting = None; self.show(cx); } }
    pub fn redo(&mut self, cx: &mut Context<Self>) { self.edit(cx, |s| s.redo()); }

    pub fn run(&mut self, d: Do, window: &mut Window, cx: &mut Context<Self>) {
        if d != Do::Escape { self.pop = None; }
        if !self.ready() { if d == Do::Escape { cx.emit(StudioEvent::Close); } return }
        // nothing else while the hand is at work
        if self.gesture.is_some() && !matches!(d, Do::Escape | Do::Undo) { return }
        if self.tool == Tool::Pose && self.scene().is_some() && self.pose_run(d, cx) { self.show(cx); return }
        let id = self.s().active;
        let (w, h) = (self.s().doc.w, self.s().doc.h);
        match d {
            Do::Undo => self.undo(cx), Do::Redo => self.redo(cx),
            Do::SelectAll => self.edit(cx, |s| s.select_all()), Do::SelectNone => self.edit(cx, |s| s.select_none()), Do::Invert => self.edit(cx, |s| s.select_invert()),
            Do::Grow => self.edit(cx, |s| s.reshape(4., 0.)), Do::Shrink => self.edit(cx, |s| s.reshape(-4., 0.)), Do::Feather => self.edit(cx, |s| s.reshape(0., 6.)),
            Do::Copy | Do::Cut => { if self.copy(cx) && d == Do::Cut { let r = self.edit(cx, |s| Some(s.clear())); if let Some(Err(no)) = r { self.refused(no, cx); } } }
            Do::CopyAll => {
                self.settle_scenes();
                let r = self.s().doc.rect(); let px = moon_draw::compose::region(&self.s().doc, &r, moon_draw::compose::Opts { paper: true, drafts: false }); put_picture(r.w(), r.h(), &px, cx); self.toast(ToastTone::Success, tr("Picture copied"), cx); }
            Do::Paste => self.paste(cx),
            Do::Duplicate => if self.s().selection.is_some() { let n = self.next_name(tr("Layer")); self.edit(cx, |s| { let px = picked_up(s); if px.tiles.is_empty() { return } let mut l = Layer::new(n, Kind::Paint); l.pixels = px; s.selection = None; s.add(l); }) }
                else { let n = self.s().doc.get(id).map(|l| l.name.clone()).unwrap_or_default(); let n = self.next_name(&n); self.edit(cx, |s| s.duplicate(id, n)); },
            Do::Delete => { let r = self.edit(cx, |s| { if s.lifted.is_some() { s.cancel(); } Some(s.clear()) }); if let Some(Err(no)) = r { self.refused(no, cx); } }
            Do::Merge => { if !self.edit(cx, |s| s.merge_down(id)) { self.toast(ToastTone::Info, tr("There is no layer under it to merge with"), cx); } }
            Do::Stamp => { let n = self.next_name(tr("Merged")); self.edit(cx, |s| s.stamp_all(n)); }
            Do::Group => { let n = self.next_name(tr("Group@@name")); self.edit(cx, |s| s.group(id, n)); }
            Do::Ungroup => { self.edit(cx, |s| s.ungroup(id)); }
            Do::NewLayer => self.new_layer(cx),
            Do::Transform => { if self.read_only { return } self.spring = None; if let Err(no) = self.take_up() { self.refused(no, cx); return } self.set_tool(Tool::Move, cx) }
            Do::Mask => { self.edit(cx, |s| { if s.add_mask(id) { s.selection = None; } }); }
            Do::Fill | Do::FillBack => { let c = if d == Do::Fill { self.prefs.color } else { self.prefs.back }; let r = self.edit(cx, |s| { s.color = c; Some(s.fill()) }); if let Some(Err(no)) = r { self.refused(no, cx); } }
            Do::ZoomIn => self.zoom_by(1.25, cx), Do::ZoomOut => self.zoom_by(0.8, cx), Do::Fit => self.fit(cx), Do::Real => { let z = 1. / self.view.zoom; self.zoom_by(z, cx) }
            Do::Flip => { self.view.flip_at(self.view.w / 2., self.view.h / 2.); self.show(cx) }
            Do::Straight => { let a = -self.view.angle; self.view.turn_at(self.view.w / 2., self.view.h / 2., a); self.redraw(cx) }
            Do::Escape => {
                if self.pop.take().is_some() || self.dialog.take().is_some() || self.base.take().is_some() { self.show(cx); return }
                if self.abandon(cx) { return }
                if self.anim.playing() { self.play(cx); return }
                if self.adjusting.is_some() { self.adjust_drop(cx); return }
                if self.s().lifted.is_some() { self.edit(cx, |s| s.cancel()); self.tool = Tool::Brush; self.show(cx); return }
                if self.s().selection.is_some() { self.edit(cx, |s| s.select_none()); return }
                if self.s().on_mask { self.sm().on_mask = false; self.show(cx); return }
                // never out of the drawing: a hand rests on this key
                if self.alone { self.alone = false; self.show(cx); }
            }
            Do::Enter => if self.adjusting.take().is_some() || self.poured.take().is_some() || self.shaped.take().is_some() { self.show(cx) } else if self.s().lifted.is_some() { self.edit(cx, |s| s.finish()); self.tool = Tool::Brush; self.show(cx) },
            Do::Alone => { self.alone = !self.alone; self.fitted = false; self.show(cx) }
            Do::Save => { self.save_soon(0, cx); if !self.unsaved() { self.toast(ToastTone::Success, tr("Saved (drawings save themselves)"), cx); } }
            Do::Up => self.nudge(0., -1., cx), Do::Down => self.nudge(0., 1., cx), Do::Left => self.nudge(-1., 0., cx), Do::Right => self.nudge(1., 0., cx),
            Do::UpFar => self.nudge(0., -10., cx), Do::DownFar => self.nudge(0., 10., cx), Do::LeftFar => self.nudge(-10., 0., cx), Do::RightFar => self.nudge(10., 0., cx),
            Do::LayerUp | Do::LayerDown => { let rows = self.s().doc.rows(false); if let Some(i) = rows.iter().position(|r| r.0.id == id) { let to = if d == Do::LayerUp { i.checked_sub(1) } else { Some(i + 1) }; if let Some((l, _)) = to.and_then(|i| rows.get(i)) { self.choose_layer(l.id, cx); } } }
            Do::NextPage => self.turn_to(self.at + 1, cx), Do::PrevPage => if self.at > 0 { self.turn_to(self.at - 1, cx) },
            Do::NewPage => self.new_frame(cx),
            Do::DeletePage => { self.fitted = self.anim.open; self.drop_frame(cx) }
            Do::Crop => { let r = self.s().selection.as_ref().map(|m| m.bounds()).unwrap_or(Rect::EMPTY).and(&self.s().doc.rect()); if self.edit(cx, |s| s.crop(r)) { self.fitted = false; } }
            Do::TurnLeft => { self.edit(cx, |s| s.turn(false)); self.fitted = false; } Do::TurnRight => { self.edit(cx, |s| s.turn(true)); self.fitted = false; } Do::MirrorCanvas => { self.edit(cx, |s| s.mirror_all(false)); }
            Do::CanvasSize => self.dialog = Some(dialogs::Dialog::size(false, w, h, self.s().doc.dpi, window, cx)), Do::PictureSize => self.dialog = Some(dialogs::Dialog::size(true, w, h, self.s().doc.dpi, window, cx)),
            Do::Trace | Do::Reference | Do::Picture => self.ask_picture(d, window, cx), Do::Pdf => self.ask_pdf(window, cx),
            Do::Doll => self.new_doll(moon_draw::three::doll::Build::man(), cx), Do::Model => self.ask_model(false, window, cx),
            Do::ExportPng | Do::ExportJpg | Do::ExportPdf | Do::ExportOra => self.export(d, window, cx),
            Do::ExportGif | Do::ExportApng | Do::ExportMp4 | Do::ExportFrames => self.export_film(d, window, cx),
        }
        self.show(cx);
    }
    /// What a key does while a figure is posed; false: as ever.
    fn pose_run(&mut self, d: Do, cx: &mut Context<Self>) -> bool {
        let some = self.posing.figure.is_some();
        let step = |me: &mut Self, x: f32, y: f32, cx: &mut Context<Self>| me.scene_pull(false, cx, |s| s.camera.orbit(x, y));
        match d {
            Do::Escape => { if self.pop.is_some() || self.base.is_some() || self.dialog.is_some() || self.gesture.is_some() { return false } return self.pose_let_go() }
            Do::Delete if some => self.pose_remove(cx), Do::Copy if some => self.pose_copy(cx), Do::Paste if some && self.posing.copied.is_some() => self.pose_paste(cx), Do::Duplicate if some => self.pose_twin(cx),
            Do::Left => step(self, 5., 0., cx), Do::Right => step(self, -5., 0., cx), Do::Up => step(self, 0., 5., cx), Do::Down => step(self, 0., -5., cx),
            Do::LeftFar => step(self, 45., 0., cx), Do::RightFar => step(self, -45., 0., cx), Do::UpFar => step(self, 0., 15., cx), Do::DownFar => step(self, 0., -15., cx),
            _ => return false,
        }
        true
    }
    /// The arrows move what is lifted, or the selected pixels, or the page.
    fn nudge(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        if self.tool == Tool::Move || self.s().lifted.is_some() { self.carry_by(moon_draw::geom::Affine::shift(x, y), cx); } else { let k = 40. * self.scale; self.view.pan(-x.signum() * k * (x != 0.) as i32 as f32, -y.signum() * k * (y != 0.) as i32 as f32); self.redraw(cx); }
    }

    // ------------------------------------------------------------ the clipboard

    /// The selected pixels of the layer (all of it without a selection), to paste here or anywhere.
    fn copy(&mut self, cx: &mut Context<Self>) -> bool {
        let px = picked_up(self.s());
        let r = px.bounds();
        if r.is_empty() { self.refused(No::Nothing, cx); return false }
        put_picture(r.w(), r.h(), &px.read(&r), cx);
        COPIED.with(|c| *c.borrow_mut() = Some((px, r, cx.read_from_clipboard().and_then(|i| picture_in(&i)).map(|b| b.len()).unwrap_or(0))));
        true
    }
    fn paste(&mut self, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else { return };
        let files: Vec<PathBuf> = item.entries().iter().flat_map(|e| match e { ClipboardEntry::ExternalPaths(p) => p.paths().to_vec(), _ => vec![] }).collect();
        if !files.is_empty() { self.take_files(files, cx); return }
        let Some(png) = picture_in(&item) else { return };
        let name = self.next_name(tr("Layer"));
        // what was copied here goes back where it was
        let own = COPIED.with(|c| c.borrow().as_ref().filter(|(_, _, n)| *n == png.len()).map(|(p, r, _)| (p.clone(), *r)));
        if let Some((px, r)) = own && !r.and(&self.s().doc.rect()).is_empty() { self.add_layer(Kind::Paint, name, cx, |l| l.pixels = px); return }
        self.take_picture(png, name, refs::Use::Pixels, cx);
    }
}
thread_local! { static COPIED: RefCell<Option<(Pixels, Rect, usize)>> = const { RefCell::new(None) }; }

/// The active layer's pixels inside the selection.
pub(super) fn picked_up(s: &Studio) -> Pixels {
    let Some(l) = s.layer() else { return Pixels::default() };
    let px = if l.kind.paintable() && !l.has_effects() { l.pixels.clone() } else { moon_draw::compose::alone(&s.doc, l) };
    match &s.selection { Some(m) => moon_draw::studio::within(px, m), None => px }
}
fn picture_in(i: &ClipboardItem) -> Option<Vec<u8>> { i.entries().iter().find_map(|e| if let ClipboardEntry::Image(i) = e { Some(i.bytes.clone()) } else { None }) }
fn put_picture(w: i32, h: i32, px: &[[u8; 4]], cx: &mut App) { if let Ok(b) = ora::png_of(w as u32, h as u32, px) { cx.write_to_clipboard(ClipboardItem::new_image(&Image::from_bytes(ImageFormat::Png, b))); } }
