//! Pixel rectangles.

/// Whole pixels, `x1` and `y1` past the last one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rect { pub x0: i32, pub y0: i32, pub x1: i32, pub y1: i32 }

impl Rect {
    pub const EMPTY: Rect = Rect { x0: i32::MAX, y0: i32::MAX, x1: i32::MIN, y1: i32::MIN };
    pub fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> Self { Rect { x0, y0, x1, y1 } }
    pub fn sized(x: i32, y: i32, w: i32, h: i32) -> Self { Rect { x0: x, y0: y, x1: x + w, y1: y + h } }
    pub fn w(&self) -> i32 { self.x1.saturating_sub(self.x0).max(0) }
    pub fn h(&self) -> i32 { self.y1.saturating_sub(self.y0).max(0) }
    pub fn is_empty(&self) -> bool { self.x0 >= self.x1 || self.y0 >= self.y1 }
    pub fn and(&self, o: &Rect) -> Rect { Rect { x0: self.x0.max(o.x0), y0: self.y0.max(o.y0), x1: self.x1.min(o.x1), y1: self.y1.min(o.y1) } }
    pub fn or(&self, o: &Rect) -> Rect {
        if self.is_empty() { return *o }
        if o.is_empty() { return *self }
        Rect { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }
    pub fn grow(&self, by: i32) -> Rect { if self.is_empty() { *self } else { Rect { x0: self.x0 - by, y0: self.y0 - by, x1: self.x1 + by, y1: self.y1 + by } } }
    pub fn has(&self, x: i32, y: i32) -> bool { x >= self.x0 && x < self.x1 && y >= self.y0 && y < self.y1 }
    /// Around points given in pixels, grown to whole ones.
    pub fn around(points: impl IntoIterator<Item = (f32, f32)>) -> Rect {
        points.into_iter().fold(Rect::EMPTY, |r, (x, y)| r.or(&Rect::new(x.floor() as i32, y.floor() as i32, x.floor() as i32 + 1, y.floor() as i32 + 1)))
    }
}

/// `x` and `y` turned by `a` radians.
pub fn turn(x: f32, y: f32, a: f32) -> (f32, f32) { let (s, c) = a.sin_cos(); (x * c - y * s, x * s + y * c) }

/// A 2D affine map: `x' = a·x + c·y + e`, `y' = b·x + d·y + f`.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Affine { pub a: f32, pub b: f32, pub c: f32, pub d: f32, pub e: f32, pub f: f32 }
impl Default for Affine { fn default() -> Self { Affine::ID } }
impl Affine {
    pub const ID: Affine = Affine { a: 1., b: 0., c: 0., d: 1., e: 0., f: 0. };
    pub fn at(&self, x: f32, y: f32) -> (f32, f32) { (self.a * x + self.c * y + self.e, self.b * x + self.d * y + self.f) }
    pub fn shift(x: f32, y: f32) -> Affine { Affine { e: x, f: y, ..Affine::ID } }
    pub fn scale(x: f32, y: f32) -> Affine { Affine { a: x, d: y, ..Affine::ID } }
    pub fn turn(r: f32) -> Affine { let (s, c) = r.sin_cos(); Affine { a: c, b: s, c: -s, d: c, e: 0., f: 0. } }
    /// `self` after `o`.
    pub fn of(&self, o: &Affine) -> Affine {
        let (e, f) = self.at(o.e, o.f);
        Affine { a: self.a * o.a + self.c * o.b, b: self.b * o.a + self.d * o.b, c: self.a * o.c + self.c * o.d, d: self.b * o.c + self.d * o.d, e, f }
    }
    pub fn det(&self) -> f32 { self.a * self.d - self.b * self.c }
    pub fn back(&self) -> Affine {
        let k = 1. / if self.det().abs() < 1e-12 { 1e-12 } else { self.det() };
        let (a, b, c, d) = (self.d * k, -self.b * k, -self.c * k, self.a * k);
        Affine { a, b, c, d, e: -(a * self.e + c * self.f), f: -(b * self.e + d * self.f) }
    }
    pub fn rect(&self, r: &Rect) -> Rect {
        Rect::around([(r.x0, r.y0), (r.x1, r.y0), (r.x0, r.y1), (r.x1, r.y1)].map(|(x, y)| self.at(x as f32, y as f32)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_map_and_its_back_meet() {
        let m = Affine::shift(5., -3.).of(&Affine::turn(0.7)).of(&Affine::scale(2., 0.5));
        let (x, y) = m.at(11., 13.);
        let (u, v) = m.back().at(x, y);
        assert!((u - 11.).abs() < 1e-3 && (v - 13.).abs() < 1e-3);
    }
    #[test]
    fn rects_join_and_meet() {
        let (a, b) = (Rect::new(0, 0, 4, 4), Rect::new(2, 3, 9, 5));
        assert_eq!(a.or(&b), Rect::new(0, 0, 9, 5));
        assert_eq!(a.and(&b), Rect::new(2, 3, 4, 4));
        assert_eq!(Rect::EMPTY.or(&a), a);
        assert!(a.and(&Rect::new(8, 8, 9, 9)).is_empty());
    }
}
