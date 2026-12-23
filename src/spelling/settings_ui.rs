//! Settings › 编辑 › 拼写和语法: the two checks, the language, and the
//! user's dictionary (学习拼写's words: add, remove).

use crate::app::Workspace;
use crate::design::{Button, ButtonSize, Field, FieldSize};
use crate::input::{TextField, TextFieldEvent};
use crate::settings::{group, prefs, row, switch, tr};
use crate::theme::Theme;
use gpui::{prelude::FluentBuilder, *};
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    /// Each window's 添加单词 field (made when its 编辑 page is first shown).
    static FIELDS: RefCell<HashMap<EntityId, (Entity<TextField>, Subscription)>> = RefCell::new(HashMap::new());
}

/// Why there is no checking here, said where its switch would be.
fn unavailable() -> &'static str {
    if cfg!(target_family = "wasm") {
        tr("The web version draws its text on a canvas, and browsers spell check only their own text boxes, so it can’t check here. Use the desktop app for spell checking.")
    } else if cfg!(target_os = "linux") {
        tr("No system spell checker was found. Install Enchant (enchant-2) or Hunspell and a hunspell dictionary for your language, then reopen MoonNotes.")
    } else if cfg!(target_os = "windows") {
        tr("This copy of Windows offers no spell checking service (Windows 8 or later has one).")
    } else if cfg!(target_os = "android") {
        tr("The system’s spell checker is off or missing. Turn it on in the system’s Settings › System › Languages › Spell checker, then reopen MoonNotes.")
    } else {
        tr("This system offers no spell checking service.")
    }
}

impl Workspace {
    fn spelling_field(&self, cx: &mut Context<Self>) -> Entity<TextField> {
        let me = cx.entity_id();
        if let Some(f) = FIELDS.with(|m| m.borrow().get(&me).map(|(f, _)| f.clone())) { return f }
        let f = cx.new(|cx| {
            let mut t = TextField::new(tr("Add a word"), cx);
            t.placeholder_color = Theme::text_disabled();
            t
        });
        let sub = cx.subscribe(&f, |w, _, ev: &TextFieldEvent, cx| match ev {
            TextFieldEvent::Submit => w.add_spelling_word(cx),
            TextFieldEvent::Changed => cx.notify(),
            _ => {}
        });
        FIELDS.with(|m| m.borrow_mut().insert(me, (f.clone(), sub)));
        f
    }

    /// 添加: the field's word joins the dictionary.
    fn add_spelling_word(&mut self, cx: &mut Context<Self>) {
        let Some(f) = FIELDS.with(|m| m.borrow().get(&cx.entity_id()).map(|(f, _)| f.clone())) else { return };
        let word = f.read(cx).text.trim().to_string();
        if word.is_empty() { return }
        if word.contains(char::is_whitespace) {
            self.show_toast_kind(crate::ui::ToastKind::Error, tr("Add one word at a time, without spaces."), cx);
            return;
        }
        match super::learn(&word) {
            Ok(_) => f.update(cx, |f, cx| f.set_text("", cx)),
            Err(e) => self.show_toast_kind(crate::ui::ToastKind::Error, &format!("{}: {e}", tr("Saving the dictionary failed")), cx),
        }
        cx.refresh_windows();
    }

    fn remove_spelling_word(&mut self, word: &str, cx: &mut Context<Self>) {
        if let Err(e) = super::unlearn(word) {
            self.show_toast_kind(crate::ui::ToastKind::Error, &format!("{}: {e}", tr("Saving the dictionary failed")), cx);
        }
        cx.refresh_windows();
    }

    /// The 拼写和语法 group of 编辑.
    pub(crate) fn spelling_group(&self, cx: &mut Context<Self>) -> Div {
        let title = Some(tr("Spelling and grammar"));
        if !super::available() {
            return group("group-spelling", title, vec![row(tr("Spell checking"), Some(unavailable().into()), div()).into_any_element()]);
        }
        let p = prefs();
        let mut rows = vec![
            row(tr("Check spelling while typing"),
                // a phone has no right click: a long press opens the same menu (Editor::on_long_press)
                Some(if cfg!(mobile) { tr("Misspelled words get a red wavy underline; press and hold one to pick the right spelling, learn it or ignore it. Chinese, code, links, formulas, tags and file names aren’t checked.") }
                    else { tr("Misspelled words get a red wavy underline; right-click one to pick the right spelling, learn it or ignore it. Chinese, code, links, formulas, tags and file names aren’t checked.") }.into()),
                switch("pref-spell", p.spell_check).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.spell_check = !p.spell_check, cx)))).into_any_element(),
        ];
        if super::grammar_available() && p.spell_check {
            rows.push(row(tr("Check grammar"), Some(tr("Grammar issues get a green wavy underline; right-click one for what’s wrong and suggestions.").into()),
                switch("pref-grammar", p.grammar_check).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.grammar_check = !p.grammar_check, cx)))).into_any_element());
        }
        let choices = super::language_choices();
        // one choice (Android: the system's spell checker settings pick it) is no choice
        if p.spell_check && choices.len() > 1 {
            let sel = choices.iter().position(|(v, _)| *v == p.spell_lang).unwrap_or(0);
            let values: Vec<String> = choices.iter().map(|(v, _)| v.clone()).collect();
            let auto = if super::backend().is_some_and(|b| b.detects()) {
                tr("Automatic follows the system’s detection for each paragraph; in mixed Chinese and English only the English is checked.")
            } else {
                tr("Automatic tells each paragraph’s language; in mixed Chinese and English only the English is checked.")
            };
            rows.push(row(tr("Language"), Some(auto.into()),
                self.select("spell-lang", choices.into_iter().map(|(_, n)| n).collect(), sel, move |w, i, cx| { let v = values[i].clone(); w.set_pref(|p| p.spell_lang = v, cx) }, cx)).into_any_element());
        }
        rows.push(self.dictionary_row(cx));
        group("group-spelling", title, rows)
    }

    /// 自定义词典: the add field, then each word as a chip that removes it.
    fn dictionary_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let words = super::words();
        let field = self.spelling_field(cx);
        let typed = !field.read(cx).text.trim().is_empty();
        let about = if words.is_empty() {
            if cfg!(mobile) { tr("Words you teach are never marked. Press and hold a word and choose Learn Spelling, or add it here.") }
            else { tr("Words you teach are never marked. Right-click a word and choose Learn Spelling, or add it here.") }.to_string()
        } else {
            crate::localized_format!("Words you teach are never marked ({}); click one to remove it.", words.len())
        };
        // on a phone under the words, the field taking what 添加 leaves (`settings::row`)
        let narrow = crate::settings::narrow();
        let control = crate::settings::Wide(div().flex_none().flex().items_center().gap(px(8.))
            .child(Field::new("spell-word").sized(FieldSize::Sm).when(narrow, |f| f.flex_1().min_w_0()).when(!narrow, |f| f.w(px(160.))).child(div().flex_1().min_w_0().child(field)))
            .child(Button::outline("spell-add").sized(ButtonSize::Sm).label(tr("Add")).disabled(!typed).on_click(cx.listener(|w, _, _, cx| w.add_spelling_word(cx)))));
        let head = row(tr("Custom dictionary"), Some(about.into()), control);
        if words.is_empty() { return head.into_any_element() }
        let chips = div().w_full().px(px(16.)).pb(px(14.)).flex().flex_wrap().gap(px(6.)).children(words.into_iter().enumerate().map(|(i, w)| {
            let word = w.clone();
            Button::secondary(("spell-word-chip", i)).sized(ButtonSize::Xs).label(w).icon_end("x")
                .on_click(cx.listener(move |ws, _, _, cx| ws.remove_spelling_word(&word, cx)))
        }));
        div().w_full().flex().flex_col().child(head).child(chips).into_any_element()
    }
}
