use std::{
    path::PathBuf,
    sync::Arc,
    thread::JoinHandle,
    time::{Duration, Instant},
};

use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, IntoElement, Render, Rgba, SharedString,
    Stateful, Window, div, prelude::*, px, relative, svg, uniform_list,
};
use gpui_component::{
    TitleBar,
    input::{Input, InputEvent, InputState},
    scroll::ScrollableElement,
};

use crate::{
    i18n::{self, LANGUAGES, t},
    proton::{self, Entry, Game, Installed, Origin, Progress, Source},
    settings::{Settings, Theme},
    theme::Palette,
};

#[derive(Clone, Copy, PartialEq)]
enum View {
    Tools,
    Games,
    Settings,
}

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Overview,
    Installed,
    From(Source),
}

impl Place {
    fn label(self) -> &'static str {
        match self {
            Self::Overview => t("sidebar_overview"),
            Self::Installed => t("sidebar_installed"),
            Self::From(source) => source.name(),
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Overview => "icons/place-all.svg",
            Self::Installed => "icons/place-finished.svg",
            Self::From(source) => source_icon(source),
        }
    }
}

fn source_icon(source: Source) -> &'static str {
    match source {
        Source::Valve => "icons/kind-apps.svg",
        _ => "icons/kind-archives.svg",
    }
}

struct Notice {
    error: bool,
    text: String,
}

struct Download {
    name: String,
    progress: Arc<Progress>,
    worker: JoinHandle<Result<PathBuf, String>>,
}

struct Picker {
    app_id: u32,
    name: String,
}

pub struct Manager {
    view: View,
    place: Place,
    settings: Settings,
    online: Vec<Entry>,
    installed: Installed,
    games: Vec<Game>,
    loading: usize,
    notice: Option<Notice>,
    download: Option<Download>,
    removing: Option<String>,
    picker: Option<Picker>,
    search: Entity<InputState>,
}

impl Manager {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = Settings::load();
        i18n::set_language(settings.language.as_deref());
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(t("search")));
        cx.subscribe(&search, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        Palette::of(window.appearance(), settings.theme).apply(cx);
        cx.observe_window_appearance(window, |this, window, cx| {
            Palette::of(window.appearance(), this.settings.theme).apply(cx);
            cx.notify();
        })
        .detach();
        // Steam installs Valve's builds itself: see what it did when the user comes back.
        cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.read_installed();
                this.read_games();
                cx.notify();
            }
        })
        .detach();

        let mut this = Self {
            view: View::Tools,
            place: Place::Overview,
            settings,
            online: Vec::new(),
            installed: Installed::default(),
            games: Vec::new(),
            loading: 0,
            notice: None,
            download: None,
            removing: None,
            picker: None,
            search,
        };
        this.refresh(cx);
        this
    }

    /// Cancels a running download and gives it a moment to remove its files.
    pub fn stop(&mut self) {
        if let Some(download) = self.download.take() {
            download.progress.cancel();
            let end = Instant::now() + Duration::from_secs(3);
            while !download.worker.is_finished() && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }

    fn fail(&mut self, what: &'static str, why: impl std::fmt::Display) {
        self.notice = Some(Notice { error: true, text: format!("{}: {why}", t(what)) });
    }

    fn say(&mut self, text: String) {
        self.notice = Some(Notice { error: false, text });
    }

    fn root(&mut self) -> Option<PathBuf> {
        let root = proton::steam_root();
        if root.is_none() {
            self.notice = Some(Notice { error: true, text: t("no_steam").into() });
        }
        root
    }

    fn read_installed(&mut self) {
        match proton::steam_root().map(|root| Installed::read(&root)) {
            Some(Ok(installed)) => self.installed = installed,
            Some(Err(e)) => self.fail("load_failed", e),
            None => self.installed = Installed::default(),
        }
    }

    fn read_games(&mut self) {
        match proton::steam_root().map(|root| proton::games(&root)) {
            Some(Ok(games)) => self.games = games,
            Some(Err(e)) => self.fail("load_failed", e),
            None => self.games = Vec::new(),
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        self.read_installed();
        self.read_games();
        for source in proton::sources().into_iter().filter(|s| *s != Source::Valve) {
            self.loading += 1;
            let releases = cx.background_spawn(async move {
                let Source::Provider(provider) = source else {
                    return Ok(Vec::new());
                };
                proton::releases(provider)
            });
            cx.spawn(async move |this, cx| {
                let releases = releases.await;
                this.update(cx, |this, cx| {
                    this.loading -= 1;
                    match releases {
                        Ok(tools) => {
                            this.online.retain(|tool| tool.source != source);
                            this.online.extend(tools);
                        }
                        Err(e) => this.fail("load_failed", format!("{}: {e}", source.name())),
                    }
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        cx.notify();
    }

    fn install(&mut self, tool: Entry, cx: &mut Context<Self>) {
        let Some(root) = self.root() else {
            return cx.notify();
        };
        match tool.origin {
            Origin::Steam(id) => {
                cx.open_url(&format!("steam://install/{id}"));
                self.say(format!("{}: {}", t("sent_to_steam"), tool.name));
            }
            Origin::Url(url) if self.download.is_none() => {
                self.notice = None;
                let progress = Arc::<Progress>::default();
                let shared = progress.clone();
                let folder = tool.folder.clone();
                let worker = std::thread::spawn(move || {
                    proton::install(&root, &folder, &url, shared).map_err(|e| e.to_string())
                });
                self.download = Some(Download { name: tool.name, progress, worker });
                cx.spawn(async move |this, cx| {
                    loop {
                        cx.background_executor().timer(Duration::from_millis(250)).await;
                        if !this.update(cx, Self::follow).unwrap_or(false) {
                            break;
                        }
                    }
                })
                .detach();
            }
            Origin::Url(_) | Origin::Folder => {}
        }
        cx.notify();
    }

    /// Reads how the download stands; false once it has ended.
    fn follow(&mut self, cx: &mut Context<Self>) -> bool {
        cx.notify();
        let Some(download) = self.download.take_if(|d| d.worker.is_finished()) else {
            return self.download.is_some();
        };
        let result = download.worker.join().unwrap_or_else(|_| Err("internal error".into()));
        match result {
            Ok(folder) => self.say(format!("{} {}", t("downloaded_to"), folder.display())),
            Err(_) if download.progress.is_cancelled() => {}
            Err(why) => self.fail("download_failed", why),
        }
        self.read_installed();
        false
    }

    fn uninstall(&mut self, tool: Entry, cx: &mut Context<Self>) {
        let Some(root) = self.root() else {
            return cx.notify();
        };
        if let Origin::Steam(id) = tool.origin {
            cx.open_url(&format!("steam://uninstall/{id}"));
            self.say(format!("{}: {}", t("sent_to_steam"), tool.name));
            return cx.notify();
        }
        self.notice = None;
        self.removing = Some(tool.name.clone());
        // The folder may keep the architecture tag of the archive it came from.
        let name = self.installed.folder_of(&tool).unwrap_or(&tool.folder).to_owned();
        let label = tool.name.clone();
        let removed = cx.background_spawn(async move { proton::uninstall(&root, &name) });
        cx.spawn(async move |this, cx| {
            let removed = removed.await;
            this.update(cx, |this, cx| {
                this.removing = None;
                match removed {
                    Ok(()) => this.say(format!("{}: {label}", t("uninstalled"))),
                    Err(e) => this.fail("uninstall_failed", e),
                }
                this.read_installed();
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Opens the overlay that lets the user pick a Proton version for a game.
    fn open_picker(&mut self, game: &Game, cx: &mut Context<Self>) {
        self.picker = Some(Picker { app_id: game.app_id, name: game.name.clone() });
        cx.notify();
    }

    fn choose_tool(&mut self, app_id: u32, tool: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = proton::steam_root() else {
            self.picker = None;
            self.notice = Some(Notice { error: true, text: t("no_steam").into() });
            return cx.notify();
        };
        let name = self
            .games
            .iter()
            .find(|game| game.app_id == app_id)
            .map_or_else(String::new, |game| game.name.clone());
        match proton::set_game_tool(&root, app_id, tool.as_deref()) {
            Ok(()) => {
                self.picker = None;
                self.say(format!("{}: {name}", t("tool_changed")));
                self.read_games();
            }
            Err(e) => {
                self.picker = None;
                self.fail("tool_failed", e);
            }
        }
        let _ = window;
        cx.notify();
    }

    fn set_theme(&mut self, theme: Theme, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.theme = theme;
        self.settings.save();
        Palette::of(window.appearance(), theme).apply(cx);
        cx.notify();
    }

    fn set_language(&mut self, code: Option<&str>, cx: &mut Context<Self>) {
        self.settings.language = code.map(str::to_owned);
        self.settings.save();
        i18n::set_language(code);
        cx.notify();
    }

    fn available(&self) -> Vec<Entry> {
        proton::valve().into_iter().chain(self.online.iter().cloned()).collect()
    }

    fn shown(&self, cx: &Context<Self>) -> Vec<Entry> {
        let mut tools = match self.place {
            Place::Installed => self.installed.tools(&self.online),
            _ => self.available(),
        };
        let wanted = self.search.read(cx).value().trim().to_lowercase();
        tools.retain(|tool| {
            !matches!(self.place, Place::From(source) if source != tool.source)
                && tool.name.to_lowercase().contains(&wanted)
        });
        tools
    }

    fn shown_games(&self, cx: &Context<Self>) -> Vec<Game> {
        let wanted = self.search.read(cx).value().trim().to_lowercase();
        self.games
            .iter()
            .filter(|game| game.name.to_lowercase().contains(&wanted))
            .cloned()
            .collect()
    }

    fn title(&self) -> SharedString {
        match self.view {
            View::Tools if self.place == Place::Overview => t("main_proton_versions").into(),
            View::Tools => self.place.label().into(),
            View::Games => t("sidebar_games").into(),
            View::Settings => t("sidebar_settings").into(),
        }
    }

    fn place_row(&self, place: Place, p: Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let chosen = self.view == View::Tools && self.place == place;
        sidebar_row(chosen, place.icon(), place.label(), p).on_click(cx.listener(move |this, _, _, cx| {
            this.view = View::Tools;
            this.place = place;
            this.picker = None;
            cx.notify();
        }))
    }

    fn view_row(&self, view: View, icon: &'static str, label: &'static str, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let chosen = self.view == view;
        sidebar_row(chosen, icon, label, p).on_click(cx.listener(move |this, _, _, cx| {
            this.view = view;
            this.picker = None;
            cx.notify();
        }))
    }

    fn sidebar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_none()
            .w(px(208.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .p_2()
            .bg(p.sidebar)
            .border_r_1()
            .border_color(p.separator)
            .child(self.place_row(Place::Overview, p, cx))
            .child(self.place_row(Place::Installed, p, cx))
            .child(self.view_row(View::Games, "icons/place-games.svg", t("sidebar_games"), p, cx))
            .child(div().h(px(1.)).mx_2().my(px(6.)).bg(p.separator))
            .child(
                div().flex_1().min_h_0().flex().flex_col().gap(px(2.)).overflow_y_scrollbar().children(
                    proton::sources().into_iter().map(|source| self.place_row(Place::From(source), p, cx)),
                ),
            )
            .child(div().h(px(1.)).mx_2().my(px(6.)).bg(p.separator))
            .child(self.view_row(View::Settings, "icons/place-settings.svg", t("sidebar_settings"), p, cx))
    }

    fn toolbar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .h(px(52.))
            .px_2()
            .bg(p.sidebar)
            .border_b_1()
            .border_color(p.separator)
            .child(
                div().w(px(280.)).child(
                    Input::new(&self.search)
                        .prefix(icon("icons/search.svg", 16., p.muted))
                        .h(px(34.))
                        .rounded(px(8.))
                        .bg(p.field),
                ),
            )
            .child(
                pill("refresh", t("refresh"), Look::Main, self.loading == 0, p)
                    .h(px(34.))
                    .px_4()
                    .when(self.loading == 0, |b| {
                        b.on_click(cx.listener(|this, _, _, cx| this.refresh(cx)))
                    }),
            )
    }

    fn banner(&self, p: Palette, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let notice = self.notice.as_ref()?;
        let (path, colour) = if notice.error {
            ("icons/details.svg", p.warning)
        } else {
            ("icons/place-finished.svg", p.success)
        };
        Some(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap_2()
                .min_h(px(37.))
                .px_3()
                .py_1()
                .border_b_1()
                .border_color(p.separator)
                .child(icon(path, 16., colour))
                .child(div().flex_1().min_w_0().child(notice.text.clone()))
                .child(
                    div()
                        .id("hide-notice")
                        .p_1()
                        .rounded(px(6.))
                        .cursor_pointer()
                        .tab_index(0)
                        .focus_visible(move |s| s.bg(p.hover))
                        .hover(move |s| s.bg(p.hover))
                        .child(icon("icons/close.svg", 16., p.muted))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.notice = None;
                            cx.notify();
                        })),
                ),
        )
    }

    fn row(&self, nth: usize, tool: &Entry, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let running = self.download.as_ref().filter(|d| d.name == tool.name);
        let installed = self.installed.has(tool);
        let steam = matches!(tool.origin, Origin::Steam(_));

        let (status, colour) = if let Some(d) = running {
            let percent = d.progress.fraction() * 100.;
            (format!("{} · {percent:.0}%", t("installing")), p.text)
        } else if installed {
            (t("sidebar_installed").into(), p.success)
        } else {
            (t("not_installed").into(), p.muted)
        };

        let button = if running.is_some() {
            pill(("cancel", nth), t("cancel"), Look::Plain, true, p)
                .on_click(cx.listener(|this, _, _, cx| this.cancel(cx)))
        } else {
            let enabled = steam
                || if installed { self.removing.is_none() } else { self.download.is_none() };
            let (id, word, look) = if installed {
                ("uninstall", t("uninstall"), Look::Danger)
            } else {
                ("install", t("install"), Look::Plain)
            };
            let tool = tool.clone();
            pill((id, nth), word, look, enabled, p).when(enabled, |b| {
                b.on_click(cx.listener(move |this, _, _, cx| {
                    if installed {
                        this.uninstall(tool.clone(), cx);
                    } else {
                        this.install(tool.clone(), cx);
                    }
                }))
            })
        };

        div()
            .relative()
            .w_full()
            .h(px(54.))
            .when(running.is_some() || nth % 2 == 1, |row| {
                row.child(
                    div()
                        .absolute()
                        .top(px(1.))
                        .bottom(px(1.))
                        .left(px(4.))
                        .right(px(4.))
                        .rounded(px(8.))
                        .bg(if running.is_some() { p.chosen() } else { p.stripe })
                        .when(running.is_some(), |card| card.child(chosen_bar(p))),
                )
            })
            .child(
                columns(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(icon(source_icon(tool.source), 16., p.muted))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(div().truncate().child(tool.name.clone()))
                                .children(running.map(|d| hairline(d.progress.fraction(), p))),
                        ),
                    tool.source.name().into(),
                    tool.size.map_or("—".into(), size_text).into(),
                    div().text_color(colour).child(status),
                    button,
                )
                .relative()
                .size_full(),
            )
            .into_any_element()
    }

    fn game_row(&self, nth: usize, game: &Game, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let tool = match &game.tool {
            Some(tool) => tool.clone(),
            None => t("steam_default").to_string(),
        };
        let game = game.clone();
        div()
            .relative()
            .w_full()
            .h(px(54.))
            .when(nth % 2 == 1, |row| {
                row.child(
                    div()
                        .absolute()
                        .top(px(1.))
                        .bottom(px(1.))
                        .left(px(4.))
                        .right(px(4.))
                        .rounded(px(8.))
                        .bg(p.stripe),
                )
            })
            .child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .flex_1()
                            .min_w_0()
                            .child(icon("icons/place-games.svg", 16., p.muted))
                            .child(div().truncate().child(game.name.clone())),
                    )
                    .child(div().flex_none().w(px(90.)).text_size(px(12.)).text_color(p.muted).child(game.app_id.to_string()))
                    .child(
                        div()
                            .flex_none()
                            .w(px(180.))
                            .truncate()
                            .child(tool),
                    )
                    .child(
                        div().flex_none().w(px(110.)).flex().justify_end().child(
                            pill(("change", nth), t("change"), Look::Plain, true, p)
                                .on_click(cx.listener(move |this, _, _, cx| this.open_picker(&game, cx))),
                        ),
                    ),
            )
            .into_any_element()
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        if let Some(download) = &self.download {
            download.progress.cancel();
        }
        cx.notify();
    }

    fn table(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let tools = self.shown(cx);
        let header = columns(
            div().child(t("version")),
            t("source").into(),
            t("size").into(),
            div().child(t("status")),
            div(),
        )
        .flex_none()
        .h(px(38.))
        .text_size(px(12.))
        .text_color(p.muted)
        .border_b_1()
        .border_color(p.separator);

        let body = if tools.is_empty() {
            let words = if self.loading > 0 && self.place != Place::Installed { "…" } else { t("empty") };
            empty_state(words, p).into_any_element()
        } else {
            uniform_list(
                "versions",
                tools.len(),
                cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                    range.map(|nth| this.row(nth, &tools[nth], p, cx)).collect::<Vec<_>>()
                }),
            )
            .flex_1()
            .into_any_element()
        };
        div().flex_1().min_h_0().flex().flex_col().child(header).child(body)
    }

    fn games_table(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let games = self.shown_games(cx);
        let header = div()
            .flex_none()
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .h(px(38.))
            .text_size(px(12.))
            .text_color(p.muted)
            .border_b_1()
            .border_color(p.separator)
            .child(div().flex_1().child(t("game")))
            .child(div().flex_none().w(px(90.)).child(t("app_id")))
            .child(div().flex_none().w(px(180.)).child(t("current_proton")))
            .child(div().flex_none().w(px(110.)));

        let body = if games.is_empty() {
            empty_state(t("no_games"), p).into_any_element()
        } else {
            uniform_list(
                "games",
                games.len(),
                cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                    range.map(|nth| this.game_row(nth, &games[nth], p, cx)).collect::<Vec<_>>()
                }),
            )
            .flex_1()
            .into_any_element()
        };
        div().flex_1().min_h_0().flex().flex_col().child(header).child(body)
    }

    fn settings_view(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let heading = |word: &'static str| {
            div().px_2().pb_1().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(word)
        };

        let themes = [
            (Theme::System, t("theme_system")),
            (Theme::Light, t("theme_light")),
            (Theme::Dark, t("theme_dark")),
        ];
        let theme_control = div().flex().items_center().gap_1().children(themes.into_iter().map(|(theme, word)| {
            let chosen = self.settings.theme == theme;
            let id = format!("theme-{}", word);
            pill(id, word, if chosen { Look::Main } else { Look::Plain }, true, p).on_click(
                cx.listener(move |this, _, window, cx| this.set_theme(theme, window, cx)),
            )
        }));

        let active_language = self.settings.language.clone();
        let mut language_rows: Vec<AnyElement> = Vec::new();
        for (code, name) in std::iter::once((None, t("language_system"))).chain(
            LANGUAGES.iter().map(|language| (Some(language.code), language.name)),
        ) {
            let chosen = match (&active_language, code) {
                (None, None) => true,
                (Some(active), Some(code)) => active == code,
                _ => false,
            };
            let owned = code.map(str::to_owned);
            language_rows.push(
                div()
                    .id(format!("language-{}", code.unwrap_or("system")))
                    .flex()
                    .items_center()
                    .justify_between()
                    .min_h(px(44.))
                    .px_4()
                    .cursor_pointer()
                    .tab_index(0)
                    .focus_visible(move |s| s.bg(p.hover))
                    .hover(move |s| s.bg(p.hover))
                    .border_b_1()
                    .border_color(p.separator)
                    .child(div().child(name))
                    .child(div().size(px(16.)).rounded_full().border_1().border_color(if chosen { p.bar } else { p.separator }).when(chosen, |dot| dot.bg(p.bar)))
                    .on_click(cx.listener(move |this, _, _, cx| this.set_language(owned.as_deref(), cx)))
                    .into_any_element(),
            );
        }

        let steam_folder = proton::steam_root().map_or_else(
            || t("no_steam").to_string(),
            |root| root.display().to_string(),
        );

        div().flex_1().min_h_0().overflow_y_scrollbar().child(
            div().w_full().flex().justify_center().child(
                div()
                    .w(px(640.))
                    .max_w_full()
                    .p_6()
                    .flex()
                    .flex_col()
                    .gap_5()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(heading(t("settings_appearance")))
                            .child(
                                card(p)
                                    .child(setting_row(t("settings_theme"), theme_control, p)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(heading(t("settings_language")))
                            .child(card(p).children(language_rows)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(heading(t("settings_steam")))
                            .child(
                                card(p).child(setting_row(
                                    t("steam_folder"),
                                    div().min_w(px(260.)).text_size(px(12.)).text_color(p.muted).truncate().child(steam_folder),
                                    p,
                                )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(heading(t("settings_about")))
                            .child(
                                card(p)
                                    .child(setting_row(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .child(div().font_weight(FontWeight::SEMIBOLD).child("Proton Manager"))
                                            .child(div().text_size(px(12.)).text_color(p.muted).child(t("about_text"))),
                                        div().flex_none().text_size(px(12.)).text_color(p.muted).child(format!("v{}", env!("CARGO_PKG_VERSION"))),
                                        p,
                                    ))
                                    .child(setting_row(
                                        t("credits_label"),
                                        div().min_w(px(260.)).text_size(px(12.)).text_color(p.muted).truncate().child("EDM · pranavo72bex · GPL-3.0-or-later icons"),
                                        p,
                                    )),
                            ),
                    ),
            ),
        )
    }

    fn footer(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let counts = match self.view {
            View::Games => format!("{} {}", self.games.len(), t("games")),
            _ => format!(
                "{} {} · {} {}",
                self.available().len(),
                t("available"),
                self.installed.tools(&self.online).len(),
                t("sidebar_installed").to_lowercase(),
            ),
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap_3()
            .h(px(36.))
            .px_4()
            .bg(p.sidebar)
            .border_t_1()
            .border_color(p.separator)
            .text_size(px(12.))
            .text_color(p.muted)
            .child(counts)
            .children(self.download.as_ref().map(|d| {
                let fraction = d.progress.fraction();
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(div().truncate().child(d.name.clone()))
                    .child(div().w(px(120.)).flex_none().child(hairline(fraction, p)))
                    .child(format!("{:.0}%", fraction * 100.))
                    .child(
                        pill("cancel-download", t("cancel"), Look::Plain, true, p)
                            .h(px(22.))
                            .on_click(cx.listener(|this, _, _, cx| this.cancel(cx))),
                    )
            }))
    }

    fn picker_overlay(&self, p: Palette, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let picker = self.picker.as_ref()?;
        let game = self.games.iter().find(|game| game.app_id == picker.app_id);
        let current = game.and_then(|game| game.tool.clone());
        let mut options: Vec<(String, Option<String>)> = vec![(t("steam_default").to_string(), None)];
        for tool in self.installed.tools(&self.online) {
            let mapping = proton::mapping_name(&tool);
            options.push((tool.name.clone(), Some(mapping)));
        }
        let app_id = picker.app_id;
        let mut rows: Vec<AnyElement> = Vec::new();
        for (index, (label, tool)) in options.into_iter().enumerate() {
            let chosen = current == tool;
            let owned = tool.clone();
            rows.push(
                div()
                    .id(("pick", index))
                    .flex()
                    .items_center()
                    .justify_between()
                    .min_h(px(40.))
                    .px_4()
                    .gap_3()
                    .cursor_pointer()
                    .tab_index(0)
                    .focus_visible(move |s| s.bg(p.hover))
                    .hover(move |s| s.bg(p.hover))
                    .border_b_1()
                    .border_color(p.separator)
                    .child(div().min_w_0().truncate().child(label))
                    .child(div().size(px(14.)).flex_none().rounded_full().border_1().border_color(if chosen { p.bar } else { p.separator }).when(chosen, |dot| dot.bg(p.bar)))
                    .on_click(cx.listener(move |this, _, window, cx| this.choose_tool(app_id, owned.clone(), window, cx)))
                    .into_any_element(),
            );
        }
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
                .on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _, _, cx| {
                    this.picker = None;
                    cx.notify();
                }))
                .child(
                    div()
                        .w(px(420.))
                        .max_w_full()
                        .max_h(px(520.))
                        .flex()
                        .flex_col()
                        .rounded(px(12.))
                        .border_1()
                        .border_color(p.separator)
                        .bg(p.background)
                        .overflow_hidden()
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, _| {})
                        .child(
                            div()
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .px_4()
                                .py_3()
                                .border_b_1()
                                .border_color(p.separator)
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .min_w_0()
                                        .child(div().font_weight(FontWeight::SEMIBOLD).child(t("choose_proton")))
                                        .child(div().text_size(px(12.)).text_color(p.muted).truncate().child(picker.name.clone())),
                                )
                                .child(
                                    div()
                                        .id("close-picker")
                                        .p_1()
                                        .rounded(px(6.))
                                        .cursor_pointer()
                                        .tab_index(0)
                                        .hover(move |s| s.bg(p.hover))
                                        .child(icon("icons/close.svg", 16., p.muted))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.picker = None;
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scrollbar()
                                .flex()
                                .flex_col()
                                .children(rows),
                        ),
                ),
        )
    }
}

impl Render for Manager {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::of(window.appearance(), self.settings.theme);
        let content = match self.view {
            View::Tools => div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .child(self.table(p, cx))
                .into_any_element(),
            View::Games => self.games_table(p, cx).into_any_element(),
            View::Settings => self.settings_view(p, cx).into_any_element(),
        };
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.background)
            .text_color(p.text)
            .text_size(px(13.))
            .child(
                TitleBar::new().child(
                    div()
                        .flex_1()
                        .text_center()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.title()),
                ),
            )
            .when(self.view != View::Settings, |root| root.child(self.toolbar(p, cx)))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.sidebar(p, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .children(self.banner(p, cx))
                            .child(content),
                    ),
            )
            .child(self.footer(p, cx))
            .children(self.picker_overlay(p, cx))
    }
}

fn sidebar_row(chosen: bool, icon_path: &'static str, label: &'static str, p: Palette) -> Stateful<Div> {
    div()
        .id(label)
        .relative()
        .flex()
        .items_center()
        .gap_2()
        .h(px(28.))
        .px_2()
        .rounded(px(6.))
        .cursor_pointer()
        .tab_index(0)
        .focus_visible(move |s| s.border_2().border_color(p.accent_text))
        .map(|row| {
            if chosen {
                row.bg(p.chosen()).text_color(p.accent_text).child(chosen_bar(p))
            } else {
                row.hover(move |s| s.bg(p.hover))
            }
        })
        .child(icon(icon_path, 16., if chosen { p.accent_text } else { p.muted }))
        .child(div().truncate().child(label))
}

fn empty_state(words: &'static str, p: Palette) -> impl IntoElement {
    div()
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .text_color(p.muted)
        .child(words)
}

fn card(p: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(px(10.))
        .border_1()
        .border_color(p.separator)
        .bg(p.sidebar)
        .overflow_hidden()
}

fn setting_row(label: impl IntoElement, control: impl IntoElement, p: Palette) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .min_h(px(52.))
        .px_4()
        .py_2()
        .border_b_1()
        .border_color(p.separator)
        .child(div().flex_1().min_w_0().child(label))
        .child(control)
}

fn icon(path: &'static str, points: f32, colour: Rgba) -> impl IntoElement {
    svg().path(path).size(px(points)).flex_none().text_color(colour)
}

fn chosen_bar(p: Palette) -> Div {
    div()
        .absolute()
        .left_0()
        .top(px(5.))
        .bottom(px(5.))
        .w(px(3.))
        .rounded_full()
        .bg(p.accent_text)
}

fn hairline(fraction: f32, p: Palette) -> Div {
    div()
        .w_full()
        .h(px(4.))
        .rounded_full()
        .bg(p.separator)
        .child(div().h_full().w(relative(fraction)).rounded_full().bg(p.bar))
}

fn columns(
    name: Div,
    source: SharedString,
    size: SharedString,
    status: Div,
    action: impl IntoElement,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .px_3()
        .child(name.flex_1().min_w_0())
        .child(div().flex_none().w(px(70.)).child(source))
        .child(div().flex_none().w(px(72.)).text_right().child(size))
        .child(status.flex_none().w(px(130.)).truncate())
        .child(div().flex_none().w(px(110.)).flex().justify_end().child(action))
}

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Main,
    Plain,
    Danger,
}

fn pill(
    id: impl Into<gpui::ElementId>,
    word: &'static str,
    look: Look,
    enabled: bool,
    p: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .h(px(26.))
        .px_3()
        .rounded_full()
        .border_1()
        .text_size(px(12.))
        .map(|b| match look {
            Look::Main => b
                .bg(p.accent)
                .border_color(p.accent)
                .text_color(p.on_accent)
                .font_weight(FontWeight::SEMIBOLD),
            Look::Plain => b.border_color(p.separator).text_color(p.text),
            Look::Danger => b.border_color(p.separator).text_color(p.warning),
        })
        .map(|b| {
            if enabled {
                b.cursor_pointer()
                    .tab_index(0)
                    .focus_visible(move |s| s.border_color(p.accent_text))
                    .hover(move |s| if look == Look::Main { s.opacity(0.9) } else { s.bg(p.hover) })
            } else {
                b.opacity(0.4)
            }
        })
        .child(word)
}

fn size_text(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1e6)
}
