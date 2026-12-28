//! What the user picks in Settings, kept in `~/.config/proton-manager/settings.json`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{proton::Result, store};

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
    /// Install newer releases of the installed tools without asking.
    #[serde(default)]
    pub auto_update: bool,
    /// Show only the icons of the side panel.
    #[serde(default)]
    pub sidebar_collapsed: bool,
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
    /// Tool folders that the user added.
    #[serde(default)]
    pub custom_folders: Vec<PathBuf>,
    /// A JSON file, or its https address, that adds tool sources.
    #[serde(default)]
    pub catalog: String,
    /// Where the reports of ProtonDB's players come from; empty for the usual project.
    #[serde(default)]
    pub reports: String,
    /// Show every version, setting and page. A new user starts with the few that are needed.
    #[serde(default = "yes")]
    pub advanced: bool,
    /// The guide for the first start was shown.
    #[serde(default = "yes")]
    pub welcomed: bool,
    /// The page shown last.
    #[serde(default)]
    pub page: String,
    /// Show ProtonDB ratings and anti-cheat status; this sends app IDs to ProtonDB.
    #[serde(default)]
    pub badges: bool,
    /// Close this app after it asked a launcher to start a game.
    #[serde(default)]
    pub close_after_start: bool,
    /// Versions that updates leave alone.
    #[serde(default)]
    pub kept: Vec<PathBuf>,
    /// Width and height of the window when it was closed.
    #[serde(default)]
    pub window: Option<(f32, f32)>,
    /// What a newer version of this app wrote, kept for its return.
    #[serde(flatten)]
    pub unknown: serde_json::Map<String, serde_json::Value>,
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
            auto_update: false,
            sidebar_collapsed: false,
            github_token: String::new(),
            proxy: String::new(),
            github_mirror: String::new(),
            download_limit_kb: 0,
            launcher: String::new(),
            custom_folders: Vec::new(),
            catalog: String::new(),
            reports: String::new(),
            // Files from before these two settings belong to people who know the app, so there both are on.
            advanced: false,
            welcomed: false,
            page: String::new(),
            badges: false,
            close_after_start: false,
            kept: Vec::new(),
            window: None,
            unknown: serde_json::Map::new(),
        }
    }
}

impl Settings {
    fn path() -> Option<PathBuf> {
        Some(crate::launcher::xdg("XDG_CONFIG_HOME", ".config")?.join("proton-manager/settings.json"))
    }

    /// The settings, and what is wrong with the file when they are only the defaults.
    pub fn load() -> (Self, Option<String>) {
        Self::path().map(|path| store::load(&path)).unwrap_or_default()
    }

    pub fn save(&self) -> Result<()> {
        store::save(&Self::path().ok_or("no home folder")?, self)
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
        assert!(settings.advanced && settings.welcomed, "the user knows the app already");
        assert!(!Settings::default().advanced && !Settings::default().welcomed);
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
    fn options_of_a_newer_version_stay() {
        let settings: Settings = serde_json::from_str(r#"{"theme":"dark","later":{"a":[1]}}"#).unwrap();
        let back = serde_json::to_value(&settings).unwrap();
        assert_eq!(back["later"], serde_json::json!({"a": [1]}));
        assert_eq!(back["theme"], "dark");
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
