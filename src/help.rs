//! Help for a game that does not start: what its Proton log says, and the setup that worked before.

use std::{
    collections::BTreeMap,
    fs,
    io::{Read as _, Seek as _, SeekFrom},
    path::{Path, PathBuf},
    sync::{Arc, LazyLock},
};

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::{
    history::key,
    launcher::{Launcher, xdg},
    log,
    proton::{self, Game, Result},
    system::{self, Check},
};

/// The part read from each end of a log, which can grow to gigabytes.
const PART: u64 = 4 << 20;

/// Words in a Proton log and the translation key that explains them, the clearest causes first.
const ERRORS: [(&[&str], &str); 9] = [
    (&["Prefix has an invalid version"], "log_prefix"),
    (&["No space left on device"], "log_disk"),
    (&["VK_ERROR_INCOMPATIBLE_DRIVER", "vkCreateInstance failed", "No adapters found", "Failed to create Vulkan instance"], "log_vulkan"),
    (&["VK_ERROR_OUT_OF_DEVICE_MEMORY", "VK_ERROR_OUT_OF_HOST_MEMORY"], "log_memory"),
    (&["VK_ERROR_DEVICE_LOST"], "log_gpu"),
    (&["Wine Mono is not installed"], "log_mono"),
    (&["Too many open files"], "log_files"),
    (&["err:module:import_dll"], "log_dll"),
    (&["Unhandled page fault", "Unhandled exception"], "log_crash"),
];

/// The newest log that Proton wrote for a Steam game.
pub fn log(launcher: &Launcher, app_id: u32) -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let home = match launcher.id {
        "steam-flatpak" => home.join(".var/app/com.valvesoftware.Steam"),
        "steam-snap" => home.join("snap/steam/common"),
        _ => home,
    };
    // Steam gives a non-Steam game a longer id when it runs.
    let ids = [u64::from(app_id), (u64::from(app_id) << 32) | 0x0200_0000];
    let logs = ids.map(|id| home.join(format!("steam-{id}.log")));
    logs.into_iter().filter(|path| path.is_file()).max_by_key(|path| path.metadata().and_then(|meta| meta.modified()).ok())
}

pub struct Log {
    pub path: PathBuf,
    /// The translation keys of the known errors, each with the file it names, if any.
    pub causes: Vec<(&'static str, String)>,
    /// The start and the end, without private details.
    pub lines: Arc<Vec<String>>,
}

pub fn read_log(path: PathBuf) -> Result<Log> {
    let mut file = fs::File::open(&path)?;
    let size = file.metadata()?.len();
    let mut bytes = Vec::new();
    file.by_ref().take(PART).read_to_end(&mut bytes)?;
    if size > PART {
        file.seek(SeekFrom::Start(PART.max(size.saturating_sub(PART))))?;
        file.take(PART).read_to_end(&mut bytes)?;
    }
    let text = String::from_utf8_lossy(&bytes);
    let private = Private::here();
    let lines = excerpt(&text).into_iter().map(|line| private.hide(line)).collect();
    Ok(Log { path, causes: causes(&text), lines: Arc::new(lines) })
}

/// The start of a log names the versions, and its end what went wrong.
fn excerpt(text: &str) -> Vec<&str> {
    const HEAD: usize = 100;
    const TAIL: usize = 900;
    const WIDTH: usize = 1000;
    let lines: Vec<&str> = text.lines().map(|line| &line[..line.floor_char_boundary(WIDTH)]).collect();
    if lines.len() <= HEAD + TAIL {
        return lines;
    }
    [&lines[..HEAD], &["…"], &lines[lines.len() - TAIL..]].concat()
}

/// What a bug report needs, without private details.
pub fn report(launchers: &[Launcher], checks: &[Check]) -> String {
    report_of(launchers, checks, &log::recent(50), &Private::here())
}

fn report_of(launchers: &[Launcher], checks: &[Check], recent: &[String], private: &Private) -> String {
    let mut lines = vec![format!("Proton Manager {} on {}", env!("CARGO_PKG_VERSION"), distribution())];
    for launcher in launchers {
        lines.push(format!("\n{} [{}] {}", launcher.name, launcher.id, launcher.root.display()));
        lines.extend(launcher.dirs().iter().map(|dir| format!("  tools: {}", dir.display())));
        let library = if launcher.has_library() { proton::library_with_problems(launcher) } else { Ok(Default::default()) };
        let unread = library.map_or_else(|e| vec![e.to_string()], |(_, problems)| problems);
        let problems = [launcher.config_problems(), launcher.tool_problems(), unread].concat();
        lines.extend(problems.iter().map(|problem| format!("  ! {problem}")));
    }
    lines.push(String::new());
    for check in checks {
        lines.push(format!("{} {} {}", if check.ok { "ok" } else { "! " }, check.name, check.found));
    }
    if !recent.is_empty() {
        lines.push("\nLog:".into());
        lines.extend_from_slice(recent);
    }
    lines.iter().map(|line| private.hide(line)).collect::<Vec<_>>().join("\n")
}

/// The name of this Linux distribution.
fn distribution() -> String {
    let release = fs::read_to_string("/etc/os-release").unwrap_or_default();
    release.lines().find_map(|line| line.strip_prefix("PRETTY_NAME=")).unwrap_or("Linux").trim_matches('"').to_owned()
}

/// The facts that a report on ProtonDB asks for, to paste into its form.
pub fn protondb_report(game: &Game, tool: &str, options: &str) -> String {
    let kernel = fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    protondb_report_of(game, tool, options, &[distribution(), format!("Linux {}", kernel.trim())], &system::graphics(), &Private::here())
}

fn protondb_report_of(game: &Game, tool: &str, options: &str, system: &[String], cards: &[String], private: &Private) -> String {
    let or_none = |text: &str| if text.is_empty() { "none".to_owned() } else { text.to_owned() };
    let mut lines = vec![
        format!("Game: {} ({})", game.name, game.app_id),
        format!("Proton version: {}", or_none(tool)),
        format!("Launch options: {}", or_none(options)),
        format!("System: {}", system.join(", ")),
    ];
    lines.extend(cards.iter().map(|card| format!("GPU: {card}")));
    lines.iter().map(|line| private.hide(line)).collect::<Vec<_>>().join("\n")
}

/// What must not leave this computer with a log.
struct Private(Vec<(Regex, &'static str)>);

impl Private {
    fn here() -> Self {
        let var = |name| std::env::var(name).unwrap_or_default();
        let host = fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
        Self::of(&var("HOME"), &var("USER"), host.trim())
    }

    fn of(home: &str, user: &str, host: &str) -> Self {
        // The folder can have another name than the user.
        let folder = home.rsplit('/').next().unwrap_or_default();
        // Windows cuts the name of a computer.
        let short = host.get(..15).unwrap_or_default();
        let names = [(home, "~"), (user, "<user>"), (folder, "<user>"), (host, "<host>"), (short, "<host>")];
        let names = names.into_iter().filter(|(name, _)| !name.is_empty() && *name != "/").filter_map(|(name, new)| {
            let start = if name.starts_with('/') { "" } else { r"\b" };
            Some((Regex::new(&format!(r"(?i){start}{}\b", regex::escape(name))).ok()?, new))
        });
        Self(names.collect())
    }

    fn hide(&self, line: &str) -> String {
        let hidden = self.0.iter().fold(line.to_owned(), |line, (name, new)| name.replace_all(&line, *new).into_owned());
        PRIVATE.iter().fold(hidden, |line, (pattern, new)| pattern.replace_all(&line, *new).into_owned())
    }
}

/// Some versions of files look like addresses; they go too, for safety.
static PRIVATE: LazyLock<[(Regex, &str); 6]> = LazyLock::new(|| {
    [
        (r#"(?i)([\w-]*(?:password|passwd|token|secret|ticket|auth|session|api_?key|jwt)[\w-]*['"]?\s*(?:[=:]|['"],)\s*(?:bearer\s+)?['"]?)[^\s'"&,]+"#, "${1}<secret>"),
        (r"\b7656119\d{10}\b", "<steam-id>"),
        (r"(U:1:|userdata[/\\]+)\d+", "${1}<steam-id>"),
        (r"[\w.+-]+@[\w-]+(?:\.[\w-]+)*\.[A-Za-z]{2,}\b", "<email>"),
        (r"\b(?:(?:25[0-5]|2[0-4]\d|1?\d?\d)\.){3}(?:25[0-5]|2[0-4]\d|1?\d?\d)\b", "<address>"),
        (r"(?i)\b(?:[0-9a-f]{2}[:-]){5}[0-9a-f]{2}\b", "<address>"),
    ]
    .map(|(pattern, new)| (Regex::new(pattern).expect("a valid pattern"), new))
});

fn causes(text: &str) -> Vec<(&'static str, String)> {
    let cause = |(words, key): &(&[&str], &'static str)| {
        let line = text.lines().find(|line| words.iter().any(|word| line.contains(word)))?;
        // err:module:import_dll Library X.dll (which is needed by L"C:\\game.exe") not found
        let library = line.split_once("Library ").and_then(|(_, rest)| rest.split_whitespace().next());
        Some((*key, library.unwrap_or_default().to_owned()))
    };
    ERRORS.iter().filter_map(cause).collect()
}

/// A Proton version and launch options that belong together.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Setup {
    pub tool: Option<String>,
    pub options: Option<String>,
}

type Setups = BTreeMap<String, Setup>;

fn file() -> Result<PathBuf> {
    Ok(xdg("XDG_CONFIG_HOME", ".config").ok_or("no home folder")?.join("proton-manager/working.json"))
}

fn read(path: &Path) -> Result<Setups> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(serde_json::from_str(&text)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Setups::new()),
        Err(e) => Err(e.into()),
    }
}

pub fn working(launcher: &Launcher, app_id: u32) -> Option<Setup> {
    read(&file().ok()?).ok()?.remove(&key(launcher, app_id))
}

/// Remembers the setup of games. Without `replace`, one that is already there wins.
pub fn remember(launcher: &Launcher, setups: Vec<(u32, Setup)>, replace: bool) -> Result<()> {
    store(&file()?, setups.into_iter().map(|(id, setup)| (key(launcher, id), setup)), replace)
}

fn store(path: &Path, setups: impl Iterator<Item = (String, Setup)>, replace: bool) -> Result<()> {
    let old = read(path)?;
    let mut all = old.clone();
    for (key, setup) in setups {
        if replace || !all.contains_key(&key) {
            all.insert(key, setup);
        }
    }
    if all == old {
        return Ok(());
    }
    crate::store::save(path, &all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launcher::Kind;

    #[test]
    fn a_report_names_problems_and_no_private_details() {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join("faugus");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("games.json"), "{").unwrap();
        let faugus = Launcher::new(Kind::Faugus, "Faugus", "faugus", root);
        let check = Check { name: "check_vulkan", problem: "", ok: false, found: "none".into(), fix: None };
        let private = Private::of(home.path().to_str().unwrap(), "foxuser", "foxhost");
        let text = report_of(&[faugus], &[check], &["2026-01-01 foxuser on foxhost failed".into()], &private);
        for part in ["Faugus [faugus] ~/faugus", "!  check_vulkan none", "2026-01-01 <user> on <host> failed", "  ! "] {
            assert!(text.contains(part), "{part}: {text}");
        }
        assert!(!text.contains(home.path().to_str().unwrap()), "{text}");
    }

    #[test]
    fn a_protondb_report_has_the_setup_and_no_private_details() {
        let game = Game { app_id: 620, name: "Portal 2".into(), ..Game::default() };
        let private = Private::of("/home/ann", "ann", "ann-tower");
        let text = protondb_report_of(&game, "GE-Proton10-34", "LOG=/home/ann/x %command%", &["Arch Linux".into(), "Linux 7.1".into()], &["Card, radv".into()], &private);
        let whole = "Game: Portal 2 (620)\nProton version: GE-Proton10-34\nLaunch options: LOG=~/x %command%\nSystem: Arch Linux, Linux 7.1\nGPU: Card, radv";
        assert_eq!(text, whole);
        assert!(protondb_report_of(&game, "", "", &[], &[], &private).contains("Proton version: none\nLaunch options: none"));
    }

    #[test]
    fn a_shared_log_has_no_private_details() {
        let private = Private::of("/home/ann", "ann", "ann-tower");
        for (line, shared) in [
            ("/home/ann/.steam Z:\\home\\ann\\x Annex", "~/.steam Z:\\home\\<user>\\x Annex"),
            ("COMPUTERNAME=ANN-TOWER", "COMPUTERNAME=<user>-TOWER"),
            ("game.exe -AUTH_PASSWORD=ab.c1 -epicusername", "game.exe -AUTH_PASSWORD=<secret> -epicusername"),
            ("['--token', 'abc', '-dx11'] Authorization: Bearer q1", "['--token', '<secret>', '-dx11'] Authorization: Bearer <secret>"),
            ("76561198000000001 [U:1:42] userdata/42/x", "<steam-id> [U:1:<steam-id>] userdata/<steam-id>/x"),
            ("a.b@mail.example.org at 192.168.1.20 aa:bb:cc:dd:ee:0f", "<email> at <address> <address>"),
            ("0024:err:module:import_dll Library a.dll (10.0.19045.1)", "0024:err:module:import_dll Library a.dll (10.0.19045.1)"),
        ] {
            assert_eq!(private.hide(line), shared);
        }
        assert_eq!(Private::of("/home/b", "c", "tower").hide("on TOWER by c"), "on <host> by <user>");
    }

    #[test]
    fn keeps_both_ends_of_a_long_log() {
        let text: String = (0..5000).map(|nth| format!("{nth}\n")).collect();
        let lines = excerpt(&text);
        assert_eq!((lines.len(), lines[0], lines[100], lines[1000]), (1001, "0", "…", "4999"));
        assert_eq!(excerpt("a\nb"), ["a", "b"]);
    }

    #[test]
    fn explains_a_log_from_both_ends() {
        let explain = |path: &PathBuf| read_log(path.clone()).map(|log| log.causes);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("steam-1.log");
        let first = "0024:err:module:import_dll Library MSVCP140.dll (which is needed by L\"C:\\\\a.exe\") not found\n";
        fs::write(&path, format!("{first}{}wine: Unhandled page fault on read\n", "fixme: x\n".repeat(1 << 20))).unwrap();
        assert_eq!(explain(&path).unwrap(), [("log_dll", "MSVCP140.dll".to_owned()), ("log_crash", String::new())]);
        fs::write(&path, "fixme:ntdll:all fine\n").unwrap();
        assert!(explain(&path).unwrap().is_empty());
    }

    #[test]
    fn the_first_setup_stays_until_the_user_marks_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new/working.json");
        let setup = |tool: &str| Setup { tool: Some(tool.into()), options: None };
        let put = |tool, replace| store(&path, [("steam/1".to_owned(), setup(tool))].into_iter(), replace).unwrap();
        put("a", false);
        put("b", false);
        assert_eq!(read(&path).unwrap()["steam/1"], setup("a"));
        put("c", true);
        assert_eq!(read(&path).unwrap()["steam/1"], setup("c"));
        // A damaged file is reported, not replaced.
        fs::write(&path, "{").unwrap();
        assert!(store(&path, [("steam/1".to_owned(), setup("d"))].into_iter(), true).is_err());
    }
}
