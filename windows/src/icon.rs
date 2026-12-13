//! The app icon, embedded at the sizes rendered into `assets/` (the exe's own icon is embedded
//! separately by `build.rs`). The tray shows it in colour when the filter is on and in grey when
//! it is off.

const PNGS: [(u32, &[u8]); 8] = [
    (16, include_bytes!("../assets/icon-16.png")),
    (20, include_bytes!("../assets/icon-20.png")),
    (24, include_bytes!("../assets/icon-24.png")),
    (32, include_bytes!("../assets/icon-32.png")),
    (40, include_bytes!("../assets/icon-40.png")),
    (48, include_bytes!("../assets/icon-48.png")),
    (64, include_bytes!("../assets/icon-64.png")),
    (256, include_bytes!("../assets/icon-256.png")),
];

/// The smallest embedded PNG at least `size` pixels wide (the largest if none is).
pub fn png(size: u32) -> &'static [u8] {
    PNGS.iter().find(|(n, _)| *n >= size).unwrap_or(&PNGS[PNGS.len() - 1]).1
}

/// Decodes `png(size)` to (straight-alpha RGBA, width, height).
pub fn rgba(size: u32) -> Option<(Vec<u8>, u32, u32)> {
    let d = eframe::icon_data::from_png_bytes(png(size)).ok()?;
    Some((d.rgba, d.width, d.height))
}

/// Turns RGBA pixels grey and a little lighter: the tray icon's "off" look.
pub fn dim(rgba: &mut [u8]) {
    for px in rgba.chunks_exact_mut(4) {
        let y = 0.2126 * px[0] as f32 + 0.7152 * px[1] as f32 + 0.0722 * px[2] as f32;
        let grey = (y * 0.8 + 255.0 * 0.2).round() as u8;
        px[..3].fill(grey);
        px[3] = (px[3] as f32 * 0.85).round() as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_size_decodes_at_its_size() {
        for (n, _) in PNGS {
            let (px, w, h) = rgba(n).unwrap();
            assert_eq!((w, h), (n, n));
            assert_eq!(px.len(), (n * n * 4) as usize);
        }
    }

    #[test]
    fn picks_smallest_big_enough() {
        assert_eq!(png(16).len(), PNGS[0].1.len());
        assert_eq!(png(17).len(), PNGS[1].1.len());
        assert_eq!(png(1000).len(), PNGS[7].1.len());
    }

    #[test]
    fn dim_greys_out() {
        let mut px = [200, 40, 40, 255, 0, 0, 0, 0];
        dim(&mut px);
        assert!(px[0] == px[1] && px[1] == px[2]);
        assert!(px[3] < 255);
        assert_eq!(&px[4..], [51, 51, 51, 0]);
    }
}
