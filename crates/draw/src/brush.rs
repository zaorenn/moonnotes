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
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Grain { #[default] None, Paper, Canvas, Rough }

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
}

impl Default for Brush {
    fn default() -> Self {
        Brush { id: String::new(), name: String::new(), act: Act::Paint, tip: Tip::Round, size: 12., hardness: 1., opacity: 1., flow: 1., spacing: 0.08, round: 1., angle: 0., follow: false, size_min: 1., opacity_min: 1., flow_min: 1., tilt: 0.,
            grain: Grain::None, grain_strength: 0., grain_scale: 1., size_jitter: 0., angle_jitter: 0., scatter: 0., color_jitter: 0., count: 1, smooth: 0.2, taper_in: 0., taper_out: 0., mix: 0., drag: 0.5, edge: 0. }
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
    pub fn builtin() -> Vec<(&'static str, Vec<Brush>)> {
        let b = Brush::preset;
        vec![
            ("pens", vec![
                Brush { size_min: 0.06, smooth: 0.35, taper_in: 1.5, taper_out: 2.5, ..b("g-pen", 14.) },
                Brush { smooth: 0.3, ..b("tech-pen", 6.) },
                Brush { size_min: 0.02, hardness: 0.95, smooth: 0.5, taper_in: 2., taper_out: 4., ..b("brush-pen", 34.) },
                Brush { tip: Tip::Flat, round: 0.22, angle: -40., size_min: 0.7, spacing: 0.03, smooth: 0.3, ..b("calligraphy", 34.) },
                Brush { tip: Tip::Bristle, size_min: 0.25, spacing: 0.03, hardness: 0.9, flow: 0.85, flow_min: 0.35, smooth: 0.3, taper_out: 2., ..b("dry-ink", 48.) },
                Brush { tip: Tip::Pixel, spacing: 0.2, smooth: 0., ..b("pixel", 1.) },
            ]),
            ("pencils", vec![
                Brush { size_min: 0.6, opacity_min: 0.12, hardness: 0.55, flow: 0.55, grain: Grain::Paper, grain_strength: 0.75, tilt: 0.8, smooth: 0.15, ..b("pencil", 9.) },
                Brush { size_min: 0.75, opacity_min: 0.25, hardness: 0.8, flow: 0.8, grain: Grain::Paper, grain_strength: 0.55, smooth: 0.2, ..b("mech-pencil", 4.) },
                Brush { size_min: 0.55, opacity_min: 0.08, hardness: 0.35, flow: 0.4, grain: Grain::Rough, grain_strength: 0.8, tilt: 1., size_jitter: 0.08, ..b("soft-pencil", 26.) },
                Brush { tip: Tip::Flat, round: 0.7, angle_jitter: 0.12, size_min: 0.6, flow: 0.5, flow_min: 0.15, grain: Grain::Rough, grain_strength: 0.95, grain_scale: 1.3, size_jitter: 0.15, ..b("charcoal", 60.) },
                Brush { size_min: 0.8, hardness: 0.75, flow: 0.6, flow_min: 0.25, grain: Grain::Paper, grain_strength: 0.9, grain_scale: 1.7, ..b("crayon", 40.) },
                Brush { size_min: 0.85, hardness: 0.6, flow: 0.35, flow_min: 0.2, grain: Grain::Rough, grain_strength: 0.7, grain_scale: 2., scatter: 0.05, ..b("pastel", 80.) },
            ]),
            ("paint", vec![
                Brush { tip: Tip::Flat, round: 0.45, angle: -30., hardness: 0.95, opacity: 0.55, spacing: 0.04, ..b("marker", 50.) },
                Brush { hardness: 0.55, opacity: 0.6, flow: 0.35, flow_min: 0.2, size_min: 0.35, edge: 0.7, grain: Grain::Paper, grain_strength: 0.25, grain_scale: 2., spacing: 0.06, ..b("watercolor", 90.) },
                Brush { hardness: 0.4, flow: 0.5, flow_min: 0.2, size_min: 0.4, mix: 0.45, drag: 0.6, spacing: 0.06, ..b("wet", 80.) },
                Brush { tip: Tip::Bristle, hardness: 0.9, size_min: 0.5, flow: 0.8, flow_min: 0.4, mix: 0.3, drag: 0.5, spacing: 0.04, color_jitter: 0.05, ..b("oil", 70.) },
                Brush { hardness: 0.88, size_min: 0.4, opacity_min: 0.35, flow: 0.7, grain: Grain::Canvas, grain_strength: 0.2, ..b("gouache", 60.) },
                Brush { hardness: 0., flow: 0.12, flow_min: 0., spacing: 0.07, smooth: 0.1, ..b("airbrush", 220.) },
            ]),
            ("effects", vec![
                Brush { size: 260., hardness: 1., size_jitter: 0.8, scatter: 0.5, count: 24, spacing: 0.12, flow_min: 0.2, smooth: 0., ..b("spray", 260.) },
                Brush { hardness: 0.2, size_jitter: 0.7, scatter: 1.2, count: 2, spacing: 0.7, opacity_min: 0.2, color_jitter: 0.15, flow: 0.8, ..b("sparks", 60.) },
            ]),
            ("blend", vec![
                Brush { act: Act::Smudge, hardness: 0.3, flow: 0.9, flow_min: 0.3, spacing: 0.03, drag: 0.9, ..b("smudge", 60.) },
                Brush { act: Act::Smudge, hardness: 0., flow: 0.6, flow_min: 0.15, spacing: 0.02, drag: 0.6, ..b("soften", 90.) },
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
