//! Pictures as brush tips: how much each place lays down. Kept by name for the whole program, since
//! a brush is a handful of numbers and a tip can be a million of them.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// Square, each level half the one before, so a small brush doesn't miss what lies between.
pub struct Stamp { levels: Vec<(usize, Vec<u8>)> }
pub const MOST: usize = 512;

impl Stamp {
    /// `a`: 0 nothing – 255 all; brought into a square, its middle in the middle.
    pub fn new(w: usize, h: usize, a: &[u8]) -> Option<Stamp> {
        if w == 0 || h == 0 || a.len() < w * h { return None }
        let long = w.max(h);
        let n = long.min(MOST).max(1);
        let k = long as f32 / n as f32;
        let (ox, oy) = ((long - w) as f32 / 2., (long - h) as f32 / 2.);
        let mut top = vec![0u8; n * n];
        for y in 0..n { for x in 0..n {
            // the mean of what one cell covers
            let (x0, x1) = ((x as f32 * k - ox).floor(), ((x + 1) as f32 * k - ox).ceil());
            let (y0, y1) = ((y as f32 * k - oy).floor(), ((y + 1) as f32 * k - oy).ceil());
            let (mut s, mut c) = (0u32, 0u32);
            for q in y0 as i64..(y1 as i64).max(y0 as i64 + 1) { for p in x0 as i64..(x1 as i64).max(x0 as i64 + 1) { c += 1; if p >= 0 && q >= 0 && (p as usize) < w && (q as usize) < h { s += a[q as usize * w + p as usize] as u32; } } }
            top[y * n + x] = (s / c.max(1)) as u8;
        } }
        let mut levels = vec![(n, top)];
        while levels.last()?.0 > 8 {
            let (m, l) = levels.last()?;
            let (m, half) = (*m, m / 2);
            let next = (0..half * half).map(|i| { let (x, y) = (i % half * 2, i / half * 2); ((l[y * m + x] as u32 + l[y * m + x + 1] as u32 + l[(y + 1) * m + x] as u32 + l[(y + 1) * m + x + 1] as u32 + 2) / 4) as u8 }).collect();
            levels.push((half, next));
        }
        Some(Stamp { levels })
    }
    /// At −1…1 each way, drawn `r` pixels to the unit.
    pub fn at(&self, x: f32, y: f32, r: f32) -> f32 {
        let (n, l) = self.levels.iter().rev().find(|(n, _)| *n as f32 >= r * 2.).unwrap_or(&self.levels[0]);
        let (u, v) = ((x + 1.) / 2. * *n as f32 - 0.5, (y + 1.) / 2. * *n as f32 - 0.5);
        let (x0, y0) = (u.floor(), v.floor());
        let g = |x: f32, y: f32| if x < 0. || y < 0. || x >= *n as f32 || y >= *n as f32 { 0. } else { l[y as usize * n + x as usize] as f32 };
        let (fx, fy) = (u - x0, v - y0);
        let (a, b) = (g(x0, y0) * (1. - fx) + g(x0 + 1., y0) * fx, g(x0, y0 + 1.) * (1. - fx) + g(x0 + 1., y0 + 1.) * fx);
        (a + (b - a) * fy) / 255.
    }
    /// The largest, to keep in a file: how wide, what it lays down.
    pub fn whole(&self) -> (usize, &[u8]) { (self.levels[0].0, &self.levels[0].1) }
}

static ALL: RwLock<Option<HashMap<String, Arc<Stamp>>>> = RwLock::new(None);
pub fn get(name: &str) -> Option<Arc<Stamp>> { ALL.read().ok()?.as_ref()?.get(name).cloned() }
pub fn put(name: &str, s: Stamp) { if let Ok(mut all) = ALL.write() { all.get_or_insert_with(HashMap::new).insert(name.into(), Arc::new(s)); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_wide_picture_lies_in_the_middle_of_its_square() {
        let s = Stamp::new(40, 10, &[255; 400]).unwrap();
        assert!(s.at(0., 0., 20.) > 0.99 && s.at(0., 0.6, 20.) == 0. && s.at(0.8, 0., 20.) > 0.99);
        // small, it is still as much
        assert!(s.at(0., 0., 4.) > 0.9);
        let big = Stamp::new(1500, 1500, &vec![128; 1500 * 1500]).unwrap();
        assert_eq!(big.whole().0, MOST);
        assert!((big.at(0.2, 0.3, 100.) - 0.5).abs() < 0.01);
    }
}
