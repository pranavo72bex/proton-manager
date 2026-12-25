//! The game launchers on this computer, and the folder each keeps its tools in.

use std::{
    fs,
    path::{Path, PathBuf},
};

use proton_core::Category;

use crate::proton::{Entry, Source};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Steam,
    Lutris,
    Heroic,
    Bottles,
    WineZgui,
    Faugus,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Launcher {
    pub kind: Kind,
    pub name: &'static str,
    /// Stable name for Settings and the command line.
    pub id: &'static str,
    pub root: PathBuf,
    dirs: Vec<(Category, PathBuf)>,
}

impl Launcher {
    pub fn new(kind: Kind, name: &'static str, id: &'static str, root: PathBuf) -> Self {
        use Category::*;
        let dirs = match kind {
            Kind::Steam | Kind::Faugus => vec![(Proton, root.join("compatibilitytools.d"))],
            Kind::Lutris => lutris_dirs(&root, &fs::read_to_string(lutris_config(&root)).unwrap_or_default()),
            Kind::Heroic => vec![(Proton, root.join("tools/proton")), (Wine, root.join("tools/wine"))],
            Kind::Bottles => vec![
                (Proton, root.join("runners")),
                (Wine, root.join("runners")),
                (Dxvk, root.join("dxvk")),
            ],
            Kind::WineZgui => vec![(Wine, root.join("Runners"))],
        };
        Self { kind, name, id, root, dirs }
    }

    /// The folder for a kind of tool, or `None` when this launcher cannot use it.
    pub fn dir(&self, category: Category) -> Option<&Path> {
        self.dirs.iter().find(|(kind, _)| *kind == category).map(|(_, dir)| dir.as_path())
    }

    /// Every tool folder once; some launchers keep two kinds in the same one.
    pub fn dirs(&self) -> Vec<&Path> {
        let mut dirs: Vec<&Path> = self.dirs.iter().map(|(_, dir)| dir.as_path()).collect();
        dirs.dedup();
        dirs
    }

    pub fn supports(&self, source: Source) -> bool {
        match source {
            Source::Valve => self.kind == Kind::Steam,
            Source::Provider(provider) => self.dir(provider.category).is_some(),
            Source::Other => true,
        }
    }

    /// The folder name this launcher expects for a release.
    pub fn folder(&self, entry: &Entry) -> String {
        match entry.source {
            // Bottles finds these builds only under its own name for them.
            Source::Provider(provider) if self.kind == Kind::Bottles && provider.category == Category::Wine => {
                format!("kron4ek-{}", entry.folder)
            }
            _ => entry.folder.clone(),
        }
    }

    /// The command that starts this Steam.
    pub fn steam_command(&self) -> &'static [&'static str] {
        match self.id {
            "steam-flatpak" => &["flatpak", "run", "com.valvesoftware.Steam"],
            "steam-snap" => &["snap", "run", "steam"],
            _ => &["steam"],
        }
    }
}

/// Lutris reads its old config folder while that exists, and its data folder otherwise.
fn lutris_config(root: &Path) -> PathBuf {
    let old = if root.ends_with(".var/app/net.lutris.Lutris/data/lutris") {
        root.parent().and_then(Path::parent).map(|app| app.join("config/lutris"))
    } else {
        xdg("XDG_CONFIG_HOME", ".config").map(|base| base.join("lutris"))
    };
    old.filter(|dir| dir.is_dir()).unwrap_or_else(|| root.to_owned()).join("lutris.conf")
}

fn lutris_dirs(root: &Path, config: &str) -> Vec<(Category, PathBuf)> {
    // `None`: the user set a path that cannot be resolved here, so nothing may be installed.
    let folder = |key: &str, default: &str| -> Option<PathBuf> {
        let mut section = "";
        for line in config.lines().map(str::trim) {
            if line.starts_with('[') {
                section = line;
            } else if section == "[lutris]"
                && let Some((name, value)) = line.split_once('=')
                    && name.trim() == key && !value.trim().is_empty() {
                        let path = PathBuf::from(value.trim());
                        return (path.is_absolute() && !value.contains('%')).then_some(path);
                    }
        }
        Some(root.join(default))
    };
    let mut dirs = Vec::new();
    if let Some(runners) = folder("runner_dir", "runners") {
        dirs.push((Category::Proton, runners.join("wine")));
        dirs.push((Category::Wine, runners.join("wine")));
    }
    if let Some(runtime) = folder("runtime_dir", "runtime") {
        dirs.push((Category::Dxvk, runtime.join("dxvk")));
        dirs.push((Category::Vkd3d, runtime.join("vkd3d")));
    }
    dirs
}

fn xdg(variable: &str, default: &str) -> Option<PathBuf> {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::home_dir().map(|home| home.join(default)))
}

/// Every launcher that has its files on this computer, Steam first.
pub fn launchers() -> Vec<Launcher> {
    let (Some(home), Some(data), Some(config)) = (
        std::env::home_dir(),
        xdg("XDG_DATA_HOME", ".local/share"),
        xdg("XDG_CONFIG_HOME", ".config"),
    ) else {
        return Vec::new();
    };
    find(&home, &data, &config)
}

fn find(home: &Path, data: &Path, config: &Path) -> Vec<Launcher> {
    let app = |path: &str| home.join(".var/app").join(path);
    let candidates = [
        (
            Kind::Steam,
            "Steam",
            "steam",
            vec![
                home.join(".steam/root"),
                home.join(".steam/steam"),
                data.join("Steam"),
                home.join(".steam/debian-installation"),
            ],
        ),
        (
            Kind::Steam,
            "Steam (Flatpak)",
            "steam-flatpak",
            vec![
                app("com.valvesoftware.Steam/data/Steam"),
                app("com.valvesoftware.Steam/.local/share/Steam"),
            ],
        ),
        (Kind::Steam, "Steam (Snap)", "steam-snap", vec![home.join("snap/steam/common/.steam/root")]),
        (Kind::Lutris, "Lutris", "lutris", vec![data.join("lutris")]),
        (Kind::Lutris, "Lutris (Flatpak)", "lutris-flatpak", vec![app("net.lutris.Lutris/data/lutris")]),
        (Kind::Heroic, "Heroic", "heroic", vec![config.join("heroic")]),
        (
            Kind::Heroic,
            "Heroic (Flatpak)",
            "heroic-flatpak",
            vec![app("com.heroicgameslauncher.hgl/config/heroic")],
        ),
        (Kind::Bottles, "Bottles", "bottles", vec![data.join("bottles")]),
        (
            Kind::Bottles,
            "Bottles (Flatpak)",
            "bottles-flatpak",
            vec![app("com.usebottles.bottles/data/bottles")],
        ),
        (Kind::WineZgui, "WineZGUI", "winezgui", vec![data.join("winezgui")]),
        (
            Kind::WineZgui,
            "WineZGUI (Flatpak)",
            "winezgui-flatpak",
            vec![app("io.github.fastrizwaan.WineZGUI/data/winezgui")],
        ),
    ];
    let mut found: Vec<Launcher> = candidates
        .into_iter()
        .filter_map(|(kind, name, id, roots)| {
            let root = roots.into_iter().find(|root| root.is_dir())?;
            Some(Launcher::new(kind, name, id, fs::canonicalize(&root).unwrap_or(root)))
        })
        .collect();
    // Faugus uses the tools of the native Steam, also when Steam itself is absent.
    if config.join("faugus-launcher").is_dir() || data.join("faugus-launcher").is_dir() {
        found.push(Launcher::new(Kind::Faugus, "Faugus", "faugus", data.join("Steam")));
    }
    found
}

/// True while any Steam client runs. It rewrites its config files when it closes.
// shortcut: does not tell two running Steam installs apart, match the process root if that is ever reported.
pub fn steam_running() -> bool {
    fs::read_dir("/proc").is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            entry.file_name().to_string_lossy().starts_with(|c: char| c.is_ascii_digit())
                && fs::read_to_string(entry.path().join("comm")).is_ok_and(|name| name.trim() == "steam")
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_launchers_and_their_tool_folders() {
        let home = tempfile::tempdir().unwrap();
        let (data, config) = (home.path().join(".local/share"), home.path().join(".config"));
        assert!(find(home.path(), &data, &config).is_empty());
        for dir in [
            ".local/share/Steam",
            ".var/app/com.valvesoftware.Steam/data/Steam",
            ".local/share/bottles",
            ".config/heroic",
        ] {
            fs::create_dir_all(home.path().join(dir)).unwrap();
        }
        let found = find(home.path(), &data, &config);
        let ids: Vec<_> = found.iter().map(|launcher| launcher.id).collect();
        assert_eq!(ids, ["steam", "steam-flatpak", "heroic", "bottles"]);
        assert!(found[0].dir(Category::Proton).unwrap().ends_with("Steam/compatibilitytools.d"));
        assert_eq!(found[0].dir(Category::Dxvk), None);
        assert_eq!(found[2].dirs().len(), 2);
        assert_eq!(found[3].dirs().len(), 2, "Proton and Wine share one folder");
    }

    #[test]
    fn lutris_folders_follow_its_config() {
        let dir = |config: &str, category| {
            lutris_dirs(Path::new("/l"), config).into_iter().find(|(kind, _)| *kind == category).map(|(_, dir)| dir)
        };
        assert_eq!(dir("", Category::Wine), Some("/l/runners/wine".into()));
        let config = "[other]\nrunner_dir = /no\n[lutris]\nrunner_dir = /games/runners\nruntime_dir = ~/x\n";
        assert_eq!(dir(config, Category::Proton), Some("/games/runners/wine".into()));
        assert_eq!(dir(config, Category::Dxvk), None);
    }
}
