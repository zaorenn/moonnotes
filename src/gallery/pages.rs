//! The panel's pages: each one's live pieces (can Actions), then still states to compare (states).
//! The Database's pieces are laid out as the table lays them out, with made-up rows.

use super::*;
use crate::design::{Badge, Button, ButtonSize, Card, Dialog, Field, FieldError, FieldGroup, Popover, RadioGroup, Item, Kbd, Label, MenuItem, MenuLabel, MenuSeparator, Radio, Segment, Segmented, Separator, Slider, Switch, Textarea, Toast, ToastTone, geo};
use crate::design::focus::{Focusable, focusable};

type Cx<'a> = Context<'a, Gallery>;

const TYPES: [(&str, &str); 6] = [("ft-text", "Text"), ("ft-select", "Single select"), ("ft-multi", "Multiple select"), ("ft-number", "Number"), ("ft-date", "Date"), ("ft-check", "Checkbox")];
const OPTIONS: [(&str, u8); 5] = [("Next", 9), ("Reading", 0), ("Finished", 1), ("Set aside", 3), ("Abandoned", 4)];
const OPS: [&str; 6] = ["Yes", "Is not", "Contains", "Does not contain", "Is empty", "Is not empty"];
const FIELDS: [(&str, &str); 5] = [("ft-text", "Title"), ("ft-text", "Author"), ("ft-select", "Status"), ("ft-number", "Pages"), ("star", "Rating")];

/// A checkbox to click.
fn check(k: K, cx: &mut Cx, on: bool) -> Focusable { focusable(div().id(k).cursor_control().child(checkbox(on)), 6.).space_only().on_click(tap(cx, move |g, _, _| g.flip(k))) }
/// A switch to click.
fn toggle(k: K, cx: &mut Cx, on: bool, enabled: bool) -> Focusable {
    focusable(div().id(k).when(enabled, |d| d.cursor_control().on_click(tap(cx, move |g, _, _| g.flip(k)))).child(switch(k, on, enabled)), 10.).disabled(!enabled)
}
/// A segmented control whose segments pick.
fn segs(g: &Gallery, k: K, opts: &[&'static str], cx: &mut Cx) -> Segmented {
    let mut s = Segmented::new(k);
    for (i, o) in opts.iter().enumerate() { s = s.child(Segment::new((k.0, k.1 * 16 + i), o.to_string()).selected(g.at(k) == i).on_click(tap(cx, move |g, _, _| { g.pick.insert(k, i); }))); }
    s
}
/// Option colours to pick from, `n` of them.
fn swatches(g: &Gallery, k: K, n: u8, size: f32, cx: &mut Cx) -> Div {
    let mut d = div().flex().flex_wrap().gap(px(8.));
    for s in 0..n {
        let (bg, fg) = tag_colors(s);
        let on = g.at(k) == s as usize;
        d = d.child(swatch((k.0, k.1 * 32 + s as usize), bg, size, on).flex().items_center().justify_center().when(on, |d| d.child(icon("check", 12., fg)))
            .on_click(tap(cx, move |g, _, _| { g.pick.insert(k, s as usize); })));
    }
    d
}
/// A slider to press and drag: the value in tenths (`pick`).
fn slider(g: &Gallery, cx: &mut Cx) -> Stateful<Div> {
    let at = std::rc::Rc::new(std::cell::Cell::new(Bounds::<Pixels>::default()));
    let (rec, a, b) = (at.clone(), at.clone(), at);
    let set = |g: &mut Gallery, x: Pixels, bd: Bounds<Pixels>| {
        let t = (f32::from(x - bd.left()) - 8.) / (f32::from(bd.size.width) - 16.);
        g.pick.insert(("sld", 0), (t.clamp(0., 1.) * 10.).round() as usize);
    };
    let keys = cx.listener(|g, v: &f32, _, cx| { g.pick.insert(("sld", 0), (v * 10.).round() as usize); cx.notify(); });
    div().id("sld-live").w(px(200.)).relative().py(px(2.)).child(Slider::new("sld-l", g.at(("sld", 0)) as f32 / 10.).keys(0.1, move |v, window, cx| keys(&v, window, cx)))
        .child(canvas(move |bd, _, _| rec.set(bd), |_, _, _, _| {}).absolute().inset_0())
        .on_mouse_down(MouseButton::Left, cx.listener(move |g, e: &MouseDownEvent, _, cx| { set(g, e.position.x, a.get()); cx.notify() }))
        .on_mouse_move(cx.listener(move |g, e: &MouseMoveEvent, _, cx| if e.pressed_button == Some(MouseButton::Left) { set(g, e.position.x, b.get()); cx.notify() }))
}
fn chevron(open: bool) -> Svg { let i = icon("chevron-down", 14., color::muted_foreground()); if open { i.with_transformation(Transformation::rotate(percentage(0.5))) } else { i } }
/// A menu of `items` (glyph, name), the picked one ticked: picking sets `k` and closes.
fn choices(g: &Gallery, k: K, items: &[(&'static str, &'static str)], w: f32, cx: &mut Cx) -> Popover {
    let mut m = Popover::new(("menu", k.1)).menu().occlude().w(px(w));
    for (i, (glyph, name)) in items.iter().enumerate() {
        m = m.child(MenuItem::new((k.0, 100 + i)).icon(glyph.to_string()).label(name.to_string()).checked(g.at(k) == i)
            .on_click(tap(cx, move |g, _, _| { g.pick.insert(k, i); g.open = None; })));
    }
    m
}
/// A small select of `items`, the picked one shown.
fn small_select(g: &Gallery, k: K, items: &'static [&'static str], w: f32, cx: &mut Cx) -> Div {
    let list: Vec<(&str, &str)> = items.iter().map(|s| ("", *s)).collect();
    let menu = choices(g, k, &list, w.max(140.), cx);
    drop(g, k, select_box(k, items[g.at(k).min(items.len() - 1)]).open(g.open == Some(k)).w(px(w)), menu, cx)
}
/// A field picker (glyph and name), `w` wide.
fn field_select(g: &Gallery, k: K, w: f32, cx: &mut Cx) -> Div {
    let (glyph, name) = FIELDS[g.at(k) % FIELDS.len()];
    let menu = choices(g, k, &FIELDS, 200., cx);
    drop(g, k, pick_box(k, div().flex().items_center().gap(px(6.)).child(icon(glyph, 14., color::muted_foreground())).child(t(name))).open(g.open == Some(k)).w(px(w)), menu, cx)
}
/// Shuts the gallery's submenu when the pointer reaches a sibling row (Base UI).
fn shut(cx: &mut Cx) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
    crate::design::sub_hover(cx.listener(|g: &mut Gallery, on: &bool, _, cx| if *on && g.is(("sub", 0)) { g.on.remove(&("sub", 0)); cx.notify(); }))
}
fn two(live: Div, still: Div) -> Div { div().flex().flex_col().gap(px(32.)).child(group("Live", live)).child(group("States", still)) }

// ---- Button ----

pub fn buttons(g: &mut Gallery, _w: &mut Window, cx: &mut Cx) -> Div {
    let gg = geo();
    let n = g.at(("tool", 0));
    let variants = |sz: ButtonSize, tag: &'static str, cx: &mut Cx| div().flex().items_center().gap(px(8.))
        .child(Button::primary((tag, 0usize)).sized(sz).label("OK").on_click(says(cx, "OK")))
        .child(Button::outline((tag, 1usize)).sized(sz).label("Cancel").on_click(says(cx, "Cancel")))
        .child(Button::secondary((tag, 2usize)).sized(sz).label("Secondary").on_click(says(cx, "Secondary")))
        .child(Button::ghost((tag, 3usize)).sized(sz).icon("plus").label("Add").on_click(says(cx, "Add")))
        .child(Button::destructive((tag, 4usize)).sized(sz).label("Delete").on_click(says(cx, "Delete")))
        .child(Button::link((tag, 5usize)).sized(sz).label("Learn more").on_click(says(cx, "Learn more")));
    let live = div().flex().flex_col().gap(px(20.))
        .child(item("Lg, 40 tall (primary / outline / secondary / ghost / destructive / link)", variants(ButtonSize::Lg, "bl", cx)))
        .child(item(&format!("Default, {} tall", gg.button_h), variants(ButtonSize::Default, "bd", cx)))
        .child(item(&format!("Sm, {} tall", gg.button_sm_h), variants(ButtonSize::Sm, "bs", cx)))
        .child(item("Xs, 24 tall (text-xs, icon 12)", variants(ButtonSize::Xs, "bxs", cx)))
        .child(item("With a mark (an svg of the assets, in the text's color) · Sign in with Apple", Button::outline("b-mark").mark("branding/apple-logo.svg").label("Sign in with Apple").on_click(says(cx, "Sign in with Apple"))))
        .child(item("Icon buttons · icon-lg 40 / icon 36 / icon-sm 32 / toolbar 28 / icon-xs 24", div().flex().items_center().gap(px(8.))
            .children([ButtonSize::Lg, ButtonSize::Default, ButtonSize::Sm, ButtonSize::Tool, ButtonSize::Xs].into_iter().enumerate().map(|(i, sz)| Button::outline(("bis", i)).sized(sz).icon("plus").on_click(says(cx, "Icon button"))))))
        .child(row()
            .child(item(&format!("Icon buttons · toolbar, {} tall", gg.tool_h), div().flex().gap(px(4.)).child(Button::ghost("bi0").icon("undo").on_click(says(cx, "Undo"))).child(Button::ghost("bi1").icon("redo").on_click(says(cx, "Redo")))
                .child(Button::ghost("bi2").icon("search").on_click(says(cx, "Search"))).child(Button::ghost("bi3").icon("ellipsis").on_click(says(cx, "More")))))
            .child(item("Small icon buttons 24 (paging, ✕)", div().flex().gap(px(4.)).child(Button::ghost("bx-p").icon("chevron-left").sized(ButtonSize::Xs).on_click(says(cx, "Previous")))
                .child(Button::ghost("bx-n").icon("chevron-right").sized(ButtonSize::Xs).on_click(says(cx, "Next"))).child(close_btn("bx-x").on_click(says(cx, "Close")))))
            .child(item("Tool button (a click adds one)", tool_btn("b-t", "text-search", n).on_click(tap(cx, |g, _, _| { let n = g.at(("tool", 0)); g.pick.insert(("tool", 0), (n + 1) % 4); }))))
            .child(item("On / off (click to switch)", Button::ghost("b-sel").icon("view-settings").label("Fields").selected(g.is(("bsel", 0))).on_click(tap(cx, |g, _, _| g.flip(("bsel", 0))))))
            .child(item("With a drop-down", Button::outline("bdd").label("Sort").icon_end("chevron-down").has_popup().on_click(says(cx, "Sort")))));
    let ghost_hover = if crate::theme::dark() { color::muted_half() } else { color::muted() };
    let still = row()
        .child(item("Hover (primary / outline / secondary / ghost / destructive)", div().flex().gap(px(8.)).child(Button::primary("bh0").label("OK").bg(color::primary_hover()))
            .child(Button::outline("bh1").label("Cancel").bg(if crate::theme::dark() { color::field_hover() } else { color::muted() })).child(Button::secondary("bh6").label("Secondary").bg(color::secondary_hover()))
            .child(Button::ghost("bh2").icon("plus").label("Add").bg(ghost_hover)).child(Button::destructive("bh7").label("Delete").bg(color::destructive_hover()))))
        .child(item("Ghost button · hover / on (Toggle pressed, menu open)", div().flex().gap(px(8.)).child(Button::ghost("bh4").icon("view-settings").label("Fields").bg(ghost_hover))
            .child(Button::ghost("bh5").icon("view-settings").label("Fields").selected(true)).child(Button::outline("bh8").label("Sort").icon_end("chevron-down").has_popup().selected(true))))
        .child(item("Ghost button on a popover · hover / on (one step lighter in dark)", Popover::new("bpop").padded().flex_row().child(Button::ghost("bp0").icon("view-settings").label("Hover")
            .bg(if crate::theme::dark() { color::accent_hover() } else { color::muted() })).child(Button::ghost("bp1").icon("view-settings").label("On").selected(true))))
        .child(item("Invalid (aria-invalid)", div().flex().gap(px(8.)).child(Button::outline("bv0").label("Choose file").invalid(true)).child(Button::ghost("bv1").icon("plus").label("Add").invalid(true))))
        .child(item("Disabled", div().flex().gap(px(8.)).child(Button::primary("bx0").label("OK").disabled(true)).child(Button::outline("bx1").label("Cancel").disabled(true)).child(Button::ghost("bx2").icon("plus").label("Add").disabled(true))))
        .child(item("Tool button · on", tool_btn("s-t", "sort-down", 2)));
    two(live, still)
}

// ---- Field、Select、Textarea、Label ----

pub fn fields(g: &mut Gallery, w: &mut Window, cx: &mut Cx) -> Div {
    let gg = geo();
    let k = ("type", 0);
    let (glyph, name) = TYPES[g.at(k)];
    let trigger = Field::select(k).open(g.open == Some(k)).w(px(220.)).child(icon(glyph, 16., color::muted_foreground())).child(t(name));
    let menu = choices(g, k, &TYPES, 220., cx);
    let typed = g.inputs.name.read(cx).text.chars().count();
    let area = text_in(&g.inputs.area, Textarea::new(box_id(&g.inputs.area)).focused(typing(&g.inputs.area, w, cx)), cx).w(px(300.)).h(px(76.));
    let lab = |s: &str, el: AnyElement| div().flex().flex_col().gap(px(gg.label_gap)).child(Label::new(s.to_string())).child(el);
    let live = row()
        .child(item(&format!("Field ({typed} characters)"), field_in(&g.inputs.name, w, cx).w(px(220.))))
        .child(item(&format!("Field · Sm, {} tall (search)", gg.field_sm_h), small_in(&g.inputs.search, "search", w, cx).w(px(220.))))
        .child(item("Select", drop(g, k, trigger, menu, cx)))
        .child(item("Small select (field)", field_select(g, ("fld", 0), 148., cx)))
        .child(item("Small select (value)", small_select(g, ("op", 0), &OPS, 108., cx)))
        .child(item("Textarea (formula)", area))
        .child(item("Label + Field", lab("Document title", field_in(&g.inputs.rename, w, cx).into_any_element()).w(px(220.))));
    let group = FieldGroup::new().w(px(260.))
        .child(div().flex().flex_col().gap(px(gg.label_gap)).child(Label::new("Name")).child(Field::new("fg0").child(t("Weekly report"))))
        .child(div().flex().flex_col().gap(px(gg.label_gap)).child(Label::new("Address").invalid(true)).child(Field::new("fg1").invalid(true).child(t("MoonNotes/"))).child(FieldError::new("An address cannot end in /")));
    let still = row()
        .child(item("Empty", Field::new("f0").w(px(220.)).child(faint("Enter a title"))))
        .child(item("With a value", Field::new("f1").w(px(220.)).child(t("Reading log"))))
        .child(item("Typing", Field::new("f2").focused(true).w(px(220.)).child(t("Reading log")).child(div().w(px(1.)).h(px(16.)).bg(color::foreground()))))
        .child(item("Disabled", Field::new("f3").disabled(true).w(px(220.)).child("Reading log")))
        .child(item("Invalid (aria-invalid)", Field::new("f4").invalid(true).w(px(220.)).child(t("Reading log"))))
        .child(item("Select · disabled", Field::select("f7").disabled(true).w(px(220.)).child(t("Text"))))
        .child(item("Textarea · typing / disabled", div().flex().gap(px(8.)).child(Textarea::new("ta1").focused(true).w(px(160.)).child(t("=SUM(A)"))).child(Textarea::new("ta2").disabled(true).w(px(160.)).child(t("=SUM(A)")))))
        .child(item("Label · help text", div().flex().flex_col().gap(px(gg.label_gap)).child(Label::new("Document title")).child(Field::new("f8").w(px(220.)).child(t("Weekly report"))).child(Label::new("Shown in the sidebar and on tabs").muted())))
        .child(item("Select · open", Field::select("f6").open(true).w(px(220.)).child(icon("ft-text", 16., color::muted_foreground())).child(t("Text"))))
        .child(item("FieldGroup (28 between fields) · Label + FieldError", group))
        .child(item("Small select (options)", pick_box("s-pt", div().flex().items_center().gap(px(4.)).child(tag("Reading", 0)).child(tag("Next", 9))).w(px(200.))));
    two(live, still)
}

// ---- Checkbox、Radio、Switch、Segmented、Swatch、Slider ----

pub fn toggles(g: &mut Gallery, _w: &mut Window, cx: &mut Cx) -> Div {
    let live = row()
        .child(item("Checkbox", div().flex().gap(px(16.)).child(check(("chk", 0), cx, g.is(("chk", 0)))).child(check(("chk", 1), cx, g.is(("chk", 1))))))
        .child(item("With text", focusable(div().id("chk-l").flex().items_center().gap(px(8.)).cursor_control().child(checkbox(g.is(("chk", 2)))).child(t("Allow several")), 6.).space_only().on_click(tap(cx, |g, _, _| g.flip(("chk", 2))))))
        .child(item("Switch", div().flex().gap(px(16.)).child(toggle(("sw", 0), cx, g.is(("sw", 0)), true)).child(toggle(("sw", 1), cx, g.is(("sw", 1)), true))))
        .child(item("Segmented (two)", segs(g, ("seg", 0), &["A → Z", "Z → A"], cx).w(px(200.))))
        .child(item("Segmented (four)", segs(g, ("seg", 1), &["Short", "Medium", "Tall", "Extra tall"], cx).w(px(260.))))
        .child(item("Segmented (icons)", Segmented::new("seg-ic")
            .child(Segment::new("seg-ic-0", "").icon("view-grid").selected(g.at(("seg-ic", 0)) == 0).on_click(tap(cx, |g, _, _| { g.pick.insert(("seg-ic", 0), 0); })))
            .child(Segment::new("seg-ic-1", "").icon("view-list").selected(g.at(("seg-ic", 0)) == 1).on_click(tap(cx, |g, _, _| { g.pick.insert(("seg-ic", 0), 1); })))))
        .child(item("RadioGroup (arrow keys, Space)", RadioGroup::new("rd-group").children((0..3).map(|i| focusable(div().id(("rd", i)).flex().items_center().gap(px(8.)).cursor_control()
            .child(Radio::new(g.at(("rd", 0)) == i)).child(t(["Text only", "All content", "With attachments"][i])), 6.).picked(g.at(("rd", 0)) == i).space_only()
            .on_click(tap(cx, move |g, _, _| { g.pick.insert(("rd", 0), i); }))))))
        .child(item("Swatch (options, fills, board colors)", swatches(g, ("sw-c", 0), 10, 22., cx).w(px(200.))))
        .child(item("Slider (press, drag; ← → / Home / End once focused)", slider(g, cx)))
        .child(item("Slider · vertical (↑ ↓ once focused)", { let keys = cx.listener(|g, v: &f32, _, cx| { g.pick.insert(("sld", 0), (v * 10.).round() as usize); cx.notify(); });
            Slider::new("sld-v", g.at(("sld", 0)) as f32 / 10.).vertical().keys(0.1, move |v, window, cx| keys(&v, window, cx)) }))
        .child(item("Segmented · line", { let k = ("seg-ln", 0); let mut s = Segmented::new(k).line();
            for (i, o) in ["Overview", "Comment", "History"].iter().enumerate() { s = s.child(Segment::new(("seg-ln", 16 + i), o.to_string()).selected(g.at(k) == i).on_click(tap(cx, move |g, _, _| { g.pick.insert(k, i); }))); }
            s }))
        .child(item("Progress", crate::design::Progress::new(g.at(("sld", 0)) as f32 / 10.).w(px(200.))))
        .child(item("Calendar (in a popover; arrow keys, PageUp / PageDown, ↩ once focused)", calendar(g, cx)));
    let still = row()
        .child(item("Checkbox · off / on / partial / disabled", div().flex().gap(px(16.)).child(checkbox(false)).child(checkbox(true)).child(checkbox(false).partial(true)).child(checkbox(true).disabled(true))))
        .child(item("Radio · off / on / disabled", div().flex().gap(px(16.)).child(Radio::new(false)).child(Radio::new(true)).child(Radio::new(true).disabled(true))))
        .child(item("Switch · off / on / disabled", div().flex().gap(px(16.)).child(switch("sw-s0", false, true)).child(switch("sw-s1", true, true)).child(switch("sw-s2", true, false))))
        .child(item("Slider · 0 / 40% / mixed / disabled", div().w(px(200.)).flex().flex_col().gap(px(16.))
            .child(Slider::new("sld0", 0.)).child(Slider::new("sld1", 0.4)).child(Slider::new("sld2", 0.7).mixed(true)).child(Slider::new("sld3", 0.6).disabled(true))))
        .child(item("Invalid (aria-invalid) · Checkbox / Radio / Switch", div().flex().items_center().gap(px(16.)).child(checkbox(false).invalid(true)).child(checkbox(true).invalid(true))
            .child(Radio::new(false).invalid(true)).child(Switch::new("sw-bad", false).invalid(true))))
        .child(item("Segmented · icon and text (6 on the left)", Segmented::new("sgi").child(Segment::new("sgi0", "Grid").icon("view-grid").selected(true)).child(Segment::new("sgi1", "List").icon("view-list"))))
        .child(item("Segmented · one disabled", Segmented::new("sgd").w(px(260.)).child(Segment::new("sgd0", "Short").selected(true)).child(Segment::new("sgd1", "Medium")).child(Segment::new("sgd2", "Tall").disabled(true))));
    two(live, still)
}

// ---- label ----

pub fn badges(g: &mut Gallery, _w: &mut Window, cx: &mut Cx) -> Div {
    let mut tags = div().flex().flex_wrap().gap(px(6.)).w(px(320.));
    for (slot, name) in ["Blue", "Green", "Yellow", "Orange", "Red", "Pink", "Purple", "Cyan", "Sky", "Gray"].iter().enumerate() {
        let k = ("tag", slot);
        let s = (slot + g.at(k)) % 20;
        tags = tags.child(div().id(k).cursor_control().child(tag(name, s as u8)).on_click(tap(cx, move |g, _, _| { let n = g.at(k); g.pick.insert(k, n + 10); })));
    }
    const CHIPS: [&str; 3] = ["Status is Reading", "Pages > 300", "Author is not empty"];
    let mut chips = div().flex().flex_wrap().gap(px(6.)).w(px(360.));
    for &i in g.rows["chips"].iter() {
        chips = chips.child(div().id(("cx", i)).cursor_control().child(Badge::secondary(CHIPS[i]).closable())
            .on_click(tap(cx, move |g, _, cx| { g.rows.get_mut("chips").unwrap().retain(|&c| c != i); g.say("Removed a condition", cx); })));
    }
    if g.rows["chips"].is_empty() { chips = chips.child(ghost_btn("cx-reset", "undo", "Restore").on_click(tap(cx, |g, _, _| { g.rows.insert("chips", vec![0, 1, 2]); }))); }
    let live = row().child(item("Badge · option colors (a click takes the darker one)", tags)).child(item("Badge · removable (a click removes it)", chips));
    let still = row()
        .child(item("Badge · all 20 option colors (the second row is the darker step; ≥ 4.5:1 in both themes)", {
            let mut all = div().flex().flex_wrap().gap(px(6.)).w(px(420.));
            for (slot, name) in ["Blue", "Green", "Yellow", "Orange", "Red", "Pink", "Purple", "Cyan", "Sky", "Gray", "Dark blue", "Dark green", "Dark yellow", "Dark orange", "Dark red", "Dark pink", "Dark purple", "Dark cyan", "Dark sky", "Dark gray"].iter().enumerate() { all = all.child(tag(name, slot as u8)); }
            all
        }))
        .child(item("Badge · secondary / default / outline / destructive", div().flex().gap(px(8.)).child(Badge::secondary("Draft")).child(Badge::primary("New")).child(Badge::outline("Read-only")).child(Badge::destructive("Expired"))))
        .child(item("Relation / person", div().flex().gap(px(8.)).child(link_chip("Objectivity")).child(person("Okafor", 0)).child(person("Lin", 4))))
        .child(item("Kbd", div().flex().gap(px(4.)).child(Kbd::new("⌘")).child(Kbd::new("⇧")).child(Kbd::new("F"))))
        .child(item("KbdGroup · sequence", crate::design::KbdGroup::new(vec![vec!["⌘".into(), "K".into()], vec!["⌘".into(), "S".into()]])));
    div().flex().flex_col().gap(px(32.)).child(group("Live", live)).child(group("Read-only", still))
}

// ---- menu ----

/// The field menu's lines: glyph, label, danger; "" a rule.
const FIELD_MENU: [(&str, &str, bool); 11] = [("pen-line", "Edit field", false), ("copy", "Duplicate field", false), ("indent-decrease", "Insert field left", false), ("indent-increase", "Insert field right", false), ("", "", false),
    ("sort-down", "Sort A to Z", false), ("text-search", "Filter by this field", false), ("view-list", "Group by this field", false), ("", "", false), ("eye", "Hide field", false), ("bin", "Delete field", true)];

/// A menu line that says what it was and closes its menu.
fn act(id: impl Into<ElementId>, label: &'static str, cx: &mut Cx) -> MenuItem {
    MenuItem::new(id).label(label).on_click(tap(cx, move |g, _, cx| { g.open = None; g.say(format!("Clicked “{label}”"), cx); }))
}

fn field_menu(id: &'static str, hovered: Option<usize>, cx: &mut Cx) -> Popover {
    let mut m = Popover::new(id).menu().occlude().w(px(232.));
    for (i, (glyph, label, danger)) in FIELD_MENU.iter().enumerate() {
        if label.is_empty() { m = m.child(menu_rule()); continue; }
        m = m.child(act((id, i), label, cx).icon(glyph.to_string()).destructive(*danger).selected(hovered == Some(i)));
    }
    m
}

/// The Single select's option list: a search that narrows it, the options, Create option with what was typed.
fn option_list(g: &Gallery, k: K, w: &Window, cx: &mut Cx) -> Popover {
    let q = g.inputs.menu_search.read(cx).text.clone();
    let mut m = Popover::new(("opts", k.1)).occlude().w(px(248.)).py(px(6.)).flex().flex_col()
        .child(div().px(px(8.)).pb(px(6.)).child(small_in(&g.inputs.menu_search, "search", w, cx)));
    for (i, (name, slot)) in OPTIONS.iter().enumerate() {
        if !q.is_empty() && !name.to_lowercase().contains(&q.to_lowercase()) { continue; }
        m = m.child(list_row((k.0, 200 + i)).child(div().flex_1().flex().child(tag(name, *slot))).when(g.at(k) == i, |d| d.child(icon("check", 14., color::foreground())))
            .on_click(tap(cx, move |g, _, _| { g.pick.insert(k, i); g.open = None; })));
    }
    if !q.is_empty() && !OPTIONS.iter().any(|o| o.0.eq_ignore_ascii_case(&q)) {
        m = m.child(list_row("ol-new").child(icon("plus", 14., color::muted_foreground())).child(div().text_color(color::muted_foreground()).child("Create option")).child(tag(&q, 4))
            .on_click(tap(cx, move |g, _, cx| { g.open = None; g.say("Made an option", cx); })));
    }
    m
}

pub fn menus(g: &mut Gallery, w: &mut Window, cx: &mut Cx) -> Div {
    let kind = |k: &str| img(format!("illus/kinds/{k}.svg")).flex_none().size(px(18.));
    // the app's menus
    let doc = Popover::new("am-doc").menu().occlude().w(px(220.))
        .child(act("d1", "Page width", cx).icon("page-width").submenu(true))
        .child(act("d2", "Find and replace", cx).icon("search").shortcut("⌘F"))
        .child(MenuSeparator::new())
        .child(MenuItem::new("d3").icon("pin").label("Pinned").checked(g.is(("pin", 0))).on_click(tap(cx, |g, _, _| { g.flip(("pin", 0)); g.open = None; })))
        .child(act("d5", "Duplicate", cx).icon("copy").shortcut("⌘D"))
        .child(MenuSeparator::new())
        .child(act("d6", "Download as", cx).icon("download").submenu(true))
        .child(MenuItem::new("d7").icon("info").label("Document information").disabled(true))
        .child(MenuSeparator::new())
        .child(act("d8", "Delete", cx).icon("bin").destructive(true));
    let new = Popover::new("am-new").menu().occlude().w(px(200.))
        .child(act("n1", "Document", cx).leading(kind("doc"))).child(act("n2", "Board", cx).leading(kind("board"))).child(act("n3", "Base", cx).leading(kind("datatable")))
        .child(MenuSeparator::new()).child(act("n4", "Folder", cx).icon("folder"));
    let mut sort = Popover::new("am-sort").menu().occlude().w(px(200.)).child(MenuLabel::new("Sort by"));
    for (i, s) in ["Last viewed", "Last modified", "Name"].into_iter().enumerate() {
        sort = sort.child(MenuItem::new(("s", i)).label(s).checked(g.at(("sortby", 0)) == i).on_click(tap(cx, move |g, _, _| { g.pick.insert(("sortby", 0), i); })));
    }
    let sort = sort.child(MenuSeparator::new()).child(MenuItem::new("s4").label("Folders first").checked(g.is(("sort", 3))).on_click(tap(cx, |g, _, _| g.flip(("sort", 3)))));
    let mut modes = Popover::new("am-modes").menu().occlude().w(px(260.));
    for (i, (glyph, s, d)) in [("pen-line", "Edit", "Change the page at any time"), ("eye", "Read", "Read only, nothing changed by mistake")].into_iter().enumerate() {
        modes = modes.child(MenuItem::new(("md", i)).icon(glyph).label(s).description(d).checked(g.at(("mode", 0)) == i).on_click(tap(cx, move |g, _, _| { g.pick.insert(("mode", 0), i); g.open = None; })));
    }
    let mode = ["Edit", "Read"][g.at(("mode", 0))];
    let app = row()
        .child(item("“…” menu (submenu, shortcuts, ticks, disabled, destructive)", drop(g, ("doc", 0), Button::ghost("doc-b").icon("ellipsis").has_popup(), doc, cx)))
        .child(item("New menu (illustrated icons)", drop(g, ("new", 0), Button::outline("new-b").icon("plus").label("New").icon_end("chevron-down").has_popup(), new, cx)))
        .child(item("Sort menu (titles, ticks; stays open)", drop(g, ("sortm", 0), Button::ghost("sort-b").icon("sort-down").label("Sort").has_popup(), sort, cx)))
        .child(item("Mode menu (two lines)", drop(g, ("modem", 0), Button::ghost("mode-b").label(mode).icon_end("chevron-down").has_popup(), modes, cx)));
    // the Database's
    let k = ("opt", 0);
    let (name, slot) = OPTIONS[g.at(k)];
    let fm = field_menu("fm", None, cx);
    let opts = option_list(g, k, w, cx);
    let more = Popover::new("more").menu().occlude().w(px(220.)).child(menu_title("View"))
        .child(act("mm1", "Export as CSV", cx).icon("export")).child(act("mm2", "Copy as Markdown table", cx).icon("copy"));
    let table = row()
        .child(item("Field menu", drop(g, ("fm", 0), Button::outline("fm-b").label("Field menu").icon_end("chevron-down").has_popup(), fm, cx)))
        .child(item("Options of a single select (searchable)", drop(g, k, pick_box("opt-b", div().flex().child(tag(name, slot))).open(g.open == Some(k)).w(px(200.)), opts, cx)))
        .child(item("Drop-down", small_select(g, ("op", 1), &OPS, 140., cx)))
        .child(item("“…” menu", drop(g, ("more", 0), Button::ghost("more-b").icon("ellipsis").has_popup(), more, cx)));
    let mut dropl = Popover::new("g-dl").menu().w(px(160.));
    for (i, s) in OPS.iter().enumerate() { dropl = dropl.child(list_row(("sdl", i)).selected(i == 4).child(div().flex_1().text_color(color::foreground()).child(s.to_string())).when(i == 2, |d| d.child(icon("check", 14., color::foreground())))); }
    // a submenu, as Base UI: open on its row, shut when the pointer reaches a sibling; its row lit while it is open
    let sub_k = ("sub", 0);
    let sub_open = g.is(sub_k);
    let mut sub = Popover::new("s-sub").menu().submenu().w(px(160.));
    for (i, s) in ["Standard", "Wide", "Full width"].into_iter().enumerate() {
        sub = sub.child(MenuItem::new(("sw", i)).label(s).checked(g.at(("width", 0)) == i).on_click(tap(cx, move |g, _, cx| { g.pick.insert(("width", 0), i); g.on.remove(&("sub", 0)); g.say(format!("Page width: {s}"), cx); })));
    }
    let doc_live = Popover::new("s-doc").menu().w(px(220.))
        .child(MenuItem::new("sd1").icon("page-width").label("Page width").submenu(true).open(sub_open)
            .on_hover(crate::design::sub_hover(cx.listener(move |g, on: &bool, _, cx| if *on && !g.is(sub_k) { g.on.insert(sub_k); cx.notify(); })))
            .on_click(tap(cx, move |g, _, _| g.flip(sub_k)))
            .when(sub_open, |d| d.child(div().absolute().top_0().left_0().child(deferred(crate::design::beside(Bounds::new(point(px(0.), px(-crate::design::menu::SUB_RISE)), size(px(220. - 2. * crate::design::menu::PAD), px(0.))), 0., false).position_mode(AnchoredPositionMode::Local).child(sub)).with_priority(1)))))
        .child(MenuItem::new("sd2").icon("search").label("Find and replace").shortcut("⌘F").on_hover(shut(cx)).on_click(says(cx, "Find and replace")))
        .child(MenuItem::new("sd5").icon("copy").label("Duplicate").shortcut("⌘D").on_hover(shut(cx)).on_click(says(cx, "Duplicate")))
        .child(MenuItem::new("sd7").icon("info").label("Document information").disabled(true).on_hover(shut(cx)))
        .child(MenuItem::new("sd8").icon("bin").label("Delete").destructive(true).on_hover(shut(cx)).on_click(says(cx, "Delete")));
    let lit = Popover::new("s-lit").menu().w(px(220.)).child(MenuLabel::new("My account"))
        .child(MenuItem::new("sl1").icon("pen-line").label("Rename").shortcut("⌘R").selected(true))
        .child(MenuItem::new("sl2").inset().label("An indented item"))
        .child(MenuItem::new("sl3").label("Show grid").checked(true))
        .child(MenuSeparator::new()).child(MenuLabel::new("An indented label").inset())
        .child(MenuItem::new("sl4").icon("bin").label("Delete").destructive(true).selected(false));
    let lit_d = Popover::new("s-litd").menu().w(px(220.))
        .child(MenuItem::new("sd-1").icon("copy").label("Duplicate").shortcut("⌘D"))
        .child(MenuItem::new("sd-2").icon("bin").label("Delete").shortcut("⌫").destructive(true).selected(true));
    let still = row().child(item("Keyboard row lit (title, shortcut, indent, tick)", lit)).child(item("Destructive item lit", lit_d)).child(item("Submenu (hover “Page width” to open, click to close): its row stays lit while open; moving to another row closes it (Base UI)", doc_live).max_w(px(300.))).child(item("Field menu · second item hovered", field_menu("sfm", Some(1), cx))).child(item("Drop-down · fifth item hovered", dropl));
    div().flex().flex_col().gap(px(32.)).child(group("Live · app", app)).child(group("Live · database", table)).child(group("Submenus and states", still))
}

// ---- dialog ----

/// The field form's body: title, type (its list unfolds in place), options, Allow Multiple select.
fn form_body(g: &Gallery, w: &Window, cx: &mut Cx) -> Div {
    let gg = geo();
    let lab = |s: &str, el: AnyElement| div().flex().flex_col().gap(px(gg.label_gap)).child(field_label(s.to_string())).child(el);
    let k = ("type", 1);
    let unfolded = g.is(("types-open", 0));
    let (glyph, name) = TYPES[g.at(k)];
    let mut types = inset_list("ft-list").child(menu_title("Basic"));
    for (i, (glyph, name)) in TYPES.iter().enumerate() {
        types = types.child(menu_row(("ftl", i)).icon(glyph.to_string()).label(name.to_string()).checked(g.at(k) == i)
            .on_click(tap(cx, move |g, _, _| { g.pick.insert(k, i); g.on.remove(&("types-open", 0)); })));
    }
    let trigger = Field::select("fo-t").open(unfolded).child(icon(glyph, 16., color::muted_foreground())).child(t(name)).on_click(tap(cx, |g, _, _| g.flip(("types-open", 0))));
    let mut opts = div().flex().flex_col().gap(px(6.));
    for (n, &slot) in g.rows["opts"].iter().enumerate() {
        let label = OPTIONS.iter().find(|o| o.1 as usize == slot).map_or("New option", |o| o.0);
        opts = opts.child(div().flex().items_center().gap(px(8.))
            .child(swatch(("fo-c", n), tag_colors(slot as u8).0, 20., false).on_click(tap(cx, move |g, _, _| { let v = g.rows.get_mut("opts").unwrap(); v[n] = (v[n] + 1) % 10; })))
            .child(input_box(("fo-i", n)).flex_1().child(t(label)))
            .child(close_btn(("fo-x", n)).on_click(tap(cx, move |g, _, _| { g.rows.get_mut("opts").unwrap().remove(n); }))));
    }
    let opts = opts.child(div().flex().child(ghost_btn("fo-add", "plus", "Add option").on_click(tap(cx, |g, _, _| { let v = g.rows.get_mut("opts").unwrap(); let next = (v.last().copied().unwrap_or(0) + 1) % 10; v.push(next); }))));
    div().flex().flex_col().gap(px(gg.popover_gap))
        .child(lab("Title", field_in(&g.inputs.title, w, cx).into_any_element()))
        .child(lab("Field type", div().flex().flex_col().gap(px(6.)).child(trigger).when(unfolded, |d| d.child(types)).into_any_element()))
        .when(matches!(g.at(k), 1 | 2), |d| d.child(lab("Options", opts.into_any_element())))
        .child(div().flex().items_center().justify_between().child(t("Allow several")).child(toggle(("multi", 0), cx, g.is(("multi", 0)), true)))
}
fn form_footer(cx: &mut Cx) -> Div {
    div().flex().justify_end().gap(px(8.))
        .child(plain_btn("fo-c", "Cancel").on_click(tap(cx, |g, _, cx| { g.dialog = None; g.say("Canceled", cx); })))
        .child(primary_btn("fo-o", "OK").on_click(tap(cx, |g, _, cx| { g.dialog = None; let s = g.inputs.title.read(cx).text.clone(); g.say(format!("Saved the field “{s}”"), cx); })))
}

/// The open dialog over a scrim: a click on the scrim, Cancel, OK or Esc closes it.
pub fn dialog(g: &mut Gallery, which: &'static str, w: &mut Window, cx: &mut Cx) -> Div {
    let close = |id: &'static str, label: &'static str, cx: &mut Cx| Button::outline(id).label(label).on_click(tap(cx, |g, _, _| g.dialog = None));
    let card = match which {
        "delete" => Dialog::alert("dg1").occlude().title("Delete “Weekly report”?").description("It moves to the trash and can be restored for 30 days.")
            .footer(div().flex().justify_end().gap(px(8.)).child(close("dg1-n", "Cancel", cx)).child(Button::destructive("dg1-y").label("Delete").on_click(tap(cx, |g, _, cx| { g.dialog = None; g.say("Deleted (not really)", cx); })))),
        "rename" => Dialog::new("dg2").occlude().title("Rename").closable(tap(cx, |g, _, _| g.dialog = None)).child(field_in(&g.inputs.rename, w, cx))
            .footer(div().flex().justify_end().gap(px(8.)).child(close("dg2-n", "Cancel", cx)).child(Button::primary("dg2-y").label("OK").on_click(tap(cx, |g, _, cx| { g.dialog = None; let s = g.inputs.rename.read(cx).text.clone(); g.say(format!("Renamed to “{s}”"), cx); })))),
        _ => Dialog::new("dg3").occlude().w(px(400.)).title("Add field").closable(tap(cx, |g, _, _| g.dialog = None)).child(form_body(g, w, cx)).footer(form_footer(cx)),
    };
    div().absolute().inset_0().flex().items_center().justify_center()
        .child(div().id("scrim").absolute().inset_0().bg(color::overlay()).occlude().on_click(tap(cx, |g, _, _| g.dialog = None)))
        .child(card)
}

pub fn dialogs(g: &mut Gallery, w: &mut Window, cx: &mut Cx) -> Div {
    let open = |b: Button, which: &'static str, cx: &mut Cx| b.on_click(tap(cx, move |g, _, _| g.dialog = Some(which)));
    let live = row()
        .child(item("Confirm (destructive)", open(Button::destructive("o1").label("Delete document…"), "delete", cx)))
        .child(item("Form (rename)", open(Button::outline("o2").label("Rename…"), "rename", cx)))
        .child(item("Database · new field", open(Button::primary("o3").label("New field…"), "field", cx)))
        // one input draws in one place: while a dialog holds the form, it is not drawn here too
        .child(item("The form itself (types open, options add and remove, swatches change)", if g.dialog.is_some() { small("(in the dialog)").into_any_element() } else {
            Popover::new("form").padded().w(px(340.)).child(form_body(g, w, cx)).child(form_footer(cx)).into_any_element() }));
    let still = row()
        .child(item("AlertDialog · confirm (no ×)", Dialog::alert("s-dg1").title("Delete “Weekly report”?").description("It moves to the trash and can be restored for 30 days.")
            .footer(div().flex().justify_end().gap(px(8.)).child(Button::outline("s-dg1-n").label("Cancel")).child(Button::destructive("s-dg1-y").label("Delete")))))
        .child(item("AlertDialog · small (two equal buttons)", Dialog::alert("s-dg3").small().title("Sign out?").description("The notes on this device stay.")
            .footer(crate::design::dialog::footer_buttons(w, true, [Button::outline("s-dg3-n").label("Cancel").into_any_element(), Button::primary("s-dg3-y").label("Exit").into_any_element()]))))
        .child(item("Dialog · form (typing, with ×)", Dialog::new("s-dg2").w(px(420.)).title("Rename").closable(|_, _, _| {}).child(Field::new("s-dg2-f").focused(true).child(t("Weekly report · week 47")))
            .footer(div().flex().justify_end().gap(px(8.)).child(Button::outline("s-dg2-n").label("Cancel")).child(Button::primary("s-dg2-y").label("OK")))));
    two(live, still)
}

/// A calendar in a popover, as the date pickers hold it: the month and the picked day kept in the
/// gallery (`cal`: months since year 0, 0 for 2026-12; the day's number, 0 for none).
fn calendar(g: &mut Gallery, cx: &mut Cx) -> impl IntoElement {
    let k = g.at(("cal", 0));
    let (y, m) = if k == 0 { (2026, 12) } else { ((k / 12) as i64, (k % 12) as u32 + 1) };
    let day = g.at(("cal", 1));
    let picked = (day > 0).then(|| { let (y, m, d, ..) = fdl_core::time::civil(day as u64 * 86_400 + 43_200); (y, m, d) });
    let nav = cx.listener(|g, &(y, m): &(i64, u32), _, cx| { g.pick.insert(("cal", 0), (y * 12) as usize + m as usize - 1); cx.notify(); });
    let pick = cx.listener(|g, &(y, m, d): &(i64, u32, u32), _, cx| { g.pick.insert(("cal", 1), fdl_core::time::days_from_civil(y, m, d) as usize); cx.notify(); });
    Popover::new("g-cal-pop").child(crate::design::Calendar::new("g-cal", y, m).selected(picked)
        .on_month(move |y, m, window, cx| nav(&(y, m), window, cx)).on_pick(move |d, window, cx| pick(&d, window, cx)))
}

// ---- Card、Item、Separator、ScrollArea ----

pub fn cards(g: &mut Gallery, _w: &mut Window, cx: &mut Cx) -> Div {
    let line = |k: K, title: &'static str, about: &'static str, cx: &mut Cx| Item::new(title).description(Some(about))
        .child(div().id(k).cursor_control().on_click(tap(cx, move |g, _, _| g.flip(k))).child(Switch::new(k, g.is(k))));
    let card = Card::new("card-live").w(px(420.))
        .child(line(("card-sw", 0), "Spell checking", "Underline misspelled words while typing", cx)).child(Separator::new())
        .child(line(("card-sw", 1), "Pair brackets", "Add the closing bracket when typing an opening one", cx));
    // ScrollArea: a menu capped by `Popover::fit` and a square box, each under the shared scrollbar
    let long = (0..14usize).fold(Popover::new("sa-menu").menu().fit(200.).w(px(200.)), |d, i| d.child(MenuItem::new(("sa-item", i)).icon("doc").label(format!("Item {}", i + 1)).on_click(says(cx, "Scrolling menu"))));
    let boxed = { thread_local! { static H: ScrollHandle = ScrollHandle::new(); } let h = H.with(|h| h.clone());
        div().id("sa-box").w(px(220.)).h(px(160.)).border_1().border_color(color::border()).overflow_y_scroll().track_scroll(&h).p(px(12.)).flex().flex_col().gap(px(8.))
            .children((0..16usize).map(|i| t(&format!("Line {} of the text", i + 1)))).child(crate::design::scroll::bar("gallery-sa-box", &h, 0.)) };
    let padded = Card::new("card-padded").padded().w(px(360.))
        .child(crate::design::CardHeader::new("Sync to the cloud").description("The same notes on all your devices."))
        .child(crate::design::CardContent::new().child(t("Changes reach your other devices in seconds.")))
        .child(crate::design::CardFooter::footer().gap(px(8.)).child(Button::primary("card-padded-go").label("Start syncing").on_click(says(cx, "Start syncing"))));
    let live = row().child(item("Card + Item (a settings group, live switches)", card)).child(item("Card · padded (Header / Content / Footer)", padded))
        .child(item("ScrollArea · menu of limited height (shown on overflow, draggable)", long)).child(item("ScrollArea · box", boxed));
    let still = row()
        .child(item("Separator · horizontal / vertical", div().w(px(200.)).flex().flex_col().gap(px(12.)).child(t("Mon")).child(Separator::new()).child(div().h(px(20.)).flex().gap(px(12.)).child(t("Left")).child(Separator::new().vertical()).child(t("Right")))));
    two(live, still)
}

// ---- toast ----

const LONG: &str = "Opened “My Obsidian vault (reading notes, work logs and travel plans, 2019—2026)” where it is: what you change in Obsidian shows here, and what you change here is written back to the same files";

/// The toasts the toast page's buttons and samples show.
fn sample(which: usize) -> Toast {
    match which {
        0 => Toast::new(ToastTone::Success, "Copied as Markdown"),
        1 => Toast::new(ToastTone::Error, "Export failed. Please try again."),
        2 => Toast::new(ToastTone::Info, "Importing…"),
        3 => Toast::new(ToastTone::Success, "Copied “Weekly report” to “Work”").description("The original folder stays as it was"),
        4 => Toast::new(ToastTone::Success, "Deleted “Weekly report”").action("Undo", |_, _| {}),
        5 => Toast::new(ToastTone::Info, LONG),
        7 => Toast::new(ToastTone::Info, "MoonNotes 0.2.7 is ready; restart to update").action("Restart now", |_, _| {}).cancel("Later", |_, _| {}).lasting(),
        _ => Toast::new(ToastTone::Info, "Syncing 3 files").description("Close it with the × for now").close_button(),
    }
}

pub fn toasts(_g: &mut Gallery, _w: &mut Window, cx: &mut Cx) -> Div {
    let push = |id: &'static str, name: &'static str, which: &'static [usize], cx: &mut Cx| Button::outline(id).label(name).on_click(cx.listener(move |_, _, window: &mut Window, cx| {
        for &i in which {
            let t = sample(i);
            // the action says it ran, here at the panel's foot
            let t = if i == 4 { let me = cx.entity().downgrade(); t.action("Undo", move |_, cx| { let _ = me.update(cx, |g, cx| g.say("Undid “Deleted “Weekly report””", cx)); }) } else { t };
            crate::design::toast::show(window.window_handle(), t, cx);
        }
    }));
    let live = row()
        .child(item("Pops up at the bottom right (at the top on a phone; hover pauses and expands, drag down past 45 or Esc closes the front one)", div().flex().flex_wrap().gap(px(8.)).w(px(560.))
            .child(push("tp-ok", "Success", &[0], cx)).child(push("tp-err", "Error", &[1], cx)).child(push("tp-info", "Toasts", &[2], cx))
            .child(push("tp-desc", "With a description", &[3], cx)).child(push("tp-act", "With Undo (6 s)", &[4], cx)).child(push("tp-long", "Long text", &[5], cx))
            .child(push("tp-close", "With a close button", &[6], cx)).child(push("tp-cancel", "With Later (stays)", &[7], cx)).child(push("tp-stack", "Three in a row (stacked)", &[0, 3, 4], cx))));
    let col = |v: &[usize]| v.iter().fold(div().flex().flex_col().gap(px(14.)), |d, &i| d.child(sample(i)));
    let still = row()
        .child(item("Toast · success / error / info", col(&[0, 1, 2])))
        .child(item("With a description / an action / a close button", col(&[3, 4, 6])))
        .child(item("Long text wraps, never cut", col(&[5])))
        .child(item("Action + cancel (update ready)", col(&[7])));
    two(live, still)
}

// ---- panel ----

pub fn panels(g: &mut Gallery, w: &mut Window, cx: &mut Cx) -> Div {
    let gg = geo();
    let mut filter = Popover::new("p-filter").padded().gap(px(gg.panel_gap)).w(px(560.))
        .child(panel_title("Filter"))
        .child(div().flex().items_center().gap(px(8.)).text_size(px(text_sm())).text_color(color::muted_foreground()).child("Match").child(small_select(g, ("all", 0), &["all", "any"], 76., cx)).child("Conditions"));
    for (n, &c) in g.rows["filter"].clone().iter().enumerate() {
        let value = if n == 1 && c == 1 { small_in(&g.inputs.value, "", w, cx).flex_1().into_any_element() } else { pick_box(("pf-v", c), div().flex().gap(px(4.)).child(tag("Reading", 0)).child(tag("Next", 9))).flex_1().into_any_element() };
        filter = filter.child(div().flex().items_center().gap(px(8.)).child(field_select(g, ("pf-f", c), 148., cx)).child(small_select(g, ("pf-o", c), &OPS, 108., cx))
            .child(div().flex_1().flex().child(value)).child(close_btn(("pf-x", c)).on_click(tap(cx, move |g, _, _| { g.rows.get_mut("filter").unwrap().retain(|&x| x != c); }))));
    }
    let filter = filter.child(div().flex().child(ghost_btn("pf-add", "plus", "Add condition").on_click(tap(cx, |g, _, _| { let v = g.rows.get_mut("filter").unwrap(); let n = v.iter().max().map_or(0, |m| m + 1); v.push(n); g.pick.insert(("pf-f", n), 2); }))));
    let mut sort = Popover::new("p-sort").padded().gap(px(gg.panel_gap)).w(px(400.)).child(panel_title("Sort by"));
    for &c in g.rows["sort"].clone().iter() {
        sort = sort.child(div().flex().items_center().gap(px(8.)).child(field_select(g, ("ps-f", c), 140., cx)).child(segs(g, ("ps-s", c), &["A → Z", "Z → A"], cx).flex_1())
            .child(close_btn(("ps-x", c)).on_click(tap(cx, move |g, _, _| { g.rows.get_mut("sort").unwrap().retain(|&x| x != c); }))));
    }
    let sort = sort.child(div().flex().child(ghost_btn("ps-add", "plus", "Add sort").on_click(tap(cx, |g, _, _| { let v = g.rows.get_mut("sort").unwrap(); let n = v.iter().max().map_or(0, |m| m + 1); v.push(n); }))));
    let mut list = Popover::new("p-fl").menu().w(px(280.))
        .child(div().h(px(36.)).px(px(12.)).mb(px(4.)).flex().items_center().gap(px(6.)).border_b_1().border_color(color::border()).child(icon("search", 14., color::placeholder())).child(faint("Search fields")));
    for (i, (glyph, name)) in FIELDS.iter().enumerate() {
        let first = i == 0;
        let shown = first || g.is(("fl", i));
        let fg = if shown { color::foreground() } else { color::placeholder() };
        list = list.child(list_row(("pl", i)).h(px(34.)).gap(px(6.))
            .when(!first, |d| d.child(div().flex_none().cursor(CursorStyle::OpenHand).child(icon("grip-vertical", 14., color::placeholder()))))
            .child(icon(glyph, 15., if shown { color::muted_foreground() } else { color::placeholder() }))
            .child(div().text_color(fg).child(name.to_string()))
            .when(first, |d| d.child(icon("ft-lock", 14., color::muted_foreground())))
            .child(div().flex_1())
            .when(!first, |d| d.child(toggle(("fl", i), cx, shown, true))));
        if first { list = list.child(menu_rule()); }
    }
    let list = list.child(menu_rule()).child(div().px(px(6.)).flex().gap(px(4.))
            .child(ghost_btn("pl-a", "", "Show all").on_click(tap(cx, |g, _, _| for i in 1..5 { g.on.insert(("fl", i)); })))
            .child(ghost_btn("pl-n", "", "Hide all").on_click(tap(cx, |g, _, _| for i in 1..5 { g.on.remove(&("fl", i)); }))))
        .child(menu_rule()).child(menu_item("pl-add", "plus", "Add field", false).on_click(says(cx, "Add field")));
    let pk = g.at(("pk", 0));
    let color_panel = Popover::new("p-color").padded().gap(px(gg.panel_gap)).w(px(560.))
        .child(panel_title("Color rows"))
        .child(div().flex().items_center().gap(px(8.)).child(swatch("pk-s", tag_colors(pk as u8).0, gg.field_sm_h, true)).child(field_select(g, ("pk-f", 0), 120., cx)).child(small_select(g, ("pk-o", 0), &OPS, 108., cx))
            .child(pick_box("pk-v", div().flex().child(tag("Set aside", 3))).flex_1()).child(close_btn("pk-x").on_click(says(cx, "Remove condition"))))
        .child(swatches(g, ("pk", 0), 10, 22., cx))
        .child(div().flex().child(ghost_btn("pk-add", "plus", "Add condition").on_click(says(cx, "Add condition"))));
    let live = row().child(item("Filter (conditions add and remove; fields, operators and values change)", filter)).child(item("Sort", sort)).child(item("Fields (switches show and hide)", list)).child(item("Color (click a swatch to change it)", color_panel));
    div().flex().flex_col().gap(px(32.)).child(group("Live", live))
}

// ---- Tools columns ----

pub fn bars(g: &mut Gallery, _w: &mut Window, cx: &mut Cx) -> Div {
    const TOOLS: [(&str, usize); 6] = [("view-settings", 1), ("text-search", 2), ("view-list", 1), ("sort-down", 2), ("list", 1), ("palette", 1)];
    let mut tools = div().flex().items_center().gap(px(4.)).child(Button::ghost("tb-a").icon("plus").on_click(says(cx, "Add record")));
    for (i, (glyph, n)) in TOOLS.iter().enumerate() {
        let k = ("tb", i);
        tools = tools.child(tool_btn(k, glyph, if g.is(k) { *n } else { 0 }).on_click(tap(cx, move |g, _, _| g.flip(k))));
    }
    let bar = div().w(px(620.)).h(px(44.)).px(px(12.)).flex().items_center().justify_between().border_b_1().border_color(line())
        .child(tools)
        .child(div().flex().items_center().gap(px(4.)).child(Button::ghost("tb-u").icon("undo").on_click(says(cx, "Undo"))).child(Button::ghost("tb-r").icon("redo").on_click(says(cx, "Redo")))
            .child(Button::ghost("tb-f").icon("search").on_click(tap(cx, |g, _, _| { g.on.remove(&("find-off", 0)); }))).child(Button::ghost("tb-m").icon("ellipsis").on_click(says(cx, "More"))));
    let selbar = if g.is(("sel-off", 0)) { ghost_btn("sb-back", "undo", "Select 3 more").on_click(tap(cx, |g, _, _| { g.on.remove(&("sel-off", 0)); })).into_any_element() } else {
        Popover::new("selbar").h(px(44.)).px(px(12.)).flex().flex_row().items_center().gap(px(8.))
            .child(t("3 records selected")).child(div().w(px(1.)).h(px(16.)).bg(color::border()))
            .child(ghost_btn("sb-1", "copy", "Duplicate").on_click(says(cx, "Duplicate"))).child(ghost_btn("sb-2", "bin", "Delete").on_click(says(cx, "Delete")))
            .child(ghost_btn("sb-3", "x", "Deselect").on_click(tap(cx, |g, _, _| { g.on.insert(("sel-off", 0)); }))).into_any_element()
    };
    let at = g.at(("found", 0));
    let find = if g.is(("find-off", 0)) { small("Closed (open it again with Search in the toolbar)").into_any_element() } else {
        Popover::new("find").h(px(40.)).w(px(320.)).px(px(10.)).flex().flex_row().items_center().gap(px(6.))
            .child(icon("search", 14., color::placeholder())).child(text_in(&g.inputs.find, div().flex_1().min_w_0().flex().items_center(), cx)).child(small(&format!("{}/7", at + 1)))
            .child(Button::ghost("fb-p").icon("chevron-left").sized(ButtonSize::Xs).on_click(tap(cx, |g, _, _| { let n = g.at(("found", 0)); g.pick.insert(("found", 0), (n + 6) % 7); })))
            .child(Button::ghost("fb-n").icon("chevron-right").sized(ButtonSize::Xs).on_click(tap(cx, |g, _, _| { let n = g.at(("found", 0)); g.pick.insert(("found", 0), (n + 1) % 7); })))
            .child(Button::ghost("fb-x").icon("x").sized(ButtonSize::Xs).on_click(tap(cx, |g, _, _| { g.on.insert(("find-off", 0)); }))).into_any_element()
    };
    // Focus Mode's header: empty until the pointer is on it (`focus::focus_bar`)
    let lit = g.is(("focus-top", 0));
    let focus = div().id("focus-top").w(px(420.)).h(px(48.)).px(px(12.)).flex().items_center().border_b_1().border_color(line())
        .on_hover(tap(cx, |g, _, _| g.flip(("focus-top", 0))))
        .justify_end().child(div().opacity(if lit { 1. } else { 0. }).child(crate::focus::exit_button("focus-exit").on_click(says(cx, "Exit"))));
    let live = row().child(item("Toolbar (a click switches a tool)", bar)).child(item("The bar for ticked records", selbar)).child(item("Search in the table (type; previous / next)", find))
        .child(item("The top bar in Focus Mode (shows under the pointer)", focus));
    div().flex().flex_col().gap(px(32.)).child(group("Live", live))
}

// ---- Table ----

const BOOKS: [(&str, &str, u8, &str, usize, f32); 4] = [("Spectacular Bodies", "Martin Kemp", 9, "Next", 4, 0.0), ("Books of the Body", "Andrea Carlino", 0, "Reading", 3, 0.45),
    ("Objectivity", "Lorraine Daston", 1, "Finished", 5, 1.0), ("The Body Emblazoned", "Jonathan Sawday", 3, "Set aside", 2, 0.2)];

pub fn grid(g: &mut Gallery, _w: &mut Window, cx: &mut Cx) -> Div {
    let gg = geo();
    let (rh, hh) = (gg.row_medium, gg.table_head);
    let cols = [("ft-text", "Title", 190.), ("ft-text", "Author", 150.), ("ft-select", "Status", 110.), ("star", "Rating", 100.), ("ft-number", "Progress", 110.)];
    let width: f32 = GUTTER_W + cols.iter().map(|c| c.2).sum::<f32>();
    let recs = g.rows["grid"].clone();
    let n = recs.len();
    let all = n > 0 && (0..n).all(|r| g.is(("rowchk", r)));
    let (r0, r1) = (g.cell.0.min(g.anchor.0), g.cell.0.max(g.anchor.0));
    let (c0, c1) = (g.cell.1.min(g.anchor.1), g.cell.1.max(g.anchor.1));
    let col_sel = g.pick.get(&("col", 0)).copied();
    let mut head = div().flex().h(px(hh)).bg(header_bg()).border_b_1().border_color(line())
        .child(div().id("all").w(px(GUTTER_W)).h_full().flex().items_center().justify_center().border_r_1().border_color(line()).cursor_control().child(checkbox(all))
            .on_click(tap(cx, move |g, _, _| for r in 0..n { if all { g.on.remove(&("rowchk", r)); } else { g.on.insert(("rowchk", r)); } })));
    for (i, (glyph, name, w)) in cols.iter().enumerate() {
        let on = col_sel == Some(i + 1);
        head = head.child(div().id(("hd", i)).w(px(*w)).h_full().px(px(cell_pad_x())).flex().items_center().gap(px(4.)).border_r_1().border_color(line()).cursor_default()
            .when(on, |d| d.bg(sel_header())).hover(|s| s.bg(color::accent()))
            .on_click(tap(cx, move |g, _, _| { if g.pick.get(&("col", 0)) == Some(&(i + 1)) { g.pick.remove(&("col", 0)); } else { g.pick.insert(("col", 0), i + 1); } }))
            .child(icon(glyph, 16., color::placeholder())).child(div().flex_1().text_size(px(text_sm())).text_color(header_text()).child(name.to_string()))
            .when(on, |d| d.child(icon("chevron-down", 13., color::muted_foreground()))));
    }
    let folded = g.is(("fold", 0));
    let mut body = div().flex().flex_col();
    for (r, &b) in recs.iter().enumerate() {
        if folded && BOOKS[b % 4].3 == "Reading" { continue; }
        let (title, author, slot, status, stars, prog) = BOOKS[b % 4];
        let checked = g.is(("rowchk", r));
        let stars = div().flex().gap(px(2.)).children((1..=5usize).map(|s| icon("star", 14., if s <= stars { star() } else { color::border() })));
        let bar = div().flex().items_center().gap(px(6.)).w_full().child(div().flex_1().h(px(6.)).rounded(px(3.)).bg(color::muted()).child(div().h_full().rounded(px(3.)).bg(color::primary()).w(relative(prog))))
            .child(small(&format!("{}%", (prog * 100.) as u32)));
        let vals: [AnyElement; 5] = [t(title).into_any_element(), t(author).into_any_element(), tag(status, slot).into_any_element(), stars.into_any_element(), bar.into_any_element()];
        let mut line_ = div().flex().h(px(rh)).border_b_1().border_color(line()).when(b == 3, |d| d.bg(row_tint(2)))
            .child(div().id(("gut", r)).w(px(GUTTER_W)).h_full().flex().items_center().justify_center().border_r_1().border_color(line()).cursor_control().when(checked, |d| d.bg(sel_bg()))
                .on_click(tap(cx, move |g, _, _| g.flip(("rowchk", r))))
                .child(if checked { checkbox(true).into_any_element() } else { small(&format!("{}", r + 1)).into_any_element() }));
        for (c, v) in vals.into_iter().enumerate() {
            let in_range = (r0..=r1).contains(&r) && (c0..=c1).contains(&c);
            let picked = in_range || checked || col_sel == Some(c + 1);
            line_ = line_.child(div().id(("c", r * 8 + c)).relative().w(px(cols[c].2)).h_full().px(px(cell_pad_x())).flex().items_center().border_r_1().border_color(line()).overflow_hidden()
                .when(picked, |d| d.bg(sel_bg()))
                .on_click(cx.listener(move |g, e: &ClickEvent, _, cx| { g.cell = (r, c); if !e.modifiers().shift { g.anchor = (r, c); } g.pick.remove(&("col", 0)); cx.notify(); }))
                .child(v)
                .when(g.cell == (r, c), |d| d.child(div().absolute().inset_0().border_2().border_color(ring()))));
        }
        body = body.child(line_);
    }
    let add = div().id("add-rec").flex().h(px(gg.add_row_h)).items_center().gap(px(6.)).pl(px(GUTTER_W + cell_pad_x())).text_size(px(text_sm())).text_color(color::muted_foreground()).cursor_control().hover(|s| s.bg(color::accent()))
        .on_click(tap(cx, |g, _, _| { let v = g.rows.get_mut("grid").unwrap(); let next = v.len(); v.push(next); }))
        .child(icon("plus", 14., color::muted_foreground())).child("Add record");
    let footer = div().flex().h(px(gg.footer_h)).items_center().justify_between().px(px(cell_pad_x())).border_t_1().border_color(line()).child(small(&format!("{n} records"))).child(small("Average 1,240"));
    let table = div().w(px(width)).rounded(px(frame_r())).shadow(crate::design::shadow::frame()).overflow_hidden().bg(color::background())
        .child(head).child(body).child(add).child(footer);
    let groupbar = div().id("group").w(px(width)).h(px(gg.group_h)).px(px(12.)).flex().items_center().gap(px(6.)).rounded(px(gg.tool_r)).bg(color::muted()).cursor_default()
        .on_click(tap(cx, |g, _, _| g.flip(("fold", 0))))
        .child(icon("chevron-down", 14., color::muted_foreground()).with_transformation(Transformation::rotate(percentage(if folded { -0.25 } else { 0. })))).child(tag("Reading", 0)).child(small("Click to collapse / expand the Reading group"));
    let live = row().child(item(&format!("Header {hh} · row height {rh} · click a cell, ⇧-click for a range, a header for its column, a row number to tick; row 4 is colored"), div().flex().flex_col().gap(px(12.)).child(groupbar).child(table)));
    div().flex().flex_col().gap(px(32.)).child(group("Live", live))
}

// ---- Record details ----

pub fn record(g: &mut Gallery, w: &mut Window, cx: &mut Cx) -> Div {
    let gg = geo();
    let at = g.at(("rec", 0));
    let (title, author, ..) = BOOKS[at];
    let prop = |glyph: &str, name: &str, value: AnyElement| div().flex().items_start().gap(px(12.))
        .child(div().w(px(120.)).h(px(gg.field_h)).flex().items_center().gap(px(6.)).child(icon(glyph, 14., color::muted_foreground())).child(div().text_size(px(text_sm())).text_color(color::muted_foreground()).child(name.to_string())))
        .child(div().flex_1().child(value));
    let hov = |id: &'static str| div().id(id).w_full().min_h(px(gg.field_h)).px(px(8.)).flex().items_center().rounded(px(gg.tool_r)).cursor_default().hover(|s| s.bg(color::accent()));
    let sk = ("rst", 0);
    let (sname, sslot) = OPTIONS[g.at(sk)];
    let status_menu = option_list(g, sk, w, cx);
    let status = drop(g, sk, hov("r-st").child(tag(sname, sslot)), status_menu, cx);
    let owned = g.is(("own", 0));
    let pages = if typing(&g.inputs.pages, w, cx) { field_in(&g.inputs.pages, w, cx).into_any_element() } else {
        text_in(&g.inputs.pages, div().w_full().h(px(gg.field_h)).px(px(8.)).flex().items_center().rounded(px(gg.tool_r)).hover(|s| s.bg(color::accent())), cx).into_any_element() };
    let panel = Popover::new("rec").w(px(520.)).flex().flex_col()
        .child(div().h(px(48.)).px(px(12.)).flex().items_center().gap(px(4.)).border_b_1().border_color(color::border())
            .child(div().id("r-up").size(px(gg.tool_h)).flex().items_center().justify_center().rounded(px(gg.tool_r)).cursor_control().hover(|s| s.bg(color::accent()))
                .child(chevron(true).size(px(16.))).on_click(tap(cx, |g, _, _| { let n = g.at(("rec", 0)); g.pick.insert(("rec", 0), (n + 3) % 4); })))
            .child(Button::ghost("r-dn").icon("chevron-down").on_click(tap(cx, |g, _, _| { let n = g.at(("rec", 0)); g.pick.insert(("rec", 0), (n + 1) % 4); })))
            .child(small(&format!("{}/4", at + 1))).child(div().flex_1()).child(Button::ghost("r-more").icon("ellipsis").on_click(says(cx, "More"))).child(Button::ghost("r-x").icon("x").on_click(says(cx, "Close"))))
        .child(div().p(px(20.)).flex().flex_col().gap(px(4.))
            .child(div().pb(px(12.)).text_size(px(20.)).text_color(color::foreground()).child(title))
            .child(prop("ft-text", "Author", hov("r-au").child(t(author)).on_click(says(cx, "Author")).into_any_element()))
            .child(prop("ft-select", "Status", status.into_any_element()))
            .child(prop("ft-number", "Pages", pages))
            .child(prop("ft-date", "Started", hov("r-sd").child(t("2026/11/02")).on_click(says(cx, "Started")).into_any_element()))
            .child(prop("ft-check", "Owned", hov("r-ow").child(checkbox(owned)).on_click(tap(cx, |g, _, _| g.flip(("own", 0)))).into_any_element()))
            .child(prop("ft-person", "Lent to", hov("r-lt").child(person("Okafor", 0)).on_click(says(cx, "Lent to")).into_any_element()))
            .child(div().pt(px(8.)).flex().gap(px(4.)).child(ghost_btn("r-hid", "view-settings", "1 hidden field").on_click(says(cx, "1 hidden field"))).child(ghost_btn("r-add", "plus", "Add field").on_click(says(cx, "Add field")))));
    let live = row().child(item("Record details (page through records; Status, Pages and Owned change)", panel));
    div().flex().flex_col().gap(px(32.)).child(group("Live", live))
}

// ---- cell Editor ----

pub fn editors(g: &mut Gallery, w: &mut Window, cx: &mut Cx) -> Div {
    let month = g.at(("month", 0)) as i32; // 0-based, 2026
    // the 1st's weekday (Monday 0) and the month's length, 2026
    let (first, days) = { let m = month + 1; let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4]; let y = if m < 3 { 2025 } else { 2026 };
        let dow = (y + y / 4 - y / 100 + y / 400 + t[(m - 1) as usize] + 1) % 7; ((dow + 6) % 7, [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][(m - 1) as usize]) };
    let picked = g.at(("day", 0)) as i32;
    let mut cal = div().px(px(12.)).flex().flex_col().gap(px(2.))
        .child(div().flex().children(["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].into_iter().map(|d| div().size(px(32.)).flex().items_center().justify_center().text_size(px(text_xs())).text_color(color::placeholder()).child(d))));
    for week in 0..((first + days + 6) / 7) {
        let mut r = div().flex();
        for wd in 0..7 {
            let d = week * 7 + wd - first + 1;
            if d < 1 || d > days { r = r.child(div().size(px(32.))); continue; }
            let (today, on) = (month == 10 && d == 22, d == picked);
            r = r.child(div().size(px(32.)).flex().items_center().justify_center().child(div().id(("d", d as usize)).size(px(28.)).rounded_full().flex().items_center().justify_center().text_size(px(text_sm())).cursor_control()
                .when(on, |x| x.bg(color::primary()).text_color(color::primary_foreground()))
                .when(today && !on, |x| x.border_1().border_color(color::ring()).text_color(color::foreground()))
                .when(!on && !today, |x| x.text_color(color::foreground()).hover(|s| s.bg(color::accent())))
                .on_click(tap(cx, move |g, _, _| { g.pick.insert(("day", 0), d as usize); }))
                .child(format!("{d}"))));
        }
        cal = cal.child(r);
    }
    let date = Popover::new("date").w(px(248.)).py(px(10.)).flex().flex_col()
        .child(div().px(px(12.)).pb(px(6.)).flex().items_center().child(div().flex_1().text_size(px(text_sm())).text_color(color::foreground()).child(format!("2026-{}", month + 1)))
            .child(Button::ghost("d-p").icon("chevron-left").sized(ButtonSize::Xs).on_click(tap(cx, |g, _, _| { let m = g.at(("month", 0)); g.pick.insert(("month", 0), (m + 11) % 12); })))
            .child(Button::ghost("d-n").icon("chevron-right").sized(ButtonSize::Xs).on_click(tap(cx, |g, _, _| { let m = g.at(("month", 0)); g.pick.insert(("month", 0), (m + 1) % 12); }))))
        .child(cal).child(menu_rule())
        .child(div().px(px(12.)).flex().justify_between()
            .child(ghost_btn("d-t", "", "Today").on_click(tap(cx, |g, _, _| { g.pick.insert(("month", 0), 10); g.pick.insert(("day", 0), 22); })))
            .child(ghost_btn("d-c", "", "Clear").on_click(tap(cx, |g, _, _| { g.pick.insert(("day", 0), 0); }))));
    let q = g.inputs.links.read(cx).text.to_lowercase();
    let mut links = Popover::new("links").w(px(300.)).py(px(6.)).flex().flex_col()
        .child(div().px(px(12.)).pb(px(6.)).child(small("Link to “Authors”")))
        .child(div().px(px(8.)).pb(px(6.)).child(small_in(&g.inputs.links, "search", w, cx)));
    for (i, name) in ["Martin Kemp", "Andrea Carlino", "Lorraine Daston", "Jonathan Sawday"].iter().enumerate() {
        if !q.is_empty() && !name.to_lowercase().contains(&q) { continue; }
        links = links.child(list_row(("lk", i)).h(px(34.)).child(checkbox(g.is(("lk", i)))).child(t(name)).on_click(tap(cx, move |g, _, _| g.flip(("lk", i)))));
    }
    let edit = Popover::new("edit").w(px(260.)).py(px(6.)).flex().flex_col()
        .child(div().px(px(12.)).pb(px(4.)).child(small("Option name")))
        .child(div().px(px(12.)).child(small_in(&g.inputs.option, "", w, cx)))
        .child(div().px(px(12.)).pt(px(10.)).child(small("Color")))
        .child(div().px(px(12.)).py(px(8.)).child(swatches(g, ("es", 0), 20, 20., cx)))
        .child(menu_rule()).child(menu_item("e-del", "bin", "Delete option", true).on_click(says(cx, "Delete option")));
    let name = g.inputs.option.read(cx).text.clone();
    let live = row()
        .child(item("Date (pick a day, page months, today / clear)", date))
        .child(item("Linked records (search, click a row to tick)", links))
        .child(item("Edit options (rename, recolor)", div().flex().flex_col().gap(px(10.)).child(edit).child(div().flex().items_center().gap(px(6.)).child(small("Result: ")).child(tag(if name.is_empty() { " " } else { &name }, g.at(("es", 0)) as u8)))));
    div().flex().flex_col().gap(px(32.)).child(group("Live", live))
}

// ---- Editor Tools bar ----

/// A toolbar as the editor's selection toolbar lays it out: T▾ | ≡▾ | six marks, A▾ | More.
fn text_toolbar(id: &'static str, pressed: [bool; 6], open: Option<usize>, live: Option<&Gallery>, cx: &mut Cx) -> crate::design::Toolbar {
    use crate::design::{ButtonGroup, ButtonGroupSeparator, Toggle, Toolbar};
    const MARKS: [&str; 6] = ["bold", "strikethrough", "italic", "underline", "link", "code"];
    let trigger = |k: usize, ic: &'static str| Button::ghost((id, k)).sized(ButtonSize::Sm).editor_icon(ic).icon_end("chevron-down").has_popup().selected(open == Some(k));
    let turn = if live.is_some() { trigger(0, "type").on_click(tap(cx, |g, _, _| g.flip(("tb-turn", 0)))) } else { trigger(0, "type") };
    let mut bar = Toolbar::new(id).child(turn).child(ButtonGroupSeparator::new()).child(trigger(1, "align-left")).child(ButtonGroupSeparator::new());
    for (i, ic) in MARKS.iter().enumerate() {
        let k = ("tbm", i);
        let t = Toggle::tool((id, 10 + i)).editor_icon(*ic).pressed(match live { Some(g) => g.is(k), None => pressed[i] });
        bar = bar.child(if live.is_some() && i != 4 { t.on_click(tap(cx, move |g, _, _| g.flip(k))) } else { t });
    }
    // the A shows the last colours (content): the editor's default, the light-yellow highlight
    let hl = crate::editor_theme::bg_color("light-yellow").unwrap_or(color::muted());
    let a = div().size(px(20.)).rounded(px(2.)).bg(hl).flex().items_center().justify_center().text_size(px(16.)).text_color(crate::theme::on_mark(color::foreground(), hl)).child("A");
    bar.child(ButtonGroup::new().child(Button::ghost((id, 20usize)).sized(ButtonSize::Sm).child(a)).child(Button::ghost((id, 21usize)).sized(ButtonSize::Sm).icon("chevron-down").has_popup().selected(open == Some(2))))
        .child(ButtonGroupSeparator::new())
        .child(Button::ghost((id, 22usize)).sized(ButtonSize::Sm).editor_icon("layout-grid").has_popup().selected(open == Some(3)))
}

/// The same in an agent's panel: ending in |, Ask Codex, the primary button (editor/agent_note.rs).
fn agent_toolbar(id: &'static str, host: &str, cx: &mut Cx) -> crate::design::Toolbar {
    use crate::design::{ButtonGroup, ButtonGroupSeparator, Toggle, Toolbar};
    const MARKS: [&str; 6] = ["bold", "strikethrough", "italic", "underline", "link", "code"];
    let trigger = |k: usize, ic: &'static str| Button::ghost((id, k)).sized(ButtonSize::Sm).editor_icon(ic).icon_end("chevron-down");
    let mut bar = Toolbar::new(id).child(trigger(0, "type")).child(ButtonGroupSeparator::new()).child(trigger(1, "align-left")).child(ButtonGroupSeparator::new());
    for (i, ic) in MARKS.iter().enumerate() { bar = bar.child(Toggle::tool((id, 10 + i)).editor_icon(*ic)); }
    let a = div().size(px(20.)).rounded(px(2.)).flex().items_center().justify_center().text_size(px(16.)).text_color(color::foreground()).child("A");
    bar.child(ButtonGroup::new().child(Button::ghost((id, 20usize)).sized(ButtonSize::Sm).child(a)).child(Button::ghost((id, 21usize)).sized(ButtonSize::Sm).icon("chevron-down")))
        .child(ButtonGroupSeparator::new())
        .child(Button::ghost((id, 22usize)).sized(ButtonSize::Sm).editor_icon("layout-grid"))
        .child(ButtonGroupSeparator::new())
        .child(crate::agent_panel::ask_button((id, 23usize), host).on_click(says(cx, "Ask: quote the selected text in the chat")))
}

pub fn toolbars(g: &mut Gallery, _w: &mut Window, cx: &mut Cx) -> Div {
    use crate::design::toolbar::{HANDLE_NARROW_W, block_handle};
    use crate::design::{ButtonGroup, Toggle, ToggleSize};
    let open = g.is(("tb-turn", 0)).then_some(0);
    let turn = text_toolbar("tbl", [false; 6], open, Some(g), cx);
    let turn = if open.is_some() {
        turn.overlay(div().absolute().top(px(44.)).left(px(4.)).child(Popover::new("tbl-menu").menu().w(px(200.))
            .child(MenuItem::new("tbl-m0").editor_icon("type").label("Text").checked(true).on_click(tap(cx, |g, _, _| g.flip(("tb-turn", 0)))))
            .child(MenuItem::new("tbl-m1").editor_icon("heading-1").label("Heading 1").checked(false).on_click(tap(cx, |g, _, _| g.flip(("tb-turn", 0)))))))
    } else { turn };
    let toggles = div().flex().items_center().gap(px(4.)).children(["bold", "italic", "underline"].iter().enumerate().map(|(i, ic)| {
        let k = ("tgl", i);
        Toggle::tool(k).editor_icon(*ic).pressed(g.is(k)).on_click(tap(cx, move |g, _, _| g.flip(k)))
    }));
    // one tab stop each; ← → move round the group, ↩ / space pick (ToggleGroup), or the arrows pick (radio)
    let group = |id: &'static str, k: &'static str, radio: bool, joined: bool, cx: &mut Cx| {
        let gal = cx.entity().downgrade();
        let at = g.at((k, 0));
        let mut tg = crate::design::ToggleGroup::new(id).spacing(crate::design::toolbar::TOOLBAR_GAP).children(["align-left", "align-center", "align-right"].iter().enumerate().map(|(i, ic)| {
            let t = Toggle::tool((id, i)).editor_icon(*ic).pressed(at == i).on_click(tap(cx, move |g, _, _| { g.pick.insert((k, 0), i); }));
            if joined { t.outline() } else { t }
        }));
        if joined { tg = tg.spacing(0.); }
        if radio { tg = tg.on_move(move |i, _, cx| { let _ = gal.update(cx, |g, cx| { g.pick.insert((k, 0), i); cx.notify() }); }); }
        tg
    };
    let groups = div().flex().items_center().gap(px(16.)).child(group("tgg0", "tgg-a", false, false, cx)).child(group("tgg1", "tgg-b", true, true, cx));
    let handles = div().flex().items_center().gap(px(16.))
        .child(block_handle(900, Some(crate::editor_ui::icon("list-ordered", 12., crate::editor::overlays::kind_color(&crate::model::BlockKind::Bullet))), 42., g.is(("hdl", 0))).on_click(tap(cx, |g, _, _| g.flip(("hdl", 0)))))
        .child(block_handle(901, None, 28., g.is(("hdl", 1))).on_click(tap(cx, |g, _, _| g.flip(("hdl", 1)))));
    let live = row()
        .child(item("Toolbar (as over selected text; T▾ opens, marks switch)", div().pb(px(if open.is_some() { 96. } else { 0. })).child(turn)))
        .child(item("Toggle (sm)", toggles))
        .child(item("ToggleGroup (single: arrow keys move, ↩ picks) / joined, arrow keys pick (RadioGroup)", groups))
        .child(item("Block handle (a click = menu open)", handles))
        .child(item("The toolbar in the agent panel (its primary button, Ask Codex, at the right)", agent_toolbar("tba", "Codex", cx)))
        .child(item("Agent panel · cells of a database / elements of a board selected (Ask Codex)", div().flex().items_center().gap(px(16.))
            .child(crate::agent_panel::table_ask_bar("tb-agent-cells", "6 cells selected".into(), crate::agent_panel::ask_button("tb-agent-cells-ask", "Codex").on_click(says(cx, "Ask: quote the selected cells as a Markdown table in the chat"))))
            .child(crate::design::Toolbar::new("tb-agent-board").child(crate::agent_panel::ask_button("tb-agent-board-ask", "Codex").on_click(says(cx, "Ask: quote the elements' text and ids in the chat"))))));
    let t = |id: &'static str| Toggle::tool(id).editor_icon("bold");
    let still = row()
        .child(item("Toggle sm · off / on / disabled / on and disabled", div().flex().gap(px(8.)).child(t("ts0")).child(t("ts1").pressed(true)).child(t("ts2").disabled(true)).child(t("ts3").pressed(true).disabled(true))))
        .child(item("Toggle default / lg · with text", div().flex().items_center().gap(px(8.)).child(t("td0").sized(ToggleSize::Default).pressed(true)).child(t("tl0").sized(ToggleSize::Lg)).child(Toggle::tool("tlb").editor_icon("italic").label("Italic").sized(ToggleSize::Default))))
        .child(item("Toggle outline · off / on", div().flex().gap(px(8.)).child(t("to0").outline()).child(t("to1").outline().pressed(true))))
        .child(item("ButtonGroup · outline / ghost split button", div().flex().gap(px(16.))
            .child(ButtonGroup::new().child(Button::outline("bg0").sized(ButtonSize::Sm).label("Merge")).child(Button::outline("bg1").sized(ButtonSize::Sm).icon("chevron-down").has_popup()))
            .child(ButtonGroup::new().child(Button::ghost("bg2").sized(ButtonSize::Sm).label("Apply")).child(Button::ghost("bg3").sized(ButtonSize::Sm).icon("chevron-down").has_popup().selected(true)))))
        .child(item("Toolbar · bold on", text_toolbar("tbs0", [true, false, false, false, false, false], None, None, cx)))
        .child(item("Toolbar · T▾ open", text_toolbar("tbs1", [false; 6], Some(0), None, cx)))
        .child(item("Toolbar · A▾ open", text_toolbar("tbs2", [false; 6], Some(2), None, cx)))
        .child(item("Agent panel · in Claude", agent_toolbar("tbc", "Claude", cx)))
        .child(item("Block handle · normal / menu open / empty line + / + menu open", div().flex().items_center().gap(px(16.))
            .child(block_handle(910, Some(crate::editor_ui::icon("list", 12., crate::editor::overlays::kind_color(&crate::model::BlockKind::Bullet))), 42., false))
            .child(block_handle(911, Some(crate::editor_ui::icon("list", 12., crate::editor::overlays::kind_color(&crate::model::BlockKind::Bullet))), 42., true))
            .child(block_handle(912, None, 28., false)).child(block_handle(913, None, 28., true))))
        .child(item("Block handle · narrow (from a second column on) / menu open / empty line +", div().flex().items_center().gap(px(16.))
            .child(block_handle(914, Some(crate::editor_ui::icon("list", 12., crate::editor::overlays::kind_color(&crate::model::BlockKind::Bullet))), HANDLE_NARROW_W, false))
            .child(block_handle(915, Some(crate::editor_ui::icon("list", 12., crate::editor::overlays::kind_color(&crate::model::BlockKind::Bullet))), HANDLE_NARROW_W, true))
            .child(block_handle(916, None, HANDLE_NARROW_W, false))));
    two(live, still)
}
