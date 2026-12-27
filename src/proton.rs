use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs, io,
    io::Read,
    os::unix::fs::MetadataExt as _,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use proton_core::{escape_vdf, quoted, unescape_vdf, Api, Asset, Category, Provider};
use serde::Deserialize;

use crate::{
    catalog, download, folders,
    launcher::{Kind, Launcher},
    library, log, lutris,
    settings::Settings,
    shortcuts, store, tinkergame,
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

/// Installed like games, and none: the shared Windows libraries, and the Steam Linux Runtimes 1.0 to 4.0.
const NOT_GAMES: [u32; 5] = [228980, 1070560, 1391110, 1628350, 4183110];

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
    /// Known only by its name; its download is looked up when it is installed.
    Release,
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
    /// Checksum of the archive, when the host states it.
    pub sha256: Option<String>,
    /// A release file with checksums, and the name of the archive in it.
    pub sums: Option<(String, String)>,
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
            sha256: None,
            sums: None,
            preview: false,
        })
        .collect()
}

pub fn sources() -> Vec<Source> {
    std::iter::once(Source::Valve)
        .chain(catalog::providers().map(Source::Provider))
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
    #[serde(default)]
    digest: Option<String>,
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

pub fn agent(net: &Net) -> ureq::Agent {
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

pub fn cache_dir() -> Option<PathBuf> {
    Some(crate::launcher::xdg("XDG_CACHE_HOME", ".cache")?.join("proton-manager"))
}

fn cache_path(dir: &Path, provider: &Provider) -> PathBuf {
    if catalog::is_added(provider) && !provider.id.starts_with("custom-") {
        // The list of another address must not pass for this one.
        return dir.join(format!("{}-{}.json", provider.id, crate::library::number(provider.api.endpoint())));
    }
    dir.join(format!("{}.json", provider.id))
}

fn save_cache(dir: &Path, provider: &Provider, list: &Answer) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let path = cache_path(dir, provider);
    let tag = path.with_extension("etag");
    // A tag must never stand beside the list of another answer.
    match fs::remove_file(&tag) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => fs::write(path, &list.text)?,
    }
    list.etag.as_ref().map_or(Ok(()), |etag| fs::write(tag, etag))
}

fn load_cache(dir: &Path, provider: &Provider) -> Option<String> {
    fs::read_to_string(cache_path(dir, provider)).ok()
}

/// The bytes in a folder; what cannot be read counts as nothing.
pub fn size_of(dir: &Path) -> u64 {
    // A file with several names takes its place on the disk once.
    fn add(dir: &Path, seen: &mut HashSet<(u64, u64)>) -> u64 {
        let entries = fs::read_dir(dir).into_iter().flatten().flatten();
        let size = |entry: fs::DirEntry| match entry.metadata() {
            Ok(meta) if meta.is_dir() => add(&entry.path(), seen),
            Ok(meta) if meta.nlink() == 1 || seen.insert((meta.dev(), meta.ino())) => meta.len(),
            _ => 0,
        };
        entries.map(size).sum()
    }
    add(dir, &mut HashSet::new())
}

/// Removes cached release lists, unfinished downloads and the kept OptiScaler archive from the cache folder.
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

/// `None` when the list is still the one with this tag.
fn fetch_releases(provider: &'static Provider, net: &Net, etag: Option<&str>) -> Result<Option<Answer>> {
    let query = match provider.api {
        Api::Actions(_) => "per_page=30&status=success&branch=master",
        _ => "per_page=100&page=1",
    };
    ask(provider, &format!("{}?{query}", provider.api.endpoint()), net, etag)
}

/// One release by its tag, for those too old for the release list.
pub fn release(provider: &'static Provider, tag: &str, net: &Net) -> Result<Entry> {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+');
    if !proton_core::is_component(tag) || !tag.chars().all(plain) {
        return Err(format!("not a version name: {tag}").into());
    }
    let list = provider.api.endpoint();
    let url = match provider.api {
        Api::GitHub(_) | Api::Forgejo(_) => format!("{list}/tags/{tag}"),
        Api::GitLab(_) => format!("{list}/{tag}"),
        Api::Actions(_) => return Err(format!("no version {tag}").into()),
    };
    let answer = ask(provider, &url, net, None).map_err(|e| format!("no version {tag} ({e})"))?;
    let text = answer.ok_or("the server sent no answer")?.text;
    let entry = parse_releases(provider, &format!("[{text}]"))?.pop();
    entry.ok_or_else(|| format!("{tag} has no archive for this computer").into())
}

struct Answer {
    text: String,
    etag: Option<String>,
}

fn ask(provider: &Provider, url: &str, net: &Net, etag: Option<&str>) -> Result<Option<Answer>> {
    let mut request = agent(net)
        .get(url)
        .header("Accept", "application/vnd.github.v3+json");
    let github = matches!(provider.api, Api::GitHub(_) | Api::Actions(_));
    if let Some(token) = net.token.as_deref().map(str::trim).filter(|value| github && !value.is_empty()) {
        request = request.header("Authorization", &format!("Bearer {token}"));
    }
    if let Some(etag) = etag {
        request = request.header("If-None-Match", etag);
    }
    let mut response = match request.call() {
        Err(ureq::Error::StatusCode(403 | 429)) if github => return Err(crate::i18n::t("github_limit").into()),
        response => response?,
    };
    if response.status() == 304 {
        return Ok(None);
    }
    let etag = response.headers().get("etag").and_then(|tag| tag.to_str().ok()).map(str::to_owned);
    Ok(Some(Answer { text: response.body_mut().read_to_string()?, etag }))
}

/// The version of this app that is offered, when it is newer than this one.
pub fn newer_app(net: &Net) -> Result<Option<String>> {
    #[derive(Deserialize)]
    struct Latest {
        tag_name: String,
    }
    let answer = agent(net).get("https://api.github.com/repos/pranavo72bex/proton-manager/releases/latest").call();
    // There is no release yet.
    if matches!(answer, Err(ureq::Error::StatusCode(404))) {
        return Ok(None);
    }
    let text = answer?.body_mut().read_to_string()?;
    let latest = serde_json::from_str::<Latest>(&text)?.tag_name;
    Ok(is_newer(&latest, env!("CARGO_PKG_VERSION")).then_some(latest))
}

fn is_newer(tag: &str, own: &str) -> bool {
    let parts = |text: &str| text.trim_start_matches('v').split('.').map(|part| part.parse::<u32>().ok()).collect::<Option<Vec<_>>>();
    matches!((parts(tag), parts(own)), (Some(tag), Some(own)) if tag > own)
}

fn parse_releases(provider: &'static Provider, text: &str) -> Result<Vec<Entry>> {
    let releases = match provider.api {
        Api::Actions(_) => action_releases(provider, serde_json::from_str(text)?),
        _ => serde_json::from_str(text)?,
    };
    Ok(tools(provider, releases))
}

#[derive(Deserialize)]
struct Runs {
    workflow_runs: Vec<Run>,
}

#[derive(Deserialize)]
struct Run {
    id: u64,
    run_number: u64,
    head_sha: String,
    head_branch: Option<String>,
    event: String,
    conclusion: Option<String>,
}

/// The newest builds of a workflow, as releases. GitHub gives artifacts only to
/// signed-in users, so nightly.link serves them. GitHub deletes them after a while.
fn action_releases(provider: &'static Provider, runs: Runs) -> Vec<Release> {
    runs.workflow_runs
        .into_iter()
        // A pull request from a fork can also come from a branch called master.
        .filter(|run| {
            matches!(run.event.as_str(), "push" | "schedule" | "workflow_dispatch")
                && run.head_branch.as_deref() == Some("master")
                && run.conclusion.as_deref() == Some("success")
        })
        .take(5)
        .map(|run| {
            let name = format!("{}.zip", provider.variants[0].format.replace("$sha", &run.head_sha));
            let project = provider.repository.replace("https://github.com/", "https://nightly.link/");
            Release {
                tag_name: run.run_number.to_string(),
                body: String::new(),
                prerelease: false,
                draft: false,
                assets: WireAssets::Files(vec![WireAsset {
                    browser_download_url: format!("{project}/actions/runs/{}/{name}", run.id),
                    name,
                    size: 0,
                    digest: None,
                }]),
            }
        })
        .collect()
}

/// How long a release list is used without asking the host again.
const CACHE_TIME: Duration = Duration::from_secs(15 * 60);

/// One provider for each release list: several providers can share one.
pub fn feeds() -> Vec<&'static Provider> {
    let mut seen = HashSet::new();
    catalog::providers().filter(|provider| seen.insert(provider.api.endpoint())).collect()
}

/// The release lists on this computer, however old, without asking the network.
pub fn cached_releases() -> Vec<Entry> {
    let Some(dir) = cache_dir() else { return Vec::new() };
    catalog::providers()
        .filter_map(|provider| {
            let feed = feeds().into_iter().find(|feed| feed.api.endpoint() == provider.api.endpoint())?;
            parse_releases(provider, &load_cache(&dir, feed)?).ok()
        })
        .flatten()
        .collect()
}

/// Reads a release list, for every provider that shares it. A recent list comes
/// from the cache unless `fresh`. When a new list cannot be loaded, the saved one
/// comes with the reason.
pub fn releases(feed: &'static Provider, net: &Net, fresh: bool) -> Result<(Vec<Entry>, Option<String>)> {
    let parse = |text: &str| -> Result<Vec<Entry>> {
        let mut entries = Vec::new();
        for provider in catalog::providers().filter(|p| p.api.endpoint() == feed.api.endpoint()) {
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
            return Ok((entries, None));
        }
    let saved = cached().and_then(|text| parse(&text).ok());
    let path = dir.as_ref().map(|dir| cache_path(dir, feed));
    let etag = path.as_ref().filter(|_| saved.is_some()).and_then(|path| fs::read_to_string(path.with_extension("etag")).ok());
    let loaded = fetch_releases(feed, net, etag.as_deref()).and_then(|answer| match answer {
        Some(list) => {
            let entries = parse(&list.text)?;
            if let Some(dir) = &dir {
                let _ = save_cache(dir, feed, &list);
            }
            Ok(Some(entries))
        }
        None => {
            // The saved list counts as new again.
            let file = path.as_ref().map(|path| fs::File::options().append(true).open(path));
            let _ = file.map(|file| file.and_then(|file| file.set_modified(std::time::SystemTime::now())));
            Ok(None)
        }
    });
    match (loaded, saved) {
        (Ok(Some(entries)), _) | (Ok(None), Some(entries)) => Ok((entries, None)),
        (Ok(None), None) => Err("the server sent no list".into()),
        (Err(e), Some(entries)) => Ok((entries, Some(e.to_string()))),
        (Err(e), None) => Err(e),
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
            let sums: HashMap<String, String> = files
                .iter()
                .filter_map(|file| Some((file.browser_download_url.clone(), file.digest.as_deref()?.strip_prefix("sha256:")?.to_owned())))
                .collect();
            let sums_file = |archive: &str| {
                let fits = |file: &&WireAsset| {
                    let name = file.name.to_lowercase();
                    let own = name.strip_prefix(&archive.to_lowercase()).is_some_and(|rest| matches!(rest, ".sha256" | ".sha256sum"));
                    own || matches!(name.as_str(), "sha256sums" | "sha256sums.txt" | "sha256sum.txt")
                };
                files.iter().find(fits).map(|file| (file.browser_download_url.clone(), archive.to_owned()))
            };
            let sums_files: HashMap<String, (String, String)> =
                files.iter().filter_map(|file| Some((file.browser_download_url.clone(), sums_file(&file.name)?))).collect();
            let mut assets: Vec<Asset> = files
                .into_iter()
                .filter(|asset| {
                    !asset.name.is_empty()
                        && !asset.browser_download_url.is_empty()
                        && (!catalog::is_added(provider) || asset.browser_download_url.starts_with("https://"))
                        && proton_core::is_archive(&asset.name)
                })
                .map(|asset| Asset {
                    name: asset.name,
                    url: asset.browser_download_url,
                    size: asset.size,
                })
                .collect();
            if let Some(url) = tinkergame::source_url(provider, &release.tag_name) {
                assets = vec![Asset { name: format!("{}.zip", provider.id), url, size: 0 }];
            }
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
                name: if provider.category == Category::Proton
                    && !tool.name.trim_start_matches('v').starts_with(|c: char| c.is_ascii_digit())
                {
                    tool.name
                } else {
                    tool.folder.clone()
                },
                folder: tool.folder,
                // GitLab does not state sizes.
                size: Some(tool.size).filter(|size| *size > 0),
                sha256: sums.get(&tool.url).cloned(),
                sums: sums_files.get(&tool.url).cloned(),
                origin: Origin::Url(tool.url),
                // Wine builds do not flag release candidates, and workflows flag nothing.
                preview: release.prerelease
                    || release.tag_name.contains("-rc")
                    || (matches!(provider.api, Api::Actions(_)) && provider.category != Category::Proton),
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
        if let Some(run) = url.strip_prefix("https://nightly.link/") {
            return Some(format!("https://github.com/{}", run.rsplit_once('/')?.0));
        }
        let (project, file) = url.split_once("/releases/download/")?;
        Some(format!("{project}/releases/tag/{}", file.rsplit_once('/')?.0))
    }
}

#[derive(Clone, Default)]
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
                        // An added folder can hold anything, and what is listed can be removed.
                        let tool = launcher.kind != Kind::Custom || folders::is_whole(&path).is_some();
                        if tool && path.is_dir() && !folder_name(&path).starts_with(STAGING) {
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
            Origin::Url(_) | Origin::Release | Origin::Folder(_) => self.folder_of(entry).is_some(),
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
                    sha256: None,
                    sums: None,
                    preview: known.is_some_and(|entry| entry.preview),
                }
            }))
            .collect()
    }

    /// The newest stable release of each installed provider that lacks it, with
    /// the newest installed version, which it replaces.
    pub fn updates(&self, online: &[Entry], kept: &[PathBuf]) -> Vec<Update> {
        let mut updates = Vec::new();
        for provider in catalog::providers() {
            let mut stable = online
                .iter()
                .filter(|entry| entry.source == Source::Provider(provider) && !entry.preview)
                .peekable();
            let Some(latest) = stable.peek().copied().filter(|latest| !self.has(latest)) else {
                continue;
            };
            if let Some(old) = stable.find_map(|entry| self.folder_of(entry).filter(|folder| !kept.iter().any(|path| path == folder))) {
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

/// An installed game and the Proton tool it is set to use.
#[derive(Clone, Debug, Default, PartialEq)]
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
    /// The program of a non-Steam game.
    pub program: Option<PathBuf>,
    /// The settings file of a Lutris game.
    pub settings: serde_json::Value,
    /// The command that starts the game, when its launcher has no address for it.
    pub start: Vec<String>,
    /// Only the launcher itself can change the tool.
    pub fixed_tool: bool,
}

pub fn libraries(root: &Path) -> Vec<PathBuf> {
    read_libraries(root, &mut Vec::new())
}

fn read_libraries(root: &Path, problems: &mut Vec<String>) -> Vec<PathBuf> {
    let mut all = vec![root.to_path_buf()];
    // Steam keeps two copies of the list, and either can be missing or old.
    for file in ["steamapps/libraryfolders.vdf", "config/libraryfolders.vdf"] {
        let list = read_or_note(&root.join(file), problems, |path| Ok(fs::read_to_string(path)?)).unwrap_or_default();
        all.extend(vdf_values(&list, "path").map(PathBuf::from));
    }
    let mut seen = HashSet::new();
    all.retain(|library| seen.insert(fs::canonicalize(library).unwrap_or_else(|_| library.clone())));
    all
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
        Origin::Url(_) | Origin::Release => entry.folder.clone(),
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
            sha256: None,
            sums: None,
            preview: false,
        })
        .collect()
}

/// The content of a file, or `None` with a line in `problems` when it is there and cannot be used.
pub fn read_or_note<T>(path: &Path, problems: &mut Vec<String>, read: impl FnOnce(&Path) -> Result<T>) -> Option<T> {
    match read(path) {
        Ok(content) => Some(content),
        Err(e) => {
            let missing = e.downcast_ref::<io::Error>().is_some_and(|e| e.kind() == io::ErrorKind::NotFound);
            if !missing {
                problems.push(format!("{}: {e}", path.display()));
            }
            None
        }
    }
}

/// The games of any launcher that has a readable library.
pub fn library(launcher: &Launcher) -> Result<Vec<Game>> {
    library_with_problems(launcher).map(|(games, _)| games)
}

/// The games, and the files that could not be read, whose games are missing or lack their settings.
pub fn library_with_problems(launcher: &Launcher) -> Result<(Vec<Game>, Vec<String>)> {
    let mut problems = Vec::new();
    let games = match launcher.kind {
        Kind::Steam => games(&launcher.root, &mut problems)?,
        Kind::Lutris => lutris::games(&launcher.root, &mut problems)?,
        _ => library::games(launcher, &mut problems)?,
    };
    Ok((games, problems))
}

/// A game that would lose its tool with a folder.
#[derive(Clone, Debug)]
pub struct User {
    pub launcher: Launcher,
    /// 0 is the default for all games of Steam.
    pub app_id: u32,
    /// Empty for the default.
    pub name: String,
    /// Only the launcher itself can give this game another tool.
    pub fixed: bool,
}

/// The games of every launcher that would lose their tool with this folder.
pub fn users(launchers: &[Launcher], tool: &Path) -> Result<Vec<User>> {
    let mut users = Vec::new();
    for launcher in launchers.iter().filter(|launcher| launcher.has_library()) {
        let names = names_for(launcher, tool)?;
        if names.is_empty() {
            continue;
        }
        let games = library(launcher).map_err(|e| format!("{}: {e}", launcher.name))?;
        let user = |app_id, name, fixed| User { launcher: launcher.clone(), app_id, name, fixed };
        if launcher.kind == Kind::Steam {
            // Steam also remembers the tool of games that are not installed now.
            for (id, _) in compat_tools(&steam_config(&launcher.root)?).into_iter().filter(|(_, name)| names.contains(name)) {
                let title = games.iter().find(|game| game.app_id == id).map(|game| game.name.clone());
                users.push(user(id, title.unwrap_or_else(|| if id == 0 { String::new() } else { format!("App {id}") }), false));
            }
        } else {
            let games = games.into_iter().filter(|game| game.tool.as_ref().is_some_and(|name| names.contains(name)));
            // Bottles has no default runner to go back to.
            let fixed = |game: &Game| game.fixed_tool || launcher.kind == Kind::Bottles;
            users.extend(games.map(|game| user(game.app_id, game.name.clone(), fixed(&game))));
        }
    }
    Ok(users)
}

/// What a launcher calls this tool folder; nothing when it cannot run games with it.
fn names_for(launcher: &Launcher, tool: &Path) -> Result<HashSet<String>> {
    let real = |path: &Path| fs::canonicalize(path).ok();
    let place = |path: &Path| Some((real(path.parent()?)?, path.file_name()?.to_owned()));
    // Without a link, only the link itself is lost.
    let target = if tool.is_symlink() { None } else { real(tool) };
    let name = |path: &Path| if launcher.kind == Kind::Steam { tool_name(path) } else { folder_name(path) };
    let mut names = HashSet::new();
    let mut own_copy = false;
    for dir in launcher.dirs() {
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("{}: {e}", dir.display()).into()),
        };
        for entry in entries {
            let path = entry?.path();
            if (place(&path).is_some() && place(&path) == place(tool)) || (target.is_some() && real(&path) == target) {
                names.insert(name(&path));
            } else if path.file_name() == tool.file_name() {
                own_copy = true;
            }
        }
    }
    let listed = launcher.dirs().iter().any(|dir| tool.parent() == Some(*dir));
    // Lutris and Heroic also run the tools in Steam's folder, by name.
    if names.is_empty() && !own_copy && (listed || !matches!(launcher.kind, Kind::Steam | Kind::Bottles)) {
        names.insert(name(tool));
    }
    Ok(names)
}

/// Steam's settings; empty before Steam wrote them.
fn steam_config(root: &Path) -> io::Result<String> {
    match fs::read_to_string(root.join("config/config.vdf")) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        text => text,
    }
}

/// Every installed Steam game, from every library, with its current tool.
pub fn games(root: &Path, problems: &mut Vec<String>) -> Result<Vec<Game>> {
    let mapped = compat_tools(&steam_config(root)?);
    let text = |path: &Path| Ok(fs::read_to_string(path)?);
    let local = localconfig(root).and_then(|path| read_or_note(&path, problems, text)).unwrap_or_default();
    let mut options = launch_options(&local);
    let mut games = Vec::new();
    let mut seen = HashSet::new();
    for library in read_libraries(root, problems) {
        let directory = library.join("steamapps");
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("{}: {e}", directory.display()).into()),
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
            if !seen.insert(app_id) || VALVE.iter().any(|&(_, valve_id)| valve_id == app_id) || NOT_GAMES.contains(&app_id) {
                continue;
            }
            let Some(text) = read_or_note(&entry.path(), problems, text) else {
                continue;
            };
            if !fully_installed(&text) {
                continue;
            }
            let Some(name) = vdf_values(&text, "name").next().filter(|name| !name.starts_with("Steam Linux Runtime")) else {
                continue;
            };
            let folder = vdf_values(&text, "installdir").next().unwrap_or_default();
            // Steam translates the name of a runtime, and not its folder.
            if name.is_empty() || folder.starts_with("SteamLinuxRuntime") {
                continue;
            }
            let launch_options = options.remove(&app_id).filter(|value| !value.is_empty());
            games.push(Game {
                app_id,
                name: name.to_owned(),
                tool: mapped.get(&app_id).cloned(),
                launch_options,
                folder: directory.join("common").join(folder),
                prefix: directory.join(format!("compatdata/{app_id}")),
                program: None,
                settings: serde_json::Value::Null,
                start: Vec::new(),
                fixed_tool: false,
            });
        }
    }
    // A broken shortcuts file must not hide the other games.
    let read = |path: &Path| shortcuts::games(&fs::read(path)?, root);
    let shortcuts = shortcuts_file(root).and_then(|path| read_or_note(&path, problems, read));
    for game in shortcuts.into_iter().flatten() {
        if seen.insert(game.app_id) {
            games.push(Game { tool: mapped.get(&game.app_id).cloned(), ..game });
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

/// The localconfig.vdf of the Steam profile that was used last.
pub fn localconfig(root: &Path) -> Option<PathBuf> {
    fs::read_dir(root.join("userdata"))
        .ok()?
        .filter_map(|entry| Some(entry.ok()?.path().join("config/localconfig.vdf")))
        .filter(|path| path.is_file())
        .max_by_key(|path| path.metadata().and_then(|meta| meta.modified()).ok())
}

pub fn shortcuts_file(root: &Path) -> Option<PathBuf> {
    Some(localconfig(root)?.with_file_name("shortcuts.vdf"))
}

/// The launch options of every game in a localconfig.vdf text.
fn launch_options(text: &str) -> HashMap<u32, String> {
    let lines: Vec<&str> = text.lines().collect();
    let path = ["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"];
    let apps = path.iter().try_fold((0, lines.len()), |(from, to), key| {
        find_child(&lines, key, from, to).map(|(header, end)| (header + 1, end))
    });
    let Some((from, to)) = apps else {
        return HashMap::new();
    };
    let mut found = HashMap::new();
    let (mut depth, mut app) = (0, None);
    for line in lines[from..to].iter().map(|line| line.trim()) {
        match line {
            "{" => depth += 1,
            "}" => depth -= 1,
            _ if depth == 1 => app = quoted(line).first().and_then(|id| id.parse().ok()),
            _ if line.starts_with("\"LaunchOptions\"") => {
                if let (Some(app), Some(value)) = (app, quoted(line).get(1)) {
                    found.entry(app).or_insert_with(|| unescape_vdf(value));
                }
            }
            _ => {}
        }
    }
    found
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

/// Writes a game's launch options in the Steam profile.
fn set_launch_options(files: &mut Files, root: &Path, app_id: u32, value: Option<&str>) -> Result<()> {
    if shortcuts::is_shortcut(app_id) {
        let path = shortcuts_file(root).ok_or("Steam's profile configuration is unavailable")?;
        return files.edit(&path, |bytes| shortcuts::set_launch_options(bytes, app_id, value));
    }
    let path = localconfig(root).ok_or("Steam's profile configuration is unavailable")?;
    files.edit_text(&path, |text| set_launch_options_text(text, app_id, value))
}

/// The files that a batch of edits changes, so that each is read and written once.
#[derive(Default)]
pub struct Files(BTreeMap<PathBuf, Vec<u8>>);

impl Files {
    /// A failed edit leaves the content as it was.
    pub fn edit(&mut self, path: &Path, change: impl FnOnce(&[u8]) -> Result<Vec<u8>>) -> Result<()> {
        let path = fs::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let new = match self.0.get(&path) {
            Some(bytes) => change(bytes)?,
            None => change(&fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?)?,
        };
        self.0.insert(path, new);
        Ok(())
    }

    pub fn edit_text(&mut self, path: &Path, change: impl FnOnce(&str) -> Result<String>) -> Result<()> {
        self.edit(path, |bytes| Ok(change(std::str::from_utf8(bytes)?)?.into_bytes()))
    }

    /// Writes nothing when one of the files cannot be written.
    pub fn save(self) -> Result<()> {
        for path in self.0.keys() {
            store::replaceable(path)?;
        }
        self.0.iter().try_for_each(|(path, bytes)| save(path, bytes))
    }
}

/// Changes a launcher's config file in one step, so a crash cannot leave half a
/// file. The first change keeps a backup beside it.
pub fn save(path: &Path, bytes: &[u8]) -> Result<()> {
    let path = fs::canonicalize(path)?;
    if fs::read(&path)? != bytes {
        store::writable(&path)?;
        let mut backup = path.clone().into_os_string();
        backup.push(".proton-manager.bak");
        if !Path::new(&backup).exists() {
            fs::copy(&path, &backup)?;
        }
        let mut file = tempfile::NamedTempFile::new_in(path.parent().ok_or("no folder")?)?;
        io::Write::write_all(&mut file, bytes)?;
        file.as_file().set_permissions(fs::metadata(&path)?.permissions())?;
        file.as_file().sync_all()?;
        file.persist(&path)?;
    }
    Ok(())
}

/// One edit to a launcher's files. Steam overwrites them when it closes, so
/// edits wait until it is not running.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// A game's tool; app 0 is the default for every game.
    Tool(u32, Option<String>),
    LaunchOptions(u32, Option<String>),
    /// A key of a Lutris game's settings file; null removes it.
    Setting(u32, &'static str, &'static str, serde_json::Value),
    /// Removes a replaced version, once no game uses it.
    Remove(PathBuf),
}

/// Edits and the launcher each belongs to.
pub type Edits = Vec<(Launcher, Change)>;

impl Change {
    /// True when both edit the same value, so the later one wins.
    pub fn same_target(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Tool(a, _), Self::Tool(b, _)) | (Self::LaunchOptions(a, _), Self::LaunchOptions(b, _)) => a == b,
            (Self::Setting(a, section, key, _), Self::Setting(b, other_section, other_key, _)) => {
                (a, section, key) == (b, other_section, other_key)
            }
            _ => false,
        }
    }

    fn apply(&self, launcher: &Launcher, files: &mut Files) -> Result<()> {
        let root = &launcher.root;
        match self {
            Self::Tool(app_id, tool) if launcher.kind == Kind::Lutris => {
                lutris::set(files, launcher, *app_id, &[("wine", "version", serde_json::json!(tool))])
            }
            Self::LaunchOptions(app_id, value) if launcher.kind == Kind::Lutris => {
                lutris::set(files, launcher, *app_id, &lutris::launch_option_edits(value.as_deref()))
            }
            Self::Setting(app_id, section, key, value) => lutris::set(files, launcher, *app_id, &[(section, key, value.clone())]),
            Self::Tool(app_id, tool) if launcher.kind != Kind::Steam => library::set_tool(files, launcher, *app_id, tool.as_deref()),
            Self::Tool(app_id, tool) => set_game_tool(files, root, *app_id, tool.as_deref()),
            Self::LaunchOptions(app_id, value) => set_launch_options(files, root, *app_id, value.as_deref()),
            Self::Remove(_) => Ok(()),
        }
    }
}

/// True when another version has the same name for Steam, so its games keep a tool.
fn has_twin(path: &Path) -> bool {
    let name = tool_name(path);
    let beside = path.parent().and_then(|dir| fs::read_dir(dir).ok());
    beside.into_iter().flatten().flatten().any(|entry| {
        let other = entry.path();
        other != path && !entry.file_name().to_string_lossy().starts_with('.') && other.is_dir() && tool_name(&other) == name
    })
}

/// Splits edits into those that wait for their launcher to close, and those that can be saved now.
/// A version is not removed while a game anywhere still waits for another one.
pub fn split_waiting(changes: Edits, mut running: impl FnMut(&Launcher) -> bool) -> (Edits, Edits) {
    let (mut waiting, ready): (Vec<_>, Vec<_>) = changes.into_iter().partition(|(launcher, _)| running(launcher));
    let moves = waiting.iter().any(|(_, change)| matches!(change, Change::Tool(..)));
    let (kept, ready) = ready.into_iter().partition(|(_, change)| moves && matches!(change, Change::Remove(_)));
    waiting.extend::<Edits>(kept);
    (waiting, ready)
}

/// The edits that take a version away from its games and then remove it, with regard to the edits
/// that still wait. Fails when only the launcher itself can change one of the games.
pub fn retire(launcher: &Launcher, path: &Path, users: &[User], waiting: &[(Launcher, Change)]) -> Result<Edits> {
    if let Some(user) = users.iter().find(|user| user.fixed) {
        return Err(format!("{} uses it, choose another one for it in {} first", user.name, user.launcher.name).into());
    }
    let mut changes: Vec<_> = users.iter().map(|user| (user.launcher.clone(), Change::Tool(user.app_id, None))).collect();
    for (owner, change) in waiting {
        let Change::Tool(app_id, tool) = change else { continue };
        let reset = (owner.clone(), Change::Tool(*app_id, None));
        // The last edit of a game counts: it can already choose another version, or only now choose this one.
        changes.retain(|known| *known != reset);
        if let Some(tool) = tool && names_for(owner, path)?.contains(tool) {
            if owner.kind == Kind::Bottles {
                return Err(format!("a game in {} waits for it", owner.name).into());
            }
            changes.push(reset);
        }
    }
    changes.push((launcher.clone(), Change::Remove(path.to_owned())));
    Ok(changes)
}

/// Applies every change, and reports the first failure. Versions are removed last, and only
/// when all edits worked and no game of these launchers uses them.
pub fn apply(changes: Vec<(Launcher, Change)>, launchers: &[Launcher]) -> Result<()> {
    let mut files = Files::default();
    let mut result = Ok(());
    for (launcher, change) in &changes {
        result = result.and(change.apply(launcher, &mut files));
    }
    result = result.and(files.save());
    for (launcher, change) in &changes {
        if let (Ok(()), Change::Remove(path)) = (&result, change) {
            result = remove_unused(launcher, path, launchers);
        }
    }
    result
}

fn remove_unused(launcher: &Launcher, path: &Path, launchers: &[Launcher]) -> Result<()> {
    let twin = has_twin(path);
    let user = users(launchers, path)?.into_iter().find(|user| !(twin && user.launcher.kind == Kind::Steam));
    match user {
        Some(user) => {
            let game = if user.name.is_empty() { "the default" } else { &user.name };
            Err(format!("{} was kept: {game} uses it in {}", folder_name(path), user.launcher.name).into())
        }
        None => uninstall(launcher, path),
    }
}

/// What an update still has to do: move the games to the new version, then remove
/// the old one. Only the games of Steam move; the old version stays while another launcher uses it.
pub fn replace(launchers: &[Launcher], launcher: &Launcher, old: &Path, new: &Path) -> Result<Vec<Change>> {
    if launcher.kind != Kind::Steam {
        return Ok(Vec::new());
    }
    let name = tool_name(new);
    let (own, others): (Vec<_>, Vec<_>) = users(launchers, old)?.into_iter().partition(|user| user.launcher == *launcher);
    let mut changes: Vec<Change> = own.into_iter().map(|user| Change::Tool(user.app_id, Some(name.clone()))).collect();
    if others.is_empty() {
        changes.push(Change::Remove(old.to_owned()));
    }
    Ok(changes)
}

/// The default compatibility tool in Steam's config.vdf (AppID 0), if one is set.
pub fn default_tool(root: &Path) -> Option<String> {
    let text = fs::read_to_string(root.join("config/config.vdf")).ok()?;
    compat_tools(&text).get(&0).cloned()
}

/// The release a game names while it is not installed, when its project is known.
pub fn missing_version(launcher: &Launcher, installed: &Installed, tool: &str) -> Option<Entry> {
    let provider = proton_core::provider("proton-ge")?;
    let (major, minor) = tool.strip_prefix("GE-Proton")?.split_once('-')?;
    let number = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
    if !number(major) || !number(minor) || !launcher.supports(Source::Provider(provider)) {
        return None;
    }
    let entry = Entry {
        source: Source::Provider(provider),
        name: tool.into(),
        folder: tool.into(),
        size: None,
        origin: Origin::Release,
        sha256: None,
        sums: None,
        preview: false,
    };
    (!installed.has(&entry) && !system_tools().iter().any(|system| system.folder == tool)).then_some(entry)
}

/// Writes a game's tool in Steam's config.vdf.
fn set_game_tool(files: &mut Files, root: &Path, app_id: u32, tool: Option<&str>) -> Result<()> {
    files.edit_text(&root.join("config/config.vdf"), |text| set_compat_tool(text, app_id, tool))
}

/// Removes a tool, which must be directly in one of the launcher's tool folders.
pub fn uninstall(launcher: &Launcher, path: &Path) -> Result<()> {
    let inside = path.parent().is_some_and(|parent| launcher.dirs().contains(&parent));
    if !inside || path.file_name().is_none() {
        return Err(format!("not a version folder: {}", path.display()).into());
    }
    if launcher.kind == Kind::Custom && path.exists() && folders::is_whole(path).is_none() {
        return Err(format!("not a version folder: {}", path.display()).into());
    }
    remove(path)?;
    // Only the badge of the next folder with this name depends on it.
    if let Err(e) = folders::forget(path) {
        log::note(e);
    }
    Ok(())
}

fn remove(path: &Path) -> Result<()> {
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
    /// The connection failed, and another try follows.
    retrying: AtomicBool,
    /// The project states no checksum for this file.
    unverified: AtomicBool,
    /// When the download began, and how much of it was there; `None` while nothing is downloaded.
    clock: Mutex<Option<(Instant, u64)>>,
}

impl Progress {
    pub fn fraction(&self) -> f32 {
        match self.total.load(Relaxed) {
            0 => 0.0,
            total => (self.done.load(Relaxed) as f32 / total as f32).min(1.0),
        }
    }

    /// A download that starts, or goes on, with `done` bytes.
    pub fn start(&self, done: u64, total: u64) {
        self.done.store(done, Relaxed);
        self.total.store(total, Relaxed);
        *self.clock() = Some((Instant::now(), done));
        self.retrying.store(false, Relaxed);
    }

    pub fn retry(&self) {
        self.retrying.store(true, Relaxed);
    }

    pub fn is_retrying(&self) -> bool {
        self.retrying.load(Relaxed)
    }

    fn clock(&self) -> std::sync::MutexGuard<'_, Option<(Instant, u64)>> {
        self.clock.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Bytes per second since the download began, and the time left when its size is known.
    pub fn rate(&self) -> Option<(u64, Option<Duration>)> {
        let (began, had) = (*self.clock())?;
        self.rate_after(began.elapsed(), had)
    }

    fn rate_after(&self, time: Duration, had: u64) -> Option<(u64, Option<Duration>)> {
        let (done, total) = (self.done.load(Relaxed), self.total.load(Relaxed));
        // The first second says little.
        let speed = (done.saturating_sub(had) as f64 / time.as_secs_f64()) as u64;
        if time < Duration::from_secs(1) || speed == 0 || done == total {
            return None;
        }
        Some((speed, total.checked_sub(done).map(|left| Duration::from_secs(left / speed))))
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Relaxed)
    }

    pub fn is_unverified(&self) -> bool {
        self.unverified.load(Relaxed)
    }
}

pub struct Metered<R> {
    inner: R,
    progress: Arc<Progress>,
    limit: u64,
    read: u64,
    start: Instant,
}

impl<R: Read> Metered<R> {
    pub fn new(inner: R, progress: Arc<Progress>, limit_kb: u32) -> Self {
        Self {
            inner,
            progress,
            limit: limit_kb as u64 * 1000,
            read: 0,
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
        self.progress.done.fetch_add(read as u64, Relaxed);
        self.read += read as u64;
        if self.limit > 0 {
            let target = self.start + Duration::from_secs_f64(self.read as f64 / self.limit as f64);
            let now = Instant::now();
            if target > now {
                std::thread::sleep(target - now);
            }
        }
        Ok(read)
    }
}

/// The checksum of a file, from lines of a checksum and a name, or from a checksum alone.
fn checksum(text: &str, name: &str) -> Option<String> {
    let mut lines = text.lines().filter_map(|line| {
        let (sum, file) = line.trim().split_once(char::is_whitespace).unwrap_or((line.trim(), ""));
        let valid = sum.len() == 64 && sum.chars().all(|c| c.is_ascii_hexdigit());
        let file = file.trim().trim_start_matches('*');
        valid.then(|| (sum.to_ascii_lowercase(), file.rsplit('/').next().unwrap_or_default()))
    });
    lines.find(|(_, file)| file.is_empty() || *file == name).map(|(sum, _)| sum)
}

/// Downloads and unpacks a release for a launcher; returns the folder it was installed to.
pub fn install(launcher: &Launcher, entry: &Entry, net: &Net, progress: Arc<Progress>) -> Result<PathBuf> {
    let found = match (&entry.origin, entry.source) {
        (Origin::Release, Source::Provider(provider)) => Some(release(provider, &entry.folder, net)?),
        _ => None,
    };
    let entry = found.as_ref().unwrap_or(entry);
    let (Origin::Url(url), Source::Provider(provider)) = (&entry.origin, entry.source) else {
        return Err("this version has no download".into());
    };
    let dir = launcher.dir(provider.category).ok_or("this launcher cannot use this tool")?;
    let name = &launcher.folder(entry);
    if progress.is_cancelled() {
        return Err("cancelled".into());
    }
    let sha256 = match (&entry.sha256, &entry.sums) {
        (None, Some((sums, name))) => {
            let text = agent(net).get(sums).call().and_then(|mut answer| answer.body_mut().read_to_string());
            checksum(&text.map_err(|e| format!("the checksum could not be read: {e}"))?, name)
        }
        (known, _) => known.clone(),
    };
    progress.unverified.store(sha256.is_none(), Relaxed);
    let archive = download::fetch(url, sha256.as_deref(), net, &progress)?;
    // A version is at least twice as large as its archive.
    store::has_space(dir, archive.metadata()?.len() * 2)?;
    let file = url.split('?').next().unwrap_or(url);
    let folder = match proton_core::archive_extension(file) {
        Some(".zip") => unpack_zip(archive, dir, name, |folder| tinkergame::prepare(provider, folder)),
        _ => {
            // The bar runs once more while the archive is unpacked, which can take as long.
            progress.start(0, archive.metadata()?.len());
            *progress.clock() = None;
            unpack(decoder(file, Metered::new(archive, progress, 0))?, dir, name)
        }
    }?;
    // The version is there and works, so a list that cannot be written only costs its badge.
    if let Err(e) = folders::add(&folder) {
        log::note(e);
    }
    Ok(folder)
}

/// The kind of tool in a folder; its name says too little.
fn kind_of(folder: &Path) -> Option<Category> {
    let has = |names: &[&str]| names.iter().any(|name| folder.join(name).exists());
    // Proton holds a Wine too, so it is asked first.
    if has(&["proton", "compatibilitytool.vdf", "toolmanifest.vdf"]) {
        Some(Category::Proton)
    } else if has(&["bin/wine", "bin/wine64"]) {
        Some(Category::Wine)
    } else if has(&["x64/d3d11.dll"]) {
        Some(Category::Dxvk)
    } else if has(&["x64/d3d12.dll"]) {
        Some(Category::Vkd3d)
    } else {
        None
    }
}

/// Installs an archive that the user has. A version that is there already stays as it is.
pub fn install_file(launcher: &Launcher, archive: &Path) -> Result<PathBuf> {
    let file = folder_name(archive);
    let tools = *launcher.dirs().first().ok_or("this launcher takes no tools")?;
    fs::create_dir_all(tools)?;
    store::has_space(tools, fs::metadata(archive)?.len() * 4)?;
    sweep_staging(tools);
    let staging = tempfile::Builder::new().prefix(&format!("{STAGING}{}-", std::process::id())).tempdir_in(tools)?;
    let data = fs::File::open(archive)?;
    let new = staging.path();
    let stem = if let Some(stem) = file.strip_suffix(".zip") {
        zip::ZipArchive::new(data)?.extract(new)?;
        stem
    } else {
        untar(decoder(&file, io::BufReader::new(data))?, new)?;
        file.strip_suffix(proton_core::archive_extension(&file).unwrap_or(".tar")).unwrap_or(&file)
    };
    let (folder, name) = match only_folder(new)?.filter(|folder| kind_of(new).is_none() && kind_of(folder).is_some()) {
        Some(folder) => (folder.clone(), folder_name(&folder)),
        None => (new.to_owned(), stem.to_owned()),
    };
    let category = kind_of(&folder).ok_or("no Proton, Wine, DXVK or VKD3D was found in it")?;
    let dir = launcher.dir(category).ok_or_else(|| format!("{} does not take {}", launcher.name, category.name()))?;
    if !proton_core::is_component(&name) {
        return Err(format!("not a version name: {name}").into());
    }
    let destination = dir.join(&name);
    if destination.symlink_metadata().is_ok() {
        return Err(format!("{name} is installed already").into());
    }
    fs::create_dir_all(dir)?;
    // shortcut: a launcher whose tool folders lie on two file systems gets an error here, copy instead if someone has that.
    fs::rename(&folder, &destination)?;
    if folder == new {
        // The temporary folder is private to the user; an installed one is like the others.
        fs::set_permissions(&destination, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    }
    if let Err(e) = crate::folders::add(&destination) {
        crate::log::note(format!("{name}: {e}"));
    }
    Ok(destination)
}

fn decoder<'a>(file: &str, reader: impl Read + 'a) -> Result<Box<dyn Read + 'a>> {
    Ok(match proton_core::archive_extension(file) {
        Some(".tar.xz") => Box::new(lzma_rust2::XzReader::new(reader, true)),
        Some(".tar.gz" | ".tgz") => Box::new(flate2::read::MultiGzDecoder::new(reader)),
        Some(".tar.zst" | ".tzst") => {
            Box::new(ruzstd::decoding::StreamingDecoder::new(reader).map_err(|e| e.to_string())?)
        }
        // Proton-Tkg's workflow zips a plain tar.
        None if file.ends_with(".tar") => Box::new(reader),
        other => return Err(format!("cannot unpack {} archive", other.unwrap_or("this")).into()),
    })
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

fn unpack(archive: impl Read, tools: &Path, name: &str) -> Result<PathBuf> {
    place(tools, name, |new| {
        untar(archive, new)?;
        only_folder(new)?.ok_or_else(|| "the archive does not hold a single version folder".into())
    })
}

/// Workflow artifacts: a version folder, its contents, or a tar archive of it.
fn unpack_zip(
    archive: impl Read + io::Seek,
    tools: &Path,
    name: &str,
    prepare: impl FnOnce(&Path) -> Result<()>,
) -> Result<PathBuf> {
    place(tools, name, |new| {
        zip::ZipArchive::new(archive)?.extract(new)?;
        let entries = fs::read_dir(new)?.collect::<io::Result<Vec<_>>>()?;
        if let [inner] = entries.as_slice()
            && inner.file_type()?.is_file() {
                let path = inner.path();
                untar(decoder(&folder_name(&path), fs::File::open(&path)?)?, new)?;
                fs::remove_file(path)?;
                return only_folder(new)?.ok_or_else(|| "the archive does not hold a single version folder".into());
            }
        if entries.is_empty() {
            return Err("the archive is empty".into());
        }
        let folder = only_folder(new)?.unwrap_or_else(|| new.to_owned());
        prepare(&folder)?;
        Ok(folder)
    })
}

pub fn untar(mut archive: impl Read, new: &Path) -> Result<()> {
    tar::Archive::new(&mut archive).unpack(new).map_err(|e| with_cause(&e))?;
    // The decoder checks its checksum only at the end, which tar does not read to.
    io::copy(&mut archive, &mut io::sink())?;
    Ok(())
}

/// The folder in `new`, when it holds nothing else.
fn only_folder(new: &Path) -> Result<Option<PathBuf>> {
    let entries = fs::read_dir(new)?.collect::<io::Result<Vec<_>>>()?;
    Ok(match entries.as_slice() {
        [folder] if folder.file_type()?.is_dir() => Some(folder.path()),
        _ => None,
    })
}

/// Lets `fill` unpack a version and say which folder holds it, then moves that into place.
fn place(tools: &Path, name: &str, fill: impl FnOnce(&Path) -> Result<PathBuf>) -> Result<PathBuf> {
    if !proton_core::is_component(name) {
        return Err(format!("not a version name: {name}").into());
    }
    fs::create_dir_all(tools)?;
    // Beside its destination, so the finished version appears with one rename.
    sweep_staging(tools);
    let staging = tempfile::Builder::new().prefix(&format!("{STAGING}{}-", std::process::id())).tempdir_in(tools)?;
    let new = staging.path().join("new");
    fs::create_dir(&new)?;
    let folder = fill(&new)?;
    // Named for the release, so the same version always lands in the same folder.
    let destination = tools.join(name);
    let old = staging.path().join("old");
    let replaces = destination.symlink_metadata().is_ok();
    if replaces {
        fs::rename(&destination, &old)?;
    }
    if let Err(e) = fs::rename(&folder, &destination) {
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

    fn write(edit: impl FnOnce(&mut Files) -> Result<()>) {
        let mut files = Files::default();
        edit(&mut files).unwrap();
        files.save().unwrap();
    }

    fn steam(root: &Path) -> Launcher {
        Launcher::new(Kind::Steam, "Steam", "steam", root.to_owned())
    }

    #[test]
    fn a_missing_pinned_version_can_be_installed() {
        let dir = tempfile::tempdir().unwrap();
        let steam = steam(dir.path());
        let missing = |tool: &str| missing_version(&steam, &Installed::read(&steam).unwrap(), tool);
        let entry = missing("GE-Proton9-20").expect("not offered");
        assert_eq!((&entry.origin, mapping_name(&entry).as_str()), (&Origin::Release, "GE-Proton9-20"));
        for other in ["proton_9", "GE-Proton9", "GE-Proton9-20/../..", "GE-Proton-1"] {
            assert!(missing(other).is_none(), "{other}");
        }
        fs::create_dir_all(tools_dir(dir.path()).join("GE-Proton9-20")).unwrap();
        fs::write(tools_dir(dir.path()).join("GE-Proton9-20/compatibilitytool.vdf"), "").unwrap();
        assert!(missing("GE-Proton9-20").is_none());
    }

    #[test]
    fn an_unchanged_list_is_not_sent_again() {
        use std::io::{BufRead as _, Write as _};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/releases", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let lines = io::BufReader::new(stream.try_clone().unwrap()).lines().map_while(io::Result::ok);
                let head: Vec<String> = lines.take_while(|line| !line.is_empty()).collect();
                let known = head.iter().any(|line| line.eq_ignore_ascii_case("if-none-match: \"1\""));
                let answer = if known { "304 Not Modified\r\n" } else { "200 OK\r\nETag: \"1\"\r\nContent-Length: 2\r\n" };
                write!(stream, "HTTP/1.1 {answer}Connection: close\r\n\r\n{}", if known { "" } else { "[]" }).unwrap();
            }
        });
        let ge = proton_core::provider("proton-ge").unwrap();
        let first = ask(ge, &url, &Net::default(), None).unwrap().unwrap();
        assert_eq!((first.text.as_str(), first.etag.as_deref()), ("[]", Some("\"1\"")));
        assert!(ask(ge, &url, &Net::default(), first.etag.as_deref()).unwrap().is_none());
        server.join().unwrap();
    }

    #[test]
    fn states_the_speed_and_the_time_left() {
        let progress = Progress::default();
        assert_eq!(progress.rate(), None);
        progress.start(100, 1000);
        progress.done.store(300, Relaxed);
        assert_eq!(progress.rate_after(Duration::from_secs(2), 100), Some((100, Some(Duration::from_secs(7)))));
        assert_eq!(progress.rate_after(Duration::from_millis(500), 100), None);
        progress.total.store(0, Relaxed);
        assert_eq!(progress.rate_after(Duration::from_secs(2), 100), Some((100, None)));
    }

    #[test]
    #[cfg_attr(target_arch = "aarch64", ignore = "its sample archives are for x86-64")]
    fn finds_the_checksum_of_an_archive() {
        let (a, b) = ("A".repeat(64), "b".repeat(64));
        let list = format!("{a}  other.tar.gz\n{b} *./GE.tar.gz\nnot a line\n");
        assert_eq!(checksum(&list, "GE.tar.gz"), Some(b));
        assert_eq!(checksum(&list, "missing.tar.gz"), None);
        assert_eq!(checksum(&format!("{a}\n"), "GE.tar.gz"), Some("a".repeat(64)));
        let ge = proton_core::provider("proton-ge").unwrap();
        let file = |name: &str| format!(r#"{{"name": "{name}", "size": 1, "browser_download_url": "https://github.com/x/{name}"}}"#);
        let text = format!(r#"[{{"tag_name": "GE-Proton9-1", "assets": [{}, {}]}}]"#, file("GE-Proton9-1.tar.gz"), file("SHA256SUMS"));
        let sums = parse_releases(ge, &text).unwrap().remove(0).sums;
        assert_eq!(sums, Some(("https://github.com/x/SHA256SUMS".into(), "GE-Proton9-1.tar.gz".into())));
    }

    #[test]
    fn one_file_that_cannot_be_written_stops_the_whole_batch() {
        let dir = tempfile::tempdir().unwrap();
        let (one, two) = (dir.path().join("a"), dir.path().join("b"));
        fs::write(&one, "1").unwrap();
        fs::write(&two, "1").unwrap();
        let mut files = Files::default();
        for path in [&one, &two, &one] {
            files.edit_text(path, |text| Ok(format!("{text}+"))).unwrap();
        }
        assert!(files.edit_text(&one, |_| Err("no".into())).is_err());
        let mut mode = fs::metadata(&two).unwrap().permissions();
        mode.set_readonly(true);
        fs::set_permissions(&two, mode).unwrap();
        // The administrator can write everything.
        if store::writable(&two).is_err() {
            assert!(files.save().unwrap_err().to_string().contains("cannot be written"));
            assert_eq!(fs::read_to_string(&one).unwrap(), "1");
        } else {
            files.save().unwrap();
            assert_eq!(fs::read_to_string(&one).unwrap(), "1++");
        }
    }

    #[test]
    fn a_twin_has_the_same_name_for_steam() {
        let dir = tempfile::tempdir().unwrap();
        for (folder, name) in [("Proton-tg-1", "Proton-tg"), ("Proton-tg-2", "Proton-tg"), ("Other", "Other")] {
            fs::create_dir(dir.path().join(folder)).unwrap();
            let text = format!("\"compatibilitytools\"\n{{\n\"compat_tools\"\n{{\n\"{name}\"\n{{\n\"install_path\" \".\"\n}}\n}}\n}}");
            fs::write(dir.path().join(folder).join("compatibilitytool.vdf"), text).unwrap();
        }
        assert!(has_twin(&dir.path().join("Proton-tg-1")));
        assert!(!has_twin(&dir.path().join("Other")));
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
    fn a_dropped_archive_is_installed_by_what_it_holds() {
        let dir = tempfile::tempdir().unwrap();
        let steam = steam(&dir.path().join("steam"));
        let file = dir.path().join("download.tar.gz");
        fs::write(&file, archive("My-Proton")).unwrap();
        let category = |names: &[&str]| {
            let folder = tempfile::tempdir().unwrap();
            for name in names {
                fs::create_dir_all(folder.path().join(name)).unwrap();
            }
            kind_of(folder.path())
        };
        assert_eq!(category(&["proton", "bin/wine"]), Some(Category::Proton));
        assert_eq!(category(&["bin/wine"]), Some(Category::Wine));
        assert_eq!(category(&["x64/d3d11.dll"]), Some(Category::Dxvk));
        assert_eq!(category(&["x64/d3d12.dll"]), Some(Category::Vkd3d));
        assert_eq!(category(&["readme"]), None);

        let place = tools_dir(&steam.root).join("My-Proton");
        assert_eq!(install_file(&steam, &file).unwrap(), place);
        fs::write(place.join("proton"), "mine").unwrap();
        assert!(install_file(&steam, &file).unwrap_err().to_string().contains("already"));
        assert_eq!(fs::read_to_string(place.join("proton")).unwrap(), "mine");
        fs::write(&file, "no archive").unwrap();
        assert!(install_file(&steam, &file).is_err());
        assert_eq!(fs::read_dir(tools_dir(&steam.root)).unwrap().count(), 1, "nothing is left behind");
    }

    #[test]
    fn only_a_higher_version_of_the_app_is_newer() {
        assert!(is_newer("v0.10.0", "0.9.3") && is_newer("1.0.1", "1.0.0"));
        assert!(!is_newer("v1.0.0", "1.0.0") && !is_newer("v0.9.0", "1.0.0"));
        assert!(!is_newer("nightly", "1.0.0") && !is_newer("v2.0.0-rc1", "1.0.0"));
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
            sha256: None,
            sums: None,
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
    #[cfg_attr(target_arch = "aarch64", ignore = "its sample archives are for x86-64")]
    fn a_bare_version_tag_is_listed_by_its_folder() {
        let provider = catalog::provider("luxtorpeda").unwrap();
        let text = r#"[{"tag_name":"v78.0.0","assets":[
            {"name":"luxtorpeda-v78.0.0.tar.gz","browser_download_url":"https://x/a.tar.gz","size":1}]}]"#;
        assert_eq!(parse_releases(provider, text).unwrap()[0].name, "Luxtorpeda v78.0.0");
    }

    #[test]
    #[cfg_attr(target_arch = "aarch64", ignore = "its sample archives are for x86-64")]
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
        manifest(root.path(), 1628350, "Tempo d'exécution", 4);
        let renamed = "\"appid\" \"400\"\n\"name\" \"Laufzeit\"\n\"installdir\" \"SteamLinuxRuntime_5\"\n\"StateFlags\" \"4\"\n";
        fs::write(root.path().join("steamapps/appmanifest_400.acf"), renamed).unwrap();
        let mut problems = Vec::new();
        let listed = self::games(root.path(), &mut problems).unwrap();
        assert_eq!(problems, [""; 0]);
        let names: Vec<_> = listed.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["Half-Life", "Portal 2"]);
        assert_eq!(listed[0].tool.as_deref(), Some("GE-Proton10-1"));
        assert_eq!(listed[1].tool, None);

        write(|files| set_game_tool(files, root.path(), 100, Some("GE-Proton11-14")));
        assert!(root.path().join("config/config.vdf.proton-manager.bak").is_file());
        let listed = self::games(root.path(), &mut problems).unwrap();
        assert_eq!(listed[0].tool.as_deref(), Some("GE-Proton11-14"));

        // Not text: the game cannot be listed, the others can, and the file is named.
        fs::write(root.path().join("steamapps/appmanifest_500.acf"), [0xff, 0xfe]).unwrap();
        assert_eq!(self::games(root.path(), &mut problems).unwrap().len(), 2);
        assert!(problems.len() == 1 && problems[0].contains("appmanifest_500.acf"), "{problems:?}");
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
    #[cfg_attr(target_arch = "aarch64", ignore = "its sample archives are for x86-64")]
    fn caches_release_lists_and_reads_the_default_tool() {
        let cache = tempfile::tempdir().unwrap();
        let ge = proton_core::provider("proton-ge").unwrap();
        let text = r#"[{"tag_name":"GE-Proton11-14","assets":[
            {"name":"GE-Proton11-14-x86_64.tar.gz","size":1,"browser_download_url":"a"}]}]"#;
        save_cache(cache.path(), ge, &Answer { text: text.into(), etag: Some("\"1\"".into()) }).unwrap();
        assert_eq!(fs::read_to_string(cache.path().join("proton-ge.etag")).unwrap(), "\"1\"");
        save_cache(cache.path(), ge, &Answer { text: text.into(), etag: None }).unwrap();
        assert!(!cache.path().join("proton-ge.etag").exists());
        let cached = load_cache(cache.path(), ge).unwrap();
        let entries = parse_releases(ge, &cached).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "GE-Proton11-14");
        assert!(!entries[0].preview);

        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("config")).unwrap();
        fs::write(root.path().join("config/config.vdf"), CONFIG).unwrap();
        assert_eq!(default_tool(root.path()), None);
        write(|files| set_game_tool(files, root.path(), 0, Some("GE-Proton11-14")));
        assert_eq!(default_tool(root.path()).as_deref(), Some("GE-Proton11-14"));
        write(|files| set_game_tool(files, root.path(), 0, None));
        assert_eq!(default_tool(root.path()), None);
    }

    fn launch_options_text(text: &str, app_id: u32) -> Option<String> {
        launch_options(text).remove(&app_id)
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
        write(|files| set_launch_options(files, root.path(), 100, Some("-windowed")));
        assert_eq!(launch_options_text(&fs::read_to_string(profile.join("localconfig.vdf")).unwrap(), 100).as_deref(), Some("-windowed"));
        assert!(profile.join("localconfig.vdf.proton-manager.bak").is_file());
    }

    #[test]
    #[cfg_attr(target_arch = "aarch64", ignore = "its sample archives are for x86-64")]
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
    #[cfg_attr(target_arch = "aarch64", ignore = "its sample archives are for x86-64")]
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
    fn a_version_is_removed_only_after_its_games_let_it_go() {
        let dir = tempfile::tempdir().unwrap();
        let (steam, path) = (steam(dir.path()), tools_dir(dir.path()).join("GE-Proton10-1"));
        let faugus = Launcher::new(Kind::Faugus, "Faugus", "faugus", dir.path().join("faugus"));
        fs::create_dir_all(dir.path().join("config")).unwrap();
        fs::create_dir_all(&path).unwrap();
        fs::create_dir(&faugus.root).unwrap();
        fs::write(dir.path().join("config/config.vdf"), CONFIG).unwrap();
        let user = |launcher: &Launcher, app_id, fixed| User { launcher: launcher.clone(), app_id, name: "Fox".into(), fixed };
        assert!(retire(&steam, &path, &[user(&faugus, 1, true)], &[]).is_err());

        let changes = retire(&steam, &path, &[user(&faugus, 1, false), user(&steam, 100, false)], &[]).unwrap();
        // Faugus is open: Steam's game is moved, and the folder stays until Faugus is closed.
        let (waiting, ready) = split_waiting(changes.clone(), |launcher| launcher.kind == Kind::Faugus);
        assert_eq!(ready, changes[1..2]);
        assert_eq!(waiting, [changes[0].clone(), changes[2].clone()]);
        let (waiting, ready) = split_waiting(changes, |_| false);
        assert!(waiting.is_empty() && matches!(ready.last(), Some((_, Change::Remove(_)))));

        let tool = |app_id, tool: &str| (steam.clone(), Change::Tool(app_id, Some(tool.into())));
        let edits = [tool(100, "other"), tool(200, "GE-Proton10-1")];
        let changes = retire(&steam, &path, &[user(&steam, 100, false)], &edits).unwrap();
        assert_eq!(changes, [(steam.clone(), Change::Tool(200, None)), (steam.clone(), Change::Remove(path.clone()))]);

        let own = users(std::slice::from_ref(&steam), &path).unwrap();
        assert!(!own.is_empty());
        apply(retire(&steam, &path, &own, &[]).unwrap(), std::slice::from_ref(&steam)).unwrap();
        assert!(!path.exists());
        assert!(!compat_tools(&steam_config(dir.path()).unwrap()).values().any(|tool| tool == "GE-Proton10-1"));
    }

    #[test]
    fn a_file_with_two_names_counts_once() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("sub")).unwrap();
        fs::write(dir.path().join("a"), [0; 100]).unwrap();
        fs::write(dir.path().join("b"), [0; 10]).unwrap();
        fs::hard_link(dir.path().join("a"), dir.path().join("sub/c")).unwrap();
        assert_eq!(size_of(dir.path()), 110);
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

        let all = [launcher.clone()];
        let keep = vec![(launcher.clone(), Change::Remove(old.clone()))];
        assert!(apply(keep.clone(), &all).unwrap_err().to_string().contains("App 100"));
        assert!(old.is_dir(), "a game still uses it");

        // Another launcher that runs the same version through a link keeps it too.
        let heroic = tempfile::tempdir().unwrap();
        fs::create_dir_all(heroic.path().join("tools/proton")).unwrap();
        fs::create_dir_all(heroic.path().join("sideload_apps")).unwrap();
        fs::create_dir_all(heroic.path().join("GamesConfig")).unwrap();
        std::os::unix::fs::symlink(&old, heroic.path().join("tools/proton/linked")).unwrap();
        fs::write(heroic.path().join("sideload_apps/library.json"), r#"{"games": [{"app_name": "fox", "title": "Fox", "is_installed": true, "install": {"executable": "/g/fox.exe", "platform": "Windows"}}]}"#).unwrap();
        fs::write(heroic.path().join("GamesConfig/fox.json"), r#"{"fox": {"wineVersion": {"name": "linked", "bin": "/x/linked/proton", "type": "proton"}}}"#).unwrap();
        let both = [launcher.clone(), Launcher::new(Kind::Heroic, "Heroic", "heroic", heroic.path().to_owned())];
        let found = users(&both, &old).unwrap();
        assert_eq!(found.iter().map(|user| (user.name.as_str(), user.fixed)).collect::<Vec<_>>(), [("App 100", false), ("Fox", false)]);
        assert_eq!(replace(&both, &launcher, &old, &new).unwrap(), [Change::Tool(100, Some("new".into()))]);

        let mut changes = replace(&all, &launcher, &old, &new).unwrap();
        assert_eq!(changes[0], Change::Tool(100, Some("new".into())));
        changes.reverse();
        apply(changes.into_iter().map(|change| (launcher.clone(), change)).collect(), &all).unwrap();
        assert!(!old.exists());
        assert_eq!(users(&all, &new).unwrap()[0].app_id, 100);

        let lutris = Launcher::new(Kind::Lutris, "Lutris", "lutris", root.path().to_owned());
        assert!(replace(&all, &lutris, &new, &old).unwrap().is_empty());
    }

    #[test]
    fn valve_tools_map_to_steams_names() {
        let names: Vec<_> = valve().iter().map(mapping_name).collect();
        for name in ["proton_experimental", "proton_9", "proton_63"] {
            assert!(names.iter().any(|n| n == name), "{name} in {names:?}");
        }
    }

    #[test]
    #[cfg_attr(target_arch = "aarch64", ignore = "its sample archives are for x86-64")]
    fn workflow_builds_become_versions() {
        let run = |number: u64, event: &str, branch: &str| {
            format!(r#"{{"id":{number}0,"run_number":{number},"head_sha":"abc","head_branch":"{branch}","event":"{event}","conclusion":"success"}}"#)
        };
        let text = format!(
            r#"{{"workflow_runs":[{},{},{}]}}"#,
            run(9, "pull_request", "master"),
            run(8, "push", "other"),
            run(7, "push", "master"),
        );
        let entries = parse_releases(proton_core::provider("dxvk-nightly").unwrap(), &text).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].folder, "dxvk-nightly-7");
        assert!(entries[0].preview);
        assert_eq!(
            entries[0].origin,
            Origin::Url("https://nightly.link/doitsujin/dxvk/actions/runs/70/dxvk-master-abc.zip".into())
        );
        assert_eq!(entries[0].page().unwrap(), "https://github.com/doitsujin/dxvk/actions/runs/70");
        let entries = parse_releases(proton_core::provider("proton-tkg").unwrap(), &text).unwrap();
        assert_eq!(entries[0].name, "Proton-Tkg-7");
        assert!(!entries[0].preview);
    }

    #[test]
    fn unpacks_flat_and_nested_zips() {
        let zip = |files: &[(&str, &[u8])]| {
            let mut zip = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
            for (name, bytes) in files {
                zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
                io::Write::write_all(&mut zip, bytes).unwrap();
            }
            zip.finish().unwrap().into_inner()
        };
        let tools = tempfile::tempdir().unwrap();
        let flat = zip(&[("x32/a.dll", b"32"), ("x64/a.dll", b"64")]);
        let folder = unpack_zip(io::Cursor::new(&flat), tools.path(), "dxvk-nightly-1", |_| Ok(())).unwrap();
        assert_eq!(fs::read(folder.join("x64/a.dll")).unwrap(), b"64");
        let nested = zip(&[("proton.tar.gz", &archive("proton_tkg"))]);
        let folder = unpack_zip(io::Cursor::new(&nested), tools.path(), "Proton-Tkg-1", |_| Ok(())).unwrap();
        assert_eq!(fs::read(folder.join("proton")).unwrap(), b"hello");
        let mut plain = Vec::new();
        flate2::read::MultiGzDecoder::new(&archive("proton_tkg")[..]).read_to_end(&mut plain).unwrap();
        let nested = zip(&[("proton_tkg_experimental.11.0.tar", &plain)]);
        let folder = unpack_zip(io::Cursor::new(&nested), tools.path(), "Proton-Tkg-1", |_| Ok(())).unwrap();
        assert_eq!(fs::read(folder.join("proton")).unwrap(), b"hello");
        assert!(unpack_zip(io::Cursor::new(&nested[..40]), tools.path(), "Proton-Tkg-2", |_| Ok(())).is_err());
        assert_eq!(fs::read_dir(tools.path()).unwrap().count(), 2);
    }
}
