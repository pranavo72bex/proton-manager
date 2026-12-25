use std::{collections::HashMap, sync::LazyLock};

type Words = HashMap<&'static str, &'static str>;

const EN: &str = include_str!("../locales/en.json");

static WORDS: LazyLock<(Words, Words)> = LazyLock::new(|| {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|key| std::env::var(key).ok().filter(|value| !value.is_empty()))
        .unwrap_or_default();
    (parse(catalog(&locale)), parse(EN))
});

fn catalog(locale: &str) -> &'static str {
    match locale.get(..2) {
        Some("de") => include_str!("../locales/de.json"),
        Some("es") => include_str!("../locales/es.json"),
        Some("fr") => include_str!("../locales/fr.json"),
        Some("it") => include_str!("../locales/it.json"),
        Some("ja") => include_str!("../locales/ja.json"),
        Some("ru") => include_str!("../locales/ru.json"),
        _ => EN,
    }
}

fn parse(text: &'static str) -> Words {
    serde_json::from_str(text).expect("a bundled locale is valid JSON")
}

pub fn t(key: &'static str) -> &'static str {
    let (local, english) = &*WORDS;
    local.get(key).or_else(|| english.get(key)).unwrap_or(&key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_locale_has_every_key() {
        let english = parse(EN);
        for locale in ["de", "es", "fr", "it", "ja", "ru"] {
            let words = parse(catalog(locale));
            assert!(english.keys().all(|key| words.contains_key(key)), "{locale}");
        }
    }
}
