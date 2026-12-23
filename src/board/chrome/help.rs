//! The help dialog and the clear-canvas confirmation, after Excalidraw
//! `HelpDialog.tsx`, `ConfirmDialog.tsx`, `Dialog.tsx` / `Modal.tsx` @
//! 3a317b5: "Help" over "Keyboard shortcuts" in three groups (tools, view,
//! editor; two columns), each row a label and its keys with "or" between.
//! Looks: a `design::Dialog` (closable, 960 wide, its body scrolling) over the
//! board's `scrim()`, each group a `Card` of rows parted by `Separator`s, the
//! keys `design::Kbd`s in an `Item`; the confirmation `Dialog::alert` with
//! outline Cancel and destructive Confirm. Both hold the keyboard while open
//! (`Dialog::keys`: Tab stays inside, Esc closes); the confirmation's focus
//! starts on Cancel, so ↩ cancels (Radix's AlertDialog, as the app's other
//! destructive confirmations).
//! Differs: no header links (docs, blog, GitHub, YouTube); only the
//! shortcuts the board has, plus Exit board (Esc). Like upstream it leaves out
//! ⇧3 (zoom to fit the selection), ⌥H / ⌥V (distribute) and X (the pen),
//! which work all the same.

use super::*;
use crate::board::action::{BoardAction, Tool};
use crate::design::{Button, Card, Dialog, DialogFocus, Item, Kbd, Separator};
use crate::settings::tr;

/// A row: the label and its alternatives, each a `+`-joined key list
/// (`getShortcutKey` already applied); `and` joins them without "or".
struct Row(&'static str, Vec<String>, bool);

fn r(label: &'static str, keys: &[&str]) -> Row { Row(label, keys.iter().map(|k| shortcut(k)).collect(), false) }

fn tools() -> Vec<Row> {
    use super::toolbar::tool_label;
    let click = tr("click");
    let mut v: Vec<Row> = [(Tool::Hand, "H", None), (Tool::Selection, "V", Some("1")), (Tool::Rectangle, "R", Some("2")), (Tool::Diamond, "D", Some("3")), (Tool::Ellipse, "O", Some("4")),
        (Tool::Arrow, "A", Some("5")), (Tool::Line, "L", Some("6")), (Tool::FreeDraw, "P", Some("7")), (Tool::Text, "T", Some("8")), (Tool::StickyNote, "N", None), (Tool::Image, "9", None),
        (Tool::Eraser, "E", Some("0")), (Tool::Frame, "F", None), (Tool::Laser, "K", None), (Tool::BucketFill, "B", None)]
        .into_iter().map(|(t, k, n)| Row(tool_label(t), std::iter::once(k.to_string()).chain(n.map(str::to_string)).collect(), false)).collect();
    // draw to shape (upstream's dialog doesn't list its ⇧X)
    v.push(r(tool_label(Tool::Autoshape), &["Shift+X"]));
    v.extend([
        r(tr("Pick color from canvas"), &["I", "Shift+S", "Shift+G"]),
        r(tr("Edit line/arrow points"), &["CtrlOrCmd+Enter"]),
        r(tr("Edit text / add label"), &["Enter"]),
        r(tr("Add new line (text editor)"), &["Enter", "Shift+Enter"]),
        r(tr("Finish editing (text editor)"), &["Esc", "CtrlOrCmd+Enter"]),
        Row(tr("Curved arrow"), vec!["A".into(), click.into(), click.into(), click.into()], true),
        Row(tr("Curved line"), vec!["L".into(), click.into(), click.into(), click.into()], true),
        Row(tr("Crop image"), vec![tr("double-click").into(), shortcut("Enter")], false),
        r(tr("Finish image cropping"), &["Enter", "Esc"]),
        r(tr("Keep selected tool active after drawing"), &["Q"]),
        r(tr("Prevent arrow binding"), &["CtrlOrCmd"]),
        r(tr("Toggle shape type"), &["Tab", "Shift+Tab"]),
    ]);
    v
}

fn view() -> Vec<Row> {
    vec![
        r(tr("Zoom in"), &["CtrlOrCmd++"]),
        r(tr("Zoom out"), &["CtrlOrCmd+-"]),
        r(tr("Reset zoom"), &["CtrlOrCmd+0"]),
        r(tr("Zoom to fit all elements"), &["Shift+1"]),
        r(tr("Zoom to selection"), &["Shift+2"]),
        Row(tr("Move page up/down"), vec!["PgUp/PgDn".into()], false),
        Row(tr("Move page left/right"), vec![shortcut("Shift+PgUp/PgDn")], false),
        r(tr("Zen mode"), &["Alt+Z"]),
        r(tr("Snap to objects"), &["Alt+S"]),
        r(tr("Toggle grid"), &["CtrlOrCmd+'"]),
        r(tr("View mode"), &["Alt+R"]),
        r(tr("Toggle light/dark theme"), &["Alt+Shift+D"]),
        r(tr("Canvas & Shape properties"), &["Alt+/"]),
        r(tr("Find on canvas"), &["CtrlOrCmd+F"]),
        r(tr("Command palette"), &["CtrlOrCmd+/", "CtrlOrCmd+Shift+P"]),
        r(tr("Exit board"), &["Esc"]),
    ]
}

fn editor() -> Vec<Row> {
    let (click, drag) = (tr("click"), tr("drag"));
    let with = |m: &str, s: &str| shortcut(&format!("{m}+{s}"));
    let mac = cfg!(target_os = "macos");
    vec![
        Row(tr("Create a flowchart from a generic element"), vec![shortcut("CtrlOrCmd+Arrow Key")], false),
        Row(tr("Navigate a flowchart"), vec![shortcut("Alt+Arrow Key")], false),
        Row(tr("Move canvas"), vec![with("Space", drag), with("Wheel", drag)], false),
        r(tr("Reset the canvas"), &["CtrlOrCmd+Delete"]),
        r(tr("Delete"), &["Delete"]),
        r(tr("Cut"), &["CtrlOrCmd+X"]),
        r(tr("Copy"), &["CtrlOrCmd+C"]),
        r(tr("Paste"), &["CtrlOrCmd+V"]),
        r(tr("Paste as plaintext"), &["CtrlOrCmd+Shift+V"]),
        r(tr("Select all"), &["CtrlOrCmd+A"]),
        Row(tr("Add element to selection"), vec![with("Shift", click)], false),
        Row(tr("Deep select"), vec![with("CtrlOrCmd", click)], false),
        Row(tr("Deep select within box, and prevent dragging"), vec![with("CtrlOrCmd", drag)], false),
        r(tr("Copy to clipboard as PNG"), &["Shift+Alt+C"]),
        r(tr("Export image"), &["CtrlOrCmd+Shift+E"]),
        r(tr("Save to..."), &["CtrlOrCmd+Shift+S"]),
        r(tr("Copy styles"), &["CtrlOrCmd+Alt+C"]),
        r(tr("Paste styles"), &["CtrlOrCmd+Alt+V"]),
        r(tr("Send to back"), &[if mac { "CtrlOrCmd+Alt+[" } else { "CtrlOrCmd+Shift+[" }]),
        r(tr("Bring to front"), &[if mac { "CtrlOrCmd+Alt+]" } else { "CtrlOrCmd+Shift+]" }]),
        r(tr("Send backward"), &["CtrlOrCmd+["]),
        r(tr("Bring forward"), &["CtrlOrCmd+]"]),
        r(tr("Align top"), &["CtrlOrCmd+Shift+Up"]),
        r(tr("Align bottom"), &["CtrlOrCmd+Shift+Down"]),
        r(tr("Align left"), &["CtrlOrCmd+Shift+Left"]),
        r(tr("Align right"), &["CtrlOrCmd+Shift+Right"]),
        Row(tr("Duplicate"), vec![shortcut("CtrlOrCmd+D"), with("Alt", drag)], false),
        r(tr("Lock/unlock selection"), &["CtrlOrCmd+Shift+L"]),
        r(tr("Undo"), &["CtrlOrCmd+Z"]),
        r(tr("Redo"), if mac { &["CtrlOrCmd+Shift+Z"] } else { &["CtrlOrCmd+Y", "CtrlOrCmd+Shift+Z"] }),
        r(tr("Group selection"), &["CtrlOrCmd+G"]),
        r(tr("Ungroup selection"), &["CtrlOrCmd+Shift+G"]),
        r(tr("Wrap or unwrap selection"), &["W"]),
        r(tr("Flip horizontal"), &["Shift+H"]),
        r(tr("Flip vertical"), &["Shift+V"]),
        r(tr("Show stroke color picker"), &["S"]),
        r(tr("Show background color picker"), &["G"]),
        r(tr("Show font picker"), &["Shift+F"]),
        r(tr("Decrease font size"), &["CtrlOrCmd+Shift+<"]),
        r(tr("Increase font size"), &["CtrlOrCmd+Shift+>"]),
    ]
}

/// A key cap: one letter upper case.
fn key(k: &str) -> Kbd { Kbd::new(if k.chars().count() == 1 { k.to_uppercase() } else { k.to_string() }) }

/// `ShortcutIsland`: the caption over a card of rows.
fn island_rows(caption: &'static str, rows: Vec<Row>) -> Div {
    let g = design::geo();
    let mut list = Card::new(caption);
    let n = rows.len();
    for (i, Row(label, alts, and)) in rows.into_iter().enumerate() {
        let mut keys = div().flex_none().flex().items_center().gap(px(4.));
        for (j, alt) in alts.iter().enumerate() {
            if j > 0 && !and { keys = keys.child(div().text_size(px(g.text_xs)).text_color(design::color::muted_foreground()).child(tr("or"))); }
            // `split("+")`, keeping a trailing "+" key ("Cmd++")
            let parts: Vec<String> = if let Some(s) = alt.strip_suffix("++") { s.split('+').map(str::to_string).chain(std::iter::once("+".to_string())).collect() } else { alt.split('+').map(str::to_string).collect() };
            for p in parts { keys = keys.child(key(&p)); }
        }
        // a long label wraps, the keys keep their room (a narrow board, English)
        // (compact: upstream's rows, not a settings card's)
        list = list.child(Item::new(label).min_h(px(36.)).px(px(12.)).py(px(6.)).gap(px(8.)).child(keys));
        if i + 1 < n { list = list.child(Separator::new()); }
    }
    div().flex().flex_col().gap(px(g.label_gap)).child(div().text_color(design::color::muted_foreground()).child(caption)).child(list)
}

/// The scrim over the board and the dialog in it; a press outside closes a dialog but not an
/// alert (`outside`: Radix's AlertDialog closes by its buttons and Esc only).
pub(super) fn modal(id: &'static str, dialog: Dialog, outside: bool, on_close: impl Fn(&mut BoardView, &mut Context<BoardView>) + 'static, cx: &mut Context<BoardView>) -> impl IntoElement {
    deferred(design::scrim().id((id, 1usize)).occlude().p(px(40.))
        .on_mouse_down(MouseButton::Left, cx.listener(move |me, _, _, cx| { if outside { on_close(me, cx) } else { cx.stop_propagation() } }))
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_scroll(|_, _, cx| cx.stop_propagation())
        .child(dialog.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).on_scroll(|_, _, cx| cx.stop_propagation()))).with_priority(5)
}

pub(crate) fn render(focus: &DialogFocus, window: &mut Window, cx: &mut Context<BoardView>) -> impl IntoElement {
    let wide = window.viewport_size().width >= px(1024.);
    let islands = if wide {
        div().flex().items_start().gap(px(24.))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(24.)).child(island_rows(tr("Tools"), tools())).child(island_rows(tr("View"), view())))
            .child(div().flex_1().min_w_0().child(island_rows(tr("Editor"), editor())))
    } else {
        div().flex().flex_col().gap(px(24.)).child(island_rows(tr("Tools"), tools())).child(island_rows(tr("View"), view())).child(island_rows(tr("Editor"), editor()))
    };
    let handle = design::scroll::handle("board-help");
    // as tall as it is, up to what the window leaves; the rest scrolls
    let body = design::scroll::make_room(div().id("board-help-body").flex_initial().min_h_0().overflow_y_scroll().track_scroll(&handle).child(islands)
        .child(design::scroll::bar("board-help", &handle, 0.)), "board-help", 0.);
    let board = cx.entity().downgrade();
    let dialog = Dialog::new("board-help-dialog").title(tr("Help")).description(tr("Keyboard shortcuts"))
        .keys(focus, move |_, cx| { let _ = board.update(cx, |me, cx| me.set_help_open(false, cx)); }, None::<fn(&mut Window, &mut App)>)
        .closable(cx.listener(|me, _, _, cx| me.set_help_open(false, cx))).w(px(960.)).max_w_full().max_h_full().child(body);
    modal("board-help-dialog", dialog, true, |me, cx| me.set_help_open(false, cx), cx)
}

/// `ConfirmDialog` for `actionClearCanvas`: the question, then Cancel and
/// Confirm (destructive).
pub(crate) fn clear_canvas(focus: &DialogFocus, _window: &mut Window, cx: &mut Context<BoardView>) -> impl IntoElement {
    let footer = div().flex().justify_end().gap(px(8.))
        .child(Button::outline("board-clear-cancel").label(tr("Cancel")).autofocus().on_click(cx.listener(|_, _, _, cx| set_pop(None, cx))))
        .child(Button::destructive("board-clear-confirm").label(tr("Confirm")).on_click(cx.listener(|me, _, window, cx| { set_pop(None, cx); me.run(BoardAction::ClearCanvas, window, cx) })));
    let dialog = Dialog::alert("board-clear-dialog").title(tr("Clear canvas")).description(tr("This will clear the whole canvas. Are you sure?")).footer(footer)
        .keys(focus, close_pop(cx), None::<fn(&mut Window, &mut App)>);
    modal("board-clear-dialog", dialog, false, |_, cx| set_pop(None, cx), cx)
}
