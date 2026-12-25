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

const fn host_arch() -> Arch {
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

/// Where the release list comes from. Both hosts answer with the same JSON.
#[derive(Clone, Copy)]
pub enum Api {
    GitHub(&'static str),
    Forgejo(&'static str),
}

impl Api {
    pub fn endpoint(self) -> &'static str {
        match self {
            Self::GitHub(url) | Self::Forgejo(url) => url,
        }
    }
}

/// One compatibility tool source.
pub struct Provider {
    pub id: &'static str,
    pub title: &'static str,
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
        alternate: &[],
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
pub static PROVIDERS: [Provider; 12] = [
    Provider {
        id: "proton-ge",
        title: "Proton-GE",
        description: "Community Proton build for Steam and umu with game-specific fixes and media playback patches.",
        api: Api::GitHub("https://api.github.com/repos/GloriousEggroll/proton-ge-custom/releases"),
        variants: &GE_VARIANTS,
        layout: "$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: false,
        previews: false,
    },
    Provider {
        id: "proton-cachyos",
        title: "Proton-CachyOS",
        description: "CachyOS Proton build for Steam and umu with experimental features and performance patches.",
        api: Api::GitHub("https://api.github.com/repos/CachyOS/proton-cachyos/releases"),
        variants: &CACHY_VARIANTS,
        layout: "$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: false,
        previews: true,
    },
    Provider {
        id: "dw-proton",
        title: "DW-Proton",
        description: "Dawn Winery's custom Proton build with additional game fixes and compatibility patches.",
        api: Api::GitHub("https://api.github.com/repos/dawn-winery/dwproton-mirror/releases"),
        variants: &DW_VARIANTS,
        layout: "$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: true,
        previews: false,
    },
    Provider {
        id: "proton-cachyos-wineland",
        title: "Proton-Wineland",
        description: "Proton build with native Wayland enabled by default and fixes for windowing, graphics, and game compatibility.",
        api: Api::GitHub("https://api.github.com/repos/nanomatters/proton-cachyos/releases"),
        variants: &WINELAND_VARIANTS,
        layout: "$release_name",
        filters: &[],
        exclusions: &["beta"],
        single_archive: false,
        previews: false,
    },
    Provider {
        id: "proton-em",
        title: "Proton-EM",
        description: "Experimental Proton fork with FSR 4 upscaling, HDR support, and Wine Wayland improvements.",
        api: Api::GitHub("https://api.github.com/repos/BananaWorks07/Proton/releases"),
        variants: &[variant("default", "proton-$release_name", true, Arch::X86_64)],
        layout: "$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: true,
        previews: false,
    },
    Provider {
        id: "luxtorpeda",
        title: "Luxtorpeda",
        description: "Runs supported Steam games using native Linux game engines.",
        api: Api::Forgejo("https://codeberg.org/api/v1/repos/luxtorpeda/luxtorpeda/releases"),
        variants: &[variant("default", "luxtorpeda-$release_name", true, Arch::X86_64)],
        layout: "$title $release_name",
        filters: &[],
        exclusions: &[],
        single_archive: true,
        previews: false,
    },
    Provider {
        id: "proton-ge-rtsp",
        title: "Proton-RTSP",
        description: "Custom Proton build based on Proton Experimental with additional patches for VRChat RTSP and media playback.",
        api: Api::GitHub("https://api.github.com/repos/SpookySkeletons/proton-rtsp/releases"),
        variants: &TAG_ARCHIVE,
        layout: "$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: false,
        previews: false,
    },
    Provider {
        id: "we-proton",
        title: "WE-Proton",
        description: "Custom Proton build with download, windowing, and black screen fixes for Tencent WeGame.",
        api: Api::GitHub("https://api.github.com/repos/SHORiN-KiWATA/we-proton/releases"),
        variants: &[variant("default", "$tag_name.tar.xz", true, Arch::X86_64)],
        layout: "$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: true,
        previews: false,
    },
    Provider {
        id: "proton-anime",
        title: "Proton-Anime",
        description: "GE-Proton fork with fixes for anime gacha games and their launchers.",
        api: Api::GitHub("https://api.github.com/repos/MrLGamer/proton-anime/releases"),
        variants: &ANIME_VARIANTS,
        layout: "$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: false,
        previews: false,
    },
    Provider {
        id: "proton-hevc",
        title: "Proton-HEVC",
        description: "Experimental Proton build with hardware HEVC decoding in Direct3D 11 for cloud gaming clients.",
        api: Api::GitHub("https://api.github.com/repos/changeforan/zzz-cloud-hevc/releases"),
        variants: &TAG_ARCHIVE,
        layout: "$release_name",
        filters: &[],
        exclusions: &[],
        single_archive: false,
        previews: false,
    },
    Provider {
        id: "boxtron",
        title: "Boxtron",
        description: "Steam compatibility tool for running DOS games using DOSBox for Linux.",
        api: Api::GitHub("https://api.github.com/repos/dreamer/boxtron/releases"),
        variants: &[variant("default", "boxtron.tar.xz", true, Arch::X86_64)],
        layout: "$title $release_name",
        filters: &[],
        exclusions: &[],
        single_archive: false,
        previews: false,
    },
    Provider {
        id: "roberta",
        title: "Roberta",
        description: "Steam compatibility tool for running adventure games using ScummVM for Linux.",
        api: Api::GitHub("https://api.github.com/repos/dreamer/roberta/releases"),
        variants: &[variant("default", "roberta.tar.xz", true, Arch::X86_64)],
        layout: "$title $release_name",
        filters: &[],
        exclusions: &[],
        single_archive: false,
        previews: false,
    },
];

pub fn provider(id: &str) -> Option<&'static Provider> {
    PROVIDERS.iter().find(|provider| provider.id == id)
}

/// The archive extensions the reference application accepts.
const EXTENSIONS: [&str; 10] = [
    ".tar.gz", ".tgz", ".tar.xz", ".tar.bz2", ".tbz2", ".tar.zst", ".tzst", ".zip", ".7z", ".rar",
];

pub fn archive_extension(name: &str) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    EXTENSIONS.iter().copied().find(|extension| lower.ends_with(extension))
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
/// machine, or the only one this machine can run.
pub fn select_variant(provider: &Provider) -> Option<&'static VariantSpec> {
    let arch = host_arch();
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
pub fn compose(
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
    let spec = select_variant(provider)?;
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
        let tool = compose(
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
        let tool = compose(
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
        let tool = compose(em, "11.0-1", "", false, &assets(&["proton-11.0-1.tar.gz", "proton-11.0-1.tar.gz.sha512"])).unwrap();
        assert_eq!(tool.folder, "11.0-1");
        assert_eq!(tool.url, "url/proton-11.0-1.tar.gz");
    }

    #[test]
    fn titles_with_their_own_folder_keep_the_space() {
        let luxtorpeda = provider("luxtorpeda").unwrap();
        let tool = compose(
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
        assert!(compose(hevc, "1.0", "", false, &assets(&["1.0.tar.gz"])).is_some());
        assert!(compose(hevc, "1.0", "", false, &assets(&["other.tar.gz"])).is_none());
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
    fn version_matching_ignores_the_architecture_tag() {
        assert!(same_version("GE-Proton11-14", "GE-Proton11-14"));
        assert!(same_version("GE-Proton11-14-x86_64", "GE-Proton11-14"));
        assert!(same_version("proton-cachyos-11-x86_64_v3", "proton-cachyos-11"));
        assert!(!same_version("GE-Proton11-14", "GE-Proton11-15"));
        assert!(!is_component("../steamapps"));
        assert!(!is_component("a/b"));
        assert!(is_component("Proton Experimental"));
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// A short name with symbolic bytes. Four bytes are enough to hold the
    /// characters that matter for a path: a letter, a space, a dot and a slash.
    fn any_text() -> String {
        let length: u8 = kani::any();
        kani::assume(length <= 4);
        let mut text = String::with_capacity(4);
        for _ in 0..length {
            let byte: u8 = kani::any();
            kani::assume(
                byte.is_ascii_alphanumeric() || byte == b' ' || byte == b'.' || byte == b'/',
            );
            text.push(byte as char);
        }
        text
    }

    /// A name accepted as a folder can never reach a parent directory.
    #[kani::proof]
    #[kani::unwind(6)]
    fn accepted_folder_names_are_one_component() {
        let name = any_text();
        if is_component(&name) {
            assert!(name != ".");
            assert!(name != "..");
            assert!(!name.contains('/'));
            assert!(!name.contains('\\'));
            assert!(!name.contains('\0'));
        }
    }

    /// Every provider installs into a folder that uninstall accepts, whatever
    /// the release is called.
    #[kani::proof]
    #[kani::unwind(6)]
    fn install_folder_is_always_one_component() {
        let release = any_text();
        for provider in PROVIDERS.iter() {
            if release.is_empty() {
                continue;
            }
            let folder = install_folder(provider, &release);
            assert!(is_component(&folder), "provider {}", provider.id);
        }
    }

    /// Version matching is reflexive, so an installed tool always finds itself.
    #[kani::proof]
    #[kani::unwind(6)]
    fn same_version_is_reflexive() {
        let name = any_text();
        assert!(same_version(&name, &name));
    }
}
