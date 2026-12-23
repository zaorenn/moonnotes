//! The canvas's size and the picture's.

use super::*;
use crate::design::{self, Button, Field, color};
use crate::input::{TextField, TextFieldEvent};
use moon_draw::geom::Rect;

pub struct Dialog {
    /// The picture grows with it; else only the paper does.
    scale: bool,
    was: (i32, i32),
    dpi: u32,
    w: Entity<TextField>,
    h: Entity<TextField>,
    /// The sides keep their proportion.
    even: bool,
    /// Which part stays where it is when the paper changes: 0–2 across and down.
    hold: (i32, i32),
    _subs: [Subscription; 2],
}

const PAPERS: [(&str, f32, f32); 5] = [("A4", 210., 297.), ("A5", 148., 210.), ("A3", 297., 420.), ("16:9", 0., 0.), ("1:1", 0., 0.)];

impl Dialog {
    pub fn size(scale: bool, w: i32, h: i32, dpi: u32, window: &mut Window, cx: &mut Context<StudioView>) -> Dialog {
        let field = |v: i32, cx: &mut Context<StudioView>| cx.new(|cx| { let mut t = TextField::new("", cx); t.size = 14.; t.line_height = 20.; t.max_len = Some(5); t.set_text(&v.to_string(), cx); t });
        let (fw, fh) = (field(w, cx), field(h, cx));
        let on = |f: &Entity<TextField>, wide: bool, window: &mut Window, cx: &mut Context<StudioView>| cx.subscribe_in(f, window, move |me, f, ev: &TextFieldEvent, window, cx| match ev {
            TextFieldEvent::Changed => {
                let focused = f.focus_handle(cx).is_focused(window);
                let Some(d) = me.dialog.as_ref().filter(|d| d.even && focused) else { return cx.notify() };
                if let Some(v) = number(f, cx) { let (a, b) = if wide { d.was } else { (d.was.1, d.was.0) }; let to = ((v as f64 * b as f64 / a as f64).round() as i32).max(1); let other = if wide { d.h.clone() } else { d.w.clone() }; other.update(cx, |t, cx| t.set_text(&to.to_string(), cx)); }
                cx.notify();
            }
            TextFieldEvent::Submit => me.sized(window, cx),
            TextFieldEvent::Cancel => me.shut(window, cx),
            _ => {}
        });
        let subs = [on(&fw, true, window, cx), on(&fh, false, window, cx)];
        Dialog { scale, was: (w, h), dpi, w: fw, h: fh, even: scale, hold: (1, 1), _subs: subs }
    }
    fn asked(&self, cx: &App) -> Option<(i32, i32)> { Some((number(&self.w, cx)?, number(&self.h, cx)?)) }
}
fn number(f: &Entity<TextField>, cx: &App) -> Option<i32> { f.read(cx).text.trim().parse::<i32>().ok().filter(|v| (1..=ora::MOST).contains(v)) }

impl StudioView {
    pub(super) fn shut(&mut self, window: &mut Window, cx: &mut Context<Self>) { self.dialog = None; self.focus(window, cx); self.show(cx); }
    fn sized(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((d, (w, h))) = self.dialog.as_ref().and_then(|d| Some((d, d.asked(cx)?))) else { return };
        let (scale, was, hold) = (d.scale, d.was, d.hold);
        if (w, h) != was {
            self.edit(cx, |s| if scale { s.resize(w, h) } else {
                let part = |new: i32, old: i32, at: i32| (old - new) * at / 2;
                let (x, y) = (part(w, was.0, hold.0), part(h, was.1, hold.1));
                s.crop(Rect::sized(x, y, w, h))
            });
            self.fitted = false;
        }
        self.shut(window, cx);
    }
    fn paper(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(d) = &mut self.dialog else { return };
        let (_, pw, ph) = PAPERS[i];
        let long = d.was.0.max(d.was.1);
        let (mut w, mut h) = match i { 3 => (long, long * 9 / 16), 4 => (long, long), _ => { let k = d.dpi as f32 / 25.4; ((pw * k).round() as i32, (ph * k).round() as i32) } };
        // as it stands now, tall or wide
        if i < 3 && d.was.0 > d.was.1 { std::mem::swap(&mut w, &mut h); }
        d.even = false;
        let (a, b) = (d.w.clone(), d.h.clone());
        a.update(cx, |t, cx| t.set_text(&w.to_string(), cx));
        b.update(cx, |t, cx| t.set_text(&h.to_string(), cx));
        cx.notify();
    }
}

pub fn render(me: &mut StudioView, window: &mut Window, cx: &mut Context<StudioView>) -> Option<AnyElement> {
    let open = me.dialog.is_some();
    me.dialog_focus.get_or_insert_with(|| design::DialogFocus::new(cx)).sync(open, window, cx);
    let d = me.dialog.as_ref()?;
    let asked = d.asked(cx);
    let field = |id: &'static str, name: &str, f: &Entity<TextField>, cx: &App| div().flex_1().flex().flex_col().gap(px(6.)).child(div().text_size(px(12.)).text_color(color::muted_foreground()).child(name.to_string()))
        .child(Field::new(id).focused(f.focus_handle(cx).is_focused(window)).invalid(number(f, cx).is_none()).child(div().flex_1().child(f.clone())).child(div().text_size(px(12.)).text_color(color::muted_foreground()).child("px")));
    let cm = |v: i32| v as f32 / d.dpi.max(1) as f32 * 2.54;
    let mut body = div().flex().flex_col().gap(px(14.))
        .child(div().flex().gap(px(12.)).child(field("size-w", tr("宽度", "Width"), &d.w, cx)).child(field("size-h", tr("高度", "Height"), &d.h, cx)))
        .child(div().text_size(px(12.)).text_color(color::muted_foreground()).child(match asked { Some((w, h)) => format!("{:.1} × {:.1} cm · {} dpi", cm(w), cm(h), d.dpi), None => tr("1 到 20000 像素之间", "Between 1 and 20000 pixels").to_string() }))
        .child(me.switch("size-even", tr("保持比例", "Keep the proportions"), d.even, cx, |me, on, _| if let Some(d) = &mut me.dialog { d.even = on; }));
    if !d.scale {
        let hold = d.hold;
        body = body.child(div().flex().gap(px(6.)).flex_wrap().children(PAPERS.iter().enumerate().map(|(i, p)| Button::outline(("size-paper", i)).sized(design::ButtonSize::Sm).label(p.0).on_click(cx.listener(move |me, _, _, cx| me.paper(i, cx))))))
            .child(div().flex().items_center().gap(px(14.))
                .child(div().p(px(3.)).rounded(px(9.)).bg(design::alpha(color::foreground(), 0.06)).flex().flex_col().gap(px(3.)).children((0..3).map(|y| div().flex().gap(px(3.)).children((0..3).map(|x| {
                    let on = hold == (x, y);
                    div().id(("size-hold", (y * 3 + x) as usize)).size(px(22.)).rounded(px(6.)).cursor_control().bg(if on { color::primary() } else { design::alpha(color::foreground(), 0.08) }).on_click(cx.listener(move |me, _, _, cx| { if let Some(d) = &mut me.dialog { d.hold = (x, y); } cx.notify(); }))
                })))))
                .child(div().flex_1().text_size(px(12.5)).text_color(color::muted_foreground()).child(tr("选择画面哪一部分保持不动", "Which part of the drawing stays where it is"))));
    }
    let shut = cx.weak_entity();
    let go = cx.weak_entity();
    let footer = design::dialog::footer_buttons(window, false, [
        Button::outline("size-cancel").label(tr("取消", "Cancel")).on_click(cx.listener(|me, _, window, cx| me.shut(window, cx))).into_any_element(),
        Button::primary("size-ok").label(tr("应用", "Apply")).disabled(asked.is_none()).on_click(cx.listener(|me, _, window, cx| me.sized(window, cx))).into_any_element(),
    ]);
    let dialog = design::Dialog::new("studio-dialog").title(if d.scale { tr("图像大小", "Picture size") } else { tr("画布大小", "Canvas size") }).w(px(400.)).max_w_full()
        .keys(me.dialog_focus.as_ref().unwrap(), move |window, cx| { let _ = shut.update(cx, |me, cx| me.shut(window, cx)); }, Some(move |window: &mut Window, cx: &mut App| { let _ = go.update(cx, |me, cx| me.sized(window, cx)); }))
        .closable(cx.listener(|me, _, window, cx| me.shut(window, cx))).child(body).footer(footer);
    Some(deferred(design::scrim().id("studio-scrim").occlude().p(px(40.)).on_mouse_down(MouseButton::Left, cx.listener(|me, _, window, cx| me.shut(window, cx))).on_scroll(|_, _, cx| cx.stop_propagation())
        .child(dialog.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()))).with_priority(5).into_any_element())
}
