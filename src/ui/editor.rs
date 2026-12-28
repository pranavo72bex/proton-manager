//! The panel of one game, or of the selected ones: launch options, OptiScaler, frame generation and,
//! for Lutris, the settings of Wine.

use serde_json::Value;

use super::*;
use crate::{
    cleanup,
    history::{self, Snapshot},
    lsfg::{self, Choice, Profile},
    lutris::{SWITCHES, TEXTS},
    options,
    system::Fit,
};

mod players;
mod screen;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Options,
    /// Gamescope, ScopeBuddy and MangoHud.
    Screen,
    OptiScaler,
    Frames,
    Wine,
    Profiles,
    ProtonDb,
    Help,
}

const WINDOW_MODES: [(&str, &str); 3] =
    [("window_fullscreen", "-f"), ("window_windowed", "-w"), ("window_borderless", "-b")];

pub(super) struct Editor {
    app_id: u32,
    page: Page,
    search: Entity<InputState>,
    /// The words of the launch options before and after the command.
    custom: [Entity<InputState>; 2],
    /// The game's programs; `None` while they are looked for.
    programs: Option<Vec<PathBuf>>,
    program: Option<PathBuf>,
    dll: &'static str,
    receipt: Option<optiscaler::Receipt>,
    profiles: Vec<Profile>,
    /// The game's Lutris settings with the edits that are not saved yet.
    settings: Value,
    texts: Vec<Entity<InputState>>,
    /// The version of the recommended setup, once the user asked for it; Save applies it.
    recommended: Option<Option<String>>,
    /// The newest Proton log with its known errors; `None` while it is read.
    log: Option<Option<help::Log>>,
    working: Option<Setup>,
    /// The setups from before earlier changes, the newest first.
    snapshots: Vec<Snapshot>,
    /// The setups that the user gave a name.
    saved: Vec<crate::profiles::Profile>,
    profile_name: Entity<InputState>,
    /// The profile that gets the name in the field.
    renaming: Option<String>,
    /// The fields of the page for Gamescope and MangoHud.
    fields: [Entity<InputState>; 5],
    /// The options that the game's Proton version never reads.
    unknown: Vec<&'static str>,
    can_replace: bool,
    log_scroll: gpui::UniformListScrollHandle,
    /// The user wanted to leave with unsaved changes, and is asked what to do with them.
    pub(super) leaving: bool,
}

impl Editor {
    fn choose_program(&mut self, program: Option<PathBuf>) {
        let folder = program.as_deref().and_then(Path::parent);
        self.receipt = folder.and_then(optiscaler::receipt);
        self.dll = folder.and_then(optiscaler::free_proxy).unwrap_or(optiscaler::PROXIES[0]);
        self.program = program;
    }

    fn program_name(&self) -> Option<String> {
        self.program.as_deref().map(proton::folder_name)
    }
}

/// What Lutris holds for a DLL that the game's folder replaces.
fn lutris_override(game: &Game, dll: &str, on: bool) -> Value {
    let mut overrides = game.settings["wine"]["overrides"].as_object().cloned().unwrap_or_default();
    if on {
        overrides.insert(dll.into(), "n,b".into());
    } else {
        overrides.remove(dll);
    }
    if overrides.is_empty() { Value::Null } else { overrides.into() }
}

/// False for a game made for Linux, as far as that can be seen.
fn runs_in_proton(game: &Game) -> bool {
    !game.fixed_tool && game.tool.as_ref().map_or_else(|| game.prefix.is_dir(), |tool| !tool.starts_with("steamlinuxruntime"))
}

/// The change to the recommended version, for a game that needs one.
fn new_tool(game: &Game, recommended: &Option<Option<String>>) -> Option<Change> {
    let tool = recommended.clone().flatten()?;
    (runs_in_proton(game) && game.tool.as_ref() != Some(&tool)).then(|| Change::Tool(game.app_id, Some(tool)))
}

fn hint(word: impl Into<SharedString>, p: Palette) -> Div {
    div().text_size(px(12.)).text_color(p.muted).child(word.into())
}

fn chips() -> Div {
    div().flex().flex_wrap().gap_2()
}

fn look(on: bool) -> Look {
    if on { Look::Main } else { Look::Plain }
}

impl Manager {
    fn start_editor(&mut self, app_id: u32, options: Option<String>, settings: Value, window: &mut Window, cx: &mut Context<Self>) {
        self.notice = None;
        self.confirming = None;
        let value = options.unwrap_or_default();
        self.launch_input.update(cx, |state, cx| {
            state.set_value(value, window, cx);
            state.focus(window, cx);
        });
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(t("search_options")));
        cx.subscribe(&search, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        let custom = ["mangohud", "-novid"].map(|example| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder(example));
            cx.subscribe_in(&input, window, |this, _, event, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.read_custom(window, cx);
                }
            })
            .detach();
            input
        });
        let texts = TEXTS.map(|(_, key, example)| {
            let value = lutris::scalar(&settings["system"][key]);
            cx.new(|cx| InputState::new(window, cx).placeholder(example).default_value(value))
        });
        let fields = std::array::from_fn(|nth| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder(screen::FIELDS[nth].1));
            cx.subscribe_in(&input, window, move |this, _, event, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.read_field(nth, window, cx);
                }
            })
            .detach();
            input
        });
        let profile_name = cx.new(|cx| InputState::new(window, cx).placeholder(t("profile_name")));
        cx.subscribe(&profile_name, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        self.editor = Some(Editor {
            app_id,
            page: Page::Options,
            search,
            custom,
            programs: None,
            program: None,
            dll: optiscaler::PROXIES[0],
            receipt: None,
            profiles: Vec::new(),
            settings,
            texts: texts.into(),
            recommended: None,
            log: None,
            working: None,
            snapshots: Vec::new(),
            saved: Vec::new(),
            profile_name,
            renaming: None,
            fields,
            unknown: Vec::new(),
            can_replace: false,
            log_scroll: gpui::UniformListScrollHandle::new(),
            leaving: false,
        });
        self.show_custom(window, cx);
        cx.notify();
    }

    /// Edits the launch options of all selected games together.
    pub(super) fn open_bulk_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let common = self.common_options().flatten();
        self.start_editor(BULK_APP, common, Value::Null, window, cx);
    }

    fn selected_games(&self) -> impl Iterator<Item = &Game> {
        self.games.iter().filter(|game| self.selected.contains(&game.app_id))
    }

    /// The launch options that all selected games share; `None` when they differ.
    fn common_options(&self) -> Option<Option<String>> {
        let mut all = self.selected_games().map(|game| &game.launch_options);
        let first = all.next()?;
        all.all(|options| options == first).then(|| first.clone())
    }

    pub(super) fn open_editor(&mut self, game: &Game, window: &mut Window, cx: &mut Context<Self>) {
        self.start_editor(game.app_id, game.launch_options.clone(), game.settings.clone(), window, cx);
        self.read_profiles();
        let folder = self.tool_of(game).and_then(|tool| self.tool_names.iter().find(|(_, name)| *name == tool));
        let unknown = folder.map(|(path, _)| crate::folders::unknown_options(path)).unwrap_or_default();
        if let Some(editor) = &mut self.editor {
            editor.unknown = unknown;
        }

        let (app_id, folder, program) = (game.app_id, game.folder.clone(), game.program.clone());
        let found = cx.background_spawn(async move {
            // The start folder of a non-Steam game can be anything, even the home folder.
            let folder = program.as_deref().and_then(Path::parent).unwrap_or(&folder);
            let mut programs = optiscaler::programs(folder);
            if let Some(program) = program
                && !programs.contains(&program)
                && optiscaler::is_program(&program).unwrap_or(false)
            {
                programs.push(program);
            }
            let known = programs.iter().position(|path| path.parent().is_some_and(|dir| optiscaler::receipt(dir).is_some()));
            (known.unwrap_or(0), programs)
        });
        cx.spawn(async move |this, cx| {
            let (chosen, programs) = found.await;
            this.update(cx, |this, cx| {
                if let Some(editor) = this.editor.as_mut().filter(|editor| editor.app_id == app_id) {
                    editor.choose_program(programs.get(chosen).cloned());
                    editor.programs = Some(programs);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        if !self.settings.advanced {
            self.open_page(Page::Help, window, cx);
        }
        cx.notify();
    }

    fn draft(&self, cx: &Context<Self>) -> String {
        self.launch_input.read(cx).value().to_string()
    }

    fn set_draft(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.launch_input.update(cx, |state, cx| state.set_value(text, window, cx));
        self.show_custom(window, cx);
        cx.notify();
    }

    /// Shows the draft in the fields that hold a part of it.
    pub(super) fn show_custom(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.draft(cx);
        let (_, before, after) = options::parts(&draft);
        if let Some(editor) = &self.editor {
            for (input, text) in editor.custom.iter().zip([before, after]) {
                input.update(cx, |state, cx| state.set_value(text, window, cx));
            }
            for (input, (_, _, read, _)) in editor.fields.iter().zip(screen::FIELDS) {
                input.update(cx, |state, cx| state.set_value(read(&draft), window, cx));
            }
        }
    }

    /// Puts the fields before and after the command in the draft. The fields stay as
    /// they are, so that the cursor does not move while the user types.
    fn read_custom(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &self.editor else {
            return;
        };
        let [before, after] = [0, 1].map(|nth: usize| editor.custom[nth].read(cx).value().to_string());
        if let Some(text) = options::with_custom(&self.draft(cx), &before, &after) {
            self.launch_input.update(cx, |state, cx| state.set_value(text, window, cx));
        }
        cx.notify();
    }

    fn read_profiles(&mut self) {
        let Some(path) = self.launcher.as_ref().and_then(lsfg::config_path) else {
            return;
        };
        match (lsfg::load(&path), &mut self.editor) {
            (Ok(profiles), Some(editor)) => editor.profiles = profiles,
            (Err(e), _) => self.fail("lsfg_failed", e),
            _ => {}
        }
    }

    fn store_profile(&mut self, profile: &Profile, cx: &mut Context<Self>) -> bool {
        let Some(path) = self.launcher.as_ref().and_then(lsfg::config_path) else {
            return false;
        };
        let stored = lsfg::store(&path, profile);
        let done = stored.is_ok();
        match stored {
            Ok(()) => self.read_profiles(),
            Err(e) => self.fail("lsfg_failed", e),
        }
        cx.notify();
        done
    }

    /// What Save would write for the panel as it is now.
    fn editor_changes(&self, cx: &Context<Self>) -> Vec<Change> {
        let Some(editor) = self.editor.as_ref().filter(|editor| self.can_save(editor, cx)) else {
            return Vec::new();
        };
        let options = Some(self.draft(cx).trim().to_string()).filter(|text| !text.is_empty());
        let mut changes = Vec::new();
        for game in self.games.iter().filter(|game| match editor.app_id {
            BULK_APP => self.selected.contains(&game.app_id),
            id => game.app_id == id,
        }) {
            // Spaces around the saved text are no edit of the user.
            if options.as_deref() != game.launch_options.as_deref().map(str::trim).filter(|text| !text.is_empty()) {
                changes.push(Change::LaunchOptions(game.app_id, options.clone()));
            }
            changes.extend(new_tool(game, &editor.recommended));
            if editor.app_id == BULK_APP || !self.is_lutris() {
                continue;
            }
            let mut settings = editor.settings.clone();
            for ((_, key, _), input) in TEXTS.iter().zip(&editor.texts) {
                let text = input.read(cx).value().trim().to_string();
                if text != lutris::scalar(&game.settings["system"][key]) {
                    lutris::put(&mut settings, "system", key, &if text.is_empty() { Value::Null } else { text.into() });
                }
            }
            for (section, key) in lutris::setting_keys() {
                if settings[section][key] != game.settings[section][key] {
                    changes.push(Change::Setting(game.app_id, section, key, settings[section][key].clone()));
                }
            }
        }
        changes
    }

    /// An untouched panel must not erase options that differ between the selected games.
    fn can_save(&self, editor: &Editor, cx: &Context<Self>) -> bool {
        let differ = editor.app_id == BULK_APP && self.common_options().is_none();
        !differ || !self.draft(cx).trim().is_empty() || editor.recommended.is_some()
    }

    /// Closes the panel, or first asks what to do with changes that are not saved.
    pub(super) fn leave_editor(&mut self, cx: &mut Context<Self>) {
        let unsaved = !self.editor_changes(cx).is_empty();
        match &mut self.editor {
            Some(editor) if unsaved => editor.leaving = true,
            _ => self.editor = None,
        }
        cx.notify();
    }

    /// Saves what the panel changed.
    fn save_editor(&mut self, cx: &mut Context<Self>) {
        let changes = self.editor_changes(cx);
        let (Some(editor), Some(launcher)) = (self.editor.take(), self.launcher.clone()) else {
            return;
        };
        let mut ids: Vec<u32> = changes
            .iter()
            .filter_map(|change| match change {
                Change::Tool(id, _) | Change::LaunchOptions(id, _) => Some(*id),
                _ => None,
            })
            .collect();
        ids.dedup();
        let text = match editor.app_id {
            BULK_APP => {
                self.selected.clear();
                format!("{}: {}", t("games_updated"), ids.len())
            }
            _ => t("launch_options_saved").into(),
        };
        if !ids.is_empty() {
            self.remember_setups(&ids);
        }
        self.change(&launcher, changes, Some(text), cx);
        cx.notify();
    }

    fn open_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        // Another page can have changed the draft, and typing there refreshes no field.
        self.show_custom(window, cx);
        if let Some(editor) = &mut self.editor {
            editor.page = page;
        }
        match page {
            Page::Help => self.read_help(cx),
            Page::Profiles => self.read_saved(),
            Page::ProtonDb => self.read_community(cx),
            _ => {}
        }
        if page == Page::OptiScaler && self.scaler.is_none() {
            let net = self.net();
            let release = cx.background_spawn(async move { optiscaler::latest(&net) });
            cx.spawn(async move |this, cx| {
                let release = release.await;
                this.update(cx, |this, cx| {
                    match release {
                        Ok(release) => this.scaler = Some(release),
                        Err(e) => this.fail("optiscaler_failed", e),
                    }
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        cx.notify();
    }

    fn read_help(&mut self, cx: &mut Context<Self>) {
        let Some(launcher) = self.launcher.clone() else {
            return;
        };
        let Some(editor) = &mut self.editor else {
            return;
        };
        let app_id = editor.app_id;
        editor.working = help::working(&launcher, app_id);
        editor.can_replace = self.games.iter().find(|game| game.app_id == app_id).is_some_and(|game| cleanup::can_replace(game, &self.games));
        match history::snapshots(&launcher, app_id) {
            Ok(snapshots) => editor.snapshots = snapshots,
            Err(e) => self.fail("read_failed", e),
        }
        if launcher.kind != Kind::Steam {
            return;
        }
        let read = cx.background_spawn(async move {
            help::log(&launcher, app_id).map(help::read_log).transpose()
        });
        cx.spawn(async move |this, cx| {
            let read = read.await;
            this.update(cx, |this, cx| {
                let Some(editor) = this.editor.as_mut().filter(|editor| editor.app_id == app_id) else {
                    return;
                };
                match read {
                    Ok(log) => editor.log = Some(log),
                    Err(e) => this.fail("read_failed", e),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Puts the setup for this computer in the panel; Save applies it.
    fn recommend(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let choices = self.tool_choices();
        let names = choices.iter().filter_map(|(_, tool)| tool.as_deref());
        let tool = system::best_build(names).map(str::to_owned);
        let mut text = self.system.recommended().iter().fold(String::new(), |text, option| options::toggle(&text, option));
        let steam = self.is_steam();
        let Some(editor) = &mut self.editor else {
            return;
        };
        editor.recommended = Some(tool.clone());
        // OptiScaler in the game's folder does not load without its own option.
        if let Some(receipt) = editor.receipt.as_ref().filter(|_| steam) {
            text = options::override_dll(&text, &receipt.dll, true);
        }
        let tool = match editor.app_id {
            BULK_APP => tool,
            id => tool.filter(|_| self.games.iter().any(|game| game.app_id == id && runs_in_proton(game))),
        };
        let mut words = format!("{}: {}", t("recommended_ready"), tool.as_deref().unwrap_or(t("version_unchanged")));
        // Other options are in the field above.
        if text.is_empty() {
            words = format!("{words} · {}", t("no_launch_options"));
        }
        self.say(words);
        self.set_draft(text, window, cx);
    }

    /// The setup that is saved for the game now.
    fn saved_setup(&self, app_id: u32) -> Option<Setup> {
        let game = self.games.iter().find(|game| game.app_id == app_id)?;
        Some(Setup { tool: game.tool.clone(), options: game.launch_options.clone() })
    }

    fn mark_working(&mut self, cx: &mut Context<Self>) {
        let (Some(editor), Some(launcher)) = (&self.editor, &self.launcher) else {
            return;
        };
        let Some(setup) = self.saved_setup(editor.app_id) else {
            return;
        };
        match help::remember(launcher, vec![(editor.app_id, setup)], true) {
            Ok(()) => self.say(t("setup_marked").into()),
            Err(e) => self.fail("setup_failed", e),
        }
        self.read_help(cx);
        cx.notify();
    }

    fn go_back(&mut self, setup: Setup, cx: &mut Context<Self>) {
        let (Some(editor), Some(launcher)) = (self.editor.take(), self.launcher.clone()) else {
            return;
        };
        let id = editor.app_id;
        let mut changes = vec![Change::LaunchOptions(id, setup.options)];
        if self.games.iter().any(|game| game.app_id == id && !game.fixed_tool && game.tool != setup.tool) {
            changes.push(Change::Tool(id, setup.tool));
        }
        self.change(&launcher, changes, Some(t("setup_restored").into()), cx);
        cx.notify();
    }

    fn restore(&mut self, snapshot: &Snapshot, done: String, cx: &mut Context<Self>) {
        let (Some(editor), Some(launcher)) = (self.editor.take(), self.launcher.clone()) else {
            return;
        };
        if let Some(game) = self.games.iter().find(|game| game.app_id == editor.app_id) {
            let changes = snapshot.changes(&launcher, game);
            self.change(&launcher, changes, Some(done), cx);
        }
        cx.notify();
    }

    fn reset_prefix(&mut self, prefix: PathBuf, cx: &mut Context<Self>) {
        if !self.tidying && self.confirmed(&prefix, cx) {
            self.tidy(move || cleanup::reset(&prefix), |this, ()| this.say(t("prefix_was_reset").into()), cx);
        }
    }

    fn restore_backup(&mut self, backup: PathBuf, prefix: PathBuf, cx: &mut Context<Self>) {
        if !self.tidying && self.confirmed(&backup, cx) {
            self.tidy(move || cleanup::restore(&backup, &prefix), |this, ()| this.say(t("backup_restored").into()), cx);
        }
    }

    /// Installs, updates or removes OptiScaler, and tells Wine to load it or not.
    fn change_optiscaler(&mut self, remove: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(editor), Some(launcher)) = (&self.editor, self.launcher.clone()) else {
            return;
        };
        let Some(folder) = editor.program.as_deref().and_then(Path::parent).map(Path::to_owned) else {
            return;
        };
        if self.scaling.is_some() || (!remove && self.scaler.is_none()) {
            return;
        }
        let (app_id, dll, release, net) = (editor.app_id, editor.dll, self.scaler.clone(), self.net());
        let progress = Arc::<Progress>::default();
        self.scaling = Some(progress.clone());
        self.notice = None;
        let work = cx.background_spawn(async move {
            match release {
                Some(release) if !remove => optiscaler::download(&release, &net, &progress)
                    .and_then(|archive| optiscaler::install(&folder, dll, &release.version, archive)),
                _ => optiscaler::remove(&folder),
            }
        });
        self.redraw_while(|this| this.scaling.is_some(), cx);
        cx.spawn_in(window, async move |this, cx| {
            let result = work.await;
            this.update_in(cx, |this, window, cx| {
                this.scaling = None;
                match result {
                    Ok(receipt) => this.override_dll(&launcher, app_id, &receipt.dll, !remove, window, cx),
                    Err(e) => this.fail("optiscaler_failed", e),
                }
                if let Some(editor) = &mut this.editor {
                    editor.choose_program(editor.program.clone());
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Shows the progress of a background job until it ends.
    fn redraw_while(&self, busy: fn(&Self) -> bool, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(250)).await;
                let busy = this.update(cx, |this, cx| {
                    cx.notify();
                    busy(this)
                });
                if !busy.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    /// True when an option can be turned on, or off again; else what is missing.
    fn readiness(&self, option: &str, on: bool) -> (bool, Option<String>) {
        if self.system.fit(option) != Fit::NotInstalled {
            return (true, None);
        }
        // A sandboxed launcher brings its own programs.
        if self.launcher.as_ref().is_some_and(|launcher| launcher.id.ends_with("-flatpak") || launcher.id.ends_with("-snap")) {
            return (true, Some(t("cannot_check").into()));
        }
        let install = self.system.install_wrapper(option).unwrap_or_default();
        (on, Some(format!("{} {install}", t("not_installed")).trim_end().into()))
    }

    fn override_dll(
        &mut self,
        launcher: &Launcher,
        app_id: u32,
        dll: &str,
        on: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The user can look at another launcher by now.
        let same = self.launcher.as_ref() == Some(launcher);
        let games = if same { Ok(self.games.clone()) } else { proton::library(launcher) };
        let games = match games {
            Ok(games) => games,
            Err(e) => return self.fail("save_failed", e),
        };
        let Some(game) = games.iter().find(|game| game.app_id == app_id) else {
            return;
        };
        let change = if launcher.kind == Kind::Lutris {
            // Lutris sets the variable from this, whatever the environment says.
            Change::Setting(app_id, "wine", "overrides", lutris_override(game, dll, on))
        } else {
            let options = options::override_dll(game.launch_options.as_deref().unwrap_or_default(), dll, on);
            if same && self.editor.as_ref().is_some_and(|editor| editor.app_id == app_id) {
                let draft = options::override_dll(&self.draft(cx), dll, on);
                self.set_draft(draft, window, cx);
            }
            Change::LaunchOptions(app_id, Some(options).filter(|text| !text.is_empty()))
        };
        let done = format!("OptiScaler: {}", t(if on { "installed" } else { "uninstalled" }));
        self.change(launcher, vec![change], Some(done), cx);
    }

    fn options_page(&self, editor: &Editor, draft: &str, p: Palette, cx: &mut Context<Self>) -> Div {
        let wanted = editor.search.read(cx).value().trim().to_lowercase();
        let mut page = div().flex().flex_col().gap_2().when(wanted.is_empty(), |page| {
            page.child(
                div().flex().items_center().gap_3().child(div().flex_1().min_w_0().child(hint(t("recommended_hint"), p))).child(
                    pill("recommended", t("recommended"), Look::Plain, true, p)
                        .on_click(cx.listener(|this, _, window, cx| this.recommend(window, cx))),
                ),
            )
        });
        let mut nth = 0_usize;
        let mut empty = true;
        for (group, entries) in options::CATALOG {
            let mut row = chips();
            let mut any = false;
            for (name, option) in entries {
                nth += 1;
                let all = format!("{name} {option} {} {}", t(group), t(option)).to_lowercase();
                if !wanted.split_whitespace().all(|word| all.contains(word)) {
                    continue;
                }
                let on = options::has(draft, option);
                // An option that is set stays, so that it can be taken off.
                if !on && (self.system.fit(option) == Fit::OtherGpu || editor.unknown.contains(option)) {
                    continue;
                }
                any = true;
                let (ready, note) = self.readiness(option, on);
                let words = [Some(t(option).to_owned()), Some((*option).to_owned()), note].into_iter().flatten().collect::<Vec<_>>().join("\n");
                row = row.child(
                    pill(("option", nth), *name, look(on), ready, p)
                        .tooltip(move |window, cx| Tooltip::new(words.clone()).build(window, cx))
                        .when(ready, |b| b.on_click(cx.listener(move |this, _, window, cx| {
                            let text = options::toggle(&this.draft(cx), option);
                            this.set_draft(text, window, cx);
                        }))),
                );
            }
            if any {
                empty = false;
                page = page.child(hint(t(group), p)).child(row);
            }
        }
        page.when(empty, |page| page.child(hint(t("no_options"), p)))
            .when(!editor.unknown.is_empty(), |page| page.child(hint(t("options_hidden"), p)))
    }

    fn program_rows(&self, editor: &Editor, p: Palette, cx: &mut Context<Self>) -> Div {
        let programs = editor.programs.iter().flatten().take(6).enumerate();
        chips().children(programs.map(|(nth, path)| {
            let (chosen, whole) = (editor.program.as_ref() == Some(path), SharedString::from(path.display().to_string()));
            let path = path.clone();
            pill(("program", nth), proton::folder_name(&path), look(chosen), true, p)
                .tooltip(move |window, cx| Tooltip::new(whole.clone()).build(window, cx))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(editor) = &mut this.editor {
                        editor.choose_program(Some(path.clone()));
                    }
                    cx.notify();
                }))
        }))
    }

    fn optiscaler_page(&self, editor: &Editor, p: Palette, cx: &mut Context<Self>) -> Div {
        let page = div().flex().flex_col().gap_3().child(hint(t("optiscaler_hint"), p));
        let Some(programs) = &editor.programs else {
            return page.child(hint(t("waiting"), p));
        };
        if programs.is_empty() {
            return page.child(hint(t("no_program"), p));
        }
        let busy = self.scaling.as_ref();
        let newest = self.scaler.as_ref().map(|release| release.version.clone());
        let old = editor.receipt.as_ref();
        let status = match (old, &newest) {
            (Some(old), Some(new)) if old.version != *new => format!("{} ({}.dll) → {new}", old.version, old.dll),
            (Some(old), _) => format!("{} {} ({}.dll)", t("installed"), old.version, old.dll),
            (None, new) => format!("{} · {}", t("not_installed"), new.as_deref().unwrap_or("…")),
        };
        let current = old.is_some_and(|old| Some(&old.version) == newest.as_ref());
        let ready = busy.is_none() && newest.is_some() && !current;
        page.child(hint(t("program"), p))
            .child(self.program_rows(editor, p, cx))
            .when(old.is_none(), |page| {
                page.child(hint(t("optiscaler_dll"), p)).child(chips().children(optiscaler::PROXIES.map(|dll| {
                    pill(("proxy", dll.as_ptr() as usize), format!("{dll}.dll"), look(editor.dll == dll), true, p).on_click(
                        cx.listener(move |this, _, _, cx| {
                            if let Some(editor) = &mut this.editor {
                                editor.dll = dll;
                            }
                            cx.notify();
                        }),
                    )
                })))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().child(match busy {
                        Some(progress) if progress.is_retrying() => t("retrying").into(),
                        Some(progress) => format!("{} {:.0}%", t("installing"), progress.fraction() * 100.),
                        None => status,
                    }))
                    .when(old.is_some(), |row| {
                        row.child(pill("scaler-remove", t("uninstall"), Look::Danger, busy.is_none(), p).when(
                            busy.is_none(),
                            |b| b.on_click(cx.listener(|this, _, window, cx| this.change_optiscaler(true, window, cx))),
                        ))
                    })
                    .when(!current, |row| {
                        let word = t(if old.is_some() { "update" } else { "install" });
                        row.child(pill("scaler-install", word, Look::Main, ready, p).when(ready, |b| {
                            b.on_click(cx.listener(|this, _, window, cx| this.change_optiscaler(false, window, cx)))
                        }))
                    }),
            )
    }

    fn frames_page(&self, editor: &Editor, draft: &str, p: Palette, cx: &mut Context<Self>) -> Div {
        let choice = lsfg::choice(draft);
        let program = editor.program_name();
        let automatic = editor.profiles.iter().find(|profile| {
            program.as_ref().is_some_and(|name| profile.programs.iter().any(|other| other.eq_ignore_ascii_case(name)))
        });
        let option = |id: usize, word: String, this: Choice, cx: &mut Context<Self>| {
            pill(("frames", id), word, look(choice == this), true, p).on_click(cx.listener(move |manager, _, window, cx| {
                let text = lsfg::choose(&manager.draft(cx), &this);
                manager.set_draft(text, window, cx);
            }))
        };
        let matched = automatic.map_or(t("lsfg_no_match"), |profile| &profile.name);
        let mut choices = chips()
            .child(option(0, format!("{} ({matched})", t("lsfg_automatic")), Choice::Automatic, cx))
            .child(option(1, t("lsfg_off").into(), Choice::Off, cx));
        for (nth, profile) in editor.profiles.iter().enumerate() {
            choices = choices.child(option(nth + 2, profile.name.clone(), Choice::Profile(profile.name.clone()), cx));
        }
        let chosen = match &choice {
            Choice::Automatic => automatic,
            Choice::Profile(name) => editor.profiles.iter().find(|profile| profile.name == *name),
            Choice::Off => None,
        };
        let name = self.games.iter().find(|game| game.app_id == editor.app_id).map(|game| lsfg::name_for(&game.name));
        let known = name.as_ref().is_none_or(|name| editor.profiles.iter().any(|profile| profile.name == *name));
        let installed = self.launcher.as_ref().is_some_and(lsfg::is_installed);
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(hint(t("lsfg_hint"), p))
            .when(!installed, |page| {
                page.child(
                    div().flex().items_center().gap_2().child(div().flex_1().child(t("lsfg_missing"))).child(
                        pill("lsfg-site", t("lsfg_install"), Look::Plain, true, p)
                            .on_click(cx.listener(|_, _, _, cx| cx.open_url("https://lsfg-vk.dev/docs/installation/"))),
                    ),
                )
            })
            .child(choices)
            .children(chosen.map(|profile| self.profile_controls(profile, p, cx)))
            .when(!known, |page| {
                page.child(div().flex().child(pill("lsfg-new", t("lsfg_new"), Look::Plain, true, p).on_click(cx.listener(
                    move |this, _, window, cx| {
                        let Some(name) = name.clone() else { return };
                        let profile = Profile {
                            name: name.clone(),
                            programs: program.clone().into_iter().collect(),
                            multiplier: 2,
                            flow_scale: 1.0,
                            performance: false,
                        };
                        if this.store_profile(&profile, cx) {
                            let text = lsfg::choose(&this.draft(cx), &Choice::Profile(name));
                            this.set_draft(text, window, cx);
                        }
                    },
                ))))
            })
    }

    fn profile_controls(&self, profile: &Profile, p: Palette, cx: &mut Context<Self>) -> Div {
        let set = |id: (&'static str, usize), word: String, on: bool, new: Profile, cx: &mut Context<Self>| {
            pill(id, word, look(on), true, p).on_click(cx.listener(move |this, _, _, cx| {
                this.store_profile(&new, cx);
            }))
        };
        let scaled = |step: f64| Profile { flow_scale: (profile.flow_scale + step).clamp(0.1, 1.0), ..profile.clone() };
        let multipliers = [2, 3, 4].map(|multiplier| {
            let new = Profile { multiplier, ..profile.clone() };
            set(("multiplier", multiplier as usize), format!("{multiplier}×"), profile.multiplier == multiplier, new, cx)
        });
        let performance = profile.clone();
        card(p)
            .child(setting_row(t("lsfg_multiplier"), chips().children(multipliers), p))
            .child(setting_row(
                t("lsfg_flow"),
                chips()
                    .items_center()
                    .child(set(("flow", 0), "−".into(), false, scaled(-0.05), cx))
                    .child(format!("{:.0}%", profile.flow_scale * 100.))
                    .child(set(("flow", 1), "+".into(), false, scaled(0.05), cx)),
                p,
            ))
            .child(setting_row(
                t("lsfg_performance"),
                Switch::new("lsfg-performance").checked(profile.performance).on_click(cx.listener(
                    move |this, on: &bool, _, cx| {
                        this.store_profile(&Profile { performance: *on, ..performance.clone() }, cx);
                    },
                )),
                p,
            ))
    }

    fn wine_page(&self, editor: &Editor, p: Palette, cx: &mut Context<Self>) -> Div {
        let choices = |nth: usize, section: &'static str, key: &'static str, values: Vec<(&'static str, Value)>, cx: &mut Context<Self>| {
            let now = &editor.settings[section][key];
            chips().children(values.into_iter().enumerate().map(|(index, (word, value))| {
                pill(("wine", nth * 10 + index), t(word), look(*now == value), true, p).on_click(cx.listener(
                    move |this, _, _, cx| {
                        if let Some(editor) = &mut this.editor {
                            lutris::put(&mut editor.settings, section, key, &value);
                        }
                        cx.notify();
                    },
                ))
            }))
        };
        let switches = SWITCHES.iter().enumerate().map(|(nth, (name, section, key))| {
            let values = vec![("setting_default", Value::Null), ("setting_on", true.into()), ("setting_off", false.into())];
            let word = match *name {
                "DXVK" => explained(name, name, t("what_dxvk")).into_any_element(),
                "VKD3D" => explained(name, name, t("what_vkd3d")).into_any_element(),
                "Gamescope" => explained(name, name, t("what_gamescope")).into_any_element(),
                _ => name.into_any_element(),
            };
            setting_row(word, choices(nth, section, key, values, cx), p)
        });
        let switches: Vec<_> = switches.collect();
        let modes = [("setting_default", Value::Null)].into_iter().chain(WINDOW_MODES.map(|(word, flag)| (word, flag.into())));
        let modes = choices(SWITCHES.len(), "system", "gamescope_window_mode", modes.collect(), cx);
        div().flex().flex_col().gap_3().child(hint(t("wine_hint"), p)).child(
            card(p)
                .children(switches)
                .child(setting_row(t("gamescope_window"), modes, p))
                .children(TEXTS.iter().zip(&editor.texts).map(|((word, _, _), input)| {
                    let field = Input::new(input).h(px(30.)).rounded(px(8.)).bg(p.field);
                    setting_row(t(word), div().w(px(200.)).child(field), p)
                })),
        )
    }

    fn help_page(&self, editor: &Editor, game: &Game, draft: &str, p: Palette, cx: &mut Context<Self>) -> Div {
        const LOG: &str = "PROTON_LOG=1";
        let problems = self.problems.get(&game.app_id).map(|problems| problem_lines(problems)).unwrap_or_default();
        let page = div().flex().flex_col().gap_3().when(!problems.is_empty(), |page| {
            page.child(card(p).p_4().gap_1().children(problems.into_iter().map(|line| div().text_color(p.warning).child(line))))
        });
        let page = if self.is_steam() {
            let on = options::has(draft, LOG);
            let switch = Switch::new("proton-log").checked(on).on_click(cx.listener(|this, _: &bool, window, cx| {
                let text = options::toggle(&this.draft(cx), LOG);
                this.set_draft(text, window, cx);
            }));
            let found = match &editor.log {
                None => div().child(hint(t("waiting"), p)),
                Some(None) => div().child(hint(t("no_log"), p)),
                Some(Some(help::Log { path, causes, lines })) => {
                    let (open, shown, copied) = (path.clone(), lines.clone(), lines.clone());
                    let scroll = &editor.log_scroll;
                    let longest = (0..lines.len()).max_by_key(|nth| lines[*nth].len());
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .when(causes.is_empty(), |list| list.child(hint(t("log_unknown"), p)))
                        .children(causes.iter().map(|(key, library)| {
                            let fix = match *key {
                                "log_prefix" => {
                                    let ready = cleanup::can_back_up(game) && editor.can_replace && !self.tidying;
                                    let (name, prefix) = (game.name.clone(), game.prefix.clone());
                                    Some(pill("fix-prefix", t("fix_prefix"), Look::Main, ready, p).when(ready, |b| {
                                        b.on_click(cx.listener(move |this, _, _, cx| {
                                            let (name, prefix) = (name.clone(), prefix.clone());
                                            // The reset runs only once the backup is whole.
                                            let job = move || cleanup::back_up(&name, &prefix).and_then(|kept| cleanup::reset(&prefix).map(|()| kept));
                                            this.tidy(job, |this, kept| this.say(format!("{}: {}", t("prefix_fixed"), kept.display())), cx);
                                        }))
                                    }))
                                }
                                "log_vulkan" => Some(pill("fix-vulkan", t("system"), Look::Main, true, p).on_click(cx.listener(|this, _, _, cx| {
                                    this.editor = None;
                                    this.view = View::System;
                                    cx.notify();
                                }))),
                                _ => None,
                            };
                            let words = div().flex_1().min_w_0().child(t(key).replace("{}", library));
                            div().flex().items_center().gap_2().text_size(px(13.)).child(words).children(fix)
                        }))
                        .child({
                            let list = uniform_list("log", shown.len(), move |range, _, _| {
                                range.map(|nth| div().h(px(16.)).whitespace_nowrap().child(shown[nth].clone())).collect::<Vec<_>>()
                            })
                            .track_scroll(scroll)
                            .with_width_from_item(longest)
                            .with_horizontal_sizing_behavior(gpui::ListHorizontalSizingBehavior::Unconstrained)
                            .size_full()
                            .p_2()
                            .font_family("monospace")
                            .text_size(px(11.));
                            // Without this wrapper the page around it takes every turn of the wheel.
                            let list = gpui_base::ScrollBounce::new("log-wheel", scroll, list);
                            div().relative().h(px(220.)).rounded(px(8.)).bg(p.field).child(list).vertical_scrollbar(scroll)
                        })
                        .child(hint(t("log_private"), p))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().flex_1().min_w_0().truncate().child(hint(path.display().to_string(), p)))
                                .child(pill("copy-log", t("copy"), Look::Plain, true, p).on_click(cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(copied.join("\n")));
                                    this.say(t("log_copied").into());
                                    cx.notify();
                                })))
                                .child(pill("open-log", t("open_log"), Look::Plain, true, p).on_click(move |_, _, cx| cx.open_with_system(&open))),
                        )
                }
            };
            page.child(card(p).child(setting_row(t("write_log"), switch, p)).child(div().px_4().py_3().child(found)))
        } else {
            page
        };

        let now = self.saved_setup(game.app_id);
        let words = |setup: &Setup| {
            let tool = setup.tool.as_deref().unwrap_or(self.no_tool_label());
            format!("{tool} · {}", setup.options.as_deref().unwrap_or(t("no_launch_options")))
        };
        let same = editor.working.is_some() && editor.working == now;
        let status = match &editor.working {
            Some(_) if same => t("setup_is_working").to_owned(),
            Some(setup) => format!("{}: {}", t("setup_before"), words(setup)),
            None => t("setup_unknown").to_owned(),
        };
        let back = editor.working.clone().filter(|_| !same);
        let setup = div()
            .flex()
            .flex_none()
            .gap_2()
            .child(pill("setup-works", t("setup_works"), Look::Plain, !same, p).when(!same, |b| b.on_click(cx.listener(|this, _, _, cx| this.mark_working(cx)))))
            .children(back.map(|setup| pill("setup-back", t("go_back"), Look::Main, true, p).on_click(cx.listener(move |this, _, _, cx| this.go_back(setup.clone(), cx)))));

        let differs = |snapshot: &&Snapshot| self.launcher.as_ref().is_some_and(|launcher| !snapshot.changes(launcher, game).is_empty());
        let earlier: Vec<_> = editor
            .snapshots
            .iter()
            .filter(differs)
            .enumerate()
            .map(|(nth, snapshot)| {
                let text = div().flex_1().min_w_0().child(snapshot.time.clone()).child(hint(words(&snapshot.setup), p));
                let snapshot = snapshot.clone();
                let back = pill(("snapshot", nth), t("go_back"), Look::Plain, true, p)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let done = format!("{}: {}", t("snapshot_restored"), snapshot.time);
                        this.restore(&snapshot, done, cx)
                    }));
                setting_row(text, back, p)
            })
            .collect();

        let there = cleanup::can_back_up(game);
        let (save, reset) = (there && !self.tidying, there && editor.can_replace && !self.tidying);
        let sure = self.confirming.as_ref() == Some(&game.prefix);
        let (name, prefix, gone) = (game.name.clone(), game.prefix.clone(), game.prefix.clone());
        let word = if self.tidying { "…" } else { t("back_up") };
        let buttons = div()
            .flex()
            .flex_none()
            .gap_2()
            .child(pill("back-up", word, Look::Plain, save, p).when(save, |b| b.on_click(cx.listener(move |this, _, _, cx| this.back_up(name.clone(), prefix.clone(), cx)))))
            .child(
                pill("reset-prefix", t(if sure { "delete_saves" } else { "reset" }), Look::Danger, reset, p)
                    .when(reset, |b| b.on_click(cx.listener(move |this, _, _, cx| this.reset_prefix(gone.clone(), cx)))),
            );
        let put_back = editor.can_replace && !self.tidying;
        let backups: Vec<_> = self
            .backups
            .iter()
            .filter(|backup| backup.is_of(game))
            .enumerate()
            .map(|(nth, backup)| {
                let word = if self.confirming.as_ref() == Some(&backup.path) { "backup_replaces" } else { "backup_restore" };
                let (path, prefix) = (backup.path.clone(), game.prefix.clone());
                let button = pill(("restore-backup", nth), t(word), Look::Danger, put_back, p)
                    .when(put_back, |b| b.on_click(cx.listener(move |this, _, _, cx| this.restore_backup(path.clone(), prefix.clone(), cx))));
                setting_row(div().flex_1().min_w_0().child(backup.time.clone()).child(hint(size_text(backup.size), p)), button, p)
            })
            .collect();
        let runs = runner::drive(&game.prefix).is_some();
        let chosen = game.clone();
        let run = pill("run-program", t("run_choose"), Look::Plain, runs, p)
            .when(runs, |b| b.on_click(cx.listener(move |this, _, _, cx| this.run_program(chosen.clone(), cx))));
        page.child(card(p).child(setting_row(div().flex_1().min_w_0().child(t("setup_label")).child(hint(status, p)), setup, p)))
            .when(!earlier.is_empty(), |page| {
                page.child(card(p).child(div().px_4().py_3().child(t("snapshots"))).children(earlier))
            })
            .child(card(p).child(setting_row(div().flex_1().min_w_0().child(t("run_program")).child(hint(t("run_hint"), p)), run, p)))
            .child(card(p).child(setting_row(div().flex_1().min_w_0().child(explained("why-prefix", t("prefix_label"), t("what_prefix"))).child(hint(t("saves_warning"), p)), buttons, p)))
            .when(!backups.is_empty(), |page| page.child(card(p).child(div().px_4().py_3().child(t("backups"))).children(backups)))
    }

    pub(super) fn editor_overlay(&self, p: Palette, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let editor = self.editor.as_ref()?;
        let bulk = editor.app_id == BULK_APP;
        let game = self.games.iter().find(|game| game.app_id == editor.app_id);
        if game.is_none() && !bulk {
            return None;
        }
        let name = game.map_or_else(|| format!("{} {}", self.selected.len(), t("selected")), |game| game.name.clone());
        let differ = bulk && self.common_options().is_none();
        let draft = self.draft(cx);
        let folder = |id: &'static str, word: &'static str, path: &Path, cx: &mut Context<Self>| {
            let (there, path) = (path.is_dir(), path.to_owned());
            pill(id, word, Look::Plain, there, p).when(there, |b| {
                b.on_click(cx.listener(move |_, _, _, cx| cx.open_with_system(&path)))
            })
        };
        let link = |id: &'static str, word: &'static str, url: String, cx: &mut Context<Self>| {
            pill(id, word, Look::Plain, true, p).on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url)))
        };
        let buttons = game.map(|game| {
            let id = game.app_id;
            let address = match game.program {
                _ if self.is_lutris() => format!("lutris:rungameid/{id}"),
                Some(_) => format!("steam://rungameid/{}", (u64::from(id) << 32) | 0x0200_0000),
                None => format!("steam://rungameid/{id}"),
            };
            let steam = self.launcher.as_ref().filter(|_| !self.is_lutris()).map_or(&["xdg-open"][..], Launcher::steam_command);
            let play: Vec<String> = steam.iter().map(|part| part.to_string()).chain([address]).collect();
            div()
                .flex()
                .gap_2()
                .child(pill("play", self.open_label(), Look::Plain, true, p).on_click(cx.listener(move |this, _, _, cx| {
                    this.start_game(&play, cx);
                })))
                .when(!self.is_lutris() && game.program.is_none(), |row| {
                    let url = format!("https://www.protondb.com/app/{id}");
                    row.child(link("protondb", "ProtonDB", url, cx))
                })
                .child(folder("game-folder", t("open_folder"), &game.folder, cx))
                .child(folder("game-prefix", t("open_prefix"), &game.prefix, cx))
        });
        let pages = [
            (Page::Options, t("launch_options")),
            (Page::Screen, t("screen_page")),
            (Page::OptiScaler, "OptiScaler"),
            (Page::Frames, t("frame_generation")),
            (Page::Wine, t("wine_settings")),
            (Page::Profiles, t("profiles")),
            (Page::ProtonDb, t("community_page")),
            (Page::Help, t("game_help")),
        ];
        let rated = self.is_steam() && game.is_some_and(|game| game.program.is_none());
        let pages = pages.into_iter().filter(|(page, _)| match page {
            Page::Options => true,
            // Lutris has its own settings for these on the page of Wine.
            Page::Screen => !self.is_lutris(),
            _ if bulk => false,
            Page::Wine => self.is_lutris(),
            Page::ProtonDb => rated,
            _ => true,
        });
        let tabs = chips().children(pages.map(|(page, word)| {
            pill(("page", page as usize), word, look(editor.page == page), true, p)
                .on_click(cx.listener(move |this, _, window, cx| this.open_page(page, window, cx)))
        }));
        let page = match editor.page {
            Page::Options => self.options_page(editor, &draft, p, cx),
            Page::OptiScaler => self.optiscaler_page(editor, p, cx),
            Page::Frames => self.frames_page(editor, &draft, p, cx),
            Page::Wine => self.wine_page(editor, p, cx),
            Page::Screen => self.screen_page(editor, &draft, p, cx),
            Page::Profiles => self.profiles_page(editor, game?, p, cx),
            Page::ProtonDb => self.community_page(game?, &draft, p, cx),
            Page::Help => self.help_page(editor, game?, &draft, p, cx),
        };
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::Rgba { r: 0., g: 0., b: 0., a: 0.45 })
                .on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _, _, cx| this.leave_editor(cx)))
                .child(
                    div()
                        .w(px(680.))
                        .max_w_full()
                        .max_h(relative(0.94))
                        .flex()
                        .flex_col()
                        .gap_3()
                        .p_4()
                        .rounded(px(12.))
                        .border_1()
                        .border_color(p.separator)
                        .bg(p.background)
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div().flex_1().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(name.clone()),
                                )
                                .children(buttons),
                        )
                        .map(|panel| match bulk {
                            true if differ => panel.child(hint(format!("{} {}", t("replaces_options"), t("options_differ")), p)),
                            true => panel.child(hint(t("replaces_options"), p)),
                            false => panel,
                        })
                        .when(self.settings.advanced, |panel| panel.child(tabs))
                        .when(editor.page == Page::Options, |panel| {
                            panel.child(
                                Input::new(&editor.search)
                                    .prefix(icon("icons/search.svg", 16., p.muted))
                                    .h(px(34.))
                                    .rounded(px(8.))
                                    .bg(p.field),
                            )
                        })
                        // Each page has its own id, so that it opens at its top.
                        // It shrinks in a low window, so that the buttons below stay in view.
                        .child(
                            div()
                                .id(("editor-page", editor.page as usize))
                                .min_h_0()
                                .flex()
                                .flex_col()
                                .child(div().h(px(300.)).min_h_0().overflow_y_scrollbar().child(page.pb_2())),
                        )
                        .when(editor.page == Page::Options, |panel| {
                            let fields = editor.custom.iter().zip(["options_before", "options_after"]);
                            panel.child(div().flex().gap_2().children(fields.map(|(input, word)| {
                                div().flex_1().min_w_0().flex().flex_col().gap_1().child(hint(t(word), p)).child(
                                    Input::new(input).h(px(34.)).rounded(px(8.)).bg(p.field),
                                )
                            })))
                        })
                        .when(self.settings.advanced, |panel| {
                            panel
                                .child(Input::new(&self.launch_input).h(px(34.)).rounded(px(8.)).bg(p.field))
                                .child(hint(format!("{}: {}", t("command_preview"), options::preview(&draft, &name)), p))
                        })
                        .children(self.notice.as_ref().map(|notice| {
                            let colour = if notice.error { p.warning } else { p.success };
                            div().text_size(px(12.)).text_color(colour).child(notice.text.clone())
                        }))
                        .child({
                            let ready = self.can_save(editor, cx);
                            let drop = |this: &mut Self, cx: &mut Context<Self>| {
                                this.editor = None;
                                cx.notify();
                            };
                            div()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap_2()
                                .map(|row| match editor.leaving {
                                    true => row
                                        .child(div().flex_1().min_w_0().text_color(p.warning).child(t("unsaved_changes")))
                                        .child(pill("keep-editing", t("keep_editing"), Look::Plain, true, p).on_click(cx.listener(|this, _, _, cx| {
                                            if let Some(editor) = &mut this.editor {
                                                editor.leaving = false;
                                            }
                                            cx.notify();
                                        })))
                                        .child(
                                            pill("discard", t("discard"), Look::Danger, true, p)
                                                .on_click(cx.listener(move |this, _, _, cx| drop(this, cx))),
                                        ),
                                    false => row.child(
                                        pill("close-editor", t("cancel"), Look::Plain, true, p)
                                            .on_click(cx.listener(move |this, _, _, cx| drop(this, cx))),
                                    ),
                                })
                                .child(
                                    pill("save-options", t("save"), Look::Main, ready, p)
                                        .when(ready, |b| b.on_click(cx.listener(|this, _, _, cx| this.save_editor(cx)))),
                                )
                        }),
                ),
        )
    }
}
