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
    Adwaita,
    Breeze,
    Steamos,
    Oled,
}

fn yes() -> bool {
    true
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Settings {
    #[serde(default)]
    pub theme: Theme,
    /// `None` follows the computer's language.
    #[serde(default)]
    pub language: Option<String>,
    /// Show preview (prerelease) builds in the tool list.
    #[serde(default)]
    pub show_previews: bool,
    /// Show niche tools, as in the reference app.
    #[serde(default)]
    pub show_niche: bool,
    /// Show legacy tools, as in the reference app.
    #[serde(default)]
    pub show_legacy: bool,
    /// Check for newer releases when the app starts.
    #[serde(default = "yes")]
    pub check_updates_on_start: bool,
    /// Optional GitHub token, for a higher API limit.
    #[serde(default)]
    pub github_token: String,
    /// Optional proxy URL for network requests.
    #[serde(default)]
    pub proxy: String,
    /// Optional GitHub download mirror prefix.
    #[serde(default)]
    pub github_mirror: String,
    /// Maximum total download speed in KB/s. Zero means unlimited.
    #[serde(default)]
    pub download_limit_kb: u32,
    /// The launcher shown last.
    #[serde(default)]
    pub launcher: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            language: None,
            show_previews: false,
            show_niche: false,
            show_legacy: false,
            check_updates_on_start: true,
            github_token: String::new(),
            proxy: String::new(),
            github_mirror: String::new(),
            download_limit_kb: 0,
            launcher: String::new(),
        }
    }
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
        // Older files hold only theme and language: the new options take their defaults.
        assert!(!settings.show_previews);
        assert!(!settings.show_niche);
        assert!(!settings.show_legacy);
        assert!(settings.check_updates_on_start);
        assert_eq!(settings.github_token, "");
        assert_eq!(settings.proxy, "");
        assert_eq!(settings.github_mirror, "");
        assert_eq!(settings.download_limit_kb, 0);
        let missing: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(missing.theme, Theme::System);
        assert_eq!(missing.language, None);
        assert!(missing.check_updates_on_start);
    }

    #[test]
    fn extra_theme_names_are_lowercase() {
        for (name, theme) in [
            ("adwaita", Theme::Adwaita),
            ("breeze", Theme::Breeze),
            ("steamos", Theme::Steamos),
            ("oled", Theme::Oled),
        ] {
            let settings: Settings = serde_json::from_str(&format!(r#"{{"theme":"{name}"}}"#)).unwrap();
            assert_eq!(settings.theme, theme);
        }
    }

    #[test]
    fn new_options_round_trip() {
        let settings = Settings {
            show_previews: true,
            show_niche: true,
            show_legacy: true,
            check_updates_on_start: false,
            github_token: "tok".into(),
            proxy: "http://127.0.0.1:8080".into(),
            github_mirror: "https://mirror.example/".into(),
            download_limit_kb: 512,
            ..Default::default()
        };
        let text = serde_json::to_string(&settings).unwrap();
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert!(back.show_previews && back.show_niche && back.show_legacy);
        assert!(!back.check_updates_on_start);
        assert_eq!(back.github_token, "tok");
        assert_eq!(back.proxy, "http://127.0.0.1:8080");
        assert_eq!(back.github_mirror, "https://mirror.example/");
        assert_eq!(back.download_limit_kb, 512);
    }
}
