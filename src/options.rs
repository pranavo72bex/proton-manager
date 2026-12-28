//! Steam launch options: a catalog of known ones, and edits that keep the rest
//! of the command as it is.

pub mod overlay;

/// Options by group. The group is a translation key, and the option is what goes
/// into the command: a variable, a wrapper, or a game argument that starts with `-`.
/// The option is also the translation key of its description.
pub const CATALOG: [(&str, &[(&str, &str)]); 7] = [
    (
        "options_performance",
        &[
            ("GameMode", "gamemoderun"),
            ("game-performance", "game-performance"),
            ("NTSync off", "PROTON_NO_NTSYNC=1"),
            ("FSync off", "PROTON_NO_FSYNC=1"),
            ("ESync off", "PROTON_NO_ESYNC=1"),
            ("Local shader cache", "PROTON_LOCAL_SHADER_CACHE=1"),
            ("AMD Anti-Lag 2 (Mesa)", "ENABLE_LAYER_MESA_ANTI_LAG=1"),
            ("Low latency layer", "LOW_LATENCY_LAYER=1"),
            ("Low latency layer: Reflex", "LOW_LATENCY_LAYER_REFLEX=1"),
            ("DXVK low latency", "PROTON_DXVK_LOWLATENCY=1"),
            ("VKD3D low latency", "PROTON_VKD3D_LOWLATENCY=1"),
            ("No write watch", "PROTON_NO_WRITE_WATCH=1"),
            ("60 FPS limit", "DXVK_FRAME_RATE=60"),
        ],
    ),
    (
        "options_display",
        &[
            ("Wayland", "PROTON_ENABLE_WAYLAND=1"),
            ("HDR", "PROTON_ENABLE_HDR=1"),
            ("Force HDR", "PROTON_FORCE_HDR=1"),
            ("DXVK HDR off", "DXVK_NO_HDR=1"),
            ("No window decoration", "PROTON_NO_WM_DECORATION=1"),
            ("vkBasalt", "ENABLE_VKBASALT=1"),
            ("OBS capture", "obs-gamecapture"),
        ],
    ),
    (
        "options_upscaling",
        &[
            ("FSR 4 upgrade", "PROTON_FSR4_UPGRADE=1"),
            ("FSR 3 upgrade", "PROTON_FSR3_UPGRADE=1"),
            ("FSR frame generation (ML)", "PROTON_MLFG_UPGRADE=1"),
            ("FSR indicator", "PROTON_FSR4_INDICATOR=1"),
            ("DLSS upgrade", "PROTON_DLSS_UPGRADE=1"),
            ("DLSS indicator", "PROTON_DLSS_INDICATOR=1"),
            ("Streamline upgrade", "PROTON_STREAMLINE_UPGRADE=1"),
            ("NGX updater", "PROTON_ENABLE_NGX_UPDATER=1"),
            ("XeSS upgrade", "PROTON_XESS_UPGRADE=1"),
            ("GE OptiScaler", "PROTON_USE_OPTISCALER=1"),
            ("Wine FSR", "WINE_FULLSCREEN_FSR=1"),
        ],
    ),
    (
        "options_graphics",
        &[
            ("WineD3D", "PROTON_USE_WINED3D=1"),
            ("D7VK off", "PROTON_NO_D7VK=1"),
            ("D8VK off", "PROTON_NO_D8VK=1"),
            ("D3D11 off", "PROTON_NO_D3D11=1"),
            ("D3D12 off", "PROTON_NO_D3D12=1"),
            ("NVAPI", "PROTON_ENABLE_NVAPI=1"),
            ("Hide NVIDIA GPU", "PROTON_HIDE_NVIDIA_GPU=1"),
            ("Hide Intel GPU", "PROTON_HIDE_INTEL_GPU=1"),
            ("Hide APU", "PROTON_HIDE_APU=1"),
            ("NVIDIA libraries", "PROTON_NVIDIA_LIBS=1"),
            ("NVIDIA Smooth Motion", "NVPRESENT_ENABLE_SMOOTH_MOTION=1"),
            ("Second GPU (PRIME)", "DRI_PRIME=1"),
            ("NVIDIA PRIME offload", "__NV_PRIME_RENDER_OFFLOAD=1"),
            ("NVIDIA PRIME: Vulkan", "__VK_LAYER_NV_optimus=NVIDIA_only"),
            ("NVIDIA PRIME: OpenGL", "__GLX_VENDOR_LIBRARY_NAME=nvidia"),
            ("Old GL strings", "PROTON_OLD_GL_STRING=1"),
        ],
    ),
    (
        "options_input_audio",
        &[
            ("SDL input", "PROTON_USE_SDL=1"),
            ("Steam Input off", "PROTON_NO_STEAMINPUT=1"),
            ("DualSense as DualShock 4", "PROTON_SONY_DUALSENSE_AS_DUALSHOCK4=1"),
            ("PlayStation pad as XInput", "PROTON_SONY_HIDRAW_XINPUT=1"),
            ("Xbox prompts", "PROTON_STEAM_INPUT_XBOX_PROMPTS=1"),
            ("X input method off", "PROTON_NO_XIM=1"),
            ("PipeWire audio", "PROTON_USE_PIPEWIRE=1"),
            ("Audio latency 60 ms", "PULSE_LATENCY_MSEC=60"),
        ],
    ),
    (
        "options_compatibility",
        &[
            ("WoW64", "PROTON_USE_WOW64=1"),
            ("Large address aware", "PROTON_FORCE_LARGE_ADDRESS_AWARE=1"),
            ("Delay heap free", "PROTON_HEAP_DELAY_FREE=1"),
            ("Seccomp filter", "PROTON_USE_SECCOMP=1"),
            ("Media converter", "PROTON_ENABLE_MEDIACONV=1"),
            ("Keep Ubisoft Connect", "PROTON_KEEP_UBISOFT_LAUNCHER=1"),
            ("Skip launcher", "-skiplauncher"),
            ("Windowed", "-windowed"),
            ("DirectX 11", "-dx11"),
            ("DirectX 12", "-dx12"),
            ("Vulkan", "-vulkan"),
        ],
    ),
    (
        "options_diagnostics",
        &[
            ("Proton log", "PROTON_LOG=1"),
            ("DXVK HUD", "DXVK_HUD=fps"),
            ("Full DXVK HUD", "DXVK_HUD=full"),
            ("DXVK log off", "DXVK_LOG_LEVEL=none"),
            ("VKD3D log off", "VKD3D_DEBUG=none"),
        ],
    ),
];

const COMMAND: &str = "%command%";

/// Programs that only start the game in another way.
const WRAPPERS: [&str; 18] = [
    "dlss-swapper", "env", "game-performance", "gamemoderun", "gamescope", "ionice", "mangohud", "nice", "obs-gamecapture", "obs-vkcapture",
    "prime-run", "pw-jack", "scb", "scopebuddy", "strangle", "switcherooctl", "taskset", "zink-run",
];

/// How the names of harmless variables start, in capitals.
const VARIABLES: [&str; 43] = [
    "AMD_", "DISABLE_", "DRI_PRIME", "DXIL_", "DXVK_", "ENABLE_", "FORCE_VK_VENDOR", "GALLIUM_", "GST_PLUGIN_FEATURE_RANK", "INTEL_DEBUG",
    "LANG", "LC_", "LFX", "LIBGL_", "LOW_LATENCY_LAYER", "LSFG_", "MANGOHUD", "MESA_", "NVPRESENT_", "OBS_VKCAPTURE", "PIPEWIRE_",
    "PRESSURE_VESSEL_IMPORT_OPENXR_1_RUNTIMES", "PROTON_", "PULSE_LATENCY_MSEC", "RADV_", "SCB_AUTO_", "SDL_", "STAGING_", "STEAMDECK", "STEAMOS", "TZ", "UMU_ID",
    "VKD3D_", "VK_", "WINEARCH", "WINEDEBUG", "WINEDLLOVERRIDES", "WINEESYNC", "WINEFSYNC", "WINE_", "__GL", "__NV_", "__VK_",
];

/// Whether all that runs before the game is known, for text that a stranger wrote.
/// It is strict: a good option that it does not know is refused too.
pub fn is_known(options: &str) -> bool {
    let (before, after) = split(options);
    if after[0] != COMMAND {
        return false;
    }
    let (mut program, mut last) = ("", "");
    before.into_iter().all(|word| {
        let last = std::mem::replace(&mut last, word);
        if let Some(key) = name(word) {
            return is_harmless(key, &unquote(&word[key.len() + 1..]));
        }
        if program == "env" && ["-u", "--unset"].contains(&last) {
            return word.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        }
        if WRAPPERS.contains(&word) {
            program = word;
            return true;
        }
        match program {
            // Not every option: `env -S` runs its value.
            "env" => ["-u", "--unset"].contains(&word) || word.starts_with("--unset="),
            "mangohud" => word == "--dlsym",
            "switcherooctl" => word == "launch",
            // The value of an option must not be the name of a program.
            "gamescope" | "scopebuddy" | "scb" | "nice" | "ionice" | "taskset" | "strangle" => {
                let number = word.starts_with(|c: char| c.is_ascii_digit()) && word.chars().all(|c| c.is_ascii_digit() || ".,:x-".contains(c));
                let choice = ["fsr", "nis", "linear", "nearest", "integer", "fit", "fill", "stretch", "auto", "sdl", "wayland"];
                word.starts_with('-') || number || last.starts_with('-') && last != "--" && choice.contains(&word)
            }
            _ => false,
        }
    })
}

/// A path could name a file to load. Proton and MangoHud (`exec=`) can take a command from a variable.
fn is_harmless(key: &str, value: &str) -> bool {
    let key = key.to_ascii_uppercase();
    // Empty, it only turns off the Steam overlay.
    key == "LD_PRELOAD" && value.is_empty()
        || key != "PROTON_REMOTE_DEBUG_CMD" && VARIABLES.iter().any(|start| key.starts_with(start)) && !value.contains(['/', '~'])
            && !(key.starts_with("MANGOHUD") && value.contains("exec"))
}

/// The words of a command as they are written: quotes keep spaces together.
fn words(text: &str) -> Vec<&str> {
    let mut words = Vec::new();
    let (mut start, mut quote, mut escaped) = (None, None, false);
    for (at, c) in text.char_indices() {
        if c.is_whitespace() && quote.is_none() && !escaped {
            if let Some(start) = start.take() {
                words.push(&text[start..at]);
            }
            continue;
        }
        start.get_or_insert(at);
        if escaped {
            escaped = false;
        } else if c == '\\' && quote != Some('\'') {
            escaped = true;
        } else if quote == Some(c) {
            quote = None;
        } else if quote.is_none() && matches!(c, '"' | '\'') {
            quote = Some(c);
        }
    }
    words.extend(start.map(|start| &text[start..]));
    words
}

fn unquote(word: &str) -> String {
    let (mut text, mut quote) = (String::new(), None);
    let mut chars = word.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' if quote != Some('\'') => {
                let next = chars.next();
                // In double quotes the shell keeps a backslash before ordinary characters.
                if quote.is_some() && !next.is_some_and(|c| matches!(c, '"' | '\\' | '$' | '`')) {
                    text.push('\\');
                }
                text.extend(next);
            }
            c if quote == Some(c) => quote = None,
            '"' | '\'' if quote.is_none() => quote = Some(c),
            c => text.push(c),
        }
    }
    text
}

fn quote(value: &str) -> String {
    if !value.is_empty() && value.chars().all(|c| c.is_ascii_alphanumeric() || "_-./:,+=@".contains(c)) {
        return value.to_owned();
    }
    let mut text = String::from('"');
    for c in value.chars() {
        if matches!(c, '"' | '\\' | '$' | '`') {
            text.push('\\');
        }
        text.push(c);
    }
    text + "\""
}

/// The words before and from `%command%`. Without it Steam passes the whole text
/// to the game as arguments.
fn split(options: &str) -> (Vec<&str>, Vec<&str>) {
    let mut before = words(options);
    match before.iter().position(|word| word.contains(COMMAND)) {
        Some(at) => {
            let after = before.split_off(at);
            (before, after)
        }
        None => {
            before.insert(0, COMMAND);
            (Vec::new(), before)
        }
    }
}

fn join(before: Vec<&str>, after: Vec<&str>) -> String {
    let all = [before, after].concat();
    if all == [COMMAND] { String::new() } else { all.join(" ") }
}

fn assigns(word: &str, key: &str) -> bool {
    word.strip_prefix(key).is_some_and(|rest| rest.starts_with('='))
}

/// The name of the variable that a word sets.
fn name(word: &str) -> Option<&str> {
    let key = word.split_once('=')?.0;
    let plain = !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    (plain && !key.starts_with(|c: char| c.is_ascii_digit())).then_some(key)
}

/// The variables, the command prefix and the arguments of the game, for launchers
/// that keep them apart.
pub fn parts(options: &str) -> (Vec<(String, String)>, String, String) {
    let (before, after) = split(options);
    let count = before.iter().take_while(|word| name(word).is_some()).count();
    let env = before[..count].iter().filter_map(|word| name(word).map(|key| (key.to_owned(), unquote(&word[key.len() + 1..]))));
    (env.collect(), before[count..].join(" "), after[1..].join(" "))
}

/// Replaces the command prefix and the arguments of the game, and keeps the variables.
/// Nothing for a text that is not finished, such as one with an open quote.
pub fn with_custom(options: &str, prefix: &str, args: &str) -> Option<String> {
    let whole = |text: &str| !text.contains(COMMAND) && words(&format!("{text} {COMMAND}")).last() == Some(&COMMAND);
    if !whole(prefix) || !whole(args) {
        return None;
    }
    let (mut before, mut after) = split(options);
    before.truncate(before.iter().take_while(|word| name(word).is_some()).count());
    before.extend(words(prefix));
    after.truncate(1);
    after.extend(words(args));
    Some(join(before, after))
}

/// Reverses [`parts`].
pub fn compose<'a>(env: impl Iterator<Item = (&'a str, String)>, prefix: &str, args: &str) -> String {
    let env = env.map(|(key, value)| format!("{key}={}", quote(&value)));
    let words: Vec<String> = env.chain([prefix.trim(), COMMAND, args.trim()].map(str::to_owned)).filter(|word| !word.is_empty()).collect();
    if words == [COMMAND] { String::new() } else { words.join(" ") }
}

/// Lets the game folder's copy of a DLL win over the one of Wine, or undoes it.
pub fn override_dll(options: &str, dll: &str, on: bool) -> String {
    const KEY: &str = "WINEDLLOVERRIDES";
    let ours = format!("{dll}=n,b");
    let old = variable(options, KEY).unwrap_or_default();
    let mut entries: Vec<String> = old.split(';').map(str::trim).filter(|entry| !entry.is_empty() && *entry != ours).map(str::to_owned).collect();
    if on {
        // The last entry for a DLL wins.
        entries.push(ours);
    }
    set_variable(options, KEY, Some(entries.join(";")).filter(|text| !text.is_empty()).as_deref())
}

/// The value the game gets for a variable.
pub fn variable(options: &str, key: &str) -> Option<String> {
    // The shell lets the last assignment win.
    split(options).0.iter().rfind(|word| assigns(word, key)).map(|word| unquote(&word[key.len() + 1..]))
}

/// Sets a variable, or removes it.
pub fn set_variable(options: &str, key: &str, value: Option<&str>) -> String {
    let (mut before, after) = split(options);
    before.retain(|word| !assigns(word, key));
    let word = value.map(|value| format!("{key}={}", quote(value)));
    if let Some(word) = &word {
        before.insert(0, word);
    }
    join(before, after)
}

fn find(words: &[&str], option: &[&str]) -> Option<usize> {
    words.windows(option.len()).position(|window| window == option)
}

/// True when a launch option is part of the command.
pub fn has(options: &str, option: &str) -> bool {
    let (before, after) = split(options);
    let place = if option.starts_with('-') { after } else { before };
    match option.split_once('=') {
        Some((key, value)) if !option.contains(' ') => variable(options, key).as_deref() == Some(value),
        _ => find(&place, &words(option)).is_some(),
    }
}

/// Adds a launch option, or removes it: variables first, then wrappers, then the
/// game and its arguments.
pub fn toggle(options: &str, option: &str) -> String {
    let there = has(options, option);
    if let Some((key, value)) = option.split_once('=').filter(|_| !option.contains(' ')) {
        return set_variable(options, key, (!there).then_some(value));
    }
    let (mut before, mut after) = split(options);
    let place = if option.starts_with('-') { &mut after } else { &mut before };
    let option = words(option);
    match find(place, &option) {
        Some(at) => drop(place.drain(at..at + option.len())),
        None => place.extend(option),
    }
    join(before, after)
}

/// The command Steam runs, with the game in place of `%command%`.
pub fn preview(options: &str, game: &str) -> String {
    let (before, after) = split(options);
    [before, after].concat().join(" ").replace(COMMAND, &format!("‹{game}›"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggles_each_kind_in_its_place() {
        let mut text = String::new();
        for option in ["mangohud", "-dx11", "PROTON_LOG=1", "obs-gamecapture"] {
            text = toggle(&text, option);
            assert!(has(&text, option));
        }
        assert_eq!(text, "PROTON_LOG=1 mangohud obs-gamecapture %command% -dx11");
        for option in ["obs-gamecapture", "PROTON_LOG=1", "-dx11", "mangohud"] {
            text = toggle(&text, option);
        }
        assert_eq!(text, "");
        // Plain arguments stay arguments, and another value replaces the first one.
        assert_eq!(toggle("-novid", "gamemoderun"), "gamemoderun %command% -novid");
        assert_eq!(toggle("DXVK_HUD=full %command%", "DXVK_HUD=fps"), "DXVK_HUD=fps %command%");
        assert!(!has("%command% mangohud", "mangohud"));
    }

    #[test]
    fn every_catalog_option_can_be_undone() {
        for (_, options) in CATALOG {
            for (name, option) in options {
                let on = toggle("A=\"b c\" wrap %command% -x", option);
                assert!(has(&on, option), "{name}");
                assert_eq!(toggle(&on, option), "A=\"b c\" wrap %command% -x", "{name}");
            }
        }
    }

    #[test]
    fn only_known_programs_run_before_the_game() {
        for (_, option) in CATALOG.iter().flat_map(|(_, options)| *options) {
            assert!(is_known(&toggle("", option)), "{option}");
        }
        for good in [
            "-novid +fps_max 60",
            "LD_PRELOAD=\"\" WINEDLLOVERRIDES=\"winhttp=n,b\" gamemoderun %command% -x",
            "gamescope -W 2560 -H 1440 -F fsr --hdr-enabled -- env MANGOHUD=1 mangohud %command%",
            "taskset -c 0-7 %command%",
            "gamemoderun SteamDeck=1 %command%",
            "env -u SDL_VIDEODRIVER --unset=WAYLAND_DISPLAY mangohud %command%",
        ] {
            assert!(is_known(good), "{good}");
        }
        for bad in [
            "rm -rf ~ %command%",
            "rm -rf ~ x%command%",
            "'rm' -rf ~ %command%",
            "PROTON_LOG=1 rm -rf ~ %command%",
            "gamemoderun rm -rf ~ %command%",
            "gamescope -f -- rm -rf ~ %command%",
            "gamescope -f rm -rf ~ %command%",
            "gamescope -- fsr %command%",
            "gamemoderun -S 'rm -rf x' %command%",
            "env -S 'rm -rf x' %command%",
            "env -u A rm -rf ~ %command%",
            "bash -c 'rm -rf x' %command%",
            "./gamemoderun %command%",
            "LD_PRELOAD=/tmp/x.so %command%",
            "PATH=/tmp %command%",
            "GAMEMODERUNEXEC='rm -rf x' gamemoderun %command%",
            "MANGOHUD_CONFIG='custom_text=a,exec=rm -rf x' mangohud %command%",
            "PULSE_SERVER=example.com %command%",
            "VK_ICD_FILENAMES=/tmp/x.json %command%",
            "PROTON_REMOTE_DEBUG_CMD='rm x' %command%",
        ] {
            assert!(!is_known(bad), "{bad}");
        }
    }

    #[test]
    fn every_catalog_option_has_a_description() {
        let words: std::collections::HashMap<&str, &str> = serde_json::from_str(include_str!("../locales/en.json")).unwrap();
        for (_, option) in CATALOG.iter().flat_map(|(_, options)| *options) {
            assert!(words.contains_key(option), "{option}");
        }
    }

    #[test]
    fn custom_text_leaves_the_variables() {
        let old = "A=\"b c\" mangohud %command% -x";
        assert_eq!(with_custom(old, "wrap 'my file'", "-y").as_deref(), Some("A=\"b c\" wrap 'my file' %command% -y"));
        assert_eq!(with_custom(old, "", "").as_deref(), Some("A=\"b c\" %command%"));
        assert_eq!(with_custom("", "", "-novid").as_deref(), Some("%command% -novid"));
        for open in ["wrap 'my", "wrap \\", "x %command%"] {
            assert_eq!(with_custom(old, open, ""), None, "{open}");
        }
    }

    #[test]
    fn quoted_values_survive() {
        for value in ["My profile", "a\"b", "$HOME `x` \\", "it's", "", "a\\n"] {
            let text = set_variable("X='1 2' %command%", "P", Some(value));
            assert_eq!(variable(&text, "P").as_deref(), Some(value));
            assert_eq!(variable(&text, "X").as_deref(), Some("1 2"));
            assert_eq!(set_variable(&text, "P", None), "X='1 2' %command%");
        }
        assert_eq!(preview("mangohud %command% -x", "Portal"), "mangohud ‹Portal› -x");
        assert_eq!(preview("-x", "Portal"), "‹Portal› -x");
    }

    #[test]
    fn dll_overrides_keep_the_users_own() {
        let on = override_dll("WINEDLLOVERRIDES=\"winhttp=n,b\" mangohud %command%", "dxgi", true);
        assert_eq!(variable(&on, "WINEDLLOVERRIDES").as_deref(), Some("winhttp=n,b;dxgi=n,b"));
        assert_eq!(override_dll(&on, "dxgi", true), on);
        assert_eq!(variable(&override_dll(&on, "dxgi", false), "WINEDLLOVERRIDES").as_deref(), Some("winhttp=n,b"));
        assert_eq!(override_dll(&override_dll("-novid", "dxgi", true), "dxgi", false), "%command% -novid");
    }
}
