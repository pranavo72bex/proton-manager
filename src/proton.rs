use std::{
    collections::{HashMap, HashSet},
    fs, io,
    io::Read,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use proton_core::{Api, Asset, Category, Provider, PROVIDERS};
use serde::Deserialize;

use crate::{
    launcher::{Kind, Launcher},
    settings::Settings,
};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

const STAGING: &str = ".proton-manager-";

/// Valve publishes no builds on GitHub: Steam installs these itself, by app ID.
const VALVE: [(&str, u32); 14] = [
    ("Proton Experimental", 1493710),
    ("Proton Hotfix", 2180100),
    ("Proton 11.0", 4628710),
    ("Proton 10.0", 3658110),
    ("Proton 9.0", 2805730),
    ("Proton 8.0", 2348590),
    ("Proton 7.0", 1887720),
    ("Proton 6.3", 1580130),
    ("Proton 5.13", 1420170),
    ("Proton 5.0", 1245040),
    ("Proton 4.11", 1113280),
    ("Proton 4.2", 1054830),
    ("Proton 3.16", 961940),
    ("Proton 3.7", 858280),
];

/// Steam's shared Windows libraries: installed like a game, and not one.
const REDISTRIBUTABLES: u32 = 228980;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Valve,
    Provider(&'static Provider),
    /// Installed, and not in a release list.
    Other,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Self::Valve => "Valve",
            Self::Provider(provider) => provider.title,
            Self::Other => "—",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Origin {
    Steam(u32),
    Url(String),
    /// Installed in this folder.
    Folder(PathBuf),
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub source: Source,
    /// Release name, as the project calls it.
    pub name: String,
    /// Folder name of the release, before a launcher's own naming.
    pub folder: String,
    pub size: Option<u64>,
    pub origin: Origin,
    /// True for a preview (prerelease) build.
    pub preview: bool,
}

pub fn valve() -> Vec<Entry> {
    VALVE
        .iter()
        .map(|&(name, id)| Entry {
            source: Source::Valve,
            name: name.into(),
            folder: name.into(),
            size: None,
            origin: Origin::Steam(id),
            preview: false,
        })
        .collect()
}

pub fn sources() -> Vec<Source> {
    std::iter::once(Source::Valve)
        .chain(PROVIDERS.iter().map(Source::Provider))
        .collect()
}

/// Some releases have `null` where GitHub normally puts text.
fn empty_if_null<'de, D: serde::Deserializer<'de>>(deserializer: D) -> std::result::Result<String, D::Error> {
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Deserialize)]
struct Release {
    #[serde(default, deserialize_with = "empty_if_null")]
    tag_name: String,
    #[serde(default, alias = "description", deserialize_with = "empty_if_null")]
    body: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: WireAssets,
}

/// GitHub and Forgejo list the files; GitLab wraps the list in an object.
#[derive(Deserialize)]
#[serde(untagged)]
enum WireAssets {
    Files(Vec<WireAsset>),
    GitLab { links: Vec<WireAsset> },
}

impl Default for WireAssets {
    fn default() -> Self {
        Self::Files(Vec::new())
    }
}

#[derive(Deserialize)]
struct WireAsset {
    #[serde(default, deserialize_with = "empty_if_null")]
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(default, alias = "direct_asset_url", deserialize_with = "empty_if_null")]
    browser_download_url: String,
}

/// Network options from Settings.
#[derive(Clone, Default, Debug)]
pub struct Net {
    pub token: Option<String>,
    pub proxy: Option<String>,
    pub mirror: Option<String>,
    pub limit_kb: u32,
}

impl Net {
    pub fn from_settings(settings: &Settings) -> Self {
        let text = |value: &str| Some(value.trim().to_owned()).filter(|value| !value.is_empty());
        Self {
            token: text(&settings.github_token),
            proxy: text(&settings.proxy),
            mirror: text(&settings.github_mirror),
            limit_kb: settings.download_limit_kb,
        }
    }
}

/// Applies the GitHub download mirror to a GitHub asset URL, as ProtonPlus does.
pub fn download_url(url: &str, mirror: Option<&str>) -> String {
    let Some(mirror) = mirror.map(str::trim).filter(|value| !value.is_empty()) else {
        return url.to_owned();
    };
    if !url.starts_with("https://github.com/") {
        return url.to_owned();
    }
    let valid = mirror.starts_with("https://")
        && !mirror.contains(['?', '#', '@'])
        && !mirror.chars().any(char::is_whitespace);
    if !valid {
        return url.to_owned();
    }
    format!("{}/{url}", mirror.trim_end_matches('/'))
}

fn agent(net: &Net) -> ureq::Agent {
    let mut config = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .user_agent("proton-manager");
    if let Some(proxy) = net.proxy.as_deref().filter(|value| !value.trim().is_empty())
        && let Ok(proxy) = ureq::Proxy::new(proxy.trim()) {
            config = config.proxy(Some(proxy));
        }
    config.build().into()
}

fn cache_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|home| home.join(".cache")))?;
    Some(base.join("proton-manager"))
}

fn cache_path(dir: &Path, provider: &Provider) -> PathBuf {
    dir.join(format!("{}.json", provider.id))
}

fn save_cache(dir: &Path, provider: &Provider, text: &str) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    fs::write(cache_path(dir, provider), text)
}

fn load_cache(dir: &Path, provider: &Provider) -> Option<String> {
    fs::read_to_string(cache_path(dir, provider)).ok()
}

/// Removes cached release lists from the cache folder.
pub fn clear_cache() -> Result<()> {
    let Some(dir) = cache_dir() else {
        return Ok(());
    };
    match fs::read_dir(&dir) {
        Ok(entries) => {
            for entry in entries {
                let entry = entry?;
                if entry.file_type()?.is_dir() {
                    fs::remove_dir_all(entry.path())?;
                } else {
                    fs::remove_file(entry.path())?;
                }
            }
            Ok(())
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

fn fetch_releases(provider: &'static Provider, net: &Net) -> Result<String> {
    let mut request = agent(net)
        .get(format!("{}?per_page=100&page=1", provider.api.endpoint()))
        .header("Accept", "application/vnd.github.v3+json");
    let github = matches!(provider.api, Api::GitHub(_));
    if let Some(token) = net.token.as_deref().map(str::trim).filter(|value| github && !value.is_empty()) {
        request = request.header("Authorization", &format!("Bearer {token}"));
    }
    Ok(request.call()?.body_mut().read_to_string()?)
}

fn parse_releases(provider: &'static Provider, text: &str) -> Result<Vec<Entry>> {
    let releases: Vec<Release> = serde_json::from_str(text)?;
    Ok(tools(provider, releases))
}

/// How long a release list is used without asking the host again.
const CACHE_TIME: Duration = Duration::from_secs(15 * 60);

/// One provider for each release list: several providers can share one.
pub fn feeds() -> Vec<&'static Provider> {
    let mut seen = HashSet::new();
    PROVIDERS.iter().filter(|provider| seen.insert(provider.api.endpoint())).collect()
}

/// Reads a release list, for every provider that shares it. A recent list comes
/// from the cache unless `fresh`; a network error also falls back to the cache.
pub fn releases(feed: &'static Provider, net: &Net, fresh: bool) -> Result<Vec<Entry>> {
    let parse = |text: &str| -> Result<Vec<Entry>> {
        let mut entries = Vec::new();
        for provider in PROVIDERS.iter().filter(|p| p.api.endpoint() == feed.api.endpoint()) {
            entries.extend(parse_releases(provider, text)?);
        }
        Ok(entries)
    };
    let dir = cache_dir();
    let cached = || dir.as_ref().and_then(|dir| load_cache(dir, feed));
    let recent = dir
        .as_ref()
        .and_then(|dir| fs::metadata(cache_path(dir, feed)).ok()?.modified().ok()?.elapsed().ok())
        .is_some_and(|age| age < CACHE_TIME);
    if recent && !fresh
        && let Some(entries) = cached().and_then(|text| parse(&text).ok()) {
            return Ok(entries);
        }
    match fetch_releases(feed, net) {
        Ok(text) => {
            let entries = parse(&text)?;
            if let Some(dir) = &dir {
                let _ = save_cache(dir, feed, &text);
            }
            Ok(entries)
        }
        Err(e) => match cached() {
            Some(text) => parse(&text).map_err(|_| e),
            None => Err(e),
        },
    }
}

/// Applies the provider rules to a release list, as the reference application does.
fn tools(provider: &'static Provider, releases: Vec<Release>) -> Vec<Entry> {
    releases
        .into_iter()
        .filter_map(|release| {
            if release.draft || (release.prerelease && !provider.previews) {
                return None;
            }
            let (WireAssets::Files(files) | WireAssets::GitLab { links: files }) = release.assets;
            let assets: Vec<Asset> = files
                .into_iter()
                .filter(|asset| {
                    !asset.name.is_empty()
                        && !asset.browser_download_url.is_empty()
                        && proton_core::is_archive(&asset.name)
                })
                .map(|asset| Asset {
                    name: asset.name,
                    url: asset.browser_download_url,
                    size: asset.size,
                })
                .collect();
            let tool = proton_core::compose(
                provider,
                &release.tag_name,
                &release.body,
                release.prerelease,
                &assets,
            )?;
            Some(Entry {
                source: Source::Provider(provider),
                // Tags such as `v3.2` do not say which tool they are; the folder does.
                name: if provider.category == Category::Proton { tool.name } else { tool.folder.clone() },
                folder: tool.folder,
                // GitLab does not state sizes.
                size: Some(tool.size).filter(|size| *size > 0),
                origin: Origin::Url(tool.url),
                // Wine builds do not flag release candidates.
                preview: release.prerelease || release.tag_name.contains("-rc"),
            })
        })
        .collect()
}

impl Entry {
    /// The web page with the release notes.
    pub fn page(&self) -> Option<String> {
        let Origin::Url(url) = &self.origin else {
            return None;
        };
        let (project, file) = url.split_once("/releases/download/")?;
        Some(format!("{project}/releases/tag/{}", file.rsplit_once('/')?.0))
    }
}

#[derive(Default)]
pub struct Installed {
    pub folders: Vec<PathBuf>,
    apps: HashSet<u32>,
    launcher: Option<Launcher>,
}

impl Installed {
    pub fn read(launcher: &Launcher) -> io::Result<Self> {
        let mut folders = Vec::new();
        for dir in launcher.dirs() {
            match fs::read_dir(dir) {
                Ok(entries) => {
                    for entry in entries {
                        let path = entry?.path();
                        // Follows symlinks: some launchers link a tool folder in.
                        if path.is_dir() && !folder_name(&path).starts_with(STAGING) {
                            folders.push(path);
                        }
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        folders.sort();

        let libraries = if launcher.kind == Kind::Steam { libraries(&launcher.root) } else { Vec::new() };
        let apps = VALVE
            .iter()
            .map(|&(_, id)| id)
            .filter(|id| {
                libraries.iter().any(|library| {
                    let manifest = library.join(format!("steamapps/appmanifest_{id}.acf"));
                    fs::read_to_string(manifest).is_ok_and(|text| fully_installed(&text))
                })
            })
            .collect();
        Ok(Self { folders, apps, launcher: Some(launcher.clone()) })
    }

    pub fn has(&self, entry: &Entry) -> bool {
        match entry.origin {
            Origin::Steam(id) => self.apps.contains(&id),
            Origin::Url(_) | Origin::Folder(_) => self.folder_of(entry).is_some(),
        }
    }

    /// The installed folder of a release: its install layout, its release name,
    /// or an older folder that still carries the architecture tag.
    pub fn folder_of(&self, entry: &Entry) -> Option<&Path> {
        self.folders.iter().map(PathBuf::as_path).find(|path| self.holds(path, entry))
    }

    fn holds(&self, path: &Path, entry: &Entry) -> bool {
        if let Origin::Folder(exact) = &entry.origin {
            return path == exact;
        }
        let (Some(launcher), Source::Provider(provider)) = (&self.launcher, entry.source) else {
            return false;
        };
        let folder = folder_name(path);
        path.parent() == launcher.dir(provider.category)
            && (proton_core::same_version(&folder, &launcher.folder(entry))
                || proton_core::same_version(&folder, &entry.folder)
                || proton_core::same_version(&folder, &entry.name))
    }

    pub fn tools(&self, online: &[Entry]) -> Vec<Entry> {
        valve()
            .into_iter()
            .filter(|entry| self.has(entry))
            .chain(self.folders.iter().map(|path| {
                let known = online.iter().find(|entry| self.holds(path, entry));
                let folder = folder_name(path);
                Entry {
                    source: known.map_or(Source::Other, |entry| entry.source),
                    name: known.map_or_else(|| folder.clone(), |entry| entry.name.clone()),
                    folder,
                    size: None,
                    origin: Origin::Folder(path.clone()),
                    preview: known.is_some_and(|entry| entry.preview),
                }
            }))
            .collect()
    }

    /// The newest stable release of each installed provider that lacks it, with
    /// the newest installed version, which it replaces.
    pub fn updates(&self, online: &[Entry]) -> Vec<Update> {
        let mut updates = Vec::new();
        for provider in &PROVIDERS {
            let mut stable = online
                .iter()
                .filter(|entry| entry.source == Source::Provider(provider) && !entry.preview)
                .peekable();
            let Some(latest) = stable.peek().copied().filter(|latest| !self.has(latest)) else {
                continue;
            };
            if let Some(old) = stable.find_map(|entry| self.folder_of(entry)) {
                updates.push(Update { old: old.to_owned(), latest: latest.clone() });
            }
        }
        updates
    }
}

/// An installed tool with a newer stable release.
#[derive(Clone, Debug)]
pub struct Update {
    pub old: PathBuf,
    pub latest: Entry,
}

pub fn folder_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn vdf_values<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = &'a str> {
    text.lines().filter_map(move |line| {
        let mut quoted = quoted(line).into_iter();
        (quoted.next()? == key).then(|| quoted.next())?
    })
}

fn fully_installed(manifest: &str) -> bool {
    // Bit 4 of Steam's StateFlags: fully installed (an update may still be pending).
    vdf_values(manifest, "StateFlags")
        .next()
        .and_then(|flags| flags.parse::<u32>().ok())
        .is_some_and(|flags| flags & 4 != 0)
}

/// An installed Steam game and the Proton tool it is set to use.
#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    pub app_id: u32,
    pub name: String,
    /// The tool name in Steam's config, or `None` for Steam's default.
    pub tool: Option<String>,
    /// Launch options from the Steam profile's localconfig.vdf.
    pub launch_options: Option<String>,
    /// Where the game's files are.
    pub folder: PathBuf,
    /// The Windows drive Proton keeps for the game.
    pub prefix: PathBuf,
}

fn libraries(root: &Path) -> Vec<PathBuf> {
    let list = fs::read_to_string(root.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
    std::iter::once(root.to_path_buf())
        .chain(vdf_values(&list, "path").map(PathBuf::from))
        .collect()
}

/// The name Steam stores for a tool in its compatibility mapping.
pub fn mapping_name(entry: &Entry) -> String {
    match &entry.origin {
        // Valve drops the dot, and a zero after it: `proton_9`, `proton_63`.
        Origin::Steam(_) => entry
            .name
            .to_lowercase()
            .trim_end_matches(".0")
            .replace('.', "")
            .replace(' ', "_"),
        Origin::Folder(path) => tool_name(path),
        Origin::Url(_) => entry.folder.clone(),
    }
}

/// The name an installed tool gives itself, which can differ from its folder.
pub fn tool_name(folder: &Path) -> String {
    let internal = || {
        let text = fs::read_to_string(folder.join("compatibilitytool.vdf")).ok()?;
        let mut keys = text.lines().filter_map(|line| line.trim_start().strip_prefix('"')?.split('"').next());
        keys.find(|key| *key == "compat_tools")?;
        keys.next().map(str::to_owned)
    };
    internal().unwrap_or_else(|| folder_name(folder))
}

/// Compatibility tools from the distribution's packages, which Steam also lists.
pub fn system_tools() -> Vec<Entry> {
    fs::read_dir("/usr/share/steam/compatibilitytools.d")
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .map(|path| Entry {
            source: Source::Other,
            name: folder_name(&path),
            folder: folder_name(&path),
            size: None,
            origin: Origin::Folder(path),
            preview: false,
        })
        .collect()
}

/// Every installed Steam game, from every library, with its current tool.
pub fn games(root: &Path) -> io::Result<Vec<Game>> {
    let mapped = compat_tools(&fs::read_to_string(root.join("config/config.vdf")).unwrap_or_default());
    let local = localconfig(root)
        .and_then(|path| fs::read_to_string(path).ok())
        .unwrap_or_default();
    let mut games = Vec::new();
    let mut seen = HashSet::new();
    for library in self::libraries(root) {
        let directory = library.join("steamapps");
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        for entry in entries {
            let entry = entry?;
            let file = entry.file_name();
            let file = file.to_string_lossy();
            let Some(id) = file.strip_prefix("appmanifest_").and_then(|rest| rest.strip_suffix(".acf")) else {
                continue;
            };
            let Ok(app_id) = id.parse::<u32>() else {
                continue;
            };
            if !seen.insert(app_id) || VALVE.iter().any(|&(_, valve_id)| valve_id == app_id) || app_id == REDISTRIBUTABLES {
                continue;
            }
            let Ok(text) = fs::read_to_string(entry.path()) else {
                continue;
            };
            if !fully_installed(&text) {
                continue;
            }
            let Some(name) = vdf_values(&text, "name").next().filter(|name| !name.starts_with("Steam Linux Runtime")) else {
                continue;
            };
            let folder = vdf_values(&text, "installdir").next().unwrap_or_default();
            if name.is_empty() {
                continue;
            }
            let launch_options = launch_options_text(&local, app_id).filter(|value| !value.is_empty());
            games.push(Game {
                app_id,
                name: name.to_owned(),
                tool: mapped.get(&app_id).cloned(),
                launch_options,
                folder: directory.join("common").join(folder),
                prefix: directory.join(format!("compatdata/{app_id}")),
            });
        }
    }
    games.sort_by_key(|game| game.name.to_lowercase());
    Ok(games)
}

/// The per-game compatibility tools in Steam's config.vdf.
pub fn compat_tools(text: &str) -> HashMap<u32, String> {
    let mut tools = HashMap::new();
    let lines: Vec<&str> = text.lines().collect();
    let Some((head, end)) = find_block(&lines, "CompatToolMapping", 0, lines.len()) else {
        return tools;
    };
    let mut depth = 0i32;
    let mut current: Option<u32> = None;
    for line in &lines[head + 1..end] {
        let t = line.trim();
        let change = t.matches('{').count() as i32 - t.matches('}').count() as i32;
        if depth == 1 && t.starts_with('"') && t.ends_with('"') {
            current = t.trim_matches('"').parse::<u32>().ok();
        } else if depth == 2 && current.is_some() && t.starts_with("\"name\"")
            && let Some(value) = quoted(t).get(1) {
                tools.insert(current.unwrap(), (*value).to_string());
            }
        depth += change;
        if depth <= 0 {
            current = None;
            depth = 0;
        }
    }
    tools
}

/// Sets or clears the Proton tool of one game in Steam's config.vdf text.
pub fn set_compat_tool(text: &str, app_id: u32, tool: Option<&str>) -> Result<String> {
    if tool.is_some_and(|name| name.contains(['"', '\n', '\r'])) {
        return Err("tool name holds a quote or a line break".into());
    }
    let ends_with_newline = text.ends_with('\n');
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    if find_block(&lines, "CompatToolMapping", 0, lines.len()).is_none() {
        let (_, steam_end) = find_block(&lines, "Steam", 0, lines.len())
            .ok_or("Steam's config holds no Steam section")?;
        let indent = indent_of(&lines[steam_end]);
        let inner = format!("{indent}\t");
        lines.splice(
            steam_end..steam_end,
            [
                format!("{inner}\"CompatToolMapping\""),
                format!("{inner}{{"),
                format!("{inner}}}"),
            ],
        );
    }
    let (head, end) = find_block(&lines, "CompatToolMapping", 0, lines.len())
        .ok_or("Steam's config holds no CompatToolMapping section")?;
    let wanted = format!("\"{app_id}\"");
    let entry = (head + 1..end).find_map(|i| {
        if lines[i].trim() != wanted {
            return None;
        }
        let next = (i + 1..end).find(|&j| !lines[j].trim().is_empty())?;
        (lines[next].trim() == "{").then_some(i)
    });
    if let Some(entry_head) = entry {
        let (_, entry_end) = find_block(&lines, &app_id.to_string(), entry_head, end)
            .ok_or("Steam's config has a broken game entry")?;
        match tool {
            Some(tool) => {
                let name_line = (entry_head + 1..entry_end).find(|&i| lines[i].trim().starts_with("\"name\""));
                let indent = indent_of(&lines[entry_head]).to_owned() + "\t";
                let line = format!("{indent}\"name\"\t\t\"{tool}\"");
                match name_line {
                    Some(i) => lines[i] = line,
                    None => lines.insert(entry_head + 1, line),
                }
            }
            None => {
                lines.drain(entry_head..=entry_end);
            }
        }
    } else if let Some(tool) = tool {
        let indent = indent_of(&lines[end]).to_owned() + "\t";
        let inner = format!("{indent}\t");
        lines.splice(
            end..end,
            [
                format!("{indent}\"{app_id}\""),
                format!("{indent}{{"),
                format!("{inner}\"name\"\t\t\"{tool}\""),
                format!("{inner}\"config\"\t\t\"\""),
                format!("{inner}\"priority\"\t\t\"250\""),
                format!("{indent}}}"),
            ],
        );
    }
    let _ = (head, end);
    let mut result = lines.join("\n");
    if ends_with_newline {
        result.push('\n');
    }
    Ok(result)
}

/// Like `find_block`, for a block directly inside the given lines and not deeper.
/// The lines may start with the brace that opens the block around them.
fn find_child<S: AsRef<str>>(lines: &[S], key: &str, from: usize, to: usize) -> Option<(usize, usize)> {
    let wanted = format!("\"{key}\"");
    let inside = (from..to).map(|i| lines[i].as_ref().trim()).find(|line| !line.is_empty()) == Some("{");
    let mut depth = if inside { -1 } else { 0 };
    for i in from..to {
        match lines[i].as_ref().trim() {
            "{" => depth += 1,
            "}" => depth -= 1,
            line if depth == 0 && line.eq_ignore_ascii_case(&wanted) => return find_block(lines, key, i, to),
            _ => {}
        }
    }
    None
}

fn indent_of(line: &str) -> &str {
    &line[..line.len() - line.trim_start().len()]
}

fn quoted(line: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut open = None;
    let mut escaped = false;
    for (at, c) in line.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => match open.take() {
                Some(start) => parts.push(&line[start..at]),
                None => open = Some(at + 1),
            },
            _ => {}
        }
    }
    parts
}

/// The block of a key: its header line and its closing brace line.
fn find_block<S: AsRef<str>>(lines: &[S], key: &str, from: usize, to: usize) -> Option<(usize, usize)> {
    let wanted = format!("\"{key}\"");
    let text = |i: usize| lines[i].as_ref().trim();
    let mut i = from;
    while i < to {
        // Steam writes some keys, such as `apps`, in either case.
        if text(i).eq_ignore_ascii_case(&wanted) {
            let mut open = i + 1;
            while open < to && text(open).is_empty() {
                open += 1;
            }
            if open < to && text(open) == "{" {
                let mut depth = 0i32;
                for k in open..to {
                    // A brace inside a value, such as a launch option, is not a block.
                    depth += match text(k) {
                        "{" => 1,
                        "}" => -1,
                        _ => 0,
                    };
                    if depth == 0 {
                        return Some((i, k));
                    }
                }
                return None;
            }
        }
        i += 1;
    }
    None
}

fn escape_vdf(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

fn unescape_vdf(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The localconfig.vdf of the Steam profile that was used last.
fn localconfig(root: &Path) -> Option<PathBuf> {
    fs::read_dir(root.join("userdata"))
        .ok()?
        .filter_map(|entry| Some(entry.ok()?.path().join("config/localconfig.vdf")))
        .filter(|path| path.is_file())
        .max_by_key(|path| path.metadata().and_then(|meta| meta.modified()).ok())
}

/// The launch options of a game in a localconfig.vdf text.
pub fn launch_options_text(text: &str, app_id: u32) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let root = find_child(&lines, "UserLocalConfigStore", 0, lines.len())?;
    let software = find_child(&lines, "Software", root.0 + 1, root.1)?;
    let valve = find_child(&lines, "Valve", software.0 + 1, software.1)?;
    let steam = find_child(&lines, "Steam", valve.0 + 1, valve.1)?;
    let apps = find_child(&lines, "apps", steam.0 + 1, steam.1)?;
    let app = find_child(&lines, &app_id.to_string(), apps.0 + 1, apps.1)?;
    (app.0 + 1..app.1).find_map(|index| {
        let line = lines[index].trim();
        (line.starts_with("\"LaunchOptions\""))
            .then(|| quoted(line).get(1).map(|value| unescape_vdf(value)))
            .flatten()
    })
}

/// Sets or clears a game's launch options in a localconfig.vdf text.
pub fn set_launch_options_text(text: &str, app_id: u32, value: Option<&str>) -> Result<String> {
    let value = value.map(str::trim).filter(|value| !value.is_empty());
    if value.is_some_and(|value| value.contains(['\n', '\r'])) {
        return Err("launch options hold a line break".into());
    }
    let ends_with_newline = text.ends_with('\n');
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let mut root = find_child(&lines, "UserLocalConfigStore", 0, lines.len())
        .ok_or("Steam's localconfig holds no UserLocalConfigStore section")?;
    for key in ["Software", "Valve", "Steam", "apps"] {
        root = match find_child(&lines, key, root.0 + 1, root.1) {
            Some(block) => block,
            None => {
                let close_indent = indent_of(&lines[root.1]).to_owned();
                let inner = format!("{close_indent}\t");
                lines.splice(
                    root.1..root.1,
                    [
                        format!("{inner}\"{key}\""),
                        format!("{inner}{{"),
                        format!("{inner}}}"),
                    ],
                );
                (root.1, root.1 + 2)
            }
        };
    }
    let apps = root;
    let wanted = app_id.to_string();
    let app = match find_child(&lines, &wanted, apps.0 + 1, apps.1) {
        Some(app) => app,
        None => {
            let Some(value) = value else {
                return Ok(text.to_owned());
            };
            let close_indent = indent_of(&lines[apps.1]).to_owned();
            let outer = format!("{close_indent}\t");
            let inner = format!("{outer}\t");
            let escaped = escape_vdf(value);
            let start = apps.1;
            lines.splice(
                start..start,
                [
                    format!("{outer}\"{wanted}\""),
                    format!("{outer}{{"),
                    format!("{inner}\"LaunchOptions\"\t\t\"{escaped}\""),
                    format!("{outer}}}"),
                ],
            );
            return Ok(join(&lines, ends_with_newline));
        }
    };
    let key_line = (app.0 + 1..app.1).find(|&index| lines[index].trim_start().starts_with("\"LaunchOptions\""));
    match (key_line, value) {
        (Some(index), Some(value)) => {
            let indent = indent_of(&lines[index]).to_owned();
            lines[index] = format!("{indent}\"LaunchOptions\"\t\t\"{}\"", escape_vdf(value));
        }
        (None, Some(value)) => {
            let indent = format!("{}\t", indent_of(&lines[app.0]));
            lines.insert(app.0 + 1, format!("{indent}\"LaunchOptions\"\t\t\"{}\"", escape_vdf(value)));
        }
        (Some(index), None) => {
            lines.remove(index);
        }
        (None, None) => {}
    }
    Ok(join(&lines, ends_with_newline))
}

fn join(lines: &[String], ends_with_newline: bool) -> String {
    let mut result = lines.join("\n");
    if ends_with_newline {
        result.push('\n');
    }
    result
}

/// Writes a game's launch options in the Steam profile's localconfig.vdf.
fn set_launch_options(root: &Path, app_id: u32, value: Option<&str>) -> Result<()> {
    let path = localconfig(root).ok_or("Steam's profile configuration is unavailable")?;
    rewrite(&path, |text| set_launch_options_text(text, app_id, value))
}

/// Changes a Steam config file in one step, so a crash cannot leave half a file.
/// The first change keeps a backup beside it.
fn rewrite(path: &Path, change: impl FnOnce(&str) -> Result<String>) -> Result<()> {
    let path = fs::canonicalize(path)?;
    let text = fs::read_to_string(&path)?;
    let updated = change(&text)?;
    if updated != text {
        let backup = path.with_extension("vdf.proton-manager.bak");
        if !backup.exists() {
            fs::copy(&path, &backup)?;
        }
        let mut file = tempfile::NamedTempFile::new_in(path.parent().ok_or("no folder")?)?;
        io::Write::write_all(&mut file, updated.as_bytes())?;
        file.as_file().set_permissions(fs::metadata(&path)?.permissions())?;
        file.as_file().sync_all()?;
        file.persist(&path)?;
    }
    Ok(())
}

/// One edit to Steam's config. Steam overwrites the files when it closes, so
/// edits wait until it is not running.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// A game's tool; app 0 is the default for every game.
    Tool(u32, Option<String>),
    LaunchOptions(u32, Option<String>),
    /// Removes a replaced version, once no game uses it.
    Remove(PathBuf),
}

impl Change {
    /// True when both edit the same value, so the later one wins.
    pub fn same_target(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Tool(a, _), Self::Tool(b, _)) | (Self::LaunchOptions(a, _), Self::LaunchOptions(b, _)) => a == b,
            _ => false,
        }
    }

    fn apply(&self, launcher: &Launcher) -> Result<()> {
        let root = &launcher.root;
        match self {
            Self::Tool(app_id, tool) => set_game_tool(root, *app_id, tool.as_deref()),
            Self::LaunchOptions(app_id, value) => set_launch_options(root, *app_id, value.as_deref()),
            Self::Remove(path) if games_using(root, path).is_empty() => uninstall(launcher, path),
            Self::Remove(_) => Ok(()),
        }
    }
}

/// Applies every change, removals last, and reports the first failure.
pub fn apply(changes: Vec<(Launcher, Change)>) -> Result<()> {
    let (removals, edits): (Vec<_>, Vec<_>) =
        changes.into_iter().partition(|(_, change)| matches!(change, Change::Remove(_)));
    let mut result = Ok(());
    for (launcher, change) in edits.into_iter().chain(removals) {
        result = result.and(change.apply(&launcher));
    }
    result
}

/// What an update still has to do: move the games to the new version, then remove
/// the old one. Only Steam says which games use a version, so other launchers keep it.
pub fn replace(launcher: &Launcher, old: &Path, new: &Path) -> Vec<Change> {
    if launcher.kind != Kind::Steam {
        return Vec::new();
    }
    let name = tool_name(new);
    let mut changes: Vec<Change> = games_using(&launcher.root, old)
        .into_iter()
        .map(|id| Change::Tool(id, Some(name.clone())))
        .collect();
    changes.push(Change::Remove(old.to_owned()));
    changes
}

/// True when a launch option is part of the command.
pub fn has_option(options: &str, option: &str) -> bool {
    format!(" {options} ").contains(&format!(" {option} "))
}

/// Adds a launch option, or removes it: variables first, then wrappers, then the game.
pub fn toggle_option(options: &str, option: &str) -> String {
    let options = options.trim();
    if has_option(options, option) {
        let left = format!(" {options} ").replacen(&format!(" {option} "), " ", 1);
        let left = left.trim();
        return if left == "%command%" { String::new() } else { left.to_owned() };
    }
    // Without `%command%`, Steam passes the whole text to the game as arguments.
    let options = match options.contains("%command%") {
        true => options.to_owned(),
        false => format!("%command% {options}").trim().to_owned(),
    };
    let variable = option.split(' ').next().is_some_and(|word| word.contains('='));
    match variable {
        true => format!("{option} {options}"),
        false => options.replacen("%command%", &format!("{option} %command%"), 1),
    }
}

/// The default compatibility tool in Steam's config.vdf (AppID 0), if one is set.
pub fn default_tool(root: &Path) -> Option<String> {
    let text = fs::read_to_string(root.join("config/config.vdf")).ok()?;
    compat_tools(&text).get(&0).cloned()
}

/// The games, and app 0 for the default, that use a tool.
pub fn games_using(root: &Path, tool: &Path) -> Vec<u32> {
    let tool = tool_name(tool);
    let text = fs::read_to_string(root.join("config/config.vdf")).unwrap_or_default();
    compat_tools(&text).into_iter().filter(|(_, name)| *name == tool).map(|(id, _)| id).collect()
}

/// Writes a game's tool in Steam's config.vdf.
fn set_game_tool(root: &Path, app_id: u32, tool: Option<&str>) -> Result<()> {
    rewrite(&root.join("config/config.vdf"), |text| set_compat_tool(text, app_id, tool))
}

/// Removes a tool, which must be directly in one of the launcher's tool folders.
pub fn uninstall(launcher: &Launcher, path: &Path) -> Result<()> {
    let inside = path.parent().is_some_and(|parent| launcher.dirs().contains(&parent));
    if !inside || path.file_name().is_none() {
        return Err(format!("not a version folder: {}", path.display()).into());
    }
    match path.symlink_metadata() {
        // A folder that is already gone needs no removal.
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
        // A link belongs to another launcher: remove the link, never its target.
        Ok(meta) if meta.file_type().is_symlink() => Ok(fs::remove_file(path)?),
        Ok(_) => Ok(fs::remove_dir_all(path)?),
    }
}

#[derive(Default)]
pub struct Progress {
    done: AtomicU64,
    total: AtomicU64,
    cancelled: AtomicBool,
}

impl Progress {
    pub fn fraction(&self) -> f32 {
        match self.total.load(Relaxed) {
            0 => 0.0,
            total => (self.done.load(Relaxed) as f32 / total as f32).min(1.0),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Relaxed)
    }
}

struct Metered<R> {
    inner: R,
    progress: Arc<Progress>,
    limit: u64,
    start: Instant,
}

impl<R: Read> Metered<R> {
    fn new(inner: R, progress: Arc<Progress>, limit_kb: u32) -> Self {
        Self {
            inner,
            progress,
            limit: limit_kb as u64 * 1000,
            start: Instant::now(),
        }
    }
}

impl<R: Read> Read for Metered<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.progress.is_cancelled() {
            return Err(io::Error::other("cancelled"));
        }
        let read = self.inner.read(buffer)?;
        let done = self.progress.done.fetch_add(read as u64, Relaxed) + read as u64;
        if self.limit > 0 {
            let target = self.start + Duration::from_secs_f64(done as f64 / self.limit as f64);
            let now = Instant::now();
            if target > now {
                std::thread::sleep(target - now);
            }
        }
        Ok(read)
    }
}

/// Downloads and unpacks a release for a launcher; returns the folder it was installed to.
pub fn install(launcher: &Launcher, entry: &Entry, net: &Net, progress: Arc<Progress>) -> Result<PathBuf> {
    let (Origin::Url(url), Source::Provider(provider)) = (&entry.origin, entry.source) else {
        return Err("this version has no download".into());
    };
    let dir = launcher.dir(provider.category).ok_or("this launcher cannot use this tool")?;
    let name = &launcher.folder(entry);
    if progress.is_cancelled() {
        return Err("cancelled".into());
    }
    let body = agent(net).get(download_url(url, net.mirror.as_deref())).call()?.into_body();
    progress.total.store(body.content_length().unwrap_or(0), Relaxed);
    let reader = Metered::new(body.into_reader(), progress, net.limit_kb);
    let file = url.split('?').next().unwrap_or(url);
    match proton_core::archive_extension(file) {
        Some(".tar.xz") => unpack(lzma_rust2::XzReader::new(reader, true), dir, name),
        Some(".tar.gz" | ".tgz") => unpack(flate2::read::MultiGzDecoder::new(reader), dir, name),
        Some(".tar.zst" | ".tzst") => {
            let decoder = ruzstd::decoding::StreamingDecoder::new(reader).map_err(|e| e.to_string())?;
            unpack(decoder, dir, name)
        }
        other => Err(format!("cannot unpack {} archive", other.unwrap_or("this")).into()),
    }
}

/// Removes what a killed install left behind; a folder whose process still runs is in use.
fn sweep_staging(tools: &Path) {
    for path in fs::read_dir(tools).into_iter().flatten().flatten().map(|entry| entry.path()) {
        let name = folder_name(&path);
        let pid = name.strip_prefix(STAGING).and_then(|rest| rest.split_once('-')).and_then(|(pid, _)| pid.parse::<u32>().ok());
        if pid.is_some_and(|pid| !Path::new("/proc").join(pid.to_string()).exists()) && !path.join("old").exists() {
            let _ = fs::remove_dir_all(&path);
        }
    }
}

/// tar names only the file it failed on; the reason, such as a full disk, is the innermost error.
fn with_cause(error: &dyn std::error::Error) -> String {
    let cause = std::iter::successors(error.source(), |e| e.source()).last();
    cause.map_or_else(|| error.to_string(), |cause| format!("{cause} ({error})"))
}

fn unpack(mut archive: impl Read, tools: &Path, name: &str) -> Result<PathBuf> {
    if !proton_core::is_component(name) {
        return Err(format!("not a version name: {name}").into());
    }
    fs::create_dir_all(tools)?;
    // Beside its destination, so the finished version appears with one rename.
    sweep_staging(tools);
    let staging = tempfile::Builder::new().prefix(&format!("{STAGING}{}-", std::process::id())).tempdir_in(tools)?;
    let new = staging.path().join("new");
    fs::create_dir(&new)?;
    tar::Archive::new(&mut archive).unpack(&new).map_err(|e| with_cause(&e))?;
    // The decoder checks its checksum only at the end, which tar does not read to.
    io::copy(&mut archive, &mut io::sink())?;

    let entries = fs::read_dir(&new)?.collect::<io::Result<Vec<_>>>()?;
    let [folder] = entries.as_slice() else {
        return Err("the archive does not hold a single version folder".into());
    };
    if !folder.file_type()?.is_dir() {
        return Err("the archive does not hold a version folder".into());
    }
    // Named for the release, so the same version always lands in the same folder.
    let destination = tools.join(name);
    let old = staging.path().join("old");
    let replaces = destination.symlink_metadata().is_ok();
    if replaces {
        fs::rename(&destination, &old)?;
    }
    if let Err(e) = fs::rename(folder.path(), &destination) {
        if replaces {
            fs::rename(&old, &destination)?;
        }
        return Err(e.into());
    }
    Ok(destination)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    fn steam(root: &Path) -> Launcher {
        Launcher::new(Kind::Steam, "Steam", "steam", root.to_owned())
    }

    fn tools_dir(root: &Path) -> PathBuf {
        root.join("compatibilitytools.d")
    }

    fn archive(folder: &str) -> Vec<u8> {
        let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut tar = tar::Builder::new(gz);
        let mut header = tar::Header::new_gnu();
        header.set_size(5);
        header.set_mode(0o755);
        tar.append_data(&mut header, format!("{folder}/proton"), &b"hello"[..]).unwrap();
        let mut link = tar::Header::new_gnu();
        link.set_entry_type(tar::EntryType::Symlink);
        link.set_size(0);
        tar.append_link(&mut link, format!("{folder}/link"), "proton").unwrap();
        tar.into_inner().unwrap().finish().unwrap()
    }

    fn reader(bytes: &[u8], progress: &Arc<Progress>) -> impl Read {
        flate2::read::MultiGzDecoder::new(Metered::new(
            io::Cursor::new(bytes.to_vec()),
            progress.clone(),
            0,
        ))
    }

    #[test]
    fn download_url_uses_only_a_valid_https_mirror_for_github() {
        let url = "https://github.com/owner/repo/releases/download/v1/a.tar.gz";
        assert_eq!(download_url(url, None), url);
        assert_eq!(download_url(url, Some("")), url);
        assert_eq!(
            download_url(url, Some("https://mirror.example/")),
            format!("https://mirror.example/{url}")
        );
        assert_eq!(
            download_url(url, Some("https://mirror.example")),
            format!("https://mirror.example/{url}")
        );
        // Credentials, queries and plain HTTP are ignored.
        assert_eq!(download_url(url, Some("http://mirror.example")), url);
        assert_eq!(download_url(url, Some("https://user@mirror.example")), url);
        assert_eq!(download_url(url, Some("https://mirror.example/?a=1")), url);
        // Other hosts keep their URL.
        let other = "https://codeberg.org/luxtorpeda/luxtorpeda/releases/download/v1/a.tar.gz";
        assert_eq!(download_url(other, Some("https://mirror.example/")), other);
    }

    #[test]
    fn installs_replaces_lists_and_uninstalls() {
        let root = tempfile::tempdir().unwrap();
        let tools = tools_dir(root.path());
        let bytes = archive("GE-Proton1-1");
        for _ in 0..2 {
            let progress = Arc::default();
            let folder = unpack(reader(&bytes, &progress), &tools, "GE-Proton1-1").unwrap();
            assert_eq!(folder, tools.join("GE-Proton1-1"));
            let mode = fs::metadata(folder.join("proton")).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111);
            assert!(folder.join("link").is_symlink());
            assert_eq!(progress.done.load(Relaxed), bytes.len() as u64);
        }
        assert_eq!(fs::read_dir(&tools).unwrap().count(), 1, "staging is cleaned up");
        let installed = Installed::read(&steam(root.path())).unwrap();
        assert_eq!(installed.folders, [tools.join("GE-Proton1-1")]);

        let entry = Entry {
            source: Source::Provider(proton_core::provider("proton-ge").unwrap()),
            name: "GE-Proton1-1".into(),
            folder: "GE-Proton1-1".into(),
            size: None,
            origin: Origin::Url("u".into()),
            preview: false,
        };
        assert!(installed.has(&entry));
        assert_eq!(installed.folder_of(&entry), Some(tools.join("GE-Proton1-1").as_path()));
        // An archive that carries the architecture still finds its folder.
        let tagged = Entry { folder: "GE-Proton1-1-x86_64".into(), ..entry.clone() };
        assert!(installed.has(&tagged));
        assert_eq!(installed.tools(std::slice::from_ref(&entry))[0].source, entry.source);

        for bad in ["", ".", "..", "/", "../steamapps", "a/b", "a/.."] {
            assert!(uninstall(&steam(root.path()), &tools.join(bad)).is_err(), "{bad}");
        }
        uninstall(&steam(root.path()), &tools.join("GE-Proton1-1")).unwrap();
        uninstall(&steam(root.path()), &tools.join("GE-Proton1-1")).unwrap();
        assert!(Installed::read(&steam(root.path())).unwrap().folders.is_empty());
    }

    #[test]
    fn sweeps_only_folders_of_dead_installs() {
        let tools = tempfile::tempdir().unwrap();
        // Above the kernel's highest possible process id.
        let dead = tools.path().join(format!("{STAGING}4194305-a"));
        let replacing = tools.path().join(format!("{STAGING}4194305-b"));
        let live = tools.path().join(format!("{STAGING}{}-c", std::process::id()));
        for dir in [&dead.join("new"), &replacing.join("old"), &live, &tools.path().join("GE-Proton1-1")] {
            fs::create_dir_all(dir).unwrap();
        }
        sweep_staging(tools.path());
        assert!(!dead.exists());
        assert!(replacing.exists() && live.exists() && tools.path().join("GE-Proton1-1").exists());
    }

    #[test]
    fn a_cancelled_or_cut_download_leaves_nothing() {
        let root = tempfile::tempdir().unwrap();
        let bytes = archive("GE-Proton1-1");
        let cancelled = Arc::new(Progress::default());
        cancelled.cancel();
        assert!(unpack(reader(&bytes, &cancelled), root.path(), "GE-Proton1-1").is_err());
        assert!(unpack(reader(&bytes[..bytes.len() - 4], &Arc::default()), root.path(), "GE-Proton1-1").is_err());
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
    }

    fn release_json(value: &str) -> Vec<Release> {
        serde_json::from_str(value).unwrap()
    }

    /// The reference lists one archive per release: the default one for the machine.
    #[test]
    fn applies_provider_rules_to_releases() {
        let ge = proton_core::provider("proton-ge").unwrap();
        let releases = release_json(
            r#"[{"tag_name":"GE-Proton11-14","assets":[
                {"name":"GE-Proton11-14-x86_64.tar.gz","size":1,"browser_download_url":"a"},
                {"name":"GE-Proton11-14-aarch64.tar.gz","size":1,"browser_download_url":"b"},
                {"name":"GE-Proton11-14.sha512sum","size":1,"browser_download_url":"c"}]},
            {"tag_name":"GE-Proton11-13","draft":true,"assets":[
                {"name":"GE-Proton11-13-x86_64.tar.gz","size":1,"browser_download_url":"d"}]},
            {"tag_name":"GE-Proton11-12","prerelease":true,"assets":[
                {"name":"GE-Proton11-12-x86_64.tar.gz","size":1,"browser_download_url":"e"}]}]"#,
        );
        let tools = tools(ge, releases);
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].name, "GE-Proton11-14");
        assert_eq!(tools[0].folder, "GE-Proton11-14");
        assert_eq!(tools[0].source, Source::Provider(ge));
        let arm = if cfg!(target_arch = "aarch64") { "b" } else { "a" };
        assert_eq!(tools[0].origin, Origin::Url(arm.into()));
    }

    /// A preview release is listed when the project says its notes hold the version.
    #[test]
    fn lists_cachyos_previews() {
        let cachy = proton_core::provider("proton-cachyos").unwrap();
        let releases = release_json(
            r#"[{"tag_name":"cachyos-11.0-20261205-base-16-g7c7eb35b","prerelease":true,
                "body":"Version: cachyos-11.0-20261205-base-16-g7c7eb35b\n",
                "assets":[{"name":"proton-cachyos-11.0-20261205-base-16-g7c7eb35b-x86_64.tar.xz","size":1,"browser_download_url":"p"}]},
            {"tag_name":"cachyos-11.0-20261204-slr","assets":[
                {"name":"proton-cachyos-11.0-20261204-slr-x86_64.tar.xz","size":2,"browser_download_url":"s"}]}]"#,
        );
        let names: Vec<_> = tools(cachy, releases).into_iter().map(|e| e.name).collect();
        assert_eq!(names, [
            "cachyos-11.0-20261205-base-16-g7c7eb35b",
            "cachyos-11.0-20261204-slr",
        ]);
    }

    #[test]
    fn uninstall_removes_a_link_but_not_its_target() {
        let root = tempfile::tempdir().unwrap();
        let target = tempfile::tempdir().unwrap();
        let tools = tools_dir(root.path());
        fs::create_dir_all(&tools).unwrap();
        fs::write(target.path().join("proton"), b"hello").unwrap();
        std::os::unix::fs::symlink(target.path(), tools.join("GE-Proton1-1")).unwrap();
        assert_eq!(Installed::read(&steam(root.path())).unwrap().folders, [tools.join("GE-Proton1-1")]);
        uninstall(&steam(root.path()), &tools.join("GE-Proton1-1")).unwrap();
        assert!(Installed::read(&steam(root.path())).unwrap().folders.is_empty());
        assert!(target.path().join("proton").is_file());
    }

    const CONFIG: &str = "\"InstallConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"CompatToolMapping\"\n\t\t\t\t{\n\t\t\t\t\t\"100\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"name\"\t\t\"GE-Proton10-1\"\n\t\t\t\t\t\t\"config\"\t\t\"\"\n\t\t\t\t\t\t\"priority\"\t\t\"250\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t\t\"AutoUpdateWindowEnabled\"\t\t\"0\"\n\t\t\t}\n\t\t}\n\t}\n}\n";

    #[test]
    fn reads_and_changes_a_games_proton_tool() {
        let tools = compat_tools(CONFIG);
        assert_eq!(tools.get(&100).map(String::as_str), Some("GE-Proton10-1"));
        assert_eq!(tools.get(&200), None);

        // Update an existing entry.
        let updated = set_compat_tool(CONFIG, 100, Some("Proton Experimental")).unwrap();
        assert_eq!(compat_tools(&updated).get(&100).map(String::as_str), Some("Proton Experimental"));
        assert!(updated.contains("\"AutoUpdateWindowEnabled\""));

        // Add a new entry inside CompatToolMapping, before AutoUpdateWindowEnabled.
        let added = set_compat_tool(CONFIG, 200, Some("GE-Proton11-14")).unwrap();
        assert_eq!(compat_tools(&added).get(&200).map(String::as_str), Some("GE-Proton11-14"));
        assert_eq!(compat_tools(&added).get(&100).map(String::as_str), Some("GE-Proton10-1"));
        assert!(added.find("\"200\"").unwrap() < added.find("AutoUpdateWindowEnabled").unwrap());

        // Clear an entry: the game falls back to Steam's default.
        let cleared = set_compat_tool(CONFIG, 100, None).unwrap();
        assert!(!compat_tools(&cleared).contains_key(&100));
        assert!(cleared.contains("\"AutoUpdateWindowEnabled\""));
        assert_eq!(cleared.matches('}').count(), CONFIG.matches('}').count() - 1);

        // A config with no CompatToolMapping yet gets one inside Steam.
        let minimal = "\"InstallConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Steam\"\n\t\t{\n\t\t}\n\t}\n}\n";
        let made = set_compat_tool(minimal, 300, Some("GE-Proton11-14")).unwrap();
        assert_eq!(compat_tools(&made).get(&300).map(String::as_str), Some("GE-Proton11-14"));
        assert_eq!(made.matches('{').count(), made.matches('}').count());
        assert!(set_compat_tool("", 1, Some("x")).is_err());
        assert!(set_compat_tool(CONFIG, 100, Some("bad\"name")).is_err());
    }

    #[test]
    fn lists_installed_games_with_their_tool() {
        let root = tempfile::tempdir().unwrap();
        let library = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("steamapps")).unwrap();
        fs::create_dir_all(library.path().join("steamapps")).unwrap();
        fs::create_dir_all(root.path().join("config")).unwrap();
        let list = format!("\"0\"\n{{\n\t\"path\"\t\t\"{}\"\n}}", library.path().display());
        fs::write(root.path().join("steamapps/libraryfolders.vdf"), list).unwrap();
        fs::write(root.path().join("config/config.vdf"), CONFIG).unwrap();
        let manifest = |at: &Path, id: u32, name: &str, flags: u32| {
            let text = format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{flags}\"\n}}\n");
            fs::write(at.join(format!("steamapps/appmanifest_{id}.acf")), text).unwrap();
        };
        manifest(root.path(), 100, "Half-Life", 4);
        manifest(library.path(), 200, "Portal 2", 4);
        manifest(library.path(), 300, "Unfinished", 1026);
        manifest(root.path(), 1493710, "Proton Experimental", 4);
        let listed = self::games(root.path()).unwrap();
        let names: Vec<_> = listed.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["Half-Life", "Portal 2"]);
        assert_eq!(listed[0].tool.as_deref(), Some("GE-Proton10-1"));
        assert_eq!(listed[1].tool, None);

        set_game_tool(root.path(), 100, Some("GE-Proton11-14")).unwrap();
        assert!(root.path().join("config/config.vdf.proton-manager.bak").is_file());
        let listed = self::games(root.path()).unwrap();
        assert_eq!(listed[0].tool.as_deref(), Some("GE-Proton11-14"));
    }

    #[test]
    fn finds_valve_builds_in_every_library() {
        let root = tempfile::tempdir().unwrap();
        let library = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("steamapps")).unwrap();
        fs::create_dir(library.path().join("steamapps")).unwrap();
        let list = format!("\"0\"\n{{\n\t\"path\"\t\t\"{}\"\n}}", library.path().display());
        fs::write(root.path().join("steamapps/libraryfolders.vdf"), list).unwrap();
        let manifest = |at: &Path, id: u32, flags: u32| {
            let text = format!("\t\"StateFlags\"\t\t\"{flags}\"\n");
            fs::write(at.join(format!("steamapps/appmanifest_{id}.acf")), text).unwrap();
        };
        manifest(root.path(), 1493710, 6);
        manifest(library.path(), 2805730, 4);
        manifest(library.path(), 2348590, 1026);
        let names: Vec<_> = Installed::read(&steam(root.path()))
            .unwrap()
            .tools(&[])
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(names, ["Proton Experimental", "Proton 9.0"]);
    }

    #[test]
    fn caches_release_lists_and_reads_the_default_tool() {
        let cache = tempfile::tempdir().unwrap();
        let ge = proton_core::provider("proton-ge").unwrap();
        let text = r#"[{"tag_name":"GE-Proton11-14","assets":[
            {"name":"GE-Proton11-14-x86_64.tar.gz","size":1,"browser_download_url":"a"}]}]"#;
        save_cache(cache.path(), ge, text).unwrap();
        let cached = load_cache(cache.path(), ge).unwrap();
        let entries = parse_releases(ge, &cached).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "GE-Proton11-14");
        assert!(!entries[0].preview);

        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("config")).unwrap();
        fs::write(root.path().join("config/config.vdf"), CONFIG).unwrap();
        assert_eq!(default_tool(root.path()), None);
        set_game_tool(root.path(), 0, Some("GE-Proton11-14")).unwrap();
        assert_eq!(default_tool(root.path()).as_deref(), Some("GE-Proton11-14"));
        set_game_tool(root.path(), 0, None).unwrap();
        assert_eq!(default_tool(root.path()), None);
    }

    const LOCALCONFIG: &str = "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"100\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LaunchOptions\"\t\t\"-novid -fullscreen\"\n\t\t\t\t\t\t\"LastPlayed\"\t\t\"1700000000\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n";

    #[test]
    fn reads_and_changes_launch_options() {
        assert_eq!(launch_options_text(LOCALCONFIG, 100).as_deref(), Some("-novid -fullscreen"));
        assert_eq!(launch_options_text(LOCALCONFIG, 200), None);

        // Change an existing game.
        let changed = set_launch_options_text(LOCALCONFIG, 100, Some("MANGOHUD=1 %command% \"quoted\"")).unwrap();
        assert_eq!(
            launch_options_text(&changed, 100).as_deref(),
            Some("MANGOHUD=1 %command% \"quoted\"")
        );
        assert!(changed.contains("\"LastPlayed\""));

        // Add a game without an entry.
        let added = set_launch_options_text(LOCALCONFIG, 200, Some("-windowed")).unwrap();
        assert_eq!(launch_options_text(&added, 200).as_deref(), Some("-windowed"));
        assert_eq!(launch_options_text(&added, 100).as_deref(), Some("-novid -fullscreen"));
        assert_eq!(added.matches('{').count(), added.matches('}').count());

        // Clear an entry: the key is removed.
        let cleared = set_launch_options_text(LOCALCONFIG, 100, None).unwrap();
        assert_eq!(launch_options_text(&cleared, 100), None);
        assert!(cleared.contains("\"LastPlayed\""));
        let empty = set_launch_options_text(LOCALCONFIG, 100, Some("   ")).unwrap();
        assert_eq!(launch_options_text(&empty, 100), None);

        // The same id deeper inside another game is not this game.
        let nested = LOCALCONFIG.replacen("\"100\"\n\t\t\t\t\t{\n", "\"100\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"7\"\n\t\t\t\t\t\t{\n\t\t\t\t\t\t}\n", 1);
        assert_ne!(nested, LOCALCONFIG);
        let changed = set_launch_options_text(&nested, 7, Some("-x")).unwrap();
        assert_eq!(launch_options_text(&changed, 7).as_deref(), Some("-x"));
        assert_eq!(launch_options_text(&changed, 100).as_deref(), Some("-novid -fullscreen"));

        // A missing path is created inside the root section.
        let minimal = "\"UserLocalConfigStore\"\n{\n}\n";
        let made = set_launch_options_text(minimal, 300, Some("-dx11")).unwrap();
        assert_eq!(launch_options_text(&made, 300).as_deref(), Some("-dx11"));
        assert_eq!(made.matches('{').count(), made.matches('}').count());
        assert!(set_launch_options_text("", 1, Some("x")).is_err());
        assert!(set_launch_options_text(LOCALCONFIG, 100, Some("a\nb")).is_err());

        // Reading and writing through a fake Steam root keeps one backup.
        let root = tempfile::tempdir().unwrap();
        let profile = root.path().join("userdata/123/config");
        fs::create_dir_all(&profile).unwrap();
        fs::write(profile.join("localconfig.vdf"), LOCALCONFIG).unwrap();
        assert_eq!(launch_options_text(&fs::read_to_string(profile.join("localconfig.vdf")).unwrap(), 100).as_deref(), Some("-novid -fullscreen"));
        set_launch_options(root.path(), 100, Some("-windowed")).unwrap();
        assert_eq!(launch_options_text(&fs::read_to_string(profile.join("localconfig.vdf")).unwrap(), 100).as_deref(), Some("-windowed"));
        assert!(profile.join("localconfig.vdf.proton-manager.bak").is_file());
    }

    #[test]
    fn a_preview_release_is_marked_as_preview() {
        let cachy = proton_core::provider("proton-cachyos").unwrap();
        let releases = release_json(
            r#"[{"tag_name":"cachyos-11.0-20261205-base-16-g7c7eb35b","prerelease":true,
                "body":"Version: cachyos-11.0-20261205-base-16-g7c7eb35b\n",
                "assets":[{"name":"proton-cachyos-11.0-20261205-base-16-g7c7eb35b-x86_64.tar.xz","size":1,"browser_download_url":"p"}]}]"#,
        );
        let tools = tools(cachy, releases);
        assert_eq!(tools.len(), 1);
        assert!(tools[0].preview);

        let wine = proton_core::provider("wine-vanilla").unwrap();
        let text = r#"[{"tag_name":"12.0-rc2","assets":[
            {"name":"wine-12.0-rc2-amd64.tar.xz","size":1,"browser_download_url":"a"}]}]"#;
        assert!(parse_releases(wine, text).unwrap()[0].preview);
    }

    #[test]
    fn reads_gitlab_releases_and_zst_archives() {
        let provider = proton_core::provider("dxvk-gplasync-ph42on").unwrap();
        let text = r#"[{"tag_name":"v2.7.1-1","description":null,"assets":{"count":1,"links":[
            {"name":"dxvk-gplasync-v2.7.1-1.tar.gz","url":"u","direct_asset_url":"d"}]}}]"#;
        let entries = parse_releases(provider, text).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].origin, Origin::Url("d".into()));
        assert_eq!(entries[0].size, None);

        // `tar --zstd` of `vkd3d-proton-1/x64/d3d12.dll`, stored without compression.
        let mut tar = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(5);
        header.set_mode(0o644);
        tar.append_data(&mut header, "vkd3d-proton-1/x64/d3d12.dll", &b"hello"[..]).unwrap();
        let zst = ruzstd::encoding::compress_to_vec(
            &tar.into_inner().unwrap()[..],
            ruzstd::encoding::CompressionLevel::Uncompressed,
        );
        let dir = tempfile::tempdir().unwrap();
        let decoder = ruzstd::decoding::StreamingDecoder::new(&zst[..]).unwrap();
        let folder = unpack(decoder, dir.path(), "vkd3d-proton-1").unwrap();
        assert_eq!(fs::read(folder.join("x64/d3d12.dll")).unwrap(), b"hello");
    }

    #[test]
    fn an_update_moves_games_before_it_removes_the_old_version() {
        let root = tempfile::tempdir().unwrap();
        let launcher = steam(root.path());
        let (old, new) = (tools_dir(root.path()).join("old"), tools_dir(root.path()).join("new"));
        fs::create_dir_all(&old).unwrap();
        fs::create_dir_all(&new).unwrap();
        // The name Steam uses comes from the tool, not from its folder.
        let vdf = "\"compatibilitytools\"\n{\n  \"compat_tools\"\n  {\n    \"GE-Proton10-1\" // name\n    {\n";
        fs::write(old.join("compatibilitytool.vdf"), vdf).unwrap();
        fs::create_dir_all(root.path().join("config")).unwrap();
        fs::write(root.path().join("config/config.vdf"), CONFIG).unwrap();

        let keep = vec![(launcher.clone(), Change::Remove(old.clone()))];
        apply(keep).unwrap();
        assert!(old.is_dir(), "a game still uses it");

        let mut changes = replace(&launcher, &old, &new);
        assert_eq!(changes[0], Change::Tool(100, Some("new".into())));
        changes.reverse();
        apply(changes.into_iter().map(|change| (launcher.clone(), change)).collect()).unwrap();
        assert!(!old.exists());
        assert_eq!(games_using(root.path(), &new), [100]);

        let lutris = Launcher::new(Kind::Lutris, "Lutris", "lutris", root.path().to_owned());
        assert!(replace(&lutris, &new, &old).is_empty());
    }

    #[test]
    fn valve_tools_map_to_steams_names() {
        let names: Vec<_> = valve().iter().map(mapping_name).collect();
        for name in ["proton_experimental", "proton_9", "proton_63"] {
            assert!(names.iter().any(|n| n == name), "{name} in {names:?}");
        }
    }

    #[test]
    fn toggles_launch_options() {
        let on = toggle_option("-novid", "mangohud");
        assert_eq!(on, "mangohud %command% -novid");
        let both = toggle_option(&on, "PROTON_LOG=1");
        assert_eq!(both, "PROTON_LOG=1 mangohud %command% -novid");
        assert!(has_option(&both, "mangohud") && !has_option(&both, "mango"));
        let scope = toggle_option(&both, "gamescope -f --");
        assert_eq!(scope, "PROTON_LOG=1 mangohud gamescope -f -- %command% -novid");
        assert_eq!(toggle_option(&scope, "gamescope -f --"), both);
        assert_eq!(toggle_option(&toggle_option("", "mangohud"), "mangohud"), "");
    }
}
