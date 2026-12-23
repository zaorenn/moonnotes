//! The command palette (⌘/ or ⇧⌘P), after Excalidraw
//! `components/CommandPalette/CommandPalette.tsx` @ 3a317b5: a field over
//! every command the board has, grouped (Apply, Export, Editor, Tools, Elements, in
//! upstream's category order, each in upstream's order), the shortcut at the
//! end of its row; the last command run on top under Recently used while the field
//! is empty (`lastUsedPaletteItem`, kept while the app runs).
//!
//! - Typing filters: the label (and, in Chinese and the other languages, its
//!   English label, as the app's other searches match both) and upstream's
//!   keywords, through core's `fuzzy` (the `fuzzy` package's rule: the
//!   letters in order, runs score more, best first).
//! - ↑ ↓ move (around the ends, through the recent one as upstream's),
//!   ↩ runs it, Esc or a click outside closes; the pointer moving onto a row
//!   makes it the current one. A command that can't run now isn't listed
//!   (upstream's `predicate`); the recent one shows dimmed then.
//! - The palette is a `design::Dialog` over the board (`Dialog::keys`: the
//!   keys are its, Tab stays in, and go back to the board when it closes),
//!   the field marked autofocus, the rows `MenuItem`s with a `KbdGroup`.
//!
//! The library: Library (the sidebar) and Add to library (ours: upstream has it in the
//! right-click menu only), and, while searching, the named library items
//! (`libraryCommands`, inserted at the view's center).
//!
//! Differs: no export dialog, save / open, text to diagram (AI),
//! minimap, nor tools we don't have;
//! no icons on the rows; in view mode only what view mode runs is listed
//! (upstream lists what isn't marked `viewMode: false`).

use super::*;
use crate::board::action::{BoardAction, Layer, Tool};
use crate::board::align::{Axis, Position};
use crate::board::actions::{align_actions_predicate, can_group, can_toggle_element_lock, can_toggle_wrap, can_ungroup, can_unlock_all_elements, can_wrap_selection_in_frame, should_lock, wrap_selection_removes_frame};
use crate::board::element_link::can_create_link_from_elements;
use crate::board::hyperlink::{can_edit_link, get_context_menu_label};
use crate::board::utils::{has_background, has_stroke_color};
use crate::design::{Dialog, Field, KbdGroup, MenuItem, MenuLabel};
use crate::input::{TextField, TextFieldEvent};
use crate::settings::tr;
use fdl_core::board::fuzzy::{filter, haystack, palette_query};

/// `DEFAULT_CATEGORIES` and `getCategoryOrder`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Cat { App = 1, Export = 2, Editor = 3, Tools = 4, Elements = 5, Library = 10 }

fn cat_title(c: Cat) -> &'static str {
    match c { Cat::App => tr("App"), Cat::Export => tr("Export"), Cat::Editor => tr("Editor"), Cat::Tools => tr("Tools"), Cat::Elements => tr("Elements"), Cat::Library => tr("Library") }
}

/// What a command does (`perform`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Do { Act(BoardAction), Tool(Tool), Pop(Pop), Search, ShapeSwitch, Font(bool), LibraryItem(String), Mermaid }

#[derive(Clone)]
pub(crate) struct Cmd { pub(crate) label: SharedString, hay: String, cat: Cat, shortcut: Option<String>, run: Do, available: bool }

thread_local! {
    /// `lastUsedPaletteItem`, by label (as upstream finds it again).
    static LAST: std::cell::RefCell<Option<SharedString>> = const { std::cell::RefCell::new(None) };
}

pub struct Palette {
    field: Entity<TextField>,
    _sub: Subscription,
    cmds: Vec<Cmd>,
    /// `currentCommand`, by label.
    pub(crate) current: Option<SharedString>,
    scroll: ScrollHandle,
}

/// One row of the list as drawn: a category's title, or a command (`true`: under Recently used).
enum Row { Title(&'static str), Cmd(usize, bool) }

/// Every command, upstream's order (`commandsFromActions`, then `additionalCommands`), with
/// whether it can run now (`isCommandAvailable`).
fn commands(me: &BoardView) -> Vec<Cmd> {
    let (els, a) = (me.elements(), me.app_state());
    let sel = me.selected_elements();
    let any = !sel.is_empty();
    let mac = cfg!(target_os = "macos");
    let mut v: Vec<Cmd> = vec![];
    let mut add = |cat: Cat, key: &'static str, k: Option<&str>, keywords: &[&str], run: Do, available: bool| {
        let label = tr(key);
        let mut words: Vec<&str> = keywords.to_vec();
        let en_l = crate::l10n::bare(key).to_lowercase();
        if label.to_lowercase() != en_l { words.insert(0, &en_l); }
        v.push(Cmd { label: label.into(), hay: haystack(label, &words), cat, shortcut: k.map(shortcut), run, available });
    };
    use BoardAction as B;
    let act = Do::Act;
    // elementsCommands (no predicate of its own: something selected)
    add(Cat::Elements, "Group selection", Some("CtrlOrCmd+G"), &[], act(B::Group), can_group(els, a));
    add(Cat::Elements, "Ungroup selection", Some("CtrlOrCmd+Shift+G"), &[], act(B::Ungroup), can_ungroup(a));
    add(Cat::Elements, "Cut", Some("CtrlOrCmd+X"), &[], act(B::Cut), any);
    add(Cat::Elements, "Copy", Some("CtrlOrCmd+C"), &[], act(B::Copy), any);
    add(Cat::Elements, "Delete", Some("Delete"), &[], act(B::Delete), any);
    let frame_label = if wrap_selection_removes_frame(els, a) { "Remove frame" } else { "Wrap selection in frame" };
    add(Cat::Elements, frame_label, None, &[], act(B::FrameFromSelection), can_wrap_selection_in_frame(els, a));
    add(Cat::Elements, "Wrap or unwrap selection", Some("W"), &[], act(B::ToggleWrap), can_toggle_wrap(els, a));
    add(Cat::Elements, "Copy styles", Some("CtrlOrCmd+Alt+C"), &[], act(B::CopyStyles), any);
    add(Cat::Elements, "Paste styles", Some("CtrlOrCmd+Alt+V"), &[], act(B::PasteStyles), any);
    add(Cat::Elements, "Bring to front", Some(if mac { "CtrlOrCmd+Alt+]" } else { "CtrlOrCmd+Shift+]" }), &[], act(B::Layer(Layer::Front)), any);
    add(Cat::Elements, "Bring forward", Some("CtrlOrCmd+]"), &[], act(B::Layer(Layer::Forward)), any);
    add(Cat::Elements, "Send backward", Some("CtrlOrCmd+["), &[], act(B::Layer(Layer::Backward)), any);
    add(Cat::Elements, "Send to back", Some(if mac { "CtrlOrCmd+Alt+[" } else { "CtrlOrCmd+Shift+[" }), &[], act(B::Layer(Layer::Back)), any);
    let align = align_actions_predicate(els, a);
    add(Cat::Elements, "Align top", Some("CtrlOrCmd+Shift+Up"), &[], act(B::Align(Axis::Y, Position::Start)), align);
    add(Cat::Elements, "Align bottom", Some("CtrlOrCmd+Shift+Down"), &[], act(B::Align(Axis::Y, Position::End)), align);
    add(Cat::Elements, "Align left", Some("CtrlOrCmd+Shift+Left"), &[], act(B::Align(Axis::X, Position::Start)), align);
    add(Cat::Elements, "Align right", Some("CtrlOrCmd+Shift+Right"), &[], act(B::Align(Axis::X, Position::End)), align);
    add(Cat::Elements, "Center vertically", None, &[], act(B::Align(Axis::Y, Position::Center)), align);
    add(Cat::Elements, "Center horizontally", None, &[], act(B::Align(Axis::X, Position::Center)), align);
    add(Cat::Elements, "Duplicate", Some("CtrlOrCmd+D"), &[], act(B::Duplicate), any);
    add(Cat::Elements, "Flip horizontal", Some("Shift+H"), &[], act(B::FlipHorizontal), any);
    add(Cat::Elements, "Flip vertical", Some("Shift+V"), &[], act(B::FlipVertical), any);
    add(Cat::Elements, "Zoom to selection", Some("Shift+3"), &[], act(B::ZoomToFitSelection), any);
    add(Cat::Elements, "Zoom to fit in viewport", Some("Shift+2"), &[], act(B::ZoomToSelection), any);
    let text = sel.iter().any(|e| e.is_text() || e.bound_text_id().is_some()) || a.editing_text_element.is_some();
    add(Cat::Elements, "Increase font size", Some("CtrlOrCmd+Shift+>"), &[], Do::Font(true), text);
    add(Cat::Elements, "Decrease font size", Some("CtrlOrCmd+Shift+<"), &[], Do::Font(false), text);
    let line = sel.len() == 1 && sel[0].is_linear() && !sel[0].is_elbow_arrow() && !a.selected_linear_element.as_ref().is_some_and(|l| l.is_editing);
    add(Cat::Elements, if sel.first().is_some_and(|e| e.is_arrow()) { "Edit arrow" } else { "Edit line" }, Some("CtrlOrCmd+Enter"), &[], act(B::ToggleLinearEditor), line);
    add(Cat::Elements, "Crop image", None, &[], act(B::ToggleCrop), a.cropping_element_id.is_none() && sel.len() == 1 && sel[0].is_image());
    let polygon = crate::board::actions::can_toggle_polygon(els, a);
    let broken = sel.iter().all(|e| e.is_line_polygon());
    add(Cat::Elements, if broken { "Break polygon" } else { "Convert to polygon" }, None, &[], act(B::TogglePolygon), polygon);
    use crate::board::hyperlink::LinkLabel;
    let link = match get_context_menu_label(&sel) { LinkLabel::Create => "Add link", LinkLabel::Edit => "Edit link", LinkLabel::EditEmbed => "Edit embeddable link" };
    add(Cat::Elements, link, Some("CtrlOrCmd+K"), &[], act(B::Link), can_edit_link(&sel));
    add(Cat::Elements, "Copy link to object", None, &[], act(B::CopyElementLink), can_create_link_from_elements(&sel));
    add(Cat::Elements, "Link to object", None, &[], act(B::LinkToElement), crate::board::links::can_link_to_element(me));
    // editorCommands
    add(Cat::Editor, "Undo", Some("CtrlOrCmd+Z"), &[], act(B::Undo), true);
    add(Cat::Editor, "Redo", Some(if mac { "CtrlOrCmd+Shift+Z" } else { "CtrlOrCmd+Y" }), &[], act(B::Redo), true);
    add(Cat::Editor, "Zoom in", Some("CtrlOrCmd++"), &[], act(B::ZoomIn), true);
    add(Cat::Editor, "Zoom out", Some("CtrlOrCmd+-"), &[], act(B::ZoomOut), true);
    add(Cat::Editor, "Reset zoom", Some("CtrlOrCmd+0"), &[], act(B::ResetZoom), true);
    add(Cat::Editor, "Zoom to fit all elements", Some("Shift+1"), &[], act(B::ZoomToFit), true);
    add(Cat::Editor, "Zen mode", Some("Alt+Z"), &[], act(B::ToggleZenMode), true);
    add(Cat::Editor, "View mode", Some("Alt+R"), &[], act(B::ToggleViewMode), true);
    add(Cat::Editor, "Toggle grid", Some("CtrlOrCmd+'"), &[], act(B::ToggleGrid), true);
    add(Cat::Editor, "Snap to objects", Some("Alt+S"), &[], act(B::ToggleSnap), true);
    add(Cat::Editor, "Toolbar hints", None, &[], act(B::ToggleShowHints), true);
    add(Cat::Editor, "Help", Some("?"), &[], act(B::ShowHelp), true);
    add(Cat::Editor, "Select all", Some("CtrlOrCmd+A"), &[], act(B::SelectAll), true);
    add(Cat::Editor, if should_lock(&sel) { "Lock" } else { "Unlock" }, Some("CtrlOrCmd+Shift+L"), &[], act(B::ToggleLock), any && can_toggle_element_lock(els, a));
    add(Cat::Editor, "Unlock all", None, &[], act(B::UnlockAll), can_unlock_all_elements(els, a));
    add(Cat::Editor, "Canvas & Shape properties", Some("Alt+/"), &[], act(B::ToggleStats), true);
    add(Cat::Editor, "Reset the canvas", Some("CtrlOrCmd+Delete"), &["delete", "destroy"], Do::Pop(Pop::ClearCanvas), true);
    // exportCommands
    let content = els.iter().any(|e| !e.is_deleted);
    add(Cat::Export, "Copy to clipboard as PNG", Some("Shift+Alt+C"), &[], act(B::CopyAsPng), content);
    add(Cat::Export, "Copy to clipboard as SVG", None, &[], act(B::CopyAsSvg), content);
    add(Cat::Export, "Export image...", Some("CtrlOrCmd+Shift+E"), &["png", "svg", "picture"], act(B::ExportImage), content);
    add(Cat::Export, "Save to...", Some("CtrlOrCmd+Shift+S"), &["excalidraw", "file", "download"], act(B::SaveToDisk), true);
    add(Cat::Export, "Open", None, &["load", "excalidraw", "file"], act(B::LoadScene), !a.view_mode_enabled);
    // additionalCommands
    let dark = crate::theme::dark();
    add(Cat::App, if dark { "Light mode" } else { "Dark mode" }, Some("Shift+Alt+D"), &[], act(B::ToggleAppearance), true);
    add(Cat::App, "Find on canvas", None, &["search", "find"], Do::Search, true);
    add(Cat::App, "Library", None, &[], act(B::ToggleLibrary), !a.view_mode_enabled);
    add(Cat::Elements, "Add to library", None, &[], act(B::AddToLibrary), any);
    let switch = crate::board::actions::get_conversion_type_from_elements(&sel).is_some();
    add(Cat::Elements, "Switch shape", None, &[], Do::ShapeSwitch, switch);
    add(Cat::Elements, "Change stroke color", None, &["color", "outline"], Do::Pop(Pop::Stroke), any && sel.iter().any(|e| has_stroke_color(e.ty())));
    add(Cat::Elements, "Change background color", None, &["color", "fill"], Do::Pop(Pop::Background), any && sel.iter().any(|e| has_background(e.ty())));
    add(Cat::Editor, "Canvas background", None, &["color"], Do::Pop(Pop::CanvasBackground), true);
    // `TOOLS` in their order (those we have), then the lock
    for (t, name, k) in [(Tool::Hand, "Hand (panning tool)", Some("H")), (Tool::Selection, "Selection", Some("V")), (Tool::Rectangle, "Rectangle", Some("R")),
        (Tool::Diamond, "Diamond", Some("D")), (Tool::Ellipse, "Ellipse", Some("O")), (Tool::Arrow, "Arrow", Some("A")), (Tool::Line, "Line", Some("L")),
        (Tool::FreeDraw, "Draw", Some("P")), (Tool::Text, "Text", Some("T")), (Tool::StickyNote, "Sticky note", Some("N")), (Tool::Image, "Insert image", Some("9")),
        (Tool::Eraser, "Eraser", Some("E")), (Tool::Frame, "Frame tool", Some("F")), (Tool::Autoshape, "Draw to shape", Some("Shift+X")),
        (Tool::Embeddable, "Web Embed", None), (Tool::Laser, "Laser pointer", Some("K")), (Tool::BucketFill, "Bucket fill", Some("B")),
        (Tool::Lasso, "Lasso selection", None)] {
        add(Cat::Tools, name, k, &["toolbar"], Do::Tool(t), true);
    }
    add(Cat::Tools, "Keep selected tool active after drawing", Some("Q"), &[], act(B::ToggleToolLock), true);
    // (after text to diagram upstream, which needs AI)
    add(Cat::Tools, "Mermaid to Excalidraw...", None, &[], Do::Mermaid, true);
    // view mode: what it runs
    if a.view_mode_enabled { v.retain(|c| matches!(&c.run, Do::Act(b) if b.in_view_mode()) || c.run == Do::Search); }
    v
}

/// `libraryCommands`: the named library items (listed while searching), each inserted at the view's center.
fn library_commands(me: &BoardView, cx: &App) -> Vec<Cmd> {
    if me.app_state().view_mode_enabled { return vec![]; }
    crate::board::library::items(cx).iter().filter_map(|i| { let n = i.name.as_deref().filter(|n| !n.is_empty())?;
        Some(Cmd { label: n.to_string().into(), hay: fdl_core::board::fuzzy::deburr(&n.to_lowercase()), cat: Cat::Library, shortcut: None, run: Do::LibraryItem(i.id.clone()), available: true }) }).collect()
}

impl Palette {
    fn query(&self, cx: &App) -> String { self.field.read(cx).text.clone() }
    fn last(&self) -> Option<usize> { LAST.with(|l| l.borrow().clone()).and_then(|l| self.cmds.iter().position(|c| c.label == l)) }
    fn index(&self, label: &str) -> Option<usize> { self.cmds.iter().position(|c| c.label == label) }

    /// The recent command shown (the field empty), and whether it can run (`shouldConsiderLastUsed`).
    fn recent(&self, cx: &App) -> Option<(usize, bool)> { self.last().filter(|_| self.query(cx).is_empty()).map(|i| (i, self.cmds[i].available)) }

    /// `commandsByCategory` flattened: what matches, in the order shown.
    fn matching(&self, cx: &App) -> Vec<usize> {
        let q = self.query(cx);
        // the library's items only while searching (`libraryCommands`)
        let mut avail: Vec<usize> = (0..self.cmds.len()).filter(|&i| self.cmds[i].available && (!q.is_empty() || self.cmds[i].cat != Cat::Library)).collect();
        avail.sort_by_key(|&i| self.cmds[i].cat);
        let found: Vec<usize> = if q.is_empty() {
            let last = self.recent(cx).filter(|r| r.1).map(|r| r.0);
            avail.into_iter().filter(|&i| Some(i) != last).collect()
        } else {
            let hays: Vec<String> = avail.iter().map(|&i| self.cmds[i].hay.clone()).collect();
            filter(&palette_query(&q), &hays).into_iter().map(|k| avail[k]).collect()
        };
        // grouped by category, in the order the categories first come
        let mut cats: Vec<Cat> = vec![];
        for &i in &found { if !cats.contains(&self.cmds[i].cat) { cats.push(self.cmds[i].cat); } }
        cats.iter().flat_map(|c| found.iter().copied().filter(move |&i| self.cmds[i].cat == *c)).collect::<Vec<_>>()
    }

    fn rows(&self, cx: &App) -> Vec<Row> {
        let mut rows = vec![];
        if let Some((i, _)) = self.recent(cx) { rows.push(Row::Title(tr("Recently used"))); rows.push(Row::Cmd(i, true)); }
        let mut cat = None;
        for i in self.matching(cx) {
            if cat != Some(self.cmds[i].cat) { cat = Some(self.cmds[i].cat); rows.push(Row::Title(cat_title(self.cmds[i].cat))); }
            rows.push(Row::Cmd(i, false));
        }
        rows
    }

    /// After the query changed: the recent command, else the first match.
    fn reset_current(&mut self, cx: &App) {
        let recent = self.recent(cx).filter(|r| r.1).map(|r| r.0);
        self.current = recent.or_else(|| self.matching(cx).first().copied()).map(|i| self.cmds[i].label.clone());
    }

    /// ↑ / ↓ (`handleKeyDown`).
    fn step(&mut self, down: bool, cx: &App) {
        let list = self.matching(cx);
        let last = self.recent(cx).filter(|r| r.1).map(|r| self.cmds[r.0].label.clone());
        let index = self.current.as_ref().and_then(|c| list.iter().position(|&i| &self.cmds[i].label == c));
        let n = list.len();
        if let Some(last) = last {
            if down && (self.current.is_none() || index == Some(n.wrapping_sub(1))) { self.current = Some(last); return; }
            if !down && index == Some(0) { self.current = Some(last); return; }
            if self.current.as_ref() == Some(&last) { self.current = if down { list.first() } else { list.last() }.map(|&i| self.cmds[i].label.clone()); return; }
        }
        if n == 0 { return; }
        let next = match (down, index) { (true, None) => 0, (true, Some(i)) => (i + 1) % n, (false, None) | (false, Some(0)) => n - 1, (false, Some(i)) => i - 1 };
        self.current = Some(self.cmds[list[next]].label.clone());
    }

    fn scroll_to_current(&self, cx: &App) {
        let Some(c) = &self.current else { return };
        if let Some(r) = self.rows(cx).iter().position(|r| matches!(r, Row::Cmd(i, _) if &self.cmds[*i].label == c)) { self.scroll.scroll_to_item(r); }
    }
}

/// ⌘/ or ⇧⌘P: opens the palette, or closes it.
pub(crate) fn toggle(me: &mut BoardView, window: &mut Window, cx: &mut Context<BoardView>) {
    if me.palette.take().is_some() { cx.notify(); return; }
    me.finish_pending(window, cx);
    me.menu = None;
    me.help = false;
    set_pop(None, cx);
    crate::board::library::ensure(cx);
    let mut cmds = commands(me);
    cmds.extend(library_commands(me, cx));
    let field = cx.new(|cx| {
        let mut t = TextField::new(tr("Search menus, commands, and discover hidden gems"), cx);
        t.size = 14.;
        t.line_height = 16.;
        t.placeholder_color = design::color::placeholder();
        t
    });
    let sub = cx.subscribe_in(&field, window, |me: &mut BoardView, _, ev: &TextFieldEvent, window, cx| {
        let Some(p) = &mut me.palette else { return };
        match ev {
            TextFieldEvent::Changed => p.reset_current(cx),
            TextFieldEvent::Up | TextFieldEvent::Down => { p.step(*ev == TextFieldEvent::Down, cx); p.scroll_to_current(cx); }
            TextFieldEvent::Submit => { if let Some(i) = p.current.as_ref().and_then(|c| p.index(c)) { return execute(me, i, window, cx); } }
            TextFieldEvent::Cancel => { me.palette = None; }
            _ => return,
        }
        cx.notify();
    });
    let mut p = Palette { field, _sub: sub, cmds, current: None, scroll: ScrollHandle::new() };
    p.reset_current(cx);
    me.palette = Some(p);
    cx.notify();
}

/// `executeCommand`: the palette closes, then the command runs and becomes the recent one.
fn execute(me: &mut BoardView, i: usize, window: &mut Window, cx: &mut Context<BoardView>) {
    let Some(p) = me.palette.take() else { return };
    let c = p.cmds[i].clone();
    if !c.available { me.palette = Some(p); return; }
    LAST.with(|l| *l.borrow_mut() = Some(c.label.clone()));
    cx.notify();
    match c.run {
        Do::Act(a) => me.run(a, window, cx),
        Do::Tool(t) => me.set_tool(t, window, cx),
        Do::Pop(p) => set_pop(Some(p), cx),
        Do::Search => crate::board::find::toggle(me, cx),
        Do::ShapeSwitch => { if me.convert.is_none() { super::convert::tab(me, false, window, cx); } }
        Do::Font(bigger) => crate::board::run::font_step(me, bigger, window, cx),
        Do::LibraryItem(id) => crate::board::library::insert(me, &[id], None, window, cx),
        Do::Mermaid => super::mermaid::open(me, window, cx),
    }
}

/// The key hints under the field (`shortcuts-wrapper`): a key and what it does.
fn hint(k: &str, what: &'static str) -> Div {
    div().flex().items_center().gap(px(6.)).child(KbdGroup::new(vec![vec![k.to_string()]])).child(what)
}

/// A command's keys as caps: "Cmd+Shift+Z" one cap a key, a trailing "+" kept ("Cmd++").
fn caps(s: &str) -> KbdGroup {
    let parts: Vec<String> = if let Some(s) = s.strip_suffix("++") { s.split('+').map(str::to_string).chain(std::iter::once("+".to_string())).collect() } else { s.split('+').map(str::to_string).collect() };
    KbdGroup::new(vec![parts.into_iter().map(|p| if p.chars().count() == 1 { p.to_uppercase() } else { p }).collect()])
}

/// The palette over the board, when open.
pub(crate) fn render(me: &mut BoardView, window: &mut Window, cx: &mut Context<BoardView>) -> Option<AnyElement> {
    let open = me.palette.is_some();
    me.palette_focus.get_or_insert_with(|| design::DialogFocus::new(cx)).sync(open, window, cx);
    let p = me.palette.as_ref()?;
    let g = design::geo();
    let fh = p.field.read(cx).focus_handle(cx);
    design::focus::autofocus(&fh);
    let field = Field::new("board-palette-field").focused(fh.is_focused(window)).relative().children(crate::devtools::anchor_probe("board-palette-field"))
        .child(design::icon("search", 16., design::color::muted_foreground())).child(div().flex_1().min_w_0().child(p.field.clone()));
    let hints = div().flex().gap(px(16.)).text_size(px(g.text_xs)).text_color(design::color::muted_foreground())
        .child(hint("↑↓", tr("Select"))).child(hint("↵", tr("Confirm"))).child(hint("Esc", tr("Close")));
    let rows = p.rows(cx);
    let mut list = div().id("board-palette-list").flex().flex_col().overflow_y_scroll().track_scroll(&p.scroll).max_h(px((f32::from(window.viewport_size().height) * 0.5).max(160.))).mx(px(-design::menu::PAD));
    if rows.is_empty() {
        list = list.child(div().py(px(24.)).flex().items_center().justify_center().gap(px(8.)).text_color(design::color::muted_foreground())
            .child(design::icon("search", 16., design::color::muted_foreground())).child(tr("No matching commands...")));
    }
    for r in rows {
        list = match r {
            Row::Title(t) => list.child(MenuLabel::new(t)),
            Row::Cmd(i, recent) => {
                let c = &p.cmds[i];
                let label = c.label.clone();
                list.child(MenuItem::new(("board-palette-row", i + if recent { 10_000 } else { 0 })).label(label.clone()).selected(p.current.as_ref() == Some(&label)).disabled(!c.available)
                    .when_some(c.shortcut.as_deref(), |d, k| d.child(caps(k)))
                    .on_mouse_move(cx.listener(move |me, _: &MouseMoveEvent, _, cx| if let Some(p) = &mut me.palette && p.current.as_ref() != Some(&label) { p.current = Some(label.clone()); cx.notify(); }))
                    .on_click(cx.listener(move |me, _, window, cx| execute(me, i, window, cx))))
            }
        };
    }
    let board = cx.entity().downgrade();
    let scope = me.palette_focus.as_ref().unwrap();
    let dialog = Dialog::new("board-palette").w(px(720.)).max_w_full()
        .keys(scope, move |_, cx| { let _ = board.update(cx, |me, cx| { me.palette = None; cx.notify(); }); }, None::<fn(&mut Window, &mut App)>)
        .child(field).child(hints).child(list);
    Some(super::help::modal("board-palette", dialog, true, |me, cx| { me.palette = None; cx.notify(); }, cx).into_any_element())
}

/// For `board-state`: the palette and its current command.
#[cfg(feature = "devtools")]
pub(crate) fn state(me: &BoardView, cx: &App) -> String {
    match &me.palette {
        None => "palette=- current=-".into(),
        Some(p) => format!("palette=[{}] current={} rows={}", p.query(cx).replace(' ', "_"), p.current.as_deref().unwrap_or("-").replace(' ', "_"), p.matching(cx).len()),
    }
}
