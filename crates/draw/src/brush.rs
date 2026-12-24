//! What a brush is, and the ones there are to begin with.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Act {
    #[default]
    Paint,
    Erase,
    /// Drags along what is already there.
    Smudge,
    Blur,
    /// These move the pixels themselves: along with the hand, apart, together, around.
    Push,
    Swell,
    Pinch,
    Twirl,
}
impl Act { pub fn bends(self) -> bool { matches!(self, Act::Push | Act::Swell | Act::Pinch | Act::Twirl) } }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tip {
    #[default]
    Round,
    Flat,
    /// Round, with the streaks of its hairs along the stroke.
    Bristle,
    /// Whole pixels, no soft edge.
    Pixel,
    /// An uneven patch, each its own.
    Blob,
    /// A soft, torn puff.
    Cloud,
    Leaf,
    Star,
    /// A bubble.
    Ring,
    Snow,
    /// A tuft of blades.
    Grass,
    Heart,
    /// Side by side lines.
    Hatch,
    /// A picture (`Brush::picture`, `crate::stamp`).
    Picture,
}
impl Tip { pub const ALL: [Tip; 14] = [Tip::Round, Tip::Flat, Tip::Bristle, Tip::Pixel, Tip::Blob, Tip::Cloud, Tip::Leaf, Tip::Star, Tip::Ring, Tip::Snow, Tip::Grass, Tip::Heart, Tip::Hatch, Tip::Picture]; }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Grain { #[default] None, Paper, Canvas, Rough, /** Printed dots: the more colour, the larger. */ Dots, /** Printed lines. */ Lines, /** Specks. */ Speckle, /** Long fibres. */ Wood }
impl Grain { pub const ALL: [Grain; 8] = [Grain::None, Grain::Paper, Grain::Canvas, Grain::Rough, Grain::Dots, Grain::Lines, Grain::Speckle, Grain::Wood]; }

/// Lengths are canvas pixels, the rest 0–1 unless said.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Brush {
    pub id: String,
    /// The user's own name for it; built-in ones are named by the app.
    pub name: String,
    pub act: Act,
    pub tip: Tip,
    /// Across.
    pub size: f32,
    pub hardness: f32,
    pub opacity: f32,
    /// How much of its colour one dab leaves; 1 never builds up.
    pub flow: f32,
    /// Between dabs, of the size.
    pub spacing: f32,
    /// How high the tip is for its width.
    pub round: f32,
    /// Degrees.
    pub angle: f32,
    /// The tip turns with the stroke.
    pub follow: bool,
    /// What is left of each with no pressure at all; 1: pressure doesn't change it.
    pub size_min: f32,
    pub opacity_min: f32,
    pub flow_min: f32,
    /// How much laying the pen down widens and lightens the mark.
    pub tilt: f32,
    pub grain: Grain,
    pub grain_strength: f32,
    pub grain_scale: f32,
    /// Chance: in size, turn, place (of the size), colour.
    pub size_jitter: f32,
    pub angle_jitter: f32,
    pub scatter: f32,
    pub color_jitter: f32,
    pub count: u32,
    /// How calmly the line follows the hand.
    pub smooth: f32,
    /// Thin ends, in sizes.
    pub taper_in: f32,
    pub taper_out: f32,
    /// How much of the colour under it goes into the paint.
    pub mix: f32,
    /// How far a smudge or mixed colour is carried.
    pub drag: f32,
    /// Colour gathering at the rim, as watercolour dries.
    pub edge: f32,
    /// How the stroke goes onto what is under it (light that adds up, a marker that darkens).
    pub mode: crate::blend::Blend,
    /// The tip's picture, by its name in `crate::stamp`.
    pub picture: String,
}

impl Default for Brush {
    fn default() -> Self {
        Brush { id: String::new(), name: String::new(), act: Act::Paint, tip: Tip::Round, size: 12., hardness: 1., opacity: 1., flow: 1., spacing: 0.08, round: 1., angle: 0., follow: false, size_min: 1., opacity_min: 1., flow_min: 1., tilt: 0.,
            grain: Grain::None, grain_strength: 0., grain_scale: 1., size_jitter: 0., angle_jitter: 0., scatter: 0., color_jitter: 0., count: 1, smooth: 0.2, taper_in: 0., taper_out: 0., mix: 0., drag: 0.5, edge: 0., mode: crate::blend::Blend::Normal, picture: String::new() }
    }
}

pub const SIZES: (f32, f32) = (0.5, 1000.);

impl Brush {
    fn preset(id: &str, size: f32) -> Brush { Brush { id: id.into(), size, ..Brush::default() } }
    /// Laid straight onto the pixels dab by dab instead of gathered into one stroke.
    pub fn direct(&self) -> bool { matches!(self.act, Act::Smudge | Act::Blur) || self.act.bends() || (self.act == Act::Paint && (self.mix > 0. || self.color_jitter > 0.)) }
    /// A line of one solid shape: drawn as such, without dabs.
    pub fn solid(&self) -> bool {
        self.tip == Tip::Round && self.hardness >= 0.9 && self.flow >= 0.999 && self.flow_min >= 0.999 && self.round >= 0.999 && self.tilt == 0. && self.size_jitter == 0. && self.scatter == 0. && self.count <= 1 && !self.direct()
    }
    /// The sets, in the order they are offered.
    pub fn builtin() -> Vec<(&'static str, Vec<Brush>)> {
        use crate::blend::Blend;
        let b = Brush::preset;
        vec![
            ("sketch", vec![
                Brush { size_min: 0.6, opacity_min: 0.12, hardness: 0.55, flow: 0.55, grain: Grain::Paper, grain_strength: 0.75, tilt: 0.8, smooth: 0.15, ..b("pencil", 9.) },
                Brush { size_min: 0.75, opacity_min: 0.25, hardness: 0.8, flow: 0.8, grain: Grain::Paper, grain_strength: 0.55, smooth: 0.2, ..b("mech-pencil", 4.) },
                Brush { size_min: 0.55, opacity_min: 0.08, hardness: 0.35, flow: 0.4, grain: Grain::Rough, grain_strength: 0.8, tilt: 1., size_jitter: 0.08, ..b("soft-pencil", 26.) },
                Brush { size_min: 0.7, opacity_min: 0.08, opacity: 0.6, hardness: 0.8, flow: 0.45, grain: Grain::Paper, grain_strength: 0.6, smooth: 0.2, ..b("hard-pencil", 5.) },
                Brush { size_min: 0.55, opacity_min: 0.1, opacity: 0.75, hardness: 0.6, flow: 0.5, grain: Grain::Paper, grain_strength: 0.6, tilt: 0.7, smooth: 0.2, mode: Blend::Multiply, ..b("blue-pencil", 10.) },
                Brush { tip: Tip::Flat, round: 0.4, size_min: 0.7, opacity_min: 0.05, opacity: 0.8, flow: 0.18, grain: Grain::Paper, grain_strength: 0.85, angle_jitter: 0.05, spacing: 0.05, ..b("shader-pencil", 90.) },
                Brush { size_min: 0.6, opacity_min: 0.2, hardness: 0.6, flow: 0.5, grain: Grain::Paper, grain_strength: 0.85, grain_scale: 1.2, tilt: 0.6, ..b("colour-pencil", 14.) },
            ]),
            ("charcoal", vec![
                Brush { tip: Tip::Flat, round: 0.7, angle_jitter: 0.12, size_min: 0.6, flow: 0.5, flow_min: 0.15, grain: Grain::Rough, grain_strength: 0.95, grain_scale: 1.3, size_jitter: 0.15, ..b("charcoal", 60.) },
                Brush { tip: Tip::Blob, angle_jitter: 1., size_min: 0.5, hardness: 0.6, flow: 0.4, flow_min: 0.12, grain: Grain::Rough, grain_strength: 0.8, spacing: 0.06, ..b("willow", 34.) },
                Brush { tip: Tip::Flat, round: 0.55, follow: true, size_min: 0.75, flow: 0.55, flow_min: 0.2, grain: Grain::Canvas, grain_strength: 0.85, ..b("conte", 46.) },
                Brush { size_min: 0.8, hardness: 0.75, flow: 0.6, flow_min: 0.25, grain: Grain::Paper, grain_strength: 0.9, grain_scale: 1.7, ..b("crayon", 40.) },
                Brush { size_min: 0.85, hardness: 0.6, flow: 0.35, flow_min: 0.2, grain: Grain::Rough, grain_strength: 0.7, grain_scale: 2., scatter: 0.05, ..b("pastel", 80.) },
                Brush { tip: Tip::Blob, angle_jitter: 1., size_min: 0.75, flow: 0.6, flow_min: 0.3, grain: Grain::Paper, grain_strength: 0.8, grain_scale: 2.4, spacing: 0.05, ..b("oil-pastel", 56.) },
                Brush { tip: Tip::Flat, round: 0.8, angle_jitter: 0.2, size_min: 0.8, flow: 0.45, flow_min: 0.2, grain: Grain::Speckle, grain_strength: 0.85, grain_scale: 1.4, ..b("chalk", 50.) },
            ]),
            ("ink", vec![
                Brush { size_min: 0.06, smooth: 0.35, taper_in: 1.5, taper_out: 2.5, ..b("g-pen", 14.) },
                Brush { smooth: 0.3, ..b("tech-pen", 6.) },
                Brush { size_min: 0.02, hardness: 0.95, smooth: 0.5, taper_in: 2., taper_out: 4., ..b("brush-pen", 34.) },
                Brush { size_min: 0.35, smooth: 0.6, taper_in: 1., taper_out: 1.5, ..b("studio-pen", 12.) },
                Brush { smooth: 0.4, ..b("fine-liner", 4.) },
                Brush { size_min: 0.8, smooth: 0.35, taper_out: 0.6, ..b("gel-pen", 7.) },
                Brush { size_min: 0.75, opacity_min: 0.35, hardness: 0.85, flow: 0.7, grain: Grain::Paper, grain_strength: 0.35, smooth: 0.25, ..b("ballpoint", 4.) },
                Brush { size_min: 0.12, smooth: 0.85, taper_in: 2.5, taper_out: 3.5, ..b("syrup", 20.) },
                Brush { tip: Tip::Bristle, size_min: 0.25, spacing: 0.03, hardness: 0.9, flow: 0.85, flow_min: 0.35, smooth: 0.3, taper_out: 2., ..b("dry-ink", 48.) },
                Brush { tip: Tip::Blob, angle_jitter: 1., size_min: 0.15, spacing: 0.05, smooth: 0.3, taper_in: 1., taper_out: 1.5, ..b("rough-ink", 18.) },
                Brush { size_min: 0.3, hardness: 0.6, flow: 0.5, flow_min: 0.3, edge: 0.35, spacing: 0.05, smooth: 0.35, grain: Grain::Paper, grain_strength: 0.2, ..b("ink-bleed", 22.) },
            ]),
            ("letter", vec![
                Brush { tip: Tip::Flat, round: 0.22, angle: -40., size_min: 0.7, spacing: 0.03, smooth: 0.3, ..b("calligraphy", 34.) },
                Brush { smooth: 0.8, ..b("monoline", 12.) },
                Brush { size_min: 0.1, smooth: 0.75, taper_in: 0.8, taper_out: 0.8, ..b("script", 30.) },
                Brush { tip: Tip::Flat, round: 0.12, angle: -30., spacing: 0.02, smooth: 0.5, ..b("broad-nib", 44.) },
                Brush { tip: Tip::Flat, round: 0.28, angle: -45., spacing: 0.02, smooth: 0.4, ..b("blackletter", 50.) },
                Brush { size_min: 0.8, hardness: 0.85, flow: 0.7, grain: Grain::Speckle, grain_strength: 0.75, smooth: 0.6, ..b("chalk-letter", 40.) },
                Brush { tip: Tip::Bristle, size_min: 0.2, flow: 0.95, flow_min: 0.5, spacing: 0.02, smooth: 0.7, taper_out: 1.5, ..b("wet-letter", 44.) },
            ]),
            ("marker", vec![
                Brush { tip: Tip::Flat, round: 0.45, angle: -30., hardness: 0.95, opacity: 0.55, spacing: 0.04, ..b("marker", 50.) },
                Brush { opacity: 0.45, hardness: 0.95, smooth: 0.3, mode: Blend::Multiply, ..b("copic", 60.) },
                Brush { tip: Tip::Flat, round: 0.4, angle: 90., opacity: 0.5, spacing: 0.03, smooth: 0.5, mode: Blend::Multiply, ..b("highlighter", 46.) },
                Brush { size_min: 0.7, hardness: 0.85, opacity: 0.9, flow: 0.8, spacing: 0.05, grain: Grain::Paper, grain_strength: 0.2, smooth: 0.3, ..b("felt-tip", 14.) },
                Brush { tip: Tip::Bristle, size_min: 0.85, flow: 0.7, flow_min: 0.4, opacity: 0.85, spacing: 0.03, ..b("dry-marker", 54.) },
                Brush { tip: Tip::Flat, round: 0.35, angle: 25., smooth: 0.35, spacing: 0.02, ..b("chisel", 40.) },
            ]),
            ("water", vec![
                Brush { hardness: 0.55, opacity: 0.6, flow: 0.35, flow_min: 0.2, size_min: 0.35, edge: 0.7, grain: Grain::Paper, grain_strength: 0.25, grain_scale: 2., spacing: 0.06, ..b("watercolor", 90.) },
                Brush { hardness: 0.4, flow: 0.5, flow_min: 0.2, size_min: 0.4, mix: 0.45, drag: 0.6, spacing: 0.06, ..b("wet", 80.) },
                Brush { hardness: 0.5, opacity: 0.35, flow: 0.4, edge: 0.6, grain: Grain::Paper, grain_strength: 0.3, grain_scale: 3., spacing: 0.05, mode: Blend::Multiply, ..b("wash", 280.) },
                Brush { hardness: 0.75, opacity: 0.75, flow: 0.5, flow_min: 0.25, size_min: 0.1, edge: 0.6, spacing: 0.05, smooth: 0.35, taper_out: 1.5, ..b("water-detail", 18.) },
                Brush { hardness: 0.5, opacity: 0.6, flow: 0.35, size_min: 0.5, edge: 0.6, grain: Grain::Speckle, grain_strength: 0.45, grain_scale: 1.5, spacing: 0.06, ..b("granulated", 110.) },
                Brush { tip: Tip::Cloud, angle_jitter: 1., hardness: 0.6, opacity: 0.5, flow: 0.4, edge: 0.9, spacing: 0.25, scatter: 0.15, size_jitter: 0.4, ..b("water-bloom", 150.) },
                Brush { tip: Tip::Blob, angle_jitter: 1., size_jitter: 0.9, scatter: 0.9, count: 3, spacing: 0.5, opacity: 0.6, flow: 0.7, edge: 0.7, ..b("water-drops", 120.) },
            ]),
            ("paint", vec![
                Brush { tip: Tip::Bristle, hardness: 0.9, size_min: 0.5, flow: 0.8, flow_min: 0.4, mix: 0.3, drag: 0.5, spacing: 0.04, color_jitter: 0.05, ..b("oil", 70.) },
                Brush { hardness: 0.88, size_min: 0.4, opacity_min: 0.35, flow: 0.7, grain: Grain::Canvas, grain_strength: 0.2, ..b("gouache", 60.) },
                Brush { hardness: 0.92, size_min: 0.25, opacity_min: 0.2, flow: 0.8, spacing: 0.04, ..b("round-brush", 50.) },
                Brush { tip: Tip::Flat, round: 0.3, follow: true, angle: 90., size_min: 0.7, opacity_min: 0.2, flow: 0.7, spacing: 0.03, ..b("flat-brush", 80.) },
                Brush { tip: Tip::Bristle, size_min: 0.55, flow: 0.95, flow_min: 0.55, spacing: 0.03, grain: Grain::Canvas, grain_strength: 0.35, ..b("acrylic", 74.) },
                Brush { tip: Tip::Bristle, size_min: 0.6, flow: 0.5, flow_min: 0.15, spacing: 0.03, grain: Grain::Canvas, grain_strength: 0.6, ..b("dry-brush", 100.) },
                Brush { tip: Tip::Bristle, size_min: 0.7, flow: 1., flow_min: 0.7, mix: 0.15, drag: 0.4, color_jitter: 0.14, spacing: 0.04, ..b("impasto", 76.) },
                Brush { tip: Tip::Flat, round: 0.16, follow: true, angle: 90., flow: 0.9, mix: 0.55, drag: 0.85, spacing: 0.03, ..b("palette-knife", 110.) },
                Brush { tip: Tip::Blob, angle_jitter: 0.4, size_min: 0.4, flow: 0.45, flow_min: 0.2, mix: 0.35, drag: 0.7, spacing: 0.06, grain: Grain::Canvas, grain_strength: 0.3, ..b("old-master", 90.) },
                Brush { hardness: 0.7, size_min: 0.7, flow: 0.4, flow_min: 0.2, grain: Grain::Rough, grain_strength: 0.6, grain_scale: 2.5, ..b("fresco", 120.) },
            ]),
            ("air", vec![
                Brush { hardness: 0., flow: 0.12, flow_min: 0., spacing: 0.07, smooth: 0.1, ..b("airbrush", 220.) },
                Brush { hardness: 0., size_min: 0.5, opacity_min: 0.1, flow: 0.4, spacing: 0.05, ..b("soft-brush", 120.) },
                Brush { hardness: 0.5, flow: 0.18, flow_min: 0., spacing: 0.06, ..b("medium-air", 120.) },
                Brush { hardness: 0.88, flow: 0.25, flow_min: 0., spacing: 0.05, ..b("hard-air", 120.) },
                Brush { hardness: 0., flow: 0.2, flow_min: 0., spacing: 0.06, grain: Grain::Speckle, grain_strength: 0.8, ..b("grain-air", 220.) },
            ]),
            ("spray", vec![
                Brush { hardness: 1., size_jitter: 0.8, scatter: 0.5, count: 24, spacing: 0.12, flow_min: 0.2, smooth: 0., ..b("spray", 260.) },
                Brush { hardness: 1., size_jitter: 0.95, scatter: 0.4, count: 40, spacing: 0.1, flow_min: 0.2, smooth: 0., ..b("fine-spray", 160.) },
                Brush { hardness: 0.35, flow: 0.35, flow_min: 0.1, spacing: 0.05, grain: Grain::Speckle, grain_strength: 0.5, smooth: 0.3, ..b("fat-cap", 160.) },
                Brush { tip: Tip::Blob, angle_jitter: 1., size_jitter: 0.95, scatter: 1.4, count: 4, spacing: 0.4, smooth: 0., ..b("splatter", 90.) },
                Brush { tip: Tip::Blob, angle_jitter: 1., size_jitter: 0.85, scatter: 2.4, count: 3, spacing: 0.8, smooth: 0., ..b("drips", 30.) },
            ]),
            ("texture", vec![
                Brush { tip: Tip::Blob, angle_jitter: 1., hardness: 0.6, flow: 0.4, spacing: 0.15, grain: Grain::Rough, grain_strength: 0.95, grain_scale: 2.6, ..b("concrete", 240.) },
                Brush { tip: Tip::Flat, round: 0.7, flow: 0.6, spacing: 0.06, grain: Grain::Wood, grain_strength: 0.9, grain_scale: 1.6, ..b("wood", 220.) },
                Brush { hardness: 0.8, flow: 0.6, spacing: 0.06, grain: Grain::Canvas, grain_strength: 0.95, grain_scale: 1.6, ..b("linen", 220.) },
                Brush { tip: Tip::Cloud, angle_jitter: 1., hardness: 0.95, size_jitter: 0.3, scatter: 0.3, flow: 0.7, spacing: 0.35, grain: Grain::Rough, grain_strength: 0.6, ..b("sponge", 150.) },
                Brush { hardness: 0.5, flow: 0.5, spacing: 0.08, grain: Grain::Speckle, grain_strength: 1., grain_scale: 1.2, ..b("grit", 200.) },
                Brush { tip: Tip::Grass, follow: true, angle: 90., angle_jitter: 0.08, size_jitter: 0.4, scatter: 0.25, spacing: 0.16, flow: 0.8, flow_min: 0.4, ..b("fur", 60.) },
                Brush { tip: Tip::Bristle, size_min: 0.15, flow: 0.55, flow_min: 0.3, spacing: 0.03, smooth: 0.6, taper_in: 3., taper_out: 5., ..b("hair", 36.) },
            ]),
            ("comic", vec![
                Brush { hardness: 1., flow: 1., opacity_min: 0.25, spacing: 0.08, grain: Grain::Dots, grain_strength: 1., opacity: 1., ..b("screentone", 160.) },
                Brush { hardness: 1., flow: 1., opacity_min: 0.25, spacing: 0.08, grain: Grain::Lines, grain_strength: 1., ..b("tone-lines", 160.) },
                Brush { hardness: 0., flow: 0.35, flow_min: 0.1, spacing: 0.05, grain: Grain::Dots, grain_strength: 1., ..b("tone-soft", 260.) },
                Brush { tip: Tip::Hatch, angle: -45., spacing: 0.5, flow: 1., smooth: 0.1, ..b("hatching", 60.) },
                Brush { tip: Tip::Hatch, angle: 45., angle_jitter: 0.5, spacing: 0.4, size_jitter: 0.2, smooth: 0.1, ..b("cross-hatch", 60.) },
                Brush { size_min: 0.4, smooth: 0.7, taper_in: 0.5, taper_out: 20., ..b("speed-line", 10.) },
                Brush { tip: Tip::Pixel, spacing: 0.2, smooth: 0., ..b("pixel", 1.) },
            ]),
            ("nature", vec![
                Brush { tip: Tip::Cloud, angle_jitter: 1., hardness: 0.3, size_jitter: 0.5, scatter: 0.35, flow: 0.22, flow_min: 0.08, spacing: 0.14, ..b("clouds", 260.) },
                Brush { tip: Tip::Cloud, angle_jitter: 1., hardness: 0.1, size_jitter: 0.4, scatter: 0.2, flow: 0.12, flow_min: 0.03, spacing: 0.1, ..b("smoke", 160.) },
                Brush { tip: Tip::Leaf, angle_jitter: 1., size_jitter: 0.55, scatter: 1.1, count: 2, spacing: 0.6, color_jitter: 0.12, smooth: 0.1, ..b("leaves", 46.) },
                Brush { tip: Tip::Blob, angle_jitter: 1., size_jitter: 0.7, scatter: 1.6, count: 4, spacing: 0.4, color_jitter: 0.1, smooth: 0.1, ..b("foliage", 30.) },
                Brush { tip: Tip::Grass, angle_jitter: 0.06, size_jitter: 0.5, scatter: 0.2, spacing: 0.3, color_jitter: 0.08, smooth: 0.1, ..b("grass", 70.) },
                Brush { tip: Tip::Snow, angle_jitter: 1., size_jitter: 0.75, scatter: 2.6, count: 2, spacing: 1.2, smooth: 0., ..b("snow", 26.) },
                Brush { tip: Tip::Flat, round: 0.03, angle: 72., size_jitter: 0.6, scatter: 2., count: 2, spacing: 0.8, opacity: 0.7, smooth: 0., ..b("rain", 60.) },
                Brush { tip: Tip::Ring, angle_jitter: 0.02, size_jitter: 0.8, scatter: 1.6, spacing: 1., smooth: 0., ..b("bubbles", 60.) },
            ]),
            ("light", vec![
                Brush { hardness: 0.25, size_min: 0.3, flow: 0.75, spacing: 0.04, smooth: 0.4, taper_out: 1.5, mode: Blend::Add, ..b("glow-pen", 26.) },
                Brush { hardness: 0., flow: 0.12, flow_min: 0., spacing: 0.06, mode: Blend::Add, ..b("light-soft", 240.) },
                Brush { hardness: 0.1, flow: 1., spacing: 0.03, smooth: 0.6, mode: Blend::Screen, ..b("neon", 30.) },
                Brush { hardness: 0.2, size_jitter: 0.7, scatter: 1.2, count: 2, spacing: 0.7, opacity_min: 0.2, color_jitter: 0.15, flow: 0.8, ..b("sparks", 60.) },
                Brush { tip: Tip::Star, angle_jitter: 0.2, size_jitter: 0.8, scatter: 2., spacing: 1.1, smooth: 0., mode: Blend::Add, ..b("stars", 34.) },
                Brush { tip: Tip::Heart, angle_jitter: 0.12, size_jitter: 0.6, scatter: 1.6, spacing: 1.1, smooth: 0., ..b("hearts", 34.) },
                Brush { tip: Tip::Ring, size_jitter: 0.6, scatter: 1.5, spacing: 1.1, opacity: 0.4, smooth: 0., mode: Blend::Add, ..b("bokeh", 130.) },
            ]),
            ("blend", vec![
                Brush { act: Act::Smudge, hardness: 0.3, flow: 0.9, flow_min: 0.3, spacing: 0.03, drag: 0.9, ..b("smudge", 60.) },
                Brush { act: Act::Smudge, hardness: 0., flow: 0.6, flow_min: 0.15, spacing: 0.02, drag: 0.6, ..b("soften", 90.) },
                Brush { act: Act::Smudge, tip: Tip::Bristle, hardness: 0.6, flow: 0.9, flow_min: 0.4, spacing: 0.03, drag: 0.92, ..b("bristle-smudge", 70.) },
                Brush { act: Act::Blur, hardness: 0.2, flow: 0.9, flow_min: 0.2, spacing: 0.1, ..b("blur", 80.) },
            ]),
            ("liquify", vec![
                Brush { act: Act::Push, hardness: 0., flow_min: 0.2, spacing: 0.04, smooth: 0.1, ..b("push", 160.) },
                Brush { act: Act::Swell, hardness: 0., flow: 0.5, flow_min: 0.1, spacing: 0.06, smooth: 0.1, ..b("swell", 160.) },
                Brush { act: Act::Pinch, hardness: 0., flow: 0.5, flow_min: 0.1, spacing: 0.06, smooth: 0.1, ..b("pinch", 160.) },
                Brush { act: Act::Twirl, hardness: 0., flow: 0.5, flow_min: 0.1, spacing: 0.06, smooth: 0.1, ..b("twirl", 200.) },
            ]),
            ("erasers", vec![
                Brush { act: Act::Erase, size_min: 0.4, ..b("eraser", 40.) },
                Brush { act: Act::Erase, hardness: 0.1, flow: 0.35, flow_min: 0.05, spacing: 0.07, ..b("soft-eraser", 120.) },
                Brush { act: Act::Erase, hardness: 0.5, flow: 0.4, flow_min: 0.1, grain: Grain::Rough, grain_strength: 0.8, ..b("kneaded", 70.) },
            ]),
        ]
    }
    pub fn named(id: &str) -> Option<Brush> { Brush::builtin().into_iter().flat_map(|(_, v)| v).find(|b| b.id == id) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presets_have_names_of_their_own_and_are_kept_in_files() {
        let all: Vec<Brush> = Brush::builtin().into_iter().flat_map(|(_, v)| v).collect();
        let ids: std::collections::HashSet<_> = all.iter().map(|b| b.id.clone()).collect();
        assert_eq!(ids.len(), all.len());
        for b in &all { assert_eq!(&serde_json::from_str::<Brush>(&serde_json::to_string(b).unwrap()).unwrap(), b); }
        // a brush of an older version keeps what it says and takes the rest as usual
        assert_eq!(serde_json::from_str::<Brush>(r#"{"id":"x","size":3}"#).unwrap(), Brush { id: "x".into(), size: 3., ..Brush::default() });
        assert!(Brush::named("tech-pen").unwrap().solid() && !Brush::named("pencil").unwrap().solid());
    }
}
