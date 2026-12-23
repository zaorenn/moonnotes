//! How a colour goes onto what is under it: the blend modes of the W3C's
//! compositing spec, the ones painting programs share. Premultiplied in and out.

use crate::tile::{Px, mul};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Blend {
    /// A group whose layers go straight onto what is under the group.
    Through,
    #[default]
    Normal,
    Darken, Multiply, ColorBurn, LinearBurn,
    Lighten, Screen, ColorDodge, Add,
    Overlay, SoftLight, HardLight, VividLight,
    Difference, Exclusion, Subtract, Divide,
    Hue, Saturation, Color, Luminosity,
}

impl Blend {
    pub const ALL: [Blend; 22] = [Blend::Through, Blend::Normal, Blend::Darken, Blend::Multiply, Blend::ColorBurn, Blend::LinearBurn, Blend::Lighten, Blend::Screen, Blend::ColorDodge, Blend::Add,
        Blend::Overlay, Blend::SoftLight, Blend::HardLight, Blend::VividLight, Blend::Difference, Blend::Exclusion, Blend::Subtract, Blend::Divide, Blend::Hue, Blend::Saturation, Blend::Color, Blend::Luminosity];
    /// OpenRaster's name for it (`svg:multiply`); the ones it has none for keep ours.
    pub fn ora(self) -> &'static str {
        match self {
            Blend::Through | Blend::Normal => "svg:src-over", Blend::Darken => "svg:darken", Blend::Multiply => "svg:multiply", Blend::ColorBurn => "svg:color-burn", Blend::LinearBurn => "krita:linear_burn",
            Blend::Lighten => "svg:lighten", Blend::Screen => "svg:screen", Blend::ColorDodge => "svg:color-dodge", Blend::Add => "svg:plus", Blend::Overlay => "svg:overlay", Blend::SoftLight => "svg:soft-light",
            Blend::HardLight => "svg:hard-light", Blend::VividLight => "krita:vivid_light", Blend::Difference => "svg:difference", Blend::Exclusion => "krita:exclusion", Blend::Subtract => "krita:subtract",
            Blend::Divide => "krita:divide", Blend::Hue => "svg:hue", Blend::Saturation => "svg:saturation", Blend::Color => "svg:color", Blend::Luminosity => "svg:luminosity",
        }
    }
    pub fn from_ora(s: &str) -> Blend {
        Blend::ALL.into_iter().find(|b| *b != Blend::Through && b.ora() == s).unwrap_or_default()
    }
}

fn lum(c: [f32; 3]) -> f32 { 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2] }
fn sat(c: [f32; 3]) -> f32 { c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]) }
fn clip(c: [f32; 3]) -> [f32; 3] {
    let (l, n, x) = (lum(c), c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
    let mut c = c;
    if n < 0. { c = c.map(|v| l + (v - l) * l / (l - n)); }
    if x > 1. { c = c.map(|v| l + (v - l) * (1. - l) / (x - l)); }
    c
}
fn with_lum(c: [f32; 3], l: f32) -> [f32; 3] { let d = l - lum(c); clip(c.map(|v| v + d)) }
fn with_sat(c: [f32; 3], s: f32) -> [f32; 3] {
    let (n, x) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
    if x <= n { return [0.; 3] }
    c.map(|v| (v - n) * s / (x - n))
}

/// B(under, over) on straight colours, 0–1.
fn mix(b: Blend, u: [f32; 3], o: [f32; 3]) -> [f32; 3] {
    let each = |f: fn(f32, f32) -> f32| [f(u[0], o[0]), f(u[1], o[1]), f(u[2], o[2])];
    fn burn(u: f32, o: f32) -> f32 { if u >= 1. { 1. } else if o <= 0. { 0. } else { 1. - ((1. - u) / o).min(1.) } }
    fn dodge(u: f32, o: f32) -> f32 { if u <= 0. { 0. } else if o >= 1. { 1. } else { (u / (1. - o)).min(1.) } }
    fn hard(u: f32, o: f32) -> f32 { if o <= 0.5 { u * 2. * o } else { let o = 2. * o - 1.; u + o - u * o } }
    match b {
        Blend::Through | Blend::Normal => o,
        Blend::Darken => each(f32::min),
        Blend::Multiply => each(|u, o| u * o),
        Blend::ColorBurn => each(burn),
        Blend::LinearBurn => each(|u, o| (u + o - 1.).max(0.)),
        Blend::Lighten => each(f32::max),
        Blend::Screen => each(|u, o| u + o - u * o),
        Blend::ColorDodge => each(dodge),
        Blend::Add => each(|u, o| (u + o).min(1.)),
        Blend::Overlay => each(|u, o| hard(o, u)),
        Blend::HardLight => each(hard),
        Blend::SoftLight => each(|u, o| if o <= 0.5 { u - (1. - 2. * o) * u * (1. - u) } else { let d = if u <= 0.25 { ((16. * u - 12.) * u + 4.) * u } else { u.sqrt() }; u + (2. * o - 1.) * (d - u) }),
        Blend::VividLight => each(|u, o| if o <= 0.5 { burn(u, 2. * o) } else { dodge(u, 2. * o - 1.) }),
        Blend::Difference => each(|u, o| (u - o).abs()),
        Blend::Exclusion => each(|u, o| u + o - 2. * u * o),
        Blend::Subtract => each(|u, o| (u - o).max(0.)),
        Blend::Divide => each(|u, o| if o <= 0. { 1. } else { (u / o).min(1.) }),
        Blend::Hue => with_lum(with_sat(o, sat(u)), lum(u)),
        Blend::Saturation => with_lum(with_sat(u, sat(o)), lum(u)),
        Blend::Color => with_lum(o, lum(u)),
        Blend::Luminosity => with_lum(u, lum(o)),
    }
}

/// `over` onto `under`, both premultiplied.
pub fn over(under: Px, over: Px) -> Px {
    match over[3] {
        0 => under,
        255 => over,
        a => { let k = 255 - a; [over[0] + mul(under[0], k), over[1] + mul(under[1], k), over[2] + mul(under[2], k), a + mul(under[3], k)] }
    }
}

pub fn scaled(p: Px, by: u8) -> Px { match by { 255 => p, 0 => [0; 4], _ => [mul(p[0], by), mul(p[1], by), mul(p[2], by), mul(p[3], by)] } }

/// One pixel in mode `b`.
pub fn px(b: Blend, u: Px, o: Px) -> Px {
    if o[3] == 0 { return u }
    if matches!(b, Blend::Normal | Blend::Through) || u[3] == 0 { return over(u, o) }
    let (ua, oa) = (u[3] as f32 / 255., o[3] as f32 / 255.);
    let s = |p: Px, a: f32| [p[0] as f32 / 255. / a, p[1] as f32 / 255. / a, p[2] as f32 / 255. / a].map(|v| v.min(1.));
    let m = mix(b, s(u, ua), s(o, oa));
    let a = ua + oa - ua * oa;
    let c = |i: usize| ((o[i] as f32 / 255. * (1. - ua) + u[i] as f32 / 255. * (1. - oa) + m[i] * ua * oa).min(a) * 255. + 0.5) as u8;
    [c(0), c(1), c(2), (a * 255. + 0.5) as u8]
}

/// A row: `o` with `opacity` and, when given, its mask, onto `u`. `atop`: only where `u` already is.
pub fn row(b: Blend, u: &mut [Px], o: &[Px], opacity: u8, mask: Option<&[u8]>, atop: bool) {
    if opacity == 0 { return }
    let plain = matches!(b, Blend::Normal | Blend::Through);
    for i in 0..u.len() {
        let mut s = o[i];
        if s[3] == 0 { continue }
        if opacity != 255 { s = scaled(s, opacity); }
        if let Some(m) = mask { s = scaled(s, m[i]); }
        u[i] = if atop { inside(b, u[i], s) } else if plain { over(u[i], s) } else { px(b, u[i], s) };
    }
}

/// `s` in mode `b` onto `u`, whose alpha stays.
pub fn inside(b: Blend, u: Px, s: Px) -> Px {
    match u[3] {
        0 => u,
        255 => px(b, u, s),
        // on the straight colour, as if `u` were solid, then its alpha back
        a => { let q = crate::tile::straight(u); let c = px(b, [q[0], q[1], q[2], 255], s); crate::tile::premul([c[0], c[1], c[2], a]) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_modes_do_what_they_say() {
        let (grey, red) = ([128, 128, 128, 255], [255, 0, 0, 255]);
        assert_eq!(px(Blend::Normal, grey, red), red);
        assert_eq!(px(Blend::Multiply, grey, red), [128, 0, 0, 255]);
        assert_eq!(px(Blend::Screen, grey, red), [255, 128, 128, 255]);
        assert_eq!(px(Blend::Add, grey, grey), [255, 255, 255, 255]);
        assert_eq!(px(Blend::Difference, red, red), [0, 0, 0, 255]);
        assert_eq!(px(Blend::Darken, grey, red), [128, 0, 0, 255]);
        // a colour's hue on grey keeps the grey: it has no saturation to give
        assert_eq!(px(Blend::Hue, grey, red), grey);
        for b in Blend::ALL { let p = px(b, [10, 20, 30, 90], [40, 20, 10, 120]); assert!(p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3], "{b:?} {p:?}"); }
    }
    #[test]
    fn nothing_under_shows_the_colour_and_nothing_over_changes_nothing() {
        for b in Blend::ALL { assert_eq!(px(b, [0; 4], [50, 60, 70, 80]), [50, 60, 70, 80]); assert_eq!(px(b, [50, 60, 70, 80], [0; 4]), [50, 60, 70, 80]); }
    }
    #[test]
    fn atop_keeps_the_shape() {
        let mut u = [[0, 0, 0, 0], [64, 64, 64, 128], [255, 255, 255, 255]];
        row(Blend::Normal, &mut u, &[[255, 0, 0, 255]; 3], 255, None, true);
        assert_eq!(u, [[0; 4], [128, 0, 0, 128], [255, 0, 0, 255]]);
        let mut v = [[200, 200, 200, 255]];
        row(Blend::Normal, &mut v, &[[0, 0, 0, 255]], 128, Some(&[128]), false);
        assert!((v[0][0] as i32 - 150).abs() <= 1, "{v:?}");
    }
    #[test]
    fn openraster_names_come_back() {
        for b in [Blend::Multiply, Blend::Luminosity, Blend::Add, Blend::VividLight] { assert_eq!(Blend::from_ora(b.ora()), b); }
        assert_eq!(Blend::from_ora("svg:dst-in"), Blend::Normal);
    }
}
