//! The FoolMoon look: the material chosen in the launcher (Moonstone, Glass, Ceramic, Crystal…), worked out by the same engine
//! as every FoolMoon app (foolmoon-core), laid over MoonNotes' own colour roles (design::color, theme::Theme). Light or dark
//! follows the material, the page is its stone, words its inks, the accent its accent; a clear material (Glass, Crystal) lets
//! the desktop through the window, a solid one keeps the window opaque, which costs the compositor nothing.
//!
//! Read once at launch. `MOONNOTES_FOOLMOON=0` keeps MoonNotes' own look (and the web build always does).

use gpui::Hsla;

#[cfg(not(target_family = "wasm"))]
pub use foolmoon_core::{Look, Tokens};

/// The look, unless it is turned off.
#[cfg(not(target_family = "wasm"))]
pub fn look() -> Option<&'static Look> {
    static LOOK: std::sync::OnceLock<Option<Look>> = std::sync::OnceLock::new();
    LOOK.get_or_init(|| {
        // tests draw with MoonNotes' own colours, whatever look this computer has
        if cfg!(test) || std::env::var("MOONNOTES_FOOLMOON").is_ok_and(|v| v == "0") { return None }
        Some(foolmoon_core::Theme::load().unwrap_or_default().choice.resolve())
    })
    .as_ref()
}

/// One of the look's colours, if there is a look.
#[cfg(not(target_family = "wasm"))]
pub fn pick(f: impl FnOnce(&Tokens) -> foolmoon_core::Color) -> Option<Hsla> {
    look().map(|l| hsla(f(&l.tokens)))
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
    { look().map(|l| !l.tokens.light) }
    #[cfg(target_family = "wasm")]
    { None }
}

/// How see-through the window is: None without a look, 0 for a solid material, up to 0.4 (words stay on 60% of the stone).
pub fn clear() -> Option<f32> {
    #[cfg(not(target_family = "wasm"))]
    { look().map(|l| if l.finish.clear >= 0.05 { (l.finish.clear as f32).clamp(0., 0.4) } else { 0. }) }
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
