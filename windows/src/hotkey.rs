//! Global shortcut as text ("Ctrl+Alt+Shift+E") ↔ `RegisterHotKey` modifiers and virtual key.

/// `RegisterHotKey` modifier bits (MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN).
pub const MOD_ALT: u32 = 0x1;
pub const MOD_CONTROL: u32 = 0x2;
pub const MOD_SHIFT: u32 = 0x4;
pub const MOD_WIN: u32 = 0x8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotKey {
    pub modifiers: u32,
    pub vk: u32,
    pub key_name: String,
}

impl HotKey {
    /// Ctrl+Alt alone is AltGr on many keyboard layouts, so the default adds Shift.
    pub const DEFAULT: &'static str = "Ctrl+Alt+Shift+E";

    /// Parses "Ctrl+Alt+E", "Win+Shift+F5", "F9"… Empty or "None" means no shortcut.
    pub fn parse(text: &str) -> Result<Option<HotKey>, String> {
        let text = text.trim();
        if text.is_empty() || text.eq_ignore_ascii_case("none") {
            return Ok(None);
        }
        let parts: Vec<&str> = text.split('+').map(str::trim).collect();
        let (key, mods) = parts.split_last().unwrap();
        let mut modifiers = 0;
        for m in mods {
            modifiers |= match m.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => MOD_CONTROL,
                "alt" => MOD_ALT,
                "shift" => MOD_SHIFT,
                "win" | "windows" => MOD_WIN,
                _ => return Err(format!("unknown modifier “{m}”")),
            };
        }
        let (vk, key_name, is_function) = Self::key(key).ok_or_else(|| format!("unsupported key “{key}”"))?;
        // Without Ctrl, Alt or Win the shortcut would steal ordinary typing (F-keys are the exception).
        if !is_function && modifiers & (MOD_CONTROL | MOD_ALT | MOD_WIN) == 0 {
            return Err("include Ctrl, Alt or Win (F-keys work alone)".into());
        }
        Ok(Some(HotKey { modifiers, vk, key_name }))
    }

    /// Virtual key code, display name, and whether it is an F-key.
    fn key(k: &str) -> Option<(u32, String, bool)> {
        let upper = k.to_ascii_uppercase();
        let b = upper.as_bytes();
        if b.len() == 1 && (b[0].is_ascii_uppercase() || b[0].is_ascii_digit()) {
            return Some((b[0] as u32, upper, false)); // VK_A..VK_Z and VK_0..VK_9 are ASCII
        }
        if let Some(n) = upper.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) {
            if (1..=24).contains(&n) {
                return Some((0x70 + n - 1, upper, true)); // VK_F1 = 0x70
            }
        }
        let named = match upper.as_str() {
            "SPACE" => (0x20, "Space"),
            "HOME" => (0x24, "Home"),
            "END" => (0x23, "End"),
            "PAGEUP" => (0x21, "PageUp"),
            "PAGEDOWN" => (0x22, "PageDown"),
            "INSERT" => (0x2D, "Insert"),
            "DELETE" => (0x2E, "Delete"),
            "LEFT" => (0x25, "Left"),
            "UP" => (0x26, "Up"),
            "RIGHT" => (0x27, "Right"),
            "DOWN" => (0x28, "Down"),
            _ => return None,
        };
        Some((named.0, named.1.into(), false))
    }

    /// "Ctrl+Alt+Shift+E", in the order Windows uses.
    pub fn display(&self) -> String {
        let mut s = String::new();
        for (bit, name) in [(MOD_CONTROL, "Ctrl+"), (MOD_ALT, "Alt+"), (MOD_SHIFT, "Shift+"), (MOD_WIN, "Win+")] {
            if self.modifiers & bit != 0 {
                s += name;
            }
        }
        s + &self.key_name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default() {
        let k = HotKey::parse(HotKey::DEFAULT).unwrap().unwrap();
        assert_eq!(k.modifiers, MOD_CONTROL | MOD_ALT | MOD_SHIFT);
        assert_eq!(k.vk, b'E' as u32);
        assert_eq!(k.display(), HotKey::DEFAULT);
    }

    #[test]
    fn normalises_spelling_and_order() {
        let k = HotKey::parse(" win + control + p ").unwrap().unwrap();
        assert_eq!(k.display(), "Ctrl+Win+P");
        assert_eq!(HotKey::parse("Alt+space").unwrap().unwrap().vk, 0x20);
    }

    #[test]
    fn function_keys_work_alone() {
        let k = HotKey::parse("f9").unwrap().unwrap();
        assert_eq!((k.vk, k.modifiers, k.display().as_str()), (0x78, 0, "F9"));
        assert_eq!(HotKey::parse("Shift+F24").unwrap().unwrap().vk, 0x87);
    }

    #[test]
    fn none_and_errors() {
        assert_eq!(HotKey::parse("").unwrap(), None);
        assert_eq!(HotKey::parse("None").unwrap(), None);
        assert!(HotKey::parse("E").is_err());
        assert!(HotKey::parse("Shift+E").is_err());
        assert!(HotKey::parse("Ctrl+Hyper+E").is_err());
        assert!(HotKey::parse("Ctrl+F25").is_err());
        assert!(HotKey::parse("Ctrl+").is_err());
    }
}
