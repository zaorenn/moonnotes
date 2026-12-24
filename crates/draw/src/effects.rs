//! Live layer effects: a layer keeps its own pixels, and these are worked out from them
//! each time a tile of it is drawn again. Each reads a region wider than the tile by
//! [`Effect::margin`], so a tile comes out the same whatever its neighbours do.

use crate::geom::{Rect, turn};
use crate::noise;
use crate::tile::Px;
use serde::{Deserialize, Serialize};

/// A region of colours, premultiplied, 0–1.
pub struct Buf { pub r: Rect, pub px: Vec<[f32; 4]> }
impl Buf {
    pub fn of(r: Rect, px: &[Px]) -> Buf { Buf { r, px: px.iter().map(|p| p.map(|c| c as f32 / 255.)).collect() } }
    /// `r` of it, in 8 bits.
    pub fn cut(&self, r: &Rect) -> Vec<Px> {
        let w = self.r.w() as usize;
        let mut out = Vec::with_capacity((r.w() * r.h()) as usize);
        for y in r.y0..r.y1 {
            let at = (y - self.r.y0) as usize * w + (r.x0 - self.r.x0) as usize;
            out.extend(self.px[at..at + r.w() as usize].iter().map(|p| { let a = p[3].clamp(0., 1.); [q(p[0].min(a)), q(p[1].min(a)), q(p[2].min(a)), q(a)] }));
        }
        out
    }
    fn alpha(&self) -> Vec<f32> { self.px.iter().map(|p| p[3]).collect() }
    fn size(&self) -> (usize, usize) { (self.r.w() as usize, self.r.h() as usize) }
}
fn q(v: f32) -> u8 { (v.clamp(0., 1.) * 255. + 0.5) as u8 }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side { #[default] Outside, Center, Inside }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dots { #[default] Round, Square, Lines, Cross }

/// Colours are straight RGBA; lengths are canvas pixels; strengths 0–1; angles degrees.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "fx", rename_all = "kebab-case")]
pub enum Fx {
    Outline { size: f32, color: Px, side: Side },
    Shadow { angle: f32, far: f32, blur: f32, grow: f32, color: Px },
    InnerShadow { angle: f32, far: f32, blur: f32, color: Px },
    Glow { size: f32, color: Px },
    InnerGlow { size: f32, color: Px },
    Bevel { size: f32, angle: f32, strength: f32 },
    /// Dark goes to one colour, light to another: a sketch in blue under the ink.
    LayerColor { dark: Px, light: Px },
    Overlay { color: Px },
    GradientOverlay { from: Px, to: Px, angle: f32, strength: f32 },
    Blur { radius: f32 },
    MotionBlur { angle: f32, far: f32 },
    /// Comic dots, bigger where darker.
    Tone { size: f32, angle: f32, dots: Dots, color: Px },
    WaterEdge { size: f32, strength: f32 },
    Paper { strength: f32, scale: f32 },
    /// Lines where shades meet: a photo or a 3D figure as a drawing to go over.
    Lines { width: f32, amount: f32, color: Px },
    Adjust { bright: f32, contrast: f32, gamma: f32, hue: f32, sat: f32, warm: f32 },
    Posterize { levels: f32 },
    Invert,
    Threshold { at: f32 },
    Pixelate { size: f32 },
    Shift { far: f32, angle: f32 },
    Noise { amount: f32 },
    /// Printed in four inks, each its own dots.
    ColorTone { size: f32, angle: f32 },
    /// A lit tube: white inside, its colour around it.
    Neon { size: f32, color: Px },
    LongShadow { far: f32, angle: f32, color: Px },
    Emboss { far: f32, angle: f32, strength: f32 },
    /// Light runs over where it is brightest.
    Bloom { size: f32, amount: f32, at: f32 },
    Sharpen { amount: f32, radius: f32 },
    /// Bands slip sideways and the colours part.
    Glitch { far: f32, size: f32, part: f32 },
    Scanlines { size: f32, strength: f32 },
    /// Strokes of paint: each place takes the calmest colour near it.
    OilPaint { radius: f32 },
    Crystal { size: f32 },
    Vignette { strength: f32, color: Px },
    /// Few colours, the ones between them as a pattern of points.
    Dither { levels: f32, size: f32 },
    /// More or less of each colour, in the darks, the middle and the lights together.
    Balance { red: f32, green: f32, blue: f32, dark: f32, light: f32 },
    /// Three points of a curve: what the darks, the middle and the lights become.
    Curves { dark: f32, mid: f32, light: f32 },
    GradientMap { dark: Px, mid: Px, light: Px },
    Ripple { far: f32, size: f32, angle: f32 },
    Rainbow { size: f32, angle: f32, strength: f32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Effect { #[serde(flatten)] pub fx: Fx, #[serde(default = "yes")] pub on: bool }
fn yes() -> bool { true }

const INK: Px = [20, 20, 28, 255];

impl Fx {
    /// One of each, as it is first added, by the name it is saved under.
    pub fn all() -> Vec<Fx> {
        vec![
            Fx::Outline { size: 6., color: [255, 255, 255, 255], side: Side::Outside },
            Fx::Shadow { angle: 45., far: 14., blur: 18., grow: 0., color: [0, 0, 0, 128] },
            Fx::InnerShadow { angle: 45., far: 8., blur: 12., color: [0, 0, 0, 110] },
            Fx::Glow { size: 28., color: [255, 214, 120, 220] },
            Fx::InnerGlow { size: 18., color: [255, 255, 255, 180] },
            Fx::Bevel { size: 12., angle: 225., strength: 0.6 },
            Fx::LayerColor { dark: [43, 127, 255, 255], light: [255, 255, 255, 255] },
            Fx::Overlay { color: [142, 81, 255, 255] },
            Fx::GradientOverlay { from: [142, 81, 255, 255], to: [0, 184, 219, 255], angle: 90., strength: 1. },
            Fx::Blur { radius: 8. },
            Fx::MotionBlur { angle: 0., far: 24. },
            Fx::Tone { size: 10., angle: 45., dots: Dots::Round, color: INK },
            Fx::WaterEdge { size: 6., strength: 0.6 },
            Fx::Paper { strength: 0.5, scale: 1. },
            Fx::Lines { width: 1.5, amount: 0.5, color: INK },
            Fx::Adjust { bright: 0., contrast: 0., gamma: 1., hue: 0., sat: 0., warm: 0. },
            Fx::Posterize { levels: 4. },
            Fx::Invert,
            Fx::Threshold { at: 0.5 },
            Fx::Pixelate { size: 12. },
            Fx::Shift { far: 6., angle: 0. },
            Fx::Noise { amount: 0.25 },
            Fx::ColorTone { size: 9., angle: 0. },
            Fx::Neon { size: 26., color: [255, 60, 190, 255] },
            Fx::LongShadow { far: 70., angle: 45., color: [0, 0, 0, 110] },
            Fx::Emboss { far: 2., angle: 225., strength: 0.6 },
            Fx::Bloom { size: 40., amount: 0.7, at: 0.6 },
            Fx::Sharpen { amount: 0.6, radius: 2. },
            Fx::Glitch { far: 24., size: 14., part: 5. },
            Fx::Scanlines { size: 4., strength: 0.5 },
            Fx::OilPaint { radius: 5. },
            Fx::Crystal { size: 22. },
            Fx::Vignette { strength: 0.6, color: [0, 0, 0, 255] },
            Fx::Dither { levels: 3., size: 2. },
            Fx::Balance { red: 0., green: 0., blue: 0., dark: 0., light: 0. },
            Fx::Curves { dark: 0., mid: 0.5, light: 1. },
            Fx::GradientMap { dark: [40, 18, 90, 255], mid: [236, 84, 120, 255], light: [255, 236, 170, 255] },
            Fx::Ripple { far: 8., size: 60., angle: 0. },
            Fx::Rainbow { size: 300., angle: 20., strength: 0.6 },
        ]
    }
    pub fn name(&self) -> &'static str {
        match self {
            Fx::Outline { .. } => "outline", Fx::Shadow { .. } => "shadow", Fx::InnerShadow { .. } => "inner-shadow", Fx::Glow { .. } => "glow", Fx::InnerGlow { .. } => "inner-glow", Fx::Bevel { .. } => "bevel",
            Fx::LayerColor { .. } => "layer-color", Fx::Overlay { .. } => "overlay", Fx::GradientOverlay { .. } => "gradient-overlay", Fx::Blur { .. } => "blur", Fx::MotionBlur { .. } => "motion-blur", Fx::Tone { .. } => "tone",
            Fx::WaterEdge { .. } => "water-edge", Fx::Paper { .. } => "paper", Fx::Lines { .. } => "lines", Fx::Adjust { .. } => "adjust", Fx::Posterize { .. } => "posterize", Fx::Invert => "invert", Fx::Threshold { .. } => "threshold",
            Fx::Pixelate { .. } => "pixelate", Fx::Shift { .. } => "shift", Fx::Noise { .. } => "noise",
            Fx::ColorTone { .. } => "color-tone", Fx::Neon { .. } => "neon", Fx::LongShadow { .. } => "long-shadow", Fx::Emboss { .. } => "emboss", Fx::Bloom { .. } => "bloom", Fx::Sharpen { .. } => "sharpen", Fx::Glitch { .. } => "glitch",
            Fx::Scanlines { .. } => "scanlines", Fx::OilPaint { .. } => "oil-paint", Fx::Crystal { .. } => "crystal", Fx::Vignette { .. } => "vignette", Fx::Dither { .. } => "dither", Fx::Balance { .. } => "balance", Fx::Curves { .. } => "curves",
            Fx::GradientMap { .. } => "gradient-map", Fx::Ripple { .. } => "ripple", Fx::Rainbow { .. } => "rainbow",
        }
    }
    /// Works pixel by pixel: can sit in a layer that changes everything under it.
    pub fn adjusts(&self) -> bool { matches!(self, Fx::LayerColor { .. } | Fx::Adjust { .. } | Fx::Posterize { .. } | Fx::Invert | Fx::Threshold { .. } | Fx::Tone { .. } | Fx::Paper { .. } | Fx::Noise { .. } | Fx::Overlay { .. } | Fx::GradientOverlay { .. }
        | Fx::ColorTone { .. } | Fx::Scanlines { .. } | Fx::Vignette { .. } | Fx::Dither { .. } | Fx::Balance { .. } | Fx::Curves { .. } | Fx::GradientMap { .. } | Fx::Rainbow { .. }) }
}

fn blur_reach(r: f32) -> f32 { r * 1.7 + 3. }

impl Effect {
    pub fn new(fx: Fx) -> Effect { Effect { fx, on: true } }
    pub fn margin(&self) -> i32 {
        let m = match &self.fx {
            Fx::Outline { size, .. } => size + 2.,
            Fx::Shadow { far, blur, grow, .. } => far.abs() + blur_reach(*blur) + grow.max(0.) + 1.,
            Fx::InnerShadow { far, blur, .. } => far.abs() + blur_reach(*blur),
            Fx::Glow { size, .. } => blur_reach(*size * 0.6) + size * 0.4 + 2.,
            Fx::InnerGlow { size, .. } => blur_reach(*size),
            Fx::Bevel { size, .. } => size + 3.,
            Fx::Blur { radius } => blur_reach(*radius),
            Fx::MotionBlur { far, .. } => far.abs() / 2. + 12.,
            Fx::WaterEdge { size, .. } => size * 3. + 2.,
            Fx::Lines { width, .. } => width * 2. + 2.,
            Fx::Pixelate { size } => size.max(1.) + 1.,
            Fx::Shift { far, .. } => far.abs() + 2.,
            Fx::Neon { size, .. } => blur_reach(*size) + 4.,
            Fx::LongShadow { far, .. } => far.abs() + 10.,
            Fx::Emboss { far, .. } => far.abs() + 2.,
            Fx::Bloom { size, .. } => blur_reach(*size),
            Fx::Sharpen { radius, .. } => blur_reach(*radius),
            Fx::Glitch { far, part, .. } => far.abs() + part.abs() + 2.,
            Fx::OilPaint { radius } => radius.round() + 1.,
            Fx::Crystal { size } => size * 1.6 + 2.,
            Fx::Ripple { far, .. } => far.abs() + 2.,
            _ => 0.,
        };
        m.ceil().clamp(0., 1024.) as i32
    }

    /// Changes `b`; `w` and `h` are the canvas's.
    pub fn apply(&self, b: &mut Buf, w: f32, h: f32) {
        let (bw, bh) = b.size();
        let at = |i: usize| ((b.r.x0 + (i % bw) as i32) as f32 + 0.5, (b.r.y0 + (i / bw) as i32) as f32 + 0.5);
        match &self.fx {
            Fx::Outline { size, color, side } => {
                let d = distance(&b.alpha(), bw, bh);
                let (lo, hi) = match side { Side::Outside => (f32::NEG_INFINITY, *size), Side::Center => (-size / 2., size / 2.), Side::Inside => (-size, 0.) };
                for (p, d) in b.px.iter_mut().zip(d) {
                    let outer = (hi - d + 0.5).clamp(0., 1.);
                    let inner = if lo.is_finite() { (d - lo + 0.5).clamp(0., 1.) } else { 1. };
                    let ink = tint(color, outer * inner);
                    // outside goes under the drawing, the others over it
                    *p = if *side == Side::Outside { over(ink, *p) } else { over(*p, ink) };
                }
            }
            Fx::Shadow { angle, far, blur, grow, color } => {
                let mut a = b.alpha();
                if *grow > 0. { a = distance(&a, bw, bh).into_iter().map(|d| (grow - d + 0.5).clamp(0., 1.)).collect(); }
                blur_plane(&mut a, bw, bh, *blur);
                let (dx, dy) = turn(*far, 0., angle.to_radians());
                for (i, p) in b.px.iter_mut().enumerate() { *p = over(tint(color, sample(&a, bw, bh, (i % bw) as f32 - dx, (i / bw) as f32 - dy)), *p); }
            }
            Fx::InnerShadow { angle, far, blur, color } => {
                let mut a: Vec<f32> = b.px.iter().map(|p| 1. - p[3]).collect();
                blur_plane(&mut a, bw, bh, *blur);
                let (dx, dy) = turn(*far, 0., angle.to_radians());
                for (i, p) in b.px.iter_mut().enumerate() { *p = atop(*p, tint(color, sample(&a, bw, bh, (i % bw) as f32 - dx, (i / bw) as f32 - dy))); }
            }
            Fx::Glow { size, color } => {
                let mut a: Vec<f32> = distance(&b.alpha(), bw, bh).into_iter().map(|d| (size * 0.4 - d + 0.5).clamp(0., 1.)).collect();
                blur_plane(&mut a, bw, bh, size * 0.6);
                for (p, a) in b.px.iter_mut().zip(a) { *p = over(tint(color, a), *p); }
            }
            Fx::InnerGlow { size, color } => {
                let mut a: Vec<f32> = b.px.iter().map(|p| 1. - p[3]).collect();
                blur_plane(&mut a, bw, bh, *size);
                for (p, a) in b.px.iter_mut().zip(a) { *p = atop(*p, tint(color, (a * 1.6).min(1.))); }
            }
            Fx::Bevel { size, angle, strength } => {
                let mut z: Vec<f32> = distance(&b.alpha(), bw, bh).into_iter().map(|d| { let t = (-d / size.max(1.)).clamp(0., 1.); (t * (2. - t)).sqrt() }).collect();
                blur_plane(&mut z, bw, bh, 1.5);
                let (lx, ly) = turn(1., 0., angle.to_radians());
                for i in 0..b.px.len() {
                    let (x, y) = (i % bw, i / bw);
                    let g = |x: usize, y: usize| z[y.min(bh - 1) * bw + x.min(bw - 1)];
                    let (dx, dy) = (g(x + 1, y) - g(x.saturating_sub(1), y), g(x, y + 1) - g(x, y.saturating_sub(1)));
                    let l = -(dx * lx + dy * ly) * size.max(1.) * 0.35 * strength;
                    b.px[i] = atop(b.px[i], if l < 0. { let k = (-l).min(1.); [0., 0., 0., k] } else { let k = l.min(1.); [k; 4] });
                }
            }
            Fx::LayerColor { dark, light } => each(b, |c| { let l = luma(c); std::array::from_fn(|i| dark[i] as f32 / 255. * (1. - l) + light[i] as f32 / 255. * l) }),
            Fx::Overlay { color } => { let k = color[3] as f32 / 255.; each(b, |c| std::array::from_fn(|i| c[i] * (1. - k) + color[i] as f32 / 255. * k)) }
            Fx::GradientOverlay { from, to, angle, strength } => {
                let g = crate::doc::Gradient { from: *from, to: *to, angle: *angle, round: false };
                let (r, px) = (b.r, &mut b.px);
                for (i, p) in px.iter_mut().enumerate() {
                    if p[3] <= 0. { continue }
                    let c = g.at((r.x0 + (i % bw) as i32) as f32 + 0.5, (r.y0 + (i / bw) as i32) as f32 + 0.5, w, h);
                    *p = atop(*p, tint(&c, *strength));
                }
            }
            Fx::Blur { radius } => blur_all(b, *radius),
            Fx::MotionBlur { angle, far } => {
                // twice as long with every pass: a line of 200 px is eight passes, not 200 looks a pixel
                let n = (far.abs().ceil() as usize).clamp(1, 1024).next_power_of_two();
                let (dx, dy) = turn(far / n as f32, 0., angle.to_radians());
                let (mut reach, mut off) = (1, -(n as f32 - 1.) / 2.);
                while reach <= n / 2 || off != 0. {
                    let k = if reach <= n / 2 { reach as f32 } else { 0. };
                    b.px = (0..b.px.len()).map(|i| {
                        let (x, y) = ((i % bw) as f32 + dx * off, (i / bw) as f32 + dy * off);
                        let (p, q) = (sample4(&b.px, bw, bh, x, y), sample4(&b.px, bw, bh, x + dx * k, y + dy * k));
                        std::array::from_fn(|j| (p[j] + q[j]) / 2.)
                    }).collect();
                    (reach, off) = (reach * 2, 0.);
                }
            }
            Fx::Tone { size, angle, dots, color } => {
                let (c, r) = (size.max(2.), angle.to_radians());
                for i in 0..b.px.len() {
                    let p = b.px[i];
                    if p[3] <= 0. { continue }
                    let ink = (p[3] - luma([p[0], p[1], p[2]])).clamp(0., 1.);
                    let (x, y) = at(i);
                    let (u, v) = turn(x, y, r);
                    let (u, v) = ((u / c).rem_euclid(1.) - 0.5, (v / c).rem_euclid(1.) - 0.5);
                    // how much of the cell is inked equals how dark it is
                    let d = match dots {
                        Dots::Round if ink <= 0.5 => (ink / std::f32::consts::PI).sqrt() - (u * u + v * v).sqrt(),
                        Dots::Round => { let (u, v) = (0.5 - u.abs(), 0.5 - v.abs()); (u * u + v * v).sqrt() - ((1. - ink) / std::f32::consts::PI).sqrt() }
                        Dots::Square => ink.sqrt() / 2. - u.abs().max(v.abs()),
                        Dots::Lines => ink / 2. - v.abs(),
                        Dots::Cross => { let k = 1. - (1. - ink).sqrt(); (k / 2. - v.abs()).max(k / 2. - u.abs()) }
                    };
                    let a = if ink <= 0.004 { 0. } else if ink >= 0.996 { 1. } else { (d * c + 0.5).clamp(0., 1.) };
                    b.px[i] = tint(color, a);
                }
            }
            Fx::WaterEdge { size, strength } => {
                let d = distance(&b.alpha(), bw, bh);
                for (p, d) in b.px.iter_mut().zip(d) {
                    if p[3] <= 0. { continue }
                    let k = (d.min(0.) / size.max(0.5)).exp() * strength;
                    let a = (p[3] * (1. + k * 0.35)).min(1.);
                    let g = a / p[3] * (1. - k * 0.55);
                    *p = [p[0] * g, p[1] * g, p[2] * g, a];
                }
            }
            Fx::Paper { strength, scale } => {
                let s = noise::paper();
                for i in 0..b.px.len() { if b.px[i][3] > 0. { let (x, y) = at(i); let k = 1. - strength * noise::at(s, x / scale.max(0.1), y / scale.max(0.1)); b.px[i] = b.px[i].map(|v| v * k); } }
            }
            Fx::Lines { width, amount, color } => {
                // on white, so the drawing's own edge counts too
                let mut l: Vec<f32> = b.px.iter().map(|p| luma([p[0], p[1], p[2]]) + 1. - p[3]).collect();
                blur_plane(&mut l, bw, bh, width * 0.8);
                let g = |x: i32, y: i32| l[(y.clamp(0, bh as i32 - 1) as usize) * bw + x.clamp(0, bw as i32 - 1) as usize];
                let s = (width.max(1.)).round() as i32;
                let cut = (1. - amount).clamp(0.02, 1.) * 0.5;
                b.px = (0..bw * bh).map(|i| {
                    let (x, y) = ((i % bw) as i32, (i / bw) as i32);
                    let dx = g(x + s, y - s) + 2. * g(x + s, y) + g(x + s, y + s) - g(x - s, y - s) - 2. * g(x - s, y) - g(x - s, y + s);
                    let dy = g(x - s, y + s) + 2. * g(x, y + s) + g(x + s, y + s) - g(x - s, y - s) - 2. * g(x, y - s) - g(x + s, y - s);
                    let m = (dx * dx + dy * dy).sqrt() / 4.;
                    tint(color, ((m - cut * 0.5) / (cut * 0.5).max(0.01)).clamp(0., 1.))
                }).collect();
            }
            Fx::Adjust { bright, contrast, gamma, hue, sat, warm } => {
                let k = if *contrast >= 0. { 1. + contrast * 2. } else { 1. + contrast };
                let g = 1. / gamma.clamp(0.1, 10.);
                each(b, |c| {
                    let c = c.map(|v| ((v.max(0.).powf(g) - 0.5) * k + 0.5 + bright).clamp(0., 1.));
                    let c = [c[0] + warm * 0.18, c[1] + warm * 0.03, c[2] - warm * 0.18].map(|v| v.clamp(0., 1.));
                    if *hue == 0. && *sat == 0. { return c }
                    let (h, s, l) = hsl(c);
                    rgb((h + hue / 360.).rem_euclid(1.), (s * (1. + sat)).clamp(0., 1.), l)
                });
            }
            Fx::Posterize { levels } => { let n = levels.round().clamp(2., 64.) - 1.; each(b, |c| c.map(|v| (v * n).round() / n)) }
            Fx::Invert => each(b, |c| c.map(|v| 1. - v)),
            Fx::Threshold { at } => each(b, |c| if luma(c) >= *at { [1.; 3] } else { [0.; 3] }),
            Fx::Pixelate { size } => {
                let s = size.round().max(1.) as i32;
                let src = std::mem::take(&mut b.px);
                let r = b.r;
                let mut out = vec![[0f32; 4]; src.len()];
                for cy in r.y0.div_euclid(s)..=(r.y1 - 1).div_euclid(s) {
                    for cx in r.x0.div_euclid(s)..=(r.x1 - 1).div_euclid(s) {
                        let c = Rect::sized(cx * s, cy * s, s, s).and(&r);
                        let mut sum = [0f32; 4];
                        for y in c.y0..c.y1 { for x in c.x0..c.x1 { let p = src[(y - r.y0) as usize * bw + (x - r.x0) as usize]; for j in 0..4 { sum[j] += p[j]; } } }
                        let n = (c.w() * c.h()).max(1) as f32;
                        for y in c.y0..c.y1 { for x in c.x0..c.x1 { out[(y - r.y0) as usize * bw + (x - r.x0) as usize] = sum.map(|v| v / n); } }
                    }
                }
                b.px = out;
            }
            Fx::Shift { far, angle } => {
                let (dx, dy) = turn(*far, 0., angle.to_radians());
                let src = std::mem::take(&mut b.px);
                b.px = (0..src.len()).map(|i| {
                    let (x, y) = ((i % bw) as f32, (i / bw) as f32);
                    let (r, g, c) = (sample4(&src, bw, bh, x - dx, y - dy), src[i], sample4(&src, bw, bh, x + dx, y + dy));
                    [r[0], g[1], c[2], r[3].max(g[3]).max(c[3])]
                }).collect();
            }
            Fx::Noise { amount } => {
                let r = b.r;
                for (i, p) in b.px.iter_mut().enumerate() {
                    if p[3] <= 0. { continue }
                    let n = (noise::hash(r.x0 + (i % bw) as i32, r.y0 + (i / bw) as i32, 77) - 0.5) * amount * p[3];
                    let a = p[3];
                    for c in &mut p[..3] { *c = (*c + n).clamp(0., a); }
                }
            }
            Fx::ColorTone { size, angle } => {
                let c = size.max(2.);
                for i in 0..b.px.len() {
                    let p = b.px[i];
                    if p[3] <= 0. { continue }
                    let (x, y) = at(i);
                    let s = [p[0] / p[3], p[1] / p[3], p[2] / p[3]];
                    let k = 1. - s[0].max(s[1]).max(s[2]);
                    let ink = |v: f32, turned: f32| {
                        let (u, v2) = turn(x, y, (angle + turned).to_radians());
                        let (u, v2) = ((u / c).rem_euclid(1.) - 0.5, (v2 / c).rem_euclid(1.) - 0.5);
                        if v <= 0.01 { return 0. }
                        let d = if v <= 0.5 { (v / std::f32::consts::PI).sqrt() - u.hypot(v2) } else { (0.5 - u.abs()).hypot(0.5 - v2.abs()) - ((1. - v) / std::f32::consts::PI).sqrt() };
                        (d * c + 0.5).clamp(0., 1.)
                    };
                    let part = |v: f32| if k >= 0.999 { 0. } else { (1. - v - k) / (1. - k) };
                    let (cy, ma, ye, kk) = (ink(part(s[0]), 15.), ink(part(s[1]), 75.), ink(part(s[2]), 0.), ink(k, 45.));
                    let a = p[3];
                    b.px[i] = [(1. - cy) * (1. - kk) * a, (1. - ma) * (1. - kk) * a, (1. - ye) * (1. - kk) * a, a];
                }
            }
            Fx::Neon { size, color } => {
                let a = b.alpha();
                let mut wide = a.clone();
                let mut near = a.clone();
                blur_plane(&mut wide, bw, bh, *size);
                blur_plane(&mut near, bw, bh, size * 0.3);
                for (i, p) in b.px.iter_mut().enumerate() {
                    let halo = (wide[i] * 0.75 + near[i] * 0.75).min(1.);
                    // white where it is thickest, its colour at the rim
                    let core = tint(color, a[i]);
                    let white = (near[i] * near[i] * 1.35 - 0.12).clamp(0., 1.) * a[i];
                    *p = over(over(tint(color, halo), core), [white; 4]);
                }
            }
            Fx::LongShadow { far, angle, color } => {
                let a = b.alpha();
                let (dx, dy) = turn(1., 0., angle.to_radians());
                let n = far.abs().ceil() as usize;
                let (dx, dy) = (dx * far.signum(), dy * far.signum());
                // the first few pixels looked at one by one, from there twice as far with every pass
                let mut reach = n.min(8);
                let mut m: Vec<f32> = (0..a.len()).map(|i| (1..=reach).fold(0f32, |m, k| if m > 0.999 { m } else { m.max(sample(&a, bw, bh, (i % bw) as f32 - dx * k as f32, (i / bw) as f32 - dy * k as f32)) })).collect();
                while reach < n {
                    let k = reach.min(n - reach);
                    m = (0..m.len()).map(|i| if m[i] > 0.999 { m[i] } else { m[i].max(sample(&m, bw, bh, (i % bw) as f32 - dx * k as f32, (i / bw) as f32 - dy * k as f32)) }).collect();
                    reach += k;
                }
                for (p, m) in b.px.iter_mut().zip(m) { if p[3] < 0.999 { *p = over(tint(color, m), *p); } }
            }
            Fx::Emboss { far, angle, strength } => {
                let l: Vec<f32> = b.px.iter().map(|p| luma([p[0], p[1], p[2]])).collect();
                let (dx, dy) = turn(*far, 0., angle.to_radians());
                for (i, p) in b.px.iter_mut().enumerate() {
                    if p[3] <= 0. { continue }
                    let (x, y) = ((i % bw) as f32, (i / bw) as f32);
                    let d = (sample(&l, bw, bh, x - dx, y - dy) - sample(&l, bw, bh, x + dx, y + dy)) * strength * 1.5;
                    let a = p[3];
                    for c in &mut p[..3] { *c = (*c + d * a).clamp(0., a); }
                }
            }
            Fx::Bloom { size, amount, at } => {
                let mut lit = Buf { r: b.r, px: b.px.iter().map(|p| { let l = if p[3] > 0. { luma([p[0], p[1], p[2]]) / p[3] } else { 0. }; let k = ((l - at) / (1. - at).max(0.02)).clamp(0., 1.); p.map(|v| v * k) }).collect() };
                blur_all(&mut lit, *size);
                for (p, q) in b.px.iter_mut().zip(&lit.px) { let s = q.map(|v| (v * amount * 1.6).min(1.)); *p = std::array::from_fn(|i| p[i] + s[i] - p[i] * s[i]); let a = p[3]; for c in &mut p[..3] { *c = c.min(a); } }
            }
            Fx::Sharpen { amount, radius } => {
                let mut soft = Buf { r: b.r, px: b.px.clone() };
                blur_all(&mut soft, *radius);
                for (p, q) in b.px.iter_mut().zip(&soft.px) { let a = p[3]; for i in 0..3 { p[i] = (p[i] + (p[i] - q[i]) * amount * 2.5).clamp(0., a); } }
            }
            Fx::Glitch { far, size, part } => {
                let src = std::mem::take(&mut b.px);
                let r = b.r;
                b.px = (0..src.len()).map(|i| {
                    let (x, y) = ((i % bw) as f32, (i / bw) as f32);
                    let band = ((r.y0 + (i / bw) as i32) as f32 / size.max(1.)).floor() as i32;
                    // most bands stay; bands come in groups
                    let go = noise::hash(band / 3, 1, 61) > 0.45 && noise::hash(band, 2, 62) > 0.4;
                    let by = if go { (noise::hash(band, 3, 63) - 0.5) * 2. * far } else { 0. };
                    let (p, g, q) = (sample4(&src, bw, bh, x - by - part, y), sample4(&src, bw, bh, x - by, y), sample4(&src, bw, bh, x - by + part, y));
                    [p[0], g[1], q[2], p[3].max(g[3]).max(q[3])]
                }).collect();
            }
            Fx::Scanlines { size, strength } => {
                for i in 0..b.px.len() { let (_, y) = at(i); let k = 1. - strength * (0.5 - 0.5 * (y / size.max(1.) * std::f32::consts::TAU).cos()); let p = b.px[i]; b.px[i] = [p[0] * k, p[1] * k, p[2] * k, p[3]]; }
            }
            Fx::OilPaint { radius } => {
                // four quarters around each place; the one that varies least gives its mean
                let q = radius.round().clamp(1., 16.) as usize;
                let (w1, h1) = (bw + 1, bh + 1);
                let mut sum = vec![[0f64; 5]; w1 * h1];
                for y in 0..bh { let mut run = [0f64; 5]; for x in 0..bw { let p = b.px[y * bw + x]; let l = luma([p[0], p[1], p[2]]) as f64; for j in 0..4 { run[j] += p[j] as f64; } run[4] += l * l; for j in 0..5 { sum[(y + 1) * w1 + x + 1][j] = sum[y * w1 + x + 1][j] + run[j]; } } }
                for y in 0..bh { for x in 0..bw {
                    let mut best = (f64::MAX, b.px[y * bw + x]);
                    for (ox, oy) in [(0, 0), (q, 0), (0, q), (q, q)] {
                        let (x1, y1) = ((x + ox + 1).min(bw), (y + oy + 1).min(bh));
                        let (x0, y0) = ((x + ox).saturating_sub(q), (y + oy).saturating_sub(q));
                        let n = ((x1 - x0) * (y1 - y0)) as f64;
                        let s: [f64; 5] = std::array::from_fn(|j| sum[y1 * w1 + x1][j] - sum[y0 * w1 + x1][j] - sum[y1 * w1 + x0][j] + sum[y0 * w1 + x0][j]);
                        let m = [s[0] / n, s[1] / n, s[2] / n, s[3] / n];
                        let l = m[0] * 0.299 + m[1] * 0.587 + m[2] * 0.114;
                        let v = s[4] / n - l * l;
                        if v < best.0 - 1e-9 { best = (v, m.map(|v| v as f32)); }
                    }
                    b.px[y * bw + x] = best.1;
                } }
            }
            Fx::Crystal { size } => {
                let s = size.max(3.);
                let src = std::mem::take(&mut b.px);
                let r = b.r;
                b.px = (0..src.len()).map(|i| {
                    let (x, y) = at(i);
                    let (cx, cy) = ((x / s).floor() as i32, (y / s).floor() as i32);
                    let mut best = (f32::MAX, 0., 0.);
                    for j in -1..=1 { for k in -1..=1 { let (gx, gy) = (cx + k, cy + j); let (px, py) = ((gx as f32 + 0.15 + 0.7 * noise::hash(gx, gy, 71)) * s, (gy as f32 + 0.15 + 0.7 * noise::hash(gx, gy, 72)) * s); let d = (px - x).hypot(py - y); if d < best.0 { best = (d, px, py); } } }
                    let (px, py) = ((best.1.floor() as i32 - r.x0).clamp(0, bw as i32 - 1) as usize, (best.2.floor() as i32 - r.y0).clamp(0, bh as i32 - 1) as usize);
                    src[py * bw + px]
                }).collect();
            }
            Fx::Vignette { strength, color } => {
                for i in 0..b.px.len() { let (x, y) = at(i); let d = ((x / w - 0.5) * 2.).hypot((y / h - 0.5) * 2.) / std::f32::consts::SQRT_2; let t = ((d - 0.35) / 0.65).clamp(0., 1.); b.px[i] = atop(b.px[i], tint(color, t * t * (3. - 2. * t) * strength)); }
            }
            Fx::Dither { levels, size } => {
                const M: [[f32; 4]; 4] = [[0., 8., 2., 10.], [12., 4., 14., 6.], [3., 11., 1., 9.], [15., 7., 13., 5.]];
                let n = levels.round().clamp(2., 32.) - 1.;
                let s = size.max(1.);
                for i in 0..b.px.len() {
                    let p = b.px[i];
                    if p[3] <= 0. { continue }
                    let (x, y) = at(i);
                    let t = (M[((y / s).floor() as i32).rem_euclid(4) as usize][((x / s).floor() as i32).rem_euclid(4) as usize] + 0.5) / 16.;
                    let a = p[3];
                    let f = |c: f32| ((c / a * n + t).floor() / n).clamp(0., 1.) * a;
                    b.px[i] = [f(p[0]), f(p[1]), f(p[2]), a];
                }
            }
            Fx::Balance { red, green, blue, dark, light } => {
                let by = [*red, *green, *blue];
                each(b, |c| {
                    let l = luma(c);
                    let bell = 1. - (2. * l - 1.).powi(2) * 0.6;
                    std::array::from_fn(|i| (c[i] + by[i] * 0.35 * bell + dark * 0.3 * (1. - l).powi(2) + light * 0.3 * l * l).clamp(0., 1.))
                })
            }
            Fx::Curves { dark, mid, light } => {
                // a smooth way through the three
                let (d, m, l) = (*dark, *mid, *light);
                let f = move |x: f32| { let (p, q, r) = (2. * (x - 0.5) * (x - 1.), 4. * x * (1. - x), 2. * x * (x - 0.5)); (d * p + m * q + l * r).clamp(0., 1.) };
                each(b, |c| c.map(|v| f(v.clamp(0., 1.))))
            }
            Fx::GradientMap { dark, mid, light } => each(b, |c| { let l = luma(c).clamp(0., 1.); let (a, z, t) = if l < 0.5 { (dark, mid, l * 2.) } else { (mid, light, l * 2. - 1.) }; std::array::from_fn(|i| (a[i] as f32 * (1. - t) + z[i] as f32 * t) / 255.) }),
            Fx::Ripple { far, size, angle } => {
                let (dx, dy) = turn(1., 0., angle.to_radians());
                let k = std::f32::consts::TAU / size.max(2.);
                let src = std::mem::take(&mut b.px);
                b.px = (0..src.len()).map(|i| { let (x, y) = at(i); let s = ((x * dx + y * dy) * k).sin() * far; sample4(&src, bw, bh, (i % bw) as f32 - dy * s, (i / bw) as f32 + dx * s) }).collect();
            }
            Fx::Rainbow { size, angle, strength } => {
                let (dx, dy) = turn(1., 0., angle.to_radians());
                for i in 0..b.px.len() { if b.px[i][3] > 0. { let (x, y) = at(i); let c = rgb(((x * dx + y * dy) / size.max(2.)).rem_euclid(1.), 0.95, 0.6); let k = *strength; b.px[i] = atop(b.px[i], [c[0] * k, c[1] * k, c[2] * k, k]); } }
            }
        }
    }
}

fn tint(c: &Px, k: f32) -> [f32; 4] { let a = c[3] as f32 / 255. * k; [c[0] as f32 / 255. * a, c[1] as f32 / 255. * a, c[2] as f32 / 255. * a, a] }
/// `o` over `u`.
fn over(u: [f32; 4], o: [f32; 4]) -> [f32; 4] { let k = 1. - o[3]; std::array::from_fn(|i| o[i] + u[i] * k) }
/// `o` over `u`, only where `u` is.
fn atop(u: [f32; 4], o: [f32; 4]) -> [f32; 4] { let k = 1. - o[3]; [o[0] * u[3] + u[0] * k, o[1] * u[3] + u[1] * k, o[2] * u[3] + u[2] * k, u[3]] }
fn luma(c: [f32; 3]) -> f32 { c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114 }
/// On the straight colours; the alpha stays.
fn each(b: &mut Buf, f: impl Fn([f32; 3]) -> [f32; 3]) {
    for p in &mut b.px { let a = p[3]; if a > 0. { let c = f([p[0] / a, p[1] / a, p[2] / a]); *p = [c[0] * a, c[1] * a, c[2] * a, a]; } }
}
pub fn hsl(c: [f32; 3]) -> (f32, f32, f32) {
    let (x, n) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let (l, d) = ((x + n) / 2., x - n);
    if d <= 1e-6 { return (0., 0., l) }
    let s = if l > 0.5 { d / (2. - x - n) } else { d / (x + n) };
    let h = if x == c[0] { (c[1] - c[2]) / d + if c[1] < c[2] { 6. } else { 0. } } else if x == c[1] { (c[2] - c[0]) / d + 2. } else { (c[0] - c[1]) / d + 4. };
    (h / 6., s, l)
}
pub fn rgb(h: f32, s: f32, l: f32) -> [f32; 3] {
    let q = if l < 0.5 { l * (1. + s) } else { l + s - l * s };
    let p = 2. * l - q;
    let f = |t: f32| { let t = t.rem_euclid(1.); if t < 1. / 6. { p + (q - p) * 6. * t } else if t < 0.5 { q } else if t < 2. / 3. { p + (q - p) * (2. / 3. - t) * 6. } else { p } };
    [f(h + 1. / 3.), f(h), f(h - 1. / 3.)]
}

fn sample(a: &[f32], w: usize, h: usize, x: f32, y: f32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let g = |x: i32, y: i32| a[(y.clamp(0, h as i32 - 1) as usize) * w + x.clamp(0, w as i32 - 1) as usize];
    let (x0, y0) = (x0 as i32, y0 as i32);
    let (p, q) = (g(x0, y0) * (1. - fx) + g(x0 + 1, y0) * fx, g(x0, y0 + 1) * (1. - fx) + g(x0 + 1, y0 + 1) * fx);
    p + (q - p) * fy
}
fn sample4(a: &[[f32; 4]], w: usize, h: usize, x: f32, y: f32) -> [f32; 4] {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let g = |x: i32, y: i32| a[(y.clamp(0, h as i32 - 1) as usize) * w + x.clamp(0, w as i32 - 1) as usize];
    let (x0, y0) = (x0 as i32, y0 as i32);
    let (p, q, r, s) = (g(x0, y0), g(x0 + 1, y0), g(x0, y0 + 1), g(x0 + 1, y0 + 1));
    std::array::from_fn(|i| { let (u, v) = (p[i] + (q[i] - p[i]) * fx, r[i] + (s[i] - r[i]) * fx); u + (v - u) * fy })
}

/// Three boxes make a bell curve; `radius` is twice its sigma.
fn boxes(radius: f32) -> [usize; 3] {
    let s = (radius / 2.).max(0.);
    let ideal = (s * s * 4. + 1.).sqrt();
    let mut lo = ideal as usize;
    if lo.is_multiple_of(2) { lo = lo.saturating_sub(1); }
    let lo = lo.max(1);
    let m = ((12. * s * s - 3. * (lo * lo) as f32 - 12. * lo as f32 - 9.) / (-4. * lo as f32 - 4.)).round().clamp(0., 3.) as usize;
    std::array::from_fn(|i| if i < m { lo / 2 } else { lo.div_ceil(2) })
}
fn box_line(from: &[f32], to: &mut [f32], r: usize) {
    let (n, k) = (from.len(), 1. / (2 * r + 1) as f32);
    let g = |i: i64| from[i.clamp(0, n as i64 - 1) as usize];
    let mut s: f32 = (-(r as i64)..=r as i64).map(g).sum();
    for i in 0..n { to[i] = s * k; s += g(i as i64 + r as i64 + 1) - g(i as i64 - r as i64); }
}
pub fn blur_plane(a: &mut [f32], w: usize, h: usize, radius: f32) {
    if radius < 0.1 { return }
    let bs = boxes(radius);
    let (mut x, mut y) = (vec![0f32; w.max(h)], vec![0f32; w.max(h)]);
    let mut line = |get: &mut dyn FnMut(usize) -> usize, n: usize| {
        for i in 0..n { x[i] = a[get(i)]; }
        for r in bs { if r > 0 { box_line(&x[..n], &mut y[..n], r); std::mem::swap(&mut x, &mut y); } }
        for i in 0..n { a[get(i)] = x[i]; }
    };
    for r in 0..h { line(&mut |i| r * w + i, w); }
    for c in 0..w { line(&mut |i| i * w + c, h); }
}
fn blur_all(b: &mut Buf, radius: f32) {
    let (w, h) = b.size();
    for c in 0..4 {
        let mut a: Vec<f32> = b.px.iter().map(|p| p[c]).collect();
        blur_plane(&mut a, w, h, radius);
        for (p, v) in b.px.iter_mut().zip(a) { p[c] = v; }
    }
}

/// How far each pixel is from the edge of what `alpha` covers: under 0 inside. The exact distance
/// transform (Felzenszwalb & Huttenlocher) to the nearest covered (or uncovered) pixel, whose own
/// share says where in it the edge runs.
pub fn distance(alpha: &[f32], w: usize, h: usize) -> Vec<f32> {
    let out = nearest(alpha, w, h, |a| a > 0.004);
    let inn = nearest(alpha, w, h, |a| a < 0.996);
    (0..w * h).map(|i| {
        let far = |s: u32| { let s = s as usize; ((i % w) as f32 - (s % w) as f32).hypot((i / w) as f32 - (s / w) as f32) };
        // nothing covered at all, or everything: far from any edge
        if out[i] == u32::MAX { return 1e6 }
        if inn[i] == u32::MAX { return -1e6 }
        if alpha[i] <= 0.004 { far(out[i]) + 0.5 - alpha[out[i] as usize] } else { -(far(inn[i]) + alpha[inn[i] as usize] - 0.5) }
    }).collect()
}
/// The nearest pixel that is a seed, for each.
fn nearest(alpha: &[f32], w: usize, h: usize, seed: impl Fn(f32) -> bool) -> Vec<u32> {
    // down each column first, then along the rows over what the columns found
    let mut row = vec![u32::MAX; w * h];
    for x in 0..w {
        let mut last = u32::MAX;
        for y in 0..h { if seed(alpha[y * w + x]) { last = y as u32; } row[y * w + x] = last; }
        last = u32::MAX;
        for y in (0..h).rev() {
            if seed(alpha[y * w + x]) { last = y as u32; }
            let r = row[y * w + x];
            if last != u32::MAX && (r == u32::MAX || last - (y as u32) < y as u32 - r) { row[y * w + x] = last; }
        }
    }
    let mut out = vec![u32::MAX; w * h];
    let (mut v, mut z) = (vec![0usize; w], vec![0f32; w + 1]);
    for y in 0..h {
        let line = &row[y * w..(y + 1) * w];
        let f = |x: usize| { let d = line[x] as f32 - y as f32; d * d };
        let mut n = 0usize;
        for x in (0..w).filter(|x| line[*x] != u32::MAX) {
            loop {
                if n == 0 { v[0] = x; z[0] = f32::NEG_INFINITY; n = 1; break }
                let r = v[n - 1];
                let s = (f(x) - f(r) + (x * x) as f32 - (r * r) as f32) / (2 * (x - r)) as f32;
                if s <= z[n - 1] { n -= 1; continue }
                v[n] = x; z[n] = s; n += 1;
                break;
            }
        }
        if n == 0 { continue }
        let mut k = 0;
        for x in 0..w { while k + 1 < n && z[k + 1] < x as f32 { k += 1; } out[y * w + x] = line[v[k]] * w as u32 + v[k] as u32; }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A 20 px square in the middle of 80.
    fn square() -> Buf {
        let r = Rect::new(0, 0, 80, 80);
        Buf { r, px: (0..6400).map(|i| if (30..50).contains(&(i % 80)) && (30..50).contains(&(i / 80)) { [1., 0., 0., 1.] } else { [0.; 4] }).collect() }
    }
    fn at(b: &Buf, x: usize, y: usize) -> [f32; 4] { b.px[y * 80 + x] }
    #[test]
    fn distances_are_whole_and_signed() {
        let b = square();
        let d = distance(&b.alpha(), 80, 80);
        assert_eq!(d[40 * 80 + 25], 4.5);
        assert!((d[26 * 80 + 27] - 4.5).abs() < 1e-4);
        assert_eq!(d[40 * 80 + 32], -2.5);
        // an edge in the middle of a pixel is there, not at its side
        let half = distance(&[0., 0., 0.5, 1., 1.], 5, 1);
        assert_eq!(half, [2., 1., 0., -1., -2.]);
        assert!(distance(&[0.; 4], 2, 2).iter().all(|d| *d > 1e5) && distance(&[1.; 4], 2, 2).iter().all(|d| *d < -1e5));
    }
    #[test]
    fn an_outline_is_as_wide_as_asked() {
        let mut b = square();
        Effect::new(Fx::Outline { size: 4., color: [0, 0, 255, 255], side: Side::Outside }).apply(&mut b, 80., 80.);
        assert_eq!(at(&b, 27, 40), [0., 0., 1., 1.]);
        assert_eq!(at(&b, 24, 40), [0.; 4]);
        assert_eq!(at(&b, 40, 40), [1., 0., 0., 1.]);
        let mut b = square();
        Effect::new(Fx::Outline { size: 4., color: [0, 0, 255, 255], side: Side::Inside }).apply(&mut b, 80., 80.);
        assert_eq!(at(&b, 31, 40), [0., 0., 1., 1.]);
        assert_eq!(at(&b, 40, 40), [1., 0., 0., 1.]);
        assert_eq!(at(&b, 28, 40), [0.; 4]);
    }
    #[test]
    fn a_shadow_falls_where_it_points_and_under() {
        let mut b = square();
        Effect::new(Fx::Shadow { angle: 0., far: 10., blur: 0., grow: 0., color: [0, 0, 0, 255] }).apply(&mut b, 80., 80.);
        assert_eq!(at(&b, 55, 40), [0., 0., 0., 1.]);
        assert_eq!(at(&b, 45, 40), [1., 0., 0., 1.]);
        assert_eq!(at(&b, 25, 40), [0.; 4]);
    }
    #[test]
    fn a_blur_keeps_the_amount_and_its_reach() {
        let mut a = square().alpha();
        blur_plane(&mut a, 80, 80, 10.);
        assert!((a.iter().sum::<f32>() - 400.).abs() < 1., "{}", a.iter().sum::<f32>());
        assert_eq!(a[40 * 80 + 30 - blur_reach(10.).ceil() as usize], 0.);
    }
    /// The same tile whether it is worked out from a wide region or just its margin.
    #[test]
    fn every_effect_needs_no_more_than_its_margin() {
        let canvas = |x: i32, y: i32| -> Px { if (x - 200).pow(2) + (y - 200).pow(2) < 90 * 90 { let g = (x * 7 + y * 3).rem_euclid(200) as u8; [g, 120, 200 - g, 255] } else { [0; 4] } };
        let region = |r: Rect| Buf::of(r, &(0..r.w() * r.h()).map(|i| canvas(r.x0 + i % r.w(), r.y0 + i / r.w())).collect::<Vec<_>>());
        let tile = Rect::new(120, 120, 180, 170);
        for fx in Fx::all() {
            let e = Effect::new(fx);
            let (mut near, mut wide) = (region(tile.grow(e.margin())), region(tile.grow(e.margin() + 40)));
            e.apply(&mut near, 400., 400.);
            e.apply(&mut wide, 400., 400.);
            let worst = near.cut(&tile).iter().zip(wide.cut(&tile)).flat_map(|(a, b)| (0..4).map(move |i| (a[i] as i32 - b[i] as i32).abs())).max().unwrap();
            assert!(worst <= 2, "{} {worst}", e.fx.name());
        }
    }
    #[test]
    fn tone_inks_as_much_as_it_is_dark() {
        for (dots, grey) in [(Dots::Round, 0.75), (Dots::Round, 0.3), (Dots::Square, 0.5), (Dots::Lines, 0.5), (Dots::Cross, 0.5)] {
            let mut b = Buf { r: Rect::new(0, 0, 200, 200), px: vec![[grey, grey, grey, 1.]; 40_000] };
            Effect::new(Fx::Tone { size: 10., angle: 30., dots, color: [0, 0, 0, 255] }).apply(&mut b, 200., 200.);
            let ink = b.px.iter().map(|p| p[3]).sum::<f32>() / 40_000.;
            assert!((ink - (1. - grey)).abs() < 0.05, "{dots:?} {grey} {ink}");
        }
    }
    #[test]
    fn a_file_keeps_an_effect() {
        for fx in Fx::all() {
            let e = Effect { fx, on: false };
            let s = serde_json::to_string(&e).unwrap();
            assert!(s.contains(e.fx.name()), "{s}");
            assert_eq!(serde_json::from_str::<Effect>(&s).unwrap(), e);
        }
        let (h, s, l) = hsl([0.2, 0.6, 0.9]);
        assert!(rgb(h, s, l).iter().zip([0.2, 0.6, 0.9]).all(|(a, b)| (a - b).abs() < 1e-4));
    }
}
