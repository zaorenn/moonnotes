//! What of the drawing is on the screen: the canvas pane cut into tiles, each a picture of
//! its own, so a pen's step redraws only the tiles under it.

use gpui::*;
use moon_draw::compose::Composer;
use moon_draw::doc::Damage;
use moon_draw::geom::Rect;
use moon_draw::tile::{Key, Mask, rect_of};
use moon_draw::view::{self, Look, View};
use rayon::prelude::*;
use std::sync::Arc;

const SIDE: i32 = 256;

#[derive(Default)]
struct Cell { image: Option<Arc<RenderImage>>, dirty: bool }

#[derive(Default)]
pub struct Screen {
    size: (i32, i32),
    cells: Vec<Cell>,
    view: Option<View>,
    look: Look,
    /// Images no longer shown, let go of a frame later (this frame may still draw them), and their buffers.
    stale: Vec<Arc<RenderImage>>,
    spare: Vec<Vec<u8>>,
    /// Pictures of the panes', the same way.
    gone: Vec<Arc<RenderImage>>,
    /// Where the selection's edge runs, and the selection it was worked out for.
    edge: Vec<Key>,
    edged: Option<Mask>,
}

impl Screen {
    fn cols(&self) -> i32 { (self.size.0 + SIDE - 1) / SIDE }
    fn rect(&self, i: usize) -> Rect {
        let (x, y) = (i as i32 % self.cols() * SIDE, i as i32 / self.cols() * SIDE);
        Rect::new(x, y, (x + SIDE).min(self.size.0), (y + SIDE).min(self.size.1))
    }
    pub fn forget(&mut self) { self.view = None; }

    /// Brings the tiles up to date. `ants`: the selection and how far its dashes have crept; `crept`: only they moved.
    pub fn refresh(&mut self, c: &mut Composer, v: &View, look: &Look, damage: &Damage, ants: Option<(&Mask, i32)>, crept: bool) {
        let size = ((v.w.round() as i32).max(1), (v.h.round() as i32).max(1));
        if self.size != size {
            self.stale.extend(self.cells.drain(..).filter_map(|c| c.image));
            self.size = size;
            self.cells = (0..self.cols() * ((size.1 + SIDE - 1) / SIDE)).map(|_| Cell { image: None, dirty: true }).collect();
        }
        let marked = ants.map(|a| a.0);
        let same = match (&self.edged, marked) { (Some(a), Some(b)) => a.same(b), (None, None) => true, _ => false };
        if self.view.as_ref() != Some(v) || self.look != *look { for c in &mut self.cells { c.dirty = true; } }
        self.view = Some(v.clone());
        self.look = *look;
        if !same || crept { self.mark(v, &self.edge.clone(), 0); }
        if !same {
            self.edge = marked.map(edge_keys).unwrap_or_default();
            self.edged = marked.cloned();
            self.mark(v, &self.edge.clone(), 0);
        }
        match damage {
            Damage::None => {}
            Damage::All => for c in &mut self.cells { c.dirty = true; },
            // a little round it: the filter looks at neighbours, more of them the smaller it is shown
            Damage::Tiles(k) => { let v2 = k.iter().copied().collect::<Vec<_>>(); self.mark(v, &v2, 2 << v.level()); }
        }
        let dirty: Vec<(usize, Rect)> = (0..self.cells.len()).filter(|i| self.cells[*i].dirty).map(|i| (i, self.rect(i))).collect();
        if dirty.is_empty() { return }
        let canvas = c.doc().map(|d| d.rect()).unwrap_or(Rect::EMPTY);
        let keys: rustc_hash::FxHashSet<Key> = dirty.iter().flat_map(|(_, r)| v.keys(r, &canvas)).collect();
        c.ready(v.level(), keys);
        let mut buffers: Vec<Vec<u8>> = dirty.iter().map(|(_, r)| { let n = (r.w() * r.h() * 4) as usize; let mut b = self.spare.pop().unwrap_or_default(); b.resize(n, 0); b }).collect();
        let c = &*c;
        buffers.par_iter_mut().zip(&dirty).for_each(|(b, (_, r))| view::draw(c, v, r, look, ants, b));
        for ((i, r), b) in dirty.into_iter().zip(buffers) {
            let Some(im) = image::RgbaImage::from_raw(r.w() as u32, r.h() as u32, b) else { continue };
            let cell = &mut self.cells[i];
            self.stale.extend(cell.image.replace(Arc::new(RenderImage::new(vec![image::Frame::new(im)]))));
            cell.dirty = false;
        }
    }
    fn mark(&mut self, v: &View, keys: &[Key], grow: i32) {
        let m = v.map();
        let whole = Rect::new(0, 0, self.size.0, self.size.1);
        let cols = self.cols();
        for k in keys {
            let r = m.rect(&rect_of(*k).grow(grow)).grow(1).and(&whole);
            if r.is_empty() { continue }
            for y in r.y0 / SIDE..=(r.y1 - 1) / SIDE { for x in r.x0 / SIDE..=(r.x1 - 1) / SIDE { self.cells[(y * cols + x) as usize].dirty = true; } }
        }
    }

    /// Pictures no longer shown, let go of with the next frame.
    pub fn retire(&mut self, v: Vec<Arc<RenderImage>>) { self.gone.extend(v); }
    /// Shows them, `at` the pane's corner.
    pub fn paint(&mut self, at: Point<Pixels>, scale: f32, window: &mut Window) {
        for old in std::mem::take(&mut self.stale) {
            let _ = window.drop_image(old.clone());
            if self.spare.len() < 64 && let Some(f) = Arc::into_inner(old).and_then(|i| i.into_frames().into_iter().next()) { self.spare.push(f.into_buffer().into_raw()); }
        }
        for old in std::mem::take(&mut self.gone) { let _ = window.drop_image(old); }
        for i in 0..self.cells.len() {
            let r = self.rect(i);
            let Some(im) = &self.cells[i].image else { continue };
            let b = Bounds::new(at + point(px(r.x0 as f32 / scale), px(r.y0 as f32 / scale)), size(px(r.w() as f32 / scale), px(r.h() as f32 / scale)));
            let _ = window.paint_image(b, b, Corners::default(), im.clone(), 0, false);
        }
    }
    /// Everything shown goes (the view is closing).
    pub fn drop_all(&mut self, window: &mut Window) {
        for im in self.stale.drain(..).chain(self.cells.drain(..).filter_map(|c| c.image)) { let _ = window.drop_image(im); }
        self.size = (0, 0);
    }
}

/// The tiles a selection's edge runs through.
fn edge_keys(m: &Mask) -> Vec<Key> {
    let flat = |k: Key| m.get(k).map_or(Some(m.blank), |t| t.0.iter().all(|v| (*v >= 128) == (t.0[0] >= 128)).then(|| t.0[0])).map(|v| v >= 128);
    m.tiles.keys().copied().filter(|k| match flat(*k) { None => true, Some(on) => [(0, 1), (1, 0), (0, -1), (-1, 0)].iter().any(|(x, y)| flat((k.0 + x, k.1 + y)) != Some(on)) }).collect()
}

/// Premultiplied pixels as a picture to show (small ones: a layer's thumbnail, a brush's stroke).
pub fn image_of(w: usize, h: usize, px: &[[u8; 4]]) -> Option<Arc<RenderImage>> {
    let raw: Vec<u8> = px.iter().flat_map(|p| { let s = moon_draw::tile::straight(*p); [s[2], s[1], s[0], s[3]] }).collect();
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_raw(w as u32, h as u32, raw)?)])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    use moon_draw::select::rectangle;
    #[test]
    fn a_selection_that_ends_at_tiles_still_has_an_edge() {
        let r = Rect::new(0, 0, 1024, 1024);
        let k = edge_keys(&rectangle((256., 256.), (768., 768.), &r));
        assert_eq!(k.len(), 4);
        // and what lies well inside of it none
        let r = Rect::new(0, 0, 2048, 2048);
        let k = edge_keys(&rectangle((10., 10.), (2038., 2038.), &r));
        assert!(k.len() >= 28 && !k.contains(&(3, 3)), "{k:?}");
    }
}
