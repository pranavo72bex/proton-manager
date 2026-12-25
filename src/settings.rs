//! What the user picks in Settings, kept in `~/.config/proton-manager/settings.json`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Default, Serialize, Deserialize, Debug)]
pub struct Settings {
    #[serde(default)]
    pub theme: Theme,
    /// `None` follows the computer's language.
    #[serde(default)]
    pub language: Option<String>,
}

impl Settings {
    fn path() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::home_dir().map(|home| home.join(".config")))?;
        Some(base.join("proton-manager/settings.json"))
    }

    pub fn load() -> Self {
        Self::path()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_names_in_the_file_are_lowercase() {
        let text = r#"{"theme":"dark","language":"ja"}"#;
        let settings: Settings = serde_json::from_str(text).unwrap();
        assert_eq!(settings.theme, Theme::Dark);
        assert_eq!(settings.language.as_deref(), Some("ja"));
        let missing: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(missing.theme, Theme::System);
        assert_eq!(missing.language, None);
    }
}
