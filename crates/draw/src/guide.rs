//! Lines to draw by: squares, a three-way grid, or lines that run to vanishing points; and
//! which of them a stroke was meant to follow.

type P = (f32, f32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Net { #[default] Off, Squares, Isometric, Perspective }

#[derive(Clone, Debug, PartialEq)]
pub struct Guide {
    pub net: Net,
    /// Between two lines, in canvas pixels.
    pub step: f32,
    /// One to three.
    pub vanish: Vec<P>,
    /// Strokes follow it.
    pub leads: bool,
}
impl Default for Guide { fn default() -> Self { Guide { net: Net::Off, step: 100., vanish: vec![], leads: true } } }

/// The part of a line inside `0..w` × `0..h`.
fn within(a: P, d: P, w: f32, h: f32) -> Option<(P, P)> {
    let (mut t0, mut t1) = (f32::MIN, f32::MAX);
    for (o, d, l) in [(a.0, d.0, w), (a.1, d.1, h)] {
        if d.abs() < 1e-6 { if o < 0. || o > l { return None } continue }
        let (p, q) = ((0. - o) / d, (l - o) / d);
        (t0, t1) = (t0.max(p.min(q)), t1.min(p.max(q)));
    }
    (t0 < t1).then_some(((a.0 + d.0 * t0, a.1 + d.1 * t0), (a.0 + d.0 * t1, a.1 + d.1 * t1)))
}
fn unit(a: P) -> Option<P> { let l = a.0.hypot(a.1); (l > 1e-3).then(|| (a.0 / l, a.1 / l)) }
/// The third way of an isometric grid: 30° from level.
const ISO: P = (0.866_025_4, 0.5);

impl Guide {
    /// `n` vanishing points where they are seen on a canvas of `w` × `h`.
    pub fn points_for(n: usize, w: f32, h: f32) -> Vec<P> { match n { 1 => vec![(w / 2., h / 2.)], 2 => vec![(w * 0.04, h * 0.4), (w * 0.96, h * 0.4)], _ => vec![(w * 0.04, h * 0.25), (w * 0.96, h * 0.25), (w / 2., h * 0.97)] } }
    /// The directions a stroke at `p` can take.
    pub fn ways(&self, p: P) -> Vec<P> {
        match self.net {
            Net::Off => vec![],
            Net::Squares => vec![(1., 0.), (0., 1.)],
            Net::Isometric => vec![ISO, (ISO.0, -ISO.1), (0., 1.)],
            Net::Perspective => {
                let mut v: Vec<P> = self.vanish.iter().filter_map(|q| unit((q.0 - p.0, q.1 - p.1))).collect();
                // what doesn't run away from the eye stands level or upright
                if self.vanish.len() < 3 { v.push((0., 1.)); }
                if self.vanish.len() < 2 { v.push((1., 0.)); }
                v
            }
        }
    }
    /// The way meant by a hand that went from `a` to `b`.
    pub fn way(&self, a: P, b: P) -> Option<P> {
        let d = unit((b.0 - a.0, b.1 - a.1))?;
        self.ways(a).into_iter().max_by(|p, q| (p.0 * d.0 + p.1 * d.1).abs().total_cmp(&(q.0 * d.0 + q.1 * d.1).abs()))
    }
    /// `p` brought onto the line from `a` along `way`.
    pub fn onto(a: P, way: P, p: P) -> P { let t = (p.0 - a.0) * way.0 + (p.1 - a.1) * way.1; (a.0 + way.0 * t, a.1 + way.1 * t) }
    /// What is drawn over a canvas of `w` × `h`.
    pub fn lines(&self, w: f32, h: f32) -> Vec<(P, P)> {
        let mut out = vec![];
        // never so many that they cover the drawing
        let step = self.step.max(w.max(h) / 200.).max(2.);
        let mut row = |way: P| {
            let across = (-way.1, way.0);
            let at = |p: P| (p.0 - w / 2.) * across.0 + (p.1 - h / 2.) * across.1;
            let far = [(0., 0.), (w, 0.), (0., h), (w, h)].map(at).into_iter().fold(0f32, |m, v| m.max(v.abs()));
            let n = (far / step).ceil() as i32;
            for i in -n..=n { let k = i as f32 * step; out.extend(within((w / 2. + across.0 * k, h / 2. + across.1 * k), way, w, h)); }
        };
        match self.net {
            Net::Off => {}
            Net::Squares => { row((1., 0.)); row((0., 1.)); }
            Net::Isometric => { row(ISO); row((ISO.0, -ISO.1)); row((0., 1.)); }
            Net::Perspective => for p in &self.vanish {
                let inside = p.0 > 0. && p.1 > 0. && p.0 < w && p.1 < h;
                let mid = (h / 2. - p.1).atan2(w / 2. - p.0);
                // seen from outside only the canvas' own angle is filled
                let (from, to) = if inside { (0., std::f32::consts::TAU) } else {
                    [(0., 0.), (w, 0.), (0., h), (w, h)].map(|c| { let g = (c.1 - p.1).atan2(c.0 - p.0) - mid; (g + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI }).into_iter().fold((0f32, 0f32), |(a, b), g| (a.min(g), b.max(g)))
                };
                let n = if inside { 48 } else { 24 };
                for i in 0..n {
                    let g = from + (to - from) * i as f32 / n as f32 + if inside { 0. } else { mid };
                    let d = (g.cos(), g.sin());
                    if let Some((a, b)) = within(*p, d, w, h) { let ahead = |q: P| (q.0 - p.0) * d.0 + (q.1 - p.1) * d.1 > 0.; if ahead(b) { out.push((if ahead(a) { a } else { *p }, b)); } }
                }
            },
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_stroke_takes_the_nearest_way() {
        let g = Guide { net: Net::Squares, ..Default::default() };
        assert_eq!(g.way((10., 10.), (50., 14.)), Some((1., 0.)));
        assert_eq!(Guide::onto((10., 10.), (1., 0.), (50., 14.)), (50., 10.));
        let g = Guide { net: Net::Perspective, vanish: vec![(100., 0.)], ..Default::default() };
        let w = g.way((0., 100.), (30., 65.)).unwrap();
        assert!((w.0 - 0.7071).abs() < 1e-3 && (w.1 + 0.7071).abs() < 1e-3);
        assert_eq!(Guide::default().way((0., 0.), (9., 9.)), None);
    }
    #[test]
    fn lines_stay_on_the_canvas() {
        for (net, n) in [(Net::Squares, 1), (Net::Isometric, 1), (Net::Perspective, 1), (Net::Perspective, 2), (Net::Perspective, 3)] {
            let mut g = Guide { net, vanish: Guide::points_for(n, 800., 600.), ..Default::default() };
            for off in [0., -900.] {
                if let Some(p) = g.vanish.first_mut() { p.0 += off; }
                let v = g.lines(800., 600.);
                assert!(v.len() > 8, "{net:?} {n}");
                assert!(v.iter().flat_map(|l| [l.0, l.1]).all(|p| p.0 > -0.5 && p.0 < 800.5 && p.1 > -0.5 && p.1 < 600.5), "{net:?} {n}");
            }
        }
    }
}
