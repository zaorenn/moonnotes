//! The chrome around the view: the bar (the views, the tools), in the table Search, the bar for ticked rows, and every menu
//! that is a plain list (field, cell, view, table, Summary, more). Forms and
//! panels are `fields` and `panels`; cell editors are `editors`.

use super::style::*;
use super::*;
use crate::ui::{ui_text, TipExt};

fn label(s: &str) -> String { crate::settings::label(s) }

/// The tools of a view as icons (a set one blue with its count), each with its tip:
/// Add record when `add`, then Fields, Filter, Group, Sort, Line height and Color.
fn tool_icons(v: &TableView, t: &Table, view: &View, add: bool, cx: &Context<TableView>) -> Div {
    let o = &view.opts;
    let hidden = o.hidden.iter().filter(|f| t.field(**f).is_some()).count();
    let mut tools: Vec<(&'static str, &'static str, &'static str, usize, panels::Kind)> = vec![
        ("tb-t-fields", "view-settings", "Fields", hidden, panels::Kind::Fields), ("tb-t-filter", "text-search", "Filter", o.filter.conds.len(), panels::Kind::Filter),
        ("tb-t-group", "view-list", "Group", o.groups.len(), panels::Kind::Group), ("tb-t-sort", "sort-down", "Sort", o.sorts.len(), panels::Kind::Sort)];
    tools.push(("tb-t-height", "list", "Row height", 0, panels::Kind::RowHeight));
    tools.push(("tb-t-color", "palette", "Color@@condition", o.colors.len(), panels::Kind::Color));
    // the pane's bar (`add`) has room to name its main tools; a page's one line keeps to icons
    let named = |id: &str| add && matches!(id, "tb-t-fields" | "tb-t-filter" | "tb-t-group" | "tb-t-sort" | "tb-t-height" | "tb-t-color");
    let mut row = div().flex_none().flex().items_center().gap(px(4.));
    for (id, glyph, tip, n, kind) in tools {
        let b = if named(id) {
            let name = crate::settings::label(tip);
            crate::design::Button::ghost(id).icon(glyph).has_popup().selected(n > 0).label(if n > 0 { format!("{name} {n}") } else { name.to_string() })
        } else { tool_btn(id, glyph, n).tip_above(crate::settings::text(tip), None) };
        // hung from the button (at the bar's right: its right edges lined up), its height kept to the window
        // pressed again while its panel is open, it shuts it (Radix's trigger toggles)
        let was = v.popup_open_from(id);
        row = row.child(b.relative().child(v.anchor(id))
            .on_click(cx.listener(move |v, _, window, cx| if was { v.close_popup(window, cx) } else { v.hang_popup(id, crate::design::Align::End, |v, pos| panels::open(v, kind, pos, window, cx)) })));
    }
    row
}

/// A square tool of the bar (`design::Button`, ghost, 28); `off` greys it out and makes it inert.
fn icon_button(id: &'static str, glyph: &'static str, off: bool) -> crate::design::Button { crate::design::Button::ghost(id).icon(glyph).disabled(off) }

/// A file is one table with one view: the pane's chrome is one line. Left, Add record; right, Undo and
/// Redo, the view's tools (Fields … Color), in the table Search, the 「…」 menu (and, for a page's table opened
/// full, back to the page).
pub(crate) fn bar(v: &TableView, t: &Table, view: &View, cx: &Context<TableView>) -> AnyElement {
    let (can_undo, can_redo) = { let d = &v.state.read(cx).doc; (d.can_undo(), d.can_redo()) };
    let divider = || div().flex_none().w(px(1.)).h(px(16.)).mx(px(4.)).bg(line());
    let more_open = v.popup_open_from("tb-more");
    let left = crate::design::Button::ghost("tb-add").icon("plus").label(crate::settings::label("Add record")).on_click(cx.listener(|v, _, window, cx| v.add_record(None, window, cx)));
    let right = div().flex_none().flex().items_center().gap(px(4.))
        .child(icon_button("tb-undo", "undo", !can_undo).on_click(cx.listener(|v, _, _, cx| v.undo(cx))))
        .child(icon_button("tb-redo", "redo", !can_redo).on_click(cx.listener(|v, _, _, cx| v.redo(cx))))
        .child(divider())
        .child(tool_icons(v, t, view, true, cx))
        .child(divider())
        .child(icon_button("tb-find", "search", false).on_click(cx.listener(|v, _, window, cx| v.open_find(window, cx))))
        .child(icon_button("tb-more", "ellipsis", false).has_popup().relative().child(v.anchor("tb-more")).on_click(cx.listener(move |v, _, window, cx| if more_open { v.close_popup(window, cx) } else { v.hang_popup("tb-more", crate::design::Align::End, |v, pos| v.open_popup(pos, Popup::More, cx)) })))
        .when(!v.standalone, |d| d.child(icon_button("tb-collapse", "x", false).tip_above(crate::settings::text("Exit full screen"), None).on_click(cx.listener(|_, _, _, cx| cx.emit(TableEvent::Close)))));
    div().id("tb-bar").flex_none().h(px(BAR_H)).flex().items_center().justify_between().gap(px(8.)).px(px(12.)).border_b_1().border_color(line())
        .child(left).child(right)
        .into_any_element()
}

/// A table in a page: one line. Left, the data table's mark and its name (a library file's name, or the
/// table's for one made inside the page, which can be renamed here); right, while the pointer is over the
/// block (or a panel of theirs is open), the tools as icons and Full screen.
pub(crate) fn inline_header(v: &TableView, t: &Table, view: &View, cx: &Context<TableView>) -> AnyElement {
    let o = &view.opts;
    let tid = t.id;
    // a library file goes by its name (rename it in the sidebar); one made inside a page sits in .assets under an id, and goes by its table's
    let (name, own) = { let p = &v.state.read(cx).path; if p.components().any(|c| c.as_os_str() == ".assets") { (t.name.clone(), true) } else { (p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), false) } };
    let renaming = matches!(v.rename, Some(Rename::Table(id)) if id == tid);
    let left = div().flex_none().flex().items_center().gap(px(6.)).px(px(4.)).group("tb-in-name")
        .child(img("illus/kinds/datatable.svg").flex_none().size(px(16.)))
        .child(if renaming { rename_box(v, cx).into_any_element() } else {
            div().id("tb-in-name").max_w(px(260.)).h(px(28.)).flex().items_center().overflow_hidden().whitespace_nowrap().text_ellipsis().font_weight(FontWeight::MEDIUM).child(ui_text(name))
                .when(own, |d| d.cursor_text().on_click(cx.listener(move |v, ev: &ClickEvent, window, cx| if ev.click_count() >= 2 { v.begin_rename(Rename::Table(tid), window, cx); })))
                .into_any_element() })
        .when(own && !renaming, |d| d.child(div().id("tb-in-rename").flex_none().size(px(24.)).rounded(px(4.)).flex().items_center().justify_center().cursor_control()
            .invisible().group_hover("tb-in-name", |s| s.visible()).hover(|s| s.bg(Theme::fill_hover()))
            .child(icon("pen-line", 14., Theme::text_caption())).tip_above(crate::settings::text("Rename"), None)
            .on_click(cx.listener(move |v, _, window, cx| v.begin_rename(Rename::Table(tid), window, cx)))));
    let open = v.popup.is_some();
    let right = div().flex_none().flex().items_center().gap(px(4.)).when(!open, |d| d.invisible().group_hover("tb-block", |s| s.visible()))
        .child(tool_icons(v, t, view, false, cx))
        .child(div().flex_none().w(px(1.)).h(px(16.)).mx(px(4.)).bg(line()))
        .child(icon_button("tb-in-full", "maximize", false).tip_above(crate::settings::text("Full screen"), None).on_click(cx.listener(|_, _, _, cx| cx.emit(TableEvent::Expand))));
    // an active filter / sort / group shows even at rest: the rows are not all there
    let hint = (!open && (!o.filter.conds.is_empty() || !o.sorts.is_empty() || !o.groups.is_empty())).then(|| div().flex_none().group_hover("tb-block", |s| s.invisible())
        .size(px(6.)).rounded_full().bg(crate::design::color::foreground()));
    // the dot sits where the tools will appear, at the right end
    div().id("tb-inline-head").flex_none().h(px(INLINE_HEAD_H)).flex().items_center().justify_between()
        .child(left).child(div().relative().flex_none().flex().items_center().child(right).children(hint.map(|h| div().absolute().right(px(4.)).top(px(11.)).child(h))))
        .into_any_element()
}

/// The rename box: the name, all of it selected, in `rename_frame`.
pub(crate) fn rename_box(v: &TableView, cx: &Context<TableView>) -> Div {
    rename_frame(div().flex_none().w(px(160.)).h(px(28.)).px(px(8.)), cx).child(div().flex_1().child(v.aux.clone()))
}

/// The edge of a rename box: a ring drawn as two shadows (a 1pt line and a faint halo) rather than a
/// border, so a box that lands on half a pixel in a page shows the same weight on all four sides.
/// A press anywhere outside it keeps the name typed and ends renaming.
fn rename_frame(d: Div, cx: &Context<TableView>) -> Div {
    let ring = |a: f32, spread: f32, blur: f32| { let mut c = Theme::primary(); c.a = a; BoxShadow { color: c, offset: point(px(0.), px(0.)), blur_radius: px(blur), spread_radius: px(spread), inset: false } };
    d.flex().items_center().rounded(px(crate::design::geo().tool_r)).bg(Theme::bg_body()).shadow(vec![ring(0.9, 1., 0.5), ring(0.15, 3., 1.)])
        .on_mouse_down_out(cx.listener(|v, _, _, cx| v.finish_rename(true, cx)))
}


/// in the table Search: a box at the top right of the view, with the match count and ‹ ›.
pub(crate) fn find_bar(v: &TableView, cx: &Context<TableView>) -> Option<AnyElement> {
    let f = v.find.as_ref()?;
    let n = f.hits.len();
    let empty = v.find_input.read(cx).text.is_empty();
    let step = |id: &'static str, glyph: &'static str, by: i32| mini_btn(id, glyph).on_click(cx.listener(move |v, _, _, cx| v.find_step(by, cx)));
    Some(div().absolute().top(px(8.)).right(px(16.)).child(crate::design::Popover::new("tb-findbar").occlude().h(px(40.)).w(px(320.)).px(px(10.)).flex().items_center().gap(px(6.))
        .child(icon("search", 14., Theme::text_placeholder()))
        .child(div().flex_1().min_w_0().child(v.find_input.clone()))
        .child(div().flex_none().text_size(px(12.)).text_color(Theme::text_caption()).child(if empty { String::new() } else if n == 0 { label("No results") } else { format!("{}/{n}", f.at + 1) }))
        .child(step("tb-find-prev", "chevron-left", -1)).child(step("tb-find-next", "chevron-right", 1))
        .child(mini_btn("tb-find-close", "x").on_click(cx.listener(|v, _, window, cx| v.close_find(window, cx))))).into_any_element())
}

/// Rows are ticked: how many, and what can be done with them. In an agent's panel also cells or
/// columns picked, with Ask Codex at the right end (`crate::agent_panel`; the desktop has none).
pub(crate) fn selection_bar(v: &TableView, t: &Table, cx: &Context<TableView>) -> Option<AnyElement> {
    let n = v.rows_sel.len();
    let agent = crate::agent_panel::available();
    let ask = || crate::agent_panel::ask_button("tb-sel-ask", crate::agent_panel::host_name()).on_click(cx.listener(|v, _, _, cx| if let Some(p) = ask_pick(v, cx) { cx.emit(TableEvent::Ask(p)); }));
    let sep = || div().w(px(1.)).h(px(16.)).bg(Theme::line_divider());
    if n == 0 {
        if !agent { return None; }
        // cells or columns picked: what they are, and Ask Codex
        let what = if !v.col_sel.is_empty() { let k = v.col_sel.len(); crate::localized_count!(k, "{k} column selected", "{k} columns selected") } else {
            let k = t.view(v.view).map_or(0, |view| v.sel_cells(t, &v.cols(t, view)).iter().map(Vec::len).sum::<usize>());
            if k < 2 { return None; }
            crate::localized_count!(k, "{k} cell selected", "{k} cells selected")
        };
        return Some(div().absolute().bottom(px(16.)).left_0().right_0().flex().justify_center().child(crate::agent_panel::table_ask_bar("tb-cellbar", what, ask())).into_any_element());
    }
    let btn = |id: &'static str, glyph: &'static str, text: &str, danger: bool| ghost_btn(id, glyph, label(text)).variant(if danger { crate::design::ButtonVariant::Destructive } else { crate::design::ButtonVariant::Ghost });
    Some(div().absolute().bottom(px(16.)).left_0().right_0().flex().justify_center().child(crate::design::Popover::new("tb-selbar").occlude().h(px(44.)).px(px(12.)).flex().items_center().gap(px(8.))
        .child(div().text_color(Theme::text()).child(crate::localized_count!(n, "{n} record selected", "{n} records selected")))
        .child(sep())
        .child(btn("tb-sel-dup", "copy", "Duplicate", false).on_click(cx.listener(|v, _, _, cx| { let (tid, ids) = (v.table, v.rows_sel.iter().copied().collect::<Vec<_>>()); v.edit(cx, |d| d.duplicate_records(tid, &ids)); })))
        .child(btn("tb-sel-del", "bin", "Delete", true).on_click(cx.listener(|v, _, window, cx| delete_rows(v, window, cx))))
        .child(btn("tb-sel-none", "x", "Deselect", false).on_click(cx.listener(|v, _, _, cx| { v.rows_sel.clear(); cx.notify(); })))
        .when(agent, |d| d.child(sep()).child(ask()))).into_any_element())
}

/// The selection as Ask Codex quotes it (`agent_panel::TablePick`): ticked rows with the columns in
/// sight, else the columns picked down every row of the view, else the cell range.
pub(crate) fn ask_pick(v: &TableView, cx: &App) -> Option<crate::agent_panel::TablePick> {
    let st = v.state.read(cx);
    let base = &st.doc.base;
    let t = base.table(v.table)?;
    let view = t.view(v.view)?;
    let cols = v.cols(t, view);
    let show = |r: RecId, f: FieldId| t.record(r).zip(t.field(f)).map(|(r, f)| field::display_in(base, f, r.get(f.id))).unwrap_or_default();
    let name = |f: &FieldId| t.field(*f).map(|f| f.name.clone()).unwrap_or_default();
    let in_view = || v.result.records.iter().map(|i| t.records[*i].id);
    let (fields, rows): (Vec<FieldId>, Vec<RecId>) = if !v.rows_sel.is_empty() {
        (cols.ids.clone(), in_view().filter(|r| v.rows_sel.contains(r)).collect())
    } else if !v.col_sel.is_empty() {
        (cols.ids.iter().copied().filter(|f| v.col_sel.contains(f)).collect(), in_view().collect())
    } else {
        let cells = v.sel_cells(t, &cols);
        (cells.first()?.iter().map(|c| c.1).collect(), cells.iter().filter_map(|r| r.first().map(|c| c.0)).collect())
    };
    if fields.is_empty() || rows.is_empty() { return None; }
    Some(crate::agent_panel::TablePick { table: t.name.clone(), header: fields.iter().map(name).collect(), rows: rows.into_iter().map(|r| (r, fields.iter().map(|f| show(r, *f)).collect())).collect() })
}

/// Delete the ticked rows, or else the rows of the selected cells.
pub(crate) fn delete_rows(v: &mut TableView, window: &mut Window, cx: &mut Context<TableView>) {
    let ids = target_rows(v, None, cx);
    notes::remove_records(v, ids, window, cx);
}

/// The rows an action is about: the ticked ones, else those of the cell range, else `rec`.
fn target_rows(v: &TableView, rec: Option<RecId>, cx: &App) -> Vec<RecId> {
    if !v.rows_sel.is_empty() && rec.is_none_or(|r| v.rows_sel.contains(&r)) { return v.rows_sel.iter().copied().collect(); }
    let st = v.state.read(cx);
    let from_range = st.doc.base.table(v.table).and_then(|t| t.view(v.view).map(|view| (t, v.cols(t, view)))).map(|(t, cols)| v.sel_cells(t, &cols).iter().filter_map(|row| row.first().map(|c| c.0)).collect::<Vec<_>>()).unwrap_or_default();
    match rec {
        Some(r) if !from_range.contains(&r) => vec![r],
        _ if from_range.is_empty() => rec.into_iter().collect(),
        _ => from_range,
    }
}

pub(crate) fn add_field(v: &mut TableView, at: Option<usize>, pos: Point<Pixels>, window: &mut Window, cx: &mut Context<TableView>) {
    v.commit_edit(true, window, cx);
    let form = fields::FieldForm::add(v, at, window, cx);
    v.open_popup(pos, Popup::FieldForm(form), cx);
}

pub(crate) fn edit_field(v: &mut TableView, fid: FieldId, pos: Point<Pixels>, window: &mut Window, cx: &mut Context<TableView>) {
    v.commit_edit(true, window, cx);
    let Some(form) = fields::FieldForm::edit(v, fid, window, cx) else { return };
    v.open_popup(pos, Popup::FieldForm(form), cx);
}

fn shell(id: &'static str, w: f32, room: f32, cx: &Context<TableView>) -> crate::design::Popover {
    crate::design::Popover::new(id).occlude().w(px(w)).py(px(4.)).fit(room).on_mouse_down_out(cx.listener(|v, _, window, cx| if v.dropdown.is_none() { v.close_popup(window, cx) }))
}

/// The open popup, hung at its position.
pub(crate) fn popup(v: &TableView, base: &Base, t: &Table, view: &View, _window: &mut Window, cx: &Context<TableView>) -> Option<AnyElement> {
    let (pos, p) = v.popup.as_ref()?;
    let el = match p {
        Popup::FieldMenu(f) => field_menu(v, t, view, *f, *pos, cx),
        Popup::FieldForm(form) => fields::render(v, base, t, form, cx),
        Popup::CellMenu(r) => cell_menu(v, t, view, *r, cx),
        Popup::Select { rec, field, editing } => editors::select_popup(v, t, *rec, *field, *editing, cx),
        Popup::Date { rec, field, year, month } => editors::date_popup(v, t, *rec, *field, *year, *month, cx),
        Popup::Links { rec, field } => editors::links_popup(v, base, t, *rec, *field, cx),
        Popup::Files { rec, field } => editors::files_popup(v, t, *rec, *field, cx),
        Popup::NotePick { rec, field, new } => notes::pick_popup(v, *rec, *field, *new, cx),
        Popup::Panel(panel) => panels::render(v, base, t, view, panel, cx),
        Popup::More => more_menu(v, cx),
        Popup::Fill => fill_menu(v, cx),
    };
    // hung from its button by the corner `hang` gave; at the pointer, by its top left
    Some(deferred(anchored().anchor(v.popup_corner.unwrap_or(Anchor::TopLeft)).position(*pos).snap_to_window_with_margin(crate::design::menu::margin()).child(el)).with_priority(5).into_any_element())
}

/// The list on top of a popup (a form's select boxes).
pub(crate) fn dropdown(v: &TableView, cx: &Context<TableView>) -> Option<AnyElement> {
    let d = v.dropdown.as_ref()?;
    let mut list = crate::design::Popover::new("tb-dropdown").occlude().w(px(d.width)).fit(crate::design::room(d.pos, d.corner).min(320.)).py(px(4.))
        .on_mouse_down_out(cx.listener(|v, _, _, cx| { v.dropdown = None; cx.notify(); }));
    for (i, it) in d.items.iter().enumerate() {
        let pick = d.pick.clone();
        list = list.child(list_row(("tb-drop", i))
            .when_some(it.glyph, |d, g| d.child(icon(g, 15., Theme::icon())))
            .child(match it.tag { Some(slot) => div().flex_1().min_w_0().flex().child(tag(&it.label, slot)), None => div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().when(it.on, |d| d.text_color(crate::design::color::foreground())).child(it.label.clone()) })
            .when(it.on, |d| d.child(icon("check", 14., crate::design::color::foreground())))
            .on_click(cx.listener(move |v, _, window, cx| { v.dropdown = None; pick(v, i, window, cx); cx.notify(); })));
    }
    Some(deferred(anchored().anchor(d.corner).position(d.pos).snap_to_window_with_margin(crate::design::menu::margin()).child(list)).with_priority(6).into_any_element())
}

/// Feishu's column menu.
fn field_menu(v: &TableView, t: &Table, view: &View, fid: FieldId, pos: Point<Pixels>, cx: &Context<TableView>) -> AnyElement {
    let Some(at) = t.fields.iter().position(|f| f.id == fid) else { return div().into_any_element() };
    let cols = v.cols(t, view);
    let col = cols.index(fid).unwrap_or(0);
    let primary = at == 0;
    let title = t.fields.first().map(|f| f.id);
    let picked: Vec<FieldId> = if v.col_sel.len() > 1 && v.col_sel.contains(&fid) { v.col_sel.clone() } else { vec![fid] }.into_iter().filter(|f| Some(*f) != title).collect();
    let folder = v.state.read(cx).folder.is_some();
    let frozen_here = cols.frozen == col + 1;
    // Wrap lines for this column, or all the selected ones with it (the title too)
    let wrap_cols: Vec<FieldId> = if v.col_sel.len() > 1 && v.col_sel.contains(&fid) { v.col_sel.clone() } else { vec![fid] };
    let wraps = !view.opts.nowrap.contains(&fid);
    let tid = t.id;
    let close = |v: &mut TableView, window: &mut Window, cx: &mut Context<TableView>| v.close_popup(window, cx);
    // a new field lands beside this one in the view, whatever the table's own order
    let insert = move |v: &mut TableView, after: bool, window: &mut Window, cx: &mut Context<TableView>| {
        v.popup = None;
        let form = fields::FieldForm::add(v, Some(at + after as usize), window, cx).beside(fid, after);
        v.swap_popup(pos, Popup::FieldForm(form), cx);
    };
    let sort = move |v: &mut TableView, desc: bool, window: &mut Window, cx: &mut Context<TableView>| { v.edit_view(cx, |view| view.opts.sorts = vec![SortBy { field: fid, desc }]); close(v, window, cx); };
    shell("tb-field-menu", crate::design::menu_w::SM, v.popup_room(), cx)
        .child(menu_item("tb-fm-edit", "pen-line", label("Edit field"), false).on_click(cx.listener(move |v, _, window, cx| { v.commit_edit(true, window, cx); let Some(form) = fields::FieldForm::edit(v, fid, window, cx) else { return }; v.swap_popup(pos, Popup::FieldForm(form), cx); })))
        .child(menu_item("tb-fm-dup", "copy", label("Duplicate field"), false).on_click(cx.listener(move |v, _, window, cx| { v.edit(cx, |d| d.duplicate_field(tid, fid)); close(v, window, cx); })))
        .child(menu_rule())
        .when(!primary, |d| d.child(menu_item("tb-fm-left", "indent-decrease", label("Insert field left"), false).on_click(cx.listener(move |v, _, window, cx| insert(v, false, window, cx)))))
        .child(menu_item("tb-fm-right", "indent-increase", label("Insert field right"), false).on_click(cx.listener(move |v, _, window, cx| insert(v, true, window, cx))))
        .child(menu_item("tb-fm-freeze", "pin", label(if frozen_here { "Unfreeze" } else { "Freeze up to this field" }), false).on_click(cx.listener(move |v, _, window, cx| {
            v.edit_view(cx, |view| view.opts.frozen = if frozen_here { 0 } else { col + 1 });
            v.scroll.x = 0.;
            close(v, window, cx);
        })))
        // a switch: flips in place, the menu stays open (as Header row in a page's table)
        .child(crate::design::MenuItem::new("tb-fm-wrap").editor_icon("wrap-text").label(label("Wrap lines")).switch(wraps).on_click(cx.listener(move |v, _, _, cx| {
            let ids = wrap_cols.clone();
            v.edit_view(cx, |view| for f in ids { if wraps { view.opts.nowrap.insert(f); } else { view.opts.nowrap.remove(&f); } });
            cx.notify();
        })))
        .child(menu_rule())
        .child(menu_item("tb-fm-asc", "sort-down", label("Sort A to Z"), false).on_click(cx.listener(move |v, _, window, cx| sort(v, false, window, cx))))
        .child(menu_item("tb-fm-desc", "sort-down", label("Sort Z to A"), false).on_click(cx.listener(move |v, _, window, cx| sort(v, true, window, cx))))
        .child(menu_item("tb-fm-filter", "text-search", label("Filter by this field"), false).on_click(cx.listener(move |v, _, window, cx| {
            v.edit_view(cx, |view| view.opts.filter.conds.push(Cond { field: fid, op: FilterOp::Contains, value: String::new(), date: DateRef::Exact }));
            v.popup = None;
            panels::open(v, panels::Kind::Filter, pos, window, cx);
        })))
        .child(menu_item("tb-fm-group", "view-list", label("Group by this field"), false).on_click(cx.listener(move |v, _, window, cx| { v.edit_view(cx, |view| view.opts.groups = vec![SortBy { field: fid, desc: false }]); close(v, window, cx); })))
        // with several columns selected (this one among them) hide and delete act on all of them but the title;
        // the title alone: delete shows, dimmed, saying why
        .child(menu_rule())
        .when(picked.is_empty(), |d| d.child(menu_item("tb-fm-del", "bin", label("Delete field"), true).disabled(true).description(label("Kept as each record’s title"))))
        .when(!picked.is_empty(), |d| { let (n, hide, del) = (picked.len(), picked.clone(), picked.clone()); d
            .child(menu_item("tb-fm-hide", "eye", if n > 1 { crate::localized_format!("Hide {n} fields") } else { label("Hide field") }, false)
                .on_click(cx.listener(move |v, _, window, cx| { let ids = hide.clone(); v.edit_view(cx, |view| view.opts.hidden.extend(ids)); v.col_sel.clear(); close(v, window, cx); })))
            // a folder table's column is a property of its pages: hiding it leaves them be, this takes it out of every one
            .child(menu_item("tb-fm-del", "bin", match (folder, n > 1) {
                    (true, true) => crate::localized_format!("Delete these {n} properties from all documents"),
                    (true, false) => crate::settings::tr("Delete this property from all documents").into(),
                    (false, true) => crate::localized_format!("Delete {n} fields"),
                    (false, false) => label("Delete field"),
                }, true)
                .on_click(cx.listener(move |v, _, window, cx| {
                    close(v, window, cx);
                    if !folder { return notes::remove_fields(v, del.clone(), window, cx) }
                    let (tid, ids) = (v.table, del.clone());
                    v.edit_pages(crate::settings::tr("Delete from all documents"), true, cx, move |d| { d.remove_fields(tid, &ids); });
                }))) })
        .into_any_element()
}

/// The cell's (row's) right-click menu.
fn cell_menu(v: &TableView, t: &Table, view: &View, rec: RecId, cx: &Context<TableView>) -> AnyElement {
    let tid = t.id;
    let n = target_rows(v, Some(rec), cx).len();
    let manual = view.opts.sorts.is_empty() && view.opts.groups.is_empty();
    let insert = move |v: &mut TableView, below: bool, window: &mut Window, cx: &mut Context<TableView>| {
        let (with, first) = { let st = v.state.read(cx); let t = st.doc.base.table(tid); (t.zip(t.and_then(|t| t.view(v.view))).map(|(t, view)| query::defaults_for(t, view, None)).unwrap_or_default(), t.and_then(|t| t.view(v.view).and_then(|view| t.visible_fields(view).first().map(|f| f.id)))) };
        // with a range (or rows ticked) the new row goes above the first of them or below the last, not beside the one clicked
        let rows = target_rows(v, Some(rec), cx);
        let ids = v.edit(cx, |d| {
            let at = d.base.table(tid).and_then(|t| { let at = rows.iter().filter_map(|r| t.index_of(*r)); if below { at.max() } else { at.min() } }).map(|i| i + below as usize);
            d.add_records(tid, at, 1, &with)
        });
        if let (Some(id), Some(f)) = (ids.first(), first) { v.sel = Some(Sel { anchor: (*id, f), head: (*id, f) }); }
        v.close_popup(window, cx);
    };
    shell("tb-cell-menu", crate::design::menu_w::SM, v.popup_room(), cx)
        .when(manual, |d| d
            .child(menu_item("tb-cm-up", "plus", label("Insert row above"), false).on_click(cx.listener(move |v, _, window, cx| insert(v, false, window, cx))))
            .child(menu_item("tb-cm-down", "plus", label("Insert row below"), false).on_click(cx.listener(move |v, _, window, cx| insert(v, true, window, cx))))
            .child(menu_rule()))
        .child(menu_item("tb-cm-open", "expand", label("Open record"), false).on_click(cx.listener(move |v, _, window, cx| { v.popup = None; record::open(v, rec, window, cx); })))
        // on a Note cell: point it at a note the library has
        .when_some(v.sel.map(|s| s.head).filter(|c| c.0 == rec && t.field(c.1).is_some_and(|f| f.ty == FieldType::Note) && notes::allowed(v, cx)), |d, cell| {
            let at = v.popup.as_ref().map(|p| p.0).unwrap_or_default();
            d.child(menu_item("tb-cm-note", "link", label("Point to an existing note"), false).on_click(cx.listener(move |v, _, window, cx| notes::open_pick(v, cell, at, false, window, cx))))
        })
        .child(menu_item("tb-cm-copy", "copy", label("Copy"), false).on_click(cx.listener(|v, _, window, cx| { keys::copy(v, false, cx); v.close_popup(window, cx); })))
        .child(menu_item("tb-cm-paste", "file-text", label("Paste"), false).on_click(cx.listener(|v, _, window, cx| { keys::paste(v, cx); v.close_popup(window, cx); })))
        .child(menu_item("tb-cm-dup", "copy", label("Duplicate"), false).on_click(cx.listener(move |v, _, window, cx| { let ids = target_rows(v, Some(rec), cx); v.edit(cx, |d| d.duplicate_records(tid, &ids)); v.close_popup(window, cx); })))
        .child(menu_rule())
        .child(menu_item("tb-cm-del", "bin", if n > 1 { crate::localized_format!("Delete {n} records") } else { label("Delete record") }, true).on_click(cx.listener(move |v, _, window, cx| {
            let ids = target_rows(v, Some(rec), cx);
            v.close_popup(window, cx);
            notes::remove_records(v, ids, window, cx);
        })))
        .into_any_element()
}

/// After a Filled handle drop: the other way of filling the same rows, in place of the one done.
fn fill_menu(v: &TableView, cx: &Context<TableView>) -> AnyElement {
    use fdl_core::table::fill::Fill;
    let now = v.filled.as_ref().map(|f| f.mode);
    let item = |id: &'static str, glyph: &'static str, name: &str, mode: Fill| menu_item(id, glyph, label(name), false).checked(now == Some(mode))
        .on_click(cx.listener(move |v, _, window, cx| { v.close_popup(window, cx); refill(v, mode, cx); }));
    shell("tb-fill-menu", crate::design::menu_w::SM, v.popup_room(), cx)
        .child(item("tb-fill-copy", "copy", "Copy cells", Fill::Copy))
        .child(item("tb-fill-series", "list-ordered", "Fill series", Fill::Series))
        .into_any_element()
}

/// The last fill undone and done again the other way.
fn refill(v: &mut TableView, mode: fdl_core::table::fill::Fill, cx: &mut Context<TableView>) {
    let Some(f) = v.filled.take() else { return };
    if f.mode == mode || v.state.read(cx).doc.rev != f.rev { v.filled = Some(f); return }
    let tid = v.table;
    let did = v.edit(cx, |d| { if f.did { d.undo(); } d.fill_series(tid, &f.src, &f.dst, &f.fields, f.up, mode) });
    grid::filled(v, f.src, f.dst, f.fields, f.up, mode, did, cx);
}

fn more_menu(v: &TableView, cx: &Context<TableView>) -> AnyElement {
    shell("tb-more-menu", crate::design::menu_w::SM, v.popup_room(), cx)
        .child(menu_item("tb-mm-export", "export", label("Export as CSV"), false).on_click(cx.listener(|v, _, window, cx| { v.close_popup(window, cx); keys::export_csv(v, window, cx); })))
        .child(menu_item("tb-mm-md", "copy", label("Copy as Markdown table"), false).on_click(cx.listener(|v, _, window, cx| { keys::copy(v, true, cx); v.close_popup(window, cx); })))
        .into_any_element()
}
