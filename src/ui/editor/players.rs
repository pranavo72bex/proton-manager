//! The pages for named profiles and for what other players report on ProtonDB.

use super::*;
use crate::{
    community::{self, Community},
    profiles::{self, Edit},
};

impl Manager {
    pub(super) fn read_saved(&mut self) {
        let (Some(editor), Some(launcher)) = (&mut self.editor, &self.launcher) else {
            return;
        };
        match profiles::list(launcher, editor.app_id) {
            Ok(list) => editor.saved = list,
            Err(e) => self.fail("profile_failed", e),
        }
    }

    /// True when the edit is saved.
    fn edit_profiles(&mut self, edit: Edit, cx: &mut Context<Self>) -> bool {
        let (Some(editor), Some(launcher)) = (&mut self.editor, &self.launcher) else {
            return false;
        };
        let edited = profiles::edit(launcher, editor.app_id, edit);
        let done = edited.is_ok();
        match edited {
            Ok(list) => (editor.saved, self.notice) = (list, None),
            Err(e) => self.fail("profile_failed", e),
        }
        cx.notify();
        done
    }

    /// Saves the panel as it is now under the name in the field, or gives that name to a profile.
    fn name_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let changes = self.editor_changes(cx);
        let (Some(editor), Some(launcher)) = (&mut self.editor, &self.launcher) else {
            return;
        };
        let (field, renaming) = (editor.profile_name.clone(), editor.renaming.take());
        let name = field.read(cx).value().trim().to_string();
        let edit = match &renaming {
            Some(old) => Edit::Rename(old.clone(), name),
            None => {
                let Some(mut game) = self.games.iter().find(|game| game.app_id == editor.app_id).cloned() else {
                    return;
                };
                changes.iter().for_each(|change| edit_game(&mut game, change));
                Edit::Save(profiles::Profile { name, snapshot: Snapshot::of(launcher, &game, "") })
            }
        };
        if self.edit_profiles(edit, cx) {
            field.update(cx, |state, cx| state.set_value("", window, cx));
        } else if let Some(editor) = &mut self.editor {
            editor.renaming = renaming;
        }
    }

    fn import_profiles(&mut self, cx: &mut Context<Self>) {
        let options = PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(t("profile_import").into()) };
        let chosen = cx.prompt_for_paths(options);
        let app_id = self.editor.as_ref().map(|editor| editor.app_id);
        cx.spawn(async move |this, cx| {
            let Ok(chosen) = chosen.await else { return };
            this.update(cx, |this, cx| {
                // The user can look at another game by now.
                if this.editor.as_ref().map(|editor| editor.app_id) != app_id {
                    return;
                }
                let path = match chosen {
                    Ok(paths) => paths.into_iter().flatten().next(),
                    Err(e) => return this.fail("profile_failed", e),
                };
                match path.map(|path| profiles::import(&path)) {
                    Some(Ok(list)) => {
                        this.edit_profiles(Edit::Import(list), cx);
                    }
                    Some(Err(e)) => this.fail("profile_failed", e),
                    None => {}
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn export_profiles(&mut self, list: Vec<profiles::Profile>, name: &str, cx: &mut Context<Self>) {
        let home = std::env::home_dir().unwrap_or_default();
        let chosen = cx.prompt_for_new_path(&home, Some(&format!("{}.json", name.replace('/', "-"))));
        cx.spawn(async move |this, cx| {
            let Ok(chosen) = chosen.await else { return };
            this.update(cx, |this, cx| {
                let written = chosen.map_err(Into::into).and_then(|path| match path {
                    Some(path) => profiles::export(&path, &list).map(|()| Some(path)),
                    None => Ok(None),
                });
                match written {
                    Ok(Some(path)) => this.say(format!("{}: {}", t("profile_exported"), path.display())),
                    Ok(None) => {}
                    Err(e) => this.fail("profile_failed", e),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn profiles_page(&self, editor: &Editor, game: &Game, p: Palette, cx: &mut Context<Self>) -> Div {
        let rows = editor.saved.iter().enumerate().map(|(nth, profile)| {
            let used = self.launcher.as_ref().is_some_and(|launcher| profile.snapshot.changes(launcher, game).is_empty());
            let lines = profile.lines();
            let text = if lines.is_empty() { t("steam_default").to_owned() } else { lines.join("\n") };
            let label = div().min_w_0().child(profile.name.clone()).child(hint(text, p));
            let (chosen, name) = (profile.clone(), profile.name.clone());
            let (old, copy, gone) = (name.clone(), name.clone(), name);
            let word = t(if used { "profile_used" } else { "use" });
            let buttons = chips()
                .justify_end()
                .child(pill(("profile-use", nth), word, look(used), !used, p).when(!used, |b| {
                    b.on_click(cx.listener(move |this, _, _, cx| {
                        let done = format!("{}: {}", t("profile_used"), chosen.name);
                        this.restore(&chosen.snapshot, done, cx);
                    }))
                }))
                .child(pill(("profile-rename", nth), t("rename"), look(editor.renaming.as_ref() == Some(&old)), true, p).on_click(
                    cx.listener(move |this, _, window, cx| {
                        if let Some(editor) = &mut this.editor {
                            editor.renaming = Some(old.clone());
                            editor.profile_name.update(cx, |state, cx| {
                                state.set_value(old.clone(), window, cx);
                                state.focus(window, cx);
                            });
                        }
                        cx.notify();
                    }),
                ))
                .child(
                    pill(("profile-copy", nth), t("duplicate"), Look::Plain, true, p)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.edit_profiles(Edit::Duplicate(copy.clone()), cx);
                        })),
                )
                .child(pill(("profile-remove", nth), t("delete"), Look::Danger, true, p).on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(editor) = this.editor.as_mut().filter(|editor| editor.renaming.as_ref() == Some(&gone)) {
                        editor.renaming = None;
                    }
                    this.edit_profiles(Edit::Remove(gone.clone()), cx);
                })));
            setting_row(label, buttons, p)
        });
        let rows: Vec<_> = rows.collect();
        let none = rows.is_empty();
        let named = !editor.profile_name.read(cx).value().trim().is_empty();
        let word = t(if editor.renaming.is_some() { "rename" } else { "profile_save" });
        let (list, name) = (editor.saved.clone(), game.name.clone());
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(hint(t("profiles_hint"), p))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(Input::new(&editor.profile_name).h(px(34.)).rounded(px(8.)).bg(p.field)))
                    .child(
                        pill("profile-save", word, Look::Main, named, p)
                            .when(named, |b| b.on_click(cx.listener(|this, _, window, cx| this.name_profile(window, cx)))),
                    ),
            )
            .child(if none { hint(t("no_profiles"), p) } else { card(p).children(rows) })
            .child(
                chips()
                    .child(
                        pill("profile-import", t("profile_import"), Look::Plain, true, p)
                            .on_click(cx.listener(|this, _, _, cx| this.import_profiles(cx))),
                    )
                    .child(pill("profile-export", t("profile_export"), Look::Plain, !none, p).when(!none, |b| {
                        b.on_click(cx.listener(move |this, _, _, cx| this.export_profiles(list.clone(), &name, cx)))
                    })),
            )
    }

    /// Reads the counts of an earlier download.
    pub(super) fn read_community(&mut self, cx: &mut Context<Self>) {
        if self.community.is_some() || self.counting.is_some() {
            return;
        }
        let saved = cx.background_spawn(async { community::saved() });
        cx.spawn(async move |this, cx| {
            let saved = saved.await;
            this.update(cx, |this, cx| {
                if this.community.is_none() {
                    this.community = saved;
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn get_community(&mut self, cx: &mut Context<Self>) {
        if self.counting.is_some() {
            return;
        }
        let (net, progress) = (self.net(), Arc::<Progress>::default());
        let from = self.settings.reports.clone();
        let old = self.community.as_ref().and_then(|all| all.archive_of(&from));
        self.counting = Some(progress.clone());
        self.notice = None;
        let work = cx.background_spawn(async move { community::fetch(&from, old.as_deref(), &net, &progress) });
        self.redraw_while(|this| this.counting.is_some(), cx);
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| {
                this.counting = None;
                match result {
                    Ok(Some(all)) => this.community = Some(all),
                    Ok(None) => this.say(t("community_current").into()),
                    Err(e) => this.fail("community_failed", e),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Puts the facts for a report in the clipboard and opens the form.
    fn report(&mut self, game: Game, options: String, cx: &mut Context<Self>) {
        let tool = self.tool_of(&game).map(|tool| self.tool_label(tool)).unwrap_or_default();
        let url = format!("https://www.protondb.com/contribute?appId={}", game.app_id);
        // Finding the graphics cards starts programs.
        let text = cx.background_spawn(async move { help::protondb_report(&game, &tool, &options) });
        cx.spawn(async move |this, cx| {
            let text = text.await;
            this.update(cx, |this, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                cx.open_url(&url);
                this.say(t("report_copied").into());
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn community_page(&self, game: &Game, draft: &str, p: Palette, cx: &mut Context<Self>) -> Div {
        let (chosen, options) = (game.clone(), draft.to_owned());
        let report = pill("report", t("report_copy"), Look::Plain, true, p)
            .on_click(cx.listener(move |this, _, _, cx| this.report(chosen.clone(), options.clone(), cx)));
        let busy = self.counting.as_ref();
        let word = match (busy, &self.community) {
            // Counting takes a while after the last byte.
            (Some(progress), _) if progress.fraction() < 1. => format!("{:.0}%", progress.fraction() * 100.),
            (Some(_), _) => t("waiting").into(),
            (None, Some(_)) => t("community_update").into(),
            (None, None) => t("community_get").into(),
        };
        let get = pill("community", word, Look::Plain, busy.is_none(), p)
            .when(busy.is_none(), |b| b.on_click(cx.listener(|this, _, _, cx| this.get_community(cx))));
        let date = self.community.as_ref().map(|all| t("community_date").replace("{}", &all.date()));
        let about = div().child(t("community")).child(hint(date.unwrap_or_else(|| t("community_hint").into()), p));
        let page = div().flex().flex_col().gap_3().child(
            card(p)
                .child(setting_row(div().child(t("protondb_report")).child(hint(t("protondb_report_hint"), p)), report, p))
                .child(setting_row(about, get, p)),
        );
        match &self.community {
            Some(all) => page.child(self.community_list(all, game, draft, p, cx)),
            None => page,
        }
    }

    fn community_list(&self, all: &Community, game: &Game, draft: &str, p: Palette, cx: &mut Context<Self>) -> Div {
        let list = div().flex().flex_col().gap_2();
        let Some(reports) = all.game(game.app_id) else {
            return list.child(hint(t("community_none"), p));
        };
        let best = reports.best().map(|(name, yes, count)| {
            [name, &yes.to_string(), &count.to_string()].iter().fold(t("community_best").to_owned(), |text, word| text.replacen("{}", word, 1))
        });
        let versions: Vec<_> = reports.versions.iter().map(|(version, count)| format!("{version} ({count})")).collect();
        let rows = reports.options.iter().enumerate().map(|(nth, (options, count))| {
            let (same, options) = (draft.trim() == options, options.clone());
            let label = div().min_w_0().child(options.clone()).child(hint(t("community_count").replace("{}", &count.to_string()), p));
            let button = pill(("community-use", nth), t("use"), look(same), !same, p)
                .when(!same, |b| b.on_click(cx.listener(move |this, _, window, cx| this.set_draft(options.clone(), window, cx))));
            setting_row(label, button, p)
        });
        let rows: Vec<_> = rows.collect();
        list.children(best.map(|best| div().child(best)))
            .when(!versions.is_empty(), |list| list.child(hint(format!("{}: {}", t("community_versions"), versions.join(", ")), p)))
            .when(!rows.is_empty(), |list| list.child(hint(t("community_warning"), p)).child(card(p).children(rows)))
    }
}
