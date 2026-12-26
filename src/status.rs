//! What stands in the way of a game, as far as its settings and this system tell.

use std::{collections::HashMap, path::PathBuf};

use crate::{
    folders,
    launcher::{Kind, Launcher},
    options,
    proton::{self, Game, Installed},
    system::{Fit, System},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    /// Something is missing; otherwise two things do not go together.
    pub missing: bool,
    /// The translation key, and what goes in its gaps.
    pub key: &'static str,
    pub words: Vec<String>,
}

/// Options of the catalog that cancel each other out.
const AGAINST: [(&str, &str); 8] = [
    ("PROTON_USE_WINED3D=1", "PROTON_ENABLE_NVAPI=1"),
    ("PROTON_USE_WINED3D=1", "PROTON_ENABLE_HDR=1"),
    ("PROTON_USE_WINED3D=1", "PROTON_DXVK_LOWLATENCY=1"),
    ("PROTON_USE_WINED3D=1", "DXVK_FRAME_RATE=60"),
    ("PROTON_ENABLE_HDR=1", "DXVK_NO_HDR=1"),
    ("PROTON_NO_D3D12=1", "PROTON_VKD3D_LOWLATENCY=1"),
    ("PROTON_HIDE_NVIDIA_GPU=1", "PROTON_ENABLE_NVAPI=1"),
    ("DRI_PRIME=1", "__NV_PRIME_RENDER_OFFLOAD=1"),
];

/// `tool` is what the game runs with, and `names` how the launcher calls each installed folder.
pub fn problems(
    launcher: &Launcher,
    game: &Game,
    tool: Option<&str>,
    installed: &Installed,
    names: &HashMap<PathBuf, String>,
    system: &System,
) -> Vec<Problem> {
    let problem = |missing, key, words: &[&str]| Problem { missing, key, words: words.iter().map(|word| (*word).to_owned()).collect() };
    let mut all = Vec::new();
    let folder = tool.and_then(|tool| names.iter().find(|(_, name)| *name == tool)).map(|(path, _)| path);
    if let Some(tool) = tool {
        match folder {
            Some(path) if folders::is_whole(path) == Some(false) => all.push(problem(true, "status_broken", &[tool])),
            None if is_gone(launcher, installed, tool) => all.push(problem(true, "status_not_installed", &[tool])),
            _ => {}
        }
    }

    let set = game.launch_options.as_deref().unwrap_or_default();
    // A sandbox has its own programs, which cannot be seen from here.
    let sandboxed = launcher.packaging().1 != Some("Native");
    for (label, option) in options::CATALOG.iter().flat_map(|(_, options)| *options).filter(|(_, option)| options::has(set, option)) {
        match system.fit(option) {
            Fit::NotInstalled if !sandboxed => all.push(problem(true, "status_not_installed", &[label])),
            Fit::OtherGpu => all.push(problem(false, "status_other_gpu", &[label])),
            _ => {}
        }
    }
    for program in options::overlay::programs(set) {
        if !sandboxed && system.fit(program) == Fit::NotInstalled {
            all.push(problem(true, "status_not_installed", &[program]));
        }
    }
    let unknown = folder.filter(|_| set.contains("PROTON_")).map(|path| folders::unknown_options(path)).unwrap_or_default();
    for option in unknown.iter().filter(|option| options::has(set, option)) {
        all.push(problem(false, "status_unknown_option", &[option, tool.unwrap_or_default()]));
    }
    for (one, other) in AGAINST.iter().filter(|(one, other)| options::has(set, one) && options::has(set, other)) {
        all.push(problem(false, "status_against", &[one, other]));
    }
    if !sandboxed && system.checks.iter().any(|check| check.name == "check_vulkan" && !check.ok) {
        all.push(problem(true, "check_vulkan_problem", &[]));
    }
    all
}

// shortcut: a tool in a folder named by STEAM_EXTRA_COMPAT_TOOLS_PATHS counts as missing, read it if someone uses that.
fn is_gone(launcher: &Launcher, installed: &Installed, tool: &str) -> bool {
    if launcher.kind != Kind::Steam {
        // The other launchers also use names that are not folders, such as "system".
        return proton::missing_version(launcher, installed, tool).is_some();
    }
    // Steam downloads Valve's own tools when a game needs them.
    let known = proton::valve().iter().chain(&proton::system_tools()).any(|entry| proton::mapping_name(entry) == tool);
    !known && !tool.starts_with("steamlinuxruntime") && !tool.starts_with("proton_")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn finds_what_is_missing_and_what_conflicts() {
        let dir = tempfile::tempdir().unwrap();
        let steam = |name| Launcher::new(Kind::Steam, name, "steam", dir.path().to_owned());
        let broken = dir.path().join("compatibilitytools.d/Broken");
        fs::create_dir_all(&broken).unwrap();
        fs::write(broken.join("proton"), "").unwrap();
        let installed = Installed::read(&steam("Steam")).unwrap();
        let names = HashMap::from([(broken, "Broken".to_owned())]);
        let system = System::default();
        let keys = |name, tool, set: &str| {
            let game = Game { launch_options: Some(set.into()), ..Game::default() };
            problems(&steam(name), &game, tool, &installed, &names, &system).iter().map(|p| (p.missing, p.key)).collect::<Vec<_>>()
        };
        assert_eq!(keys("Steam", None, "-novid"), []);
        assert_eq!(keys("Steam", Some("proton_9"), ""), []);
        assert_eq!(keys("Steam", Some("Broken"), ""), [(true, "status_broken")]);
        assert_eq!(keys("Steam", Some("GE-Proton1-1"), "gamemoderun %command%"), [(true, "status_not_installed"); 2]);
        assert_eq!(keys("Steam", None, "mangohud gamescope -f -- %command%"), [(true, "status_not_installed"); 2]);
        fs::write(dir.path().join("compatibilitytools.d/Broken/proton"), "PROTON_ENABLE_HDR").unwrap();
        let unknown = [(true, "status_broken"), (false, "status_unknown_option")];
        assert_eq!(keys("Steam", Some("Broken"), "PROTON_ENABLE_HDR=1 PROTON_ENABLE_WAYLAND=1 %command%"), unknown);
        assert_eq!(keys("Steam (Flatpak)", None, "gamemoderun %command%"), []);
        assert_eq!(keys("Steam", None, "PROTON_ENABLE_HDR=1 DXVK_NO_HDR=1 %command%"), [(false, "status_against")]);
    }
}
