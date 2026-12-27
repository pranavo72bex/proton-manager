//! The game launchers on this computer, and the folder each keeps its tools in.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use proton_core::Category;

use crate::{
    proton::{self, Entry, Source},
    store, tinkergame,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Steam,
    Lutris,
    Heroic,
    Bottles,
    WineZgui,
    Faugus,
    ProtonAutogen,
    /// The Windows program of Epic Games inside a Wine prefix; `root` is that prefix.
    Epic,
    /// Epic's own Linux program, which runs games with a Proton that it picks itself.
    EpicLinux,
    /// A tool folder that the user added.
    Custom,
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
            Kind::Steam => vec![(Proton, root.join("compatibilitytools.d"))],
            // They use the tools of Steam, also when Steam itself is absent.
            Kind::Faugus | Kind::ProtonAutogen => vec![(Proton, steam_tools())],
            Kind::Lutris => lutris_dirs(&root, &fs::read_to_string(lutris_config(&root)).unwrap_or_default()),
            Kind::Heroic => vec![(Proton, root.join("tools/proton")), (Wine, root.join("tools/wine"))],
            Kind::Bottles => vec![
                (Proton, root.join("runners")),
                (Wine, root.join("runners")),
                (Dxvk, root.join("dxvk")),
            ],
            Kind::WineZgui => vec![(Wine, root.join("Runners"))],
            // The program that owns the prefix picks the tool.
            Kind::Epic | Kind::EpicLinux => Vec::new(),
            Kind::Custom => vec![(Proton, root.clone()), (Wine, root.clone()), (Dxvk, root.clone())],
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
            // They are scripts that need the programs of the system.
            Source::Provider(provider) if tinkergame::is_script(provider) => self.id == "steam" && !tinkergame::on_steamos(),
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

    /// True while this launcher runs and may write over edits to its files.
    pub fn running(&self) -> bool {
        match self.kind {
            Kind::Steam => running("steam"),
            Kind::Lutris => running("lutris"),
            Kind::Faugus => runs_script("faugus"),
            Kind::ProtonAutogen => runs_script("proton-autogen") || runs_script("proton_autogen"),
            Kind::Heroic => running("heroic"),
            Kind::Bottles => runs_script("bottles"),
            _ => false,
        }
    }

    /// Why the files that hold the setup of its games cannot be changed; empty when they can.
    pub fn config_problems(&self) -> Vec<String> {
        let games = lutris_config(&self.root).with_file_name("games");
        let checks = match self.kind {
            Kind::Steam => {
                let files = [Some(self.root.join("config/config.vdf")), proton::localconfig(&self.root), proton::shortcuts_file(&self.root)];
                files.into_iter().flatten().filter(|file| file.exists()).map(|file| store::replaceable(&file)).collect()
            }
            Kind::Lutris => vec![store::takes_files(&games)],
            Kind::Faugus => vec![store::takes_files(&self.root)],
            Kind::ProtonAutogen => vec![store::takes_files(&self.root.join("games"))],
            Kind::Heroic => vec![store::takes_files(&self.root.join("GamesConfig"))],
            // Their files are only read; Bottles changes its own.
            Kind::Bottles | Kind::WineZgui | Kind::Epic | Kind::EpicLinux | Kind::Custom => Vec::new(),
        };
        why(checks)
    }

    /// Why versions cannot be installed or removed here; empty when they can.
    pub fn tool_problems(&self) -> Vec<String> {
        why(self.dirs().into_iter().map(store::takes_files).collect())
    }

    /// Whether the games of this launcher can be listed.
    pub fn has_library(&self) -> bool {
        !matches!(self.kind, Kind::WineZgui | Kind::Custom)
    }

    /// The name without its packaging, and the packaging.
    pub fn packaging(&self) -> (&'static str, Option<&'static str>) {
        match self.name.strip_suffix(')').and_then(|name| name.split_once(" (")) {
            _ if self.kind == Kind::Custom => (self.name, None),
            Some((name, packaging)) => (name, Some(packaging)),
            None => (self.name, Some("Native")),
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

fn why(checks: Vec<proton::Result<()>>) -> Vec<String> {
    let mut lines: Vec<String> = checks.into_iter().filter_map(|check| Some(check.err()?.to_string())).collect();
    lines.dedup();
    lines
}

/// The tool folder of the native Steam, or of the Flatpak one when that is the only one.
pub fn steam_tools() -> PathBuf {
    let home = std::env::home_dir().unwrap_or_default();
    let native = xdg("XDG_DATA_HOME", ".local/share").unwrap_or_default().join("Steam");
    let flatpak = home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam");
    let steam = if !native.is_dir() && flatpak.is_dir() { flatpak } else { native };
    steam.join("compatibilitytools.d")
}

/// Lutris reads its old config folder while that exists, and its data folder otherwise.
pub fn lutris_config(root: &Path) -> PathBuf {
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

pub fn xdg(variable: &str, default: &str) -> Option<PathBuf> {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::home_dir().map(|home| home.join(default)))
}

/// The launchers that are installed, Steam first, then the folders that the user added.
pub fn launchers(custom: &[PathBuf]) -> Vec<Launcher> {
    let mut all = installed_launchers();
    all.extend(custom.iter().map(|root| {
        let name = root.file_name().unwrap_or(root.as_os_str()).to_string_lossy();
        Launcher::new(Kind::Custom, keep(&name), keep(&format!("folder:{}", root.display())), root.clone())
    }));
    all
}

/// Names of launchers are `'static`; each one is kept once.
fn keep(text: &str) -> &'static str {
    static KEPT: Mutex<BTreeSet<&str>> = Mutex::new(BTreeSet::new());
    let mut kept = KEPT.lock().expect("names lock");
    if let Some(known) = kept.get(text) {
        return known;
    }
    let new = Box::leak(text.to_owned().into_boxed_str());
    kept.insert(new);
    new
}

fn installed_launchers() -> Vec<Launcher> {
    let (Some(home), Some(data), Some(config)) = (
        std::env::home_dir(),
        xdg("XDG_DATA_HOME", ".local/share"),
        xdg("XDG_CONFIG_HOME", ".config"),
    ) else {
        return Vec::new();
    };
    let commands: Vec<PathBuf> = std::env::var_os("PATH").iter().flat_map(std::env::split_paths).collect();
    let menus: Vec<String> = std::env::var("XDG_DATA_DIRS")
        .unwrap_or_else(|_| "/usr/local/share:/usr/share".into())
        .split(':')
        .map(PathBuf::from)
        .chain([data.clone()])
        // Flatpak apps are launchers of their own.
        .filter(|dir| !dir.components().any(|part| part.as_os_str() == "flatpak"))
        .flat_map(|dir| fs::read_dir(dir.join("applications")).into_iter().flatten().flatten())
        .filter_map(|file| Some(file.file_name().to_str()?.strip_suffix(".desktop")?.to_lowercase()))
        .collect();
    let flatpaks = [PathBuf::from("/var/lib/flatpak/app"), data.join("flatpak/app")];
    let mut found = find(&home, &data, &config, |program| {
        if program.contains('.') {
            return flatpaks.iter().any(|dir| dir.join(program).is_dir());
        }
        // An absolute program replaces the folder in `join`. An AppImage has only a menu entry.
        commands.iter().any(|dir| dir.join(program).is_file()) || menus.iter().any(|menu| menu.ends_with(program))
    });
    found.extend(epic(&home, &data, &found));
    found
}

/// The folder of the Epic Games Launcher in a prefix.
pub const EPIC: &str = "drive_c/ProgramData/Epic/EpicGamesLauncher";

/// The list of games that Epic's Linux program keeps in its folder.
pub const EPIC_GAMES: &str = "installations.jsonl";

/// Where a prefix sits inside a folder: at the folder itself or in a `pfx` folder of its own.
#[derive(Clone, Copy)]
enum Place {
    Direct,
    Nested,
    Both,
}

impl Place {
    /// The prefix paths to check for one folder.
    fn candidates(self, path: PathBuf) -> impl Iterator<Item = PathBuf> {
        let nested = matches!(self, Self::Nested | Self::Both);
        let direct = matches!(self, Self::Direct | Self::Both);
        [nested.then(|| path.join("pfx")), direct.then_some(path)].into_iter().flatten()
    }
}

/// Epic's Linux program, and the prefixes that have the Windows one in them, in the places where launchers keep prefixes.
fn epic(home: &Path, data: &Path, launchers: &[Launcher]) -> Vec<Launcher> {
    let mut parents = vec![
        (data.join("wineprefixes"), Place::Both),
        (home.join("Games"), Place::Both),
        (home.join("Games/Heroic/Prefixes"), Place::Both),
        (home.join("Faugus"), Place::Both),
        (home.join("Games/Heroic/Prefixes/default"), Place::Both),
    ];
    for launcher in launchers {
        match launcher.kind {
            // Steam keeps every prefix in a `pfx` folder, so do not look for one at the entry itself.
            Kind::Steam => parents.extend(
                proton::libraries(&launcher.root)
                    .iter()
                    .map(|library| (library.join("steamapps/compatdata"), Place::Nested)),
            ),
            Kind::Bottles => parents.push((launcher.root.join("bottles"), Place::Both)),
            _ => {}
        }
    }
    let inside = parents.iter().flat_map(|(parent, place)| {
        fs::read_dir(parent)
            .into_iter()
            .flatten()
            .flatten()
            .flat_map(move |entry| place.candidates(entry.path()))
    });
    let mut roots: Vec<PathBuf> = Place::Direct
        .candidates(home.join(".wine"))
        .chain(inside)
        .filter(|prefix| prefix.join(EPIC).is_dir())
        .filter_map(|prefix| fs::canonicalize(prefix).ok())
        .collect();
    roots.sort();
    roots.dedup();
    let named = |root: PathBuf| {
        let own = if root.ends_with("pfx") { root.parent() } else { Some(root.as_path()) };
        let folder = own.and_then(Path::file_name).unwrap_or_default().to_string_lossy();
        Launcher::new(Kind::Epic, keep(&format!("Epic Games ({folder})")), keep(&format!("epic:{}", root.display())), root)
    };
    // It is often an AppImage without a menu entry, so its list of games is the sign of it.
    let linux = Some(data.join("com.epicgames.eglv2")).filter(|root| root.join(EPIC_GAMES).is_file());
    let linux = linux.map(|root| Launcher::new(Kind::EpicLinux, "Epic Games", "epic", root));
    linux.into_iter().chain(roots.into_iter().map(named)).collect()
}

/// A removed launcher leaves its files behind, so `installed` looks for its program or Flatpak ID.
fn find(home: &Path, data: &Path, config: &Path, installed: impl Fn(&str) -> bool) -> Vec<Launcher> {
    let app = |path: &str| home.join(".var/app").join(path);
    let candidates = [
        (
            Kind::Steam,
            "Steam",
            "steam",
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
            "com.valvesoftware.Steam",
            vec![
                app("com.valvesoftware.Steam/data/Steam"),
                app("com.valvesoftware.Steam/.local/share/Steam"),
            ],
        ),
        (Kind::Steam, "Steam (Snap)", "steam-snap", "/snap/bin/steam", vec![home.join("snap/steam/common/.steam/root")]),
        (Kind::Lutris, "Lutris", "lutris", "lutris", vec![data.join("lutris")]),
        (Kind::Lutris, "Lutris (Flatpak)", "lutris-flatpak", "net.lutris.Lutris", vec![app("net.lutris.Lutris/data/lutris")]),
        (Kind::Heroic, "Heroic", "heroic", "heroic", vec![config.join("heroic")]),
        (
            Kind::Heroic,
            "Heroic (Flatpak)",
            "heroic-flatpak",
            "com.heroicgameslauncher.hgl",
            vec![app("com.heroicgameslauncher.hgl/config/heroic")],
        ),
        (Kind::Bottles, "Bottles", "bottles", "bottles", vec![data.join("bottles")]),
        (
            Kind::Bottles,
            "Bottles (Flatpak)",
            "bottles-flatpak",
            "com.usebottles.bottles",
            vec![app("com.usebottles.bottles/data/bottles")],
        ),
        (Kind::WineZgui, "WineZGUI", "winezgui", "winezgui", vec![data.join("winezgui")]),
        (
            Kind::WineZgui,
            "WineZGUI (Flatpak)",
            "winezgui-flatpak",
            "io.github.fastrizwaan.WineZGUI",
            vec![app("io.github.fastrizwaan.WineZGUI/data/winezgui")],
        ),
        (
            Kind::Faugus,
            "Faugus",
            "faugus",
            "faugus-launcher",
            // Its first versions kept everything in the config folder.
            vec![data.join("faugus-launcher"), config.join("faugus-launcher")],
        ),
        (
            Kind::Faugus,
            "Faugus (Flatpak)",
            "faugus-flatpak",
            "io.github.Faugus.faugus-launcher",
            vec![
                app("io.github.Faugus.faugus-launcher/data/faugus-launcher"),
                app("io.github.Faugus.faugus-launcher/config/faugus-launcher"),
            ],
        ),
        (
            Kind::ProtonAutogen,
            "Proton-Autogen",
            "proton-autogen",
            "proton-autogen",
            vec![home.join(".config/proton-autogen")],
        ),
    ];
    let mut seen = Vec::new();
    candidates
        .into_iter()
        .filter(|(_, _, _, program, _)| installed(program))
        .filter_map(|(kind, name, id, _, roots)| {
            let root = roots.into_iter().find(|root| root.is_dir())?;
            Some(Launcher::new(kind, name, id, fs::canonicalize(&root).unwrap_or(root)))
        })
        // A link can make two installs of a launcher share one folder.
        .filter(|launcher| {
            let place = (launcher.kind, launcher.root.clone());
            let new = !seen.contains(&place);
            if new {
                seen.push(place);
            }
            new
        })
        .collect()
}

/// True while a program, or a Python script or module, with such a name runs.
fn runs_script(name: &str) -> bool {
    fs::read_dir("/proc").is_ok_and(|entries| {
        entries.flatten().any(|entry| fs::read(entry.path().join("cmdline")).is_ok_and(|line| is_script(&line, name)))
    })
}

fn is_script(command: &[u8], name: &str) -> bool {
    let mut parts = command.split(|byte| *byte == 0).map(String::from_utf8_lossy);
    let mut next = || parts.next().map(|part| part.rsplit('/').next().unwrap_or_default().to_owned()).unwrap_or_default();
    let program = next();
    if !program.starts_with("python") && !matches!(program.as_str(), "sh" | "bash" | "env") {
        return program.starts_with(name);
    }
    let script = next();
    if script == "-m" { next().starts_with(name) } else { script.starts_with(name) }
}

/// True while Steam runs a game: it starts each one through its own `reaper`.
pub fn game_running() -> bool {
    fs::read_dir("/proc").is_ok_and(|entries| {
        entries.flatten().any(|entry| fs::read(entry.path().join("cmdline")).is_ok_and(|line| is_game(&line)))
    })
}

fn is_game(command: &[u8]) -> bool {
    let mut parts = command.split(|byte| *byte == 0);
    parts.next().is_some_and(|program| program.ends_with(b"/reaper")) && parts.next() == Some(b"SteamLaunch")
}

// shortcut: does not tell two running Steam installs apart, match the process root if that is ever reported.
fn running(program: &str) -> bool {
    fs::read_dir("/proc").is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            entry.file_name().to_string_lossy().starts_with(|c: char| c.is_ascii_digit())
                && fs::read_to_string(entry.path().join("comm")).is_ok_and(|name| name.trim() == program)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_added_folder_lists_only_tools() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("wine-10/bin")).unwrap();
        fs::write(dir.path().join("wine-10/bin/wine"), "").unwrap();
        fs::create_dir(dir.path().join("Documents")).unwrap();
        let folder = launchers(&[dir.path().to_owned()]).pop().unwrap();
        assert_eq!((folder.kind, folder.packaging().1, folder.has_library()), (Kind::Custom, None, false));
        assert_eq!(crate::proton::Installed::read(&folder).unwrap().folders, [dir.path().join("wine-10")]);
        assert!(crate::proton::uninstall(&folder, &dir.path().join("Documents")).is_err());
        assert!(dir.path().join("Documents").exists());
        crate::proton::uninstall(&folder, &dir.path().join("wine-10")).unwrap();
        assert!(!dir.path().join("wine-10").exists());
    }

    #[test]
    fn names_the_packaging() {
        let steam = |name| Launcher::new(Kind::Steam, name, "steam", "/none".into()).packaging();
        assert_eq!(steam("Steam (Flatpak)"), ("Steam", Some("Flatpak")));
        assert_eq!(steam("Steam"), ("Steam", Some("Native")));
    }

    #[test]
    fn finds_launchers_and_their_tool_folders() {
        let home = tempfile::tempdir().unwrap();
        let (data, config) = (home.path().join(".local/share"), home.path().join(".config"));
        assert!(find(home.path(), &data, &config, |_| true).is_empty());
        for dir in [
            ".local/share/Steam",
            ".var/app/com.valvesoftware.Steam/data/Steam",
            ".local/share/bottles",
            ".config/heroic",
            ".var/app/io.github.Faugus.faugus-launcher/data/faugus-launcher",
            ".config/proton-autogen",
        ] {
            fs::create_dir_all(home.path().join(dir)).unwrap();
        }
        let found = find(home.path(), &data, &config, |_| true);
        let ids: Vec<_> = found.iter().map(|launcher| launcher.id).collect();
        assert_eq!(ids, ["steam", "steam-flatpak", "heroic", "bottles", "faugus-flatpak", "proton-autogen"]);
        assert!(found[0].dir(Category::Proton).unwrap().ends_with("Steam/compatibilitytools.d"));
        assert_eq!(found[0].dir(Category::Dxvk), None);
        assert_eq!(found[2].dirs().len(), 2);
        assert_eq!(found[3].dirs().len(), 2, "Proton and Wine share one folder");
        assert!(found[4].dir(Category::Proton).unwrap().ends_with("compatibilitytools.d"));
        let found = find(home.path(), &data, &config, |program| program == "steam");
        assert_eq!(found.len(), 1, "files of removed launchers do not count");

        let flatpak = home.path().join(".var/app/com.valvesoftware.Steam/data/Steam");
        fs::remove_dir(&flatpak).unwrap();
        std::os::unix::fs::symlink(data.join("Steam"), &flatpak).unwrap();
        let steams = find(home.path(), &data, &config, |_| true).into_iter().filter(|launcher| launcher.kind == Kind::Steam);
        assert_eq!(steams.map(|launcher| launcher.id).collect::<Vec<_>>(), ["steam"], "one entry per folder");
    }

    #[test]
    fn finds_the_epic_launcher_in_prefixes() {
        let home = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(home.path()).unwrap();
        let steam = Launcher::new(Kind::Steam, "Steam", "steam", root.join("steam"));
        for prefix in [".wine", "Games/epic", "steam/steamapps/compatdata/42/pfx"] {
            fs::create_dir_all(root.join(prefix).join(EPIC)).unwrap();
        }
        fs::create_dir_all(root.join("Games/other/drive_c")).unwrap();
        std::os::unix::fs::symlink(root.join("Games/epic"), root.join("Games/link")).unwrap();
        let linux = root.join("data/com.epicgames.eglv2");
        fs::create_dir_all(&linux).unwrap();
        assert_eq!(epic(&root, &root.join("data"), &[]).len(), 2, "a folder without a list of games does not count");
        fs::write(linux.join(EPIC_GAMES), "").unwrap();
        let found = epic(&root, &root.join("data"), &[steam]);
        let names: Vec<_> = found.iter().map(|launcher| launcher.name).collect();
        assert_eq!(names, ["Epic Games", "Epic Games (.wine)", "Epic Games (epic)", "Epic Games (42)"]);
        assert!(found.iter().all(|launcher| launcher.has_library() && launcher.dirs().is_empty()));
    }

    #[test]
    fn recognises_a_running_game() {
        assert!(is_game(b"/home/a/.local/share/Steam/ubuntu12_32/reaper\0SteamLaunch\0AppId=620\0--\0"));
        assert!(!is_game(b"/usr/bin/reaper\0song.rpp\0"));
        assert!(!is_game(b"grep\0SteamLaunch\0"));
        assert!(!is_game(b""));
    }

    #[test]
    fn recognises_a_running_script() {
        assert!(is_script(b"/usr/bin/python3\0-m\0faugus.launcher\0", "faugus"));
        assert!(is_script(b"python3.13\0/usr/bin/faugus-launcher\0", "faugus"));
        assert!(!is_script(b"proton-manager\0--launcher\0faugus\0", "faugus"));
        assert!(!is_script(b"vim\0faugus.py\0", "faugus"));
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
