//! Pixels in tiles: a layer holds only the tiles something was drawn in, each behind
//! an `Arc`, so a copy of a whole layer (an undo step) costs a few pointers and a
//! change copies the tiles it touches. Colours are 8 bit RGBA, premultiplied.

use crate::geom::Rect;
use rustc_hash::FxHashMap;
use std::sync::Arc;

/// A tile's side.
pub const T: i32 = 256;
pub const TU: usize = T as usize;
/// A tile's place: its pixels start at `(x * T, y * T)`.
pub type Key = (i32, i32);
pub type Px = [u8; 4];

pub fn key_of(x: i32, y: i32) -> Key { (x.div_euclid(T), y.div_euclid(T)) }
pub fn rect_of(k: Key) -> Rect { Rect::sized(k.0 * T, k.1 * T, T, T) }
/// The tiles `r` touches.
pub fn keys_in(r: &Rect) -> impl Iterator<Item = Key> + use<> {
    let e = r.is_empty();
    let (a, b) = (key_of(r.x0.max(-(1 << 24)), r.y0.max(-(1 << 24))), key_of(r.x1.saturating_sub(1).min(1 << 24), r.y1.saturating_sub(1).min(1 << 24)));
    let (ys, xs) = if e { (0..0, 0..0) } else { (a.1..b.1 + 1, a.0..b.0 + 1) };
    ys.flat_map(move |y| xs.clone().map(move |x| (x, y)))
}

/// One tile's cells, row by row: `Px` for colours, `u8` for masks.
#[derive(Clone, PartialEq)]
pub struct Tile<P>(pub Box<[P]>);
impl<P: Copy + PartialEq> Tile<P> {
    pub fn of(p: P) -> Self { Tile(vec![p; TU * TU].into_boxed_slice()) }
    /// By absolute pixel, inside this tile.
    pub fn at(&self, x: i32, y: i32) -> P { self.0[cell(x, y)] }
    pub fn row(&self, y: usize) -> &[P] { &self.0[y * TU..(y + 1) * TU] }
    pub fn row_mut(&mut self, y: usize) -> &mut [P] { &mut self.0[y * TU..(y + 1) * TU] }
    pub fn all(&self, p: P) -> bool { self.0.iter().all(|q| *q == p) }
}
/// Where an absolute pixel is in its tile.
pub fn cell(x: i32, y: i32) -> usize { (y.rem_euclid(T) * T + x.rem_euclid(T)) as usize }

/// Sparse tiles; a place without one is `blank` all over.
#[derive(Clone)]
pub struct Map<P> { pub tiles: FxHashMap<Key, Arc<Tile<P>>>, pub blank: P }
pub type Pixels = Map<Px>;
pub type Mask = Map<u8>;

impl<P: Copy + PartialEq + Default + Send + Sync> Default for Map<P> { fn default() -> Self { Map::new(P::default()) } }
impl<P: Copy + PartialEq + Send + Sync> Map<P> {
    pub fn new(blank: P) -> Self { Map { tiles: FxHashMap::default(), blank } }
    pub fn at(&self, x: i32, y: i32) -> P { self.tiles.get(&key_of(x, y)).map_or(self.blank, |t| t.at(x, y)) }
    pub fn get(&self, k: Key) -> Option<&Arc<Tile<P>>> { self.tiles.get(&k) }
    /// The tile at `k` to write to, made when there is none.
    pub fn edit(&mut self, k: Key) -> &mut Tile<P> { let b = self.blank; Arc::make_mut(self.tiles.entry(k).or_insert_with(|| Arc::new(Tile::of(b)))) }
    /// Tiles that hold nothing go.
    pub fn tidy(&mut self, keys: impl IntoIterator<Item = Key>) { let b = self.blank; for k in keys { if self.tiles.get(&k).is_some_and(|t| t.all(b)) { self.tiles.remove(&k); } } }
    /// Around the tiles there are.
    /// The very same tiles, not looked into.
    pub fn same(&self, o: &Self) -> bool { self.blank == o.blank && self.tiles.len() == o.tiles.len() && self.tiles.iter().all(|(k, t)| o.tiles.get(k).is_some_and(|u| Arc::ptr_eq(t, u))) }
    pub fn reach(&self) -> Rect { self.tiles.keys().fold(Rect::EMPTY, |r, k| r.or(&rect_of(*k))) }
    /// Around the cells that aren't blank.
    pub fn bounds(&self) -> Rect {
        let mut out = Rect::EMPTY;
        for (k, t) in &self.tiles {
            let r = rect_of(*k);
            if out.and(&r) == r { continue }
            for y in 0..TU {
                let row = t.row(y);
                let Some(a) = row.iter().position(|p| *p != self.blank) else { continue };
                let b = row.iter().rposition(|p| *p != self.blank).unwrap_or(a);
                out = out.or(&Rect::new(r.x0 + a as i32, r.y0 + y as i32, r.x0 + b as i32 + 1, r.y0 + y as i32 + 1));
            }
        }
        out
    }
    /// The cells of `r`, row by row.
    pub fn read(&self, r: &Rect) -> Vec<P> {
        let (w, mut out) = (r.w() as usize, vec![self.blank; (r.w() * r.h()) as usize]);
        for k in keys_in(r) {
            let Some(t) = self.tiles.get(&k) else { continue };
            let (tr, c) = (rect_of(k), rect_of(k).and(r));
            for y in c.y0..c.y1 {
                let (to, from) = ((y - r.y0) as usize * w + (c.x0 - r.x0) as usize, (c.x0 - tr.x0) as usize);
                let n = c.w() as usize;
                out[to..to + n].copy_from_slice(&t.row((y - tr.y0) as usize)[from..from + n]);
            }
        }
        out
    }
    /// Puts `data` (row by row) at `r`.
    pub fn write(&mut self, r: &Rect, data: &[P]) {
        let w = r.w() as usize;
        let blank = self.blank;
        for k in keys_in(r) {
            let (tr, c) = (rect_of(k), rect_of(k).and(r));
            let n = c.w() as usize;
            let line = |y: i32| { let at = (y - r.y0) as usize * w + (c.x0 - r.x0) as usize; &data[at..at + n] };
            if !self.tiles.contains_key(&k) && (c.y0..c.y1).all(|y| line(y).iter().all(|p| *p == blank)) { continue }
            let t = self.edit(k);
            for y in c.y0..c.y1 { let from = (c.x0 - tr.x0) as usize; t.row_mut((y - tr.y0) as usize)[from..from + n].copy_from_slice(line(y)); }
        }
        self.tidy(keys_in(r));
    }
    /// The tiles that aren't the same in `o`.
    pub fn changed<'a>(&'a self, o: &'a Self) -> impl Iterator<Item = Key> + 'a {
        let gone = o.tiles.keys().filter(|k| !self.tiles.contains_key(k)).copied();
        self.tiles.iter().filter(|(k, t)| o.tiles.get(k).is_none_or(|q| !Arc::ptr_eq(t, q))).map(|(k, _)| *k).chain(gone)
    }
}

pub fn mul(a: u8, b: u8) -> u8 { let t = a as u32 * b as u32 + 128; ((t + (t >> 8)) >> 8) as u8 }
/// Premultiplied → straight.
pub fn straight(p: Px) -> Px { let a = p[3] as u32; if a == 0 { return [0; 4] } let f = |c: u8| ((c as u32 * 255 + a / 2) / a).min(255) as u8; [f(p[0]), f(p[1]), f(p[2]), p[3]] }
/// Straight → premultiplied.
pub fn premul(p: Px) -> Px { [mul(p[0], p[3]), mul(p[1], p[3]), mul(p[2], p[3]), p[3]] }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_region_comes_back_as_it_was_put() {
        let mut m = Pixels::default();
        let r = Rect::new(-30, 250, 300, 270);
        let data: Vec<Px> = (0..r.w() * r.h()).map(|i| [(i % 251) as u8, 1, 2, 255]).collect();
        m.write(&r, &data);
        assert_eq!(m.read(&r), data);
        assert_eq!(m.tiles.len(), 6);
        assert_eq!(m.bounds(), r);
        assert_eq!(m.at(-31, 250), [0; 4]);
    }
    #[test]
    fn a_copy_shares_what_was_not_touched() {
        let mut a = Pixels::default();
        a.write(&Rect::new(0, 0, 600, 10), &vec![[9, 9, 9, 255]; 6000]);
        let b = a.clone();
        a.edit((1, 0)).0[0] = [1, 1, 1, 255];
        assert_eq!(a.changed(&b).collect::<Vec<_>>(), [(1, 0)]);
        a.tiles.remove(&(0, 0));
        assert_eq!(a.changed(&b).count(), 2);
    }
    #[test]
    fn blank_tiles_are_not_kept() {
        let mut m = Mask::new(0);
        m.write(&Rect::new(0, 0, 10, 10), &[7; 100]);
        m.write(&Rect::new(0, 0, 10, 10), &[0; 100]);
        assert!(m.tiles.is_empty());
        assert_eq!(keys_in(&Rect::EMPTY).count(), 0);
    }
}
