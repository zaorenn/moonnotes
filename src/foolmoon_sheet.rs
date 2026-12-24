//! MoonNotes' settings in FoolMoon's Settings (`foolmoon_core::prefs`): put up as they stand, in the words of MoonNotes' own pages,
//! and what is changed there carried out here, by the same setter. MoonNotes stays the only one that writes its preferences.
//!
//! Left out: what belongs to one folder (its theme, font and text size, the versions kept, where quick notes go) and the proxy,
//! whose address may hold a password.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Poll, Waker};
use std::time::Duration;

use foolmoon_core::prefs::{self, Choice, Item, Kind, Page, Range, Sheet};
use gpui::{App, AsyncApp};
use serde_json::{Value, json};

use crate::app::Workspace;
use crate::settings::{self, Lang, Preferences, tr};

const ID: &str = "moonnotes";
/// The first sheet waits until the window is long there, wishes made meanwhile less.
const START: Duration = Duration::from_secs(5);
const START_WISHED: Duration = Duration::from_millis(1500);
/// Changes that come together (a slider pulled) go up together: twentieths of a second.
const CALM: usize = 8;

static DIRTY: AtomicBool = AtomicBool::new(false);
/// FoolMoon wishes for something: answered without waiting.
static WISHED: AtomicBool = AtomicBool::new(false);
static WAITER: Mutex<Option<Waker>> = Mutex::new(None);

/// A setting changed here: the sheet is looked at again.
pub fn changed() {
    DIRTY.store(true, Ordering::Release);
    if let Some(w) = WAITER.lock().unwrap_or_else(|e| e.into_inner()).take() { w.wake(); }
}
fn next_change() -> impl Future<Output = ()> {
    std::future::poll_fn(|cx| {
        *WAITER.lock().unwrap_or_else(|e| e.into_inner()) = Some(cx.waker().clone());
        if DIRTY.swap(false, Ordering::AcqRel) { Poll::Ready(()) } else { Poll::Pending }
    })
}

/// The user's MoonNotes speaks for its settings; one with a library of its own (a test's) only in a shared folder of its own.
fn speaks() -> bool {
    !cfg!(test) && std::env::var("MOONNOTES_FOOLMOON").as_deref() != Ok("0") && (std::env::var_os("MOONNOTES_HOME").is_none() || std::env::var_os("FOOLMOON_SHARED").is_some())
}

pub fn start(cx: &mut App) {
    if !speaks() { return }
    match foolmoon_core::shared::watch(&[&prefs::wish_name(ID)], |_| { WISHED.store(true, Ordering::Release); changed() }) {
        Ok(w) => std::mem::forget(w), // for as long as MoonNotes runs
        Err(e) => return crate::logging::write(&format!("FoolMoon's wishes are not watched: {e}")),
    }
    cx.spawn(async move |cx: &mut AsyncApp| {
        cx.background_executor().timer(if prefs::wishes(ID).is_empty() { START } else { START_WISHED }).await;
        // read once, away from the window: walking the fonts takes a moment
        let ts = cx.update(|cx| cx.text_system().clone());
        let fonts = cx.background_executor().spawn(async move { crate::fonts::tidy(ts.all_font_names()) }).await;
        loop {
            WISHED.store(false, Ordering::Release);
            let seen = prefs::wishes(ID);
            let sheet = cx.update(|cx| {
                if !seen.is_empty() {
                    let now = sheet(&settings::prefs(), &fonts);
                    for (key, value) in &seen {
                        if let Some(item) = now.item(key).filter(|i| i.takes(value)) { carry_out(key, if value.is_null() { &item.default } else { value }, cx); }
                    }
                }
                // what was changed just now is in this sheet
                DIRTY.store(WISHED.load(Ordering::Acquire), Ordering::Release);
                sheet(&settings::prefs(), &fonts)
            });
            cx.background_executor().spawn(async move {
                if let Err(e) = prefs::show(&sheet).and_then(|()| prefs::settle(ID, &seen)) { crate::logging::write(&format!("settings for FoolMoon: {e}")); }
            }).await;
            next_change().await;
            // a wish is answered at once, MoonNotes' own changes once they rest
            for _ in 0..CALM { if WISHED.load(Ordering::Acquire) { break } cx.background_executor().timer(Duration::from_millis(50)).await; }
        }
    }).detach();
}

/// Takes a value the sheet offered, as MoonNotes' own page would.
fn carry_out(key: &str, value: &Value, cx: &mut App) {
    let on = value.as_bool() == Some(true);
    if key == "general/autostart" {
        if let Err(e) = crate::autostart::set(on) { crate::logging::write(&format!("opening at login: {e}")); }
        return;
    }
    let Some(row) = rows(&settings::prefs()).into_iter().find(|r| r.key == key) else { return };
    let windows: Vec<_> = cx.windows().into_iter().filter_map(|w| w.downcast::<Workspace>()).collect();
    settings::set_from_outside(&windows, |p| (row.set)(p, value), cx);
    for w in &windows {
        let _ = w.update(cx, |w, _, cx| {
            let p = settings::prefs();
            for (field, now) in [(&w.quick_path_field, &p.quick_note_path), (&w.quick_name_field, &p.quick_note_name), (&w.profile_name_field, &p.profile_name)] {
                field.update(cx, |f, cx| if f.text != *now { f.set_text(now, cx) });
            }
            let Some(ed) = w.editor.clone() else { return };
            if key == "editing/typewriter" { ed.update(cx, |e, cx| e.typewriter_changed(cx)); }
            if let Some(studio) = ed.read(cx).drawing_view().filter(|_| key.starts_with("drawing/")) {
                studio.update(cx, |v, cx| v.set_prefs(|mine| { let mut p = settings::prefs(); p.studio = mine.clone(); (row.set)(&mut p, value); *mine = p.studio; }, cx));
            }
        });
    }
    if key == "general/name" { crate::profile::sync_person(); }
    if key == "appearance/emoji" { crate::emoji_style::apply(cx); }
    cx.refresh_windows();
}

type Get = fn(&Preferences) -> Value;
type Set = fn(&mut Preferences, &Value);

/// One setting: where it stands, what it is called, how it is read and set.
struct Row { page: &'static str, key: &'static str, title: String, sub: String, form: Form, get: Get, set: Set }
enum Form { Switch, Text, Pick(Vec<(String, String)>), Slide(f64, f64, f64) }

fn sheet(p: &Preferences, fonts: &[String]) -> Sheet {
    let fresh = Preferences::default();
    let parts = [("general", tr("General")), ("appearance", tr("Appearance")), ("editing", tr("Editing")), ("drawing", tr("Drawing"))];
    let mut pages: Vec<Page> = vec![];
    for r in rows(p) {
        let (kind, mut offered, range) = match r.form {
            Form::Switch => (Kind::Switch, vec![], None),
            Form::Text => (Kind::Text, vec![], None),
            Form::Pick(c) => (Kind::Choice, c, None),
            Form::Slide(min, max, step) => (Kind::Slider, vec![], Some(Range { min, max, step })),
        };
        let value = (r.get)(p);
        if matches!(r.key, "appearance/ui-family" | "appearance/code-family") { offered.extend(fonts.iter().map(|f| (f.clone(), f.clone()))); }
        // one set in another way (a number typed, a font gone since) stands among them too
        if let (Kind::Choice, Some(v)) = (kind, value.as_str()) && !offered.iter().any(|c| c.0 == v) { offered.push((v.into(), v.into())); }
        let item = Item {
            key: r.key.into(), title: r.title, sub: r.sub, kind, value, default: (r.get)(&fresh), range,
            choices: offered.into_iter().map(|(v, label)| Choice { value: json!(v), label }).collect(),
            ..Item::default()
        };
        let (part, id) = r.page.split_once('/').unwrap_or((r.page, ""));
        match pages.iter_mut().find(|p| p.id == r.page) {
            Some(p) => p.items.push(item),
            None => pages.push(Page { id: r.page.into(), title: heading(id).into(), part: parts.iter().find(|x| x.0 == part).map(|x| x.1.into()).unwrap_or_default(), items: vec![item], ..Page::default() }),
        }
    }
    // Windows' own list says whether it opens at login, not the preferences
    if !crate::devtools::scripted() && crate::autostart::supported() && let Some(p) = pages.iter_mut().find(|p| p.id == "general/basics") {
        p.items.push(Item { key: "general/autostart".into(), title: tr("Open MoonNotes at login").into(), sub: tr("It runs in the system tray after you log in, with no window open.").into(), value: json!(crate::autostart::enabled()), default: json!(false), ..Item::default() });
    }
    Sheet { app: ID.into(), version: env!("CARGO_PKG_VERSION").into(), lang: p.lang().code().into(), pages }
}

/// The groups' names, as MoonNotes' own pages have them.
fn heading(id: &str) -> &'static str {
    match id {
        "basics" => tr("Basics"),
        "links" => tr("Links and search"),
        "privacy" => tr("Network & Privacy"),
        "look" => tr("Appearance"),
        "interface" => tr("Interface"),
        "document" => tr("Document"),
        "typing" => tr("Editing"),
        "new" => tr("New"),
        "quick" => tr("Quick notes"),
        "code" => tr("Code blocks"),
        "paste" => tr("Paste"),
        "print" => tr("Printing and PDF"),
        "focus" => tr("Focused writing"),
        "pictures" => tr("Pictures"),
        "comments" => tr("Comments"),
        "spelling" => tr("Spelling and grammar"),
        "pen" => tr("Pen pressure"),
        _ => tr("Drawing"),
    }
}

fn text(v: &Value) -> String { v.as_str().unwrap_or_default().trim().into() }
fn hundredths(v: f32) -> Value { json!((v * 100.).round() as i64) }
fn of_hundred(v: &Value) -> f32 { v.as_f64().unwrap_or(0.) as f32 / 100. }

/// Every setting there is now (some only count beside another), in the pages' order.
fn rows(p: &Preferences) -> Vec<Row> {
    let mut all: Vec<Row> = vec![];
    let mut page = "general/basics";
    macro_rules! row {
        ($key:literal, $title:expr, $sub:expr, $form:expr, $get:expr, $set:expr) => { all.push(Row { page, key: $key, title: $title.into(), sub: $sub.into(), form: $form, get: $get, set: $set }) };
    }
    macro_rules! switch {
        ($key:literal, $($at:ident).+, $title:expr, $sub:expr) => { row!($key, $title, $sub, Form::Switch, |p| json!(p.$($at).+), |p, v| p.$($at).+ = v.as_bool() == Some(true)) };
    }
    macro_rules! pick {
        ($key:literal, $at:ident, $title:expr, $sub:expr, [$($v:literal => $l:expr),+ $(,)?]) => { row!($key, $title, $sub, Form::Pick(vec![$(($v.into(), $l.into())),+]), |p| json!(p.$at), |p, v| p.$at = text(v)) };
    }

    row!("general/language", tr("Interface language"), "", Form::Pick(Lang::ALL.iter().map(|l| (l.code().into(), l.name().into())).collect()), |p| json!(p.lang().code()),
        |p, v| if let Some(l) = Lang::ALL.into_iter().find(|l| Some(l.code()) == v.as_str()) { p.set_lang(l) });
    row!("general/name", tr("Name"), "", Form::Text, |p| json!(p.profile_name), |p, v| p.profile_name = text(v));
    row!("general/start", tr("On launch"), tr("The document read last, or the documents folder."), Form::Pick(vec![("last".into(), tr("Last document").into()), ("folder".into(), tr("Documents folder").into())]),
        |p| json!(if p.start_folder { "folder" } else { "last" }), |p, v| p.start_folder = v == "folder");
    switch!("general/folder-name", folder_name_unfolds, tr("Clicking a folder's name unfolds it"), tr("Off, the name only opens the folder's page; its arrow unfolds and folds it."));
    if crate::tray::SUPPORTED { switch!("general/tray", close_to_tray, tr("Keep running in the system tray when windows close"), tr("Sync and update checks go on; quit from the tray menu or with Ctrl+Q.")); }
    page = "general/links";
    pick!("general/search", search_engine, tr("Web search"), tr("Which site “Web search” opens the selected text in."), ["" => "Google", "baidu" => tr("Baidu"), "bing" => "Bing", "duckduckgo" => "DuckDuckGo"]);
    page = "general/privacy";
    switch!("general/web-images", remote_images, tr("Download web images"), tr("When off the app stays offline; web images show a placeholder you can click to load."));
    if crate::update::has_feed() { switch!("general/updates", auto_update, tr("Check for updates automatically"), tr("Reads a version file and sends nothing about you; you decide when to download and install.")); }
    if crate::usage::server() { row!("general/usage", tr("Anonymous usage statistics"), "", Form::Switch, |p| json!(p.usage_stats()), |p, v| p.usage_stats = Some(v.as_bool() == Some(true))); }
    if crate::crash::server() { switch!("general/crashes", crash_reports, tr("Send crash reports"), tr("After MoonNotes quits on an error, it sends a report the next time it opens: only where it went wrong and the version, never your documents.")); }

    page = "appearance/look";
    switch!("appearance/follow", follow_foolmoon, tr("Follow FoolMoon appearance"), tr("Live-follows the color and material picked in FoolMoon Launcher."));
    if !p.follow_foolmoon { pick!("appearance/mode", appearance, tr("Appearance"), "", ["" => tr("System"), "light" => tr("Light"), "dark" => tr("Dark")]); }
    pick!("appearance/motion", motion, tr("Animation"), tr("Low: switching is instant, only dragging animates. High: showing the sidebar, folding, selection and hover animate too."), ["" => tr("Low"), "high" => tr("High")]);
    if crate::emoji_style::available() { pick!("appearance/emoji", emoji_style, tr("Emoji style"), tr("Fluent: the most used emoji look the same on macOS, Windows and Linux; the rest stay the system's."), ["" => "Fluent", "system" => tr("System")]); }
    switch!("appearance/opaque", opaque_window, tr("Window background"), tr("By default the sidebar shows the desktop through a frosted surface. Turn this on for an opaque window."));
    page = "appearance/interface";
    pick!("appearance/ui-family", ui_family, tr("Interface font"), tr("The sidebar, menus and settings use it; the note has its own below."), ["" => tr("System font")]);
    pick!("appearance/ui-size", ui_font, tr("Interface size"), "", ["small" => tr("Small"), "" => tr("Default@@standard"), "large" => tr("Large")]);
    page = "appearance/document";
    pick!("appearance/code-family", code_family, tr("Code font"), tr("Inline code and code blocks use it; a monospace face suits best."), ["" => tr("Theme default")]);
    pick!("appearance/line-height", line_height, tr("Line height"), tr("Space between lines of body text, in every note."), ["compact" => tr("Compact"), "" => tr("Default@@standard"), "loose" => tr("Relaxed")]);
    pick!("appearance/paragraphs", para_gap, tr("Paragraph spacing"), tr("Space between paragraphs and list items, in every note."), ["compact" => tr("Compact"), "" => tr("Default@@standard"), "loose" => tr("Relaxed")]);
    pick!("appearance/page-width", page_width, tr("Default page width"), tr("How wide a note's text runs. A note given its own width in its ··· menu keeps it."), ["" => tr("Standard"), "wide" => tr("Wide"), "full" => tr("Full width")]);
    pick!("appearance/title", title_size, tr("Title"), tr("The large title at the top of a note. When hidden it shows only while the caret is in it; the title and file name stay."), ["" => tr("Default@@standard"), "small" => tr("Small"), "hidden" => tr("Hidden")]);
    switch!("appearance/info", doc_info, tr("Document info"), tr("Shows when a note was created and last modified, under its title."));
    switch!("appearance/properties", doc_props, tr("Document properties"), tr("Shows a note's properties under its title; add them from Add property by the title. Off, they stay in the file."));
    row!("appearance/outline", tr("Outline@@document"), tr("Shows the headings beside the text."), Form::Pick(vec![("left".into(), tr("Left").into()), ("right".into(), tr("Right").into()), ("off".into(), tr("Off").into())]),
        |p| json!(if p.hide_outline { "off" } else if p.outline_right { "right" } else { "left" }), |p, v| { p.hide_outline = v == "off"; if v != "off" { p.outline_right = v == "right" } });

    page = "editing/typing";
    switch!("editing/backspace", backspace_to_title, tr("Backspace returns to title"), tr("Backspace at the start of the body moves to the title, joining the first paragraph to it. When off the caret stays in the body."));
    switch!("editing/spacing", cjk_spacing, tr("Space between Chinese and English"), tr("While typing, adds a space between Chinese characters and Latin letters or digits, except in code, links and formulas."));
    switch!("editing/markdown", md_shortcuts, tr("Markdown shortcuts"), tr("Typing #, -, >, ``` and a space makes a heading, list, quote or code block; **bold**, `code` and the like take their style."));
    switch!("editing/pairs", auto_pair, tr("Auto-pair brackets and quotes"), tr("Typing an opening bracket or quote adds the closing one; with text selected, it wraps the text."));
    switch!("editing/punctuation", smart_punct, tr("Smart punctuation"), tr("Straight quotes become curly ones, -- an em dash —, ... an ellipsis …; code stays as typed."));
    switch!("editing/sums", calc, tr("Work out sums"), tr("Typing = after a sum adds its answer, as in 3.14*2.5+144^0.5=. Takes + - * /, powers (a root is ^0.5 or √) and brackets; not in code."));
    pick!("editing/insert-menu", insert_menu, tr("Insert menu style"), tr("How the blocks you can insert show after “/” or the “+” beside a block: a list, or tiled in columns by kind, all at once. Typing to filter still gives one list."), ["" => tr("List"), "tiles" => tr("Tiles")]);
    switch!("editing/vim", vim, tr("Vim mode"), tr("Use Vim keys in the document: Normal, Insert and Visual modes; Esc returns to Normal. ⌘⇧J turns it on and off.").replace("⌘⇧J", crate::shortcuts::hint("workspace::ToggleVim", "⌘ + Shift + J")));
    if p.vim && !cfg!(target_os = "linux") { switch!("editing/vim-input", vim_ime, tr("Switch input method automatically"), tr("Switches to English input outside Insert mode and back when you insert.")); }
    page = "editing/new";
    let key = crate::shortcuts::hint("workspace::NewDoc", "⌘N");
    pick!("editing/quick-new", new_default, tr("Quick new (⌘N)").replace("⌘N", key), tr("What ⌘N creates; “Last used” repeats the type you last picked from the New menu.").replace("⌘N", key), ["" => tr("Last used"), "doc" => tr("Document"), "markdown" => "Markdown"]);
    page = "editing/quick";
    row!("editing/quick-folder", tr("Subfolder"), tr("Where in the quick notes folder they go, separated by /; missing folders are made. The date codes below work here too."), Form::Text, |p| json!(p.quick_note_path), |p, v| p.quick_note_path = text(v));
    row!("editing/quick-name", tr("Name format"), tr("The title a new quick note gets: YYYY year, MM month, DD day, HH hour, mm minute, ss second; text in [brackets] stays as written. Empty: untitled."), Form::Text, |p| json!(p.quick_note_name), |p, v| p.quick_note_name = text(v));
    switch!("editing/quick-empty", quick_note_drop_empty, tr("Remove empty notes on close"), tr("A quick note closed with nothing written in it goes to the Trash."));
    page = "editing/code";
    switch!("editing/wrap", code_wrap, tr("Wrap code blocks"), tr("New and pasted code blocks show long lines wrapped, as do those in Markdown files. Each block can still change it from its menu."));
    pick!("editing/indent", code_indent, tr("Code indent"), tr("What Tab puts in a code block."), ["" => tr("4 spaces"), "2" => tr("2 spaces"), "tab" => tr("Tab")]);
    page = "editing/paste";
    row!("editing/paste", tr("Pasting from other apps"), tr("Content copied from web pages and other apps keeps its headings, lists, bold and so on, or comes in as text only. Copies from MoonNotes and pictures paste as they are."),
        Form::Pick(vec![("keep".into(), tr("Keep formatting").into()), ("text".into(), tr("Text only").into())]), |p| json!(if p.paste_plain { "text" } else { "keep" }), |p, v| p.paste_plain = v == "text");
    page = "editing/print";
    if crate::printing::SUPPORTED { switch!("editing/page-numbers", page_numbers, tr("Page numbers"), tr("Printed pages and exported PDFs have their number at the bottom centre.")); }
    page = "editing/focus";
    switch!("editing/caret", smooth_caret, tr("Smooth caret"), tr("The caret slides to where it goes instead of jumping there. Not while the system is set to reduce motion."));
    switch!("editing/typewriter", typewriter, tr("Typewriter mode"), tr("The line you’re typing stays in the middle of the page."));
    switch!("editing/paragraph", paragraph_focus, tr("Paragraph focus"), tr("The paragraph you’re writing stays clear; the rest fade."));
    page = "editing/pictures";
    row!("editing/picture-width", tr("Width of new pictures"), tr("How wide a dropped, pasted or picked picture comes in. You can still drag its edges later; drag a picture to the left or right of another to put them side by side."),
        Form::Pick(["", "25", "half", "75", "fit"].into_iter().map(String::from).zip([tr("Original size"), tr("25% of the page"), tr("50% of the page"), tr("75% of the page"), tr("100% of the page")].map(String::from)).collect()),
        |p| json!(match p.image_width.as_str() { "50" => "half", "100" => "fit", w => w }), |p, v| p.image_width = text(v));
    pick!("editing/picture-side", image_align, tr("Alignment of new pictures"), tr("Where a dropped, pasted or picked picture sits. You can still change it from the picture's toolbar."), ["" => tr("Center"), "left" => tr("Left")]);
    page = "editing/comments";
    pick!("editing/comments", comment_pane, tr("Comments pane"), tr("When needed: documents don’t open the pane on their own; the Comments button in the top bar opens it. Rest the pointer on commented text for a quick look."), ["" => tr("Always"), "demand" => tr("When needed")]);
    page = "editing/spelling";
    if crate::spelling::available() {
        switch!("editing/spelling", spell_check, tr("Check spelling while typing"), tr("Misspelled words get a red wavy underline; right-click one to pick the right spelling, learn it or ignore it. Chinese, code, links, formulas, tags and file names aren’t checked."));
        if p.spell_check {
            if crate::spelling::grammar_available() { switch!("editing/grammar", grammar_check, tr("Check grammar"), tr("Grammar issues get a green wavy underline; right-click one for what’s wrong and suggestions.")); }
            let choices = crate::spelling::language_choices();
            if choices.len() > 1 { row!("editing/spelling-language", tr("Language"), "", Form::Pick(choices), |p| json!(p.spell_lang), |p, v| p.spell_lang = text(v)); }
        }
    }

    page = "drawing/pen";
    row!("drawing/weight", tr("Pen weight"), tr("The heavier it is, the calmer and straighter its lines."), Form::Slide(0., 100., 1.), |p| hundredths(p.studio.weight), |p, v| p.studio.weight = of_hundred(v));
    row!("drawing/feel", tr("Pen pressure"), format!("−100: {} · 0: {} · 100: {}", tr("Soft"), tr("Natural"), tr("Firm")), Form::Slide(-100., 100., 1.), |p| hundredths(p.studio.feel), |p, v| p.studio.feel = of_hundred(v));
    row!("drawing/from", tr("Starts at"), "", Form::Slide(0., 50., 1.), |p| hundredths(p.studio.press_from), |p, v| p.studio.press_from = of_hundred(v));
    row!("drawing/to", tr("Full at"), "", Form::Slide(30., 100., 1.), |p| hundredths(p.studio.press_to), |p, v| p.studio.press_to = of_hundred(v).max(p.studio.press_from + 0.05));
    row!("drawing/calm", tr("Pressure smoothing"), "", Form::Slide(0., 150., 1.), |p| json!(p.studio.press_calm.round() as i64), |p, v| p.studio.press_calm = v.as_f64().unwrap_or(25.) as f32);
    page = "drawing/studio";
    switch!("drawing/mouse", studio.mouse_pressure, tr("A mouse's speed makes its pressure"), "");
    switch!("drawing/snap", studio.snap, tr("Hold still to straighten a shape"), "");
    switch!("drawing/fingers", studio.finger_draws, tr("Fingers draw too"), "");
    switch!("drawing/lefty", studio.lefty, tr("Sliders at the right, for the left hand"), "");
    switch!("drawing/pin-layers", studio.pin_layers, tr("Layers stay open at the side"), "");
    switch!("drawing/pin-colours", studio.pin_colour, tr("Colours stay open at the side"), "");
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    /// Every setting takes what it says it offers, shows it afterwards, and goes back to how it came.
    #[test]
    fn each_setting_is_set_and_shown() {
        let base = Preferences { follow_foolmoon: false, vim: true, ..Preferences::default() };
        let fonts = ["Arial".to_string(), "Consolas".into()];
        let first = sheet(&base, &fonts);
        let items: Vec<Item> = first.pages.iter().flat_map(|p| p.items.clone()).filter(|i| i.key != "general/autostart").collect();
        assert!(items.len() > 45, "{}", items.len());
        for i in &items {
            assert!(i.takes(&i.value) && i.takes(&Value::Null) && !i.title.is_empty(), "{i:?}");
            assert_eq!(items.iter().filter(|o| o.key == i.key).count(), 1, "{}", i.key);
            let tries: Vec<Value> = match i.kind {
                Kind::Switch => vec![json!(true), json!(false)],
                Kind::Choice => i.choices.iter().map(|c| c.value.clone()).collect(),
                Kind::Text => vec![json!("Ay YYYY")],
                _ => { let r = i.range.unwrap(); vec![json!(r.min), json!(r.max)] }
            };
            for v in tries.iter().chain([&i.value]) {
                assert!(i.takes(v), "{} {v}", i.key);
                let mut p = base.clone();
                (rows(&base).into_iter().find(|r| r.key == i.key).unwrap().set)(&mut p, v);
                let now = rows(&p).into_iter().find(|r| r.key == i.key).map(|r| (r.get)(&p)).unwrap_or_else(|| v.clone());
                assert!(prefs::same(&now, v), "{}: {v} became {now}", i.key);
            }
        }
        // a size typed by hand is one of the choices, so it is not lost
        let own = sheet(&Preferences { line_height: "1.7".into(), ..base }, &fonts);
        let i = own.item("appearance/line-height").unwrap();
        assert!(i.takes(&json!("1.7")) && i.value == "1.7");
        // what may hold a password never leaves
        assert!(!serde_json::to_string(&sheet(&Preferences { sync_proxy: "socks5://me:secret@x:1".into(), ..Preferences::default() }, &[])).unwrap().contains("secret"));
    }
}
