//! Provider rules taken from the reference application: which archive is a
//! tool release, what that release is called, and the folder it installs to.
//!
//! The code is pure: no network, no file system, no clock. That keeps it
//! testable and small enough for Kani proofs (see the `proofs` module).

/// The machine an archive is built for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Arch {
    X86_64,
    Aarch64,
}

pub const fn host_arch() -> Arch {
    if cfg!(target_arch = "aarch64") { Arch::Aarch64 } else { Arch::X86_64 }
}

/// One archive of a release, for one machine.
pub struct VariantSpec {
    /// Folder suffix of a non-default variant; empty for the default one.
    pub name: &'static str,
    /// Archive name with `$title`, `$release_name`, `$release_version` and
    /// `$tag_name` placeholders.
    pub format: &'static str,
    /// Older spellings of the same archive.
    pub alternate: &'static [&'static str],
    /// The archive installed when the user picks nothing.
    pub default: bool,
    pub arch: Arch,
}

/// What a tool is for. A launcher keeps each kind in its own folder.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    Proton,
    Wine,
    Dxvk,
    Vkd3d,
}

impl Category {
    pub const ALL: [Self; 4] = [Self::Proton, Self::Wine, Self::Dxvk, Self::Vkd3d];

    pub fn name(self) -> &'static str {
        match self {
            Self::Proton => "Proton",
            Self::Wine => "Wine",
            Self::Dxvk => "DXVK",
            Self::Vkd3d => "VKD3D",
        }
    }
}

/// Where the release list comes from.
#[derive(Clone, Copy)]
pub enum Api {
    GitHub(&'static str),
    Forgejo(&'static str),
    GitLab(&'static str),
    /// Runs of a GitHub Actions workflow; the first variant names the artifact,
    /// where `$sha` is the commit.
    Actions(&'static str),
}

impl Api {
    pub fn endpoint(self) -> &'static str {
        match self {
            Self::GitHub(url) | Self::Forgejo(url) | Self::GitLab(url) | Self::Actions(url) => url,
        }
    }
}

/// One compatibility tool source.
pub struct Provider {
    pub id: &'static str,
    pub title: &'static str,
    pub category: Category,
    pub description: &'static str,
    pub api: Api,
    pub variants: &'static [VariantSpec],
    /// Install folder, with the same placeholders as `VariantSpec::format`.
    pub layout: &'static str,
    /// When not empty, every text must appear in the tag for the release to qualify.
    pub filters: &'static [&'static str],
    /// A tag that holds any of these texts does not qualify.
    pub exclusions: &'static [&'static str],
    /// Every release holds one archive only.
    pub single_archive: bool,
    /// The project marks work in progress as prereleases that look like releases.
    pub previews: bool,
    /// The project page on the web.
    pub repository: &'static str,
    /// Hidden until the user turns on niche tools, as in the reference app.
    pub niche: bool,
    /// Hidden until the user turns on legacy tools, as in the reference app.
    pub legacy: bool,
    /// A short label shown beside the title (for example `Recommended`).
    pub tag: Option<&'static str>,
}

impl PartialEq for Provider {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for Provider {}

impl std::fmt::Debug for Provider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.title)
    }
}

/// An archive file offered by a release.
#[derive(Clone, Debug, PartialEq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

/// A release that can be installed.
#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub provider: &'static Provider,
    /// Release name: the tag, or the version a preview release states in its notes.
    pub name: String,
    /// Folder under `compatibilitytools.d`.
    pub folder: String,
    pub url: String,
    pub size: u64,
}

const fn variant(
    name: &'static str,
    format: &'static str,
    default: bool,
    arch: Arch,
) -> VariantSpec {
    VariantSpec { name, format, alternate: &[], default, arch }
}

static GE_VARIANTS: [VariantSpec; 2] = [
    VariantSpec {
        name: "x86_64",
        format: "$release_name-x86_64",
        alternate: &["$release_name"],
        default: true,
        arch: Arch::X86_64,
    },
    VariantSpec {
        name: "aarch64",
        format: "$release_name-aarch64",
        alternate: &[],
        default: false,
        arch: Arch::Aarch64,
    },
];

static CACHY_VARIANTS: [VariantSpec; 3] = [
    variant("x86_64", "proton-$release_name-x86_64", true, Arch::X86_64),
    variant("x86_64_v3", "proton-$release_name-x86_64_v3", false, Arch::X86_64),
    variant("arm64", "proton-$release_name-arm64", false, Arch::Aarch64),
];

static WINELAND_VARIANTS: [VariantSpec; 3] = [
    variant("x86_64", "proton-$tag_name-x86_64", true, Arch::X86_64),
    variant("x86_64_v3", "proton-$tag_name-x86_64_v3", false, Arch::X86_64),
    VariantSpec {
        name: "x86_64_wow64",
        format: "proton-$tag_name-x86_64_wow64",
        alternate: &["proton-$tag_name-x86_64-wow64"],
        default: false,
        arch: Arch::X86_64,
    },
];

static DW_VARIANTS: [VariantSpec; 1] = [VariantSpec {
    name: "x86_64",
    format: "$tag_name-x86_64",
    alternate: &[],
    default: true,
    arch: Arch::X86_64,
}];

static ANIME_VARIANTS: [VariantSpec; 2] = [
    variant("x86_64", "$tag_name.tar.gz", true, Arch::X86_64),
    variant("arm64", "$tag_name-arm64.tar.gz", false, Arch::Aarch64),
];

static TAG_ARCHIVE: [VariantSpec; 1] = [VariantSpec {
    name: "default",
    format: "$tag_name.tar.gz",
    alternate: &[],
    default: true,
    arch: Arch::X86_64,
}];

/// Every provider, in the order of the reference application.
pub static PROVIDERS: [Provider; 27] = [
    Provider {
        id: "proton-ge",
        title: "Proton-GE",
        category: Category::Proton,
        description: "Community Proton build for Steam and umu with game-specific fixes and media playback patches.",
        api: Api::GitHub("https://api.github.com/repos/GloriousEggroll/proton-ge-custom/releases"),
        variants: &GE_VARIANTS,
        layout: "$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: false,
        previews: false,
        repository: "https://github.com/GloriousEggroll/proton-ge-custom",
        niche: false,
        legacy: false,
        tag: None,
    },
    Provider {
        id: "proton-cachyos",
        title: "Proton-CachyOS",
        category: Category::Proton,
        description: "CachyOS Proton build for Steam and umu with experimental features and performance patches.",
        api: Api::GitHub("https://api.github.com/repos/CachyOS/proton-cachyos/releases"),
        variants: &CACHY_VARIANTS,
        layout: "$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: false,
        previews: true,
        repository: "https://github.com/CachyOS/proton-cachyos",
        niche: false,
        legacy: false,
        tag: Some("Recommended"),
    },
    Provider {
        id: "dw-proton",
        title: "DW-Proton",
        category: Category::Proton,
        description: "Dawn Winery's custom Proton build with additional game fixes and compatibility patches.",
        api: Api::GitHub("https://api.github.com/repos/dawn-winery/dwproton-mirror/releases"),
        variants: &DW_VARIANTS,
        layout: "$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: true,
        previews: false,
        repository: "https://github.com/dawn-winery/dwproton-mirror",
        niche: false,
        legacy: false,
        tag: None,
    },
    Provider {
        id: "proton-cachyos-wineland",
        title: "Proton-Wineland",
        category: Category::Proton,
        description: "Proton build with native Wayland enabled by default and fixes for windowing, graphics, and game compatibility.",
        api: Api::GitHub("https://api.github.com/repos/nanomatters/proton-cachyos/releases"),
        variants: &WINELAND_VARIANTS,
        layout: "$release_name",
        filters: &[],
        exclusions: &["beta"],
        single_archive: false,
        previews: false,
        repository: "https://github.com/nanomatters/proton-cachyos",
        niche: false,
        legacy: false,
        tag: None,
    },
    Provider {
        id: "proton-em",
        title: "Proton-EM",
        category: Category::Proton,
        description: "Experimental Proton fork with FSR 4 upscaling, HDR support, and Wine Wayland improvements.",
        api: Api::GitHub("https://api.github.com/repos/BananaWorks07/Proton/releases"),
        variants: &[variant("default", "proton-$release_name", true, Arch::X86_64)],
        layout: "$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: true,
        previews: false,
        repository: "https://github.com/BananaWorks07/Proton",
        niche: false,
        legacy: false,
        tag: None,
    },
    Provider {
        id: "proton-tkg",
        title: "Proton-Tkg",
        category: Category::Proton,
        description: "Custom Proton build from the Wine-tkg build system with community patches for gaming.",
        api: Api::Actions("https://api.github.com/repos/Frogging-Family/wine-tkg-git/actions/workflows/proton-valvexbe-sniper.yml/runs"),
        variants: &[variant("default", "proton-tkg-build", true, Arch::X86_64)],
        layout: "$title-$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: true,
        previews: false,
        repository: "https://github.com/Frogging-Family/wine-tkg-git",
        niche: false,
        legacy: false,
        tag: None,
    },
    Provider {
        id: "luxtorpeda",
        title: "Luxtorpeda",
        category: Category::Proton,
        description: "Runs supported Steam games using native Linux game engines.",
        api: Api::Forgejo("https://codeberg.org/api/v1/repos/luxtorpeda/luxtorpeda/releases"),
        variants: &[variant("default", "luxtorpeda-$release_name", true, Arch::X86_64)],
        layout: "$title $release_name",
        filters: &[],
        exclusions: &[],
        single_archive: true,
        previews: false,
        repository: "https://codeberg.org/luxtorpeda/luxtorpeda",
        niche: false,
        legacy: false,
        tag: None,
    },
    Provider {
        id: "tinkergame",
        title: "TinkerGame",
        category: Category::Proton,
        description: "Wrapper with a settings window for each Steam game. Needs yad 7.2 or newer, xdotool, xprop, xrandr and unzip.",
        api: Api::GitHub("https://api.github.com/repos/360900/tinkergame/releases"),
        variants: &[variant("default", "tinkergame", true, Arch::X86_64)],
        layout: "$title-$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: false,
        previews: false,
        repository: "https://github.com/360900/tinkergame",
        niche: false,
        legacy: false,
        tag: None,
    },
    Provider {
        id: "steamtinkerlaunch",
        title: "SteamTinkerLaunch",
        category: Category::Proton,
        description: "The older form of TinkerGame, no longer updated. Needs yad 7.2 or newer, xdotool, xprop, xrandr and unzip.",
        api: Api::GitHub("https://api.github.com/repos/sonic2kk/steamtinkerlaunch/releases"),
        variants: &[variant("default", "steamtinkerlaunch", true, Arch::X86_64)],
        layout: "$title-$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: false,
        previews: false,
        repository: "https://github.com/sonic2kk/steamtinkerlaunch",
        niche: false,
        legacy: true,
        tag: None,
    },
    Provider {
        id: "proton-ge-rtsp",
        title: "Proton-RTSP",
        category: Category::Proton,
        description: "Custom Proton build based on Proton Experimental with additional patches for VRChat RTSP and media playback.",
        api: Api::GitHub("https://api.github.com/repos/SpookySkeletons/proton-rtsp/releases"),
        variants: &TAG_ARCHIVE,
        layout: "$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: false,
        previews: false,
        repository: "https://github.com/SpookySkeletons/proton-rtsp",
        niche: false,
        legacy: false,
        tag: None,
    },
    Provider {
        id: "rosemary",
        title: "Rosemary",
        category: Category::Proton,
        description: "Steam compatibility tool for running macOS games on Linux.",
        api: Api::GitHub("https://api.github.com/repos/microlift/rosemary/releases"),
        variants: &[VariantSpec {
            name: "x86_64",
            format: "rosemary-steam-tool-$release_version-x86_64.tar.zst",
            alternate: &["rosemary-steam-tool-$release_version-x86_64.tar.gz"],
            default: true,
            arch: Arch::X86_64,
        }],
        layout: "$title $release_name",
        filters: &[],
        exclusions: &[],
        single_archive: false,
        previews: false,
        repository: "https://github.com/microlift/rosemary",
        niche: true,
        legacy: false,
        tag: None,
    },
    Provider {
        id: "we-proton",
        title: "WE-Proton",
        category: Category::Proton,
        description: "Custom Proton build with download, windowing, and black screen fixes for Tencent WeGame.",
        api: Api::GitHub("https://api.github.com/repos/SHORiN-KiWATA/we-proton/releases"),
        variants: &[variant("default", "$tag_name.tar.xz", true, Arch::X86_64)],
        layout: "$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: true,
        previews: false,
        repository: "https://github.com/SHORiN-KiWATA/we-proton",
        niche: true,
        legacy: false,
        tag: None,
    },
    Provider {
        id: "proton-anime",
        title: "Proton-Anime",
        category: Category::Proton,
        description: "GE-Proton fork with fixes for anime gacha games and their launchers.",
        api: Api::GitHub("https://api.github.com/repos/MrLGamer/proton-anime/releases"),
        variants: &ANIME_VARIANTS,
        layout: "$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: false,
        previews: false,
        repository: "https://github.com/MrLGamer/proton-anime",
        niche: true,
        legacy: false,
        tag: None,
    },
    Provider {
        id: "proton-hevc",
        title: "Proton-HEVC",
        category: Category::Proton,
        description: "Experimental Proton build with hardware HEVC decoding in Direct3D 11 for cloud gaming clients.",
        api: Api::GitHub("https://api.github.com/repos/changeforan/zzz-cloud-hevc/releases"),
        variants: &TAG_ARCHIVE,
        layout: "$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: false,
        previews: false,
        repository: "https://github.com/changeforan/zzz-cloud-hevc",
        niche: true,
        legacy: false,
        tag: None,
    },
    Provider {
        id: "boxtron",
        title: "Boxtron",
        category: Category::Proton,
        description: "Steam compatibility tool for running DOS games using DOSBox for Linux.",
        api: Api::GitHub("https://api.github.com/repos/dreamer/boxtron/releases"),
        variants: &[variant("default", "boxtron.tar.xz", true, Arch::X86_64)],
        layout: "$title $release_name",
        filters: &[],
        exclusions: &[],
        single_archive: false,
        previews: false,
        repository: "https://github.com/dreamer/boxtron",
        niche: false,
        legacy: true,
        tag: None,
    },
    Provider {
        id: "roberta",
        title: "Roberta",
        category: Category::Proton,
        description: "Steam compatibility tool for running adventure games using ScummVM for Linux.",
        api: Api::GitHub("https://api.github.com/repos/dreamer/roberta/releases"),
        variants: &[variant("default", "roberta.tar.xz", true, Arch::X86_64)],
        layout: "$title $release_name",
        filters: &[],
        exclusions: &[],
        single_archive: false,
        previews: false,
        repository: "https://github.com/dreamer/roberta",
        niche: false,
        legacy: true,
        tag: None,
    },
    Provider {
        id: "wine-vanilla",
        title: "Wine-Vanilla",
        category: Category::Wine,
        description: "Wine build compiled from the official WineHQ sources.",
        api: Api::GitHub("https://api.github.com/repos/Kron4ek/Wine-Builds/releases"),
        variants: &[variant("default", "wine-$tag_name-amd64", true, Arch::X86_64)],
        layout: "wine-$release_name-amd64",
        filters: &[],
        exclusions: &["proton", ".0."],
        single_archive: false,
        previews: false,
        repository: "https://github.com/Kron4ek/Wine-Builds",
        niche: false,
        legacy: false,
        tag: None,
    },
    Provider {
        id: "wine-staging",
        title: "Wine-Staging",
        category: Category::Wine,
        description: "Wine build with experimental patches from Wine Staging.",
        api: Api::GitHub("https://api.github.com/repos/Kron4ek/Wine-Builds/releases"),
        variants: &[variant("default", "wine-$tag_name-staging-amd64", true, Arch::X86_64)],
        layout: "wine-$release_name-staging-amd64",
        filters: &[],
        exclusions: &["proton", ".0."],
        single_archive: false,
        previews: false,
        repository: "https://github.com/Kron4ek/Wine-Builds",
        niche: false,
        legacy: false,
        tag: None,
    },
    Provider {
        id: "wine-proton",
        title: "Wine-Proton",
        category: Category::Wine,
        description: "Standalone Wine build with Valve's Proton patches for game compatibility.",
        api: Api::GitHub("https://api.github.com/repos/Kron4ek/Wine-Builds/releases"),
        variants: &[variant("default", "wine-$tag_name-amd64", true, Arch::X86_64)],
        layout: "wine-$release_name-amd64",
        filters: &["proton"],
        exclusions: &[],
        single_archive: false,
        previews: false,
        repository: "https://github.com/Kron4ek/Wine-Builds",
        niche: false,
        legacy: false,
        tag: None,
    },
    Provider {
        id: "wine-staging-tkg",
        title: "Wine-Staging-Tkg",
        category: Category::Wine,
        description: "Wine build with Wine Staging and additional gaming patches.",
        api: Api::GitHub("https://api.github.com/repos/Kron4ek/Wine-Builds/releases"),
        variants: &[variant("default", "wine-$tag_name-staging-tkg-amd64", true, Arch::X86_64)],
        layout: "wine-$release_name-staging-tkg-amd64",
        filters: &[],
        exclusions: &["proton", ".0."],
        single_archive: false,
        previews: false,
        repository: "https://github.com/Kron4ek/Wine-Builds",
        niche: false,
        legacy: false,
        tag: None,
    },
    Provider {
        id: "dxvk-doitsujin",
        title: "DXVK",
        category: Category::Dxvk,
        description: "Translates Direct3D 8, 9, 10 and 11 to Vulkan.",
        api: Api::GitHub("https://api.github.com/repos/doitsujin/dxvk/releases"),
        variants: &[variant("default", "dxvk-$release_version", true, Arch::X86_64)],
        layout: "dxvk-$release_version",
        filters: &[],
        exclusions: &[],
        single_archive: false,
        previews: false,
        repository: "https://github.com/doitsujin/dxvk",
        niche: false,
        legacy: false,
        tag: None,
    },
    Provider {
        id: "dxvk-sarek",
        title: "DXVK-Sarek",
        category: Category::Dxvk,
        description: "DXVK build for older GPUs with Vulkan 1.1 or 1.2.",
        api: Api::GitHub("https://api.github.com/repos/pythonlover02/DXVK-Sarek/releases"),
        variants: &[variant("default", "dxvk-sarek-$release_version", true, Arch::X86_64)],
        layout: "sarek-$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: false,
        previews: false,
        repository: "https://github.com/pythonlover02/DXVK-Sarek",
        niche: false,
        legacy: false,
        tag: None,
    },
    Provider {
        id: "dxvk-gplasync-ph42on",
        title: "DXVK GPL+Async",
        category: Category::Dxvk,
        description: "DXVK build with asynchronous shader compilation.",
        api: Api::GitLab("https://gitlab.com/api/v4/projects/Ph42oN%2Fdxvk-gplasync/releases"),
        variants: &[variant("default", "dxvk-gplasync-$release_name.tar.gz", true, Arch::X86_64)],
        layout: "dxvk-gplasync-$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: false,
        previews: false,
        repository: "https://gitlab.com/Ph42oN/dxvk-gplasync",
        niche: false,
        legacy: false,
        tag: None,
    },
    Provider {
        id: "dxvk-nightly",
        title: "DXVK Nightly",
        category: Category::Dxvk,
        description: "Newest development build of DXVK, not a tested release.",
        api: Api::Actions("https://api.github.com/repos/doitsujin/dxvk/actions/workflows/artifacts.yml/runs"),
        variants: &[variant("default", "dxvk-master-$sha", true, Arch::X86_64)],
        layout: "dxvk-nightly-$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: true,
        previews: false,
        repository: "https://github.com/doitsujin/dxvk",
        niche: false,
        legacy: false,
        tag: None,
    },
    Provider {
        id: "vkd3d-proton",
        title: "VKD3D-Proton",
        category: Category::Vkd3d,
        description: "Translates Direct3D 12 to Vulkan.",
        api: Api::GitHub("https://api.github.com/repos/HansKristian-Work/vkd3d-proton/releases"),
        variants: &[variant("default", "vkd3d-proton-$release_version", true, Arch::X86_64)],
        layout: "vkd3d-proton-$release_version",
        filters: &[],
        exclusions: &[],
        single_archive: true,
        previews: false,
        repository: "https://github.com/HansKristian-Work/vkd3d-proton",
        niche: false,
        legacy: false,
        tag: None,
    },
    Provider {
        id: "vkd3d-lutris",
        title: "VKD3D-Lutris",
        category: Category::Vkd3d,
        description: "Lutris build of VKD3D-Proton for Direct3D 12 games.",
        api: Api::GitHub("https://api.github.com/repos/lutris/vkd3d/releases"),
        variants: &[variant("default", "vkd3d-$release_version", true, Arch::X86_64)],
        layout: "$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: true,
        previews: false,
        repository: "https://github.com/lutris/vkd3d",
        niche: false,
        legacy: true,
        tag: None,
    },
    Provider {
        id: "vkd3d-proton-nightly",
        title: "VKD3D-Proton Nightly",
        category: Category::Vkd3d,
        description: "Newest development build of VKD3D-Proton, not a tested release.",
        api: Api::Actions("https://api.github.com/repos/HansKristian-Work/vkd3d-proton/actions/workflows/artifacts.yml/runs"),
        variants: &[variant("default", "vkd3d-proton-master-$sha", true, Arch::X86_64)],
        layout: "vkd3d-proton-nightly-$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: true,
        previews: false,
        repository: "https://github.com/HansKristian-Work/vkd3d-proton",
        niche: false,
        legacy: false,
        tag: None,
    },
];

pub fn provider(id: &str) -> Option<&'static Provider> {
    PROVIDERS.iter().find(|provider| provider.id == id)
}

impl Provider {
    /// True when the user hid this source with the niche or legacy option.
    pub fn hidden(&self, show_niche: bool, show_legacy: bool) -> bool {
        (self.niche && !show_niche) || (self.legacy && !show_legacy)
    }
}

/// The archive extensions the reference application accepts.
const EXTENSIONS: [&str; 10] = [
    ".tar.gz", ".tgz", ".tar.xz", ".tar.bz2", ".tbz2", ".tar.zst", ".tzst", ".zip", ".7z", ".rar",
];

pub fn archive_extension(name: &str) -> Option<&'static str> {
    let name = name.as_bytes();
    EXTENSIONS.iter().copied().find(|extension| {
        name.len() >= extension.len() && name[name.len() - extension.len()..].eq_ignore_ascii_case(extension.as_bytes())
    })
}

pub fn is_archive(name: &str) -> bool {
    archive_extension(name).is_some()
}

pub fn strip_archive_extension(name: &str) -> &str {
    match archive_extension(name) {
        Some(extension) => &name[..name.len() - extension.len()],
        None => name,
    }
}

/// Fills the placeholders of a provider string. Only these four exist.
pub fn render(template: &str, title: &str, release_name: &str, tag: Option<&str>) -> String {
    let version = release_name.strip_prefix('v').unwrap_or(release_name);
    let mut text = template
        .replace("$title", title)
        .replace("$release_version", version)
        .replace("$release_name", release_name);
    if let Some(tag) = tag {
        text = text.replace("$tag_name", tag);
    }
    text
}

/// A release qualifies when its tag holds every filter, or no exclusion.
pub fn eligible(provider: &Provider, tag: &str) -> bool {
    if !provider.filters.is_empty() {
        return provider.filters.iter().all(|filter| tag.contains(filter));
    }
    !provider.exclusions.iter().any(|exclusion| tag.contains(exclusion))
}

const PREVIEW_MARKER: &str = "Version: ";

/// CachyOS states the real version in the release notes; its tag does not hold it.
pub fn preview_version(provider: &Provider, body: &str) -> Option<String> {
    if !provider.previews {
        return None;
    }
    body.lines()
        .filter_map(|line| line.trim_end_matches('\r').trim().strip_prefix(PREVIEW_MARKER))
        .map(str::trim)
        .find(|value| is_version(value))
        .map(str::to_owned)
}

fn is_version(value: &str) -> bool {
    value.starts_with("cachyos-")
        && value.contains("-base-")
        && value.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
}

pub fn release_name(provider: &Provider, tag: &str, body: &str, preview: bool) -> Option<String> {
    match preview && provider.previews {
        true => preview_version(provider, body),
        false => Some(tag.to_owned()),
    }
}

/// The variant installed when the user picks nothing: the default one for this
/// kind of machine, or the only one it can run.
pub fn select_variant(provider: &Provider, arch: Arch) -> Option<&'static VariantSpec> {
    let for_machine = || provider.variants.iter().filter(move |variant| variant.arch == arch);
    for_machine()
        .clone()
        .find(|variant| variant.default)
        .or_else(|| for_machine().next())
}

fn find_asset<'a>(
    provider: &Provider,
    spec: &VariantSpec,
    name: &str,
    tag: &str,
    assets: &'a [Asset],
) -> Option<&'a Asset> {
    std::iter::once(spec.format)
        .chain(spec.alternate.iter().copied())
        .find_map(|format| {
            let expected = render(format, provider.title, name, Some(tag));
            assets
                .iter()
                .find(|asset| asset.name == expected || strip_archive_extension(&asset.name) == expected)
        })
}

/// Turns one release into a tool, or rejects it the way the reference does.
pub fn compose(provider: &'static Provider, tag: &str, body: &str, preview: bool, assets: &[Asset]) -> Option<Tool> {
    compose_for(host_arch(), provider, tag, body, preview, assets)
}

fn compose_for(
    arch: Arch,
    provider: &'static Provider,
    tag: &str,
    body: &str,
    preview: bool,
    assets: &[Asset],
) -> Option<Tool> {
    if assets.is_empty() || !eligible(provider, tag) {
        return None;
    }
    let name = release_name(provider, tag, body, preview)?;
    let spec = select_variant(provider, arch)?;
    let asset = find_asset(provider, spec, &name, tag, assets).or_else(|| {
        // Some projects publish one archive that holds every variant.
        (provider.single_archive && assets.len() == 1).then(|| &assets[0])
    })?;
    Some(Tool {
        provider,
        folder: install_folder(provider, &name),
        name,
        url: asset.url.clone(),
        size: asset.size,
    })
}

/// The folder a release installs to.
pub fn install_folder(provider: &Provider, release_name: &str) -> String {
    render(provider.layout, provider.title, release_name, None)
}

/// True for a name that can only ever name one child of `compatibilitytools.d`.
pub fn is_component(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', '\0'])
}

/// Compares installed folders with a version, ignoring an architecture tag.
pub fn same_version(folder: &str, name: &str) -> bool {
    fn strip(value: &str) -> &str {
        ["-x86_64_v3", "-x86_64", "-aarch64", "-arm64"]
            .iter()
            .find_map(|suffix| value.strip_suffix(suffix))
            .unwrap_or(value)
    }
    folder == name || strip(folder) == strip(name)
}

/// The date in a name such as `reports_sep1_2026.tar.gz`, as year, month (from 0) and day.
pub fn report_date(name: &str) -> Option<(u32, usize, u32)> {
    month_day_year(name.strip_prefix("reports_")?.strip_suffix(".tar.gz")?)
}

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

// It searches bytes, as Kani cannot check a search for a `char` in a useful time.
fn month_day_year(text: &str) -> Option<(u32, usize, u32)> {
    let end = text.bytes().position(|byte| byte == b'_')?;
    let (day, year) = (&text[..end], &text[end + 1..]);
    let digits = day.bytes().position(|byte| byte.is_ascii_digit())?;
    let month = MONTHS.iter().position(|month| day[..digits] == **month)?;
    Some((year.parse().ok()?, month, day[digits..].parse().ok()?))
}

/// The quoted texts of a line in one of Steam's files, still escaped.
pub fn quoted(line: &str) -> Vec<&str> {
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

/// Makes a text safe to put between quotes in one of Steam's files.
pub fn escape_vdf(value: &str) -> String {
    escaped(value).collect()
}

/// Reverses [`escape_vdf`].
pub fn unescape_vdf(value: &str) -> String {
    unescaped(value.chars()).collect()
}

// These two make no `String` and have no inner loop, as Kani cannot check those in a useful time.
fn escaped(value: &str) -> impl Iterator<Item = char> {
    let mut chars = value.chars();
    let mut held = None;
    std::iter::from_fn(move || {
        if held.is_some() {
            return held.take();
        }
        let c = chars.next()?;
        if matches!(c, '"' | '\\') {
            held = Some(c);
            return Some('\\');
        }
        Some(c)
    })
}

fn unescaped(chars: impl Iterator<Item = char>) -> impl Iterator<Item = char> {
    let mut chars = chars.peekable();
    std::iter::from_fn(move || match chars.next()? {
        '\\' => Some(chars.next_if(|c| matches!(c, '"' | '\\')).unwrap_or('\\')),
        c => Some(c),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assets(names: &[&str]) -> Vec<Asset> {
        names
            .iter()
            .map(|name| Asset { name: (*name).into(), url: format!("url/{name}"), size: 7 })
            .collect()
    }

    fn ge() -> &'static Provider {
        provider("proton-ge").unwrap()
    }

    #[test]
    fn ge_installs_the_baseline_archive_under_the_release_name() {
        let tool = compose(
            ge(),
            "GE-Proton11-14",
            "",
            false,
            &assets(&[
                "GE-Proton11-14-x86_64.tar.gz",
                "GE-Proton11-14-aarch64.tar.gz",
                "checksums.txt",
            ]),
        )
        .unwrap();
        assert_eq!(tool.name, "GE-Proton11-14");
        assert_eq!(tool.folder, "GE-Proton11-14");
        if cfg!(target_arch = "aarch64") {
            assert_eq!(tool.url, "url/GE-Proton11-14-aarch64.tar.gz");
        } else {
            assert_eq!(tool.url, "url/GE-Proton11-14-x86_64.tar.gz");
            assert_eq!(tool.size, 7);
        }
    }

    #[test]
    fn a_release_without_an_archive_for_this_machine_is_not_listed() {
        let only_arm = assets(&["GE-Proton11-14-aarch64.tar.gz"]);
        assert_eq!(compose(ge(), "GE-Proton11-14", "", false, &only_arm).is_some(), cfg!(target_arch = "aarch64"));
        assert!(compose(ge(), "GE-Proton11-14", "", false, &[]).is_none());
    }

    #[test]
    fn cachyos_previews_take_their_version_from_the_notes() {
        let cachy = provider("proton-cachyos").unwrap();
        let body = "Some notes\nVersion: cachyos-11.0-20261205-base-16-g7c7eb35b\r\nMore notes";
        let tool = compose_for(
            Arch::X86_64,
            cachy,
            "cachyos-11.0-20261205-base-16-g7c7eb35b",
            body,
            true,
            &assets(&["proton-cachyos-11.0-20261205-base-16-g7c7eb35b-x86_64.tar.xz"]),
        )
        .unwrap();
        assert_eq!(tool.name, "cachyos-11.0-20261205-base-16-g7c7eb35b");
        assert_eq!(tool.folder, "cachyos-11.0-20261205-base-16-g7c7eb35b");
    }

    #[test]
    fn a_stable_cachyos_release_needs_no_notes() {
        let cachy = provider("proton-cachyos").unwrap();
        let names = [
            "proton-cachyos-11.0-20261204-slr-x86_64.tar.xz",
            "proton-cachyos-11.0-20261204-slr-x86_64_v3.tar.xz",
            "proton-cachyos-11.0-20261204-slr-arm64.tar.xz",
        ];
        let tool = compose(cachy, "cachyos-11.0-20261204-slr", "", false, &assets(&names)).unwrap();
        let expected = if cfg!(target_arch = "aarch64") { 2 } else { 0 };
        assert_eq!(tool.url, format!("url/{}", names[expected]));
    }

    #[test]
    fn a_tag_archive_project_matches_its_tag() {
        let rtsp = provider("proton-ge-rtsp").unwrap();
        let tool = compose_for(
            Arch::X86_64,
            rtsp,
            "GE-Proton10-1",
            "",
            false,
            &assets(&["GE-Proton10-1.tar.gz"]),
        )
        .unwrap();
        assert_eq!(tool.name, "GE-Proton10-1");
        assert_eq!(tool.folder, "GE-Proton10-1");
        assert_eq!(tool.url, "url/GE-Proton10-1.tar.gz");
    }

    #[test]
    fn one_archive_projects_accept_the_only_file() {
        let em = provider("proton-em").unwrap();
        let tool = compose_for(Arch::X86_64, em, "11.0-1", "", false, &assets(&["proton-11.0-1.tar.gz", "proton-11.0-1.tar.gz.sha512"])).unwrap();
        assert_eq!(tool.folder, "11.0-1");
        assert_eq!(tool.url, "url/proton-11.0-1.tar.gz");
    }

    #[test]
    fn titles_with_their_own_folder_keep_the_space() {
        let luxtorpeda = provider("luxtorpeda").unwrap();
        let tool = compose_for(
            Arch::X86_64,
            luxtorpeda,
            "v0.3.1",
            "",
            false,
            &assets(&["luxtorpeda-v0.3.1.tar.gz"]),
        )
        .unwrap();
        assert_eq!(tool.folder, "Luxtorpeda v0.3.1");
        assert!(is_component(&tool.folder));
    }

    #[test]
    fn exclusions_and_single_archive_flags_follow_the_reference() {
        let wineland = provider("proton-cachyos-wineland").unwrap();
        assert!(!eligible(wineland, "proton-11.0-beta-1"));
        assert!(eligible(wineland, "proton-11.0-1"));
        let hevc = provider("proton-hevc").unwrap();
        assert!(compose_for(Arch::X86_64, hevc, "1.0", "", false, &assets(&["1.0.tar.gz"])).is_some());
        assert!(compose_for(Arch::X86_64, hevc, "1.0", "", false, &assets(&["other.tar.gz"])).is_none());
    }

    #[test]
    fn templates_and_extensions() {
        assert_eq!(render("$title $release_name", "Boxtron", "v1", None), "Boxtron v1");
        assert_eq!(render("$release_version", "T", "v1.2", None), "1.2");
        assert_eq!(render("$tag_name-x86_64", "T", "11.0-1", Some("11.0-1")), "11.0-1-x86_64");
        assert_eq!(strip_archive_extension("a.TAR.GZ"), "a");
        assert_eq!(strip_archive_extension("a.txt"), "a.txt");
        // A name that ends in the letters of an extension is not a cut on a char boundary.
        assert_eq!(strip_archive_extension("é.zip"), "é");
    }

    #[test]
    fn metadata_and_visibility_follow_the_reference() {
        let cachy = provider("proton-cachyos").unwrap();
        assert_eq!(cachy.tag, Some("Recommended"));
        assert!(cachy.repository.starts_with("https://github.com/"));
        assert!(!cachy.hidden(false, false));
        let hevc = provider("proton-hevc").unwrap();
        assert!(hevc.niche);
        assert!(hevc.hidden(false, true));
        assert!(!hevc.hidden(true, false));
        let boxtron = provider("boxtron").unwrap();
        assert!(boxtron.legacy);
        assert!(boxtron.hidden(true, false));
        assert!(!boxtron.hidden(false, true));
    }

    #[test]
    fn rosemary_uses_the_steam_tool_archive_and_folder() {
        let rosemary = provider("rosemary").unwrap();
        let tool = compose_for(
            Arch::X86_64,
            rosemary,
            "v1.2.3",
            "",
            false,
            &assets(&["rosemary-steam-tool-1.2.3-x86_64.tar.zst"]),
        )
        .unwrap();
        assert_eq!(tool.folder, "Rosemary v1.2.3");
    }

    #[test]
    fn archives_sort_by_the_date_in_their_name() {
        let mut last = None;
        for year in 2015..2100 {
            for (month, text) in MONTHS.iter().enumerate() {
                for day in 1..=31 {
                    let date = report_date(&format!("reports_{text}{day}_{year}.tar.gz"));
                    assert_eq!(date, Some((year, month, day)));
                    assert!(date > last);
                    last = date;
                }
            }
        }
        for wrong in ["README.md", "reports_x_y.tar.gz", "reports_é1_2026.tar.gz", "reports_sep1é_2026.tar.gz", "reports_1_2026.tar.gz", "reports_sep_.tar.gz", "reports_jane1_2026.tar.gz", "reports_jann1_2026.tar.gz"] {
            assert_eq!(report_date(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn version_matching_ignores_the_architecture_tag() {
        assert!(same_version("GE-Proton11-14", "GE-Proton11-14"));
        assert!(same_version("GE-Proton11-14-x86_64", "GE-Proton11-14"));
        assert!(same_version("proton-cachyos-11-x86_64_v3", "proton-cachyos-11"));
        assert!(!same_version("GE-Proton11-14", "GE-Proton11-15"));
        assert!(!is_component("../steamapps"));
        assert!(!is_component("a/b"));
        assert!(is_component("Proton Experimental"));
    }

    #[test]
    fn wine_dxvk_and_vkd3d_releases_get_their_folders() {
        if host_arch() != Arch::X86_64 {
            return;
        }
        let folder = |id: &str, tag: &str, files: &[&str]| {
            compose(provider(id).unwrap(), tag, "", false, &assets(files)).map(|tool| tool.folder)
        };
        let wine = ["wine-11.23-amd64-wow64.tar.xz", "wine-11.23-amd64.tar.xz", "wine-11.23-staging-amd64.tar.xz"];
        assert_eq!(folder("wine-vanilla", "11.23", &wine).as_deref(), Some("wine-11.23-amd64"));
        assert_eq!(folder("wine-staging", "11.23", &wine).as_deref(), Some("wine-11.23-staging-amd64"));
        assert_eq!(folder("wine-proton", "11.23", &wine), None);
        assert_eq!(folder("dxvk-doitsujin", "v3.2", &["dxvk-3.2.tar.gz"]).as_deref(), Some("dxvk-3.2"));
        assert_eq!(folder("vkd3d-proton", "v3.2", &["vkd3d-proton-3.2.tar.zst"]).as_deref(), Some("vkd3d-proton-3.2"));
        let gpl = ["dxvk-gplasync-v3.2-1.zip", "dxvk-gplasync-v3.2-1.tar.gz"];
        let tool = compose(provider("dxvk-gplasync-ph42on").unwrap(), "v3.2-1", "", false, &assets(&gpl)).unwrap();
        assert!(tool.url.ends_with(".tar.gz"));
    }

    /// For rules that build texts, which are too much for Kani's solver.
    fn every_text(longest: usize, characters: &[char]) -> Vec<String> {
        let mut texts = vec![String::new()];
        let mut at = 0;
        while texts[at].len() < longest {
            let longer: Vec<_> = characters.iter().map(|c| format!("{}{c}", texts[at])).collect();
            texts.extend(longer);
            at += 1;
        }
        texts
    }

    /// Launch options can never end their quotes early and change the rest of Steam's file.
    #[test]
    fn every_short_launch_option_survives_a_round_trip() {
        for value in every_text(7, &['"', '\\', ' ', 'n']) {
            let escaped = escape_vdf(&value);
            assert_eq!(unescape_vdf(&escaped), value);
            assert_eq!(quoted(&format!("\t\"LaunchOptions\"\t\t\"{escaped}\"")), ["LaunchOptions", &escaped]);
        }
    }

    #[test]
    fn every_short_release_name_gives_one_folder_or_is_refused() {
        let names = every_text(4, &['v', '1', ' ', '.', '/', '\\', '\0']);
        assert_eq!(names.len(), 1 + 7 + 49 + 343 + 2401);
        for provider in PROVIDERS.iter() {
            for name in &names {
                let folder = install_folder(provider, name);
                let path = std::path::Path::new("/tools").join(&folder);
                let inside = path.parent() == Some("/tools".as_ref()) && path.file_name() == Some(folder.as_ref());
                assert!(inside || !is_component(&folder), "{} {name:?} {folder:?}", provider.id);
            }
        }
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// Every text of up to `N` of the given characters. It borrows an array, as a
    /// growing `String` costs the solver minutes.
    fn any_text<'a, const N: usize>(bytes: &'a mut [u8; N], allowed: fn(u8) -> bool) -> &'a str {
        *bytes = kani::any();
        kani::assume(bytes.iter().all(|byte| byte.is_ascii() && allowed(*byte)));
        let length: usize = kani::any();
        kani::assume(length <= N);
        // SAFETY: every byte is ASCII.
        unsafe { std::str::from_utf8_unchecked(&bytes[..length]) }
    }

    /// The characters that matter for a path: a letter, a digit, a space, a dot and a slash.
    fn in_a_name(byte: u8) -> bool {
        byte.is_ascii_alphanumeric() || matches!(byte, b' ' | b'.' | b'/' | b'\\' | 0)
    }

    /// A name accepted as a folder can never reach a parent directory.
    #[kani::proof]
    #[kani::unwind(6)]
    fn accepted_folder_names_are_one_component() {
        let mut bytes = [0; 4];
        let name = any_text(&mut bytes, in_a_name);
        if is_component(name) {
            assert!(name != ".");
            assert!(name != "..");
            assert!(name.bytes().all(|byte| !matches!(byte, b'/' | b'\\' | 0)));
        }
    }

    /// Version matching is reflexive, so an installed tool always finds itself.
    #[kani::proof]
    #[kani::unwind(6)]
    fn same_version_is_reflexive() {
        let mut bytes = [0; 4];
        let name = any_text(&mut bytes, in_a_name);
        assert!(same_version(name, name));
    }

    /// The order does not matter, so an update and an uninstall agree on the folder.
    #[kani::proof]
    #[kani::unwind(6)]
    fn same_version_is_symmetric() {
        let (mut left, mut right) = ([0; 3], [0; 3]);
        let left = any_text(&mut left, in_a_name);
        let right = any_text(&mut right, in_a_name);
        assert!(same_version(left, right) == same_version(right, left));
    }

    /// What is written to one of Steam's files is read back unchanged.
    #[kani::proof]
    #[kani::unwind(6)]
    fn unescaping_reverses_escaping() {
        let mut bytes = [0; 3];
        let value = any_text(&mut bytes, |_| true);
        assert!(unescaped(escaped(value)).eq(value.chars()));
    }

    /// No line of a damaged file can stop the app.
    #[kani::proof]
    #[kani::unwind(6)]
    fn any_line_can_be_split() {
        let mut bytes = [0; 4];
        let line = any_text(&mut bytes, |_| true);
        assert!(quoted(line).len() <= line.len() / 2);
    }

    /// A known archive extension is cut off exactly, and the rest stays a prefix.
    #[kani::proof]
    #[kani::unwind(13)]
    fn any_archive_extension_is_known_and_cut_exactly() {
        let mut bytes = [0; 8];
        let name = any_text(&mut bytes, |_| true);
        if let Some(extension) = archive_extension(name) {
            assert!(EXTENSIONS.contains(&extension));
            assert_eq!(strip_archive_extension(name), &name[..name.len() - extension.len()]);
        }
    }

    /// No name in the list of archives can stop the app.
    #[kani::proof]
    #[kani::unwind(13)]
    fn any_archive_date_can_be_read() {
        let mut bytes = [0; 6];
        month_day_year(any_text(&mut bytes, |_| true));
    }
}
