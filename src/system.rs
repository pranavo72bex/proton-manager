//! What this computer has for games, what is missing, and the command that adds it.
//! The commands are only shown: nothing here changes the system.

use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gpu {
    Nvidia,
    Amd,
    Intel,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Card {
    gpu: Gpu,
    /// The card that shows the desktop.
    boot: bool,
    /// Bytes of its own memory; only the driver of AMD says so.
    memory: u64,
}

/// The graphics cards with their drivers, as programs of this computer name them.
pub fn graphics() -> Vec<String> {
    let run = |program: &str, args: &[&str]| {
        let output = std::process::Command::new(program).args(args).output().ok()?;
        output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    };
    let cards = run("vulkaninfo", &["--summary"]).map(|text| vulkan_cards(&text)).unwrap_or_default();
    if !cards.is_empty() {
        return cards;
    }
    let nvidia = fs::read_to_string("/sys/module/nvidia/version").unwrap_or_default();
    run("lspci", &["-mm", "-d", "::0300"])
        .into_iter()
        .chain(run("lspci", &["-mm", "-d", "::0302"]))
        .flat_map(|text| pci_cards(&text, nvidia.trim()))
        .collect()
}

/// The cards in the summary of `vulkaninfo`, without the ones that a program draws.
fn vulkan_cards(text: &str) -> Vec<String> {
    let mut cards = Vec::new();
    for block in text.split("\nGPU").skip(1) {
        let value = |key: &str| block.lines().find_map(|line| line.trim().strip_prefix(key)?.trim_start().strip_prefix('=')).map_or("", str::trim);
        if value("deviceType") != "PHYSICAL_DEVICE_TYPE_CPU" && !value("deviceName").is_empty() {
            let card = format!("{}, {} {}", value("deviceName"), value("driverName"), value("driverInfo"));
            cards.push(card.trim_end().trim_end_matches(',').to_owned());
        }
    }
    cards.dedup();
    cards
}

/// The cards in a list of `lspci -mm`: place, class, maker and name.
fn pci_cards(text: &str, nvidia: &str) -> Vec<String> {
    let card = |line: &str| {
        let words: Vec<&str> = line.split('"').skip(1).step_by(2).collect();
        let (maker, name) = (*words.get(1)?, *words.get(2)?);
        let driver = if maker.contains("NVIDIA") && !nvidia.is_empty() { format!(", NVIDIA {nvidia}") } else { String::new() };
        Some(format!("{maker} {name}{driver}"))
    };
    text.lines().filter_map(card).collect()
}

/// One thing that games need.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    /// The translation keys of the name and of what a failure means.
    pub name: &'static str,
    pub problem: &'static str,
    pub ok: bool,
    /// What the check found, such as the name of the driver or a folder.
    pub found: String,
    /// The command that solves it on this distribution, when one is known.
    pub fix: Option<String>,
}

/// How an option of the catalog fits this computer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fit {
    Works,
    NotInstalled,
    OtherGpu,
}

#[derive(Clone, Copy, PartialEq)]
enum Family {
    Arch,
    Debian,
    Fedora,
    /// Fedora with a read-only system, such as Bazzite.
    Ostree,
    Suse,
}

/// Programs that launch options put before the game. The last ones are in no usual repository.
const WRAPPERS: [(&str, Option<&str>); 6] = [
    ("gamemoderun", Some("gamemode")),
    ("mangohud", Some("mangohud")),
    ("gamescope", Some("gamescope")),
    ("scopebuddy", None),
    ("game-performance", None),
    ("obs-gamecapture", None),
];

/// Options that do nothing without a card of this maker. NVAPI is not here: OptiScaler uses it on AMD.
const ONLY_FOR: [(&str, Gpu); 12] = [
    ("ENABLE_LAYER_MESA_ANTI_LAG=1", Gpu::Amd),
    ("PROTON_DLSS_UPGRADE=1", Gpu::Nvidia),
    ("PROTON_DLSS_INDICATOR=1", Gpu::Nvidia),
    ("PROTON_STREAMLINE_UPGRADE=1", Gpu::Nvidia),
    ("PROTON_ENABLE_NGX_UPDATER=1", Gpu::Nvidia),
    ("PROTON_HIDE_NVIDIA_GPU=1", Gpu::Nvidia),
    ("PROTON_NVIDIA_LIBS=1", Gpu::Nvidia),
    ("NVPRESENT_ENABLE_SMOOTH_MOTION=1", Gpu::Nvidia),
    ("__NV_PRIME_RENDER_OFFLOAD=1", Gpu::Nvidia),
    ("__VK_LAYER_NV_optimus=NVIDIA_only", Gpu::Nvidia),
    ("__GLX_VENDOR_LIBRARY_NAME=nvidia", Gpu::Nvidia),
    ("PROTON_HIDE_INTEL_GPU=1", Gpu::Intel),
];

/// Variables that can force the driver that draws without a GPU.
const DRIVER_VARIABLES: [&str; 3] = ["VK_DRIVER_FILES", "VK_ICD_FILENAMES", "LIBGL_ALWAYS_SOFTWARE"];

/// What the distributions that care about games set.
const MAP_COUNT: u64 = 1_048_576;

fn numbers(name: &str) -> Vec<u64> {
    name.split(|c: char| !c.is_ascii_digit()).filter_map(|part| part.parse().ok()).collect()
}

/// Sorts tools by family, and the newest version of a family first.
pub fn version_order(name: &str) -> (String, std::cmp::Reverse<Vec<u64>>) {
    let family = name.split(|c: char| c.is_ascii_digit()).next().unwrap_or_default();
    (family.trim_end_matches([' ', '-', '_', '.']).to_lowercase(), std::cmp::Reverse(numbers(name)))
}

/// The newest GE-Proton of these names, or else the newest Proton-CachyOS.
pub fn best_build<'a>(names: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    names
        .filter_map(|name| {
            let lower = name.to_lowercase();
            let rank = if lower.starts_with("ge-proton") { 2 } else { u8::from(lower.starts_with("proton-cachyos")) };
            (rank > 0).then(|| (rank, numbers(name), name))
        })
        .max()
        .map(|(.., name)| name)
}

#[derive(Default)]
pub struct System {
    cards: Vec<Card>,
    wrappers: Vec<&'static str>,
    family: Option<Family>,
    pub checks: Vec<Check>,
}

impl System {
    pub fn read(libraries: &[PathBuf]) -> Self {
        let path: Vec<PathBuf> = std::env::var_os("PATH").iter().flat_map(std::env::split_paths).collect();
        let forced = DRIVER_VARIABLES.into_iter().find(|name| {
            std::env::var(name).is_ok_and(|value| if *name == "LIBGL_ALWAYS_SOFTWARE" { value == "1" || value == "true" } else { value.contains("lvp") })
        });
        Self::look(Path::new("/"), |program| path.iter().any(|dir| dir.join(program).is_file()), forced, libraries)
    }

    fn look(root: &Path, on_path: impl Fn(&str) -> bool, forced: Option<&str>, libraries: &[PathBuf]) -> Self {
        let mut system = Self {
            cards: cards(root),
            wrappers: WRAPPERS.iter().map(|(program, _)| *program).filter(|program| on_path(program)).collect(),
            family: family(root),
            checks: Vec::new(),
        };
        let drivers = drivers(root);
        system.checks = vec![
            system.software(root, &drivers, forced),
            system.vulkan(&drivers),
            system.vulkan_32(root),
            ntsync(root),
            map_count(root),
            system.controllers(root),
            ntfs(root, libraries),
        ];
        system
    }

    fn has(&self, gpu: Gpu) -> bool {
        self.cards.iter().any(|card| card.gpu == gpu)
    }

    /// The makers of the cards, each once.
    fn gpus(&self) -> impl Iterator<Item = Gpu> {
        [Gpu::Nvidia, Gpu::Amd, Gpu::Intel].into_iter().filter(|gpu| self.has(*gpu))
    }

    pub fn fit(&self, option: &str) -> Fit {
        let program = option.split(' ').next().unwrap_or_default();
        if WRAPPERS.iter().any(|(name, _)| *name == program) && !self.wrappers.contains(&program) {
            return Fit::NotInstalled;
        }
        let maker = ONLY_FOR.iter().find(|(name, _)| *name == option);
        // An unknown card must not hide anything.
        if maker.is_some_and(|(_, gpu)| !self.cards.is_empty() && !self.has(*gpu)) {
            return Fit::OtherGpu;
        }
        Fit::Works
    }

    /// The command that installs the program of an option.
    pub fn install_wrapper(&self, option: &str) -> Option<String> {
        let program = option.split(' ').next()?;
        let package = WRAPPERS.iter().find(|(name, _)| *name == program)?.1?;
        self.install(&[package.into()])
    }

    /// The launch options this hardware needs: none, unless the game would run on the weaker card.
    pub fn recommended(&self) -> &'static [&'static str] {
        let boot = self.cards.iter().find(|card| card.boot).map_or(0, |card| card.memory);
        let second = |gpu| self.cards.iter().find(move |card| card.gpu == gpu && !card.boot);
        if !self.cards.iter().any(|card| card.boot) {
            return &[];
        }
        if second(Gpu::Nvidia).is_some() {
            return &["__NV_PRIME_RENDER_OFFLOAD=1", "__VK_LAYER_NV_optimus=NVIDIA_only", "__GLX_VENDOR_LIBRARY_NAME=nvidia"];
        }
        // shortcut: a second card of Intel is not seen as the stronger one, until its driver tells its memory.
        // The second card can also be the small one inside the processor.
        if second(Gpu::Amd).is_some_and(|card| card.memory > boot && card.memory >= 2 << 30) {
            return &["DRI_PRIME=1"];
        }
        &[]
    }

    fn install(&self, packages: &[String]) -> Option<String> {
        if packages.is_empty() {
            return None;
        }
        let start = match self.family? {
            Family::Arch => "sudo pacman -S --needed",
            Family::Debian => "sudo apt install",
            Family::Fedora => "sudo dnf install",
            Family::Ostree => "sudo rpm-ostree install",
            Family::Suse => "sudo zypper install",
        };
        Some(format!("{start} {}", packages.join(" ")))
    }

    fn software(&self, root: &Path, drivers: &[String], forced: Option<&str>) -> Check {
        let device = names(&root.join("dev/dri")).iter().any(|name| name.starts_with("renderD"));
        let real = drivers.iter().any(|name| !is_software(name));
        let found = match forced {
            Some(name) => name.to_owned(),
            None if !device => "/dev/dri".into(),
            None if !real => "llvmpipe".into(),
            None => String::new(),
        };
        // A missing driver is told, with its command, by the next check.
        Check { name: "check_software", problem: "check_software_problem", ok: found.is_empty(), found, fix: forced.map(|name| format!("unset {name}")) }
    }

    fn vulkan(&self, drivers: &[String]) -> Check {
        let missing: Vec<Gpu> = self.gpus().filter(|gpu| !drivers.iter().any(|name| drives(name, *gpu))).collect();
        let packages: Option<Vec<String>> = missing.iter().map(|gpu| self.driver(*gpu)).collect();
        Check {
            name: "check_vulkan",
            problem: "check_vulkan_problem",
            ok: missing.is_empty(),
            found: makers(if missing.is_empty() { self.gpus().collect() } else { missing }),
            fix: packages.and_then(|packages| self.install(&packages)),
        }
    }

    fn driver(&self, gpu: Gpu) -> Option<String> {
        let name = match (self.family?, gpu) {
            (Family::Arch, Gpu::Nvidia) => "nvidia-open-dkms nvidia-utils",
            (Family::Arch, Gpu::Amd) => "vulkan-radeon",
            (Family::Arch, Gpu::Intel) => "vulkan-intel",
            (Family::Fedora | Family::Ostree, Gpu::Nvidia) => "akmod-nvidia",
            (Family::Debian | Family::Fedora | Family::Ostree, Gpu::Amd | Gpu::Intel) => "mesa-vulkan-drivers",
            (Family::Suse, Gpu::Amd) => "libvulkan_radeon",
            (Family::Suse, Gpu::Intel) => "libvulkan_intel",
            // The package depends on the age of the card.
            (Family::Debian | Family::Suse, Gpu::Nvidia) => return None,
        };
        Some(name.into())
    }

    /// Many Windows games and launchers are 32-bit, and need a second copy of the driver.
    fn vulkan_32(&self, root: &Path) -> Check {
        let mut dirs = vec!["usr/lib32", "usr/lib/i386-linux-gnu", "run/opengl-driver-32/lib"];
        // Fedora and openSUSE keep the 32-bit files in /usr/lib; elsewhere /usr/lib64 is a link to it.
        if root.join("usr/lib64").symlink_metadata().is_ok_and(|meta| meta.is_dir()) {
            dirs.push("usr/lib");
        }
        let has = |file: &str| dirs.iter().any(|dir| root.join(dir).join(file).exists());
        let there = |gpu: Gpu| match gpu {
            Gpu::Nvidia => has("libGLX_nvidia.so.0") || has("libvulkan_nouveau.so"),
            Gpu::Amd => has("libvulkan_radeon.so"),
            Gpu::Intel => has("libvulkan_intel.so"),
        };
        let missing: Vec<Gpu> = self.gpus().filter(|gpu| !there(*gpu)).collect();
        let loader = has("libvulkan.so.1");
        let mut found = makers(if missing.is_empty() { self.gpus().collect() } else { missing.clone() });
        if !loader {
            found = format!("libvulkan.so.1 {found}").trim().into();
        }
        let mut packages: Option<Vec<String>> = missing.iter().map(|gpu| self.driver_32(root, *gpu)).collect();
        if let (false, Some(packages), Some(family)) = (loader, &mut packages, self.family) {
            packages.push(
                match family {
                    Family::Arch => "lib32-vulkan-icd-loader",
                    Family::Debian => "libvulkan1:i386",
                    Family::Fedora | Family::Ostree => "vulkan-loader.i686",
                    Family::Suse => "libvulkan1-32bit",
                }
                .into(),
            );
        }
        let mut fix = packages.and_then(|mut packages| {
            packages.dedup();
            self.install(&packages)
        });
        if self.family == Some(Family::Debian) {
            fix = fix.map(|command| format!("sudo dpkg --add-architecture i386 && sudo apt update && {command}"));
        }
        Check { name: "check_vulkan_32", problem: "check_vulkan_32_problem", ok: loader && missing.is_empty(), found, fix }
    }

    fn driver_32(&self, root: &Path, gpu: Gpu) -> Option<String> {
        let name = match (self.family?, gpu) {
            (Family::Arch, Gpu::Nvidia) => "lib32-nvidia-utils",
            (Family::Arch, Gpu::Amd) => "lib32-vulkan-radeon",
            (Family::Arch, Gpu::Intel) => "lib32-vulkan-intel",
            (Family::Debian, Gpu::Nvidia) => {
                if release(root).contains("ID=debian") {
                    return Some("nvidia-driver-libs:i386".into());
                }
                // Ubuntu has a package for each driver series.
                let version = fs::read_to_string(root.join("sys/module/nvidia/version")).ok()?;
                return Some(format!("libnvidia-gl-{}:i386", version.trim().split('.').next()?));
            }
            (Family::Debian, _) => "mesa-vulkan-drivers:i386",
            (Family::Fedora | Family::Ostree, Gpu::Nvidia) => "xorg-x11-drv-nvidia-libs.i686",
            (Family::Fedora | Family::Ostree, _) => "mesa-vulkan-drivers.i686",
            (Family::Suse, Gpu::Amd) => "libvulkan_radeon-32bit",
            (Family::Suse, Gpu::Intel) => "libvulkan_intel-32bit",
            (Family::Suse, Gpu::Nvidia) => return None,
        };
        Some(name.into())
    }

    /// Without these rules only root may open the virtual pad of Steam Input and the raw data of a controller.
    fn controllers(&self, root: &Path) -> Check {
        let rules = ["etc/udev/rules.d", "usr/lib/udev/rules.d", "lib/udev/rules.d"];
        let found = rules
            .iter()
            .flat_map(|dir| names(&root.join(dir)))
            .find(|name| name.ends_with(".rules") && (name.contains("steam") || name.contains("game-device")));
        Check {
            name: "check_controllers",
            problem: "check_controllers_problem",
            ok: found.is_some(),
            found: found.unwrap_or_default(),
            fix: self.install(&["steam-devices".into()]),
        }
    }
}

fn makers(gpus: Vec<Gpu>) -> String {
    let names = gpus.into_iter().map(|gpu| match gpu {
        Gpu::Nvidia => "NVIDIA",
        Gpu::Amd => "AMD",
        Gpu::Intel => "Intel",
    });
    names.collect::<Vec<_>>().join(", ")
}

fn names(dir: &Path) -> Vec<String> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    let mut names: Vec<String> = entries.map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

fn release(root: &Path) -> String {
    let read = |path: &str| fs::read_to_string(root.join(path)).ok();
    read("etc/os-release").or_else(|| read("usr/lib/os-release")).unwrap_or_default()
}

fn family(root: &Path) -> Option<Family> {
    let text = release(root);
    let value = |key: &str| text.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix('=')).unwrap_or_default().trim_matches('"').to_owned();
    // SteamOS has a read-only system that comes with all of this.
    if value("ID") == "steamos" {
        return None;
    }
    let names = format!("{} {}", value("ID"), value("ID_LIKE"));
    names.split_whitespace().find_map(|name| match name {
        "arch" => Some(Family::Arch),
        "debian" | "ubuntu" => Some(Family::Debian),
        "fedora" | "rhel" if root.join("run/ostree-booted").exists() => Some(Family::Ostree),
        "fedora" | "rhel" => Some(Family::Fedora),
        "suse" | "opensuse" | "opensuse-tumbleweed" | "opensuse-leap" => Some(Family::Suse),
        _ => None,
    })
}

fn cards(root: &Path) -> Vec<Card> {
    let dir = root.join("sys/class/drm");
    let names = names(&dir).into_iter();
    // The others are the outputs of a card, such as card0-DP-1.
    let cards = names.filter(|name| name.strip_prefix("card").is_some_and(|nth| !nth.is_empty() && nth.bytes().all(|c| c.is_ascii_digit())));
    cards
        .filter_map(|name| {
            let read = |file: &str| fs::read_to_string(dir.join(&name).join("device").join(file)).map(|text| text.trim().to_owned());
            let gpu = match read("vendor").ok()?.as_str() {
                "0x10de" => Gpu::Nvidia,
                "0x1002" => Gpu::Amd,
                "0x8086" => Gpu::Intel,
                _ => return None,
            };
            let memory = read("mem_info_vram_total").ok().and_then(|text| text.parse().ok()).unwrap_or(0);
            Some(Card { gpu, boot: read("boot_vga").is_ok_and(|text| text == "1"), memory })
        })
        .collect()
}

/// The file names of the Vulkan drivers.
fn drivers(root: &Path) -> Vec<String> {
    let dirs = ["usr/share", "usr/local/share", "etc", "run/opengl-driver/share"];
    dirs.iter().flat_map(|dir| names(&root.join(dir).join("vulkan/icd.d"))).filter(|name| name.ends_with(".json")).collect()
}

fn is_software(driver: &str) -> bool {
    ["lvp", "swrast", "swiftshader"].iter().any(|name| driver.contains(name))
}

fn drives(driver: &str, gpu: Gpu) -> bool {
    let names: &[&str] = match gpu {
        Gpu::Nvidia => &["nvidia", "nouveau"],
        Gpu::Amd => &["radeon", "amd"],
        Gpu::Intel => &["intel"],
    };
    names.iter().any(|name| driver.contains(name))
}

fn ntsync(root: &Path) -> Check {
    let kernel = fs::read_to_string(root.join("proc/sys/kernel/osrelease")).unwrap_or_default();
    let mut numbers = kernel.split(|c: char| !c.is_ascii_digit()).map(|part| part.parse().unwrap_or(0_u32));
    let new = (numbers.next().unwrap_or(0), numbers.next().unwrap_or(0)) >= (6, 14);
    let ok = root.join("dev/ntsync").exists();
    Check {
        name: "check_ntsync",
        problem: if new { "check_ntsync_problem" } else { "check_ntsync_old_kernel" },
        ok,
        found: if ok { "/dev/ntsync".into() } else { format!("Linux {}", kernel.trim()) },
        fix: new.then(|| "sudo modprobe ntsync && echo ntsync | sudo tee /etc/modules-load.d/ntsync.conf".into()),
    }
}

fn map_count(root: &Path) -> Check {
    let text = fs::read_to_string(root.join("proc/sys/vm/max_map_count")).unwrap_or_default();
    let count: Option<u64> = text.trim().parse().ok();
    Check {
        name: "check_map_count",
        problem: "check_map_count_problem",
        ok: count.is_none_or(|count| count >= MAP_COUNT),
        found: format!("vm.max_map_count = {}", text.trim()),
        fix: Some(format!("echo vm.max_map_count={MAP_COUNT} | sudo tee /etc/sysctl.d/90-games.conf && sudo sysctl --system")),
    }
}

/// Proton needs file names and links that NTFS does not keep.
fn ntfs(root: &Path, libraries: &[PathBuf]) -> Check {
    let mounts = fs::read_to_string(root.join("proc/mounts")).unwrap_or_default();
    let mounts: Vec<(PathBuf, &str)> = mounts
        .lines()
        .filter_map(|line| {
            let mut words = line.split(' ').skip(1);
            // The kernel writes a space as an octal number.
            Some((words.next()?.replace("\\040", " ").into(), words.next()?))
        })
        .collect();
    let on_ntfs = |library: &PathBuf| {
        let library = library.canonicalize().unwrap_or_else(|_| library.clone());
        let mount = mounts.iter().filter(|(place, _)| library.starts_with(place)).max_by_key(|(place, _)| place.components().count());
        mount.is_some_and(|(_, kind)| ["ntfs", "ntfs3", "fuseblk"].contains(kind))
    };
    let found: Vec<String> = libraries.iter().filter(|library| on_ntfs(library)).map(|library| library.display().to_string()).collect();
    Check { name: "check_ntfs", problem: "check_ntfs_problem", ok: found.is_empty(), found: found.join(", "), fix: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_best_build_is_the_newest_ge_proton() {
        let names = ["GE-Proton9-27", "proton-cachyos-11.0-20260101", "GE-Proton10-3", "GE-Proton10-25", "proton_9"];
        assert_eq!(best_build(names.into_iter()), Some("GE-Proton10-25"));
        assert_eq!(best_build(["proton_9", "proton-cachyos-10.0-1"].into_iter()), Some("proton-cachyos-10.0-1"));
        assert_eq!(best_build(["proton_9"].into_iter()), None);
    }

    fn put(root: &Path, files: &[(&str, &str)]) {
        for (path, text) in files {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
    }

    fn check<'a>(system: &'a System, name: &str) -> &'a Check {
        system.checks.iter().find(|check| check.name == name).unwrap()
    }

    #[test]
    fn a_bare_hybrid_laptop_gets_every_fix() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        put(
            root,
            &[
                ("etc/os-release", "ID=ubuntu\nID_LIKE=debian\n"),
                ("sys/class/drm/card0/device/vendor", "0x10de\n"),
                ("sys/class/drm/card1/device/vendor", "0x8086\n"),
                ("sys/class/drm/card1/device/boot_vga", "1\n"),
                ("sys/class/drm/card1-eDP-1/status", "connected"),
                ("sys/module/nvidia/version", "580.95.05\n"),
                ("usr/share/vulkan/icd.d/lvp_icd.json", ""),
                ("proc/sys/kernel/osrelease", "6.8.0-40-generic\n"),
                ("proc/sys/vm/max_map_count", "65530\n"),
                ("proc/mounts", "/dev/a / ext4 rw 0 0\n/dev/b /mnt/my\\040games fuseblk rw 0 0\n"),
            ],
        );
        let system = System::look(root, |_| false, None, &["/mnt/my games/SteamLibrary".into(), "/home/me".into()]);
        assert!(system.checks.iter().all(|check| !check.ok), "{:?}", system.checks);
        assert_eq!(check(&system, "check_vulkan").found, "NVIDIA, Intel");
        // The driver for NVIDIA has no single name on Ubuntu.
        assert_eq!(check(&system, "check_vulkan").fix, None);
        let fix = check(&system, "check_vulkan_32").fix.clone().unwrap();
        assert!(fix.ends_with("sudo apt install libnvidia-gl-580:i386 mesa-vulkan-drivers:i386 libvulkan1:i386"), "{fix}");
        assert_eq!(check(&system, "check_ntsync").problem, "check_ntsync_old_kernel");
        assert_eq!(check(&system, "check_ntsync").fix, None);
        assert_eq!(check(&system, "check_ntfs").found, "/mnt/my games/SteamLibrary");

        assert_eq!(system.recommended().len(), 3);
        assert_eq!(system.fit("gamescope -f --"), Fit::NotInstalled);
        assert_eq!(system.install_wrapper("gamescope -f --").unwrap(), "sudo apt install gamescope");
        assert_eq!(system.fit("ENABLE_LAYER_MESA_ANTI_LAG=1"), Fit::OtherGpu);
        assert_eq!(system.fit("PROTON_DLSS_UPGRADE=1"), Fit::Works);
        assert_eq!(system.fit("-dx11"), Fit::Works);
    }

    #[test]
    fn a_ready_desktop_passes_and_needs_no_options() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        put(
            root,
            &[
                ("etc/os-release", "ID=cachyos\nID_LIKE=arch\n"),
                ("sys/class/drm/card0/device/vendor", "0x1002\n"),
                ("sys/class/drm/card0/device/boot_vga", "1\n"),
                ("sys/class/drm/card0/device/mem_info_vram_total", "17163091968\n"),
                // The small card inside the processor.
                ("sys/class/drm/card1/device/vendor", "0x1002\n"),
                ("sys/class/drm/card1/device/mem_info_vram_total", "536870912\n"),
                ("dev/dri/renderD128", ""),
                ("dev/ntsync", ""),
                ("usr/share/vulkan/icd.d/radeon_icd.json", ""),
                ("usr/share/vulkan/icd.d/lvp_icd.json", ""),
                ("usr/lib32/libvulkan.so.1", ""),
                ("usr/lib32/libvulkan_radeon.so", ""),
                ("usr/lib/udev/rules.d/70-steam-input.rules", ""),
                ("proc/sys/kernel/osrelease", "7.3.9-1-cachyos\n"),
                ("proc/sys/vm/max_map_count", "1048576\n"),
                ("proc/mounts", "/dev/a / btrfs rw 0 0\n"),
            ],
        );
        let system = System::look(root, |program| program == "mangohud", None, &["/home/me".into()]);
        assert!(system.checks.iter().all(|check| check.ok), "{:?}", system.checks);
        assert!(system.recommended().is_empty());
        assert_eq!(system.fit("mangohud"), Fit::Works);
        assert_eq!(system.fit("PROTON_DLSS_UPGRADE=1"), Fit::OtherGpu);
        assert_eq!(system.install_wrapper("gamemoderun").unwrap(), "sudo pacman -S --needed gamemode");

        let forced = System::look(root, |_| false, Some("VK_DRIVER_FILES"), &[]);
        assert_eq!(check(&forced, "check_software").fix.as_deref(), Some("unset VK_DRIVER_FILES"));
        // Without any information nothing is hidden.
        assert_eq!(System::default().fit("PROTON_DLSS_UPGRADE=1"), Fit::Works);
    }

    #[test]
    fn names_the_graphics_cards() {
        let summary = "Devices:\n========\nGPU0:\n\tdeviceType         = PHYSICAL_DEVICE_TYPE_DISCRETE_GPU\n\tdeviceName         = AMD Radeon RX 6800 (RADV NAVI21)\n\
            \tdriverName         = radv\n\tdriverInfo         = Mesa 25.3.1\nGPU1:\n\tdeviceType         = PHYSICAL_DEVICE_TYPE_CPU\n\tdeviceName         = llvmpipe\n";
        assert_eq!(vulkan_cards(summary), ["AMD Radeon RX 6800 (RADV NAVI21), radv Mesa 25.3.1"]);
        assert!(vulkan_cards("nothing").is_empty());
        let pci = "01:00.0 \"3D controller\" \"NVIDIA Corporation\" \"GM107 [GeForce 940MX]\" -ra2 -p00 \"HP\" \"Device 81ec\"\nbroken";
        assert_eq!(pci_cards(pci, "580.1"), ["NVIDIA Corporation GM107 [GeForce 940MX], NVIDIA 580.1"]);
        assert_eq!(pci_cards(pci, ""), ["NVIDIA Corporation GM107 [GeForce 940MX]"]);
    }

    #[test]
    fn every_option_named_here_is_in_the_catalog() {
        let catalog: Vec<&str> = crate::options::CATALOG.iter().flat_map(|(_, entries)| entries.iter().map(|(_, option)| *option)).collect();
        for (option, _) in ONLY_FOR {
            assert!(catalog.contains(&option), "{option}");
        }
        // The overlay page has its own controls for the other three.
        for (program, _) in WRAPPERS.into_iter().filter(|(program, _)| !["mangohud", "gamescope", "scopebuddy"].contains(program)) {
            assert!(catalog.iter().any(|option| option.split(' ').next() == Some(program)), "{program}");
        }
    }
}
