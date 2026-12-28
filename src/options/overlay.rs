//! Gamescope, ScopeBuddy and MangoHud as single settings that are read from the launch
//! options and written back to them; everything else in the command stays as it is.

use std::path::Path;

use super::{join, name, quote, set_variable, split, unquote, variable};

/// Short name, long name and older name of each option of Gamescope that this app sets.
const FLAGS: [(&str, &str, &str); 11] = [
    ("-W", "--output-width", ""),
    ("-H", "--output-height", ""),
    ("-w", "--nested-width", ""),
    ("-h", "--nested-height", ""),
    ("-r", "--nested-refresh", ""),
    ("-F", "--filter", ""),
    ("", "--sharpness", "--fsr-sharpness"),
    ("-f", "--fullscreen", ""),
    ("", "--adaptive-sync", ""),
    ("", "--hdr-enabled", ""),
    ("", "--mangoapp", ""),
];

/// Other options of Gamescope with a value in the next word.
const VALUED: [&str; 11] = ["-o", "-m", "-S", "-s", "-O", "-R", "-T", "-C", "--backend", "--prefer-output", "--prefer-vk-device"];

/// ScopeBuddy fits Gamescope to the screen by itself.
pub const ADAPTIVE: [(&str, &str); 4] = [
    ("scope_auto_resolution", "SCB_AUTO_RES=1"),
    ("scope_auto_refresh", "SCB_AUTO_REFRESH=1"),
    ("scope_auto_hdr", "SCB_AUTO_HDR=1"),
    ("scope_auto_vrr", "SCB_AUTO_VRR=1"),
];

const HUD: &str = "MANGOHUD_CONFIG";

fn is(word: &str, program: &str) -> bool {
    Path::new(&unquote(word)).file_name().is_some_and(|file| file == program)
}

fn is_scope(word: &str) -> bool {
    ["gamescope", "scopebuddy", "scb"].iter().any(|program| is(word, program))
}

fn forms(flag: &str) -> (&'static str, &'static str, &'static str) {
    *FLAGS.iter().find(|(_, long, _)| *long == flag).expect("a flag of the list")
}

fn takes_value(word: &str) -> bool {
    let known = FLAGS[..7].iter().any(|(short, long, old)| [short, long, old].contains(&&word));
    known || VALUED.contains(&word)
}

/// Where Gamescope or ScopeBuddy is, and where its options end.
fn place(before: &[&str]) -> Option<(usize, usize)> {
    let at = before.iter().position(|word| is_scope(word))?;
    let mut end = at + 1;
    while let Some(word) = before.get(end).filter(|word| word.starts_with('-') && **word != "--") {
        end += if takes_value(word) { 2 } else { 1 };
    }
    // shortcut: an unknown option with its value in the next word is only passed over when `--`
    // follows, which Gamescope asks for; keep `VALUED` complete if people leave it out.
    let end = before[at..].iter().position(|word| *word == "--").map_or(end, |dashes| at + dashes);
    Some((at, end.min(before.len())))
}

/// The value written in a word for a flag, or in the word after it.
fn read<'a>(words: &[&'a str], at: usize, flag: &str) -> Option<(usize, Option<&'a str>)> {
    let (short, long, old) = forms(flag);
    let (word, valued) = (words[at], takes_value(flag));
    if [short, long, old].contains(&word) {
        return if valued { Some((2, words.get(at + 1).copied())) } else { Some((1, None)) };
    }
    if !valued {
        return None;
    }
    let long_value = word.split_once('=').filter(|(key, _)| *key == long || (*key == old && !old.is_empty())).map(|(_, value)| value);
    let attached = || word.strip_prefix(short).filter(|_| !short.is_empty() && !word.starts_with("--"));
    long_value.or_else(attached).map(|value| (1, Some(value)))
}

/// Each use of a flag: its place, the number of its words, and its value.
fn uses<'a>(words: &[&'a str], flag: &str) -> Vec<(usize, usize, Option<&'a str>)> {
    let (mut all, mut at) = (Vec::new(), 0);
    while at < words.len() {
        if let Some((count, value)) = read(words, at, flag) {
            all.push((at, count.min(words.len() - at), value));
            at += count;
        } else {
            at += if takes_value(words[at]) { 2 } else { 1 };
        }
    }
    all
}

/// `gamescope` or `scopebuddy`, when the game runs in one of them.
pub fn scope(options: &str) -> Option<&'static str> {
    let (before, _) = split(options);
    let (at, _) = place(&before)?;
    Some(if is(before[at], "gamescope") { "gamescope" } else { "scopebuddy" })
}

/// Runs the game in Gamescope or ScopeBuddy, in the other one with the same options, or in none.
pub fn set_scope(options: &str, program: Option<&str>) -> String {
    if program == scope(options) {
        return options.to_owned();
    }
    let hud = mangohud(options);
    let mut text = options.to_owned();
    if program != Some("scopebuddy") {
        text = ADAPTIVE.iter().fold(text, |text, (_, option)| set_variable(&text, option.split('=').next().unwrap_or(option), None));
    }
    let (mut before, after) = split(&text);
    match (place(&before), program) {
        (Some((at, _)), Some(program)) => before[at] = program,
        (Some((at, end)), None) => {
            let dashes = usize::from(before.get(end) == Some(&"--"));
            before.drain(at..end + dashes);
        }
        (None, Some(program)) => {
            // Around every other wrapper: those belong to the game, not to the compositor.
            let at = before.iter().take_while(|word| name(word).is_some()).count();
            let own: &[&str] = if program == "gamescope" { &["gamescope", "-f", "--"] } else { &["scopebuddy", "--"] };
            before.splice(at..at, own.iter().copied());
        }
        (None, None) => {}
    }
    set_mangohud(&join(before, after), hud)
}

/// The value of a flag of Gamescope. The last one counts.
pub fn flag(options: &str, flag: &str) -> Option<String> {
    let (before, _) = split(options);
    let (at, end) = place(&before)?;
    uses(&before[at + 1..end], flag).pop()?.2.map(unquote)
}

pub fn has_flag(options: &str, flag: &str) -> bool {
    let (before, _) = split(options);
    place(&before).is_some_and(|(at, end)| !uses(&before[at + 1..end], flag).is_empty())
}

/// Replaces a flag of Gamescope: `Some("")` writes one that has no value, and `None` removes it.
/// Changes nothing when the game does not run in Gamescope.
pub fn set_flag(options: &str, flag: &str, value: Option<&str>) -> String {
    let (mut before, after) = split(options);
    let Some((at, end)) = place(&before) else {
        return options.to_owned();
    };
    let (short, long, _) = forms(flag);
    let written = quote(value.unwrap_or_default());
    let mut words = before[at + 1..end].to_vec();
    let old = uses(&words, flag);
    let first = old.first().map_or(words.len(), |(at, ..)| *at);
    for (at, count, _) in old.into_iter().rev() {
        words.drain(at..at + count);
    }
    if let Some(value) = value {
        let name = if short.is_empty() { long } else { short };
        let new = [name, written.as_str()];
        words.splice(first..first, new.into_iter().take(if value.is_empty() { 1 } else { 2 }));
    }
    if before.get(end) != Some(&"--") {
        words.push("--");
    }
    before.splice(at + 1..end, words);
    join(before, after)
}

/// The size of the window (`output`) or of the picture of the game (`nested`), as `1280x720`.
pub fn size(options: &str, part: Part) -> String {
    let [width, height] = part.flags().map(|name| flag(options, name).unwrap_or_default());
    if width.is_empty() && height.is_empty() { String::new() } else { format!("{width}x{height}") }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Part {
    Output,
    Nested,
}

impl Part {
    fn flags(self) -> [&'static str; 2] {
        match self {
            Self::Output => ["--output-width", "--output-height"],
            Self::Nested => ["--nested-width", "--nested-height"],
        }
    }
}

/// Nothing for a text that is no size. An empty text removes the size, and one side is enough.
pub fn set_size(options: &str, part: Part, text: &str) -> Option<String> {
    let text = text.trim().to_ascii_lowercase();
    let (width, height) = if text.is_empty() { ("", "") } else { text.split_once('x')? };
    let sides = [width.trim(), height.trim()];
    if text == "x" || !sides.iter().all(|side| side.is_empty() || number(side, 1, 16384)) {
        return None;
    }
    let set = |options: String, (flag, side): (&str, &str)| set_flag(&options, flag, Some(side).filter(|side| !side.is_empty()));
    Some(part.flags().into_iter().zip(sides).fold(options.to_owned(), set))
}

/// True for a whole number in a range, without a sign.
pub fn number(text: &str, least: u32, most: u32) -> bool {
    text.bytes().all(|c| c.is_ascii_digit()) && text.parse().is_ok_and(|value: u32| (least..=most).contains(&value))
}

/// True when MangoHud shows its overlay, in the game or, with Gamescope, over it.
pub fn mangohud(options: &str) -> bool {
    let (before, _) = split(options);
    before.iter().any(|word| is(word, "mangohud")) || variable(options, "MANGOHUD").as_deref() == Some("1") || has_flag(options, "--mangoapp")
}

/// Gamescope asks for its own option in place of `mangohud` before the game.
pub fn set_mangohud(options: &str, on: bool) -> String {
    if on == mangohud(options) && (!on || has_flag(options, "--mangoapp") == scope(options).is_some()) {
        return options.to_owned();
    }
    let text = set_flag_if_scope(&set_variable(options, "MANGOHUD", None), "--mangoapp", None);
    let (mut before, after) = split(&text);
    before.retain(|word| !is(word, "mangohud"));
    if on && scope(&text).is_none() {
        before.push("mangohud");
    }
    let text = join(before, after);
    if on { set_flag_if_scope(&text, "--mangoapp", Some("")) } else { set_variable(&text, HUD, None) }
}

/// Like [`set_flag`], but does not touch a command that has nothing to change.
fn set_flag_if_scope(options: &str, flag: &str, value: Option<&str>) -> String {
    if has_flag(options, flag) == value.is_some() { options.to_owned() } else { set_flag(options, flag, value) }
}

/// The value of a setting of MangoHud in the command; empty for one without a value.
pub fn hud(options: &str, key: &str) -> Option<String> {
    let all = variable(options, HUD)?;
    all.split(',').rev().find_map(|entry| {
        let (name, value) = entry.split_once('=').unwrap_or((entry, ""));
        (name.trim() == key).then(|| value.trim().to_owned())
    })
}

pub fn set_hud(options: &str, key: &str, value: Option<&str>) -> String {
    let old = variable(options, HUD).unwrap_or_default();
    let named = |entry: &str, key: &str| entry.split('=').next().is_some_and(|name| name.trim() == key);
    let mut entries: Vec<String> = old.split(',').filter(|entry| !entry.trim().is_empty() && !named(entry, key)).map(str::to_owned).collect();
    if let Some(value) = value {
        // Without `read_cfg` the variable would switch off the user's own MangoHud.conf.
        if entries.is_empty() {
            entries.push("read_cfg".into());
        }
        entries.push(format!("{key}={value}"));
    } else if entries == ["read_cfg"] {
        entries.clear();
    }
    set_variable(options, HUD, Some(entries.join(",")).filter(|text| !text.is_empty()).as_deref())
}

/// The programs of this page that the command needs.
pub fn programs(options: &str) -> Vec<&'static str> {
    let mut all = Vec::new();
    match scope(options) {
        Some("gamescope") => all.push("gamescope"),
        Some(_) => all.extend(["scopebuddy", "gamescope"]),
        None => {}
    }
    if mangohud(options) {
        all.push("mangohud");
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gamescope_settings_keep_the_rest_of_the_command() {
        let text = set_scope("A=\"b c\" gamemoderun %command% -x", Some("gamescope"));
        assert_eq!(text, "A=\"b c\" gamescope -f -- gamemoderun %command% -x");
        let text = set_size(&text, Part::Nested, "1280x720").unwrap();
        let text = set_size(&text, Part::Output, "2560 X 1440").unwrap();
        let text = set_flag(&text, "--filter", Some("fsr"));
        let text = set_flag(&text, "--sharpness", Some("5"));
        let text = set_flag(&text, "--hdr-enabled", Some(""));
        assert_eq!(text, "A=\"b c\" gamescope -f -w 1280 -h 720 -W 2560 -H 1440 -F fsr --sharpness 5 --hdr-enabled -- gamemoderun %command% -x");
        assert_eq!((size(&text, Part::Nested), size(&text, Part::Output)), ("1280x720".into(), "2560x1440".into()));
        let text = set_flag(&text, "--filter", Some("nis"));
        assert_eq!(flag(&text, "--filter").as_deref(), Some("nis"));
        let text = set_size(&set_size(&text, Part::Nested, "").unwrap(), Part::Output, "x1080").unwrap();
        assert_eq!(text, "A=\"b c\" gamescope -f -H 1080 -F nis --sharpness 5 --hdr-enabled -- gamemoderun %command% -x");
        assert_eq!(size(&text, Part::Output), "x1080");
        assert_eq!(set_scope(&text, None), "A=\"b c\" gamemoderun %command% -x");
        assert_eq!(set_flag("gamemoderun %command%", "--filter", Some("fsr")), "gamemoderun %command%");
        for bad in ["1280", "0x5", "axb", "1x2x3", "1280x-5", "99999x1"] {
            assert_eq!(set_size(&text, Part::Nested, bad), None, "{bad}");
        }
    }

    #[test]
    fn other_ways_to_write_gamescope_are_understood() {
        let text = "/usr/bin/gamescope -w1280 --nested-height=720 --fsr-sharpness 3 -O DP-1 --odd value --mangoapp -- %command%";
        assert_eq!(size(text, Part::Nested), "1280x720");
        assert_eq!(flag(text, "--sharpness").as_deref(), Some("3"));
        assert!(mangohud(text) && !has_flag(text, "--fullscreen"));
        assert_eq!(
            set_size(text, Part::Nested, "").unwrap(),
            "/usr/bin/gamescope --fsr-sharpness 3 -O DP-1 --odd value --mangoapp -- %command%"
        );
        // Without the dashes the end is where the options stop.
        assert_eq!(set_flag("gamescope -w 1280 -e mangohud %command%", "--nested-refresh", Some("60")), "gamescope -w 1280 -e -r 60 -- mangohud %command%");
        assert_eq!(set_flag("gamescope %command%", "--fullscreen", Some("")), "gamescope -f -- %command%");
        assert_eq!(set_scope("gamescope -w", None), "gamescope -w");
        assert_eq!(set_scope("gamescope -w %command%", None), "");
        // A value is no flag, and an argument of the game is none either.
        assert!(!has_flag("gamescope -O -f -- %command% --hdr-enabled", "--fullscreen"));
        assert!(!has_flag("gamescope -- %command% --hdr-enabled", "--hdr-enabled"));
    }

    #[test]
    fn scopebuddy_takes_over_and_leaves_its_variables_behind() {
        let text = set_scope("gamescope -f -w 1280 -- %command%", Some("scopebuddy"));
        assert_eq!(text, "scopebuddy -f -w 1280 -- %command%");
        assert_eq!(programs(&text), ["scopebuddy", "gamescope"]);
        let text = super::super::toggle(&text, ADAPTIVE[0].1);
        assert_eq!(text, "SCB_AUTO_RES=1 scopebuddy -f -w 1280 -- %command%");
        assert_eq!(set_scope(&text, Some("gamescope")), "gamescope -f -w 1280 -- %command%");
        assert_eq!(set_scope("SCB_AUTO_RES=1 scb -- %command%", None), "");
        assert_eq!(set_scope("", Some("scopebuddy")), "scopebuddy -- %command%");
    }

    #[test]
    fn mangohud_moves_in_and_out_of_gamescope() {
        let text = set_mangohud("gamemoderun %command%", true);
        assert_eq!(text, "gamemoderun mangohud %command%");
        let inside = set_scope(&text, Some("gamescope"));
        assert_eq!(inside, "gamescope -f --mangoapp -- gamemoderun %command%");
        assert_eq!(set_scope(&inside, None), text);
        assert_eq!(set_mangohud(&inside, false), "gamescope -f -- gamemoderun %command%");
        assert_eq!(set_mangohud("MANGOHUD=1 %command%", false), "");
        // What the user wrote stays while nothing changes.
        assert_eq!(set_mangohud("gamescope %command%", false), "gamescope %command%");

        let text = set_hud("mangohud %command%", "preset", Some("3"));
        assert_eq!(text, "MANGOHUD_CONFIG=read_cfg,preset=3 mangohud %command%");
        let text = set_hud(&text, "fps_limit", Some("60"));
        assert_eq!((hud(&text, "preset").as_deref(), hud(&text, "fps_limit").as_deref()), (Some("3"), Some("60")));
        let text = set_hud(&set_hud(&text, "preset", None), "fps_limit", None);
        assert_eq!(text, "mangohud %command%");
        let own = "MANGOHUD_CONFIG=\"cpu_temp,position=top left\" mangohud %command%";
        assert_eq!(set_hud(&set_hud(own, "frame_timing", Some("0")), "frame_timing", None), own);
        assert_eq!(hud(own, "cpu_temp").as_deref(), Some(""));
        assert_eq!(set_mangohud(&text, false), "");
    }
}
