use std::{collections::HashMap, sync::RwLock};

type Words = HashMap<&'static str, &'static str>;

pub struct Language {
    pub code: &'static str,
    pub name: &'static str,
}

/// The languages the app holds, in the order shown in Settings.
pub static LANGUAGES: [Language; 7] = [
    Language { code: "en", name: "English" },
    Language { code: "de", name: "Deutsch" },
    Language { code: "es", name: "Español" },
    Language { code: "fr", name: "Français" },
    Language { code: "it", name: "Italiano" },
    Language { code: "ja", name: "日本語" },
    Language { code: "ru", name: "Русский" },
];

const EN: &str = include_str!("../locales/en.json");

struct Catalog {
    local: Words,
    english: Words,
}

impl Catalog {
    fn of(choice: Option<&str>) -> Self {
        let code = match choice {
            Some(code) => LANGUAGES.iter().find(|language| language.code == code).map_or("en", |l| l.code),
            None => system_language(),
        };
        Self { local: parse(catalog(code)), english: parse(EN) }
    }
}

static WORDS: RwLock<Option<Catalog>> = RwLock::new(None);

fn system_language() -> &'static str {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|key| std::env::var(key).ok().filter(|value| !value.is_empty()))
        .unwrap_or_default();
    match locale.get(..2) {
        Some("de") => "de",
        Some("es") => "es",
        Some("fr") => "fr",
        Some("it") => "it",
        Some("ja") => "ja",
        Some("ru") => "ru",
        _ => "en",
    }
}

fn catalog(code: &str) -> &'static str {
    match code {
        "de" => include_str!("../locales/de.json"),
        "es" => include_str!("../locales/es.json"),
        "fr" => include_str!("../locales/fr.json"),
        "it" => include_str!("../locales/it.json"),
        "ja" => include_str!("../locales/ja.json"),
        "ru" => include_str!("../locales/ru.json"),
        _ => EN,
    }
}

fn parse(text: &'static str) -> Words {
    serde_json::from_str(text).expect("a bundled locale is valid JSON")
}

/// Loads the language the settings ask for, or the computer's language.
pub fn set_language(choice: Option<&str>) {
    *WORDS.write().expect("i18n lock") = Some(Catalog::of(choice));
}

pub fn t(key: &'static str) -> &'static str {
    let guard = WORDS.read().expect("i18n lock");
    let catalog = guard.as_ref();
    match catalog {
        Some(catalog) => catalog
            .local
            .get(key)
            .or_else(|| catalog.english.get(key))
            .copied()
            .unwrap_or(key),
        None => parse(EN).get(key).copied().unwrap_or(key),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_locale_has_every_key() {
        let english = parse(EN);
        for language in &LANGUAGES {
            let words = parse(catalog(language.code));
            assert!(english.keys().all(|key| words.contains_key(key)), "{}", language.code);
        }
    }

    #[test]
    fn switching_language_changes_the_words() {
        set_language(Some("de"));
        assert_eq!(t("sidebar_settings"), "Einstellungen");
        set_language(Some("en"));
        assert_eq!(t("sidebar_settings"), "Settings");
    }
}
