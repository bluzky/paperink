//! The paper look as one 5×5 colour matrix for `MagSetFullscreenColorEffect`.
//!
//! On macOS saturation goes through the Accessibility grayscale filter and paper colour / black
//! level through gamma tables. Both are linear in the encoded RGB values, and the Magnification
//! matrix is affine (row 4 holds offsets), so here one matrix does both:
//!
//!   1. saturation: mix each channel with luminance, `c' = s·c + (1 − s)·Y`
//!   2. paper:      per channel, `out = lo + (hi − lo)·c'`, so 0 → tinted black, 1 → paper colour
//!
//! The matrix uses row vectors: `[r g b a 1] · M`, with `M[row * 5 + col]`.

pub type Matrix = [f32; 25];

#[rustfmt::skip]
pub const IDENTITY: Matrix = [
    1.0, 0.0, 0.0, 0.0, 0.0,
    0.0, 1.0, 0.0, 0.0, 0.0,
    0.0, 0.0, 1.0, 0.0, 0.0,
    0.0, 0.0, 0.0, 1.0, 0.0,
    0.0, 0.0, 0.0, 0.0, 1.0,
];

/// Rec. 709 luma weights.
const LUMA: [f64; 3] = [0.2126, 0.7152, 0.0722];

/// Output for input 0 (`lo`) and input 1 (`hi`) per channel. Same as `PaperGamma.swift`: black
/// takes a hint of the paper's tint, so it reads as ink on that paper rather than neutral grey.
pub fn black_and_paper(black_level: f64, paper: (f64, f64, f64)) -> ([f64; 3], [f64; 3]) {
    let paper = [paper.0, paper.1, paper.2];
    let top = paper.iter().cloned().fold(0.001, f64::max);
    let lo = paper.map(|p| black_level * p / top);
    let hi = [0, 1, 2].map(|i| paper[i].max(lo[i]));
    (lo, hi)
}

pub fn matrix(saturation: f64, black_level: f64, paper: (f64, f64, f64)) -> Matrix {
    let (lo, hi) = black_and_paper(black_level, paper);
    let s = saturation.clamp(0.0, 1.0);
    let mut m = IDENTITY;
    for col in 0..3 {
        let scale = hi[col] - lo[col];
        for row in 0..3 {
            let sat = (1.0 - s) * LUMA[row] + if row == col { s } else { 0.0 };
            m[row * 5 + col] = (sat * scale) as f32;
        }
        m[4 * 5 + col] = lo[col] as f32;
    }
    m
}

/// Applies `m` to an RGB colour, as the compositor would.
#[cfg(test)]
pub fn transform(m: &Matrix, rgb: [f64; 3]) -> [f64; 3] {
    let v = [rgb[0], rgb[1], rgb[2], 1.0, 1.0];
    [0, 1, 2].map(|col| (0..5).map(|row| v[row] * m[row * 5 + col] as f64).sum())
}

/// One 256×256 tile of noise bytes, from the same generator as the macOS grain, so both apps
/// draw the same pattern.
pub fn noise_tile() -> Vec<u8> {
    let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
    (0..256 * 256)
        .map(|_| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 56) as u8
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f64; 3], b: [f64; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5)
    }

    #[test]
    fn neutral_settings_are_identity() {
        assert_eq!(matrix(1.0, 0.0, (1.0, 1.0, 1.0)), IDENTITY);
    }

    #[test]
    fn white_becomes_paper_and_black_becomes_tinted_black() {
        let paper = (0.96, 0.945, 0.906);
        for sat in [0.0, 0.41, 1.0] {
            let m = matrix(sat, 0.04, paper);
            assert!(close(transform(&m, [1.0; 3]), [0.96, 0.945, 0.906]));
            let (lo, _) = black_and_paper(0.04, paper);
            assert!(close(transform(&m, [0.0; 3]), lo));
            assert!((lo[0] - 0.04).abs() < 1e-9, "brightest channel keeps the black level");
            assert!(lo[2] < lo[0], "black picks up the paper tint");
        }
    }

    #[test]
    fn zero_saturation_is_grey() {
        let m = matrix(0.0, 0.0, (1.0, 1.0, 1.0));
        let out = transform(&m, [1.0, 0.0, 0.0]);
        assert!(close(out, [0.2126; 3]));
    }

    #[test]
    fn partial_saturation_mixes_with_luma() {
        let m = matrix(0.5, 0.0, (1.0, 1.0, 1.0));
        let out = transform(&m, [0.0, 1.0, 0.0]);
        assert!(close(out, [0.3576, 0.8576, 0.3576]));
    }

    #[test]
    fn black_level_never_exceeds_paper() {
        let (lo, hi) = black_and_paper(0.3, (0.2, 0.9, 0.9));
        assert!((0..3).all(|i| lo[i] <= hi[i]));
    }

    #[test]
    fn noise_matches_swift_generator_start() {
        let t = noise_tile();
        assert_eq!(t.len(), 65536);
        let seed = 0x9E37_79B9_7F4A_7C15u64.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        assert_eq!(t[0], (seed >> 56) as u8);
        let mean = t.iter().map(|&b| b as f64).sum::<f64>() / t.len() as f64;
        assert!((mean - 127.5).abs() < 3.0);
    }
}
