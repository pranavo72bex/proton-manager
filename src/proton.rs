use std::{
    collections::HashSet,
    fs, io,
    io::Read,
    path::{Component, Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    time::Duration,
};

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
    Ge,
    Cachy,
    Other,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Self::Valve => "Valve",
            Self::Ge => "ProtonGE",
            Self::Cachy => "CachyOS",
            Self::Other => "—",
        }
    }

    fn of_folder(name: &str) -> Self {
        if name.starts_with("GE-Proton") || name.contains("-GE-") {
            Self::Ge
        } else if name.starts_with("proton-cachyos") {
            Self::Cachy
        } else {
            Self::Other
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
pub struct Tool {
    pub source: Source,
    pub name: String,
    pub size: Option<u64>,
    pub origin: Origin,
}

pub fn valve() -> Vec<Tool> {
    VALVE
        .iter()
        .map(|&(name, id)| Tool {
            source: Source::Valve,
            name: name.into(),
            size: None,
            origin: Origin::Steam(id),
        })
        .collect()
}

#[derive(Deserialize)]
struct Release {
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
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

pub fn releases(source: Source) -> Result<Vec<Tool>> {
    let repo = match source {
        Source::Ge => "GloriousEggroll/proton-ge-custom",
        Source::Cachy => "CachyOS/proton-cachyos",
        Source::Valve | Source::Other => return Ok(Vec::new()),
    };
    let releases: Vec<Release> = agent()
        .get(format!("https://api.github.com/repos/{repo}/releases"))
        .header("Accept", "application/vnd.github.v3+json")
        .call()?
        .body_mut()
        .read_json()?;
    Ok(tools(source, releases))
}

fn tools(source: Source, releases: Vec<Release>) -> Vec<Tool> {
    let arm_host = cfg!(target_arch = "aarch64");
    releases
        .into_iter()
        .flat_map(|release| release.assets)
        .filter_map(|asset| {
            let name = asset
                .name
                .strip_suffix(".tar.gz")
                .or_else(|| asset.name.strip_suffix(".tar.xz"))?;
            let arm = name.ends_with("-aarch64") || name.ends_with("-arm64");
            (arm == arm_host).then(|| Tool {
                source,
                name: name.into(),
                size: Some(asset.size),
                origin: Origin::Url(asset.browser_download_url),
            })
        })
        .collect()
}

pub fn steam_root() -> Option<PathBuf> {
    let root = std::env::home_dir()?.join(".steam/root");
    root.is_dir().then_some(root)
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
                    if entry.file_type()?.is_dir() && !name.starts_with(STAGING) {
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

    pub fn has(&self, tool: &Tool) -> bool {
        match tool.origin {
            Origin::Steam(id) => self.apps.contains(&id),
            Origin::Url(_) | Origin::Folder => self.folders.contains(&tool.name),
        }
    }

    pub fn tools(&self) -> Vec<Tool> {
        valve()
            .into_iter()
            .filter(|tool| self.has(tool))
            .chain(self.folders.iter().map(|name| Tool {
                source: Source::of_folder(name),
                name: name.clone(),
                size: None,
                origin: Origin::Folder,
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

pub fn uninstall(root: &Path, name: &str) -> Result<()> {
    let mut parts = Path::new(name).components();
    if !matches!((parts.next(), parts.next()), (Some(Component::Normal(_)), None)) {
        return Err(format!("not a version folder: {name}").into());
    }
    Ok(fs::remove_dir_all(tools_dir(root).join(name))?)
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

/// Downloads and unpacks the archive at `url`; returns the folder it was installed to.
pub fn install(root: &Path, url: &str, progress: Arc<Progress>) -> Result<PathBuf> {
    let body = agent().get(url).call()?.into_body();
    progress.total.store(body.content_length().unwrap_or(0), Relaxed);
    let reader = Metered { inner: body.into_reader(), progress };
    if url.ends_with(".tar.xz") {
        unpack(lzma_rust2::XzReader::new(reader, true), &tools_dir(root))
    } else {
        unpack(flate2::read::MultiGzDecoder::new(reader), &tools_dir(root))
    }
}

fn unpack(mut archive: impl Read, tools: &Path) -> Result<PathBuf> {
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
    let destination = tools.join(folder.file_name());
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
            let folder = unpack(reader(&bytes, &progress), &tools).unwrap();
            let mode = fs::metadata(folder.join("proton")).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111);
            assert!(folder.join("link").is_symlink());
            assert_eq!(progress.done.load(Relaxed), bytes.len() as u64);
        }
        assert_eq!(fs::read_dir(&tools).unwrap().count(), 1, "staging is cleaned up");
        let installed = Installed::read(root.path()).unwrap();
        assert_eq!(installed.folders, ["GE-Proton1-1"]);
        assert_eq!(installed.tools()[0].source, Source::Ge);

        for bad in ["", ".", "..", "/", "../steamapps", "a/b"] {
            assert!(uninstall(root.path(), bad).is_err(), "{bad}");
        }
        uninstall(root.path(), "GE-Proton1-1").unwrap();
        assert!(Installed::read(root.path()).unwrap().folders.is_empty());
    }

    #[test]
    fn a_cancelled_or_cut_download_leaves_nothing() {
        let root = tempfile::tempdir().unwrap();
        let bytes = archive("GE-Proton1-1");
        let cancelled = Arc::new(Progress::default());
        cancelled.cancel();
        assert!(unpack(reader(&bytes, &cancelled), root.path()).is_err());
        assert!(unpack(reader(&bytes[..bytes.len() - 4], &Arc::default()), root.path()).is_err());
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
    }

    #[test]
    fn lists_only_archives_for_this_machine() {
        let releases = serde_json::from_str(
            r#"[{"assets":[
                {"name":"P-x86_64.tar.gz","size":1,"browser_download_url":"a"},
                {"name":"P-x86_64.sha512sum","size":1,"browser_download_url":"b"},
                {"name":"P-aarch64.tar.gz","size":1,"browser_download_url":"c"},
                {"name":"P-arm64.tar.xz","size":1,"browser_download_url":"d"}]}]"#,
        )
        .unwrap();
        let names: Vec<_> = tools(Source::Ge, releases).into_iter().map(|t| t.name).collect();
        if cfg!(target_arch = "aarch64") {
            assert_eq!(names, ["P-aarch64", "P-arm64"]);
        } else {
            assert_eq!(names, ["P-x86_64"]);
        }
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
        let names: Vec<_> =
            Installed::read(root.path()).unwrap().tools().into_iter().map(|t| t.name).collect();
        assert_eq!(names, ["Proton Experimental", "Proton 9.0"]);
    }
}
