//! Reading and writing `settings.json`.

use crate::model::Settings;
use std::path::Path;
use std::{fs, io};

pub fn load(path: &Path) -> Result<Settings, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("Can't read settings: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("settings.json, line {}: {e}", e.line()))
}

/// Writes through a temporary file, so an editor or a crash never sees a half-written file.
pub fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_string_pretty(settings)? + "\n")?;
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_errors() {
        let dir = std::env::temp_dir().join(format!("paperink-test-{}", std::process::id()));
        let path = dir.join("sub").join("settings.json");
        let s = Settings { enabled: true, ..Settings::default() };
        save(&path, &s).unwrap();
        assert_eq!(load(&path).unwrap(), s);

        fs::write(&path, "{ \"enabled\": tru }").unwrap();
        assert!(load(&path).unwrap_err().contains("line 1"));
        fs::remove_dir_all(&dir).unwrap();
    }
}
