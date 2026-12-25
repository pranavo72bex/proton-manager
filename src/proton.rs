use std::{
    collections::{HashMap, HashSet},
    fs, io,
    io::Read,
    path::{Component, Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    time::Duration,
};

use proton_core::{Asset, Provider, PROVIDERS};
use serde::Deserialize;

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
    /// Installed, and no longer (or never) in a release list.
    Folder,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub source: Source,
    /// Release name, as the project calls it.
    pub name: String,
    /// Folder under `compatibilitytools.d`.
    pub folder: String,
    pub size: Option<u64>,
    pub origin: Origin,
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
    #[serde(default, deserialize_with = "empty_if_null")]
    body: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<WireAsset>,
}

#[derive(Deserialize)]
struct WireAsset {
    #[serde(default, deserialize_with = "empty_if_null")]
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(default, deserialize_with = "empty_if_null")]
    browser_download_url: String,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .user_agent("proton-manager")
        .build()
        .into()
}

pub fn releases(provider: &'static Provider) -> Result<Vec<Entry>> {
    let releases: Vec<Release> = agent()
        .get(format!("{}?per_page=100&page=1", provider.api.endpoint()))
        .header("Accept", "application/vnd.github.v3+json")
        .call()?
        .body_mut()
        .read_json()?;
    Ok(tools(provider, releases))
}

/// Applies the provider rules to a release list, as the reference application does.
fn tools(provider: &'static Provider, releases: Vec<Release>) -> Vec<Entry> {
    releases
        .into_iter()
        .filter_map(|release| {
            if release.draft || (release.prerelease && !provider.previews) {
                return None;
            }
            let assets: Vec<Asset> = release
                .assets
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
                name: tool.name,
                folder: tool.folder,
                size: Some(tool.size),
                origin: Origin::Url(tool.url),
            })
        })
        .collect()
}

/// Where Steam keeps its files: the first of the known layouts that exists.
pub fn steam_root() -> Option<PathBuf> {
    let home = std::env::home_dir()?;
    [
        home.join(".steam/root"),
        home.join(".steam/steam"),
        home.join(".local/share/Steam"),
        home.join(".steam/debian-installation"),
        home.join("snap/steam/common/.steam/root"),
        home.join(".var/app/com.valvesoftware.Steam/data/Steam"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
    ]
    .into_iter()
    .find(|root| root.is_dir())
    .map(|root| fs::canonicalize(&root).unwrap_or(root))
}

fn tools_dir(root: &Path) -> PathBuf {
    root.join("compatibilitytools.d")
}

#[derive(Default)]
pub struct Installed {
    pub folders: Vec<String>,
    apps: HashSet<u32>,
}

impl Installed {
    pub fn read(root: &Path) -> io::Result<Self> {
        let mut folders = Vec::new();
        match fs::read_dir(tools_dir(root)) {
            Ok(entries) => {
                for entry in entries {
                    let entry = entry?;
                    let name = entry.file_name().to_string_lossy().into_owned();
                    // Follows symlinks: some launchers link a tool folder in.
                    if entry.path().is_dir() && !name.starts_with(STAGING) {
                        folders.push(name);
                    }
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        folders.sort();

        let list = fs::read_to_string(root.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
        let libraries: Vec<PathBuf> = std::iter::once(root.to_path_buf())
            .chain(vdf_values(&list, "path").map(PathBuf::from))
            .collect();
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
        Ok(Self { folders, apps })
    }

    pub fn has(&self, entry: &Entry) -> bool {
        match entry.origin {
            Origin::Steam(id) => self.apps.contains(&id),
            Origin::Url(_) | Origin::Folder => self.folder_of(entry).is_some(),
        }
    }

    /// The installed folder of a release: its install layout, its release name,
    /// or an older folder that still carries the architecture tag.
    pub fn folder_of(&self, entry: &Entry) -> Option<&str> {
        self.folders
            .iter()
            .find(|folder| {
                **folder == entry.folder
                    || proton_core::same_version(folder, &entry.name)
                    || proton_core::same_version(folder, &entry.folder)
            })
            .map(String::as_str)
    }

    pub fn tools(&self, online: &[Entry]) -> Vec<Entry> {
        valve()
            .into_iter()
            .filter(|entry| self.has(entry))
            .chain(self.folders.iter().map(|folder| {
                let known = online.iter().find(|entry| {
                    entry.folder == *folder || proton_core::same_version(folder, &entry.name)
                });
                Entry {
                    source: known.map_or(Source::Other, |entry| entry.source),
                    name: known.map_or_else(|| folder.clone(), |entry| entry.name.clone()),
                    folder: folder.clone(),
                    size: None,
                    origin: Origin::Folder,
                }
            }))
            .collect()
    }
}

fn vdf_values<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = &'a str> {
    text.lines().filter_map(move |line| {
        let mut quoted = line.split('"').skip(1).step_by(2);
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
}

fn libraries(root: &Path) -> Vec<PathBuf> {
    let list = fs::read_to_string(root.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
    std::iter::once(root.to_path_buf())
        .chain(vdf_values(&list, "path").map(PathBuf::from))
        .collect()
}

/// The name Steam stores for a tool in its compatibility mapping.
pub fn mapping_name(entry: &Entry) -> String {
    match entry.origin {
        Origin::Steam(_) => entry.name.to_lowercase().replace(' ', "_"),
        _ => entry.folder.clone(),
    }
}

/// Every installed Steam game, from every library, with its current tool.
pub fn games(root: &Path) -> io::Result<Vec<Game>> {
    let mapped = compat_tools(&fs::read_to_string(root.join("config/config.vdf")).unwrap_or_default());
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
            if !seen.insert(app_id) || VALVE.iter().any(|&(_, valve_id)| valve_id == app_id) {
                continue;
            }
            let Ok(text) = fs::read_to_string(entry.path()) else {
                continue;
            };
            if !fully_installed(&text) {
                continue;
            }
            let Some(name) = vdf_values(&text, "name").next() else {
                continue;
            };
            if name.is_empty() {
                continue;
            }
            games.push(Game { app_id, name: name.to_owned(), tool: mapped.get(&app_id).cloned() });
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
        } else if depth == 2 && current.is_some() && t.starts_with("\"name\"") {
            if let Some(value) = quoted(t).get(1) {
                tools.insert(current.unwrap(), (*value).to_string());
            }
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

fn indent_of(line: &str) -> &str {
    &line[..line.len() - line.trim_start().len()]
}

fn quoted(line: &str) -> Vec<&str> {
    line.split('"').skip(1).step_by(2).collect()
}

/// The block of a key: its header line and its closing brace line.
fn find_block<S: AsRef<str>>(lines: &[S], key: &str, from: usize, to: usize) -> Option<(usize, usize)> {
    let wanted = format!("\"{key}\"");
    let text = |i: usize| lines[i].as_ref().trim();
    let mut i = from;
    while i < to {
        if text(i) == wanted {
            let mut open = i + 1;
            while open < to && text(open).is_empty() {
                open += 1;
            }
            if open < to && text(open) == "{" {
                let mut depth = 0i32;
                for k in open..to {
                    let t = text(k);
                    depth += t.matches('{').count() as i32 - t.matches('}').count() as i32;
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

/// Writes a game's tool in Steam's config.vdf. A backup is kept beside it once.
pub fn set_game_tool(root: &Path, app_id: u32, tool: Option<&str>) -> Result<()> {
    let path = root.join("config/config.vdf");
    let text = fs::read_to_string(&path)?;
    let updated = set_compat_tool(&text, app_id, tool)?;
    if updated != text {
        let backup = path.with_extension("vdf.proton-manager.bak");
        if !backup.exists() {
            fs::copy(&path, &backup)?;
        }
        fs::write(&path, updated)?;
    }
    Ok(())
}

pub fn uninstall(root: &Path, name: &str) -> Result<()> {
    let mut parts = Path::new(name).components();
    if !matches!((parts.next(), parts.next()), (Some(Component::Normal(_)), None)) {
        return Err(format!("not a version folder: {name}").into());
    }
    let path = tools_dir(root).join(name);
    match path.symlink_metadata() {
        // A folder that is already gone needs no removal.
        Err(_) => Ok(()),
        // A link belongs to another launcher: remove the link, never its target.
        Ok(meta) if meta.file_type().is_symlink() => Ok(fs::remove_file(&path)?),
        Ok(_) => Ok(fs::remove_dir_all(&path)?),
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
}

impl<R: Read> Read for Metered<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.progress.is_cancelled() {
            return Err(io::Error::other("cancelled"));
        }
        let read = self.inner.read(buffer)?;
        self.progress.done.fetch_add(read as u64, Relaxed);
        Ok(read)
    }
}

/// Downloads and unpacks the archive at `url` as `name`; returns the folder it was installed to.
pub fn install(root: &Path, name: &str, url: &str, progress: Arc<Progress>) -> Result<PathBuf> {
    if progress.is_cancelled() {
        return Err("cancelled".into());
    }
    let body = agent().get(url).call()?.into_body();
    progress.total.store(body.content_length().unwrap_or(0), Relaxed);
    let reader = Metered { inner: body.into_reader(), progress };
    match proton_core::archive_extension(url) {
        Some(".tar.xz") => unpack(lzma_rust2::XzReader::new(reader, true), &tools_dir(root), name),
        Some(extension) if extension.starts_with(".tar") || extension == ".tgz" => {
            unpack(flate2::read::MultiGzDecoder::new(reader), &tools_dir(root), name)
        }
        other => Err(format!("cannot unpack {} archive", other.unwrap_or("this")).into()),
    }
}

fn unpack(mut archive: impl Read, tools: &Path, name: &str) -> Result<PathBuf> {
    if !proton_core::is_component(name) {
        return Err(format!("not a version name: {name}").into());
    }
    fs::create_dir_all(tools)?;
    // Beside its destination, so the finished version appears with one rename.
    // shortcut: a killed process leaves this hidden folder behind, sweep it if that is ever reported.
    let staging = tempfile::Builder::new().prefix(STAGING).tempdir_in(tools)?;
    let new = staging.path().join("new");
    fs::create_dir(&new)?;
    tar::Archive::new(&mut archive).unpack(&new)?;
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
        flate2::read::MultiGzDecoder::new(Metered {
            inner: io::Cursor::new(bytes.to_vec()),
            progress: progress.clone(),
        })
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
        let installed = Installed::read(root.path()).unwrap();
        assert_eq!(installed.folders, ["GE-Proton1-1"]);

        let entry = Entry {
            source: Source::Provider(proton_core::provider("proton-ge").unwrap()),
            name: "GE-Proton1-1".into(),
            folder: "GE-Proton1-1".into(),
            size: None,
            origin: Origin::Url("u".into()),
        };
        assert!(installed.has(&entry));
        assert_eq!(installed.folder_of(&entry), Some("GE-Proton1-1"));
        // An archive that carries the architecture still finds its folder.
        let tagged = Entry { folder: "GE-Proton1-1-x86_64".into(), ..entry.clone() };
        assert!(installed.has(&tagged));
        assert_eq!(installed.tools(std::slice::from_ref(&entry))[0].source, entry.source);

        for bad in ["", ".", "..", "/", "../steamapps", "a/b"] {
            assert!(uninstall(root.path(), bad).is_err(), "{bad}");
        }
        uninstall(root.path(), "GE-Proton1-1").unwrap();
        uninstall(root.path(), "GE-Proton1-1").unwrap();
        assert!(Installed::read(root.path()).unwrap().folders.is_empty());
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
        assert_eq!(Installed::read(root.path()).unwrap().folders, ["GE-Proton1-1"]);
        uninstall(root.path(), "GE-Proton1-1").unwrap();
        assert!(Installed::read(root.path()).unwrap().folders.is_empty());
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
        let names: Vec<_> = Installed::read(root.path())
            .unwrap()
            .tools(&[])
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(names, ["Proton Experimental", "Proton 9.0"]);
    }
}
