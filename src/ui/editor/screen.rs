//! The page for Gamescope, ScopeBuddy and MangoHud. Every control reads the launch options and
//! writes them back, so the command under the page always shows the result.

use super::*;
use crate::options::overlay::{self, Part};
use gpui_component::Disableable as _;

/// The fields of the page: a name, an example, how to read one and how to write it.
type Field = (&'static str, &'static str, fn(&str) -> String, fn(&str, &str) -> Option<String>);

const NESTED: usize = 0;
const OUTPUT: usize = 1;
const FPS: usize = 2;
const SHARPNESS: usize = 3;
const HUD_FPS: usize = 4;

pub(super) const FIELDS: [Field; 5] = [
    ("gamescope_game_resolution", "1920x1080", |text| overlay::size(text, Part::Nested), |text, value| overlay::set_size(text, Part::Nested, value)),
    ("gamescope_output_resolution", "2560x1440", |text| overlay::size(text, Part::Output), |text, value| overlay::set_size(text, Part::Output, value)),
    ("gamescope_fps_limit", "60", |text| flag(text, "--nested-refresh"), |text, value| {
        in_range(value, 1, 1000).map(|value| overlay::set_flag(text, "--nested-refresh", value))
    }),
    ("sharpness", "0–20", |text| flag(text, "--sharpness"), |text, value| in_range(value, 0, 20).map(|value| overlay::set_flag(text, "--sharpness", value))),
    ("fps_limit", "60", |text| overlay::hud(text, "fps_limit").unwrap_or_default(), |text, value| {
        in_range(value, 0, 1000).map(|value| overlay::set_hud(text, "fps_limit", value))
    }),
];

fn flag(options: &str, name: &str) -> String {
    overlay::flag(options, name).unwrap_or_default()
}

/// The value to write, where an empty field removes it; nothing for a text that is not in the range.
fn in_range(value: &str, least: u32, most: u32) -> Option<Option<&str>> {
    let value = value.trim();
    match value.is_empty() {
        true => Some(None),
        false => overlay::number(value, least, most).then_some(Some(value)),
    }
}

impl Manager {
    /// Puts one field in the draft. No field is changed, so the cursor stays where the user types.
    pub(super) fn read_field(&mut self, nth: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(value) = self.editor.as_ref().map(|editor| editor.fields[nth].read(cx).value().to_string()) else {
            return;
        };
        if let Some(text) = FIELDS[nth].3(&self.draft(cx), &value) {
            self.launch_input.update(cx, |state, cx| state.set_value(text, window, cx));
        }
        cx.notify();
    }

    pub(super) fn screen_page(&self, editor: &Editor, draft: &str, p: Palette, cx: &mut Context<Self>) -> Div {
        // A pill or a switch that rewrites the draft.
        let press = |pill: gpui::Stateful<Div>, cx: &mut Context<Self>, change: Box<dyn Fn(&str) -> String>| {
            pill.on_click(cx.listener(move |this, _, window, cx| {
                let text = change(&this.draft(cx));
                this.set_draft(text, window, cx);
            }))
        };
        let switch = |id: &'static str, on: bool, cx: &mut Context<Self>, change: Box<dyn Fn(&str) -> String>| {
            Switch::new(id).checked(on).on_click(cx.listener(move |this, _: &bool, window, cx| {
                let text = change(&this.draft(cx));
                this.set_draft(text, window, cx);
            }))
        };
        let field = |nth: usize, note: Option<&'static str>| {
            let (word, _, _, write) = FIELDS[nth];
            let input = &editor.fields[nth];
            let wrong = write(draft, &input.read(cx).value()).is_none();
            let label = div()
                .child(t(word))
                .children(note.filter(|_| !wrong).map(|note| hint(t(note), p)))
                .when(wrong, |label| label.child(hint(t("value_unused"), p).text_color(p.warning)));
            setting_row(label, div().w(px(200.)).child(Input::new(input).h(px(30.)).rounded(px(8.)).bg(p.field)), p)
        };
        let fields = [field(NESTED, None), field(OUTPUT, None), field(FPS, None), field(SHARPNESS, Some("sharpness_hint"))];
        let hud_fps = field(HUD_FPS, None);

        let scope = overlay::scope(draft);
        let programs = [(t("setting_off"), None), ("Gamescope", Some("gamescope")), ("ScopeBuddy", Some("scopebuddy"))];
        let programs = chips().justify_end().children(programs.map(|(word, program)| {
            let on = scope == program;
            let (ready, note) = program.map_or((true, None), |program| self.readiness(program, on));
            let note = note.or_else(|| (word == "Gamescope").then(|| t("what_gamescope").into()));
            pill(word, word, look(on), ready, p)
                .when_some(note, |b, note| b.tooltip(move |window, cx| Tooltip::new(note.clone()).build(window, cx)))
                .when(ready, |b| press(b, cx, Box::new(move |text| overlay::set_scope(text, program))))
        }));

        let filter = overlay::flag(draft, "--filter");
        let filters = [(t("setting_default"), None), ("FSR", Some("fsr")), ("NIS", Some("nis"))];
        let filters = chips().children(filters.into_iter().enumerate().map(|(nth, (word, value))| {
            let pill = pill(("filter", nth), word, look(filter.as_deref() == value), true, p);
            press(pill, cx, Box::new(move |text| overlay::set_flag(text, "--filter", value)))
        }));
        let flags = [("window_fullscreen", "--fullscreen"), ("adaptive_sync", "--adaptive-sync"), ("HDR", "--hdr-enabled")];
        let flags = flags.map(|(word, name)| {
            let on = overlay::has_flag(draft, name);
            let word = if word == "HDR" { word } else { t(word) };
            let control = switch(name, on, cx, Box::new(move |text| overlay::set_flag(text, name, (!on).then_some(""))));
            setting_row(word, control, p)
        });
        let adaptive: Vec<_> = match scope {
            Some("scopebuddy") => overlay::ADAPTIVE
                .iter()
                .map(|(word, option)| {
                    let control = switch(option, options::has(draft, option), cx, Box::new(move |text| options::toggle(text, option)));
                    setting_row(t(word), control, p)
                })
                .collect(),
            _ => Vec::new(),
        };

        let hud = overlay::mangohud(draft);
        let (ready, note) = self.readiness("mangohud", hud);
        let hud_label = div().child("MangoHud").child(hint(note.unwrap_or_else(|| t("mangohud").into()), p));
        let hud_switch: AnyElement = match ready {
            true => switch("mangohud", hud, cx, Box::new(move |text| overlay::set_mangohud(text, !hud))).into_any_element(),
            false => Switch::new("mangohud").checked(false).disabled(true).into_any_element(),
        };
        let choice = |key: &'static str, values: &[(&'static str, Option<&'static str>)], cx: &mut Context<Self>| {
            let now = overlay::hud(draft, key);
            chips().children(values.iter().enumerate().map(|(nth, &(word, value))| {
                let pill = pill((key, nth), word, look(now.as_deref() == value), true, p);
                press(pill, cx, Box::new(move |text| overlay::set_hud(text, key, value)))
            }))
        };
        let presets = [(t("setting_default"), None), ("0", Some("0")), ("1", Some("1")), ("2", Some("2")), ("3", Some("3")), ("4", Some("4"))];
        let presets = choice("preset", &presets, cx);
        let graph = [(t("setting_default"), None), (t("setting_on"), Some("1")), (t("setting_off"), Some("0"))];
        let graph = choice("frame_timing", &graph, cx);

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(hint(t("screen_hint"), p))
            .child(card(p).child(setting_row(t("run_inside"), programs, p)).when(scope.is_some(), |list| {
                list.children(adaptive).children(fields).child(setting_row(t("upscaling"), filters, p)).children(flags)
            }))
            .child(card(p).child(setting_row(hud_label, hud_switch, p)).when(hud, |list| {
                list.child(setting_row(div().child(t("mangohud_preset")).child(hint(t("mangohud_preset_hint"), p)), presets, p))
                    .child(setting_row(t("frame_timing"), graph, p))
                    // Gamescope has its own limit above, and does not take the one of MangoHud.
                    .when(scope.is_none(), |list| list.child(hud_fps))
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_reads_what_it_wrote_and_refuses_the_rest() {
        let start = overlay::set_mangohud(&overlay::set_scope("-novid", Some("gamescope")), true);
        for (nth, good, bad) in [(NESTED, "1280x720", "12a"), (OUTPUT, "2560x1440", "x"), (FPS, "60", "0"), (SHARPNESS, "5", "21"), (HUD_FPS, "144", "-1")] {
            let (_, _, read, write) = FIELDS[nth];
            let text = write(&start, good).unwrap();
            assert_eq!(read(&text), good);
            assert!(text.ends_with("%command% -novid"), "{text}");
            assert_eq!(write(&text, bad), None);
            assert_eq!(read(&write(&text, "").unwrap()), "");
        }
    }
}
