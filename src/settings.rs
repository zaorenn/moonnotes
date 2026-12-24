//! Settings: preferences (`.moonnotes/preferences.json` in the library) and the
//! settings view — a category list in the sidebar, one page per category,
//! each page a column of grouped rows. Only what a
//! user really needs to change lives here.

use fdl_core::vfs::PathExt as _;
use crate::{app::{View, Workspace}, theme::{self, Theme}, themes, ui};
use crate::design::{Button, ButtonSize, Card, Field, FieldSize, MenuItem, MenuLabel, Popover, Segment, Segmented, Separator, Switch, menu};
use crate::ui::{TitleBarExt, TipExt};
use crate::design::Pointer;
use crate::input::{TextField, TextFieldEvent};
use crate::sidebar as sb;
use gpui::{prelude::FluentBuilder, *};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, LazyLock, RwLock};

// ---- preferences

static FEISHU: AtomicBool = AtomicBool::new(false);
static LANG: AtomicU8 = AtomicU8::new(Lang::En as u8);
static MOTION_HIGH: AtomicBool = AtomicBool::new(false);
static SMOOTH_CARET: AtomicBool = AtomicBool::new(false);
static TYPEWRITER: AtomicBool = AtomicBool::new(false);
static DOC_INFO: AtomicBool = AtomicBool::new(false);
static DOC_PROPS: AtomicBool = AtomicBool::new(false);
static PARAGRAPH_FOCUS: AtomicBool = AtomicBool::new(false);
static INSERT_TILES: AtomicBool = AtomicBool::new(false);
static TITLE_MODE: AtomicU8 = AtomicU8::new(0);
static PAGE_WIDTH: AtomicU8 = AtomicU8::new(0);
static PREFS: RwLock<Option<Preferences>> = RwLock::new(None);

/// The active document theme draws blocks the Feishu way (else Craft's).
pub fn feishu() -> bool {
    #[cfg(test)]
    if let Some(f) = crate::themes::test_base() { return f }
    FEISHU.load(Ordering::Relaxed)
}
pub(crate) fn set_base(feishu: bool) { FEISHU.store(feishu, Ordering::Relaxed); }
/// Interface language, in the order Settings lists them (English first, then the two Chinese).
/// `ALL` keeps the variants' order: `LANG` holds a variant's index in it. English strings are the keys:
/// other languages look them up in `l10n` and fall back to them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang { En, Zh, ZhTw, Ja, Ko, Fr, Es, Ar, Tr, Vi }

impl Lang {
    pub const ALL: [Lang; 10] = [Lang::En, Lang::Zh, Lang::ZhTw, Lang::Ja, Lang::Ko, Lang::Fr, Lang::Es, Lang::Ar, Lang::Tr, Lang::Vi];
    /// The `language` preference value.
    pub fn code(self) -> &'static str { match self { Lang::Zh => "zh", Lang::ZhTw => "zh-TW", Lang::En => "en", Lang::Ja => "ja", Lang::Ko => "ko", Lang::Fr => "fr", Lang::Es => "es", Lang::Ar => "ar", Lang::Tr => "tr", Lang::Vi => "vi" } }
    /// The language's own name, as Settings lists it.
    pub fn name(self) -> &'static str { match self { Lang::Zh => "简体中文", Lang::ZhTw => "繁體中文", Lang::En => "English", Lang::Ja => "日本語", Lang::Ko => "한국어", Lang::Fr => "Français", Lang::Es => "Español", Lang::Ar => "العربية", Lang::Tr => "Türkçe", Lang::Vi => "Tiếng Việt" } }
}

pub fn lang() -> Lang { Lang::ALL.get(LANG.load(Ordering::Relaxed) as usize).copied().unwrap_or(Lang::En) }
/// Not Chinese: English, or a language that shows English where it has no string yet.
pub fn english() -> bool { lang() != Lang::Zh }
/// Look › Animation is High: folding, the selection and hover animate too (else they answer at once).
pub fn motion_high() -> bool { MOTION_HIGH.load(Ordering::Relaxed) }
/// Edit › Smooth caret is on, and the system doesn't ask for less motion.
pub fn smooth_caret() -> bool { SMOOTH_CARET.load(Ordering::Relaxed) && !crate::reduce_motion::on() }
/// Typewriter Mode is on (typewriter.rs).
pub fn typewriter() -> bool { TYPEWRITER.load(Ordering::Relaxed) }
/// Look › Title (#558): 0 the theme's size, 1 small, 2 hidden (`Preferences::title_size`).
pub fn title_mode() -> u8 { TITLE_MODE.load(Ordering::Relaxed) }
fn title_mode_of(pref: &str) -> u8 { match pref { "small" => 1, "hidden" => 2, _ => 0 } }
/// Look › Default page width (#585, #604): the width of a document that hasn't picked its own in 「…」.
pub fn page_width() -> crate::store::PageWidth { [crate::store::PageWidth::Standard, crate::store::PageWidth::Wide, crate::store::PageWidth::Full][PAGE_WIDTH.load(Ordering::Relaxed) as usize % 3] }
fn page_width_of(pref: &str) -> u8 { match pref { "wide" => 1, "full" => 2, _ => 0 } }
/// Look › Document information: the row under a title with when it was made and last changed (`editor/reading.rs`).
pub fn doc_info() -> bool { DOC_INFO.load(Ordering::Relaxed) }
/// Look › Document properties: a document shows its properties (front matter) under the title (editor/props.rs).
pub fn doc_props() -> bool { DOC_PROPS.load(Ordering::Relaxed) }
/// Paragraph Focus is on (typewriter.rs).
pub fn paragraph_focus() -> bool { PARAGRAPH_FOCUS.load(Ordering::Relaxed) }
/// Edit › Insert menu style › Tiles: the menus that list the blocks to insert (「/」, the "+" left of a
/// block and Add below) lay every block out in columns by kind (`menus::TILES`) rather than a list.
pub fn insert_tiles() -> bool { INSERT_TILES.load(Ordering::Relaxed) }
/// The interface's own words, in its language: the English text is the key the others are found by (`l10n`).
pub fn tr(en: &'static str) -> &'static str { crate::l10n::get(lang(), en).unwrap_or(crate::l10n::bare(en)) }
/// `localized_format!` for a given language: `filled` is the template with its values in it, which the
/// translation's own are read back from; `en` the English, when it says more than the template.
/// `text`, formatted from the English `template`, in `lang`.
pub fn localized_text(lang: Lang, template: &str, text: String) -> String {
    if lang != Lang::En && let Some(t) = crate::l10n::refill(lang, template, &text) { return t }
    let note = template.len() - crate::l10n::bare(template).len();
    if note == 0 { text } else { text[..text.len() - note].to_string() }
}
pub fn localized(lang: Lang, template: &str, filled: impl FnOnce() -> String, en: impl FnOnce() -> String) -> String {
    if lang == Lang::En { return en() }
    crate::l10n::refill(lang, template, &filled()).unwrap_or_else(en)
}

/// Browsers Open link can offer, by the name `open -a` takes. Only the ones
/// this Mac actually has are listed; anything else is the system default.
const BROWSERS: [&str; 8] = ["Safari", "Google Chrome", "Microsoft Edge", "Firefox", "Arc", "Brave Browser", "Vivaldi", "Opera"];

/// At most this many besides System Default, so the row stays one line.
const BROWSERS_SHOWN: usize = 3;

/// The browsers installed here, in [`BROWSERS`] order (empty off macOS).
pub fn browsers() -> Vec<&'static str> {
    if !cfg!(target_os = "macos") {
        return vec![];
    }
    let user = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Applications"));
    BROWSERS
        .into_iter()
        .filter(|name| {
            let app = format!("{name}.app");
            Path::new("/Applications").join(&app).fs_exists() || user.as_ref().is_some_and(|u| u.join(&app).fs_exists())
        })
        .take(BROWSERS_SHOWN)
        .collect()
}

/// The browser a Open link segment stands for (`0`: the system default, "").
pub fn browser_at(i: usize) -> String {
    i.checked_sub(1).and_then(|i| browsers().get(i).copied()).unwrap_or_default().to_string()
}
/// Whether ⌘N should make a Markdown file: the preferred quick New type; when
/// none is fixed, Markdown in a folder where it is at home (an Obsidian vault,
/// mostly `.md` files), else the last type created from the New menu.
pub fn quick_new_markdown_in(markdown_folder: bool) -> bool { quick_new_markdown(&prefs(), markdown_folder) }

fn quick_new_markdown(p: &Preferences, markdown_folder: bool) -> bool {
    match p.new_default.as_str() { "markdown" => true, "doc" => false, _ => markdown_folder || p.last_new == "markdown" }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// Document theme id (themes.rs); empty in files from before themes, see `feishu`.
    pub theme: String,
    /// The old two-way switch, still written so older builds keep the base style.
    pub feishu: bool,
    /// Still written (true unless Chinese) so older builds show English for a language they lack.
    pub english: bool,
    /// `Lang::code`; empty in files from before it, where `english` decides.
    #[serde(default)]
    pub language: String,
    /// Fetch `http(s)` images referenced by documents.
    pub remote_images: bool,
    /// Older builds' Quick note switch. Read once: off clears that shortcut's key instead
    /// (`shortcuts::init`), and it is written back on; a cleared key is off now.
    pub quick_hotkey: bool,
    /// Look for a new version now and then (update.rs).
    pub auto_update: bool,
    /// Anonymous usage statistics (usage.rs; the `moonnotes` command line tool's crates/cli/src/usage.rs reads it too):
    /// its own switch, on in a new install. None only in a file from before it stood alone (#771),
    /// where it followed Check for updates automatically until touched: `load` fixes it once to that and writes it back.
    /// Missing reads None (the field's own default), not the new install's Some(true).
    #[serde(default)]
    pub usage_stats: Option<bool>,
    /// Send crash reports (crash.rs): on by default, missing from older files means on (the struct's
    /// `serde(default)`; a field-level one would read false). Off sends nothing; the records stay.
    pub crash_reports: bool,
    /// Light or dark look: "light", "dark", or empty to follow the system.
    pub appearance: String,
    /// Follow FoolMoon Launcher's shared theme live.
    #[serde(default = "yes")]
    pub follow_foolmoon: bool,
    /// The last version that opened this library (changelog.rs).
    pub seen_version: String,
    /// The last version whose ready package a toast offered (update.rs): once per version.
    pub update_offered: String,
    /// Keep running in the tray after the window closes (Windows, Linux; tray.rs).
    pub close_to_tray: bool,
    /// The notice that MoonNotes went on running in the tray was shown (once).
    pub tray_hinted: bool,
    /// Animation: "high" animates folding, the selection and hover; empty keeps them instant.
    pub motion: String,
    /// quick New (⌘N) 's Default Kind: "doc", "markdown", or empty to repeat the last one.
    pub new_default: String,
    /// The type last created from the New menu: "doc" or "markdown" (empty before any).
    pub last_new: String,
    /// Search the web engine: "baidu", "bing", "duckduckgo"; empty is Google.
    pub search_engine: String,
    /// On launch: true shows the default folder's page; false returns to the
    /// document read last (#234). Named `start_home` in older files.
    #[serde(alias = "start_home")]
    pub start_folder: bool,
    /// Clicking a folder's name unfolds it (#736): a click on a sidebar folder's name folds or unfolds it as well as
    /// opening its page (the default since #623 was undone); off, only its chevron folds.
    pub folder_name_unfolds: bool,
    /// Open link: the browser a link opens in ("Safari", "Microsoft Edge"…),
    /// empty for the system default.
    pub browser: String,
    /// Look › Window background: paint the window opaque instead of letting the desktop
    /// show through the sidebar material.
    pub opaque_window: bool,
    /// Emoji style: "" Fluent Emoji (src/emoji_style.rs), "system" the system's.
    #[serde(default)]
    pub emoji_style: String,
    /// Look › document outline off: no heading outline (nor its button) beside the page.
    #[serde(default)]
    pub hide_outline: bool,
    /// Look › document outline Right (#518): the outline in the right margin instead of the left.
    #[serde(default)]
    pub outline_right: bool,
    /// Profile › nickname (`profile`): the name comments and the version history from this computer
    /// carry; empty: the cloud account's, else the system account's. Read from the old Comments signature too.
    #[serde(default, alias = "comment_author")]
    pub profile_name: String,
    /// Profile › Picture: the picture's file in the settings folder (`profile::save_avatar`); empty: none.
    #[serde(default)]
    pub profile_avatar: String,
    /// Edit › Comments pane: "demand" (When needed: a page opens with the pane folded, no marks in the
    /// margin) or empty (Always).
    #[serde(default)]
    pub comment_pane: String,
    /// The sidebar hidden by hand (⌘\\ or its button): new main windows open with it hidden (#510).
    #[serde(default)]
    pub sidebar_closed: bool,
    /// Look › Interface size: "small" or "large"; empty is the 13pt standard.
    pub ui_font: String,
    /// Look › Interface font: the family the sidebar, menus and settings are drawn in
    /// (a system family name); empty is the platform's own sans.
    pub ui_family: String,
    /// Look › document font: the family the note's body text and headings are drawn
    /// in (a system family name); empty follows the document theme.
    pub doc_family: String,
    /// Look › Code font (#495): the family inline code and code blocks are drawn in
    /// (a system family name); empty follows the document theme's monospace face.
    #[serde(default)]
    pub code_family: String,
    /// Look › Text size: "small", "large" or "xlarge"; empty follows the
    /// document theme. Headings, tables and code keep the theme's ratio (themes::doc_len).
    #[serde(default)]
    pub doc_size: String,
    /// Look › Line height (#591): "compact", "loose" or a multiple of the body size ("1.7"); empty
    /// follows the document theme (themes::line_factor). Every note alike.
    #[serde(default)]
    pub line_height: String,
    /// Look › Paragraph spacing (#591): "compact", "loose" or a gap in pt ("12"); empty follows the theme.
    #[serde(default)]
    pub para_gap: String,
    /// Look › Title (#558): the page title above the note, "small" (a first heading's size) or
    /// "hidden" (drawn only while the caret is in it or it is empty); empty is the theme's size.
    #[serde(default)]
    pub title_size: String,
    /// Look › Default page width: "wide" or "full"; empty is Standard. A document's own width wins.
    #[serde(default)]
    pub page_width: String,
    /// When Later put off moving the library to real folders (Unix seconds; 0 never).
    pub migrate_later: u64,
    /// Find › `.*`: the find box takes regular expressions.
    pub find_regex: bool,
    /// Backspace returns to title: Backspace at the start of the body merges the first
    /// paragraph into the title (the default); off keeps the caret in the body.
    pub backspace_to_title: bool,
    /// Space between Chinese and English (#293): typing puts a space between Han characters and Latin
    /// letters or digits. Off by default.
    #[serde(default)]
    pub cjk_spacing: bool,
    /// Look's font lists: Favorites (both lists share it) and the last families
    /// picked for each, newest first.
    #[serde(default)]
    pub font_favorites: Vec<String>,
    #[serde(default)]
    pub recent_doc_fonts: Vec<String>,
    #[serde(default)]
    pub recent_ui_fonts: Vec<String>,
    #[serde(default)]
    pub recent_code_fonts: Vec<String>,
    /// document library › Quick notes go to: the folder key quick notes go to; empty,
    /// or a top-level folder that is gone, is the first open top-level folder (2.8).
    #[serde(default, alias = "quick_note_root")]
    pub quick_note_folder: String,
    /// document library › Quick notes › Subfolder: folders inside that one, `/`-separated, made when missing; empty: its top.
    #[serde(default)]
    pub quick_note_path: String,
    /// Quick notes › Name format: the title a new quick note gets (`time::expand_date`); empty: untitled.
    #[serde(default)]
    pub quick_note_name: String,
    /// Network & Privacy › Proxy: the proxy sync, its sign-in and downloads go through (`127.0.0.1:7890`,
    /// `socks5://…`); empty follows the system's (`remote::proxy`).
    #[serde(default)]
    pub sync_proxy: String,
    /// Quick notes › Remove empty notes on close: a quick note closed as it was made goes to the Trash.
    #[serde(default)]
    pub quick_note_drop_empty: bool,
    /// Typewriter Mode (typewriter.rs): the caret's line stays in the middle of the page.
    pub typewriter: bool,
    /// Paragraph Focus (typewriter.rs): the paragraph being written stays clear, the others fade.
    pub paragraph_focus: bool,
    /// Insert menu style (`insert_tiles`): "" the list, "tiles" every block at once in columns.
    #[serde(default)]
    pub insert_menu: String,
    /// Other apps' link schemes (`whatsapp`, `obsidian` …) opened without asking: Always allow in the ask
    /// (`external_link`). This computer's, never the library's, which a shared folder could carry.
    #[serde(default)]
    pub link_schemes: Vec<String>,
    /// Vim Edit mode (src/editor/vim.rs, from #286): the editor takes Vim's keys. Off by default.
    pub vim: bool,
    /// Vim Edit mode › Switch input method automatically: outside Insert the system input method steps aside
    /// (macOS, Windows). On by default (the struct's `serde(default)`).
    pub vim_ime: bool,
    /// Spelling and grammar › Check spelling while typing (src/spelling/): misspelled words get a red wavy line. Off until
    /// turned on (the user's call, 2026-12-12: pages full of red lines). Kept under a key of its own,
    /// `check_spelling`: 0.2.4 to 0.2.10 wrote `spell_check: true` on every save without anyone
    /// choosing it, so that key is no longer read.
    #[serde(rename = "check_spelling")]
    pub spell_check: bool,
    /// Spelling and grammar › Check grammar (macOS): grammar issues get a green one. Off by default, as TextEdit's
    /// at the same time Check grammar is.
    pub grammar_check: bool,
    /// Spelling and grammar › language: a dictionary as the system names it (`en_GB`), or empty: each paragraph's own.
    pub spell_lang: String,
    /// Look › Document information: the row under the title (Date created, Last modified), off unless turned on; each document
    /// picks its items or hides it (`store::InfoRow`). Saved as `doc_info_row`: until 0.2.5 every
    /// preferences file wrote `doc_info: true` (then the default), so that key is left unread.
    #[serde(rename = "doc_info_row")]
    pub doc_info: bool,
    /// Look › Document properties: the properties panel under the title and the header's Add property, off unless
    /// turned on (2026-12-13). Off, a page's front matter is kept and read as before (search,
    /// database, `moonnotes props`); only the panel is gone.
    pub doc_props: bool,
    /// Edit › Width of new pictures: "" a new picture keeps its own size (no wider than the page),
    /// "25", "half" (50), "75" or "fit" (100): that share of the page's width.
    pub image_width: String,
    /// Edit › Alignment of new pictures (#606): "" a new picture is centred, "left" it sits at the left.
    pub image_align: String,
    /// Edit › Smooth caret (#672): the caret slides to its new place (editor/caret_glide.rs).
    pub smooth_caret: bool,
    /// Edit › Page numbers (#689): printed pages and exported PDFs carry their number at the bottom.
    pub page_numbers: bool,
    /// Edit › Wrap code blocks (@zhijunio on X): a new or pasted code block wraps its long lines, and a
    /// Markdown file's (the file can't say) open so; one a document keeps says for itself.
    pub code_wrap: bool,
    /// Edit › Code indent: what Tab puts in a code block, "" 4 spaces, "2" two, "tab" a tab.
    pub code_indent: String,
    /// Edit › Markdown quick Field、Select、Textarea、Label: `# `, `- `, `> `, ```` ``` ````, `**x**` … typed turn into blocks
    /// and marks. On by default.
    pub md_shortcuts: bool,
    /// Edit › Auto-pair brackets and quotes: an opening one typed brings its closing one. Off by default.
    pub auto_pair: bool,
    /// Edit › Smart punctuation: "" → “”, ' → ’, -- → —, ... → …. Off by default (Pages', Bear's).
    pub smart_punct: bool,
    /// `=` typed after a sum brings its answer (#570).
    pub calc: bool,
    /// Edit › Pasting from other apps: off keeps its formatting (the default), on pastes only its text,
    /// as ⌘⇧V does; copies from MoonNotes and pictures paste as they are either way.
    pub paste_plain: bool,
    /// Colours of one's own (`#rrggbb`, #606) picked for text, highlights and block fills,
    /// the latest first: the colour panels' Recently used row.
    pub custom_colors: Vec<String>,
    /// The text colour and highlight last applied, in any note (⌘⌥H and the toolbar's A put them on
    /// again); None until one is, which means a yellow highlight. Colour names or `#rrggbb`.
    pub last_colors: Option<(Option<String>, Option<String>)>,
    /// My colors: text colour and highlight pairs kept to put on together (⌃⌥1…8), in order.
    pub color_presets: Vec<ColorPreset>,
    /// Board: the color pickers' top picks pinned by dragging (upstream's per-browser
    /// `appState.colorTopPicks`), by slot (`elementStroke`, `elementBackground`, `stickyNoteBackground`).
    pub board_top_picks: std::collections::BTreeMap<String, Vec<String>>,
    /// Board › Preferences and the other switches upstream keeps per browser (`src/board/prefs.rs`).
    pub board: crate::board::prefs::BoardPrefs,
    /// The drawing studio's brushes, colours and options (`src/studio/prefs.rs`).
    pub studio: crate::studio::prefs::StudioPrefs,
}

/// The most colours of one's own the panels remember.
pub const CUSTOM_COLORS: usize = 8;

/// A colour of one's own picked: first in Recently used, once.
pub fn remember_color(hex: &str) {
    let mut p = prefs();
    p.custom_colors.retain(|c| c != hex);
    p.custom_colors.insert(0, hex.into());
    p.custom_colors.truncate(CUSTOM_COLORS);
    let _ = save(&p);
}

/// One of My colors: a text colour, a highlight or both (colour names or `#rrggbb`).
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorPreset { pub text: Option<String>, pub bg: Option<String> }

/// The most of My colors, one shortcut each.
pub const COLOR_PRESETS: usize = 8;

/// The colours last applied (a yellow highlight before any).
pub fn last_colors() -> (Option<String>, Option<String>) {
    prefs().last_colors.unwrap_or((None, Some("light-yellow".into())))
}

/// Colours applied: ⌘⌥H's from now on, in every note. `None` leaves that half as it was.
pub fn remember_last_colors(text: Option<Option<String>>, bg: Option<Option<String>>) {
    let mut p = prefs();
    let (mut t, mut b) = p.last_colors.clone().unwrap_or((None, Some("light-yellow".into())));
    if let Some(x) = text { t = x; }
    if let Some(x) = bg { b = x; }
    if p.last_colors.as_ref() == Some(&(t.clone(), b.clone())) { return; }
    p.last_colors = Some((t, b));
    let _ = save(&p);
}

/// Keeps a pair in My colors, at the end; false when it's there already, empty or the row is full.
pub fn add_color_preset(c: ColorPreset) -> bool {
    let mut p = prefs();
    if (c.text.is_none() && c.bg.is_none()) || p.color_presets.contains(&c) || p.color_presets.len() >= COLOR_PRESETS { return false; }
    p.color_presets.push(c);
    save(&p).is_ok()
}

pub fn remove_color_preset(i: usize) {
    let mut p = prefs();
    if i < p.color_presets.len() { p.color_presets.remove(i); let _ = save(&p); }
}

/// A week between asks to move the library to real folders.
const MIGRATE_ASK_EVERY: u64 = 7 * 24 * 3600;
fn unix_now() -> u64 { web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

/// Later on the move to real folders: remember when.
pub fn migrate_later() {
    let mut p = prefs();
    p.migrate_later = unix_now();
    let _ = save(&p);
}

/// Whether to ask about the move now: never put off, or a week since.
pub fn migrate_ask_due() -> bool { unix_now().saturating_sub(prefs().migrate_later) >= MIGRATE_ASK_EVERY }

/// Map a BCP 47 / POSIX locale tag to a supported interface language.
fn lang_for_locale(locale: &str) -> Option<Lang> {
    let mut parts = locale.split(['.', '@']).next().unwrap_or("").split(['-', '_']);
    let base = parts.next()?.to_ascii_lowercase();
    if base.is_empty() { return None; }
    if base == "zh" {
        // A script subtag decides (zh-Hans-HK is Simplified); otherwise the region does.
        let rest: Vec<String> = parts.map(str::to_ascii_lowercase).collect();
        let trad = rest.iter().find(|p| *p == "hans" || *p == "hant").map_or_else(|| rest.iter().any(|p| matches!(p.as_str(), "tw" | "hk" | "mo")), |s| s == "hant");
        return Some(if trad { Lang::ZhTw } else { Lang::Zh });
    }
    Lang::ALL.into_iter().find(|l| l.code() == base)
}

/// Pick the first supported system language; saved preferences still win.
fn system_lang() -> Lang {
    sys_locale::get_locales().find_map(|l| lang_for_locale(&l)).unwrap_or(Lang::En)
}

fn yes() -> bool { true }

impl Default for Preferences {
    fn default() -> Self {
        let lang = system_lang();
        Preferences { theme: String::new(), feishu: true, english: lang != Lang::Zh, language: lang.code().into(), remote_images: true, quick_hotkey: true, auto_update: false, usage_stats: Some(false), crash_reports: false, appearance: String::new(), follow_foolmoon: true, seen_version: String::new(), update_offered: String::new(), close_to_tray: true, tray_hinted: false, motion: String::new(), new_default: String::new(), last_new: String::new(), search_engine: String::new(), start_folder: false, folder_name_unfolds: true, browser: String::new(), opaque_window: false, emoji_style: String::new(), hide_outline: false, outline_right: false, profile_name: String::new(), profile_avatar: String::new(), comment_pane: String::new(), sidebar_closed: false, ui_font: String::new(), ui_family: String::new(), doc_family: String::new(), code_family: String::new(), doc_size: String::new(), line_height: String::new(), para_gap: String::new(), title_size: String::new(), page_width: String::new(), migrate_later: 0, find_regex: false, backspace_to_title: true, cjk_spacing: false, font_favorites: vec![], recent_doc_fonts: vec![], recent_ui_fonts: vec![], recent_code_fonts: vec![], quick_note_folder: String::new(), quick_note_path: String::new(), quick_note_name: String::new(), quick_note_drop_empty: false, sync_proxy: String::new(), typewriter: false, paragraph_focus: false, insert_menu: String::new(), link_schemes: vec![], vim: false, vim_ime: true, spell_check: false, grammar_check: false, spell_lang: String::new(), doc_info: false, doc_props: false, smooth_caret: false, page_numbers: false, image_width: String::new(), image_align: String::new(), code_wrap: false, code_indent: String::new(), md_shortcuts: true, auto_pair: false, smart_punct: false, calc: false, paste_plain: false, custom_colors: vec![], last_colors: None, color_presets: vec![], board_top_picks: Default::default(), board: Default::default(), studio: Default::default() }
    }
}

impl Preferences {
    /// Anonymous usage statistics on: its own switch, whatever Check for updates automatically says (#771; `settle_usage_stats`).
    pub fn usage_stats(&self) -> bool { self.usage_stats.unwrap_or(true) }
    pub fn theme_id(&self) -> String {
        if !self.theme.is_empty() { self.theme.clone() } else if self.feishu { "feishu".into() } else { "craft".into() }
    }
    pub fn lang(&self) -> Lang {
        if matches!(self.language.as_str(), "zh-TW" | "zh-Hant") { return Lang::ZhTw; }
        Lang::ALL.into_iter().find(|l| l.code() == self.language).unwrap_or(if self.english { Lang::En } else { Lang::Zh })
    }
    pub fn set_lang(&mut self, lang: Lang) {
        self.language = lang.code().into();
        self.english = lang != Lang::Zh;
    }
}

fn path() -> std::path::PathBuf { crate::store::Store::settings_dir().join("preferences.json") }

/// Show the interface in `lang` without saving it (first launch, before the library exists).
pub(crate) fn show_lang(lang: Lang) {
    let mut p = prefs();
    p.set_lang(lang);
    apply(p);
}

/// The preferences: this computer's (Apply level), the document theme, font and
/// Text size the top-level folder in front's own (W21: they go with its folder).
pub fn load() {
    *STAMP.lock().unwrap() = stamp();
    let mut p = fdl_core::vfs::read(path()).ok().and_then(|b| serde_json::from_slice::<Preferences>(&b).ok()).unwrap_or_default();
    if settle_usage_stats(&mut p) { keep_usage_stats(p.usage_stats.unwrap_or(false)); }
    crate::foolmoon::set_follow(p.follow_foolmoon);
    if let Some(root) = look_dir() {
        let look = crate::store::Store::look_at(&root);
        let d = Preferences::default();
        p.theme = look.theme.unwrap_or(d.theme);
        p.feishu = look.feishu.unwrap_or(d.feishu);
        p.doc_family = look.doc_family.unwrap_or(d.doc_family);
        p.doc_size = look.doc_size.unwrap_or(d.doc_size);
    }
    // Tests read the interface in English, whatever the machine's language or
    // the preferences a `MOONNOTES_HOME` holds; one that needs another language says so.
    #[cfg(test)]
    p.set_lang(Lang::En);
    apply(p);
}

/// #771: Anonymous usage statistics untouched in an older file followed Check for updates automatically; from now on it is its own
/// switch, fixed once to what it was then, so whoever had turned updates off stays uncounted.
fn settle_usage_stats(p: &mut Preferences) -> bool {
    if p.usage_stats.is_some() { return false }
    p.usage_stats = Some(p.auto_update);
    true
}

/// Writes the settled Anonymous usage statistics into preferences.json, touching nothing else in it.
fn keep_usage_stats(on: bool) {
    let Some(mut v) = fdl_core::vfs::read(path()).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else { return };
    let Some(o) = v.as_object_mut() else { return };
    o.insert("usage_stats".into(), on.into());
    if let Ok(b) = serde_json::to_vec_pretty(&v) { let _ = fdl_core::vfs::write(path(), b); }
}

/// The top-level folder whose look is in use: the one in front, when a top-level folder is open.
fn look_dir() -> Option<std::path::PathBuf> {
    let root = crate::store::Store::active_dir();
    (has_folders() && root.join(crate::store::INTERNAL).exists()).then_some(root)
}

/// Whether any top-level folder is open (none before first launch picks one).
fn has_folders() -> bool { HAS_FOLDERS.load(Ordering::Relaxed) }
static HAS_FOLDERS: AtomicBool = AtomicBool::new(false);
pub(crate) fn set_has_folders(on: bool) { HAS_FOLDERS.store(on, Ordering::Relaxed); }

/// Another top-level folder came to the front: its own look (theme, document font,
/// themes folder) takes over in every window. Changing look between top-level folders is
/// meant (W21).
pub(crate) fn top_switched(cx: &mut App) {
    let before = prefs();
    load();
    let now = prefs();
    if (now.theme_id(), &now.doc_family) == (before.theme_id(), &before.doc_family) && themes::dir() == *THEMES_DIR.lock().unwrap() { return }
    *THEMES_DIR.lock().unwrap() = themes::dir();
    crate::disk_watch::look_again();
    themes::load(&now.theme_id(), themes::all_loaded(), || cx.text_system().all_font_names());
    check_fonts(cx);
    for w in cx.windows() {
        if let Some(h) = w.downcast::<Workspace>() { let _ = h.update(cx, |ws, _, cx| { ws.history_limit = ws.store.history_limit(); refresh_all(ws, cx) }); }
    }
}
static THEMES_DIR: std::sync::Mutex<std::path::PathBuf> = std::sync::Mutex::new(std::path::PathBuf::new());

fn apply(p: Preferences) {
    FEISHU.store(p.feishu, Ordering::Relaxed);
    LANG.store(p.lang() as u8, Ordering::Relaxed);
    fdl_core::table::field::set_home_currency(match p.lang() { Lang::Tr => "₺", Lang::Zh | Lang::Ja => "¥", Lang::Ko => "₩", Lang::Fr | Lang::Es => "€", _ => "$" });
    // Names sort as the Finder lists them in this language (pinyin in Simplified Chinese…).
    if fdl_core::natural::collation() != fdl_core::natural::Collation::of(p.lang().code()) {
        fdl_core::natural::set_language(p.lang().code());
        crate::folder_page::names_resorted();
    }
    // On the web a language's strings are a file of their own, here before the window opens and
    // before Settings switches (`pick_lang`); should one come up otherwise, it draws again once it's here.
    #[cfg(target_family = "wasm")]
    if !crate::l10n::ready(p.lang()) {
        let l = p.lang();
        wasm_bindgen_futures::spawn_local(async move { if crate::l10n::load(l).await && lang() == l { apply(prefs()); crate::web_parts::refresh(); } });
    }
    // The Home Screen's long-press items, in this language (`home_shortcuts`; nothing off a phone).
    crate::home_shortcuts::install();
    crate::model::set_untitled(translate(crate::model::UNTITLED, p.lang()));
    MOTION_HIGH.store(p.motion == "high", Ordering::Relaxed);
    SMOOTH_CARET.store(p.smooth_caret, Ordering::Relaxed);
    TYPEWRITER.store(p.typewriter, Ordering::Relaxed);
    fdl_core::model::set_code_wrap(p.code_wrap);
    DOC_INFO.store(p.doc_info, Ordering::Relaxed);
    DOC_PROPS.store(p.doc_props, Ordering::Relaxed);
    PARAGRAPH_FOCUS.store(p.paragraph_focus, Ordering::Relaxed);
    INSERT_TILES.store(p.insert_menu == "tiles", Ordering::Relaxed);
    TITLE_MODE.store(title_mode_of(&p.title_size), Ordering::Relaxed);
    PAGE_WIDTH.store(page_width_of(&p.page_width), Ordering::Relaxed);
    VIM.store(p.vim, Ordering::Relaxed);
    VIM_IME.store(p.vim_ime, Ordering::Relaxed);
    SPELL_CHECK.store(p.spell_check, Ordering::Relaxed);
    GRAMMAR_CHECK.store(p.grammar_check, Ordering::Relaxed);
    *SPELL_LANG.write().unwrap_or_else(|e| e.into_inner()) = p.spell_lang.clone();
    // Before the themes are read (startup) the base comes from `feishu`.
    themes::select(&p.theme_id());
    themes::set_doc_font(&p.doc_family);
    themes::set_doc_size(&p.doc_size);
    themes::set_spacing(&p.line_height, &p.para_gap);
    themes::set_code_font(&p.code_family);
    theme::set_ui_family(&p.ui_family);
    *PREFS.write().unwrap() = Some(p);
    #[cfg(not(target_family = "wasm"))]
    crate::foolmoon_sheet::changed();
}

/// Startup and each new window: with a font chosen, read the installed
/// families once so one that has been uninstalled since falls back to the
/// default face (`fonts::store`) instead of GPUI's last resort, and note which
/// punctuation it draws itself (`fonts::probe`). Without one, fonts stay
/// unenumerated; only whether the Chinese punctuation face is here is
/// looked up (`fonts::check_cjk_punct`).
pub fn check_fonts(cx: &App) {
    crate::fonts::check_cjk_punct(cx);
    let p = prefs();
    if p.ui_family.trim().is_empty() && p.doc_family.trim().is_empty() && p.code_family.trim().is_empty() { return }
    crate::fonts::families(cx);
    load_downloaded(&p.doc_family, cx);
    crate::fonts::probe(&p.doc_family, cx);
    crate::fonts::probe(&p.ui_family, cx);
    themes::set_doc_font(&p.doc_family);
    themes::set_code_font(&p.code_family);
    theme::set_ui_family(&p.ui_family);
}

/// A document font from Settings's download list: registered if this run has
/// it, else read from the cache (`Mode::Cache`: a deleted or damaged copy is
/// not fetched behind the reader's back; the font row offers it again and
/// the default face stands in, as for an uninstalled font).
fn load_downloaded(family: &str, cx: &App) {
    use crate::font_downloads as fd;
    let Some(e) = fd::by_family(family) else { return };
    if fd::register(&e.id, cx.text_system()) { crate::fonts::added(&e.family); return }
    if fd::on_disk(&e.id) { fd::want(&e.id, fd::Mode::Cache); }
}

/// The download list's font picked while it was still on its way (its id):
/// it becomes the document font when it arrives.
static PENDING_DOC: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// A downloadable font arrived or failed (`font_downloads::Changed`, every
/// window): a pending pick takes effect or is dropped with a toast (the font
/// in use stays); the document font in use starts drawing in it.
pub fn font_changed(cx: &mut App) {
    use crate::font_downloads as fd;
    let c = cx.global::<fd::Changed>().clone();
    let Some(e) = fd::entry(&c.id) else { return };
    let pending = { let mut p = PENDING_DOC.lock().unwrap(); if p.as_deref() == Some(c.id.as_str()) { p.take() } else { None } };
    let uses = prefs().doc_family.eq_ignore_ascii_case(&e.family);
    let ws = cx.active_window().or_else(|| cx.windows().first().copied()).and_then(|w| w.downcast::<Workspace>());
    // Picked from a cache that turned out damaged: download it after all.
    if !c.ok && c.error.is_none() && pending.is_some() {
        *PENDING_DOC.lock().unwrap() = pending;
        fd::want(&c.id, fd::Mode::Now);
        return;
    }
    if !c.ok {
        if pending.is_some() && let Some(w) = ws {
            let msg = crate::localized_format!("Downloading {} failed; the current font stays: {}", e.name(), c.error.clone().unwrap_or_default());
            let _ = w.update(cx, |ws, _, cx| ws.show_toast_kind(ui::ToastKind::Error, &msg, cx));
        }
        return;
    }
    if !(uses || pending.is_some()) { return }
    // Xiaolai registers when a board first needs it; as a document font, now.
    fd::register(&e.id, cx.text_system());
    crate::fonts::added(&e.family);
    let family = e.family.clone();
    match (pending, ws) {
        (Some(_), Some(w)) => { let _ = w.update(cx, |ws, _, cx| ws.set_pref(|p| p.doc_family = family, cx)); }
        _ => {
            crate::fonts::probe(&family, cx);
            themes::set_doc_font(&family);
            for w in cx.windows() {
                if let Some(h) = w.downcast::<Workspace>() { let _ = h.update(cx, |ws, _, cx| refresh_all(ws, cx)); }
            }
        }
    }
}

/// Tell the OS which look the app wants (macOS: the window material, menus
/// and dialogs follow it); empty follows the system.
pub fn apply_appearance(pref: &str) {
    #[cfg(target_os = "macos")]
    unsafe {
        use objc::{class, msg_send, sel, sel_impl};
        use objc::runtime::Object;
        let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
        let name = match pref { "light" => Some(c"NSAppearanceNameAqua"), "dark" => Some(c"NSAppearanceNameDarkAqua"), _ => None };
        let look: *mut Object = match name {
            Some(n) => { let s: *mut Object = msg_send![class!(NSString), stringWithUTF8String: n.as_ptr()]; msg_send![class!(NSAppearance), appearanceNamed: s] }
            None => std::ptr::null_mut(),
        };
        let _: () = msg_send![app, setAppearance: look];
    }
    #[cfg(not(target_os = "macos"))]
    let _ = pref;
}

/// Draw light or dark as the preference and the system say; true when the look changed.
pub fn sync_dark(cx: &App) -> bool {
    // FoolMoon: while its look is followed, its material alone says light or dark. An appearance picked before that (its
    // row is hidden then) would put the ink of one on the ground of the other. The system decides only without either.
    let on = crate::foolmoon::dark().unwrap_or_else(|| match prefs().appearance.as_str() {
        "light" => false,
        "dark" => true,
        _ => matches!(cx.window_appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark),
    });
    let changed = theme::set_dark(on);
    if changed { themes::touch(); }
    changed
}

/// The current preferences (loaded on first use).
static VIM: AtomicBool = AtomicBool::new(false);
static VIM_IME: AtomicBool = AtomicBool::new(true);
/// Vim Edit mode is on (read on every key and frame, so not through `prefs()`).
pub fn vim() -> bool { VIM.load(Ordering::Relaxed) }
/// Vim Edit mode › Switch input method automatically.
pub fn vim_ime() -> bool { VIM_IME.load(Ordering::Relaxed) }
static SPELL_CHECK: AtomicBool = AtomicBool::new(true);
static GRAMMAR_CHECK: AtomicBool = AtomicBool::new(false);
static SPELL_LANG: std::sync::RwLock<String> = std::sync::RwLock::new(String::new());
/// Check spelling while typing (read on every frame and from the checking thread, so not through `prefs()`).
pub fn spell_check() -> bool { SPELL_CHECK.load(Ordering::Relaxed) }
/// Check grammar.
pub fn grammar_check() -> bool { GRAMMAR_CHECK.load(Ordering::Relaxed) }
/// Spelling and grammar › language: empty for each paragraph's own.
pub fn spell_lang() -> String { SPELL_LANG.read().unwrap_or_else(|e| e.into_inner()).clone() }

pub fn prefs() -> Preferences {
    if PREFS.read().unwrap().is_none() { load(); }
    PREFS.read().unwrap().clone().unwrap_or_default()
}

pub(crate) fn save(p: &Preferences) -> anyhow::Result<()> {
    use std::io::Write;
    let root = crate::store::Store::settings_dir();
    fdl_core::vfs::create_dir_all(&root)?;
    let tmp = root.join("preferences.json.tmp");
    let mut f = fdl_core::vfs::File::create(&tmp)?;
    f.write_all(&serde_json::to_vec_pretty(p)?)?;
    f.sync_all()?;
    fdl_core::vfs::rename(tmp, path())?;
    *STAMP.lock().unwrap() = stamp();
    // The document theme, font and Text size are the top-level folder in front's (W21).
    if let Some(root) = look_dir() {
        let look = crate::store::FolderLook { theme: Some(p.theme.clone()), feishu: Some(p.feishu), doc_family: Some(p.doc_family.clone()), doc_size: Some(p.doc_size.clone()) };
        if crate::store::Store::look_at(&root) != look { crate::store::Store::save_look_at(&root, &look)?; }
    }
    apply(p.clone());
    Ok(())
}

/// When preferences.json was last read or written here.
static STAMP: std::sync::Mutex<Option<std::time::SystemTime>> = std::sync::Mutex::new(None);
fn stamp() -> Option<std::time::SystemTime> {
    #[cfg(not(target_family = "wasm"))]
    return std::fs::metadata(path()).and_then(|m| m.modified()).ok();
    #[cfg(target_family = "wasm")]
    None
}

/// The app coming forward: preferences `moonnotes settings --set` wrote meanwhile take over (and
/// aren't overwritten by the next change made here).
pub(crate) fn reread(this: &mut Workspace, cx: &mut Context<Workspace>) {
    let now = stamp();
    if now.is_none() || *STAMP.lock().unwrap() == now { return }
    let old = prefs();
    load();
    let p = prefs();
    if (p.vim, p.vim_ime) != (old.vim, old.vim_ime) && let Some(ed) = &this.editor { ed.update(cx, |e, cx| e.vim_pref_changed(cx)); }
    if (p.spell_check, p.grammar_check, &p.spell_lang) != (old.spell_check, old.grammar_check, &old.spell_lang) { crate::spelling::bump(); }
    if p.typewriter != old.typewriter && let Some(ed) = &this.editor { ed.update(cx, |e, cx| e.typewriter_changed(cx)); }
    refresh_all(this, cx);
}

/// What a changed preference does apart from any window.
fn whole_app(old: &Preferences, p: &Preferences, cx: &mut App) {
    // Anonymous usage statistics off: forget the app's id and waiting days.
    if old.usage_stats() && !p.usage_stats() { crate::usage::forget(); }
    if p.follow_foolmoon != old.follow_foolmoon {
        crate::foolmoon::set_follow(p.follow_foolmoon);
        apply_appearance(&p.appearance);
        sync_dark(cx);
        cx.refresh_windows();
    }
    if p.appearance != old.appearance { apply_appearance(&p.appearance); }
    if p.close_to_tray != old.close_to_tray { crate::tray::sync(); }
}

/// `set_pref` for a change that comes from outside MoonNotes: through a window when there is one, else
/// (in the tray) by itself. What the command line wrote meanwhile is read first.
pub(crate) fn set_from_outside(windows: &[WindowHandle<Workspace>], f: impl Fn(&mut Preferences), cx: &mut App) {
    if windows.iter().any(|w| w.update(cx, |w, _, cx| { reread(w, cx); w.set_pref(&f, cx) }).is_ok()) { return }
    if stamp().is_some_and(|s| *STAMP.lock().unwrap() != Some(s)) { load(); }
    let old = prefs();
    let mut p = old.clone();
    f(&mut p);
    match save(&p) {
        Ok(()) => whole_app(&old, &p, cx),
        Err(e) => crate::logging::write(&format!("preferences: {e}")),
    }
}

/// Redraw every window's document after the theme or language changed.
pub(crate) fn refresh_all(this: &mut Workspace, cx: &mut Context<Workspace>) {
    fn refresh(ws: &mut Workspace, cx: &mut Context<Workspace>) {
        ws.settings_filter.update(cx, |f, cx| { f.placeholder_color = Theme::text_disabled(); f.set_placeholder(tr("Search shortcuts"), cx) });
        ws.search.update(cx, |f, _| f.placeholder_color = Theme::text_disabled());
        if let Some(editor) = &ws.editor {
            editor.update(cx, |e, cx| { e.cache.borrow_mut().clear(); e.refresh_theme(); cx.notify(); });
        }
        cx.notify();
    }
    refresh(this, cx);
    // The other windows. Skip this workspace, and never read a window that is
    // mid-update (the one a click came from): GPUI panics on that, so ask
    // `is_active` first, which is None for a window on the update stack.
    let me = cx.entity_id();
    for w in cx.windows() {
        if let Some(h) = w.downcast::<Workspace>()
            && h.is_active(cx).is_some()
            && h.entity(cx).is_ok_and(|e| e.entity_id() != me)
        {
            let _ = h.update(cx, |ws, _, cx| refresh(ws, cx));
        }
    }
    crate::app::set_menus(cx);
    cx.refresh_windows();
}

/// A theme file in the user's editor; scripted runs only log it (they must
/// not start other apps).
fn open_in_editor(p: &std::path::Path, cx: &mut App) {
    if crate::devtools::scripted() { eprintln!("devtools: open {}", p.display()); return }
    cx.open_url(&format!("file://{}", p.display()));
}

/// Theme files are watched: saving one in an editor redraws at once. One watch for the app, every
/// window redrawn (#497: through `disk_watch`; where the system can't report changes, a look every
/// 0.8 s as before).
pub(crate) fn watch_themes(cx: &mut Context<Workspace>) {
    static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if STARTED.swap(true, std::sync::atomic::Ordering::Relaxed) { return }
    let mut last = themes::stamp();
    let mut watch = crate::disk_watch::Watch::default();
    cx.spawn(async move |_, cx| loop {
        // The folder may not be there yet (no theme of the user's): its parent says when it is.
        // It moves with the top-level folder in front, which wakes the loop (`disk_watch::look_again`).
        let dir = themes::dir();
        let target = if dir.exists() { Some(dir) } else { dir.parent().map(|p| p.to_path_buf()) };
        watch.follow(target.map(|path| crate::disk_watch::Target { path, deep: false }).into_iter().collect());
        watch.wait((!watch.covers()).then_some(std::time::Duration::from_millis(800)), cx.background_executor()).await;
        let now = cx.background_executor().spawn(async { themes::stamp() }).await;
        if now == last { continue }
        last = now;
        cx.update(|cx| for w in cx.windows().into_iter().filter_map(|w| w.downcast::<Workspace>()) { let _ = w.update(cx, |w, _, cx| w.reload_themes(cx)); });
    }).detach();
}

// ---- the view

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page { #[default] General, Appearance, Editing, Shortcuts, Sync, Privacy, Agents, Changelog, About }

impl Page {
    fn title(self) -> &'static str {
        match self {
            Page::General => tr("General"),
            Page::Appearance => tr("Appearance"),
            Page::Editing => tr("Editing"),
            Page::Shortcuts => tr("Shortcuts"),
            Page::Sync => tr("Sync"),
            Page::Privacy => tr("Network & Privacy"),
            Page::Agents => tr("Agent"),
            Page::Changelog => tr("Changelog"),
            Page::About => tr("About"),
        }
    }
    fn icon(self) -> &'static str {
        match self {
            Page::General => "view-settings",
            Page::Appearance => "palette",
            Page::Editing => "pen-line",
            Page::Shortcuts => "keyboard",
            Page::Sync => "cloud",
            Page::Privacy => "lock",
            Page::Agents => "code",
            Page::Changelog => "list",
            Page::About => "info",
        }
    }
}

/// The sidebar list, one evenly spaced run (ten rows need no unlabelled
/// groups); `None` is Trash (its own view, shown with this sidebar). Changelog
/// sits by About, which says where updates stand.
const NAV: [Option<Page>; 10] = [Some(Page::General), Some(Page::Appearance), Some(Page::Editing), Some(Page::Agents), Some(Page::Shortcuts), Some(Page::Sync), Some(Page::Privacy), None, Some(Page::Changelog), Some(Page::About)];

// ---- controls (switch on the accent, 30pt buttons, grouped rows)

const COLUMN_W: f32 = 640.;

/// A titled group: the caption above, then the rows in one card, split by
/// `Separator`s.
pub(crate) fn group(id: impl Into<ElementId>, title: Option<&'static str>, rows: Vec<AnyElement>) -> Div {
    let n = rows.len();
    let mut card = Card::new(id).w_full().overflow_hidden();
    for (i, r) in rows.into_iter().enumerate() {
        card = card.child(div().w_full().flex().flex_col().child(r));
        if i + 1 < n { card = card.child(Separator::new()); }
    }
    // the caption hangs over its own card (`label_gap`), sections stand `section_gap` apart
    div().w_full().flex().flex_col().gap(px(crate::design::geo().label_gap)).children(title.map(caption)).child(card)
}

/// A pressable row of a `group` card rounds its outer corners as the card does, so its hover
/// fill stays inside the card (a clip here is square: the card's own corners don't trim it).
pub(crate) fn card_edges<E: Styled>(e: E, first: bool, last: bool) -> E {
    let r = px(crate::design::geo().card_r);
    let e = if first { e.rounded_t(r) } else { e };
    if last { e.rounded_b(r) } else { e }
}

pub(crate) fn caption(t: &'static str) -> Div {
    div().px(px(4.)).text_size(px(theme::ui_font())).line_height(px(theme::ui_font() + 5.)).font_weight(FontWeight::SEMIBOLD).text_color(Theme::sidebar_section()).child(t)
}

thread_local! {
    /// The settings page being drawn is a phone's (`render_settings`): a field's or a choice's row stacks.
    static NARROW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A setting's control, as `row` lays it out on a phone: a field, a dropdown or a segmented choice
/// goes under the words, the card's width; a switch or a button stays at the right.
pub(crate) trait RowControl: IntoElement + Sized {
    fn stacks(&self) -> bool { false }
    fn fill(self) -> AnyElement { self.into_any_element() }
}
impl RowControl for Field {
    fn stacks(&self) -> bool { true }
    fn fill(self) -> AnyElement { self.w_full().max_w_full().into_any_element() }
}
impl RowControl for Segmented { fn stacks(&self) -> bool { true } }
impl RowControl for crate::design::focus::Focusable {}
impl RowControl for crate::design::Button {}
impl RowControl for Div {}
impl RowControl for Stateful<Div> {}
impl RowControl for AnyElement {}

/// A control of a few parts holding a field (a field and its Add): stacks as a field does, `0` laid
/// out to the card's width (`narrow`).
#[derive(IntoElement)]
pub(crate) struct Wide(pub Div);
impl RenderOnce for Wide { fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement { self.0 } }
impl RowControl for Wide {
    fn stacks(&self) -> bool { true }
    fn fill(self) -> AnyElement { self.0.w_full().into_any_element() }
}

/// The settings page being drawn is a phone's: what stacks goes under the words.
pub(crate) fn narrow() -> bool { NARROW.get() }

/// One setting: `design::Item`, its control on the right; on a phone a field's, a dropdown's or a
/// segmented choice's under the words instead, the card's width, so the words keep the width to read
/// in (in 0.2.5 a 200pt field beside them left four characters to a line).
pub(crate) fn row(title: impl Into<SharedString>, desc: Option<SharedString>, control: impl RowControl) -> Div {
    let stack = NARROW.get() && control.stacks();
    let control = if stack { control.fill() } else { control.into_any_element() };
    div().w_full().child(crate::design::Item::new(title).description(desc).stacked(stack).child(control))
}

fn desc(s: &'static str) -> Option<SharedString> { Some(s.into()) }

/// A `Switch` that takes the click (the switch itself only draws).
pub(crate) fn switch(id: impl Into<ElementId>, on: bool) -> crate::design::focus::Focusable {
    let id = id.into();
    crate::design::focus::focusable(div().id(id.clone()).flex_none().flex().items_center().cursor_control().child(Switch::new(id, on)), 10.)
}

/// Look › theme CSS (duplicate, edit, restore a theme's stylesheet): hidden in
/// this release while editing themes by hand settles.
const THEME_CSS: bool = false;

/// An open dropdown on General (see `Workspace::select`): its choices, which one
/// is picked and which is highlighted, and what picking one does.
pub struct PrefMenu {
    id: SharedString,
    labels: Vec<SharedString>,
    /// A list of actions (a folder's ⋯), not a choice: no checks, and this one in red.
    actions: Option<Option<usize>>,
    selected: usize,
    focused: usize,
    on: std::rc::Rc<dyn Fn(&mut Workspace, usize, &mut Context<Workspace>)>,
}

impl PrefMenu {
    /// A list of actions (a ⋯), `danger` in red; `on` gets the index picked.
    pub(crate) fn actions(id: SharedString, labels: Vec<SharedString>, danger: Option<usize>, on: std::rc::Rc<dyn Fn(&mut Workspace, usize, &mut Context<Workspace>)>) -> Self {
        PrefMenu { id, labels, actions: Some(danger), selected: usize::MAX, focused: 0, on }
    }
    pub(crate) fn id(&self) -> &SharedString { &self.id }
}

/// Which family a font list picks: the note's text, its code (#495) or the interface's.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FontTarget { Doc, Code, Ui }

impl FontTarget {
    fn key(self) -> &'static str { match self { FontTarget::Doc => "doc", FontTarget::Code => "code", FontTarget::Ui => "ui" } }
    /// The family in use ("" follows the theme / the platform).
    fn current(self) -> String { let p = prefs(); match self { FontTarget::Doc => p.doc_family, FontTarget::Code => p.code_family, FontTarget::Ui => p.ui_family } }
    /// Its Recently used.
    fn recent(self, p: &Preferences) -> &Vec<String> { match self { FontTarget::Doc => &p.recent_doc_fonts, FontTarget::Code => &p.recent_code_fonts, FontTarget::Ui => &p.recent_ui_fonts } }
    /// The first row of the list: put the setting back to the default.
    fn reset_label(self) -> &'static str {
        match self { FontTarget::Doc | FontTarget::Code => tr("Theme default"), FontTarget::Ui => tr("System font") }
    }
    /// The family `family` is shown in for now (`Workspace::show_font`), or for good.
    fn show(self, family: &str) {
        match self { FontTarget::Doc => themes::set_doc_font(family), FontTarget::Code => themes::set_code_font(family), FontTarget::Ui => theme::set_ui_family(family) }
    }
}

/// Look › document font / Interface font: the open font list. Its search field filters the
/// system's families (`crate::fonts`, read once per run); ↑ / ↓ walk the
/// list, ↩ picks.
pub struct FontMenu {
    pub field: Entity<TextField>,
    target: FontTarget,
    /// The row the arrow keys or the pointer are on (a font can be listed
    /// twice: in Favorites and in its section). Reset when the rows change.
    focused: Option<usize>,
    /// Other language and Symbols is open.
    others: bool,
    /// The family the page shows for now (hover / arrows), until the list
    /// closes: picked, it stays; else the saved one comes back.
    previewing: Option<String>,
    preview_task: Option<Task<()>>,
    /// The list is virtual (hundreds of families, each shaped in its own
    /// face) and follows the arrow keys.
    scroll: UniformListScrollHandle,
    _sub: Subscription,
}

/// A row of a font list.
#[derive(Clone, Debug, PartialEq)]
enum Choice {
    /// Theme default / System font.
    Reset,
    /// A section's caption (Favorites, Recently used, a class).
    Header(SharedString),
    /// An installed family, or (`dl`) one of `font_downloads`'s fonts.
    /// `flat`: outside its class's section (Favorites, Recently used, a search), so it
    /// says what it is.
    Font { family: String, dl: Option<&'static str>, flat: bool },
    /// Other language and Symbols (how many), open or not.
    Others(usize, bool),
}

impl Choice {
    /// What focus and picking go by: "" for the reset, the family, or
    /// `DOWNLOAD` and the font's id.
    fn key(&self) -> Option<String> {
        match self {
            Choice::Reset => Some(String::new()),
            Choice::Font { dl: Some(id), .. } => Some(format!("{DOWNLOAD}{id}")),
            Choice::Font { family, .. } => Some(family.clone()),
            _ => None,
        }
    }
}

/// What marks a download row's key.
const DOWNLOAD: char = '\u{1}';

/// The family a key draws in, if it can be shown now ("" for the reset; a
/// download that isn't here yet: None).
fn key_family(key: &str, cx: &App) -> Option<String> {
    let Some(id) = key.strip_prefix(DOWNLOAD) else { return Some(key.to_string()) };
    let e = crate::font_downloads::entry(id)?;
    (crate::font_downloads::fonts(id).is_some() || crate::fonts::installed(&e.family, cx)).then(|| e.family.clone())
}

/// The sections in the interface language's order: the CJK classes first
/// for Chinese, Japanese and Korean, the Latin ones first otherwise.
fn class_order(lang: Lang) -> [crate::font_classes::Class; 8] {
    use crate::font_classes::Class::*;
    if matches!(lang, Lang::Zh | Lang::ZhTw | Lang::Ja | Lang::Ko) { [Hei, Song, Kai, Yuan, Mono, LatinSans, LatinSerif, Other] } else { [LatinSans, LatinSerif, Mono, Hei, Song, Kai, Yuan, Other] }
}

/// What a row's font is (a download's from the catalog).
fn font_info(family: &str, dl: Option<&crate::font_downloads::Entry>) -> crate::font_classes::Info {
    use crate::font_classes::{guess, info, Class, Info};
    if let Some(e) = dl {
        let cjk = e.group == crate::font_downloads::Group::Cjk || e.id == "maple-mono-cn";
        // a Chinese font in the catalog covers simplified Chinese (tools/fonts/stage.py checks)
        let han = if cjk { 1. } else { 0. };
        return Info { class: e.class(), latin: true, han, trad: cjk, kana: false, hangul: false, arabic: false, symbol: false, other_lang: false };
    }
    let mut i = info(family).unwrap_or_else(|| guess(family));
    if let Some(c) = crate::font_classes::known(family) { i.class = c; }
    if i.class == Class::Other && i.latin && !i.symbol { i.class = Class::LatinSans; }
    i
}

/// Folded under Other language and Symbols: symbol faces, and faces for another script
/// than the interface's (Arabic faces stay out for the Arabic interface).
fn folded(i: &crate::font_classes::Info, lang: Lang) -> bool {
    let own = match lang { Lang::Ar => i.arabic, Lang::Ko => i.hangul, Lang::Ja => i.kana, _ => false };
    i.symbol || i.other_lang && !own
}

/// Within a section, what suits the interface language first.
fn rank(i: &crate::font_classes::Info, lang: Lang) -> u8 {
    match lang {
        Lang::Zh => if i.simplified() { 0 } else if i.han > 0.2 { 1 } else { 2 },
        Lang::ZhTw => if i.trad { 0 } else { 1 },
        Lang::Ja => if i.kana { 0 } else { 1 },
        Lang::Ko => if i.hangul { 0 } else { 1 },
        _ => if i.latin { 0 } else { 1 },
    }
}

/// Look's font list. Without a search: the reset, Favorites, Recently used (5 at most),
/// then a section per class (`font_classes`) in the interface language's
/// order, the installed families and (document font) the downloadable fonts, then
/// Other language and Symbols folded. A search lists every match, flat.
fn font_choices(term: &str, target: FontTarget, others: bool, cx: &App) -> Vec<Choice> {
    let downloads: Vec<&'static crate::font_downloads::Entry> = if target == FontTarget::Doc { crate::font_downloads::listed().collect() } else { vec![] };
    let p = prefs();
    arrange(term, others, &crate::fonts::families(cx), &downloads, &p.font_favorites, target.recent(&p), lang(), target == FontTarget::Code)
}

/// `font_choices` from its inputs.
/// `mono_first`: Code font's list leads with the monospace faces.
#[allow(clippy::too_many_arguments)]
fn arrange(term: &str, others: bool, families: &[String], downloads: &[&'static crate::font_downloads::Entry], favorites: &[String], recent: &[String], lang: Lang, mono_first: bool) -> Vec<Choice> {
    use crate::font_downloads as fd;
    // installed families, minus those the download list holds
    let mut all: Vec<(String, Option<&'static fd::Entry>)> = families.iter().filter(|f| !downloads.iter().any(|d| d.family.eq_ignore_ascii_case(f))).map(|f| (f.clone(), None)).collect();
    all.extend(downloads.iter().map(|d| (d.family.clone(), Some(*d))));
    let name = |f: &str, d: Option<&fd::Entry>| d.map_or_else(|| f.to_string(), |d| d.name().to_string());
    let font = |f: &str, d: Option<&'static fd::Entry>, flat: bool| Choice::Font { family: f.to_string(), dl: d.map(|d| d.id.as_str()), flat };
    let mut order = class_order(lang);
    if mono_first && let Some(i) = order.iter().position(|c| *c == crate::font_classes::Class::Mono) { order[..=i].rotate_right(1); }
    let sort_key = |(f, d): &(String, Option<&'static fd::Entry>)| { let i = font_info(f, *d); (order.iter().position(|c| *c == i.class), rank(&i, lang), d.is_some(), crate::font_classes::known_rank(f), name(f, *d).to_lowercase()) };
    let term = term.trim().to_lowercase();
    if !term.is_empty() {
        let mut hits: Vec<_> = all.into_iter().filter(|(f, d)| f.to_lowercase().contains(&term) || fdl_core::spell::matches(f, &term) || d.is_some_and(|d| d.zh.to_lowercase().contains(&term) || fdl_core::spell::matches(&d.zh, &term) || d.en.to_lowercase().contains(&term))).collect();
        hits.sort_by_cached_key(sort_key);
        return hits.iter().map(|(f, d)| font(f, *d, true)).collect();
    }
    let find = |f: &String| all.iter().find(|(a, _)| a.eq_ignore_ascii_case(f)).cloned();
    let mut list = vec![Choice::Reset];
    for (label, picks) in [(tr("Favorites"), favorites), (tr("Recent"), recent)] {
        let rows: Vec<_> = picks.iter().filter_map(find).take(5).collect();
        if rows.is_empty() { continue }
        list.push(Choice::Header(label.into()));
        list.extend(rows.iter().map(|(f, d)| font(f, *d, true)));
    }
    let (mut shown, mut hidden): (Vec<_>, Vec<_>) = all.into_iter().partition(|(f, d)| !folded(&font_info(f, *d), lang));
    shown.sort_by_cached_key(sort_key);
    hidden.sort_by_cached_key(|(f, _)| f.to_lowercase());
    let mut class = None;
    for (f, d) in &shown {
        let c = font_info(f, *d).class;
        if class != Some(c) { list.push(Choice::Header(c.label().into())); class = Some(c); }
        list.push(font(f, *d, false));
    }
    if !hidden.is_empty() {
        list.push(Choice::Others(hidden.len(), others));
        if others { list.extend(hidden.iter().map(|(f, d)| font(f, *d, true))); }
    }
    list
}

/// A row's sample, in the interface language.
fn font_sample() -> &'static str {
    match lang() {
        Lang::Zh | Lang::ZhTw => "永和九年 The quick brown fox",
        Lang::Ja => "いろはにほへと The quick brown fox",
        Lang::Ko => "다람쥐 헌 쳇바퀴 The quick brown fox",
        Lang::Ar => "أبجد هوز The quick brown fox",
        _ => "The quick brown fox jumps",
    }
}

/// A font row: its name (the interface's face), a sample in its own face
/// (Preview after download for a download not here yet), what it is (Latin, Traditional …,
/// Trial), then a check when in use, a download's size or progress, its
/// delete button, and the star that keeps it in Favorites.
/// `key` / `row` / `target`: what hovering previews and a click picks.
#[allow(clippy::too_many_arguments)]
fn font_row(family: &str, dl: Option<&'static str>, flat: bool, g: SharedString, focused: bool, current: &str, (key, row, target): (String, usize, FontTarget), cx: &mut Context<Workspace>) -> Div {
    use crate::font_downloads as fd;
    let e = dl.and_then(fd::entry);
    let zh = matches!(lang(), Lang::Zh | Lang::ZhTw);
    let info = font_info(family, e);
    let small = |t: String| div().flex_none().text_size(px(crate::design::geo().text_xs)).text_color(crate::design::color::muted_foreground()).child(t);
    let tag = |t: &str| crate::design::Badge::secondary(t.to_string());
    let here = e.is_none_or(|e| fd::on_disk(&e.id) || crate::fonts::installed(&e.family, cx) && !fd::registered(&e.id));
    let drawable = e.is_none_or(|e| crate::fonts::installed(&e.family, cx) || fd::fonts(&e.id).is_some() && fd::register(&e.id, cx.text_system()));
    let mut tags: Vec<&str> = vec![];
    if zh && !info.class.cjk() && info.han < 0.2 && !folded(&info, lang()) && (flat || info.class == crate::font_classes::Class::Mono) { tags.push(tr("Latin")); }
    if lang() == Lang::Zh && info.partial_han() { tags.push(if info.trad { tr("Traditional") } else { tr("Partial Chinese") }); }
    if e.is_some_and(|e| e.trial) { tags.push(tr("Trial")); }
    let picked = family.eq_ignore_ascii_case(current);
    let status = match e {
        Some(e) if fd::pending(&e.id) => small(format!("{:.0}%", fd::progress(&e.id) * 100.)).into_any_element(),
        Some(e) if !here => {
            let mb = e.size() as f64 / 1e6;
            div().flex_none().flex().items_center().gap(px(4.)).child(small(if mb < 10. { format!("{mb:.1} MB") } else { format!("{mb:.0} MB") }))
                .child(crate::design::icon("download", 14., crate::design::color::muted_foreground())).into_any_element()
        }
        _ => div().flex_none().w(px(16.)).flex().justify_center().when(picked, |d| d.child(crate::design::icon("check", 14., crate::design::color::foreground()))).into_any_element(),
    };
    let fav = prefs().font_favorites.iter().any(|f| f.eq_ignore_ascii_case(family));
    let label: SharedString = e.map_or_else(|| family.to_string(), |e| e.name().to_string()).into();
    let sample = if drawable { div().font_family(SharedString::from(family.to_string())).text_color(crate::design::color::muted_foreground()).child(font_sample()) }
        else { div().text_color(crate::design::color::disabled()).child(tr("Preview after download")) };
    let (del, star) = (dl.map(str::to_string), family.to_string());
    let hover_key = key.clone();
    div().w_full().flex().flex_col().relative().children(crate::devtools::row_probe(label.clone())).child(MenuItem::new(g.clone()).selected(focused)
        // Touch: a tap's pointer would preview the font under it; a tap picks.
        .on_hover(cx.listener(move |w, hovered: &bool, _, cx| if *hovered && !crate::design::touch() { w.preview_font(hover_key.clone(), row, cx) }))
        .on_click(cx.listener(move |w, _, window, cx| w.pick_font(key.clone(), target, window, cx)))
        .child(div().flex_none().w(px(if crate::design::touch() { 120. } else { 150. })).overflow_hidden().whitespace_nowrap().text_ellipsis().child(ui::ui_text(label)))
        .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_size(px(theme::ui_font())).child(sample))
        .children(tags.into_iter().map(tag))
        .child(status)
        .when(e.is_some_and(|e| fd::on_disk(&e.id) && !fd::pending(&e.id)), |d| d.child(div().relative().children(crate::devtools::anchor_probe(format!("font-del-{}", del.clone().unwrap_or_default())))
            .child(Button::ghost(SharedString::from(format!("font-del-{}", del.clone().unwrap_or_default()))).sized(ButtonSize::Xs).icon("bin")
            .on_click(cx.listener(move |w, _, _, cx| { cx.stop_propagation(); if let Some(id) = &del { w.delete_download(id, cx) } })))))
        .child(Button::ghost(SharedString::from(format!("{g}-star"))).sized(ButtonSize::Xs)
            .child(crate::design::icon("star", 14., if fav { crate::design::color::primary() } else { crate::design::color::disabled() }))
            .on_click(cx.listener(move |w, _, _, cx| { cx.stop_propagation(); w.toggle_favorite(&star, cx) }))))
}

thread_local! {
    /// Text size's Custom was picked this session: its stepper shows though the size may be a preset's.
    static DOC_CUSTOM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Bumped at each step of Text size's stepper, so only the last of a burst is written.
    static DOC_SIZE_GEN: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// Line height's / Paragraph spacing's Custom was picked this session: its stepper shows though the value may be a preset's.
    static LINE_CUSTOM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static GAP_CUSTOM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A segmented control, each segment `(id, i)`.
fn segmented(id: &'static str, labels: &[&'static str], selected: usize, on: impl Fn(&mut Workspace, usize, &mut Context<Workspace>) + Clone + 'static, cx: &mut Context<Workspace>) -> Segmented {
    Segmented::new(id).children(labels.iter().enumerate().map(|(i, label)| {
        let on = on.clone();
        Segment::new((id, i), *label).selected(i == selected).on_click(cx.listener(move |w, _, _, cx| on(w, i, cx)))
    }))
}

/// A keyboard shortcut: its keys as `Kbd`s in a field, which a click puts in
/// recording (`recording`: focused, waiting for keys).
pub(crate) fn keycap(id: impl Into<ElementId>, key: &str, recording: bool) -> Field { keys_field(id, key, recording, tr("Press keys…")) }

/// `keycap` with its own words while waiting for keys.
pub(crate) fn keys_field(id: impl Into<ElementId>, key: &str, recording: bool, waiting: &'static str) -> Field {
    let muted = |t: &str| div().text_color(crate::design::color::muted_foreground()).child(t.to_string()).into_any_element();
    let body = if key.is_empty() { muted(if recording { waiting } else { tr("Not set") }) } else { crate::design::KbdGroup::new(crate::shortcuts::strokes(key)).into_any_element() };
    Field::new(id).sized(FieldSize::Sm).focused(recording).min_w(px(144.)).justify_center().cursor_control().child(body)
}

/// A small text button (Reset to default …): a ghost button.
pub(crate) fn link_button(id: impl Into<ElementId>, label: &'static str) -> Button {
    Button::ghost(id).label(label)
}

/// A row's button: an outline one at the panel size.
pub(crate) fn button(id: impl Into<ElementId>, label: &'static str) -> Button {
    Button::outline(id).sized(ButtonSize::Sm).label(label)
}

// ---- theme preview

/// Preview scale against the real document. GPUI clips to rectangles (its
/// masks have no radius), so the page rounds its own bottom corners to the
/// group's (`SAMPLE_RADIUS`) instead of being clipped.
const PAGE_S: f32 = 0.9;
/// The settings group's radius (the card's).
const SAMPLE_RADIUS: f32 = crate::design::G.card_r;

/// Look's sample page: a document with most of what a theme styles (headings,
/// long paragraphs with bold and italics, mixed Chinese and Latin text, lists,
/// a task, quote, callout, table, divider, highlighted code), at scale `s`.
fn sample_page(t: &themes::Theme, s: f32) -> Div {
    let st = t.style;
    let sc = |v: f32| px((v * s).max(0.5));
    let text = st.color("page.color").unwrap_or_else(|| st.token("text"));
    // Text size too, by the same ratio as the note (themes::doc_len).
    let dl = |n: f32| themes::doc_len_in(st, n);
    let body = dl(st.num("page.size"));
    // Line height / Paragraph spacing as the note has them (themes::body_line_for)
    let line = themes::body_line_for(body, dl(st.num("page.line")));
    // document font follows into the sample: what the page shows is what the note looks like.
    let (font, mono): (SharedString, SharedString) = (themes::doc_font_in(st, "page.font").into(), themes::doc_font_in(st, "pre.font").into());
    // the sample's own gap is the theme's held to 4–9pt; Paragraph spacing scales it as it scales the note's
    let g0 = st.num("p.gap");
    let gap = if g0 > 0. { sc(g0).clamp(px(4.), px(9.)) * (themes::block_gap_for(g0, body) / g0) } else { sc(themes::block_gap_for(g0, body)) };
    let p = |c: Div| c.text_size(sc(body)).line_height(sc(line));
    let heading = |l: u8, s: &'static str| {
        let h = format!("h{l}");
        div().text_size(sc(dl(st.num(&format!("{h}.size"))))).line_height(sc(dl(st.num(&format!("{h}.line"))))).font_weight(FontWeight(st.num(&format!("{h}.weight"))))
            .text_color(st.color(&format!("{h}.color")).unwrap_or(text)).child(s)
    };
    let link = st.color("a.color").unwrap_or(text);
    let chip = |s: &'static str| div().px(sc(st.num("code.pad")).max(px(2.))).rounded(sc(st.num("code.radius"))).bg(st.color("code.bg").unwrap_or_else(|| st.token("code_chip")))
        .border_1().border_color(st.color("code.border").unwrap_or_else(|| st.token("code_chip_border"))).font_family(mono.clone()).text_color(st.color("code.color").unwrap_or(text)).child(s);
    let para = p(div().flex().flex_wrap().items_center())
        .child(tr("MoonNotes is a "))
        .child(div().font_weight(FontWeight(st.num("strong.weight"))).text_color(st.color("strong.color").unwrap_or(text)).child(tr("moonnotes, local notes app")))
        .child(tr(", "))
        .child(tr("your notes are files. "))
        .child(tr("Type "))
        .child(chip("/"))
        .child(tr(" to insert, "))
        .child(tr("see "))
        // The full stop rides with the link, so it never wraps alone.
        .child(div().flex().child(div().text_color(link).when(st.flag("a.underline"), |d| d.underline()).child(tr("Writing basics"))).child(tr(".")));
    // Long paragraphs wrap as one text (pieces in a flex row would break only
    // between pieces); `strong` and `em` are spans of it.
    let strong_c = st.color("strong.color").unwrap_or(text);
    let prose = |t: &'static str, strong: &'static str, em: &'static str| {
        let mut marks = vec![];
        if let Some(i) = t.find(strong).filter(|_| !strong.is_empty()) { marks.push((i..i + strong.len(), HighlightStyle { font_weight: Some(FontWeight(st.num("strong.weight"))), color: Some(strong_c), ..Default::default() })); }
        if let Some(i) = t.find(em).filter(|_| !em.is_empty()) { marks.push((i..i + em.len(), HighlightStyle { font_style: Some(FontStyle::Italic), ..Default::default() })); }
        marks.sort_by_key(|m| m.0.start);
        p(div()).child(StyledText::new(t).with_highlights(marks))
    };
    let long = prose(tr("A good reading face keeps long text easy on the eyes: even spacing, upright punctuation, strokes that stay clear at small sizes. Body text uses the document font and headings follow; code blocks keep the theme's monospace face. Write for a while and you'll find a quiet page is the best place to think a thing through."),
        tr("document font"), tr("code blocks keep the theme's monospace face"));
    let mixed = prose(tr("Notes are stored as Markdown (.md) and DocxXML files; syncing is left to iCloud, Git or Syncthing. Mixed text keeps its own punctuation — “quotes”, (parentheses), Walden (1854) — and the figures 0123456789 line up."),
        "", tr("Walden (1854)"));
    let indent = sc(st.num("list.indent")).max(px(10.));
    let marker = |m: Div| div().flex_none().w(indent).flex().justify_center().child(m);
    let bullet_c = st.color("bullet.color").unwrap_or(text);
    let bullet = |s: &'static str| div().flex().items_center().child(marker(div().size(sc(6.).max(px(3.))).rounded_full().bg(bullet_c))).child(p(div()).child(s));
    let num_c = st.color("number.color").unwrap_or(text);
    let number = |n: &'static str, s: &'static str| div().flex().items_center().child(marker(p(div()).text_color(num_c).child(n))).child(p(div()).child(s));
    let task_size = st.num("task.size");
    let task = |done: bool, label: SharedString| div().flex().items_center().child(marker(
            div().size(sc(task_size)).rounded(sc(st.num("task.radius"))).flex().items_center().justify_center()
                .when(done, |d| d.bg(st.color("task.checked").unwrap_or_else(|| st.token("primary")))
                    .child(ui::icon("todo-check", (task_size * s * 0.75).round(), st.color("task.check").unwrap_or_else(gpui::white))))
                .when(!done, |d| d.border_1().border_color(st.color("task.border").unwrap_or_else(|| st.token("todo_box"))))))
        .child(p(div()).child(label).when(done, |d| d.text_color(st.color("done.color").unwrap_or_else(|| st.token("todo_done"))).when(st.flag("done.strike"), |d| d.line_through())));
    let quote = div().flex().gap(sc((st.num("quote.indent") - st.num("quote.bar")).max(4.)))
        .child(div().flex_none().w(sc(st.num("quote.bar")).max(px(1.))).rounded(px(1.)).bg(st.color("quote.bar-color").unwrap_or_else(|| st.token("quote_bar"))))
        .child(p(div()).text_color(st.color("quote.color").unwrap_or(text)).when(st.flag("quote.italic"), |d| d.italic()).child(tr("Every guide is written in MoonNotes. Edit them freely.")));
    let callout = div().px(sc(st.num("callout.pad-x"))).py(sc(st.num("callout.pad-y"))).rounded(sc(st.num("callout.radius")))
        .bg(st.named("callout", "light-yellow").unwrap_or_else(|| st.token("code_chip")))
        .when(st.num("callout.border") > 0., |d| d.border(sc(st.num("callout.border")).max(px(1.))).border_color(st.named("border", "yellow").unwrap_or_else(|| st.token("code_chip_border"))))
        .child(p(div().flex().gap(px(6.))).child("💡").child(tr("Try things as you read; it sticks faster.")));
    let line_c = st.color("table.line").unwrap_or_else(|| st.token("table_line"));
    let cell = |s: &'static str, head: bool| div().flex_1().px(px(6.)).py(px(3.)).when(head, |d| d.bg(st.color("th.bg").unwrap_or_else(|| st.token("table_header"))).font_weight(FontWeight::SEMIBOLD)).child(s);
    let row = |a: &'static str, b: &'static str, head: bool, last: bool| div().flex().when(!last, |d| d.border_b_1().border_color(line_c))
        .child(cell(a, head).border_r_1().border_color(line_c)).child(cell(b, head));
    let table = div().w_full().rounded(sc(st.num("table.radius"))).border_1().border_color(line_c).overflow_hidden()
        .text_size(sc(dl(st.num("table.size")))).line_height(sc(dl(st.num("table.line-height"))))
        .child(row(tr("Keys"), tr("Does"), true, false)).child(row(crate::shortcuts::hint("workspace::NewDoc", "⌘ N"), tr("New document"), false, false)).child(row(crate::shortcuts::keys("⌘ J"), tr("Search documents@@all"), false, true));
    let (hr_c, hr_w) = (st.color("hr.color").unwrap_or_else(|| st.token("separator_dots")), (st.num("hr.width") * s).max(0.6));
    // Painted to the column's width: a row of fixed-size dots would set the
    // column's minimum width and squeeze its neighbour.
    let hr_style = st.line("hr.style");
    let hr = canvas(|_, _, _| {}, move |b, _, window, _| {
        let (step, dash) = match hr_style { themes::LineStyle::Solid => return window.paint_quad(fill(Bounds::new(b.origin, size(b.size.width, px(hr_w))), hr_c)), themes::LineStyle::Dashed => (8., 4.), themes::LineStyle::Dotted => (hr_w + 2.5, hr_w) };
        let mut x = 0.;
        while x + dash <= f32::from(b.size.width) {
            window.paint_quad(fill(Bounds::new(point(b.origin.x + px(x), b.origin.y), size(px(dash), px(hr_w))), hr_c).corner_radii(px(if hr_style == themes::LineStyle::Dotted { hr_w / 2. } else { 0. })));
            x += step;
        }
    }).w_full().h(px(hr_w));
    let syn = |k: &str| st.color(&format!("syntax.{k}")).unwrap_or(text);
    let tok = |s: &'static str, c: Hsla| div().text_color(c).child(s);
    let code_line = |n: &'static str, parts: Vec<Div>| div().flex()
        .when(st.flag("pre.numbers"), |d| d.child(div().flex_none().w(px(16.)).mr(px(8.)).text_color(st.color("pre.number-color").unwrap_or_else(|| st.token("code_line_number"))).child(n)))
        .children(parts);
    let code = div().w_full().overflow_hidden().px(px(10.)).py(px(7.)).rounded(sc(st.num("pre.radius"))).bg(st.color("pre.bg").unwrap_or_else(|| st.token("code_bg")))
        .border_1().border_color(st.color("pre.border").unwrap_or_else(|| st.token("code_border")))
        .font_family(mono.clone()).text_size(sc(dl(st.num("pre.size")))).line_height(sc(dl(st.num("pre.line")))).text_color(st.color("pre.color").unwrap_or_else(|| st.token("code_text")))
        .child(code_line("1", vec![tok("# ", syn("comment")), tok(tr("back up your documents"), syn("comment"))]))
        .child(code_line("2", vec![tok("cd ", syn("function")), tok("~/Documents ", text), tok("&& ", syn("keyword")), tok("tar ", syn("function")), tok("-czf ", syn("attr")), tok("\"MoonNotes.tar.gz\" ", syn("string")), tok("\"MoonNotes Notes\"", syn("string"))]))
        .child(code_line("3", vec![tok("echo ", syn("function")), tok("\"done\"", syn("string"))]));
    // One column, like a page: a centred text column (the theme's width, scaled,
    // up to 880 so a wide frame isn't mostly margin) whose bottom fades into
    // the paper. Blocks come in the order the Getting started itself uses.
    let paper = st.color("page.bg").unwrap_or_else(|| st.token("bg_body"));
    // Its own bottom corners too: nothing clips it to the page's radius.
    let fade = div().absolute().left_0().right_0().bottom_0().h(px(56.)).rounded_b(px(SAMPLE_RADIUS)).bg(linear_gradient(180., linear_color_stop(paper.opacity(0.), 0.), linear_color_stop(paper, 1.)));
    // items_start: a column stretched to the frame would shrink its blocks to fit.
    div().relative().size_full().flex().justify_center().items_start().bg(paper).rounded_b(px(SAMPLE_RADIUS)).font_family(font).text_color(text).overflow_hidden()
        // min_w_0: the column follows the frame, not its widest unbreakable line.
        .child(div().w_full().min_w_0().overflow_hidden().max_w((sc(st.num("page.width")) * 1.5).min(px(880.))).px(px(40.)).pt(px(28.)).flex().flex_col().gap(gap)
            .child(div().text_size(sc(dl(st.num("title.size")))).line_height(sc(dl(st.num("title.size")) * 1.25)).font_weight(FontWeight(st.num("title.weight")))
                .font_family(SharedString::from(themes::doc_font_in(st, "title.font"))).text_color(st.color("title.color").unwrap_or(text)).child(tr("Getting started")))
            .child(para)
            .child(long)
            .child(callout)
            .child(heading(1, tr("Five minutes")))
            .child(div().flex().flex_col().child(task(true, tr("Open this guide").into())).child(task(false, crate::shortcuts::keys(tr("Press ⌘ N for a new document")).replace(crate::shortcuts::keys("⌘ N"), crate::shortcuts::hint("workspace::NewDoc", "⌘ N")).into())))
            .child(heading(2, tr("Three ways to write")))
            .child(div().flex().flex_col().child(bullet(tr("Slash menu: type / to insert any block"))).child(bullet(tr("Markdown: # and a space make a heading"))))
            .child(div().flex().flex_col().child(number("1.", tr("Read Writing basics first"))).child(number("2.", tr("Then Content blocks"))))
            .child(quote)
            .child(heading(2, tr("Mixed scripts")))
            .child(mixed)
            .child(heading(3, tr("Shortcuts to know")))
            .child(table)
            .child(div().w_full().py(px(2.)).child(hr))
            .child(code))
        .child(fade)
}

fn badge(t: &themes::Theme) -> Option<&'static str> {
    if t.customized() { Some(tr("Edited")) } else if t.bundled.is_none() { Some(tr("Custom")) } else { None }
}

/// A pop-up button: a select showing the current choice, open while its menu is.
fn popup_button(id: impl Into<ElementId>, label: impl Into<SharedString>, open: bool) -> Field {
    Field::select(id).sized(FieldSize::Sm).max_w(px(220.)).open(open).child(div().min_w_0().truncate().child(ui::ui_text(label.into())))
}

/// A phone's picker, as iOS presents one: a sheet up from the bottom edge
/// over a scrim, its title centred and Done at the right; tapping the scrim
/// or Done closes it. `tall` sheets reach near the top (a long, searched
/// list), the rest are as tall as their rows.
pub(crate) fn phone_sheet(id: &'static str, title: SharedString, tall: bool, body: AnyElement, close: impl Fn(&mut Workspace, &mut Window, &mut Context<Workspace>) + Clone + 'static, window: &Window, cx: &mut Context<Workspace>) -> AnyElement {
    let vp = window.viewport_size();
    let insets = window.insets();
    let (top, bottom, ime) = (f32::from(insets.safe_area.top), f32::from(insets.safe_area.bottom), f32::from(insets.ime.bottom));
    let (vw, vh) = (f32::from(vp.width), f32::from(vp.height));
    let r = crate::design::R + 6.;
    let done = close.clone();
    // As iOS keeps a sheet: a tall one rests at half the screen or all of it, its grabber
    // drags it between the two, and pulled down a sheet goes away (`phone.rs`).
    let f = crate::phone::sheet_frame(id, ime > 0., window);
    let half = if tall { ((vh - top - 12.) * 0.42).round() } else { 0. };
    let rest = if tall && !f.full { half } else { 0. };
    let height = vh - top - 12. - rest;
    if f.gone { let gone = close.clone(); cx.defer_in(window, move |w, window, cx| gone(w, window, cx)); }
    let grab = { let ws = cx.entity(); canvas(|b, window, _| window.insert_hitbox(b, HitboxBehavior::Normal), move |_, hitbox, window, _| {
        window.on_mouse_event(move |ev: &ScrollEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture || (ev.touch_phase == TouchPhase::Started && !hitbox.is_hovered(window)) { return }
            if crate::phone::sheet_pan(id, ev, tall, half, height) { cx.stop_propagation(); ws.update(cx, |_, cx| cx.notify()); }
        });
    }).absolute().inset_0() };
    // To the window's bottom edge, behind the keyboard too: its round top
    // corners show the sheet, not the scrim.
    let panel = div().id(SharedString::from(format!("{id}-sheet"))).absolute().left_0().right_0().bottom(px(-f.pull.max(0.)))
        .when(tall, |d| d.top(px(top + 12. + rest + f.pull))).max_h(px(vh - top - 12.))
        .pb(px(if ime > 0. { ime } else { bottom })).flex().flex_col()
        .bg(crate::design::color::popover()).rounded_t(px(r)).shadow(crate::design::shadow::dialog()).occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(div().flex_none().h(px(56.)).relative().flex().items_center().justify_center()
            .child(grab)
            .child(div().absolute().top(px(6.)).left(px(vw / 2. - 18.)).w(px(36.)).h(px(5.)).rounded_full().bg(crate::design::color::border()))
            .child(div().max_w(px(vw - 160.)).truncate().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).text_color(crate::design::color::foreground()).child(title))
            .child(div().absolute().right(px(8.)).top_0().h_full().flex().items_center()
                .child(Button::ghost(SharedString::from(format!("{id}-done"))).label(tr("Done"))
                    .on_click(cx.listener(move |w, _, window, cx| { crate::phone::sheet_closed(id); done(w, window, cx) })))))
        .child(div().when(tall, |d| d.flex_1()).min_h_0().flex().flex_col().child(body));
    // The scrim clears as the sheet leaves.
    let dim = (1. - f.pull.max(0.) / 360.).clamp(0., 1.);
    deferred(anchored().position(point(px(0.), px(0.))).child(
        div().id(id).relative().w(px(vw)).h(px(vh))
            .child(div().id(SharedString::from(format!("{id}-scrim"))).absolute().inset_0().bg(crate::design::color::overlay()).opacity(dim).occlude()
                .on_mouse_down(MouseButton::Left, cx.listener(move |w, _, window, cx| { cx.stop_propagation(); crate::phone::sheet_closed(id); close(w, window, cx) })))
            .child(panel))).with_priority(2).into_any_element()
}

/// A short list of rows in a phone's sheet, scrolling when it runs long.
pub(crate) fn sheet_rows(id: &'static str, rows: Vec<AnyElement>) -> AnyElement {
    // Rows keep their height: a short sheet scrolls rather than squeezing them.
    div().id(id).min_h_0().overflow_y_scroll().px(px(8.)).pb(px(8.)).flex().flex_col().children(rows.into_iter().map(|r| div().flex_none().child(r))).into_any_element()
}

/// The row a dropdown on General / document library belongs to, as its phone sheet's title.
fn pref_title(id: &str) -> &'static str {
    match id {
        "browser" => tr("Open links"),
        "quick-new" => tr("Quick new"),
        "search-engine" => tr("Web search"),
        "quick-note-folder" => tr("Quick notes go to"),
        _ => "",
    }
}

fn phone(window: &Window) -> bool { theme::compact(f32::from(window.viewport_size().width)) }

fn apply_theme(w: &mut Workspace, id: String, cx: &mut Context<Workspace>) {
    let feishu = themes::themes().iter().find(|t| t.id == id).is_some_and(|t| t.style.feishu);
    w.theme_menu = None;
    w.set_pref(move |p| { p.theme = id; p.feishu = feishu; }, cx)
}

impl Workspace {
    /// A compact theme list; applying a choice updates the page preview below.
    pub(crate) fn render_theme_menu(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let focused = self.theme_menu.as_ref()?;
        if self.view != View::Settings || self.settings_page != Page::Appearance { return None }
        let current = prefs().theme_id();
        let list = themes::themes();
        let rows: Vec<AnyElement> = list.iter().map(|t| {
            let g = SharedString::from(format!("theme-opt-{}", t.id));
            let (id, hover_id) = (t.id.clone(), t.id.clone());
            MenuItem::new(g).label(t.name().to_string()).selected(&t.id == focused)
                .children(badge(t).map(|b| crate::design::Badge::secondary(label(b))))
                .checked(t.id == current)
                .on_hover(cx.listener(move |w, hovered: &bool, _, cx| if *hovered && w.theme_menu.as_ref() != Some(&hover_id) { w.theme_menu = Some(hover_id.clone()); cx.notify(); }))
                .on_click(cx.listener(move |w, _, _, cx| apply_theme(w, id.clone(), cx)))
                .into_any_element()
        }).collect();
        drop(list);
        if phone(window) { return Some(phone_sheet("theme-menu", tr("Document theme").into(), false, sheet_rows("theme-menu-list", rows), |w, _, cx| { w.theme_menu = None; cx.notify(); }, window, cx)) }
        let b = self.theme_anchor.get()?;
        let anchor = self.theme_anchor.clone();
        let menu = Popover::new("theme-menu")
            .on_mouse_down_out(cx.listener(move |w, ev: &MouseDownEvent, _, cx| {
                // A press on the button itself: its click closes the menu.
                if anchor.get().is_some_and(|b| b.contains(&ev.position)) { return }
                w.theme_menu = None;
                cx.notify();
            }))
            .child({ let h = crate::design::scroll::handle("theme-menu-list"); crate::design::scroll::make_room(div().id("theme-menu-list").w(px(220.)).max_h(px(302.)).overflow_y_scroll().track_scroll(&h).py(px(menu::PAD)).flex().flex_col(), "theme-menu-list", menu::PAD).children(rows).child(crate::design::scroll::bar("theme-menu-list", &h, crate::design::geo().menu_r)) });
        Some(deferred({ let (pos, corner) = crate::design::hang(b, crate::design::Align::End, None); anchored().anchor(corner).position(pos) }.snap_to_window_with_margin(crate::design::menu::margin()).child(menu)).with_priority(2).into_any_element())
    }

    /// A choice as a dropdown button, like Interface language's: the picked label, a menu of the rest.
    pub(crate) fn select<L: Into<SharedString>>(&self, id: &'static str, labels: Vec<L>, selected: usize, on: impl Fn(&mut Workspace, usize, &mut Context<Workspace>) + 'static, cx: &mut Context<Self>) -> Field {
        let labels: Vec<SharedString> = labels.into_iter().map(Into::into).collect();
        let open = self.pref_menu.as_ref().is_some_and(|m| m.id == id);
        let anchors = self.pref_anchors.clone();
        let on: std::rc::Rc<dyn Fn(&mut Workspace, usize, &mut Context<Workspace>)> = std::rc::Rc::new(on);
        popup_button(id, labels.get(selected).cloned().unwrap_or_default(), open)
            .child(canvas(move |b, _, _| { anchors.borrow_mut().insert(id.into(), b); }, |_, _, _, _| {}).absolute().inset_0())
            .relative()
            .on_click(cx.listener(move |w, _, _, cx| {
                w.lang_menu = None;
                w.pref_menu = (!open).then(|| PrefMenu { id: id.into(), labels: labels.clone(), actions: None, selected, focused: selected, on: on.clone() });
                cx.notify();
            }))
    }

    pub(crate) fn render_pref_menu(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let m = self.pref_menu.as_ref()?;
        if self.view != View::Settings || !matches!(self.settings_page, Page::General | Page::Editing | Page::Sync) { return None }
        let rows = m.labels.iter().enumerate().map(|(i, label)| {
            let g = SharedString::from(format!("{}-opt-{i}", m.id));
            let item = MenuItem::new(g).label(self::label(label)).selected(i == m.focused);
            match m.actions { Some(danger) => item.destructive(danger == Some(i)), None => item.checked(i == m.selected) }
                .on_hover(cx.listener(move |w, hovered: &bool, _, cx| if *hovered && let Some(m) = &mut w.pref_menu && m.focused != i { m.focused = i; cx.notify(); }))
                .on_click(cx.listener(move |w, _, _, cx| w.pick_pref(i, cx)))
        }).collect::<Vec<_>>();
        if phone(window) {
            let rows = rows.into_iter().map(|r| r.into_any_element()).collect();
            // a folder's ⋯ is titled with the folder's name
            let title: SharedString = match m.id.strip_prefix("folder-more-") {
                Some(key) => self.store.top_folders().into_iter().find(|f| f.0 == key).map(|f| f.1.into()).unwrap_or_else(|| tr("More").into()),
                None => pref_title(&m.id).into(),
            };
            return Some(phone_sheet("pref-menu", title, false, sheet_rows("pref-menu-list", rows), |w, _, cx| { w.pref_menu = None; cx.notify(); }, window, cx))
        }
        let b = *self.pref_anchors.borrow().get(&m.id)?;
        let anchors = self.pref_anchors.clone();
        let id = m.id.clone();
        let menu = Popover::new("pref-menu").menu().w(px(crate::design::menu_w::SM))
            .modal(crate::docmenu::on_ws(cx, |w, cx| { w.pref_menu = None; cx.notify(); }))
            .on_mouse_down_out(cx.listener(move |w, ev: &MouseDownEvent, _, cx| {
                if anchors.borrow().get(&id).is_some_and(|b| b.contains(&ev.position)) { return }
                w.pref_menu = None;
                cx.notify();
            }))
            .children(rows);
        { let (pos, corner) = crate::design::hang(b, crate::design::Align::End, None); Some(deferred(anchored().anchor(corner).position(pos).snap_to_window_with_margin(crate::design::menu::margin()).child(menu.fit(crate::design::room(pos, corner)))).with_priority(2).into_any_element()) }
    }

    fn pick_pref(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(m) = self.pref_menu.take() else { return };
        (m.on)(self, i, cx);
        cx.notify();
    }

    /// Look › document font / Interface font: open (or close) the font list, its search
    /// field focused.
    pub(crate) fn toggle_font_menu(&mut self, target: FontTarget, window: &mut Window, cx: &mut Context<Self>) {
        if self.font_menu.is_some() {
            self.close_font_menu(cx);
            window.focus(&self.focus, cx);
            return;
        }
        crate::font_classes::scan(cx);
        // downloaded fonts this run hasn't loaded: their samples need them
        if target == FontTarget::Doc {
            for e in crate::font_downloads::listed() {
                if crate::font_downloads::on_disk(&e.id) && crate::font_downloads::fonts(&e.id).is_none() { crate::font_downloads::want(&e.id, crate::font_downloads::Mode::Cache); }
            }
        }
        let field = cx.new(|cx| {
            let mut f = TextField::new(tr("Search fonts"), cx);
            f.placeholder_color = Theme::text_disabled();
            f
        });
        // Typing re-filters the list; the keys walk it (the field stops the
        // window's own key handling, so the events come from here).
        let sub = cx.subscribe_in(&field, window, |w, _, ev: &TextFieldEvent, window, cx| {
            match ev {
                TextFieldEvent::Changed => if let Some(m) = &mut w.font_menu { m.focused = None; m.scroll.scroll_to_item(0, ScrollStrategy::Top); },
                TextFieldEvent::Down | TextFieldEvent::Up => w.move_font_focus(*ev == TextFieldEvent::Down, cx),
                TextFieldEvent::Submit => w.pick_focused_font(window, cx),
                TextFieldEvent::Cancel => { w.close_font_menu(cx); window.focus(&w.focus, cx); }
                _ => {}
            }
            cx.notify();
        });
        let focus = field.focus_handle(cx);
        // Open on the family in use.
        let scroll = UniformListScrollHandle::new();
        let current = target.current();
        if let Some(i) = font_choices("", target, false, cx).iter().position(|c| matches!(c, Choice::Font { family, flat: false, .. } if family.eq_ignore_ascii_case(&current))) { scroll.scroll_to_item(i, ScrollStrategy::Center); }
        self.font_menu = Some(FontMenu { field, target, focused: None, others: false, previewing: None, preview_task: None, scroll, _sub: sub });
        // A phone's sheet keeps the keyboard down until the search box is tapped.
        if phone(window) { window.blur(cx) } else { window.focus(&focus, cx) }
        cx.notify();
    }

    /// Closes the font list without picking: a font shown for the moment
    /// gives way to the saved one again.
    pub(crate) fn close_font_menu(&mut self, cx: &mut Context<Self>) {
        let Some(m) = self.font_menu.take() else { return };
        if m.previewing.is_some() { self.show_font(m.target, None, cx); }
        cx.notify();
    }

    /// The page in `family` for now (None: the saved choice again), without
    /// saving it.
    fn show_font(&mut self, target: FontTarget, family: Option<&str>, cx: &mut Context<Self>) {
        let saved = target.current();
        let family = family.unwrap_or(&saved);
        crate::fonts::probe(family, cx);
        target.show(family);
        refresh_all(self, cx);
    }

    /// The pointer or the arrows on a row: the page takes that font after a
    /// short pause (walking the list doesn't relayout the note at every row);
    /// a download not here yet isn't previewed.
    fn preview_font(&mut self, key: String, row: usize, cx: &mut Context<Self>) {
        let Some(m) = &mut self.font_menu else { return };
        if m.focused == Some(row) && m.preview_task.is_some() { return }
        m.focused = Some(row);
        let target = m.target;
        m.preview_task = Some(cx.spawn(async move |w, cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(140)).await;
            let _ = w.update(cx, |w, cx| {
                let Some(family) = key_family(&key, cx) else { return };
                let Some(m) = &mut w.font_menu else { return };
                if m.previewing.as_deref() == Some(family.as_str()) { return }
                m.previewing = Some(family.clone());
                w.show_font(target, Some(&family), cx);
            });
        }));
        cx.notify();
    }

    /// The font list under its button: a search field, then the rows
    /// (`font_choices`), each font drawing a sample in its own face.
    pub(crate) fn render_font_menu(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.font_menu.as_ref()?;
        if self.view != View::Settings || self.settings_page != Page::Appearance { return None }
        let target = menu.target;
        // A phone's sheet: the list fills what the title and search leave.
        let phone = phone(window);
        let list_h = if phone {
            let insets = window.insets();
            let (top, bottom, ime) = (f32::from(insets.safe_area.top), f32::from(insets.safe_area.bottom), f32::from(insets.ime.bottom));
            f32::from(window.viewport_size().height) - top - 12. - ime - 56. - (crate::design::geo().field_sm_h + 2. * menu::PAD) - menu::PAD - if ime > 0. { 0. } else { bottom }
        } else { 420. };
        let current = target.current();
        let choices = std::rc::Rc::new(font_choices(&menu.field.read(cx).query(), target, menu.others, cx));
        let n = choices.len();
        let focused = menu.focused;
        let list = if n == 0 {
            div().px(px(10.)).py(px(6.)).text_size(px(theme::ui_font_small())).line_height(px(theme::ui_font_small() + 5.))
                .text_color(Theme::text_caption()).child(tr("No matching font")).into_any_element()
        } else {
            // the rows keep the menu's 4 from the side: while the list scrolls, the shared scrollbar's lane beside them
            crate::design::scroll::make_room(uniform_list("font-list", n, cx.processor(move |_, range: std::ops::Range<usize>, _, cx| {
                range.map(|i| {
                    let g = SharedString::from(format!("font-{}-{i}", target.key()));
                    match &choices[i] {
                        // a virtual list's rows are all one height
                        Choice::Header(label) => MenuLabel::new(label.clone()).h(px(menu::ROW_H)).into_any_element(),
                        Choice::Others(count, open) => {
                            let open = *open;
                            div().w_full().flex().flex_col().child(MenuItem::new(g.clone()).icon(if open { "chevron-down" } else { "chevron-right" })
                                .child(div().flex_1().text_color(crate::design::color::muted_foreground()).child(crate::localized_format!("Other scripts and symbols ({})", count)))
                                .on_click(cx.listener(move |w, _, _, cx| { if let Some(m) = &mut w.font_menu { m.others = !open; m.focused = None; } cx.notify(); }))).into_any_element()
                        }
                        Choice::Reset => {
                            let picked = current.is_empty();
                            // A virtual list's rows don't stretch on their own.
                            div().w_full().flex().flex_col().child(MenuItem::new(g.clone()).selected(focused == Some(i)).label(target.reset_label()).checked(picked)
                                .on_hover(cx.listener(move |w, hovered: &bool, _, cx| if *hovered && !crate::design::touch() { w.preview_font(String::new(), i, cx) }))
                                .on_click(cx.listener(move |w, _, window, cx| w.pick_font(String::new(), target, window, cx)))).into_any_element()
                        }
                        c @ Choice::Font { family, dl, flat } => font_row(family, *dl, *flat, g, focused == Some(i), &current, (c.key().unwrap_or_default(), i, target), cx).into_any_element(),
                    }
                }).collect()
            }))
            .track_scroll(&menu.scroll)
            .h(px(if phone { list_h.max(menu::ROW_H) } else { (n as f32 * menu::ROW_H).min(420.) })), "font-list", menu::PAD)
            .into_any_element()
        };
        let search = div().p(px(menu::PAD))
            .child(Field::new("font-search").sized(FieldSize::Sm)
                .child(crate::design::icon("search", 14., crate::design::color::muted_foreground()))
                .child(div().flex_1().min_w_0().child(menu.field.clone())));
        if phone {
            let title = match target { FontTarget::Doc => tr("Document font"), FontTarget::Code => tr("Code font"), FontTarget::Ui => tr("Interface font") };
            let body = div().flex().flex_col().child(search).child(div().px(px(menu::PAD)).pb(px(menu::PAD)).child(list)).into_any_element();
            return Some(phone_sheet("font-menu", title.into(), true, body, |w, window, cx| { w.close_font_menu(cx); window.focus(&w.focus, cx); }, window, cx))
        }
        let b = *self.font_anchors.borrow().get(target.key())?;
        let bar_handle = menu.scroll.0.borrow().base_handle.clone();
        let anchors = self.font_anchors.clone();
        let key = target.key();
        let popup = Popover::new("font-menu").flex()
            .on_mouse_down_out(cx.listener(move |w, ev: &MouseDownEvent, window, cx| {
                // A press on the button itself: its click closes the list.
                if anchors.borrow().get(key).is_some_and(|b| b.contains(&ev.position)) { return }
                w.close_font_menu(cx);
                window.focus(&w.focus, cx);
            }))
            .child(div().w(px(460.)).flex().flex_col()
                .child(search)
                .child(div().relative().pb(px(menu::PAD)).child(list)
                    // its bottom end clear of the popover's corner, which is the menu's padding below it
                    .when(n > 0, |d| d.child(crate::design::scroll::bar_corners("font-list", &bar_handle, 0., (crate::design::geo().menu_r - menu::PAD).max(0.))))));
        Some(deferred({ let (pos, corner) = crate::design::hang(b, crate::design::Align::End, None); anchored().anchor(corner).position(pos) }.snap_to_window_with_margin(crate::design::menu::margin()).child(popup)).with_priority(2).into_any_element())
    }

    /// A row picked (its key): saved, and kept in Recently used.
    fn pick_font(&mut self, family: String, target: FontTarget, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = family.strip_prefix(DOWNLOAD) { return self.pick_download(id, window, cx) }
        let previewed = self.font_menu.take().is_some_and(|m| m.previewing.is_some());
        window.focus(&self.focus, cx);
        let recent = family.clone();
        self.set_pref(move |p| {
            let list = match target { FontTarget::Doc => &mut p.recent_doc_fonts, FontTarget::Code => &mut p.recent_code_fonts, FontTarget::Ui => &mut p.recent_ui_fonts };
            if !recent.is_empty() {
                list.retain(|f| !f.eq_ignore_ascii_case(&recent));
                list.insert(0, recent.clone());
                list.truncate(5);
            }
            match target {
                FontTarget::Doc => p.doc_family = family,
                FontTarget::Code => p.code_family = family,
                FontTarget::Ui => p.ui_family = family,
            }
        }, cx);
        // a preview of another family than the one saved now
        if previewed { self.show_font(target, None, cx); }
    }

    /// A row's star: in or out of Favorites (both lists share it).
    fn toggle_favorite(&mut self, family: &str, cx: &mut Context<Self>) {
        let family = family.to_string();
        self.set_pref(move |p| {
            if p.font_favorites.iter().any(|f| f.eq_ignore_ascii_case(&family)) { p.font_favorites.retain(|f| !f.eq_ignore_ascii_case(&family)); }
            else { p.font_favorites.insert(0, family); }
        }, cx);
    }

    /// ↑ / ↓ in the font list: from the row in focus (first press: the
    /// family in use) to the next row that is a choice; the page previews it.
    fn move_font_focus(&mut self, down: bool, cx: &mut Context<Self>) {
        let Some(menu) = &self.font_menu else { return };
        let choices = font_choices(&menu.field.read(cx).query(), menu.target, menu.others, cx);
        let rows: Vec<(usize, String)> = choices.iter().enumerate().filter_map(|(i, c)| c.key().map(|k| (i, k))).collect();
        if rows.is_empty() { return }
        let current = menu.target.current();
        let at = match menu.focused {
            Some(r) => rows.iter().position(|(i, _)| *i == r),
            None => rows.iter().position(|(i, k)| !k.is_empty() && k.eq_ignore_ascii_case(&current) && matches!(choices[*i], Choice::Font { flat: false, .. })),
        };
        let next = match (at, down) {
            (None, true) => 0,
            (None, false) => rows.len() - 1,
            (Some(i), true) => (i + 1).min(rows.len() - 1),
            (Some(i), false) => i.saturating_sub(1),
        };
        let (row, key) = rows[next].clone();
        if let Some(m) = &mut self.font_menu { m.scroll.scroll_to_item(row, ScrollStrategy::Nearest); }
        self.preview_font(key, row, cx);
    }

    /// ↩ in the font list: the row in focus, else the first choice.
    fn pick_focused_font(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = self.font_menu.as_ref().and_then(|m| {
            let choices = font_choices(&m.field.read(cx).query(), m.target, m.others, cx);
            let key = match m.focused { Some(r) => choices.get(r).and_then(Choice::key), None => choices.iter().find_map(Choice::key) };
            key.map(|k| (k, m.target))
        });
        if let Some((key, target)) = picked { self.pick_font(key, target, window, cx); }
    }

    /// A download row picked: a font this run has (or the system's own copy)
    /// becomes the document font at once; else it is read from the cache or
    /// downloaded, the list staying open on its progress, and becomes the
    /// document font when it arrives (`font_changed`).
    fn pick_download(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        use crate::font_downloads as fd;
        let Some(e) = fd::entry(id) else { return };
        if fd::fonts(id).is_some() && fd::register(id, cx.text_system()) || crate::fonts::installed(&e.family, cx) && !fd::registered(id) {
            crate::fonts::added(&e.family);
            let family = e.family.clone();
            return self.pick_font(family, FontTarget::Doc, window, cx);
        }
        *PENDING_DOC.lock().unwrap() = Some(id.to_string());
        fd::want(id, if fd::on_disk(id) { fd::Mode::Cache } else { fd::Mode::Now });
        cx.notify();
    }

    /// The trash button of a downloaded font: its files go; the document
    /// font goes back to Theme default if it was this one. Xiaolai stays loaded
    /// for the boards open now and is fetched again when a board next needs it.
    fn delete_download(&mut self, id: &str, cx: &mut Context<Self>) {
        use crate::font_downloads as fd;
        let Some(e) = fd::entry(id) else { return };
        if let Err(err) = fd::delete(id) {
            return self.show_toast_kind(ui::ToastKind::Error, &format!("{}: {err}", tr("Deleting failed")), cx);
        }
        if prefs().doc_family.eq_ignore_ascii_case(&e.family) { self.set_pref(|p| p.doc_family.clear(), cx); }
        let t = if id == fd::XIAOLAI { crate::design::Toast::new(ui::ToastKind::Success, tr("Deleted")).description(tr("Boards download the handwriting font again when they need it")) }
            else { crate::design::Toast::new(ui::ToastKind::Success, crate::localized_format!("Deleted {}", e.name())) };
        self.show_toast_with(t, cx);
    }

    /// Keys while a General dropdown is open; true when used.
    pub(crate) fn pref_menu_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Some(m) = &mut self.pref_menu else { return false };
        match key {
            "escape" => self.pref_menu = None,
            "up" => m.focused = m.focused.saturating_sub(1),
            "down" => m.focused = (m.focused + 1).min(m.labels.len().saturating_sub(1)),
            "enter" | "space" => { let i = m.focused; self.pick_pref(i, cx); return true }
            _ => return false,
        }
        cx.notify();
        true
    }

    /// Interface language's dropdown, each language in its own name.
    pub(crate) fn render_lang_menu(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let focused = self.lang_menu?;
        if self.view != View::Settings || self.settings_page != Page::General { return None }
        let current = prefs().lang();
        let rows = Lang::ALL.map(|l| {
            let g = SharedString::from(format!("lang-opt-{}", l.code()));
            MenuItem::new(g).label(l.name()).selected(l == focused).checked(l == current)
                .on_hover(cx.listener(move |w, hovered: &bool, _, cx| if *hovered && w.lang_menu != Some(l) { w.lang_menu = Some(l); cx.notify(); }))
                .on_click(cx.listener(move |w, _, _, cx| w.pick_lang(l, cx)))
        });
        if phone(window) {
            let rows = rows.into_iter().map(|r| r.into_any_element()).collect();
            return Some(phone_sheet("lang-menu", tr("Interface language").into(), false, sheet_rows("lang-menu-list", rows), |w, _, cx| { w.lang_menu = None; cx.notify(); }, window, cx))
        }
        let b = self.lang_anchor.get()?;
        let anchor = self.lang_anchor.clone();
        let menu = Popover::new("lang-menu").menu().w(px(crate::design::menu_w::SM))
            .modal(crate::docmenu::on_ws(cx, |w, cx| { w.lang_menu = None; cx.notify(); }))
            .on_mouse_down_out(cx.listener(move |w, ev: &MouseDownEvent, _, cx| {
                if anchor.get().is_some_and(|b| b.contains(&ev.position)) { return }
                w.lang_menu = None;
                cx.notify();
            }))
            .children(rows);
        { let (pos, corner) = crate::design::hang(b, crate::design::Align::End, None); Some(deferred(anchored().anchor(corner).position(pos).snap_to_window_with_margin(crate::design::menu::margin()).child(menu.fit(crate::design::room(pos, corner)))).with_priority(2).into_any_element()) }
    }

    /// Keys while the language dropdown is open; true when used.
    pub(crate) fn lang_menu_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let at = self.lang_menu.map_or(0, |l| l as usize);
        match key {
            "escape" => self.lang_menu = None,
            "up" => self.lang_menu = Some(Lang::ALL[at.saturating_sub(1)]),
            "down" => self.lang_menu = Some(Lang::ALL[(at + 1).min(Lang::ALL.len() - 1)]),
            "enter" | "space" => { self.pick_lang(Lang::ALL[at], cx); return true }
            _ => return false,
        }
        cx.notify();
        true
    }

    /// Keys while the theme dropdown is open; true when used.
    pub(crate) fn theme_menu_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let ids: Vec<String> = themes::themes().iter().map(|t| t.id.clone()).collect();
        let at = self.theme_menu.as_ref().and_then(|p| ids.iter().position(|id| id == p)).unwrap_or(0);
        match key {
            "escape" => self.theme_menu = None,
            "up" => self.theme_menu = Some(ids[at.saturating_sub(1)].clone()),
            "down" => self.theme_menu = Some(ids[(at + 1).min(ids.len().saturating_sub(1))].clone()),
            "enter" | "space" => { apply_theme(self, ids[at].clone(), cx); return true }
            _ => return false,
        }
        cx.notify();
        true
    }
}

impl Workspace {
    /// Change preferences and refresh what depends on them.
    /// Text size's stepper moved to `pref`: the note and the sample redraw at once; the preferences and
    /// the folder's look are written when the steps stop for half a second, not at every step.
    pub(crate) fn set_doc_size_soon(&mut self, pref: String, cx: &mut Context<Self>) {
        let mut p = prefs();
        p.doc_size = pref.clone();
        apply(p);
        refresh_all(self, cx);
        cx.notify();
        let turn = DOC_SIZE_GEN.with(|g| { g.set(g.get() + 1); g.get() });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(500)).await;
            let _ = this.update(cx, |w, cx| if DOC_SIZE_GEN.with(|g| g.get()) == turn { w.set_pref(|p| p.doc_size = pref, cx) });
        }).detach();
    }

    /// Settings › language: on the web the language's strings come first (`l10n::load`), so the window
    /// switches once, straight to it, rather than to English meanwhile; the menu closes at once.
    fn pick_lang(&mut self, l: Lang, cx: &mut Context<Self>) {
        self.lang_menu = None;
        if crate::l10n::ready(l) { return self.set_pref(|p| p.set_lang(l), cx) }
        cx.notify();
        cx.spawn(async move |w, cx| { if crate::l10n::load(l).await { let _ = w.update(cx, |w, cx| w.set_pref(|p| p.set_lang(l), cx)); } }).detach();
    }

    pub(crate) fn set_pref(&mut self, f: impl FnOnce(&mut Preferences), cx: &mut Context<Self>) {
        let old = prefs();
        let mut p = old.clone();
        f(&mut p);
        if let Err(e) = save(&p) {
            self.show_toast_kind(ui::ToastKind::Error, &format!("{}: {e}", tr("Saving settings failed")), cx);
            return;
        }
        whole_app(&old, &p, cx);
        if p.doc_family != old.doc_family { crate::fonts::probe(&p.doc_family, cx); }
        if p.ui_family != old.ui_family { crate::fonts::probe(&p.ui_family, cx); }
        if p.code_family != old.code_family { crate::fonts::probe(&p.code_family, cx); }
        if (p.vim, p.vim_ime) != (old.vim, old.vim_ime) && let Some(ed) = &self.editor { ed.update(cx, |e, cx| e.vim_pref_changed(cx)); }
        let spelling_changed = (p.spell_check, p.grammar_check, &p.spell_lang) != (old.spell_check, old.grammar_check, &old.spell_lang);
        if spelling_changed { crate::spelling::bump(); }
        if p.theme_id() != old.theme_id() || p.lang() != old.lang() || p.doc_family != old.doc_family || p.doc_size != old.doc_size || p.line_height != old.line_height || p.para_gap != old.para_gap || p.title_size != old.title_size || p.page_width != old.page_width || p.code_family != old.code_family || p.ui_family != old.ui_family || spelling_changed || sync_dark(cx) {
            refresh_all(self, cx);
        }
        cx.notify();
    }

    pub(crate) fn reload_themes(&mut self, cx: &mut Context<Self>) {
        themes::load(&prefs().theme_id(), themes::all_loaded(), || cx.text_system().all_font_names());
        refresh_all(self, cx);
    }

    /// Open the theme's stylesheet in the user's editor; a built-in theme is
    /// first copied in full into the themes folder (the copy replaces it).
    fn edit_theme(&mut self, id: &str, cx: &mut Context<Self>) {
        match themes::editable_file(id) {
            Ok(p) => {
                self.reload_themes(cx);
                open_in_editor(&p, cx);
            }
            Err(e) => self.show_toast_kind(ui::ToastKind::Error, &e.to_string(), cx),
        }
    }

    fn duplicate_theme(&mut self, id: &str, cx: &mut Context<Self>) {
        match themes::duplicate(id) {
            Ok((new_id, p)) => {
                themes::load(&new_id, themes::all_loaded(), || cx.text_system().all_font_names());
                let feishu = themes::themes().iter().find(|t| t.id == new_id).is_some_and(|t| t.style.feishu);
                self.set_pref(move |pr| { pr.theme = new_id; pr.feishu = feishu; }, cx);
                open_in_editor(&p, cx);
            }
            Err(e) => self.show_toast_kind(ui::ToastKind::Error, &e.to_string(), cx),
        }
    }

    fn remove_theme(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Err(e) = themes::remove(id) { return self.show_toast_kind(ui::ToastKind::Error, &e.to_string(), cx) }
        self.reload_themes(cx);
        // A deleted theme of the user's own: back to Craft.
        if !themes::themes().iter().any(|t| t.id == id) { self.set_pref(|p| { p.theme = "craft".into(); p.feishu = false; }, cx); }
    }

    pub(crate) fn open_settings(&mut self, page: Page, cx: &mut Context<Self>) {
        self.cancel_shortcut_recording(cx);
        // Coming into Settings opens a phone's on its list (`show_view`); a page asked for opens on that page.
        let switching = self.view != View::Settings || self.settings_page != page;
        if self.view != View::Settings { self.show_view(View::Settings, cx); }
        self.settings_page = page;
        self.settings_index = false;
        // Sync opens on its home, not on the page it was left on
        if page == Page::Sync { crate::cloud::Cloud::set_view(cx, |v| v.sub = None); crate::cloud::Cloud::check_joins(cx); }
        if page == Page::Changelog && switching { crate::releases::reset_page(); }
        self.theme_menu = None;
        self.lang_menu = None;
        self.pref_menu = None;
        self.settings_scroll.set_offset(point(px(0.), px(0.)));
        self.shortcut_error = None;
        cx.notify();
    }

    pub(crate) fn render_settings_sidebar(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        crate::devtools::rows_begin(window);
        let current = (self.view == View::Settings).then_some(self.settings_page);
        let in_trash = self.view == View::Trash;
        let nav_row = |page: Option<Page>, cx: &mut Context<Self>| {
            let on = if page.is_some() { page == current } else { in_trash };
            let (title, icon) = page.map_or((tr("Trash"), "bin"), |p| (p.title(), p.icon()));
            // one tab stop for the pages, ↑ ↓ moving through them (Radix's vertical Tabs, `focus::Roving`)
            crate::design::focus::focusable(div().id(SharedString::from(format!("settings-nav-{page:?}"))).h(px(sb::ROW_H)).flex().items_center().pl(px(6.)).pr(px(4.)).rounded(px(sb::ROW_R))
                .relative().children(crate::devtools::row_probe(title))
                .text_size(px(theme::ui_font())).line_height(px(theme::ui_font() + 7.)).cursor_default()
                .when(on, |d| d.bg(Theme::sidebar_selected()).text_color(Theme::text()))
                .when(!on, |d| d.text_color(Theme::sidebar_text()).hover(|s| s.bg(Theme::sidebar_hover())))
                .child(div().size(px(20.)).flex_none().flex().items_center().justify_center().mr(px(9.)).child(ui::icon(icon, sb::ROW_ICON, Theme::icon())))
                .child(title), sb::ROW_R).picked(on)
                .on_click(cx.listener(move |w, _, _, cx| match page { Some(p) => w.open_settings(p, cx), None => w.show_view(View::Trash, cx) }))
        };
        div().w(px(self.sidebar_w(window))).h_full().flex_none().flex().flex_col().text_color(Theme::text()).font_family(theme::ui_family())
            // The document sidebar's header, Back where Add a folder is: the toggle doesn't move.
            .child(self.sidebar_header(Some(crate::ui::header_icon("settings-back", "arrow-left").relative().child(self.folder_page.track("settings-back")).tip(tr("Back"), Some("Esc"))
                .on_click(cx.listener(|w, _, _, cx| w.close_settings(cx)))), cx))
            // The document sidebar's rhythm: Settings sits where the first folder's heading does, a
            // row right under the bar, and the rows follow `ROW_GAP` apart.
            .child(div().px(px(sb::SB_X)).flex().flex_col().gap(px(sb::ROW_GAP))
                .child(div().h(px(sb::ROW_H)).flex().items_center().pl(px(4.))
                    .child(div().px(px(4.)).text_size(px(theme::ui_font())).line_height(px(theme::ui_font() + 7.)).font_weight(FontWeight::SEMIBOLD).text_color(Theme::sidebar_section()).child(tr("Settings"))))
                .child(crate::design::focus::Roving::new("settings-nav", div().flex().flex_col().gap(px(sb::ROW_GAP)).children(NAV.iter().filter(|p| !(cfg!(mobile) && **p == Some(Page::Agents))).map(|p| nav_row(*p, cx)).collect::<Vec<_>>())).picks()))
            .into_any_element()
    }

    /// With the sidebar hidden: Show sidebar where the document page's waits by the traffic lights,
    /// alone, as there.
    pub(crate) fn header_navigation(&self, cx: &mut Context<Self>) -> AnyElement {
        // A phone's Trash opened from Settings's list: Back to it, as Settings's own pages have.
        if crate::design::touch() && self.view == View::Trash && self.trash_from_settings {
            return div().flex().items_center().ml(px(sb::TOUCH_BUTTON_X - theme::traffic_lights_w()))
                .child(Button::ghost("trash-back").icon("arrow-left").no_drag().tip(tr("Back"), None)
                    .on_click(cx.listener(|w, _, _, cx| w.close_settings(cx))))
                .into_any_element();
        }
        let open = self.sidebar_open;
        // Touch: the button's glyph on the drawer's icon column, as on the document's bar.
        div().flex().items_center().ml(px(if crate::design::touch() { sb::TOUCH_BUTTON_X - theme::traffic_lights_w() } else { 4. })).gap(px(crate::app::HEADER_ACTIONS_GAP))
            .child(if crate::design::touch() { Button::ghost("settings-collapse").icon(sb::toggle_glyph(open)).no_drag() } else { crate::ui::sidebar_opener("settings-collapse") }
                .tip(if open { tr("Hide sidebar") } else { tr("Show sidebar") }, Some(crate::shortcuts::hint("workspace::ToggleSidebar", "⌘ + ⌥ + B")))
                .on_click(cx.listener(|w, _, _, cx| { let open = !w.sidebar_open; w.set_sidebar(open, cx); })))
            // no Back beside it: it sits where the document sidebar's Add a folder does, and that hides
            // with the sidebar too, so the toggle stays the only thing by the traffic lights (Esc goes back)
            .into_any_element()
    }

    /// Back to where Settings was opened from: the document, a folder's page or
    /// the default page (that one too when what it was is gone).
    pub(crate) fn close_settings(&mut self, cx: &mut Context<Self>) {
        // One of Sync's own pages (Esc, a phone's Back): back to its home first.
        if self.view == View::Settings && self.settings_page == Page::Sync && crate::cloud::Cloud::view(cx).sub.is_some() {
            crate::cloud::Cloud::set_view(cx, |v| v.sub = None);
            self.pref_menu = None;
            return cx.notify();
        }
        // Trash opened from a phone's Settings list: back to that list.
        if self.view == View::Trash && self.trash_from_settings { self.trash_from_settings = false; self.settings_index = true; return self.show_view(View::Settings, cx) }
        // A phone's page: back to Settings's list first.
        if self.view == View::Settings && !self.settings_index && self.settings_phone.get() {
            self.cancel_shortcut_recording(cx);
            self.theme_menu = None; self.lang_menu = None; self.pref_menu = None; self.close_font_menu(cx);
            self.settings_index = true;
            self.settings_scroll.set_offset(point(px(0.), px(0.)));
            cx.notify();
            return
        }
        let back = match self.settings_from {
            View::Doc if self.editor.is_some() && self.current.is_some() => View::Doc,
            View::Folder if self.folder_current.is_some() => View::Folder,
            _ => View::Default,
        };
        // back to an open Board: the keys are its again (its tool letters waited for a click on it)
        if back == View::Doc && let Some(b) = self.editor.as_ref().and_then(|e| e.read(cx).board_view()) { b.update(cx, |b, cx| { b.refocus = true; cx.notify() }); }
        self.show_view(back, cx);
    }

    /// A phone's Settings, as iOS's Settings opens: the sections as a grouped
    /// list, each pushing its page (the page's Back comes back here). Shortcuts
    /// needs a keyboard a phone hasn't, so it isn't listed.
    fn render_settings_index(&self, cx: &mut Context<Self>) -> AnyElement {
        let item = |page: Option<Page>, cx: &mut Context<Self>| {
            let (title, glyph) = page.map_or((tr("Trash"), "bin"), |p| (p.title(), p.icon()));
            div().id(SharedString::from(format!("settings-index-{page:?}"))).h(px(48.)).px(px(16.)).flex().items_center().gap(px(12.)).cursor_pointer()
                .active(|s| s.bg(crate::design::color::accent()))
                .child(crate::design::icon(glyph, 22., crate::design::color::foreground()))
                .child(div().flex_1().min_w_0().text_size(px(17.)).child(title))
                .child(crate::design::icon("chevron-right", 18., crate::design::color::muted_foreground()))
                .on_click(cx.listener(move |w, _, _, cx| match page { Some(p) => w.open_settings(p, cx), None => { w.show_view(View::Trash, cx); w.trash_from_settings = true; } }))
                .into_any_element()
        };
        let card = |rows: Vec<AnyElement>| {
            let n = rows.len();
            div().w_full().flex().flex_col().rounded(px(crate::design::R)).overflow_hidden().bg(crate::design::color::muted())
                .children(rows.into_iter().enumerate().flat_map(move |(i, r)| {
                    let sep = (i + 1 < n).then(|| div().ml(px(50.)).h(px(0.5)).bg(crate::design::color::border()).into_any_element());
                    std::iter::once(r).chain(sep)
                }))
        };
        let mut main = vec![item(Some(Page::General), cx), item(Some(Page::Appearance), cx), item(Some(Page::Editing), cx)];
        // iOS: the account (space, sign out) has its page here too, besides the sidebar's account row.
        // A phone's browser: Sync is where it signs in (src/sidebar.rs), and Network & Privacy is the web's too.
        if crate::cloud::sync_first() || crate::cloud::web_client() { main.push(item(Some(Page::Sync), cx)); }
        if crate::cloud::web_client() { main.push(item(Some(Page::Privacy), cx)); }
        let more = vec![item(None, cx), item(Some(Page::Changelog), cx), item(Some(Page::About), cx)];
        div().flex_1().min_w_0().h_full().flex().flex_col().bg(Theme::bg_body()).text_color(Theme::text()).font_family(theme::ui_family())
            .child(div().h(px(crate::app::HEADER_H)).flex_none().flex().items_center().title_bar()
                .when(self.tabs.corner.get(), |d| d.pl(px(theme::traffic_lights_w())).child(self.header_navigation(cx))))
            .child(div().id("settings-index").flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.settings_scroll)
                .child(div().w_full().px(px(16.)).pb(px(64.)).flex().flex_col().gap(px(24.))
                    .child(div().px(px(4.)).text_size(px(28.)).line_height(px(34.)).font_weight(FontWeight::BOLD).child(tr("Settings")))
                    .child(card(main))
                    .child(card(more))))
            .into_any_element()
    }

    pub(crate) fn render_settings(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let phone = phone(window);
        self.settings_phone.set(phone);
        NARROW.set(phone);
        if phone && self.settings_index { return self.render_settings_index(cx) }
        let page = self.settings_page;
        let sync_sub = if page == Page::Sync { crate::cloud::Cloud::view(cx).sub } else { None };
        let body = match page {
            Page::General => self.general_page(cx),
            Page::Appearance => self.appearance_page(cx),
            Page::Editing => self.editing_page(cx),
            Page::Privacy => self.privacy_page(cx),
            Page::Shortcuts => self.shortcut_settings(cx),
            Page::Sync => self.sync_page(cx),
            Page::Agents => crate::agent_connect::page(cx),
            Page::Changelog => self.changelog_page(cx),
            Page::About => self.about_page(cx),
        };
        // A phone's bar takes the page's title over as it scrolls under it, with a hairline below, as
        // its folder pages' bar does (#624: the title was cut in half under the bar instead).
        let title = sync_sub.map_or(page.title(), |s| s.title());
        let shown = if phone { ((-f32::from(self.settings_scroll.offset().y) - 18.) / 10.).clamp(0., 1.) } else { 0. };
        div().flex_1().min_w_0().h_full().flex().flex_col().bg(Theme::bg_body()).text_color(Theme::text()).font_family(theme::ui_family())
            // The bar only drags the window; the page title heads the centred column.
            .child(div().relative().h(px(crate::app::HEADER_H)).flex_none().flex().items_center().title_bar()
                .when(phone, |d| d
                    .child(div().absolute().top_0().bottom_0().left(px(96.)).right(px(96.)).flex().items_center().justify_center().opacity(shown)
                        .child(div().truncate().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).text_color(Theme::text()).child(crate::ui::ui_text(title))))
                    .child(div().absolute().left_0().right_0().bottom_0().h(px(0.5)).bg(crate::ui::list_line()).opacity(shown)))
                // A phone's page goes back to Settings's list, as iOS pushes one (the drawer holds the documents' sidebar).
                .when(phone, |d| d.pl(px(crate::sidebar::TOUCH_BUTTON_X)).child(crate::ui::header_icon("settings-back", "arrow-left").tip(tr("Back"), None)
                    .on_click(cx.listener(|w, _, _, cx| w.close_settings(cx)))))
                .when(!phone && self.tabs.corner.get(), |d| d.pl(px(theme::traffic_lights_w())).child(self.header_navigation(cx))))
            .child(div().id("settings-content").flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.settings_scroll)
                .when(phone, |d| d.on_scroll(cx.listener(|_, _: &ScrollEvent, _, cx| cx.notify())))
                .child(crate::design::scroll::bar_corners("settings-content", &self.settings_scroll, 0., crate::design::scroll::WINDOW_R))
                .child(div().w_full().flex().flex_col().items_center().px(px(if phone { 16. } else { 32. })).pb(px(64.))
                    .child(div().w_full().max_w(px(COLUMN_W)).flex().flex_col().gap(px(28.))
                        .child(div().flex().items_center().gap(px(16.))
                            // one of Sync's own pages: Back to its home, then its title (a phone's header ← does that
                            // already, `close_settings`: one arrow, not two)
                            .child(div().flex_1().min_w_0().flex().items_center().gap(px(4.))
                                .when_some(sync_sub.filter(|_| !phone), |d, _| d.child(div().ml(px(-6.)).child(crate::design::Button::ghost("sync-back").icon("arrow-left").tip(tr("Back"), Some("Esc"))
                                    .relative().child(self.folder_page.track("sync-back"))
                                    .on_click(cx.listener(|w, _, window, cx| w.cloud_act(crate::cloud::ui::Act::Go(None), window, cx))))))
                                .child(div().flex_1().min_w_0().px(px(if sync_sub.is_some() && !phone { 0. } else { 4. })).text_size(px(22.)).line_height(px(28.)).font_weight(FontWeight::SEMIBOLD).child(title)))
                            .when(page == Page::Shortcuts, |d| d.child(self.shortcut_actions(cx))))
                        .child(body))))
            .into_any_element()
    }

    fn general_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = prefs();
        // Open link: which browser a clicked link (and Search the web) opens in. The
        // list is what this Mac has, so the row is only there when there is a
        // choice to make.
        let browsers = browsers();
        let links = if browsers.is_empty() {
            vec![]
        } else {
            let sel = browsers.iter().position(|b| *b == p.browser).map_or(0, |i| i + 1);
            let labels: Vec<&'static str> = std::iter::once(tr("Default")).chain(browsers.iter().copied()).collect();
            vec![row(tr("Open links"), desc(tr("Which browser a link opens in; “Web search” uses it too.")), {
                self.select("browser", labels, sel, |w, i, cx| {
                    let app = crate::settings::browser_at(i);
                    w.set_pref(|p| p.browser = app.clone(), cx)
                }, cx)
            }).into_any_element()]
        };
        let g = crate::design::geo();
        div().w_full().flex().flex_col().gap(px(g.section_gap))
            // who you are here, signed in or not: comments and the version history go by it
            .child(group("group-profile", Some(tr("Profile")), self.profile_rows(cx)))
            // On the web a visit always opens on its folder's page and has no files opened alone.
            .child(group("group-general", Some(tr("Basics")), [
                Some(row(tr("Interface language"), None, {
                    let anchor = self.lang_anchor.clone();
                    let current = p.lang();
                    popup_button("lang-picker", current.name(), self.lang_menu.is_some())
                        .child(canvas(move |b, _, _| anchor.set(Some(b)), |_, _, _, _| {}).absolute().inset_0())
                        .relative()
                        .on_click(cx.listener(move |w, _, _, cx| { w.pref_menu = None; w.lang_menu = if w.lang_menu.is_some() { None } else { Some(current) }; cx.notify(); }))
                }).into_any_element()),
                (!cfg!(target_family = "wasm")).then(|| row(tr("On launch"), desc(tr("The document read last, or the documents folder.")),
                    segmented("pref-start", &[tr("Last document"), tr("Documents folder")], p.start_folder as usize,
                        |w, i, cx| w.set_pref(|p| p.start_folder = i == 1, cx), cx)).into_any_element()),
                Some(row(tr("Clicking a folder's name unfolds it"), desc(tr("Off, the name only opens the folder's page; its arrow unfolds and folds it.")),
                    switch("pref-folder-name-unfolds", p.folder_name_unfolds).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.folder_name_unfolds = !p.folder_name_unfolds, cx)))).into_any_element()),
                // macOS keeps running after the last window closes anyway
                crate::tray::SUPPORTED.then(|| row(tr("Keep running in the system tray when windows close"), desc(tr("Sync and update checks go on; quit from the tray menu or with Ctrl+Q.")),
                    switch("pref-tray", p.close_to_tray).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.close_to_tray = !p.close_to_tray, cx)))).into_any_element()),
                (!cfg!(target_family = "wasm") && crate::autostart::supported()).then(|| row(tr("Open MoonNotes at login"),
                    desc(if cfg!(target_os = "macos") { tr("It runs in the background after you log in, with no window open.") }
                        else { tr("It runs in the system tray after you log in, with no window open.") }),
                    switch("pref-autostart", crate::autostart::enabled()).on_click(cx.listener(|w, _, _, cx| {
                        if let Err(e) = crate::autostart::set(!crate::autostart::enabled()) {
                            w.show_toast_kind(crate::ui::ToastKind::Error, &crate::localized_format!("Couldn't change opening at login: {}", e), cx);
                        }
                        #[cfg(not(target_family = "wasm"))]
                        crate::foolmoon_sheet::changed();
                        cx.notify();
                    }))).into_any_element()),
            ].into_iter().flatten().collect()))
            .child(group("group-links", Some(tr("Links and search")), links.into_iter().chain([
                // Search the web opens the selection in the browser; which site is the
                // user's habit, so it is a preference rather than a constant.
                row(tr("Web search"), desc(tr("Which site “Web search” opens the selected text in.")), {
                    let sel = match p.search_engine.as_str() { "baidu" => 1, "bing" => 2, "duckduckgo" => 3, _ => 0 };
                    self.select("search-engine", vec!["Google", tr("Baidu"), "Bing", "DuckDuckGo"], sel,
                        |w, i, cx| w.set_pref(|p| p.search_engine = ["", "baidu", "bing", "duckduckgo"][i].into(), cx), cx)
                }).into_any_element(),
            ]).collect()))
            .into_any_element()
    }

    /// Network & Privacy: everything that may go over the network on its own (split off General, 2026-12-04).
    fn privacy_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = prefs();
        div().w_full().flex().flex_col().gap(px(crate::design::geo().section_gap))
            .child(group("group-privacy", None, [
                Some(row(tr("Download web images"), desc(tr("When off the app stays offline; web images show a placeholder you can click to load.")),
                    switch("pref-remote", p.remote_images).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.remote_images = !p.remote_images, cx)))).into_any_element()),
                // the web is always the latest build
                (!cfg!(target_family = "wasm") && crate::update::has_feed()).then(|| row(tr("Check for updates automatically"), desc(tr("Reads a version file and sends nothing about you; you decide when to download and install.")),
                    switch("pref-update", p.auto_update).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.auto_update = !p.auto_update, cx)))).into_any_element()),
                crate::usage::server().then(|| row(tr("Anonymous usage statistics"), desc(tr("MoonNotes and the moonnotes command line tool send anonymous usage counts once a day, such as how often the app was opened and each command ran. Only counts: no personal information, documents or file names.")),
                    switch("pref-usage-stats", p.usage_stats()).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.usage_stats = Some(!p.usage_stats()), cx)))).into_any_element()),
                // the web reports nothing (crash.rs)
                (!cfg!(target_family = "wasm") && crate::crash::server()).then(|| row(tr("Send crash reports"), desc(tr("After MoonNotes quits on an error, it sends a report the next time it opens: only where it went wrong and the version, never your documents.")),
                    switch("pref-crash-reports", p.crash_reports).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.crash_reports = !p.crash_reports, cx)))).into_any_element()),
            ].into_iter().flatten().collect()))
            // Proxy: every request MoonNotes makes on its own goes through it (moved here from Sync, 2026-12-08)
            .when(!cfg!(target_family = "wasm") && !cfg!(target_os = "ios"), |d| d.child(self.proxy_group(cx)))
            .into_any_element()
    }

    /// Edit: how typing behaves, what ⌘N makes, quick notes and the snapshots kept (split off General,
    /// 2026-12-04).
    fn editing_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = prefs();
        let new_key = crate::shortcuts::hint("workspace::NewDoc", "⌘N");
        let vim_key = crate::shortcuts::hint("workspace::ToggleVim", "⌘ + Shift + J");
        let g = crate::design::geo();
        // A phone has no keys for Vim or ⌘N, and no quick-note window: its page is the typing itself.
        let ios = cfg!(mobile);
        let cjk = if ios { tr("While typing, adds a space between Chinese characters and Latin letters or digits, except in code, links and formulas.") }
            else { tr("While typing, adds a space between Chinese characters and Latin letters or digits, except in code, links and formulas. For existing text use Edit › Add Spaces Between Chinese and English.") };
        div().w_full().flex().flex_col().gap(px(g.section_gap))
            .child(group("group-editing", None, vec![
                row(tr("Backspace returns to title"), desc(tr("Backspace at the start of the body moves to the title, joining the first paragraph to it. When off the caret stays in the body.")),
                    switch("pref-backspace-title", p.backspace_to_title).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.backspace_to_title = !p.backspace_to_title, cx)))).into_any_element(),
                row(tr("Space between Chinese and English"), desc(cjk),
                    switch("pref-cjk-spacing", p.cjk_spacing).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.cjk_spacing = !p.cjk_spacing, cx)))).into_any_element(),
                // 2026-12-12, from X feedback: the typing options Obsidian, Typora and Bear offer.
                row(tr("Markdown shortcuts"), desc(tr("Typing #, -, >, ``` and a space makes a heading, list, quote or code block; **bold**, `code` and the like take their style.")),
                    switch("pref-md-shortcuts", p.md_shortcuts).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.md_shortcuts = !p.md_shortcuts, cx)))).into_any_element(),
                row(tr("Auto-pair brackets and quotes"), desc(tr("Typing an opening bracket or quote adds the closing one; with text selected, it wraps the text.")),
                    switch("pref-auto-pair", p.auto_pair).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.auto_pair = !p.auto_pair, cx)))).into_any_element(),
                row(tr("Smart punctuation"), desc(tr("Straight quotes become curly ones, -- an em dash —, ... an ellipsis …; code stays as typed.")),
                    switch("pref-smart-punct", p.smart_punct).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.smart_punct = !p.smart_punct, cx)))).into_any_element(),
                row(tr("Work out sums"), desc(tr("Typing = after a sum adds its answer, as in 3.14*2.5+144^0.5=. Takes + - * /, powers (a root is ^0.5 or √) and brackets; not in code.")),
                    switch("pref-calc", p.calc).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.calc = !p.calc, cx)))).into_any_element(),
            ].into_iter().chain((!ios).then(|| {
                // The "/" and "+" menus as a list or every block at once in columns (2026-12-11, from X feedback).
                row(tr("Insert menu style"), desc(tr("How the blocks you can insert show after “/” or the “+” beside a block: a list, or tiled in columns by kind, all at once. Typing to filter still gives one list.")),
                    segmented("pref-insert-menu", &[tr("List"), tr("Tiles")], usize::from(p.insert_menu == "tiles"),
                        |w, i, cx| w.set_pref(|p| p.insert_menu = ["", "tiles"][i].into(), cx), cx)).into_any_element()
            })).chain((!ios).then(|| {
                row(tr("Vim mode"), Some(tr("Use Vim keys in the document: Normal, Insert and Visual modes; Esc returns to Normal. ⌘⇧J turns it on and off.").replace("⌘⇧J", vim_key).into()),
                    switch("pref-vim", p.vim).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.vim = !p.vim, cx)))).into_any_element()
            })).chain((p.vim && !ios && !cfg!(target_os = "linux")).then(|| {
                row(tr("Switch input method automatically"), desc(tr("Switches to English input outside Insert mode and back when you insert.")),
                    switch("pref-vim-ime", p.vim_ime).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.vim_ime = !p.vim_ime, cx)))).into_any_element()
            })).collect()))
            .when(!ios, |d| d.child(group("group-new", Some(tr("New")), vec![
                // The key as bound (Ctrl+N off macOS, or the user's own), in every language's text.
                row(tr("Quick new (⌘N)").replace("⌘N", new_key), Some(tr("What ⌘N creates; “Last used” repeats the type you last picked from the New menu.").replace("⌘N", new_key).into()), {
                    let sel = match p.new_default.as_str() { "doc" => 1, "markdown" => 2, _ => 0 };
                    self.select("quick-new", vec![tr("Last used"), tr("Document"), "Markdown"], sel,
                        |w, i, cx| w.set_pref(|p| p.new_default = ["", "doc", "markdown"][i].into(), cx), cx)
                }).into_any_element(),
            ]))
            // the web has no note windows and no global shortcut
            .when(!cfg!(target_family = "wasm"), |d| d.child(group("group-quick-notes", Some(tr("Quick notes")), self.quick_notes(cx)))))
            .child(group("group-code", Some(tr("Code blocks")), vec![
                // @zhijunio on X, 2026-12-12.
                row(tr("Wrap code blocks"), desc(tr("New and pasted code blocks show long lines wrapped, as do those in Markdown files. Each block can still change it from its menu.")),
                    switch("pref-code-wrap", p.code_wrap).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.code_wrap = !p.code_wrap, cx)))).into_any_element(),
                row(tr("Code indent"), desc(tr("What Tab puts in a code block.")),
                    segmented("pref-code-indent", &[tr("4 spaces"), tr("2 spaces"), tr("Tab")], match p.code_indent.as_str() { "2" => 1, "tab" => 2, _ => 0 },
                        |w, i, cx| w.set_pref(|p| p.code_indent = ["", "2", "tab"][i].into(), cx), cx)).into_any_element(),
            ]))
            .child(group("group-paste", Some(tr("Paste")), vec![
                row(tr("Pasting from other apps"), desc(tr("Content copied from web pages and other apps keeps its headings, lists, bold and so on, or comes in as text only. Copies from MoonNotes and pictures paste as they are.")),
                    segmented("pref-paste-plain", &[tr("Keep formatting"), tr("Text only")], usize::from(p.paste_plain),
                        |w, i, cx| w.set_pref(|p| p.paste_plain = i == 1, cx), cx)).into_any_element(),
            ]))
            .when(crate::printing::SUPPORTED, |d| d.child(group("group-print", Some(tr("Printing and PDF")), vec![
                row(tr("Page numbers"), desc(tr("Printed pages and exported PDFs have their number at the bottom centre.")),
                    switch("pref-page-numbers", p.page_numbers).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.page_numbers = !p.page_numbers, cx)))).into_any_element(),
            ])))
            .child(group("group-focus", Some(tr("Focused writing")), vec![
                row(tr("Smooth caret"), desc(tr("The caret slides to where it goes instead of jumping there. Not while the system is set to reduce motion.")),
                    switch("pref-smooth-caret", p.smooth_caret).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.smooth_caret = !p.smooth_caret, cx)))).into_any_element(),
                row(tr("Typewriter mode"), desc(tr("The line you’re typing stays in the middle of the page.")),
                    switch("pref-typewriter", p.typewriter).on_click(cx.listener(|w, _, _, cx| w.set_typewriter(!typewriter(), false, cx)))).into_any_element(),
                row(tr("Paragraph focus"), desc(tr("The paragraph you’re writing stays clear; the rest fade.")),
                    switch("pref-paragraph-focus", p.paragraph_focus).on_click(cx.listener(|w, _, _, cx| w.set_paragraph_focus(!paragraph_focus(), false, cx)))).into_any_element(),
            ]))
            .child(group("group-images", Some(tr("Pictures")), vec![
                row(tr("Width of new pictures"), desc(tr("How wide a dropped, pasted or picked picture comes in. You can still drag its edges later; drag a picture to the left or right of another to put them side by side.")), {
                    // the toolbar's steps (#639, #640); "fit" and "half" are 100% and 50% as they were
                    let sel = match p.image_width.as_str() { "25" => 1, "half" | "50" => 2, "75" => 3, "fit" | "100" => 4, _ => 0 };
                    self.select("image-width", vec![tr("Original size"), tr("25% of the page"), tr("50% of the page"), tr("75% of the page"), tr("100% of the page")], sel,
                        |w, i, cx| w.set_pref(|p| p.image_width = ["", "25", "half", "75", "fit"][i].into(), cx), cx)
                }).into_any_element(),
                row(tr("Alignment of new pictures"), desc(tr("Where a dropped, pasted or picked picture sits. You can still change it from the picture's toolbar.")),
                    segmented("pref-image-align", &[tr("Center"), tr("Left")], usize::from(p.image_align == "left"),
                        |w, i, cx| w.set_pref(|p| p.image_align = if i == 1 { "left".into() } else { String::new() }, cx), cx)).into_any_element(),
            ]))
            .child(group("group-comments", Some(tr("Comments")), vec![
                row(tr("Comments pane"), desc(tr("When needed: documents don’t open the pane on their own; the Comments button in the top bar opens it. Rest the pointer on commented text for a quick look.")),
                    segmented("pref-comment-pane", &[tr("Always"), tr("When needed")], usize::from(p.comment_pane == "demand"),
                        |w, i, cx| w.set_pref(|p| p.comment_pane = if i == 1 { "demand".into() } else { String::new() }, cx), cx)).into_any_element(),
            ]))
            .child(group("group-history", Some(tr("Version history")), self.history_rows(cx)))
            .child(self.spelling_group(cx))
            .into_any_element()
    }

    /// Look's two font rows (Interface font, document font): the family in use and a list of
    /// every family the system has. `about` describes the row; a family that
    /// was uninstalled since it was picked says so instead.
    fn font_row(&self, target: FontTarget, title: &'static str, about: &'static str, cx: &mut Context<Self>) -> Div {
        let family = target.current();
        let description = if family.is_empty() || crate::fonts::installed(&family, cx) {
            desc(about)
        } else if let Some(e) = crate::font_downloads::by_family(&family) {
            Some(if crate::font_downloads::pending(&e.id) { tr("Loading that font…").into() }
                else { tr("That font isn't downloaded (or was deleted); the default face stands in. Open the list to download it again.").into() })
        } else {
            Some(tr("That font isn't installed; the default face stands in for now.").into())
        };
        row(title, description, {
            let anchors = self.font_anchors.clone();
            let key = target.key();
            let label: SharedString = if family.is_empty() { target.reset_label().into() }
                else { crate::font_downloads::by_family(&family).map_or_else(|| family.clone(), |e| e.name().to_string()).into() };
            let open = self.font_menu.as_ref().is_some_and(|m| m.target == target);
            popup_button(format!("{}-font-picker", target.key()), label, open)
                .child(canvas(move |b, _, _| { anchors.borrow_mut().insert(key, b); }, |_, _, _, _| {}).absolute().inset_0())
                .children(crate::devtools::anchor_probe(format!("{}-font-picker", target.key())))
                .relative()
                .on_click(cx.listener(move |w, _, window, cx| w.toggle_font_menu(target, window, cx)))
        })
    }

    fn appearance_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let current = prefs().theme_id();
        let list = themes::themes();
        let sel = list.iter().find(|t| t.id == current).or_else(|| list.first());
        let (sel_id, sel_name, sel_path, customized, own, warnings) = match sel {
            Some(t) => (t.id.clone(), t.name().to_string(), t.path.clone(), t.customized(), t.bundled.is_none(), t.warnings.clone()),
            None => ("craft".into(), "Craft".into(), None, false, false, vec![]),
        };
        drop(list);
        let errors = themes::errors();
        let where_: SharedString = match &sel_path {
            // Inside the library: the short path (the full one wraps on narrow windows).
            Some(p) => p.strip_prefix(crate::store::Store::active_dir()).unwrap_or(p).display().to_string().into(),
            None => tr("Built in").into(),
        };
        let (edit_id, dup_id, rm_id, open_id) = (sel_id.clone(), sel_id.clone(), sel_id.clone(), sel_id);
        let anchor = self.theme_anchor.clone();
        let picker = popup_button("theme-picker", sel_name, self.theme_menu.is_some())
            .child(canvas(move |b, _, _| anchor.set(Some(b)), |_, _, _, _| {}).absolute().inset_0())
            .relative()
            .on_click(cx.listener(move |w, _, _, cx| {
                if w.theme_menu.is_none() && !themes::all_loaded() {
                    themes::load(&prefs().theme_id(), true, || cx.text_system().all_font_names());
                }
                w.theme_menu = if w.theme_menu.is_some() { None } else { Some(open_id.clone()) };
                cx.notify();
            }));
        // One group, top to bottom: the choice, how it looks, its stylesheet.
        // The preview is a page of the theme on a quiet band, like a sheet on a desk.
        // The page itself, the group's last row: no frame around it.
        let shown = { let list = themes::themes(); list.iter().find(|t| t.id == current).or_else(|| list.first()).map(|t| sample_page(t, PAGE_S)) };
        let sample = div().w_full().h(px(640.)).children(shown);
        let follow_fm = prefs().follow_foolmoon;
        div().w_full().flex().flex_col().gap(px(crate::design::geo().section_gap))
            .child(div().w_full().flex().flex_col().gap(px(crate::design::geo().section_gap))
                .child(group("group-appearance", None, [
                    Some(row(tr("Follow FoolMoon appearance"), Some(tr("Live-follows the color and material picked in FoolMoon Launcher.").into()),
                        switch("pref-follow-foolmoon", follow_fm).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.follow_foolmoon = !p.follow_foolmoon, cx)))).into_any_element()),
                    (!follow_fm).then(|| row(tr("Appearance"), None, {
                        let at = match prefs().appearance.as_str() { "light" => 1, "dark" => 2, _ => 0 };
                        segmented("appearance", &[tr("System"), tr("Light"), tr("Dark")], at,
                            |w, i, cx| w.set_pref(|p| p.appearance = ["", "light", "dark"][i].into(), cx), cx)
                    }).into_any_element()),
                    Some(row(tr("Animation"), Some(tr("Low: switching is instant, only dragging animates. High: showing the sidebar, folding, selection and hover animate too.").into()),
                        segmented("motion", &[tr("Low"), tr("High")], usize::from(prefs().motion == "high"),
                            |w, i, cx| w.set_pref(|p| p.motion = ["", "high"][i].into(), cx), cx)).into_any_element()),
                    // Emoji style: Fluent Emoji's pictures, the same on every desktop, or the system's
                    crate::emoji_style::available().then(|| row(tr("Emoji style"), Some(tr("Fluent: the most used emoji look the same on macOS, Windows and Linux; the rest stay the system's.").into()),
                        segmented("emoji-style", &["Fluent", tr("System")], usize::from(prefs().emoji_style == "system"),
                            |w, i, cx| { w.set_pref(|p| p.emoji_style = ["", "system"][i].into(), cx); crate::emoji_style::apply(cx); cx.refresh_windows(); }, cx)).into_any_element()),
                    // Window background: the sidebar sits on the desktop material by
                    // default; a busy wallpaper behind it can be distracting. (A browser has none; iOS neither.)
                    (!cfg!(target_family = "wasm") && !cfg!(mobile)).then(|| row(tr("Window background"), Some(tr("By default the sidebar shows the desktop through a frosted surface. Turn this on for an opaque window.").into()),
                        switch("pref-opaque", prefs().opaque_window).on_click(cx.listener(|w, _, window, cx| {
                            w.set_pref(|p| p.opaque_window = !p.opaque_window, cx);
                            window.refresh();
                        }))).into_any_element()),
                ].into_iter().flatten().collect()))
                // Interface, then document: each font before its size, and the document theme last, right above
                // the sample it shapes (the user's order, 2026-11-25)
                .child(group("group-interface", Some(tr("Interface")), vec![
                    // Interface font: the chrome — sidebar, menus, this page.
                    self.font_row(FontTarget::Ui, tr("Interface font"),
                        tr("The sidebar, menus and settings use it; the note has its own below."), cx).into_any_element(),
                    // Interface size: the sidebar and this page together, so the pairs
                    // (label, description) stay in proportion.
                    row(tr("Interface size"), None, {
                        let sel = match prefs().ui_font.as_str() { "small" => 0, "large" => 2, _ => 1 };
                        segmented("ui-font", &[tr("Small"), tr("Default@@standard"), tr("Large")], sel,
                            |w, i, cx| w.set_pref(|p| p.ui_font = ["small", "", "large"][i].into(), cx), cx)
                    }).into_any_element(),
                ]))
                .child(group("group-document", Some(tr("Document")), vec![
                    // document font: every family the system has, for the note's
                    // body text and headings (code keeps the theme's).
                    self.font_row(FontTarget::Doc, tr("Document font"),
                        tr("Body text and headings use it; code has its own below."), cx).into_any_element(),
                    // Code font (#495): inline code and code blocks; the theme's monospace face until one is picked.
                    self.font_row(FontTarget::Code, tr("Code font"),
                        tr("Inline code and code blocks use it; a monospace face suits best."), cx).into_any_element(),
                    // Text size: the note's text, headings and code together (themes::doc_len).
                    // Presets and Custom: a custom size (12–28pt) steps by 1 under the presets; a size that
                    // is a preset's lights that preset unless Custom was picked this time.
                    row(tr("Text size"), None, {
                        let body = themes::active().num("page.size");
                        let pref = prefs().doc_size.clone();
                        let pt = themes::doc_size_pt(&pref, body);
                        let preset = themes::DOC_PRESETS.iter().position(|n| themes::doc_size_pt(n, body) == pt);
                        let custom = DOC_CUSTOM.with(|c| c.get()) || preset.is_none();
                        let sel = if custom { 4 } else { preset.unwrap_or(1) };
                        let step = move |d: f32| move |w: &mut Workspace, _: &ClickEvent, _: &mut Window, cx: &mut Context<Workspace>| {
                            let next = (pt + d).clamp(themes::DOC_MIN, themes::DOC_MAX);
                            if next != pt { w.set_doc_size_soon(format!("{next}"), cx) }
                        };
                        // five choices are wider than a phone: there they wrap to a second line rather than run off the card
                        div().flex_none().max_w_full().flex().flex_col().when(cfg!(mobile), |d| d.items_start()).when(!cfg!(mobile), |d| d.items_end()).gap(px(10.))
                            .child(segmented("doc-size", &[tr("Small"), tr("Default@@standard"), tr("Large"), tr("Extra large"), tr("Custom")], sel,
                                move |w, i, cx| {
                                    DOC_CUSTOM.with(|c| c.set(i == 4));
                                    // Custom starts at the size in force; a preset brings its own
                                    w.set_pref(|p| p.doc_size = if i == 4 { format!("{pt}") } else { themes::DOC_PRESETS[i].into() }, cx)
                                }, cx).when(cfg!(mobile), |s| s.max_w_full().flex_wrap().h_auto()))
                            .when(custom, |d| d.child(div().flex_none().flex().items_center().gap(px(12.))
                                .child(button("doc-size-minus", "−").on_click(cx.listener(step(-1.))))
                                .child(div().w(px(56.)).flex().items_center().justify_center().text_size(px(theme::ui_font())).text_color(Theme::text()).child(format!("{pt} pt")))
                                .child(button("doc-size-plus", "+").on_click(cx.listener(step(1.))))))
                    }).into_any_element(),
                    // Line height / Paragraph spacing (#591): presets and Custom like Text size, every note alike; the sample
                    // page above follows as it changes. Standard is the document theme's own.
                    row(tr("Line height"), desc(tr("Space between lines of body text, in every note.")), {
                        let st = themes::active();
                        let pref = prefs().line_height.clone();
                        let theme_f = st.num("page.line") / st.num("page.size").max(1.);
                        let f = themes::line_factor(&pref).unwrap_or((theme_f * 10.).round() / 10.);
                        let preset = themes::LINE_PRESETS.iter().position(|n| *n == pref.trim());
                        let custom = LINE_CUSTOM.with(|c| c.get()) || preset.is_none();
                        let sel = if custom { 3 } else { preset.unwrap_or(1) };
                        let step = move |d: f32| move |w: &mut Workspace, _: &ClickEvent, _: &mut Window, cx: &mut Context<Workspace>| {
                            let next = ((f + d) * 10.).round() / 10.;
                            let next = next.clamp(themes::LINE_MIN, themes::LINE_MAX);
                            if next != f { w.set_pref(|p| p.line_height = format!("{next}"), cx) }
                        };
                        div().flex_none().max_w_full().flex().flex_col().when(cfg!(mobile), |d| d.items_start()).when(!cfg!(mobile), |d| d.items_end()).gap(px(10.))
                            .child(segmented("line-height", &[tr("Compact"), tr("Default@@standard"), tr("Relaxed"), tr("Custom")], sel,
                                move |w, i, cx| {
                                    LINE_CUSTOM.with(|c| c.set(i == 3));
                                    w.set_pref(|p| p.line_height = if i == 3 { format!("{f}") } else { themes::LINE_PRESETS[i].into() }, cx)
                                }, cx).when(cfg!(mobile), |s| s.max_w_full().flex_wrap().h_auto()))
                            .when(custom, |d| d.child(div().flex_none().flex().items_center().gap(px(12.))
                                .child(button("line-height-minus", "−").on_click(cx.listener(step(-0.1))))
                                .child(div().w(px(56.)).flex().items_center().justify_center().text_size(px(theme::ui_font())).text_color(Theme::text()).child(format!("{f:.1}")))
                                .child(button("line-height-plus", "+").on_click(cx.listener(step(0.1))))))
                    }).into_any_element(),
                    row(tr("Paragraph spacing"), desc(tr("Space between paragraphs and list items, in every note.")), {
                        let st = themes::active();
                        let pref = prefs().para_gap.clone();
                        let body = themes::doc_len(st.num("page.size"));
                        let g = themes::gap_for(&pref, st.num("p.gap"), body);
                        let preset = themes::GAP_PRESETS.iter().position(|n| *n == pref.trim());
                        let custom = GAP_CUSTOM.with(|c| c.get()) || preset.is_none();
                        let sel = if custom { 3 } else { preset.unwrap_or(1) };
                        let step = move |d: f32| move |w: &mut Workspace, _: &ClickEvent, _: &mut Window, cx: &mut Context<Workspace>| {
                            let next = (g + d).clamp(themes::GAP_MIN, themes::GAP_MAX);
                            if next != g { w.set_pref(|p| p.para_gap = format!("{next}"), cx) }
                        };
                        div().flex_none().max_w_full().flex().flex_col().when(cfg!(mobile), |d| d.items_start()).when(!cfg!(mobile), |d| d.items_end()).gap(px(10.))
                            .child(segmented("para-gap", &[tr("Compact"), tr("Default@@standard"), tr("Relaxed"), tr("Custom")], sel,
                                move |w, i, cx| {
                                    GAP_CUSTOM.with(|c| c.set(i == 3));
                                    w.set_pref(|p| p.para_gap = if i == 3 { format!("{g}") } else { themes::GAP_PRESETS[i].into() }, cx)
                                }, cx).when(cfg!(mobile), |s| s.max_w_full().flex_wrap().h_auto()))
                            .when(custom, |d| d.child(div().flex_none().flex().items_center().gap(px(12.))
                                .child(button("para-gap-minus", "−").on_click(cx.listener(step(-2.))))
                                .child(div().w(px(56.)).flex().items_center().justify_center().text_size(px(theme::ui_font())).text_color(Theme::text()).child(format!("{g} pt")))
                                .child(button("para-gap-plus", "+").on_click(cx.listener(step(2.))))))
                    }).into_any_element(),
                    // Default page width (#585, #604): what a document takes until its 「…」 › page width picks one.
                    row(tr("Default page width"), desc(tr("How wide a note's text runs. A note given its own width in its ··· menu keeps it.")), {
                        let sel = page_width_of(&prefs().page_width) as usize;
                        segmented("page-width", &[tr("Standard"), tr("Wide"), tr("Full width")], sel,
                            |w, i, cx| w.set_pref(|p| p.page_width = ["", "wide", "full"][i].into(), cx), cx)
                    }).into_any_element(),
                    // Title (#558): the page title's size, or none above the text until the caret goes to it.
                    row(tr("Title"), desc(tr("The large title at the top of a note. When hidden it shows only while the caret is in it; the title and file name stay.")), {
                        let sel = title_mode_of(&prefs().title_size) as usize;
                        segmented("title-size", &[tr("Default@@standard"), tr("Small"), tr("Hidden")], sel,
                            |w, i, cx| w.set_pref(|p| p.title_size = ["", "small", "hidden"][i].into(), cx), cx)
                    }).into_any_element(),
                    // Document information: the row under the title, off by default (each document can still hide it or pick its items).
                    row(tr("Document info"), desc(tr("Shows when a note was created and last modified, under its title.")),
                        switch("pref-doc-info", prefs().doc_info).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.doc_info = !p.doc_info, cx)))).into_any_element(),
                    // Document properties: the properties panel under the title, off by default; on, a document still shows it
                    // only when it has some or one is added from the title's Add property.
                    row(tr("Document properties"), desc(tr("Shows a note's properties under its title; add them from Add property by the title. Off, they stay in the file.")),
                        switch("pref-doc-props", prefs().doc_props).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.doc_props = !p.doc_props, cx)))).into_any_element(),
                    // document outline (#518): which margin the outline takes, or none (`hide_outline` stays the off switch).
                    row(tr("Outline@@document"), desc(tr("Shows the headings beside the text.")), {
                        let p = prefs();
                        let sel = if p.hide_outline { 2 } else { usize::from(p.outline_right) };
                        segmented("pref-outline", &[tr("Left"), tr("Right"), tr("Off")], sel,
                            |w, i, cx| w.set_pref(|p| { p.hide_outline = i == 2; if i < 2 { p.outline_right = i == 1 } }, cx), cx)
                    }).into_any_element(),
                    row(tr("Document theme"), None, picker).into_any_element(),
                    sample.into_any_element(),
                ].into_iter().chain(THEME_CSS.then(|| {
                    row(tr("Theme CSS"), Some(where_),
                        div().flex().items_center().gap(px(8.))
                            .when(customized || own, |d| d.child(link_button("theme-remove", if customized { tr("Restore@@default") } else { tr("Delete") })
                                .on_click(cx.listener(move |w, _, _, cx| w.remove_theme(&rm_id, cx)))))
                            .child(button("theme-duplicate", tr("Duplicate@@theme")).on_click(cx.listener(move |w, _, _, cx| w.duplicate_theme(&dup_id, cx))))
                            .child(button("theme-edit", tr("Edit CSS")).on_click(cx.listener(move |w, _, _, cx| w.edit_theme(&edit_id, cx))))).into_any_element()
                })).collect()))
                .children(errors.into_iter().chain(warnings.into_iter().take(8).map(|w| format!("{}: {w}", tr("Ignored")))).map(|e| div().px(px(4.)).text_size(px(theme::ui_font_small())).line_height(px(theme::ui_font_small() + 6.)).text_color(Theme::danger()).child(e)))
                )
            .into_any_element()
    }

    /// Version history: the retention count is stored in the library, so every
    /// window sees it; the cached copy only avoids reading a file per frame.
    pub(crate) fn change_history_limit(&mut self, delta: i32, window: &mut Window, cx: &mut Context<Self>) {
        let next = (self.store.history_limit() as i32 + delta).clamp(1, 30) as u32;
        if self.store.set_history_limit(next).is_err() { return }
        self.history_limit = next;
        // Other windows cache the number for their settings page; saving
        // always reads the library, so this is display-only.
        for handle in cx.windows().into_iter()
            .filter(|w| w.window_id() != window.window_handle().window_id())
            .filter_map(|w| w.downcast::<Workspace>()) {
            let _ = handle.update(cx, |ws, _, cx| { ws.history_limit = next; cx.notify() });
        }
        cx.notify();
    }

    /// Settings › Sync's part that only this computer has: each top-level folder's place and Add a folder. Every top-level folder alike, each with
    /// its own Trash and history.
    pub(crate) fn local_folders(&self, cx: &mut Context<Self>) -> crate::cloud::ui::page::Local {
        let short = |root: &std::path::Path| if cfg!(target_os = "windows") { root.display().to_string() } else if cfg!(target_os = "android") { crate::ui::tilde(root) } else {
            dirs::home_dir().and_then(|h| root.strip_prefix(h).ok().map(|r| format!("~/{}", r.display()))).unwrap_or_else(|| root.display().to_string())
        };
        let mut drives = std::collections::HashMap::new();
        let rows = self.store.top_folders().into_iter().map(|(key, _, path, error)| {
            if let Some(d) = fdl_core::store::sync_drive(&path) { drives.insert(key.clone(), d); }
            let place = match &error { Some(e) => format!("{} · {}", short(&path), diagnostic(e)), None => short(&path) };
            (key, place)
        }).collect();
        // A new folder is made in the system's own open panel (its New Folder button), not here.
        // one light row at the list's foot; what it does is its hover text
        let g = crate::design::geo();
        let add = div().w_full().px(px(g.item_px - 8.)).py(px(g.item_py - 6.)).flex()
            .child(Button::ghost("open-folder").icon("plus").label(if cfg!(target_os = "android") { tr("Import a folder copy…") } else { tr("Add a folder") })
                .tip(tr("Uses a folder on your computer where it is, editing its files directly, and shows it in the sidebar; for a new one, make it in the picker."), None)
                .on_click(cx.listener(|w, _, window, cx| w.open_folder_dialog(window, cx))))
            .into_any_element();
        #[cfg(not(any(target_family = "wasm", target_os = "ios", target_os = "android")))]
        let under = self.mirror_rows(cx);
        #[cfg(any(target_family = "wasm", target_os = "ios", target_os = "android"))]
        let under = Default::default();
        crate::cloud::ui::page::Local { rows, add, drives, under }
    }

    /// A synced folder's ⋯ › Mirror to Git repository… in Settings › Sync (`Act::Mirror`).
    pub(crate) fn open_mirror(&mut self, key: &str, cx: &mut Context<Self>) {
        #[cfg(not(any(target_family = "wasm", target_os = "ios", target_os = "android")))]
        self.open_mirror_form(key, cx);
        #[cfg(any(target_family = "wasm", target_os = "ios", target_os = "android"))]
        let _ = (key, cx);
    }

    /// #237: the files in `root`'s asset folder no document (the Trash included) mentions; any, and
    /// a confirm offers to move them out.
    pub(crate) fn check_unused(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        let (live, outside) = self.sweep_inputs(cx);
        cx.spawn(async move |this, cx| {
            let at = root.clone();
            let sweep = cx.background_executor().spawn(async move { crate::store::Store::unused_assets_at(at, live, outside) }).await;
            let _ = this.update(cx, |w, cx| match sweep {
                Ok(files) if files.is_empty() => w.show_toast_kind(ui::ToastKind::Info, crate::settings::text("All assets are in use"), cx),
                Ok(files) => { w.confirm = Some(crate::app::Confirm::RemoveUnused(root, files)); cx.notify(); }
                Err(e) => w.sweep_failed(&e, cx),
            });
        }).detach();
    }

    /// General › Quick notes: where New Note Window and the global shortcut put a note, and how it is named.
    fn quick_notes(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut rows = vec![];
        // Quick notes go to (2.8): a choice once there is one to make.
        let open: Vec<(String, String)> = self.store.top_folders().into_iter().filter(|r| r.3.is_none()).map(|r| (r.0, r.1)).collect();
        if open.len() > 1 {
            let at = self.store.quick_note_folder().and_then(|k| open.iter().position(|r| r.0 == k)).unwrap_or(0);
            let keys: Vec<String> = open.iter().map(|r| r.0.clone()).collect();
            rows.push(row(tr("Quick notes go to"), desc(tr("Notes from New Note Window and the global shortcut are saved in this folder.")),
                self.select("quick-note-folder", open.into_iter().map(|r| r.1).collect(), at, move |w, i, cx| { let k = keys[i].clone(); w.set_pref(|p| p.quick_note_folder = k, cx) }, cx)).into_any_element());
        }
        let field = |id: &'static str, f: &Entity<TextField>| Field::new(id).sized(FieldSize::Sm).w(px(200.)).child(div().flex_1().min_w_0().child(f.clone()));
        let drop_empty = prefs().quick_note_drop_empty;
        rows.extend([
            row(tr("Subfolder"), desc(tr("Where in the quick notes folder they go, separated by /; missing folders are made. The date codes below work here too.")),
                field("quick-note-path", &self.quick_path_field)).into_any_element(),
            row(tr("Name format"), desc(tr("The title a new quick note gets: YYYY year, MM month, DD day, HH hour, mm minute, ss second; text in [brackets] stays as written. Empty: untitled.")),
                field("quick-note-name", &self.quick_name_field)).into_any_element(),
            row(tr("Remove empty notes on close"), desc(tr("A quick note closed with nothing written in it goes to the Trash.")),
                switch("pref-quick-drop-empty", drop_empty).on_click(cx.listener(|w, _, _, cx| w.set_pref(|p| p.quick_note_drop_empty = !p.quick_note_drop_empty, cx)))).into_any_element(),
        ]);
        rows
    }

    /// General › Version history: whether this computer keeps versions of each document (#611), how many, and clearing them.
    fn history_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let on = self.store.keeps_history();
        // a phone is no computer (on Chinese local says either)
        let phone = cfg!(mobile);
        let mut rows = vec![row(if phone { tr("Keep versions on this device") } else { tr("Keep versions on this computer") },
            desc(tr("Each document's earlier versions are kept in its folder's .moonnotes. Cloud sync keeps its own history, which this doesn't change.")),
            switch("pref-local-history", on).on_click(cx.listener(move |w, _, window, cx| {
                // Off asks first; on is at once.
                if on { w.confirm = Some(crate::app::Confirm::HistoryOff); cx.notify() } else { w.set_keeps_history(true, window, cx) }
            }))).into_any_element()];
        if on {
            rows.push(row(tr("Versions kept"),
                desc(tr("Snapshots kept for each document (1–30)")),
                // narrower on iOS, where a phone's row leaves the description little room
                div().flex_none().flex().items_center().gap(px(if cfg!(mobile) { 4. } else { 12. }))
                    .child(button("history-minus", "−").on_click(cx.listener(|w, _, window, cx| w.change_history_limit(-1, window, cx))))
                    .child(div().w(px(if cfg!(mobile) { 28. } else { 40. })).flex().items_center().justify_center().text_size(px(theme::ui_font())).text_color(Theme::text()).child(self.history_limit.to_string()))
                    .child(button("history-plus", "+").on_click(cx.listener(|w, _, window, cx| w.change_history_limit(1, window, cx))))).into_any_element());
        }
        rows.push(row(if phone { tr("Clear versions on this device") } else { tr("Clear versions on this computer") },
            desc(if phone { tr("Deletes every version kept on this device, named ones too. Your documents and the cloud's history stay.") }
                else { tr("Deletes every version kept on this computer, named ones too. Your documents and the cloud's history stay.") }),
            button("history-clear", tr("Clear…")).on_click(cx.listener(|w, _, _, cx| {
                let (n, bytes) = w.store.history_usage();
                w.confirm = Some(crate::app::Confirm::ClearHistory(n, bytes));
                cx.notify()
            }))).into_any_element());
        rows
    }

    /// Keep versions on this computer on or off, in every top-level folder; the history drawers follow.
    pub(crate) fn set_keeps_history(&mut self, on: bool, _window: &mut Window, cx: &mut Context<Self>) {
        if let Err(e) = self.store.set_keeps_history(on) { self.show_toast_kind(crate::editor_ui::ToastKind::Error, &e.to_string(), cx); }
        for handle in cx.windows().into_iter().filter_map(|w| w.downcast::<Workspace>()) { let _ = handle.update(cx, |_, _, cx| cx.notify()); }
        cx.notify();
    }

    /// Clear versions on this computer, once asked: every open top-level folder's snapshots.
    pub(crate) fn clear_history(&mut self, cx: &mut Context<Self>) {
        match self.store.clear_history() {
            Ok(()) => self.show_toast_kind(crate::editor_ui::ToastKind::Success, if cfg!(mobile) { tr("Cleared the versions on this device") } else { tr("Cleared the versions on this computer") }, cx),
            Err(e) => self.show_toast_kind(crate::editor_ui::ToastKind::Error, &e.to_string(), cx),
        }
        cx.notify();
    }

    fn about_page(&self, cx: &mut Context<Self>) -> AnyElement {
        div().w_full().flex().flex_col().gap(px(crate::design::geo().section_gap)).child(div().w_full().pt(px(24.)).flex().flex_col().items_center().gap(px(10.))
            .child(img(about_icon()).size(px(88.)))
            .child(div().text_size(px(20.)).line_height(px(26.)).font_weight(FontWeight::SEMIBOLD).child("MoonNotes"))
            .child(div().text_size(px(theme::ui_font())).line_height(px(theme::ui_font() + 5.)).text_color(Theme::text_caption()).child(format!("{} {}", tr("Version"), env!("CARGO_PKG_VERSION"))))
            .child(div().text_size(px(theme::ui_font_small())).line_height(px(theme::ui_font_small() + 6.)).text_color(Theme::text_caption()).child("© 2026 zaorenn · AGPL-3.0-or-later"))
            .child(div().text_size(px(theme::ui_font())).line_height(px(theme::ui_font() + 7.)).text_color(Theme::text_caption()).child(if cfg!(target_os = "macos") { tr("Local-first notes: no account, your documents are files on your Mac.") }
                // a phone signs in to sync: no "no account" there
                else if cfg!(mobile) { tr("Local-first notes: your documents are files on your device.") }
                else { tr("Local-first notes: no account, your documents are files on your computer.") })))
            // the web is always the latest build, iOS updates through the App Store / TestFlight: nothing to update here
            .when(!cfg!(any(target_family = "wasm", target_os = "ios")), |d| d.child(group("group-update", None, vec![update_row(cx).into_any_element()])))
            // The guides of this version beside the ones there are (a first launch's, maybe older).
            .child(group("group-guide", None, vec![row(tr("Getting started"), desc(tr("Puts this version’s guide in a new folder; your existing guides and documents stay as they are.")),
                button("import-guide", tr("Re-import")).on_click(cx.listener(|w, _, window, cx| w.import_guides(window, cx)))).into_any_element()]))
            .child(group("group-repo", None, vec![
                row(tr("Website"), Some(SITE.trim_start_matches("https://").into()),
                    button("open-site", tr("Open")).on_click(|_, _, cx| { crate::editor::open_link(cx, SITE); })).into_any_element(),
                row(tr("Project page"), Some(REPO.trim_start_matches("https://").into()),
                    button("open-repo", tr("Open")).on_click(|_, _, cx| { crate::editor::open_link(cx, REPO); })).into_any_element()]))
            .into_any_element()
    }
}

/// About › Website and Project page: the website and the source repository, opened in the Open link browser.
const SITE: &str = "https://github.com/zaorenn/moonnotes";
const REPO: &str = "https://github.com/zaorenn/moonnotes";

/// The header's update button, only once a new version has downloaded and
/// verified in the background (update.rs): a small green disc with a white
/// arrow, the size of the header's icon buttons, and one click restarts into
/// it. Over the sidebar, beside its buttons; with the sidebar hidden, by the
/// button that shows it again. While the helper waits for MoonNotes to quit, the
/// arrow turns into a spinner. The download itself stays out of sight.
pub(crate) fn update_pill(cx: &mut Context<Workspace>) -> Option<AnyElement> {
    use crate::design::{color, Spinner};
    use crate::update::State;
    // iOS and Android update through their stores
    if cfg!(mobile) { return None }
    let state = crate::update::state(cx);
    let tip = match &state {
        State::Ready(m, _) => crate::localized_format!("Restart to update to {}", m.version),
        State::Installing(m) => crate::localized_format!("{} installs when MoonNotes quits", m.version),
        _ => return None,
    };
    let busy = matches!(state, State::Installing(_));
    let disc = div().size(px(20.)).flex_none().rounded_full().flex().items_center().justify_center().bg(color::success())
        .when(busy, |d| d.opacity(0.6).child(Spinner::new(14.).color(color::success_foreground()).id("update-busy")))
        .when(!busy, |d| d.child(crate::ui::icon("update-arrow", 12., color::success_foreground())));
    Some(div().id("update-pill").no_drag().size(px(crate::app::HEADER_ACTIONS_H)).flex_none().flex().items_center().justify_center()
        .when(!busy, |d| d.cursor_control().hover(|s| s.opacity(0.9)))
        .child(disc)
        .children(crate::devtools::anchor_probe("update-pill"))
        .tip(&tip, None)
        .on_click(move |_, _, cx| if let State::Ready(..) = &state { crate::update::install(cx) })
        .into_any_element())
}

/// Software update: where the updater stands and the one next step.
fn update_row(cx: &mut Context<Workspace>) -> Div {
    use crate::update::State;
    let state = crate::update::state(cx);
    let (title, detail): (SharedString, Option<SharedString>) = match &state {
        State::Idle => (tr("Software update").into(), None),
        State::Unsupported => (tr("Software update").into(), desc(tr("This copy cannot update itself. Download new versions from the website."))),
        State::Checking => (tr("Checking for updates…").into(), None),
        State::Current => (tr("MoonNotes is up to date").into(), None),
        State::Available(m) => (crate::localized_format!("Version {} is available", m.version).into(), None),
        State::Downloading(m) => (crate::localized_format!("Downloading {} in the background ({:.0}%)", m.version, crate::update::progress(m) * 100.).into(), desc(tr("MoonNotes asks you to restart once it has downloaded."))),
        State::Ready(m, _) => (crate::localized_format!("{} is ready to install", m.version).into(), desc(tr("MoonNotes restarts to finish; open documents are saved first."))),
        State::Installing(m) => (crate::localized_format!("{} installs when MoonNotes quits", m.version).into(), None),
        State::Failed(e) => (tr("Update failed").into(), Some(e.clone().into())),
    };
    let control = match &state {
        State::Checking | State::Downloading(_) | State::Installing(_) => None,
        State::Available(_) => Some(button("update-download", tr("Download")).on_click(|_, _, cx| crate::update::download(cx))),
        State::Ready(..) => Some(button("update-install", tr("Restart to Update")).on_click(|_, _, cx| crate::update::install(cx))),
        _ => Some(button("update-check", tr("Check Now")).on_click(|_, _, cx| crate::update::check(true, cx))),
    };
    row(title, detail, div().children(control))
}

/// The app icon resampled once to 176px, its size at 88pt on a 2x screen.
/// GPUI samples images bilinearly without mipmaps, so a large file shrunk on the
/// GPU skips most of its pixels and the edges come out jagged. The embedded copy is
/// 352px (`sips -z 352 352` of the 1024px source, which only packaging reads).
/// On a 1x screen the 2:1 step is still an exact box filter.
pub(crate) fn about_icon() -> ImageSource {
    const PATH: &str = "branding/app-icon-352.png";
    static ICON: LazyLock<Option<Arc<RenderImage>>> = LazyLock::new(|| {
        let bytes = crate::assets::get(PATH)?;
        let mut buf = image::imageops::resize(&image::load_from_memory(bytes).ok()?.into_rgba8(), 176, 176, image::imageops::FilterType::Lanczos3);
        for px in buf.pixels_mut() {
            px.0.swap(0, 2);
        }
        Some(Arc::new(RenderImage::new(vec![image::Frame::new(buf)])))
    });
    match &*ICON { Some(icon) => icon.clone().into(), None => PATH.into() }
}

pub fn label(text: impl AsRef<str>) -> String { translate(text.as_ref(), lang()).to_string() }

pub fn text(text: &str) -> &str { translate(text, lang()) }

/// A word of the interface in `lang`, known only when it is shown.
pub(crate) fn translate(text: &str, lang: Lang) -> &str { crate::l10n::get(lang, text).unwrap_or(crate::l10n::bare(text)) }


#[macro_export]
macro_rules! localized_format {
    ($en:literal $(, $arg:expr)* $(,)?) => { $crate::settings::localized_text($crate::settings::lang(), $en, format!($en $(, $arg)*)) };
}

/// User titles are content, not translation keys.
pub fn display_title(title: &str) -> String { crate::model::display_title(title) }

/// Core diagnostics are in English whatever the interface's language. Known messages are
/// translated here; the paths, document IDs and system errors in them stay as they are.
pub fn diagnostic(message: &str) -> String {
    let l = lang();
    crate::l10n::get(l, message).map(str::to_string).or_else(|| crate::l10n::refill_any(l, message)).unwrap_or_else(|| message.to_string())
}


#[cfg(test)]
mod localization_tests {
    use super::{Lang, display_title, localized_text, translate};

    /// The menus' words are keys: a label changed without its translations shows in English.
    #[test]
    fn menu_tables_are_translated() {
        let check = |key: &str| assert!(crate::l10n::get(Lang::Tr, key).is_some(), "no Turkish for {key:?}");
        for item in crate::editor::menus::SLASH_ITEMS { check(item.label); }
        for item in crate::editor::menus::TURN_ITEMS { check(item.label); }
        for group in crate::editor::menus::GROUPS { check(group.title); }
    }

    /// The note that tells two senses apart is never shown, in English or where a translation is missing.
    #[test]
    fn notes_on_keys_are_not_shown() {
        assert_eq!(translate("Open@@no such note", Lang::En), "Open");
        assert_eq!(translate("Open@@no such note", Lang::Tr), "Open");
        assert_eq!(localized_text(Lang::En, "{} days@@no such note", "3 days@@no such note".into()), "3 days");
    }

    #[test]
    fn diagnostics_preserve_paths_and_identifiers() {
        let said = |l: Lang, m: &str| crate::l10n::get(l, m).map(str::to_string).or_else(|| crate::l10n::refill_any(l, m));
        let out = said(Lang::Tr, "A file with this name is already there: 项目/a.xml").unwrap();
        assert!(out.ends_with("项目/a.xml") && !out.starts_with("A file"), "{out}");
        assert_eq!(said(Lang::Tr, "unknown OS error"), None);
    }

    #[test]
    fn user_titles_are_never_translation_keys() {
        for title in ["Favorites", "Untitled", "My notes", "我的中文笔记"] { assert_eq!(display_title(title), title); }
    }
}

#[cfg(test)]
mod preference_tests {
    use super::Preferences;

    #[test]
    fn new_preferences_use_feishu_without_overriding_saved_themes() {
        assert_eq!(Preferences::default().theme_id(), "feishu");
        for (json, expected) in [
            (r#"{}"#, "feishu"),
            (r#"{"feishu":false}"#, "craft"),
            (r#"{"feishu":true}"#, "feishu"),
            (r#"{"theme":"notion","feishu":false}"#, "notion"),
            (r#"{"theme":"craft","feishu":true}"#, "craft"),
            (r#"{"theme":"my-theme"}"#, "my-theme"),
        ] {
            let saved: Preferences = serde_json::from_str(json).unwrap();
            assert_eq!(saved.theme_id(), expected);
            let round_trip: Preferences = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
            assert_eq!(round_trip.theme_id(), expected);
        }
    }

    #[test]
    fn language_comes_from_older_files_english_switch() {
        use super::Lang;
        for (json, expected) in [
            (r#"{"english":false}"#, Lang::Zh),
            (r#"{"english":true}"#, Lang::En),
            (r#"{"english":true,"language":"zh-TW"}"#, Lang::ZhTw),
            (r#"{"english":true,"language":"zh-Hant"}"#, Lang::ZhTw),
            (r#"{"english":true,"language":"ko"}"#, Lang::Ko),
            (r#"{"english":true,"language":"ar"}"#, Lang::Ar),
            (r#"{"english":true,"language":"tr"}"#, Lang::Tr),
            (r#"{"english":true,"language":"xx"}"#, Lang::En),
        ] {
            let saved: Preferences = serde_json::from_str(json).unwrap();
            assert_eq!(saved.lang(), expected, "{json}");
        }
        let mut p: Preferences = serde_json::from_str(r#"{"english":false}"#).unwrap();
        p.set_lang(Lang::Ko);
        let json = serde_json::to_value(&p).unwrap();
        assert_eq!((json["language"].as_str(), json["english"].as_bool()), (Some("ko"), Some(true)), "older builds read English");
        p.set_lang(Lang::ZhTw);
        assert_eq!((p.language.as_str(), p.english), ("zh-TW", true));
        p.set_lang(Lang::Zh);
        assert!(!p.english);
    }

    #[test]
    fn system_locale_distinguishes_traditional_and_simplified_chinese() {
        use super::{Lang, lang_for_locale};
        for tag in ["zh-TW", "zh_TW.UTF-8", "zh-Hant", "zh-Hant-TW", "zh-Hant-HK", "zh-HK", "zh-MO"] {
            assert_eq!(lang_for_locale(tag), Some(Lang::ZhTw), "{tag}");
        }
        for tag in ["zh", "zh-CN", "zh_CN.UTF-8", "zh-Hans", "zh-Hans-CN", "zh-SG", "zh-Hans-HK"] {
            assert_eq!(lang_for_locale(tag), Some(Lang::Zh), "{tag}");
        }
        assert_eq!(lang_for_locale("fr_FR.UTF-8"), Some(Lang::Fr));
        assert_eq!(lang_for_locale("tr-TR"), Some(Lang::Tr));
        assert_eq!(lang_for_locale("C.UTF-8"), None);
    }

    /// `lang()` reads the stored discriminant back by its position in `ALL`.
    #[test]
    fn languages_are_listed_in_declaration_order() {
        use super::Lang;
        for (i, l) in Lang::ALL.into_iter().enumerate() { assert_eq!(l as usize, i, "{l:?}"); }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn usage_stats_stands_apart_from_automatic_updates() {
        use super::{settle_usage_stats, Preferences};
        let old = |json: &str| { let mut p: Preferences = serde_json::from_str(json).unwrap(); let settled = settle_usage_stats(&mut p); (p, settled) };
        // #771: an older file's untouched switch is fixed once to what it followed then.
        let (p, settled) = old(r#"{"auto_update": false}"#);
        assert!(settled && p.usage_stats == Some(false) && !p.usage_stats());
        let (p, settled) = old(r#"{"auto_update": true}"#);
        assert!(settled && p.usage_stats == Some(true) && p.usage_stats());
        // Touched before: kept as it is, either way round.
        let (p, settled) = old(r#"{"auto_update": false, "usage_stats": true}"#);
        assert!(!settled && p.usage_stats());
        let (p, settled) = old(r#"{"auto_update": true, "usage_stats": false}"#);
        assert!(!settled && !p.usage_stats());
        // (MoonNotes) A new install does not count, and saves the switch as it is.
        let mut p = Preferences::default();
        assert!(!settle_usage_stats(&mut p) && !p.usage_stats());
        assert_eq!(serde_json::to_value(&p).unwrap()["usage_stats"], false);
        // Turned on by hand, Check for updates automatically off leaves it alone.
        p.usage_stats = Some(true);
        p.auto_update = false;
        let back: Preferences = serde_json::from_value(serde_json::to_value(&p).unwrap()).unwrap();
        assert!(back.usage_stats() && p.usage_stats());
    }

    use super::{arrange, Choice, Lang, Preferences};

    fn fonts(list: &[Choice]) -> Vec<String> { list.iter().filter_map(|c| match c { Choice::Font { .. } => c.key(), _ => None }).collect() }
    fn headers(list: &[Choice]) -> Vec<String> { list.iter().filter_map(|c| if let Choice::Header(h) = c { Some(h.to_string()) } else { None }).collect() }

    /// Spell checking is off until turned on, also for settings from 0.2.4–0.2.10, which wrote
    /// `spell_check: true` on every save; turned on, it stays on.
    #[test]
    fn spell_checking_is_off_until_turned_on() {
        assert!(!Preferences::default().spell_check);
        let old: Preferences = serde_json::from_str(r#"{"spell_check":true,"grammar_check":false}"#).unwrap();
        assert!(!old.spell_check);
        let on = Preferences { spell_check: true, ..Preferences::default() };
        let saved = serde_json::to_string(&on).unwrap();
        assert!(saved.contains(r#""check_spelling":true"#) && !saved.contains(r#""spell_check""#), "{saved}");
        assert!(serde_json::from_str::<Preferences>(&saved).unwrap().spell_check);
    }

    /// Sections by class in the interface language's order, the downloads in
    /// theirs (not listed twice), symbols folded, Favorites / Recently used on top, and
    /// a search flat and without the reset.
    #[test]
    fn font_list_is_grouped_and_searched() {
        let all: Vec<String> = ["Georgia", "Helvetica", "Menlo", "PingFang SC", "Songti SC", "Kaiti SC", "Webdings", "LXGW WenKai"].map(String::from).to_vec();
        let dl: Vec<_> = ["lxgw-wenkai", "zhuque-fangsong"].iter().filter_map(|id| crate::font_downloads::entry(id)).collect();
        let zh = arrange("", false, &all, &dl, &[], &[], Lang::Zh, false);
        assert_eq!(zh[0], Choice::Reset);
        // English labels: tests read the interface in English (`load`)
        assert_eq!(headers(&zh), ["Chinese sans", "Chinese serif", "Kai & handwriting", "Monospace", "Sans serif", "Serif"]);
        assert_eq!(fonts(&zh), ["PingFang SC", "Songti SC", "\u{1}zhuque-fangsong", "Kaiti SC", "\u{1}lxgw-wenkai", "Menlo", "Helvetica", "Georgia"]);
        assert!(matches!(zh.last(), Some(Choice::Others(1, false))), "Webdings folded");
        assert!(fonts(&arrange("", true, &all, &dl, &[], &[], Lang::Zh, false)).contains(&"Webdings".to_string()));
        let en = arrange("", false, &all, &dl, &[], &[], Lang::En, false);
        assert_eq!(&fonts(&en)[..3], ["Helvetica", "Georgia", "Menlo"]);
        let top = arrange("", false, &all, &dl, &["Georgia".into()], &["Menlo".into(), "Gone".into()], Lang::Zh, false);
        assert_eq!(&headers(&top)[..2], ["Favorites", "Recent"]);
        assert_eq!(&fonts(&top)[..2], ["Georgia", "Menlo"]);
        let hits = arrange("song", false, &all, &dl, &[], &[], Lang::Zh, false);
        assert_eq!(fonts(&hits), ["Songti SC", "\u{1}zhuque-fangsong"], "Zhuque Fangsong matches too");
        assert!(!hits.contains(&Choice::Reset) && headers(&hits).is_empty());
        assert_eq!(fonts(&arrange("朱雀", false, &all, &dl, &[], &[], Lang::Zh, false)), ["\u{1}zhuque-fangsong"]);
        // Code font (#495): the monospace faces first, the rest in the language's order
        let code = arrange("", false, &all, &[], &[], &[], Lang::Zh, true);
        assert_eq!(headers(&code), ["Monospace", "Chinese sans", "Chinese serif", "Kai & handwriting", "Sans serif", "Serif"]);
        assert_eq!(fonts(&code)[0], "Menlo");
        let old: Preferences = serde_json::from_str("{\"theme\":\"craft\"}").unwrap();
        assert!(old.code_family.is_empty() && old.recent_code_fonts.is_empty(), "older preferences follow the theme");
    }

    /// A preferences.json from before the font settings reads with both
    /// empty: the theme's and the platform's faces.
    #[test]
    fn old_preferences_have_no_fonts() {
        let p: Preferences = serde_json::from_str(r#"{"theme":"craft","ui_font":"large"}"#).unwrap();
        assert_eq!((p.ui_family.as_str(), p.doc_family.as_str(), p.ui_font.as_str()), ("", "", "large"));
        // …and Text size follows the theme.
        assert_eq!(p.doc_size, "");
    }
}

#[cfg(test)]
mod prefs_tests {
    use super::Preferences;

    /// Quick new decides what ⌘N and a folder's right-click New Document make, after a restart too.
    #[test]
    fn quick_new_type_survives_a_restart() {
        let saved: Preferences = serde_json::from_str("{\"new_default\":\"markdown\",\"last_new\":\"doc\"}").unwrap();
        let back: Preferences = serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
        assert!(super::quick_new_markdown(&back, false), "a fixed Markdown default wins over the last one made");
        let doc: Preferences = serde_json::from_str("{\"new_default\":\"doc\"}").unwrap();
        assert!(!super::quick_new_markdown(&doc, true), "a fixed 文档 default holds even in a Markdown folder");
        let last: Preferences = serde_json::from_str("{\"last_new\":\"markdown\"}").unwrap();
        assert!(super::quick_new_markdown(&last, false), "no fixed type: the last one made");
        assert!(super::quick_new_markdown(&Preferences::default(), true), "no fixed type: Markdown in a Markdown folder");
        assert!(!super::quick_new_markdown(&Preferences::default(), false));
    }

    /// Default page width (#585, #604): older preferences are Standard; a document's own width is in the
    /// index as before, and a document that never picked one has none and follows this.
    #[test]
    fn default_page_width() {
        use crate::store::{Meta, PageWidth};
        let old: Preferences = serde_json::from_str("{\"theme\":\"craft\"}").unwrap();
        assert_eq!(super::page_width_of(&old.page_width), 0);
        assert_eq!(["", "wide", "full"].map(super::page_width_of), [0, 1, 2]);
        let none = Meta::default();
        assert_eq!(none.width, None);
        let json = serde_json::to_string(&none).unwrap();
        assert!(!json.contains("width"));
        let wide: Meta = serde_json::from_str(&json.replacen('{', "{\"width\":\"wide\",", 1)).unwrap();
        assert_eq!(wide.width, Some(PageWidth::Wide));
        // Standard picked on purpose is written, so Wide as the default doesn't widen it.
        let std = Meta { width: Some(PageWidth::Standard), ..none.clone() };
        assert!(serde_json::to_string(&std).unwrap().contains("\"width\":\"standard\""));
    }

    /// #510: preferences from before the sidebar was remembered open it; a hidden one is read back.
    #[test]
    fn sidebar_closed_is_remembered() {
        let old: Preferences = serde_json::from_str("{\"theme\":\"craft\"}").unwrap();
        assert!(!old.sidebar_closed);
        let mut p = old.clone();
        p.sidebar_closed = true;
        let back: Preferences = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert!(back.sidebar_closed);
    }

    /// #558: older preferences keep the theme's title; the three choices read back.
    #[test]
    fn title_size_choices() {
        let old: Preferences = serde_json::from_str("{\"theme\":\"craft\"}").unwrap();
        assert_eq!(super::title_mode_of(&old.title_size), 0);
        assert_eq!(["", "small", "hidden", "huge"].map(super::title_mode_of), [0, 1, 2, 0]);
    }
}
