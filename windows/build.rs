//! Gives paperink.exe its icon (Explorer, taskbar, Alt+Tab) without a resource compiler: writes a
//! `.res` file holding `assets/icon-*.png` as one icon group, and hands it to the linker, which
//! embeds it (MSVC link.exe and lld both accept `.res` input). Windows reads PNG icon images.

use std::path::Path;
use std::{env, fs};

/// Icon sizes in `assets/`, rendered from `../Assets/AppIcon.png` (see README).
const SIZES: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];
const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const LANG_EN_US: u16 = 0x0409;

fn main() {
    for n in SIZES {
        println!("cargo:rerun-if-changed=assets/icon-{n}.png");
    }
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut res = Vec::new();
    entry(&mut res, 0, 0, 0, &[]); // a .res file starts with an empty entry
    let mut group = Vec::new();
    group.extend_from_slice(&[0, 0, 1, 0]); // reserved, type 1 = icon
    group.extend_from_slice(&(SIZES.len() as u16).to_le_bytes());
    for (i, n) in SIZES.iter().enumerate() {
        let png = fs::read(format!("assets/icon-{n}.png")).expect("icon PNG");
        let id = i as u16 + 1;
        entry(&mut res, RT_ICON, id, 0x1010, &png);
        let side = if *n >= 256 { 0 } else { *n as u8 }; // 0 means 256
        group.extend_from_slice(&[side, side, 0, 0]); // width, height, colours, reserved
        group.extend_from_slice(&1u16.to_le_bytes()); // planes
        group.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        group.extend_from_slice(&(png.len() as u32).to_le_bytes());
        group.extend_from_slice(&id.to_le_bytes());
    }
    // Group 1: the lowest id, so Explorer shows it; the app loads it with LoadImageW(…, 1, …).
    entry(&mut res, RT_GROUP_ICON, 1, 0x1030, &group);

    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("paperink-icon.res");
    fs::write(&out, res).unwrap();
    println!("cargo:rustc-link-arg-bins={}", out.display());
}

/// One resource: 32-byte header (numeric type and name), then the data padded to 4 bytes.
fn entry(res: &mut Vec<u8>, kind: u16, name: u16, flags: u16, data: &[u8]) {
    let ordinal = |v: u16| [0xFF, 0xFF, v as u8, (v >> 8) as u8];
    res.extend_from_slice(&(data.len() as u32).to_le_bytes()); // DataSize
    res.extend_from_slice(&32u32.to_le_bytes()); // HeaderSize
    res.extend_from_slice(&ordinal(kind));
    res.extend_from_slice(&ordinal(name));
    res.extend_from_slice(&0u32.to_le_bytes()); // DataVersion
    res.extend_from_slice(&flags.to_le_bytes()); // MemoryFlags
    res.extend_from_slice(&(if kind == 0 { 0 } else { LANG_EN_US }).to_le_bytes());
    res.extend_from_slice(&0u32.to_le_bytes()); // Version
    res.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
    res.extend_from_slice(data);
    res.resize(res.len().next_multiple_of(4), 0);
}
