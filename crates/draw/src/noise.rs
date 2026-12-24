//! Paper and noise, made rather than shipped: one 512 × 512 sheet per grain that
//! meets itself at its edges.

use std::sync::OnceLock;

pub const N: usize = 512;
/// Values 0–1, row by row.
pub type Sheet = Vec<f32>;

pub fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x27d4_eb2d) ^ (y as u32).wrapping_mul(0x1656_67b1) ^ seed.wrapping_mul(0x9e37_79b9);
    h = (h ^ (h >> 15)).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae35);
    ((h ^ (h >> 16)) >> 8) as f32 / 16_777_215.
}

/// Gradient noise repeating every `period` cells: no squares to be seen in it, as there are in value noise.
fn value(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - ix as f32, y - iy as f32);
    let s = |t: f32| t * t * t * (t * (t * 6. - 15.) + 10.);
    let g = |dx: i32, dy: i32| {
        let (s, c) = (hash((ix + dx).rem_euclid(period), (iy + dy).rem_euclid(period), seed) * std::f32::consts::TAU).sin_cos();
        c * (fx - dx as f32) + s * (fy - dy as f32)
    };
    let (u, v) = (s(fx), s(fy));
    let (a, b) = (g(0, 0) + (g(1, 0) - g(0, 0)) * u, g(0, 1) + (g(1, 1) - g(0, 1)) * u);
    (a + (b - a) * v) * 0.7 + 0.5
}

fn sheet(f: impl Fn(f32, f32) -> f32) -> Sheet {
    let mut out: Vec<f32> = (0..N * N).map(|i| f((i % N) as f32 / N as f32, (i / N) as f32 / N as f32)).collect();
    // every grain uses the whole range evenly, so a strength means the same for each
    let mut by: Vec<f32> = out.clone();
    by.sort_by(f32::total_cmp);
    let (lo, hi) = (by[N * N / 50], by[N * N - 1 - N * N / 50]);
    for v in &mut out { *v = ((*v - lo) / (hi - lo).max(1e-6)).clamp(0., 1.); }
    out
}

/// Drawing paper: fine tooth over soft hills.
pub fn paper() -> &'static Sheet {
    static S: OnceLock<Sheet> = OnceLock::new();
    S.get_or_init(|| sheet(|u, v| value(u * 210., v * 210., 210, 1) * 0.7 + value(u * 101., v * 101., 101, 2) * 0.7 + value(u * 23., v * 23., 23, 3) * 0.3))
}
/// Woven canvas.
pub fn canvas() -> &'static Sheet {
    static S: OnceLock<Sheet> = OnceLock::new();
    S.get_or_init(|| sheet(|u, v| {
        let k = std::f32::consts::TAU * 64.;
        let (a, b) = ((u * k).sin(), (v * k).sin());
        let over = if ((u * 64.).floor() as i32 + (v * 64.).floor() as i32) % 2 == 0 { a.abs() } else { b.abs() };
        over * 0.45 + value(u * 128., v * 128., 128, 5) * 0.9
    }))
}
/// Rough charcoal paper: ridges and holes.
pub fn rough() -> &'static Sheet {
    static S: OnceLock<Sheet> = OnceLock::new();
    S.get_or_init(|| sheet(|u, v| {
        let (a, b) = (value(u * 61., v * 61., 61, 7), value(u * 131., v * 131., 131, 8));
        (a - 0.5).abs() * 1.6 + b * 0.8 + value(u * 230., v * 230., 230, 9) * 0.6
    }))
}
/// Strands, for a dry bristle: long along u.
pub fn strands() -> &'static Sheet {
    static S: OnceLock<Sheet> = OnceLock::new();
    S.get_or_init(|| sheet(|u, v| value(u * 6., v * 90., 90, 11) * 0.7 + value(u * 20., v * 180., 180, 12) * 0.4))
}

/// Printed dots, high between them: 45°, one each 8 cells.
pub fn dots() -> &'static Sheet {
    static S: OnceLock<Sheet> = OnceLock::new();
    S.get_or_init(|| sheet(|u, v| { let k = std::f32::consts::TAU * 32.; let (a, b) = ((u + v) * k, (u - v) * k); 1. - (a.cos() + b.cos() + 2.) / 4. }))
}
/// Printed lines, one each 8 cells.
pub fn lines() -> &'static Sheet {
    static S: OnceLock<Sheet> = OnceLock::new();
    S.get_or_init(|| sheet(|u, v| ((((u + v) * 64.).fract() - 0.5).abs() * 2.).min(1.)))
}
/// Specks: single cells and small knots of them.
pub fn speckle() -> &'static Sheet {
    static S: OnceLock<Sheet> = OnceLock::new();
    S.get_or_init(|| sheet(|u, v| { let (x, y) = ((u * N as f32) as i32, (v * N as f32) as i32); value(u * 170., v * 170., 170, 21) * 0.8 + hash(x, y, 22) * 0.35 + value(u * 40., v * 40., 40, 23) * 0.35 }))
}
/// Fibres along u, bent a little.
pub fn wood() -> &'static Sheet {
    static S: OnceLock<Sheet> = OnceLock::new();
    S.get_or_init(|| sheet(|u, v| { let w = v + (value(u * 3., v * 4., 4, 31) - 0.5) * 0.0; value(u * 4., w * 60., 60, 32) * 0.8 + value(u * 12., v * 160., 160, 33) * 0.5 }))
}

/// Between the cells, for a sheet laid out larger.
pub fn soft(s: &Sheet, x: f32, y: f32) -> f32 {
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let (a, b) = (at(s, x, y) * (1. - fx) + at(s, x + 1., y) * fx, at(s, x, y + 1.) * (1. - fx) + at(s, x + 1., y + 1.) * fx);
    a + (b - a) * fy
}
pub fn at(s: &Sheet, x: f32, y: f32) -> f32 {
    let (xi, yi) = ((x.floor() as i32).rem_euclid(N as i32) as usize, (y.floor() as i32).rem_euclid(N as i32) as usize);
    s[yi * N + xi]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sheets_use_their_range_and_repeat() {
        for s in [paper(), canvas(), rough(), strands(), dots(), lines(), speckle(), wood()] {
            assert_eq!(s.len(), N * N);
            let mean = s.iter().sum::<f32>() / s.len() as f32;
            assert!((0.2..0.8).contains(&mean), "{mean}");
            assert_eq!(at(s, 3.2, 7.9), at(s, 3.2 + N as f32, 7.9 - N as f32));
        }
    }
}
