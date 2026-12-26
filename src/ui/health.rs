//! The page that checks the computer and finds what can be deleted.

use std::path::{Path, PathBuf};

use gpui::ClipboardItem;

use super::*;
use crate::system::Check;

/// What nothing uses any more, with the size of each.
#[derive(Default)]
pub struct Unused {
    builds: Vec<(Entry, u64)>,
    prefixes: Vec<(PathBuf, u64)>,
}

/// A command the user runs in a terminal, with a button that copies it.
fn command_row(id: impl Into<gpui::ElementId>, command: String, p: Palette) -> Div {
    let copied = command.clone();
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(div().flex_1().min_w_0().px_2().py_1().rounded(px(6.)).bg(p.stripe).font_family("monospace").text_size(px(12.)).child(command))
        .child(pill(id, t("copy"), Look::Plain, true, p).on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()))))
}

fn check_row(nth: usize, check: &Check, p: Palette) -> Div {
    let (word, colour) = if check.ok { ("check_ok", p.success) } else { ("check_fix", p.warning) };
    div()
        .flex()
        .flex_col()
        .gap_2()
        .px_4()
        .py_3()
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(t(check.name))
                        .when(!check.found.is_empty(), |cell| cell.child(div().text_size(px(11.)).text_color(p.muted).child(check.found.clone()))),
                )
                .child(tag_label(t(word), colour, p)),
        )
        .when(!check.ok, |row| {
            row.child(div().text_size(px(12.)).text_color(p.muted).child(t(check.problem)))
                .children(check.fix.clone().map(|fix| command_row(("copy-fix", nth), fix, p)))
        })
}

impl Manager {
    /// Runs one slow job on files, and shows how it ended.
    pub(super) fn tidy<T: Send + 'static>(
        &mut self,
        job: impl FnOnce() -> proton::Result<T> + Send + 'static,
        done: impl FnOnce(&mut Self, T) + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.tidying {
            return;
        }
        self.tidying = true;
        self.confirming = None;
        self.notice = None;
        let result = cx.background_spawn(async move { job() });
        cx.spawn(async move |this, cx| {
            let result = result.await;
            this.update(cx, |this, cx| {
                this.tidying = false;
                match result {
                    Ok(value) => done(this, value),
                    Err(e) => this.fail("cleanup_failed", e),
                }
                this.read_games();
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub(super) fn back_up(&mut self, name: String, prefix: PathBuf, cx: &mut Context<Self>) {
        let job = move || cleanup::back_up(&name, &prefix);
        self.tidy(job, |this, path| this.say(format!("{}: {}", t("backup_saved"), path.display())), cx);
    }

    /// Asks for a second click, and is true once that came.
    pub(super) fn confirmed(&mut self, path: &Path, cx: &mut Context<Self>) -> bool {
        let sure = self.confirming.as_deref() == Some(path);
        self.confirming = (!sure).then(|| path.to_owned());
        cx.notify();
        sure
    }

    fn find_unused(&mut self, cx: &mut Context<Self>) {
        let Some(launcher) = self.launcher.clone() else {
            return;
        };
        // Any version can be the default of the other launchers.
        let known = self.unread.is_empty() && (self.is_steam() || (self.has_library() && self.games.iter().all(|game| game.tool.is_some())));
        let builds: Vec<(Entry, PathBuf)> = self
            .installed_tools
            .iter()
            .filter(|tool| known && !matches!(tool.origin, Origin::Steam(_)) && self.used_by(tool) == 0)
            .filter_map(|tool| Some((tool.clone(), self.installed.folder_of(tool)?.to_owned())))
            .collect();
        let others = self.launchers.clone();
        let job = move || {
            // The other launchers can run games with the versions of this one.
            let mut unused = Vec::new();
            for (tool, folder) in builds {
                if proton::users(&others, &folder)?.is_empty() {
                    unused.push((tool, proton::size_of(&folder)));
                }
            }
            let prefixes = if launcher.kind == Kind::Steam { cleanup::leftovers(&launcher.root)? } else { Vec::new() };
            let prefixes = prefixes.into_iter().map(|path| (path.clone(), proton::size_of(&path))).collect();
            Ok(Unused { builds: unused, prefixes })
        };
        self.tidy(job, |this, unused| this.unused = Some(unused), cx);
        // A version could look unused only because its game could not be read.
        if let Some(why) = self.unread.first().cloned() {
            self.fail("unread_files", why);
        }
    }

    fn delete_leftover(&mut self, prefix: PathBuf, cx: &mut Context<Self>) {
        let Some(root) = self.launcher.as_ref().map(|launcher| launcher.root.clone()) else {
            return;
        };
        if self.tidying || !self.confirmed(&prefix, cx) {
            return;
        }
        let gone = prefix.clone();
        let done = move |this: &mut Self, ()| {
            if let Some(unused) = &mut this.unused {
                unused.prefixes.retain(|(path, _)| *path != gone);
            }
            this.say(t("prefix_deleted").into());
        };
        self.tidy(move || cleanup::remove_leftover(&root, &prefix), done, cx);
    }

    fn delete_backup(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !self.tidying && self.confirmed(&path, cx) {
            self.tidy(move || Ok(std::fs::remove_file(path)?), |this, ()| this.say(t("backup_deleted").into()), cx);
        }
    }

    fn backups_card(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let ready = !self.tidying;
        card(p).children(self.backups.iter().enumerate().map(|(nth, backup)| {
            let label = div()
                .flex_1()
                .min_w_0()
                .child(div().truncate().child(backup.name.clone()))
                .child(div().text_size(px(11.)).text_color(p.muted).child(format!("{} · {}", backup.time, size_text(backup.size))));
            let sure = self.confirming.as_ref() == Some(&backup.path);
            let path = backup.path.clone();
            let delete = pill(("delete-backup", nth), t(if sure { "delete_saves" } else { "delete" }), Look::Danger, ready, p)
                .when(ready, |b| b.on_click(cx.listener(move |this, _, _, cx| this.delete_backup(path.clone(), cx))));
            setting_row(label, delete, p)
        }))
    }

    pub(super) fn system_view(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let checks = self.system.checks.iter().enumerate();
        let part = |title: &'static str, words: &'static str| {
            div().flex().flex_col().gap_2().child(heading(title, p)).child(div().px_2().text_size(px(12.)).text_color(p.muted).child(words))
        };
        div().flex_1().min_h_0().overflow_y_scrollbar().child(
            div().w_full().flex().justify_center().child(
                div()
                    .w(px(640.))
                    .max_w_full()
                    .p_6()
                    .flex()
                    .flex_col()
                    .gap_5()
                    .child(part(t("system_check"), t("system_check_hint")).child(card(p).children(checks.map(|(nth, check)| check_row(nth, check, p)))))
                    .when(self.launcher.is_some(), |page| page.child(part(t("cleanup"), t("cleanup_hint")).child(self.cleanup_card(p, cx))))
                    .when(!self.backups.is_empty(), |page| page.child(part(t("backups"), t("backups_hint")).child(self.backups_card(p, cx))))
                    .child(part(t("report"), t("report_hint")).child(self.report_card(p, cx))),
            ),
        )
    }

    /// Copies what a problem report needs, without private details.
    pub(super) fn copy_report(&mut self, cx: &mut Context<Self>) {
        let (launchers, checks) = (self.launchers.clone(), self.system.checks.clone());
        let report = cx.background_spawn(async move { help::report(&launchers, &checks) });
        cx.spawn(async move |this, cx| {
            let report = report.await;
            this.update(cx, |this, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(report));
                this.say(t("report_copied").into());
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn report_card(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let ready = !self.tidying;
        let show = pill("show-report", t("show_report"), Look::Plain, ready, p).when(ready, |b| {
            b.on_click(cx.listener(|this, _, _, cx| {
                let (launchers, checks) = (this.launchers.clone(), this.system.checks.clone());
                this.tidy(move || Ok(help::report(&launchers, &checks)), |this, text| this.report = Some(text.into()), cx);
            }))
        });
        let Some(report) = self.report.clone() else {
            return card(p).child(setting_row(t("report_label"), show, p));
        };
        let copied = report.clone();
        let copy = pill("copy-report", t("copy"), Look::Main, true, p).on_click(cx.listener(move |this, _, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(copied.to_string()));
            this.say(t("report_copied").into());
            cx.notify();
        }));
        let text = div().p_4().font_family("monospace").text_size(px(11.)).child(report);
        card(p).child(setting_row(t("report_label"), div().flex().gap_2().child(show).child(copy), p)).child(text)
    }

    fn cleanup_card(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let ready = !self.tidying;
        let word = if ready { t("find_unused") } else { "…" };
        let find = pill("find-unused", word, Look::Plain, ready, p).when(ready, |b| b.on_click(cx.listener(|this, _, _, cx| this.find_unused(cx))));
        let mut card = card(p).child(setting_row(t("unused_label"), find, p));
        let Some(unused) = &self.unused else {
            return card;
        };
        let label = |name: String, kind: &'static str, size: u64| {
            div()
                .flex_1()
                .min_w_0()
                .child(div().truncate().child(name))
                .child(div().text_size(px(11.)).text_color(p.muted).child(format!("{} · {}", t(kind), size_text(size))))
        };
        let builds: Vec<_> = unused.builds.iter().filter(|(tool, _)| self.installed.folder_of(tool).is_some() && self.used_by(tool) == 0).collect();
        if builds.is_empty() && unused.prefixes.is_empty() {
            return card.child(setting_row(t("nothing_unused"), div(), p));
        }
        for (nth, (tool, size)) in builds.into_iter().enumerate() {
            let owned = tool.clone();
            let free = ready && self.removing.is_none();
            let delete = pill(("unused-build", nth), t("uninstall"), Look::Danger, free, p)
                .when(free, |b| b.on_click(cx.listener(move |this, _, _, cx| this.uninstall(owned.clone(), cx))));
            card = card.child(setting_row(label(tool.name.clone(), "unused_build", *size), delete, p));
        }
        for (nth, (path, size)) in unused.prefixes.iter().enumerate() {
            let sure = self.confirming.as_ref() == Some(path);
            let name = proton::folder_name(path);
            let (open, saved, saved_name, gone) = (path.clone(), path.clone(), name.clone(), path.clone());
            let buttons = div()
                .flex()
                .flex_none()
                .gap_2()
                .child(pill(("open-leftover", nth), t("open_folder"), Look::Plain, true, p).on_click(move |_, _, cx| cx.open_with_system(&open)))
                .child(
                    pill(("save-leftover", nth), t("back_up"), Look::Plain, ready, p)
                        .when(ready, |b| b.on_click(cx.listener(move |this, _, _, cx| this.back_up(saved_name.clone(), saved.clone(), cx)))),
                )
                .child(
                    pill(("leftover", nth), t(if sure { "delete_saves" } else { "delete" }), Look::Danger, ready, p)
                        .when(ready, |b| b.on_click(cx.listener(move |this, _, _, cx| this.delete_leftover(gone.clone(), cx)))),
                );
            card = card.child(setting_row(label(format!("{} {name}", t("app_id")), "leftover_prefix", *size), buttons, p));
        }
        card.when(!unused.prefixes.is_empty(), |card| {
            card.child(div().px_4().py_3().text_size(px(12.)).text_color(p.warning).child(t("saves_warning")))
        })
    }
}
