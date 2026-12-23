//! The right-click menu, after Excalidraw `App.getContextMenuItems`, the
//! actions' `contextItemLabel` / `predicate`, `ContextMenu.tsx`,
//! `ContextMenu.scss` and `actions/shortcuts.ts` @ 3a317b5: the canvas menu
//! and the element menu, in upstream order, with the items we have (no
//! minimap), and view mode's two short ones. Separators collapse when
//! the items between them are all hidden, as upstream's. Looks: the app's
//! menu (`design::Popover`, `MenuItem`): the shortcut at the end, Delete
//! destructive, toggles that are on checked; a keyboard menu
//! (`Popover::keyboard`).

use super::*;
use crate::board::action::{BoardAction, Layer};
use crate::board::text::{can_bind_text, can_unbind_text, can_wrap_text_in_container};
use crate::board::actions::{can_group, can_toggle_element_lock, can_ungroup, can_unlock_all_elements, can_wrap_selection_in_frame, is_single_frame_selected, should_lock, wrap_selection_removes_frame};
use crate::board::selection::{get_selected_elements, SelectedOpts};
use crate::board::element_link::can_create_link_from_elements;
use crate::board::hyperlink::{LinkLabel, can_edit_link, get_context_menu_label};
use crate::settings::tr;
use crate::design::{MenuItem, MenuSeparator, Popover};

enum Item { Sep, Row(&'static str, Option<String>, BoardAction, bool) }

fn row(label: &'static str, k: Option<&str>, a: BoardAction) -> Item { Item::Row(label, k.map(shortcut), a, false) }

/// `actionCopyAsPng`, `actionCopyAsSvg`, then `copyText` when the selection
/// (labels included) has text.
fn pictures(text: bool) -> Vec<Item> {
    let mut v = vec![row(tr("Copy to clipboard as PNG"), Some("Shift+Alt+C"), BoardAction::CopyAsPng), row(tr("Copy to clipboard as SVG"), None, BoardAction::CopyAsSvg)];
    if text { v.push(row(tr("Copy to clipboard as text"), None, BoardAction::CopyText)); }
    v
}

/// `labels.link.*`, as `getContextMenuLabel` picks.
pub(crate) fn link_label(l: LinkLabel) -> &'static str {
    match l { LinkLabel::Create => tr("Add link"), LinkLabel::Edit => tr("Edit link"), LinkLabel::EditEmbed => tr("Edit embeddable link") }
}

pub(crate) fn render(me: &BoardView, _window: &mut Window, cx: &mut Context<BoardView>) -> Option<AnyElement> {
    let (pos, on_element) = me.context_menu()?;
    let (a, elements) = (me.app_state(), me.elements());
    let selected = get_selected_elements(elements, &a.selected_element_ids, SelectedOpts::default());
    let mac = cfg!(target_os = "macos");
    let has_text = get_selected_elements(elements, &a.selected_element_ids, SelectedOpts { include_bound_text_element: true, ..Default::default() }).iter().any(|e| e.is_text());
    // the switches at the canvas menu's end (`actionToggleZenMode`, `actionToggleViewMode`, `actionToggleStats`)
    let modes = || [
        Item::Row(tr("Zen mode"), Some(shortcut("Alt+Z")), BoardAction::ToggleZenMode, a.zen_mode_enabled),
        Item::Row(tr("View mode"), Some(shortcut("Alt+R")), BoardAction::ToggleViewMode, a.view_mode_enabled),
        Item::Row(tr("Canvas & Shape properties"), Some(shortcut("Alt+/")), BoardAction::ToggleStats, a.stats.open)];
    let grid = || Item::Row(tr("Toggle grid"), Some(shortcut("CtrlOrCmd+'")), BoardAction::ToggleGrid, a.grid_mode_enabled);
    let items: Vec<Item> = if a.view_mode_enabled {
        // view mode: the copies, and on the canvas the view's switches
        let mut v = vec![];
        if on_element { v.push(row(tr("Copy"), Some("CtrlOrCmd+C"), BoardAction::Copy)); }
        if on_element || elements.iter().any(|e| !e.is_deleted) { v.extend(pictures(on_element && has_text)); }
        if !on_element { v.push(grid()); v.extend(modes()); }
        v
    } else if !on_element {
        let mut v = vec![row(tr("Paste"), Some("CtrlOrCmd+V"), BoardAction::Paste), Item::Sep];
        if elements.iter().any(|e| !e.is_deleted) { v.extend(pictures(has_text)); }
        v.extend([Item::Sep, row(tr("Select all"), Some("CtrlOrCmd+A"), BoardAction::SelectAll)]);
        if can_unlock_all_elements(elements, a) { v.push(row(tr("Unlock all"), None, BoardAction::UnlockAll)); }
        v.extend([Item::Sep, grid(),
            Item::Row(tr("Snap to objects"), Some(shortcut("Alt+S")), BoardAction::ToggleSnap, a.objects_snap_mode_enabled),
            Item::Row(tr("Arrow binding"), None, BoardAction::ToggleArrowBinding, a.binding_preference),
            Item::Row(tr("Snap to midpoints"), None, BoardAction::ToggleMidpointSnapping, a.is_midpoint_snapping_enabled)]);
        v.extend(modes());
        v
    } else {
        let single_linear = selected.len() == 1 && selected[0].is_linear() && !selected[0].is_elbow_arrow();
        let editing_line = a.selected_linear_element.as_ref().is_some_and(|l| l.is_editing);
        let line_label = if selected.first().is_some_and(|e| e.is_arrow()) { tr("Edit arrow") } else { tr("Edit line") };
        let lock = should_lock(&selected);
        let mut v = vec![Item::Sep,
            row(tr("Cut"), Some("CtrlOrCmd+X"), BoardAction::Cut),
            row(tr("Copy"), Some("CtrlOrCmd+C"), BoardAction::Copy),
            row(tr("Paste"), Some("CtrlOrCmd+V"), BoardAction::Paste),
            Item::Sep];
        if is_single_frame_selected(elements, a) {
            v.push(row(tr("Select all elements in frame"), None, BoardAction::SelectAllInFrame));
            v.push(row(tr("Remove all elements from frame"), None, BoardAction::RemoveFromFrame));
        }
        if can_wrap_selection_in_frame(elements, a) {
            // all of a frame's children: the action unwraps (`labels.removeFrame`)
            let label = if wrap_selection_removes_frame(elements, a) { tr("Remove frame") } else { tr("Wrap selection in frame") };
            v.push(row(label, None, BoardAction::FrameFromSelection));
        }
        v.push(Item::Sep);
        if a.cropping_element_id.is_none() && selected.len() == 1 && selected[0].is_image() { v.push(row(tr("Crop image"), None, BoardAction::ToggleCrop)); }
        v.push(Item::Sep);
        v.extend(pictures(has_text));
        v.extend([Item::Sep,
            row(tr("Copy styles"), Some("CtrlOrCmd+Alt+C"), BoardAction::CopyStyles),
            row(tr("Paste styles"), Some("CtrlOrCmd+Alt+V"), BoardAction::PasteStyles),
            Item::Sep]);
        if can_group(elements, a) { v.push(row(tr("Group selection"), Some("CtrlOrCmd+G"), BoardAction::Group)); }
        // `actionTextAutoResize`, `actionUnbindText`, `actionBindText`, `actionWrapTextInContainer`
        if let [t] = selected.as_slice() && t.text().is_some_and(|d| !d.auto_resize) { v.push(row(tr("Enable text auto-resizing"), None, BoardAction::TextAutoResize)); }
        if can_unbind_text(&selected) { v.push(row(tr("Unbind text"), None, BoardAction::UnbindText)); }
        if can_bind_text(&selected, &me.scene) { v.push(row(tr("Bind text to the container"), None, BoardAction::BindText)); }
        if !selected.is_empty() && can_wrap_text_in_container(&selected) { v.push(row(tr("Wrap text in a container"), None, BoardAction::WrapTextInContainer)); }
        if can_ungroup(a) { v.push(row(tr("Ungroup selection"), Some("CtrlOrCmd+Shift+G"), BoardAction::Ungroup)); }
        // `actionAddToLibrary` (no predicate: refused with a toast for images and embeds)
        v.extend([Item::Sep, row(tr("Add to library"), None, BoardAction::AddToLibrary)]);
        v.extend([
            row(tr("Send backward"), Some("CtrlOrCmd+["), BoardAction::Layer(Layer::Backward)),
            row(tr("Bring forward"), Some("CtrlOrCmd+]"), BoardAction::Layer(Layer::Forward)),
            row(tr("Send to back"), Some(if mac { "CtrlOrCmd+Alt+[" } else { "CtrlOrCmd+Shift+[" }), BoardAction::Layer(Layer::Back)),
            row(tr("Bring to front"), Some(if mac { "CtrlOrCmd+Alt+]" } else { "CtrlOrCmd+Shift+]" }), BoardAction::Layer(Layer::Front)),
            Item::Sep,
            row(tr("Flip horizontal"), Some("Shift+H"), BoardAction::FlipHorizontal),
            row(tr("Flip vertical"), Some("Shift+V"), BoardAction::FlipVertical),
            Item::Sep]);
        // `actionToggleLinearEditor`'s predicate: not while editing
        if single_linear && !editing_line { v.push(row(line_label, None, BoardAction::ToggleLinearEditor)); }
        // `actionLink` (its label as `getContextMenuLabel`), `actionCopyElementLink`
        v.push(Item::Sep);
        if can_edit_link(&selected) { v.push(row(link_label(get_context_menu_label(&selected)), Some("CtrlOrCmd+K"), BoardAction::Link)); }
        if can_create_link_from_elements(&selected) { v.push(row(tr("Copy link to object"), None, BoardAction::CopyElementLink)); }
        v.extend([Item::Sep, row(tr("Duplicate"), Some("CtrlOrCmd+D"), BoardAction::Duplicate)]);
        if can_toggle_element_lock(elements, a) { v.push(row(if lock { tr("Lock") } else { tr("Unlock") }, Some("CtrlOrCmd+Shift+L"), BoardAction::ToggleLock)); }
        v.extend([Item::Sep, row(tr("Delete"), Some("Delete"), BoardAction::Delete)]);
        v
    };

    // a keyboard menu: opened by the pointer it takes the keys from the board (↓ to the first row,
    // the arrows, ↩, Esc), and gives them back once shut (`focus::restore`), so V, R … work again
    let board = cx.entity().downgrade();
    let mut menu = eat(Popover::new("board-context-menu").menu().w(px(crate::design::menu_w::SM)))
        .keyboard(move |_, cx| { let _ = board.update(cx, |me, cx| me.close_context_menu(cx)); })
        .on_mouse_down_out(cx.listener(|me, _, _, cx| me.close_context_menu(cx)));
    let (mut pending_sep, mut any) = (false, false);
    for (i, it) in items.into_iter().enumerate() {
        match it {
            Item::Sep => pending_sep = any,
            Item::Row(label, k, act, checked) => {
                if pending_sep { menu = menu.child(MenuSeparator::new()); pending_sep = false; }
                any = true;
                let danger = act == BoardAction::Delete;
                menu = menu.child(MenuItem::new(("board-cm", i)).label(label).destructive(danger)
                    .when_some(k, |d, k| d.shortcut(k))
                    .when(checked, |d| d.checked(true))
                    .on_click(cx.listener(move |me, _, window, cx| { me.close_context_menu(cx); me.run(act.clone(), window, cx) })));
            }
        }
    }
    Some(deferred(anchored().position(pos).snap_to_window_with_margin(crate::design::menu::margin()).child(menu)).with_priority(4).into_any_element())
}
