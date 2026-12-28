//! One page with the games and tools of every launcher.

use super::*;

pub(super) struct Shelf {
    launcher: Launcher,
    tools: Vec<String>,
    /// The name of a game, and the tool it uses.
    games: Vec<(String, Option<String>)>,
    /// What went wrong, as a translation key and the reason.
    problems: Vec<(&'static str, String)>,
}

fn read(launcher: Launcher) -> Shelf {
    let mut problems = Vec::new();
    let tools = Installed::read(&launcher).unwrap_or_else(|e| {
        problems.push(("load_failed", e.to_string()));
        Installed::default()
    });
    let games = if launcher.has_library() { proton::library_with_problems(&launcher) } else { Ok(Default::default()) };
    let (games, unread) = games.unwrap_or_else(|e| (Vec::new(), vec![e.to_string()]));
    problems.extend(unread.into_iter().map(|why| ("unread_files", why)));
    problems.extend([launcher.config_problems(), launcher.tool_problems()].concat().into_iter().map(|why| ("cannot_write", why)));
    Shelf {
        tools: tools.tools(&[]).into_iter().map(|tool| tool.name).collect(),
        games: games.into_iter().map(|game| (game.name, game.tool)).collect(),
        launcher,
        problems,
    }
}

enum Line {
    Heading(Launcher, String),
    Problem(String),
    /// The launcher, whether it is a game, its name, and what stands beside it.
    Thing(Launcher, bool, String, String),
}

impl Manager {
    pub(super) fn read_shelves(&mut self, cx: &mut Context<Self>) {
        let launchers = self.launchers.clone();
        let shelves = cx.background_spawn(async move { launchers.into_iter().map(read).collect() });
        cx.spawn(async move |this, cx| {
            let shelves = shelves.await;
            this.update(cx, |this, cx| {
                this.shelves = shelves;
                cx.notify();
            })
        })
        .detach();
    }

    pub(super) fn shelf_counts(&self) -> String {
        let count = |of: fn(&Shelf) -> usize| self.shelves.iter().map(of).sum::<usize>();
        let (games, tools) = (count(|shelf| shelf.games.len()), count(|shelf| shelf.tools.len()));
        format!("{games} {} · {tools} {}", t("games"), t("sidebar_installed").to_lowercase())
    }

    fn lines(&self, cx: &Context<Self>) -> Vec<Line> {
        let wanted = self.search.read(cx).value().trim().to_lowercase();
        let fits = |name: &str, more: &str| wanted.is_empty() || format!("{name} {more}").to_lowercase().contains(&wanted);
        let mut lines = Vec::new();
        for shelf in &self.shelves {
            let owner = &shelf.launcher;
            let mut things = Vec::new();
            for name in shelf.tools.iter().filter(|name| self.shelf_filter != Some(View::Games) && fits(name, "")) {
                things.push(Line::Thing(owner.clone(), false, name.clone(), t("compat_tool").into()));
            }
            for (name, tool) in &shelf.games {
                let none = t(if owner.kind == Kind::Steam { "steam_default" } else { "launcher_default" });
                let tool = tool.as_ref().map_or_else(|| none.to_owned(), |tool| self.tool_label(tool));
                if self.shelf_filter != Some(View::Tools) && fits(name, &tool) {
                    things.push(Line::Thing(owner.clone(), true, name.clone(), tool));
                }
            }
            if things.is_empty() && shelf.problems.is_empty() && (!wanted.is_empty() || self.shelf_filter.is_some()) {
                continue;
            }
            let counts =
                format!("{} {} · {} {}", shelf.games.len(), t("games"), shelf.tools.len(), t("sidebar_installed").to_lowercase());
            lines.push(Line::Heading(owner.clone(), counts));
            lines.extend(shelf.problems.iter().map(|(what, why)| Line::Problem(format!("{}: {why}", t(what)))));
            lines.extend(things);
        }
        lines
    }

    fn open_shelf(&mut self, launcher: Launcher, games: bool, cx: &mut Context<Self>) {
        self.choose_launcher(launcher, cx);
        self.view = if games { View::Games } else { View::Tools };
        self.place = Place::Installed;
        cx.notify();
    }

    pub(super) fn shelves_page(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let lines = self.lines(cx);
        if lines.is_empty() {
            return empty_state(t("empty_filter"), None, p).into_any_element();
        }
        uniform_list(
            "shelves",
            lines.len(),
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                this.rows.drew(&range, lines.len());
                range.map(|nth| Self::shelf_line(nth, &lines[nth], p, cx)).collect::<Vec<_>>()
            }),
        )
        .map(|list| self.rows.track(list))
        .flex_1()
        .into_any_element()
    }

    fn shelf_line(nth: usize, line: &Line, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let row = div().id(("shelf", nth)).w_full().flex().items_center().gap_2().h(px(38.)).px_4().border_1().border_color(gpui::transparent_black());
        let (launcher, games, name, beside) = match line {
            Line::Problem(why) => {
                let tip = why.clone();
                return row
                    .text_color(p.warning)
                    .child(div().flex_1().min_w_0().truncate().child(why.clone()))
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                    .into_any_element();
            }
            Line::Heading(launcher, counts) => (launcher, false, launcher.name, counts),
            Line::Thing(launcher, game, name, beside) => (launcher, *game, name.as_str(), beside),
        };
        let heading = matches!(line, Line::Heading(..));
        let owner = launcher.clone();
        row.cursor_pointer()
            .tab_index(0)
            .focus_visible(move |s| s.border_color(p.accent_text))
            .hover(move |s| s.bg(p.hover))
            .map(|row| match heading {
                true => row
                    .bg(p.stripe)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(icon(launcher_icon(launcher.kind), 16., p.text)),
                false => row.pl(px(40.)),
            })
            .child(div().flex_1().min_w_0().truncate().child(name.to_owned()))
            .child(div().flex_none().max_w(px(260.)).truncate().text_size(px(12.)).text_color(p.muted).child(beside.clone()))
            .on_click(cx.listener(move |this, _, _, cx| this.open_shelf(owner.clone(), games, cx)))
            .into_any_element()
    }
}
