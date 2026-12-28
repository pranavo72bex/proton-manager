//! Tool sources that the user adds with a JSON file, beside the built-in ones or in their place.

use std::{fs, path::PathBuf, sync::RwLock};

use proton_core::{Api, Category, PROVIDERS, Provider, VariantSpec, host_arch, is_component};
use serde::Deserialize;

use crate::{
    compat,
    library::number,
    proton::{self, Net, Result},
};

const LARGEST: u64 = 1_000_000;

/// The newest format of the list that this version reads; a list without a number has the first.
const FORMAT: u32 = 2;

#[derive(Deserialize)]
struct Format {
    #[serde(default)]
    version: u32,
}

#[derive(Deserialize)]
struct Catalog {
    tools: Vec<Tool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tool {
    /// The id of a built-in source this one takes the place of; what is left out here stays as it was there.
    #[serde(default)]
    replaces: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    category: String,
    #[serde(default)]
    description: String,
    /// The release list: of GitHub, GitLab or Forgejo, or a JSON file in the same form.
    #[serde(default)]
    releases: String,
    /// The name of the archive, with `$tag_name` or `$release_name`. Without it, a release must hold one archive.
    #[serde(default)]
    format: String,
    /// The name of the folder to install to.
    #[serde(default)]
    layout: String,
    #[serde(default)]
    repository: String,
    #[serde(default)]
    filters: Vec<String>,
    #[serde(default)]
    exclusions: Vec<String>,
}

static ADDED: RwLock<Vec<&'static Provider>> = RwLock::new(Vec::new());

fn added() -> Vec<&'static Provider> {
    ADDED.read().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
}

/// The built-in sources, or what the user's catalog has in their place, then its own sources.
pub fn providers() -> impl Iterator<Item = &'static Provider> {
    let (own, replaced): (Vec<_>, Vec<_>) = added().into_iter().partition(|provider| provider.id.starts_with("custom-"));
    PROVIDERS.iter().map(move |built_in| replaced.iter().find(|new| new.id == built_in.id).copied().unwrap_or(built_in)).chain(own)
}

pub fn provider(id: &str) -> Option<&'static Provider> {
    providers().find(|provider| provider.id == id)
}

/// Whether the user's catalog states where this provider's files come from.
pub fn is_added(provider: &Provider) -> bool {
    // By address, because one that replaces a built-in source is equal to it.
    !PROVIDERS.iter().any(|built_in| std::ptr::eq(built_in, provider))
}

/// Uses the file, or the last copy of the web address, without asking the network.
pub fn open(place: &str) -> Result<bool> {
    if place.trim().is_empty() {
        return Ok(replace(Vec::new()));
    }
    let path = file(place)?;
    // An address that was never read has no copy yet.
    if is_address(place) && !path.exists() { Ok(false) } else { Ok(replace(parse(&read(&path)?)?)) }
}

/// Uses the newest catalog; true when its tools changed. The old tools stay when it cannot be read.
pub fn load(place: &str, net: &Net) -> Result<bool> {
    let place = place.trim();
    if !is_address(place) {
        return open(place);
    }
    let text = proton::agent(net).get(place).call()?.body_mut().with_config().limit(LARGEST).read_to_string()?;
    let tools = parse(&text)?;
    compat::write(&file(place)?, text.as_bytes())?;
    Ok(replace(tools))
}

fn is_address(place: &str) -> bool {
    place.trim().starts_with("https://")
}

fn file(place: &str) -> Result<PathBuf> {
    let place = place.trim();
    if is_address(place) {
        return Ok(proton::cache_dir().ok_or("no home folder")?.join(format!("catalog-{}.json", number(place))));
    }
    match place.strip_prefix("~/") {
        Some(rest) => Ok(std::env::home_dir().ok_or("no home folder")?.join(rest)),
        None if place.starts_with('/') => Ok(place.into()),
        None => Err(format!("{place}: not a full path or an https address").into()),
    }
}

fn read(path: &PathBuf) -> Result<String> {
    let size = fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?.len();
    if size > LARGEST {
        return Err(format!("{}: too large", path.display()).into());
    }
    Ok(fs::read_to_string(path)?)
}

fn replace(tools: Vec<Tool>) -> bool {
    // shortcut: a changed catalog stays in memory until the app closes, count the uses if someone changes it often.
    let new: Vec<&'static Provider> = tools.into_iter().map(|tool| &*Box::leak(Box::new(leak(tool)))).collect();
    let mut old = ADDED.write().unwrap_or_else(|poisoned| poisoned.into_inner());
    let facts = |list: &[&'static Provider]| list.iter().map(|p| describe(p)).collect::<Vec<_>>();
    let changed = facts(&old) != facts(&new);
    if changed {
        *old = new;
    }
    changed
}

/// Everything a catalog can state about a tool.
fn describe(p: &'static Provider) -> impl PartialEq + use<> {
    let format = p.variants.first().map(|variant| variant.format);
    ([p.id, p.title, p.description, p.api.endpoint(), p.layout, p.repository], p.category, format, p.filters, p.exclusions)
}

fn parse(text: &str) -> Result<Vec<Tool>> {
    // Read first, because a newer format can have fields this version refuses.
    if serde_json::from_str::<Format>(text)?.version > FORMAT {
        return Err("this list needs a newer version of Proton Manager".into());
    }
    let Catalog { tools } = serde_json::from_str(text)?;
    for (at, tool) in tools.iter().enumerate() {
        let name = if tool.replaces.is_empty() { &tool.id } else { &tool.replaces };
        check(tool).map_err(|problem| format!("{name}: {problem}"))?;
        if tools[..at].iter().any(|other| (&other.id, &other.replaces) == (&tool.id, &tool.replaces)) {
            return Err(format!("{name}: listed twice").into());
        }
    }
    Ok(tools)
}

fn check(tool: &Tool) -> std::result::Result<(), &'static str> {
    if tool.replaces.is_empty() {
        if !is_component(&tool.id) {
            return Err("the id must be a plain name");
        }
        if tool.title.trim().is_empty() {
            return Err("no title");
        }
        if category(&tool.category).is_none() {
            return Err("the category must be Proton, Wine, DXVK or VKD3D");
        }
    } else {
        if !PROVIDERS.iter().any(|provider| provider.id == tool.replaces) {
            return Err("`replaces` must be the id of a built-in source");
        }
        if !tool.id.is_empty() || !tool.category.is_empty() {
            return Err("a source that replaces another keeps its id and category");
        }
    }
    let host = url::Url::parse(&tool.releases).ok().filter(|url| url.scheme() == "https" && url.query().is_none() && url.fragment().is_none());
    if host.is_none() {
        return Err("releases must be an https address without `?` or `#`");
    }
    if !tool.repository.is_empty() && !tool.repository.starts_with("https://") {
        return Err("repository must be an https address");
    }
    Ok(())
}

fn category(name: &str) -> Option<Category> {
    Category::ALL.into_iter().find(|category| category.name().eq_ignore_ascii_case(name))
}

fn leak(tool: Tool) -> Provider {
    let built_in = PROVIDERS.iter().find(|provider| provider.id == tool.replaces);
    let text = |text: String| -> &'static str { text.leak() };
    let texts = |all: Vec<String>| -> &'static [&'static str] { all.into_iter().map(|one| &*one.leak()).collect::<Vec<_>>().leak() };
    let releases = text(tool.releases);
    let single_archive = tool.format.is_empty();
    let or = |new: &'static str, old: fn(&Provider) -> &'static str| if new.is_empty() { built_in.map_or("", old) } else { new };
    let variant = VariantSpec { name: "", format: text(tool.format), alternate: &[], default: true, arch: host_arch() };
    Provider {
        // Only `replaces` takes the place of a built-in source, never an id by accident.
        id: built_in.map_or_else(|| text(format!("custom-{}", tool.id)), |provider| provider.id),
        title: or(text(tool.title), |provider| provider.title),
        category: built_in.map(|provider| provider.category).or_else(|| category(&tool.category)).unwrap_or(Category::Proton),
        description: or(text(tool.description), |provider| provider.description),
        // Only this host may see the GitHub token.
        api: if releases.starts_with("https://api.github.com/repos/") {
            Api::GitHub(releases)
        } else if releases.contains("/api/v4/projects/") {
            Api::GitLab(releases)
        } else {
            Api::Forgejo(releases)
        },
        variants: built_in.filter(|_| single_archive).map_or_else(|| &*vec![variant].leak(), |provider| provider.variants),
        layout: Some(or(text(tool.layout), |provider| provider.layout)).filter(|layout| !layout.is_empty()).unwrap_or("$release_name"),
        filters: if tool.filters.is_empty() { built_in.map_or(&[], |provider| provider.filters) } else { texts(tool.filters) },
        exclusions: if tool.exclusions.is_empty() { built_in.map_or(&[], |provider| provider.exclusions) } else { texts(tool.exclusions) },
        single_archive: single_archive && built_in.is_none_or(|provider| provider.single_archive),
        previews: built_in.is_some_and(|provider| provider.previews),
        repository: or(text(tool.repository), |provider| provider.repository),
        niche: built_in.is_some_and(|provider| provider.niche),
        legacy: built_in.is_some_and(|provider| provider.legacy),
        tag: built_in.and_then(|provider| provider.tag),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(changes: &[(&str, &str)]) -> String {
        let mut tool = serde_json::json!({"id": "my-proton", "title": "My Proton", "category": "proton", "releases": "https://example.com/index.json"});
        for (key, value) in changes {
            tool[key] = (*value).into();
        }
        tool.to_string()
    }

    #[test]
    fn reads_a_catalog_and_gives_the_token_to_github_only() {
        let api = |releases: &str| leak(parse(&format!(r#"{{"tools":[{}]}}"#, tool(&[("releases", releases)]))).unwrap().remove(0)).api;
        assert!(matches!(api("https://api.github.com/repos/a/b/releases"), Api::GitHub(_)));
        assert!(matches!(api("https://api.github.com.evil.example/repos/a/b/releases"), Api::Forgejo(_)));
        assert!(matches!(api("https://gitlab.com/api/v4/projects/1/releases"), Api::GitLab(_)));
        let provider = leak(parse(&format!(r#"{{"tools":[{}]}}"#, tool(&[]))).unwrap().remove(0));
        assert_eq!((provider.id, provider.category, provider.single_archive), ("custom-my-proton", Category::Proton, true));
    }

    #[test]
    fn a_faulty_catalog_is_refused_with_a_reason() {
        for (key, value) in [("id", "../x"), ("title", " "), ("category", "game"), ("releases", "http://example.com/x"), ("repository", "file:///x"), ("sort", "x")] {
            assert!(parse(&format!(r#"{{"tools":[{}]}}"#, tool(&[(key, value)]))).is_err(), "{key}");
        }
        assert!(parse(&format!(r#"{{"tools":[{0},{0}]}}"#, tool(&[]))).is_err(), "the same id twice");
        assert!(file("relative.json").is_err());
        assert!(parse(&format!(r#"{{"version":2,"tools":[{}]}}"#, tool(&[]))).is_ok());
        let newer = parse(&format!(r#"{{"version":3,"tools":[{}]}}"#, tool(&[("later", "x")])));
        assert!(newer.err().unwrap().to_string().contains("newer version"));
    }

    #[test]
    fn a_source_takes_the_place_of_a_built_in_one_and_keeps_the_rest() {
        let list = |tool: &str| parse(&format!(r#"{{"version":2,"tools":[{tool}]}}"#));
        let new = leak(list(r#"{"replaces":"proton-ge","releases":"https://example.com/ge.json"}"#).unwrap().remove(0));
        let old = &PROVIDERS[0];
        assert_eq!((new.id, new.title, new.category, new.layout, new.repository), (old.id, old.title, old.category, old.layout, old.repository));
        assert_eq!((new.api.endpoint(), new.variants.len(), new.single_archive), ("https://example.com/ge.json", old.variants.len(), false));
        assert!(is_added(&new) && !is_added(old), "its downloads need https, although both are equal");
        for wrong in [
            r#"{"replaces":"nothing","releases":"https://example.com/x"}"#,
            r#"{"replaces":"proton-ge","id":"x","releases":"https://example.com/x"}"#,
            r#"{"replaces":"proton-ge"}"#,
        ] {
            assert!(list(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_file_adds_tools_until_it_is_cleared() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("c.json");
        let place = path.to_str().unwrap();
        fs::write(&path, format!(r#"{{"tools":[{}]}}"#, tool(&[]))).unwrap();
        assert!(open(place).unwrap());
        assert!(!open(place).unwrap(), "nothing changed");
        assert_eq!(provider("custom-my-proton").map(|p| p.title), Some("My Proton"));
        fs::write(&path, r#"{"tools":[{"replaces":"proton-ge","title":"Mine","releases":"https://example.com/x"}]}"#).unwrap();
        assert!(open(place).unwrap());
        assert_eq!(providers().map(|p| p.title).take(2).collect::<Vec<_>>(), ["Mine", "Proton-CachyOS"], "in the same place");
        assert_eq!(providers().count(), PROVIDERS.len());
        fs::write(&path, format!(r#"{{"tools":[{}]}}"#, tool(&[]))).unwrap();
        assert!(open(place).unwrap());
        fs::write(&path, "{").unwrap();
        assert!(open(place).is_err());
        assert!(provider("custom-my-proton").is_some(), "a broken file keeps the last tools");
        assert!(open("").unwrap());
        assert_eq!(providers().count(), PROVIDERS.len());
    }
}
