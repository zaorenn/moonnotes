//! What the studio remembers from one drawing to the next: the brushes as they were set,
//! the colours, the tools' options. Part of the app's preferences (`settings::Preferences::studio`).

use super::picker::{Accord, Palette, Way};
use super::{Marquee, slot, Tool};
use moon_draw::brush::Brush;
use moon_draw::three::math::{Quat, V3};
use moon_draw::three::rig::Role;
use serde::{Deserialize, Serialize};

/// The brushes and which of them each tool holds (brush, eraser, blend).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kit { pub brushes: Vec<Brush>, pub picked: [String; 3] }
impl Default for Kit {
    fn default() -> Self { Kit { brushes: Brush::builtin().into_iter().flat_map(|(_, v)| v).collect(), picked: ["g-pen".into(), "eraser".into(), "smudge".into()] } }
}
impl Kit {
    pub fn brush(&self, id: &str) -> Option<&Brush> { self.brushes.iter().find(|b| b.id == id) }
    /// Built-in brushes a newer version brought are there too, ones it can't read are not missed.
    pub fn mend(&mut self) {
        let all = Kit::default();
        for b in &all.brushes { if self.brush(&b.id).is_none() { self.brushes.push(b.clone()); } }
        for (i, id) in all.picked.iter().enumerate() { if self.brush(&self.picked[i]).is_none() { self.picked[i] = id.clone(); } }
    }
    /// The brush as it came.
    pub fn original(id: &str) -> Option<Brush> { Kit::default().brushes.into_iter().find(|b| b.id == id) }
    pub fn builtin(id: &str) -> bool { Kit::original(id).is_some() }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StudioPrefs {
    pub kit: Kit,
    pub color: [u8; 3],
    /// The other colour (X changes them over).
    pub back: [u8; 3],
    pub recent: Vec<[u8; 3]>,
    pub marquee: Marquee,
    /// How the colour is chosen, what goes with it, the palettes made and the one shown (own ones first).
    pub way: Way,
    pub accord: Accord,
    pub palettes: Vec<Palette>,
    pub palette: usize,
    /// The bucket and the wand.
    pub tolerance: f32,
    pub gap: f32,
    pub grow: f32,
    pub touching: bool,
    /// They look at every layer, not this one alone.
    pub all_layers: bool,
    /// The pen: −1 soft … 1 firm.
    pub feel: f32,
    /// How heavy it is (0–1): the line follows calmly, a shaky hand draws straight.
    pub weight: f32,
    /// How calmly its pressure follows, ms; the pressure it starts at and the one that is all of it.
    pub press_calm: f32,
    pub press_from: f32,
    pub press_to: f32,
    /// Sizes kept, marked beside the slider.
    pub sizes: Vec<f32>,
    /// Brushes used last.
    pub used: Vec<String>,
    /// Brushes brought in: a set's name and its brushes.
    pub sets: Vec<(String, Vec<String>)>,
    /// The layers and the colour stay open at the right.
    pub pin_layers: bool,
    pub pin_colour: bool,
    /// The sliders stand at the right (for the left hand).
    pub lefty: bool,
    /// A mouse presses harder the slower it goes.
    pub mouse_pressure: bool,
    /// A line held still at its end becomes the shape it was meant to be.
    pub snap: bool,
    /// A finger draws too (else it moves the page).
    pub finger_draws: bool,
    /// A pen was used here once: until then a finger draws.
    pub pen_seen: bool,
    /// Posing: feet stay on the ground when the hips are pulled, joints bend no further than a body's.
    pub pose_feet: bool,
    pub pose_limits: bool,
    /// Poses kept to use again.
    pub poses: Vec<OwnPose>,
}
/// A pose by the body's own parts, so it fits any figure; its shift in hip heights.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnPose { pub name: String, pub parts: Vec<(String, Quat)>, #[serde(default)] pub shift: V3 }
impl OwnPose { pub fn roles(&self) -> Vec<(Role, Quat)> { self.parts.iter().filter_map(|(n, q)| Some((Role::of_name(n)?, *q))).collect() } }
impl Default for StudioPrefs {
    fn default() -> Self {
        StudioPrefs { kit: Kit::default(), color: [24, 24, 32], back: [255; 3], recent: vec![], marquee: Marquee::default(), way: Way::Disc, accord: Accord::Complement, palettes: vec![], palette: 0, tolerance: 0.12, gap: 2., grow: 1., touching: true, all_layers: true, feel: 0., weight: 0.35, press_calm: 25., press_from: 0., press_to: 1., sizes: vec![3., 8., 20., 60.], used: vec![], sets: vec![], pin_layers: false, pin_colour: false, lefty: false, mouse_pressure: true, snap: true, finger_draws: false, pen_seen: false, pose_feet: true, pose_limits: true, poses: vec![] }
    }
}
impl StudioPrefs {
    /// The pressure the brush gets for `p` of the pen's.
    pub fn press(&self, p: f32) -> f32 { if p <= 0. { return 0. } ((p - self.press_from) / (self.press_to - self.press_from).max(0.05)).clamp(0.01, 1.).powf(2f32.powf(self.feel * 1.6)) }
    pub fn pick(&mut self, t: Tool, id: &str) { self.kit.picked[slot(t)] = id.into(); self.used.retain(|u| u != id); self.used.insert(0, id.into()); self.used.truncate(12); }
    /// How the pen moves where `px` canvas pixels are one on the screen.
    pub fn heavy(&self, px: f32) -> moon_draw::stroke::Weight { let w = self.weight.clamp(0., 1.); moon_draw::stroke::Weight { lag: w.powf(1.3) * 140., string: w.powf(1.5) * 36. * px, press: self.press_calm } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    #[test]
    fn a_kit_of_an_older_version_gets_the_new_brushes() {
        let mut k = Kit { brushes: vec![Brush { size: 99., ..Kit::original("g-pen").unwrap() }], picked: ["g-pen".into(), "gone".into(), String::new()] };
        k.mend();
        assert_eq!(k.brushes.len(), Kit::default().brushes.len());
        assert_eq!((k.brush("g-pen").unwrap().size, k.picked[1].as_str(), k.picked[2].as_str()), (99., "eraser", "smudge"));
    }
    #[test]
    fn a_firm_pen_needs_more() {
        let p = |feel| StudioPrefs { feel, ..Default::default() }.press(0.5);
        assert!(p(1.) < 0.3 && p(-1.) > 0.7 && (p(0.) - 0.5).abs() < 1e-6);
        assert_eq!(StudioPrefs { feel: 1., ..Default::default() }.press(1.), 1.);
        // a pen that never gives all it could, and rests at a little
        let q = StudioPrefs { press_from: 0.1, press_to: 0.6, ..Default::default() };
        assert!(q.press(0.6) == 1. && q.press(0.1) <= 0.01 && q.press(0.) == 0.);
    }
    #[test]
    fn they_are_read_back_as_written() {
        let p = StudioPrefs { color: [1, 2, 3], lefty: true, ..Default::default() };
        let s = serde_json::to_string(&p).unwrap();
        assert!(serde_json::from_str::<StudioPrefs>(&s).unwrap() == p);
        assert!(serde_json::from_str::<StudioPrefs>("{}").unwrap() == StudioPrefs::default());
    }
}
