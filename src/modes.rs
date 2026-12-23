//! The header's Edit / Read mode switch, the Shortcuts drawer (⌘ + /) and the
//! "?" help button at the bottom right of the page that opens it.

use crate::app::Workspace;
use crate::design::{MenuItem, Popover};
use crate::ui::ToastKind;
use gpui::prelude::FluentBuilder;
use gpui::*;

actions!(workspace, [EditMode, ReadMode, ToggleShortcuts]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-alt-e", EditMode, None),
        KeyBinding::new("ctrl-alt-v", ReadMode, None),
        KeyBinding::new("cmd-/", ToggleShortcuts, None),
        KeyBinding::new("cmd-alt-n", crate::app::NewDoc, None),
    ]);
}

/// The mode button: 85×32, 16px left of "…" (whose right edge is
/// `MENU_RIGHT` from the window's).
const DRAWER_W: f32 = 314.;

/// Shortcuts rows: icon, description, keys; `None` separates groups.
type Row = Option<(&'static str, &'static str, &'static str)>;

const STANDARD: &[Row] = &[
    // Copy, Cut, Paste and Select All are the live rows above (with the user's keys), not repeated here.
    Some(("keyboard", "Switch from reading to editing", "E")), Some(("keyboard", "Extend selection by character", "⇧← / ⇧→")), Some(("keyboard", "Extend selection by line", "⇧↑ / ⇧↓")),
    Some(("keyboard", "Select to start / end of line", "⌘⇧← / ⌘⇧→")), Some(("keyboard", "Select to start / end of document", "⌘⇧↑ / ⌘⇧↓")),
];
const MARKDOWN: &[Row] = &[
    Some(("heading-1", "Heading 1", "# Space")),
    Some(("heading-2", "Heading 2", "## Space")),
    Some(("heading-3", "Heading 3", "### Space")),
    Some(("list-ordered", "Numbered list", "1. Space")),
    Some(("list", "Bulleted list", "- Space or * Space")),
    Some(("list-todo", "To-do list", "[] Space")),
    Some(("indent-increase", "Increase indent", "Tab")),
    Some(("indent-decrease", "Decrease indent", "Shift + Tab")),
    Some(("quote", "Quote", "> Space")),
    Some(("code", "Code", "`code`")),
    Some(("braces", "Code block", "``` Space or ``` language Space")),
    None,
    Some(("bold", "Bold", "**text** Space")),
    Some(("italic", "Italic", "*text* Space")),
    Some(("underline", "Underline", "~text~ Space")),
    Some(("strikethrough", "Strikethrough", "~~text~~ Space")),
    Some(("sigma", "Equation", "$$text$$")),
    Some(("divider", "Divider", "--- or ***")),
];

/// Vim Edit mode's keys (shown while it is on): (what, keys); `None` separates groups.
/// ⌃ reads as Ctrl off the Mac (`shortcuts::keys`).
const VIM: &[Option<(&str, &str)>] = &[
    Some(("Back to Normal mode", "Esc / ⌃[")),
    Some(("Insert before caret / at line start", "i / I")),
    Some(("Append after caret / at line end", "a / A")),
    Some(("Open a line below / above", "o / O")),
    Some(("Visual / Visual line", "v / V")),
    None,
    Some(("Left / down / up / right", "h / j / k / l")),
    Some(("Next word / word end / previous word", "w / e / b")),
    Some(("Line start / first character / line end", "0 / ^ / $")),
    Some(("Document start / end", "gg / G")),
    Some(("Previous / next heading", "[h / ]h")),
    Some(("Previous / next paragraph", "{ / }")),
    Some(("Half a page down / up", "⌃D / ⌃U")),
    Some(("Find a character in the line", "f / F / t / T")),
    Some(("Flash jump", "s")),
    Some(("Find / next / previous", "/ / n / N")),
    None,
    Some(("Delete / line / to line end", "d / dd / D")),
    Some(("Change / line / to line end", "c / cc / C")),
    Some(("Yank / line / paste", "y / yy / p / P")),
    Some(("Indent / outdent", ">> / <<")),
    Some(("Undo / redo / repeat", "u / ⌃R / .")),
    Some(("Toggle case / join lines", "~ / J")),
    Some(("Text object", "iw / aw / i\" / i(")),
    None,
    Some(("Back / forward", "⌃O / ⌃I")),
    Some(("Search documents", "Space b")),
    Some(("Outline / sidebar / shortcuts", "Space o / Space e / Space ?")),
];

fn vim_rows() -> Vec<AnyElement> {
    VIM.iter().map(|r| match r {
        None => div().h(px(12.)).into_any_element(),
        Some((what, keys)) => row(crate::settings::tr(what), None, seq(crate::shortcuts::keys(keys))),
    }).collect()
}

fn rows(list: &[Row]) -> Vec<AnyElement> {
    list.iter()
        .map(|r| match r {
            None => div().h(px(12.)).into_any_element(),
            Some((ic, desc, keys)) => row(crate::settings::text(desc), (*ic != "keyboard").then_some(*ic), seq(crate::shortcuts::keys(crate::settings::text(keys)))),
        })
        .collect()
}

/// One line: shadcn's small `Item` without its frame — an optional muted glyph, the action in
/// `text-sm`, its keys on the right.
fn row(title: impl Into<SharedString>, glyph: Option<&'static str>, keys: AnyElement) -> AnyElement {
    let g = crate::design::geo();
    div().min_h(px(32.)).py(px(4.)).flex().items_center().gap(px(g.menu_gap))
        .children(glyph.map(|ic| div().flex_none().child(crate::design::icon(ic, 16., crate::design::color::muted_foreground()))))
        .child(div().flex_1().min_w_0().text_size(px(g.text)).line_height(px(crate::design::text::SM_LINE)).text_color(crate::design::color::foreground()).child(title.into()))
        .child(div().flex_none().max_w(px(150.)).flex().flex_wrap().justify_end().items_center().gap(px(4.)).child(keys))
        .into_any_element()
}

/// A sequence (`# Space`, `- Space or * Space`, `⌘C / ⌘X / ⌘V`): each way to type it a `Kbd`, the
/// language's "or" (as the translated string has it) or the / between. The Keyboard shortcuts rows
/// go without the keyboard glyph, as the ones above them.
fn seq(keys: &'static str) -> AnyElement {
    const OR: &[&str] = &[" / ", " 或 ", " or ", " o ", " ou ", " または ", " 또는 ", " veya ", " أو "];
    let sep = OR.iter().find(|o| keys.contains(**o)).copied();
    let parts: Vec<&str> = match sep { Some(o) => keys.split(o).collect(), None => vec![keys] };
    let mut d = div().flex().flex_wrap().justify_end().items_center().gap(px(4.));
    for (i, k) in parts.into_iter().enumerate() {
        if i > 0 { d = d.child(div().text_size(px(crate::design::geo().text_xs)).text_color(crate::design::color::muted_foreground()).child(sep.unwrap_or("").trim())); }
        d = d.child(crate::design::Kbd::new(k));
    }
    d.into_any_element()
}

fn caps(key: &str) -> AnyElement {
    if key.is_empty() { return div().text_size(px(crate::design::geo().text_xs)).text_color(crate::design::color::muted_foreground()).child(crate::shortcuts::pretty(key)).into_any_element() }
    crate::design::KbdGroup::new(crate::shortcuts::strokes(key)).into_any_element()
}

/// A section's heading: a group label (`text-xs`, `muted-foreground`, medium), as a menu's.
fn section(title: &'static str) -> Div {
    let g = crate::design::geo();
    div().pb(px(4.)).text_size(px(g.text_xs)).line_height(px(crate::design::text::XS_LINE)).font_weight(FontWeight::SEMIBOLD).text_color(crate::design::color::muted_foreground()).child(title)
}

impl Workspace {
    /// The open document is in Reading mode.
    pub fn reading(&self) -> bool {
        self.current.as_ref().and_then(|id| self.entries.iter().find(|e| &e.id == id)).is_some_and(|e| e.meta.reading || e.meta.html())
    }

    pub fn set_mode(&mut self, reading: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.mode_menu = false;
        cx.notify();
        let Some(id) = self.current.clone() else { return };
        // An HTML page is only read (#438).
        if !reading && self.entries.iter().any(|e| e.id == id && e.meta.html()) { self.show_toast_kind(ToastKind::Info, crate::settings::tr("HTML files are read-only"), cx); return }
        // Lock: read-only until unlocked (lock_ui.rs)
        if !reading && self.refuse_locked(&id, cx) { return }
        if self.reading() == reading {
            return;
        }
        // The snapshot reading mode keeps must be what is on disk.
        if !self.save_before(cx, move |w, window, cx| w.set_mode(reading, window, cx)) {
            return;
        }
        if let Some(e) = self.entries.edit().iter_mut().find(|e| e.id == id) {
            e.meta.reading = reading;
        }
        let _ = self.store.update_meta(&id, |m| m.reading = reading);
        if let Some(ed) = &self.editor {
            ed.update(cx, |e, cx| { let locked = e.locked; e.set_read_only(reading || locked, cx) });
            { let f = ed.read(cx).focus.clone(); window.focus(&f, cx); }
        }
        self.show_toast_kind(ToastKind::Info, if reading { crate::settings::text("Switched to reading mode") } else { crate::settings::text("Switched to editing mode") }, cx);
    }

    pub fn set_info_row(&mut self, info: crate::store::InfoRow) {
        let Some(id) = self.current.clone() else { return };
        if let Some(e) = self.entries.edit().iter_mut().find(|e| e.id == id) {
            e.meta.info = info;
        }
        let _ = self.store.update_meta(&id, |m| m.info = info);
    }

    /// The mode menu: a native menu with two-line rows (name over a
    /// description); hovering paints the accent, the current mode carries a check.
    pub(crate) fn render_mode_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.mode_menu || self.current.is_none() {
            return None;
        }
        let at = self.mode_btn_bounds.get()?;
        let reading = self.reading();
        let item = |id: &'static str, ic: &'static str, title: &'static str, desc: &'static str, selected: bool, to_reading: bool| {
            MenuItem::new(id).icon(ic).label(crate::settings::label(title)).description(crate::settings::label(desc)).checked(selected)
                .on_click(cx.listener(move |w, _, window, cx| w.set_mode(to_reading, window, cx)))
        };
        let btn = self.mode_btn_bounds.clone();
        let menu = Popover::new("doc-mode-menu")
            .menu()
            .w(px(crate::design::menu_w::MD))
            .on_mouse_down_out(cx.listener(move |w, ev: &MouseDownEvent, _, cx| {
                // The button toggles the menu itself.
                if btn.get().is_none_or(|b| !b.contains(&ev.position)) {
                    w.mode_menu = false;
                    cx.notify();
                }
            }))
            .keyboard(crate::docmenu::on_ws(cx, |w, cx| { w.mode_menu = false; cx.notify(); }))
            .child(item("mode-edit", "pen-line", crate::settings::text("Edit"), crate::settings::text("Edit this document"), !reading, false))
            .child(item("mode-read", "eye-open", crate::settings::text("Read"), crate::settings::text("View this document"), reading, true));
        let (pos, corner) = crate::design::hang(at, crate::design::Align::Start, None);
        Some(deferred(anchored().anchor(corner).position(pos).snap_to_window_with_margin(crate::design::menu::margin()).child(menu.fit(crate::design::room(pos, corner)))).with_priority(2).into_any_element())
    }

    /// The Shortcuts drawer to the right of the page, below the top bar: shadcn's `Sheet` (side
    /// right) — `background`, a `border` on its open side, the title in `font-semibold` beside a
    /// ghost ✕, then the keys in labelled groups split by a `Separator`.
    pub(crate) fn render_shortcuts(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.shortcuts {
            return None;
        }
        let g = crate::design::geo();
        Some(
            div()
                .id("shortcuts")
                .flex_none()
                .w(px(DRAWER_W))
                .h_full()
                .flex()
                .flex_col()
                .border_l_1()
                .border_color(crate::design::color::border())
                .bg(crate::design::color::background())
                .child(
                    div()
                        .flex_none()
                        .h(px(52.))
                        .pl(px(16.))
                        .pr(px(10.))
                        .flex()
                        .items_center()
                        .child(div().flex_1().text_size(px(16.)).line_height(px(24.)).font_weight(FontWeight::SEMIBOLD).text_color(crate::design::color::foreground()).child(crate::settings::tr("Keyboard shortcuts")))
                        .child(crate::design::Button::ghost("shortcuts-close").sized(crate::design::ButtonSize::Sm).icon("x").on_click(cx.listener(|w, _, _, cx| {
                            w.shortcuts = false;
                            cx.notify();
                        }))),
                )
                .child(
                    div()
                        .id("shortcuts-body")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .track_scroll(&crate::design::scroll::handle("shortcuts-body"))
                        .pt(px(4.))
                        .px(px(16.))
                        .pb(px(24.))
                        .child(section(crate::settings::text("Keyboard shortcuts")))
                        .children(crate::shortcuts::rows(cx).into_iter().map(|(_, title, key)| row(title, None, caps(&key))))
                        .children(rows(STANDARD))
                        .child(crate::design::Separator::new().my(px(16.)))
                        .child(section("Markdown"))
                        .child(
                            div()
                                .pb(px(8.))
                                .text_size(px(g.text_xs))
                                .line_height(px(crate::design::text::XS_LINE + 2.))
                                .text_color(crate::design::color::muted_foreground())
                                .child(crate::settings::text("Markdown lets you format text as you type. For example, type # followed by Space to create a heading.")),
                        )
                        .children(rows(MARKDOWN))
                        .when(crate::settings::vim(), |d| d.child(crate::design::Separator::new().my(px(16.))).child(section(crate::settings::tr("Vim mode"))).children(vim_rows()))
                        // the shared scrollbar, down to the window's corner (the rows keep 16 from the side: room enough)
                        .child(crate::design::scroll::bar_corners("shortcuts-body", &crate::design::scroll::handle("shortcuts-body"), 0., crate::design::scroll::WINDOW_R)),
                )
                .into_any_element(),
        )
    }

}
