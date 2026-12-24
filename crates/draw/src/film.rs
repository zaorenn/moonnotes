//! A drawing's pages as the frames of an animation: how fast, how long each stays, which others
//! show through, and the frames as one moving picture.

use crate::compose::{self, Opts};
use crate::doc::{Doc, Kind, Layer};
use crate::tile::{Pixels, Px, straight};
use serde::{Deserialize, Serialize};
use std::io;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Film {
    /// The pages are frames.
    pub on: bool,
    pub fps: f32,
    /// How many beats each page stays; 1 where nothing is said.
    pub holds: Vec<u32>,
    /// The first page lies under all the others.
    pub ground: bool,
    /// Back and forth instead of round.
    pub bounce: bool,
    /// How many frames before and after show through, and how much.
    pub before: u32,
    pub after: u32,
    pub through: f32,
    /// They show in two colours instead of their own.
    pub tinted: bool,
}
impl Default for Film { fn default() -> Self { Film { on: false, fps: 12., holds: vec![], ground: false, bounce: false, before: 1, after: 1, through: 0.35, tinted: true } } }
impl Film {
    pub fn hold(&self, i: usize) -> u32 { self.holds.get(i).copied().unwrap_or(1).max(1) }
    pub fn set_hold(&mut self, i: usize, n: u32) { while self.holds.len() <= i { self.holds.push(1); } self.holds[i] = n.clamp(1, 48); }
    /// A page was put in at `i`, taken out, or moved.
    pub fn put(&mut self, i: usize, n: u32) { while self.holds.len() < i { self.holds.push(1); } self.holds.insert(i, n.max(1)); }
    pub fn take(&mut self, i: usize) -> u32 { if i < self.holds.len() { self.holds.remove(i) } else { 1 } }
    /// The pages in the order they are shown, once through, and for how many beats.
    pub fn order(&self, pages: usize) -> Vec<(usize, u32)> {
        let from = (self.ground && pages > 1) as usize;
        let mut v: Vec<(usize, u32)> = (from..pages).map(|i| (i, self.hold(i))).collect();
        if self.bounce && v.len() > 2 { let back: Vec<_> = v[1..v.len() - 1].iter().rev().copied().collect(); v.extend(back); }
        v
    }
    /// The page shown `beat` beats after the start of `order`.
    pub fn at(order: &[(usize, u32)], beat: u64) -> usize {
        let all: u64 = order.iter().map(|o| o.1 as u64).sum::<u64>().max(1);
        let mut b = beat % all;
        for (i, n) in order { if b < *n as u64 { return *i } b -= *n as u64; }
        0
    }
}

/// A page with the ground under it.
pub fn whole(doc: &Doc, ground: Option<&Doc>) -> Doc {
    let Some(g) = ground else { return doc.clone() };
    let mut d = doc.clone();
    let mut l = Layer::new(String::new(), Kind::Paint);
    l.pixels = flat(g);
    d.layers.insert(0, Arc::new(l));
    if d.paper.is_none() { d.paper = g.paper; }
    d
}
/// What a page draws, without its paper.
pub fn flat(doc: &Doc) -> Pixels {
    let r = doc.rect();
    let mut p = Pixels::default();
    p.write(&r, &compose::region(doc, &r, Opts { paper: false, drafts: false }));
    p
}
/// The same in one colour, as another frame shows through.
pub fn tinted(p: &Pixels, c: [u8; 3]) -> Pixels {
    use rayon::prelude::*;
    let v: Vec<_> = p.tiles.par_iter().map(|(k, t)| { let mut t = (**t).clone(); for q in &mut t.0 { if q[3] > 0 { let s = straight(*q); let l = (s[0] as f32 * 0.299 + s[1] as f32 * 0.587 + s[2] as f32 * 0.114) / 255.; let m = |c: u8| (c as f32 + (255. - c as f32) * l * 0.75) as u8; *q = crate::tile::premul([m(c[0]), m(c[1]), m(c[2]), q[3]]); } } (*k, Arc::new(t)) }).collect();
    Pixels { tiles: v.into_iter().collect(), blank: p.blank }
}

/// Frames of one size as a moving PNG: every colour, clear places too. Each with its time in ms.
pub fn apng(w: u32, h: u32, frames: &[(Vec<Px>, u32)]) -> io::Result<Vec<u8>> {
    let mut out = vec![];
    let mut e = png::Encoder::new(&mut out, w.max(1), h.max(1));
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.set_animated(frames.len() as u32, 0).map_err(io::Error::other)?;
    let mut w = e.write_header().map_err(io::Error::other)?;
    for (px, ms) in frames {
        w.set_frame_delay((*ms).min(65_535) as u16, 1000).map_err(io::Error::other)?;
        w.write_image_data(&px.iter().flat_map(|p| straight(*p)).collect::<Vec<u8>>()).map_err(io::Error::other)?;
    }
    w.finish().map_err(io::Error::other)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frames_stay_as_long_as_told() {
        let f = Film { holds: vec![9, 1, 3], ground: true, ..Film::default() };
        let o = f.order(4);
        assert_eq!(o, [(1, 1), (2, 3), (3, 1)]);
        assert_eq!((0..6).map(|b| Film::at(&o, b)).collect::<Vec<_>>(), [1, 2, 2, 2, 3, 1]);
        assert_eq!(Film { bounce: true, ..Film::default() }.order(4).iter().map(|o| o.0).collect::<Vec<_>>(), [0, 1, 2, 3, 2, 1]);
    }
    #[test]
    fn a_moving_picture_is_one_other_programs_can_read() {
        let f = |c: Px| (vec![c; 12], 80);
        let b = apng(4, 3, &[f([255, 0, 0, 255]), f([0, 0, 0, 0])]).unwrap();
        let r = png::Decoder::new(io::Cursor::new(&b)).read_info().unwrap();
        assert_eq!(r.info().animation_control().unwrap().num_frames, 2);
    }
}
