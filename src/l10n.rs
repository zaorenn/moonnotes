//! Interface languages beyond English. Each table maps the English string — the key `tr`, `text`
//! and `localized_format!` already carry — to its translation; anything missing shows in English.
//! A count that changes the wording is written `{n|one:# ملف|two:ملفان|other:# ملف}`:
//! the CLDR plural category of the value picks a form (`other` when none
//! fits), and `#` stands for the value.
use crate::settings::Lang;

/// `localized_format!` for a count `n`: English takes `one` when `n` is 1;
/// other languages have one template for every count.
#[macro_export]
macro_rules! localized_count {
    ($n:expr, $one:literal, $other:literal $(, $arg:expr)* $(,)?) => {
        if $n == 1 && $crate::settings::lang() == $crate::settings::Lang::En { format!($one $(, $arg)*) } else { $crate::localized_format!($other $(, $arg)*) }
    };
}
use std::collections::HashMap;
#[cfg(not(target_family = "wasm"))]
use std::sync::LazyLock;

#[cfg(not(target_family = "wasm"))]
mod fr;
#[cfg(not(target_family = "wasm"))]
mod ar;
#[cfg(not(target_family = "wasm"))]
mod es;
#[cfg(not(target_family = "wasm"))]
mod ja;
#[cfg(not(target_family = "wasm"))]
mod ko;
#[cfg(not(target_family = "wasm"))]
mod tr;
#[cfg(not(target_family = "wasm"))]
mod zh;
#[cfg(not(target_family = "wasm"))]
mod zh_tw;
#[cfg(not(target_family = "wasm"))]
mod vi;

#[cfg(not(target_family = "wasm"))]
fn strings(lang: Lang) -> &'static [(&'static str, &'static str)] {
    match lang { Lang::Zh => zh::STRINGS, Lang::ZhTw => zh_tw::STRINGS, Lang::Ja => ja::STRINGS, Lang::Ko => ko::STRINGS, Lang::Fr => fr::STRINGS, Lang::Es => es::STRINGS, Lang::Ar => ar::STRINGS, Lang::Tr => tr::STRINGS, Lang::Vi => vi::STRINGS, Lang::En => &[] }
}

/// A key without its note: one English word may stand for two things that other languages tell apart,
/// so `Open@@hand` is "Open" said of a hand.
pub fn bare(key: &str) -> &str { key.rsplit_once("@@").map_or(key, |(word, _)| word) }

#[cfg(not(target_family = "wasm"))]
pub fn get(lang: Lang, en: &str) -> Option<&'static str> {
    type Table = LazyLock<HashMap<&'static str, &'static str>>;
    static ZH: Table = LazyLock::new(|| zh::STRINGS.iter().copied().collect());
    static ZH_TW: Table = LazyLock::new(|| zh_tw::STRINGS.iter().copied().collect());
    static JA: Table = LazyLock::new(|| ja::STRINGS.iter().copied().collect());
    static KO: Table = LazyLock::new(|| ko::STRINGS.iter().copied().collect());
    static ES: Table = LazyLock::new(|| es::STRINGS.iter().copied().collect());
    static AR: Table = LazyLock::new(|| ar::STRINGS.iter().copied().collect());
    static FR: Table = LazyLock::new(|| fr::STRINGS.iter().copied().collect());
    static TR: Table = LazyLock::new(|| tr::STRINGS.iter().copied().collect());
    static VI: Table = LazyLock::new(|| vi::STRINGS.iter().copied().collect());
    match lang { Lang::Zh => &ZH, Lang::ZhTw => &ZH_TW, Lang::Ja => &JA, Lang::Ko => &KO, Lang::Fr => &FR, Lang::Es => &ES, Lang::Ar => &AR, Lang::Tr => &TR, Lang::Vi => &VI, Lang::En => return None }.get(en).copied()
}

/// Whether `lang`'s strings are here: always, but on the web, once its file came (`load`).
#[cfg(target_family = "wasm")]
pub fn ready(lang: Lang) -> bool { lang == Lang::En || web::table(lang).is_some() }
#[cfg(not(target_family = "wasm"))]
pub fn ready(_: Lang) -> bool { true }
/// Brings `lang`'s strings (on the web, its file; nothing elsewhere). False if they couldn't come.
pub async fn load(lang: Lang) -> bool {
    #[cfg(target_family = "wasm")]
    if !ready(lang) { return web::load(lang).await }
    ready(lang)
}

/// On the web each language is a file of its own beside the page (build.rs writes `l10n-<code>.bin`:
/// `[u32 key length][key][u32 length][translation]…`, little-endian), fetched for the language in use
/// before the window opens, or when Settings switches to it; the others stay out of the wasm.
#[cfg(target_family = "wasm")]
mod web {
    use super::*;
    pub struct Table { pub list: Vec<(&'static str, &'static str)>, pub map: HashMap<&'static str, &'static str> }
    thread_local! { static TABLES: std::cell::RefCell<Vec<(Lang, &'static Table)>> = const { std::cell::RefCell::new(Vec::new()) }; }
    pub fn table(lang: Lang) -> Option<&'static Table> { TABLES.with(|t| t.borrow().iter().find(|(l, _)| *l == lang).map(|(_, t)| *t)) }
    type Loading = futures::future::Shared<futures::future::LocalBoxFuture<'static, bool>>;
    thread_local! { static LOADING: std::cell::RefCell<Vec<(Lang, Loading)>> = const { std::cell::RefCell::new(Vec::new()) }; }
    /// One fetch per language however many ask meanwhile; asked for again after one that failed.
    pub async fn load(lang: Lang) -> bool {
        use futures::FutureExt as _;
        let f = LOADING.with(|l| {
            let mut l = l.borrow_mut();
            if let Some((_, f)) = l.iter().find(|(x, _)| *x == lang) { return f.clone() }
            let f = fetch(lang).boxed_local().shared();
            l.push((lang, f.clone()));
            f
        });
        let ok = f.await;
        if !ok { LOADING.with(|l| l.borrow_mut().retain(|(x, _)| *x != lang)) }
        ok
    }
    async fn fetch(lang: Lang) -> bool {
        let name = format!("l10n-{}.bin", lang.code());
        let bytes = match crate::web::fetch(&crate::web::asset_url(&name)).await { Ok(b) => b, Err(e) => { log::warn!("{e}"); return false } };
        let Some(list) = parse(Box::leak(bytes.into_boxed_slice())) else { log::warn!("{name}: malformed"); return false };
        let map = list.iter().copied().collect();
        TABLES.with(|t| t.borrow_mut().push((lang, Box::leak(Box::new(Table { list, map })))));
        true
    }
    fn parse(b: &'static [u8]) -> Option<Vec<(&'static str, &'static str)>> {
        let (mut out, mut i) = (vec![], 0);
        let next = |i: &mut usize| -> Option<&'static str> {
            let n = u32::from_le_bytes(b.get(*i..*i + 4)?.try_into().ok()?) as usize;
            let s = std::str::from_utf8(b.get(*i + 4..*i + 4 + n)?).ok()?;
            *i += 4 + n;
            Some(s)
        };
        while i < b.len() { let k = next(&mut i)?; out.push((k, next(&mut i)?)); }
        Some(out)
    }
}
#[cfg(target_family = "wasm")]
fn strings(lang: Lang) -> &'static [(&'static str, &'static str)] { web::table(lang).map_or(&[], |t| t.list.as_slice()) }
#[cfg(target_family = "wasm")]
pub fn get(lang: Lang, en: &str) -> Option<&'static str> { web::table(lang)?.map.get(en).copied() }

/// `text` was formatted from the English `template`: read its values back
/// out and put them into `lang`'s version of the template. A translation
/// names a placeholder as the template does — `{n}`, or `{}` / `{0}` `{1}` …
/// for the unnamed ones in order; format specs only apply in the template.
pub fn refill(lang: Lang, template: &str, text: &str) -> Option<String> {
    let target = get(lang, template)?;
    fill(lang, target, &read_back(template, text)?)
}

/// Whether a template has words enough of its own to tell a message by.
fn says(template: &str) -> bool { pieces(template).is_some_and(|p| p.iter().map(|p| match p { Piece::Lit(s) => s.chars().filter(|c| c.is_alphabetic()).count(), _ => 0 }).sum::<usize>() >= 8) }
/// `refill` against every template of `lang` (core diagnostics arrive already formatted).
pub fn refill_any(lang: Lang, text: &str) -> Option<String> {
    strings(lang).iter().filter(|(en, _)| en.contains('{') && says(en)).find_map(|(en, _)| refill(lang, en, text))
}

#[derive(Debug, PartialEq)]
enum Piece { Lit(String), Arg(String), Plural(String, String) }

/// A `format!` string as literal runs and placeholder keys: the name, or the
/// position of an unnamed one.
fn pieces(template: &str) -> Option<Vec<Piece>> {
    let (mut out, mut lit, mut next) = (Vec::new(), String::new(), 0);
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => { chars.next(); lit.push('{'); }
            '}' if chars.peek() == Some(&'}') => { chars.next(); lit.push('}'); }
            '{' => {
                let mut inner = String::new();
                loop { match chars.next()? { '}' => break, c => inner.push(c) } }
                let (head, forms) = match inner.split_once('|') { Some((h, f)) => (h, Some(f)), None => (inner.as_str(), None) };
                let name = head.split(':').next().unwrap_or("").trim();
                let key = if name.is_empty() { next += 1; (next - 1).to_string() } else { name.to_string() };
                if !lit.is_empty() { out.push(Piece::Lit(std::mem::take(&mut lit))); }
                out.push(match forms { Some(f) => Piece::Plural(key, f.to_string()), None => Piece::Arg(key) });
            }
            c => lit.push(c),
        }
    }
    if !lit.is_empty() { out.push(Piece::Lit(lit)); }
    Some(out)
}

fn read_back(template: &str, text: &str) -> Option<HashMap<String, String>> {
    let pieces = pieces(template)?;
    let (mut values, mut rest, mut i) = (HashMap::new(), text, 0);
    while i < pieces.len() {
        match &pieces[i] {
            Piece::Lit(s) => rest = rest.strip_prefix(s.as_str())?,
            Piece::Arg(key) | Piece::Plural(key, _) => {
                let value = match pieces.get(i + 1) {
                    None => std::mem::take(&mut rest),
                    // The last literal is matched from the end, so a value may contain it.
                    Some(Piece::Lit(s)) if i + 2 == pieces.len() => { let v = rest.strip_suffix(s.as_str())?; rest = ""; v }
                    Some(Piece::Lit(s)) => { let (v, next) = rest.split_once(s.as_str())?; rest = next; v }
                    Some(Piece::Arg(_) | Piece::Plural(..)) => return None,
                };
                if values.insert(key.clone(), value.to_string()).is_some_and(|old| old != value) { return None; }
                i += 1;
            }
        }
        i += 1;
    }
    rest.is_empty().then_some(values)
}

fn fill(lang: Lang, target: &str, values: &HashMap<String, String>) -> Option<String> {
    pieces(target)?.into_iter().map(|p| match p {
        Piece::Lit(s) => Some(s),
        Piece::Arg(key) => values.get(&key).cloned(),
        Piece::Plural(key, forms) => values.get(&key).map(|v| plural(lang, &forms, v)),
    }).collect()
}

/// The form of `one:…|few:…|other:…` that `value`'s plural category takes, `#` filled in.
fn plural(lang: Lang, forms: &str, value: &str) -> String {
    use icu_plurals::{PluralCategory, PluralRules};
    thread_local! {
        static RULES: Vec<Option<PluralRules>> = Lang::ALL.iter().map(|l| {
            let locale = icu_locale_core::Locale::try_from_str(l.code()).ok()?;
            PluralRules::try_new_cardinal(locale.into()).ok()
        }).collect();
    }
    let i = Lang::ALL.iter().position(|l| *l == lang);
    let category = value.trim().parse::<u64>().ok().and_then(|n| RULES.with(|r| Some(r[i?].as_ref()?.category_for(n))));
    let mut other = None;
    for form in forms.split('|') {
        let Some((name, text)) = form.split_once(':') else { continue };
        let name = PluralCategory::get_for_cldr_string(name.trim());
        if name.is_some() && name == category { return text.replace('#', value); }
        if name == Some(PluralCategory::Other) { other = Some(text); }
    }
    other.unwrap_or(value).replace('#', value)
}

#[cfg(test)]
mod tests {
    use fdl_core::vfs::PathExt as _;
    use super::*;

    #[test]
    fn values_are_read_back_into_the_translation() {
        let values = read_back("{vm}/{vy}", "11/2026").unwrap();
        assert_eq!(fill(Lang::Ko, "{vy}년 {vm}월", &values).as_deref(), Some("2026년 11월"));
        let values = read_back("Could not remove {}: {}", "Could not remove Notes: a.xml: Permission denied").unwrap();
        assert_eq!(fill(Lang::Ko, "{1} — {0}", &values).as_deref(), Some("a.xml: Permission denied — Notes"), "middle literals split at their first match");
        let values = read_back("Deleted “{}”", "Deleted “a”b”").unwrap();
        assert_eq!(values["0"], "a”b", "the last literal is matched from the end");
        assert_eq!(read_back("{h:02}:{mi:02}", "09:05").unwrap()["mi"], "05");
        assert!(read_back("{a}{b}", "12").is_none(), "adjacent placeholders are ambiguous");
        assert!(read_back("{n} selected", "Selected: 3").is_none());
        assert!(fill(Lang::Ko, "{missing}", &values).is_none());
        assert_eq!(pieces("{{x}} {}").unwrap(), vec![Piece::Lit("{x} ".into()), Piece::Arg("0".into())]);
    }

    #[test]
    fn counts_pick_their_plural_form() {
        let forms = "{n|one:ملف واحد|two:ملفان|few:# ملفات|many:# ملفًا|other:# ملف}";
        let say = |n: &str| fill(Lang::Ar, forms, &HashMap::from([("n".to_string(), n.to_string())])).unwrap();
        assert_eq!([say("1"), say("2"), say("3"), say("10"), say("11"), say("99"), say("100"), say("102"), say("103")],
            ["ملف واحد", "ملفان", "3 ملفات", "10 ملفات", "11 ملفًا", "99 ملفًا", "100 ملف", "102 ملف", "103 ملفات"]);
        assert_eq!(say("0"), "0 ملف", "no zero form: other");
        assert_eq!(say("x"), "x ملف", "not a number: other");
        assert_eq!(refill(Lang::Ar, "{} min ago", "2 min ago").as_deref(), Some("قبل دقيقتين"));
        assert_eq!(refill(Lang::Ar, "The folder has {} files; up to {} can be imported at once", "The folder has 5 files; up to 500 can be imported at once").as_deref(),
            Some("يحتوي المجلد على 5 ملفات، ويمكن استيراد 500 كحد أقصى في المرة الواحدة"), "positions count past a plural");
        assert_eq!(refill(Lang::Ar, "{n} records selected", "2 records selected").as_deref(), Some("سجلان محددان"), "a named count");
        // The filter's all/any box sits where the sentence's placeholder falls (src/table/panels.rs).
        assert_eq!(refill(Lang::Ko, "Match {} of the following conditions", "Match \u{1} of the following conditions").as_deref(), Some("다음 조건을 \u{1} 충족"));
    }

    /// Plural forms name real CLDR categories and always have `other`.
    #[test]
    fn plural_forms_are_well_formed() {
        for lang in Lang::ALL {
            for (_, tr) in strings(lang) {
                for p in pieces(tr).unwrap() {
                    let Piece::Plural(_, forms) = p else { continue };
                    let names: Vec<_> = forms.split('|').map(|f| f.split_once(':').unwrap_or_else(|| panic!("{lang:?} {tr:?}: form without a category")).0).collect();
                    for n in &names { assert!(icu_plurals::PluralCategory::get_for_cldr_string(n).is_some(), "{lang:?} {tr:?}: unknown category {n:?}"); }
                    assert!(names.contains(&"other"), "{lang:?} {tr:?} lacks other");
                }
            }
        }
    }

    /// A placeholder the English template doesn't have would make the
    /// translation fall back to English every time.
    #[test]
    fn translations_only_use_their_templates_placeholders() {
        for lang in Lang::ALL {
            for (en, tr) in strings(lang) {
                let keys = |s: &str| -> Vec<String> { pieces(s).unwrap_or_else(|| panic!("bad template {s:?}")).into_iter().filter_map(|p| match p { Piece::Arg(k) | Piece::Plural(k, _) => Some(k), Piece::Lit(_) => None }).collect() };
                let have = keys(en);
                for key in keys(tr) { assert!(have.contains(&key), "{lang:?} {tr:?} uses {{{key}}}, which {en:?} lacks"); }
            }
        }
    }

    /// Every key must still be a string somewhere in the source;
    /// a typo or an upstream rewording would otherwise go unnoticed.
    #[test]
    fn every_key_is_in_the_source() {
        fn walk(dir: &std::path::Path, out: &mut String) {
            for entry in fdl_core::vfs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.fs_is_dir() { if path.file_name().is_some_and(|n| n != "l10n") { walk(&path, out); } }
                else if path.extension().is_some_and(|e| e == "rs") { out.push_str(&fdl_core::vfs::read_to_string(path).unwrap()); }
            }
        }
        let mut source = String::new();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        walk(&root.join("src"), &mut source);
        walk(&root.join("crates/core/src"), &mut source);
        // (a message made in the core: which index, set or clear; its names differ from the table's)
        fn bare_args(s: &str) -> String {
            let (mut out, mut rest) = (String::new(), s);
            while let Some(i) = rest.find('{') {
                out.push_str(&rest[..=i]);
                rest = &rest[i + 1..];
                let n = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(rest.len());
                if rest[n..].starts_with('}') { rest = &rest[n..] }
            }
            out + rest
        }
        let source = bare_args(&source);
        let made = |en: &str| [("The document index", "The {}"), ("The Trash index", "The {}"), ("Could not read the document index", "Could not read the {}"), ("Could not read the Trash index", "Could not read the {}"), ("Could not set the", "Could not {} the"), ("Could not clear the", "Could not {} the")].iter().any(|(a, b)| en.starts_with(a) && source.contains(&en.replacen(a, b, 1)));
        for lang in Lang::ALL {
            let stale: Vec<_> = strings(lang).iter().map(|(en, _)| *en).filter(|en| !source.contains(&bare_args(&format!("{en:?}"))) && !made(en)).collect();
            assert!(stale.is_empty(), "{lang:?} keys not found in the source: {stale:#?}");
        }
        for lang in Lang::ALL {
            let mut seen = std::collections::HashSet::new();
            for (en, _) in strings(lang) { assert!(seen.insert(en), "{lang:?} has {en:?} twice"); }
        }
    }
}
