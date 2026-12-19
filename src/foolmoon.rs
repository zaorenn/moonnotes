//! The FoolMoon look: the material chosen in the launcher (Moonstone, Glass, Ceramic, Crystal…), worked out by the same engine
//! as every FoolMoon app (foolmoon-core), laid over MoonNotes' own colour roles (design::color, theme::Theme). Light or dark
//! follows the material, the page is its stone, words its inks, the accent its accent; a clear material (Glass, Crystal) lets
//! the desktop through the window, a solid one keeps the window opaque, which costs the compositor nothing.
//!
//! Read once at launch. `MOONNOTES_FOOLMOON=0` keeps MoonNotes' own look (and the web build always does).

use gpui::Hsla;

#[cfg(not(target_family = "wasm"))]
pub use foolmoon_core::{Look, Tokens};

/// Whether MoonNotes currently follows FoolMoon's shared look (`theme.json`).
#[cfg(not(target_family = "wasm"))]
static FOLLOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
#[cfg(not(target_family = "wasm"))]
static THEME_DIRTY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(not(target_family = "wasm"))]
fn state() -> &'static std::sync::RwLock<Option<Look>> {
    static LOOK: std::sync::OnceLock<std::sync::RwLock<Option<Look>>> = std::sync::OnceLock::new();
    LOOK.get_or_init(|| std::sync::RwLock::new(load_now()))
}

#[cfg(not(target_family = "wasm"))]
fn load_now() -> Option<Look> {
    if cfg!(test) || std::env::var("MOONNOTES_FOOLMOON").is_ok_and(|v| v == "0") {
        return None;
    }
    if !FOLLOW.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    Some(foolmoon_core::Theme::load().unwrap_or_default().choice.resolve())
}

/// Reloads FoolMoon's look from disk; returns true when it changed.
#[cfg(not(target_family = "wasm"))]
pub fn reload() -> bool {
    let next = load_now();
    let mut g = state().write().unwrap_or_else(|e| e.into_inner());
    if *g == next {
        return false;
    }
    *g = next;
    true
}

/// Turns following FoolMoon's shared theme on or off live.
#[cfg(not(target_family = "wasm"))]
pub fn set_follow(on: bool) {
    FOLLOW.store(on, std::sync::atomic::Ordering::Relaxed);
    reload();
}

#[cfg(target_family = "wasm")]
pub fn set_follow(_: bool) {}

/// Watches `theme.json` and `theme.moonnotes.json` so FoolMoon look changes apply live.
pub fn watch(cx: &mut gpui::App) {
    #[cfg(not(target_family = "wasm"))]
    {
        if cfg!(test) || std::env::var("MOONNOTES_FOOLMOON").is_ok_and(|v| v == "0") {
            return;
        }
        if let Ok(w) = foolmoon_core::shared::watch(&["theme.json", "theme.moonnotes.json"], |_| {
            THEME_DIRTY.store(true, std::sync::atomic::Ordering::Release);
        }) {
            std::mem::forget(w);
        }
        cx.spawn(async move |cx| {
            loop {
                cx.background_executor().timer(std::time::Duration::from_millis(450)).await;
                if THEME_DIRTY.swap(false, std::sync::atomic::Ordering::AcqRel) && reload() {
                    let _ = cx.update(|cx| {
                        crate::settings::apply_appearance(&crate::settings::prefs().appearance);
                        crate::settings::sync_dark(cx);
                        cx.refresh_windows();
                    });
                }
            }
        }).detach();
    }
    #[cfg(target_family = "wasm")]
    let _ = cx;
}

/// One of the look's colours, if there is a look.
#[cfg(not(target_family = "wasm"))]
pub fn pick(f: impl FnOnce(&Tokens) -> foolmoon_core::Color) -> Option<Hsla> {
    let g = state().read().unwrap_or_else(|e| e.into_inner());
    g.as_ref().map(|l| hsla(f(&l.tokens)))
}

/// `fm!(ink1)`: that colour of the look, or None (no look, or the web build).
macro_rules! fm {
    ($f:ident) => {{
        #[cfg(not(target_family = "wasm"))]
        let c = $crate::foolmoon::pick(|t| t.$f);
        #[cfg(target_family = "wasm")]
        let c: Option<gpui::Hsla> = None;
        c
    }};
}
pub(crate) use fm;

/// Whether the material is a dark one: None without a look.
pub fn dark() -> Option<bool> {
    #[cfg(not(target_family = "wasm"))]
    { state().read().unwrap_or_else(|e| e.into_inner()).as_ref().map(|l| !l.tokens.light) }
    #[cfg(target_family = "wasm")]
    { None }
}

/// How see-through the window is: None without a look, 0 for a solid material, up to 0.4 (words stay on 60% of the stone).
pub fn clear() -> Option<f32> {
    #[cfg(not(target_family = "wasm"))]
    { state().read().unwrap_or_else(|e| e.into_inner()).as_ref().map(|l| if l.finish.clear >= 0.05 { (l.finish.clear as f32).clamp(0., 0.4) } else { 0. }) }
    #[cfg(target_family = "wasm")]
    { None }
}

#[cfg(not(target_family = "wasm"))]
fn hsla(c: foolmoon_core::Color) -> Hsla {
    let v = c.rgb();
    let mut h: Hsla = gpui::rgb(v).into();
    h.a = c.alpha();
    h
}

/// Puts MoonNotes in the FoolMoon apps list (the launcher's), off the main thread: starting does not wait on the disk.
pub fn register() {
    #[cfg(not(target_family = "wasm"))]
    std::thread::spawn(|| {
        if let Err(e) = foolmoon_core::apps::register("moonnotes", "MoonNotes", env!("CARGO_PKG_VERSION"), "") {
            crate::logging::write(&format!("foolmoon apps list: {e}"));
        }
    });
}

/// Ay Akışı: the page being written, for the notch's "go on with it" (foolmoon_core::handoff). Its `moonnotes://` link opens it
/// again (handed to the copy running, single_instance). Not with a library of its own (`MOONNOTES_HOME`, a test's).
pub fn tell_open(title: &str, link: &str) {
    #[cfg(not(target_family = "wasm"))]
    if std::env::var_os("MOONNOTES_HOME").is_none() {
        foolmoon_core::handoff::tell("moonnotes", title, "MoonNotes", vec![link.into()]);
        foolmoon_core::recent::note("moonnotes", "note", title, "MoonNotes", vec![link.into()]);
    }
    #[cfg(target_family = "wasm")]
    let _ = (title, link);
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use foolmoon_core::{Choice, Material};

    fn lum(c: foolmoon_core::Color) -> f64 {
        let v = c.rgb();
        let f = |x: u32| {
            let x = (x & 0xff) as f64 / 255.;
            if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(v >> 16) + 0.7152 * f(v >> 8) + 0.0722 * f(v)
    }
    fn contrast(a: foolmoon_core::Color, b: foolmoon_core::Color) -> f64 {
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    /// Every material reads: body text 7:1 on its page and on what floats over it, captions 4.5:1, the accent's ink 4.5:1.
    #[test]
    fn every_material_reads_on_its_page() {
        for m in ["moonstone", "glass", "frost", "obsidian", "ceramic", "titanium", "paper", "crystal"] {
            let choice = Choice { material: Material::of(m).unwrap(), ..Choice::default() };
            let t = choice.resolve().tokens;
            assert!(contrast(t.ink1, t.stone) >= 7., "{m}: text on page {:.2}", contrast(t.ink1, t.stone));
            assert!(contrast(t.ink1, t.float) >= 7., "{m}: text on popover {:.2}", contrast(t.ink1, t.float));
            assert!(contrast(t.ink2, t.stone) >= 4.5, "{m}: caption on page {:.2}", contrast(t.ink2, t.stone));
            assert!(contrast(t.on_accent, t.accent) >= 4.5, "{m}: on accent {:.2}", contrast(t.on_accent, t.accent));
        }
    }
}
