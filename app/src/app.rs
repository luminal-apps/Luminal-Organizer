//! The app's state, and everything that changes the tasks.
use crate::canvas::Canvas;
use crate::day::DayBox;
use crate::drag::{Drag, Place};
use crate::panels::LicensePage;
use crate::{icons::Icons, platform, theme, touch::DoubleTap};
use eframe::egui::{self, FontData, FontDefinitions, FontFamily, Rect, pos2};
use organizer_core::{
    DateTime, Document, Erased, Item, Lang, Moved, Msg, Removed, Restored, Scheduled, Status, ThemeId, TimeFormat,
    i18n::{added_and_deleted, task_count},
    store::{self, Store, Unusable},
    tidy_name,
};
use std::{collections::HashSet, path::Path, sync::Arc, time::Duration};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Actions,
    Layers,
    History,
    Info,
    Settings,
}

/// What a name is asked for.
#[derive(Clone, Copy)]
pub enum Ask {
    AddTask(u64, Status),
    AddGroup,
    AdjustGroup(u64),
}

/// The open dialog, with all that belongs to it.
pub enum Dialog {
    /// One name. The box is there only in the preview: on Android, Java shows its own and answers later.
    Name(Ask, Option<TextBox>),
    /// "Task adjustments" of this task. The box is as above.
    Task(u64, Option<TaskBox>),
    /// Whether to delete this group.
    DeleteGroup(u64),
    /// Whether to replace everything with this document, read from a file.
    Import(Document),
    /// "Day schedule".
    Day(DayBox),
    /// Whether the tasks of an earlier schedule may go.
    ReplaceDay(DayBox),
    /// Whether to reset the form of "Day schedule".
    ResetDay,
}

/// What the Undo of a message takes back.
pub enum Undo {
    Delete(Removed),
    Restore(Vec<Restored>),
    Erase(Erased),
    Move(Moved),
    Schedule(Scheduled),
}

pub struct Toast {
    pub text: String,
    pub undo: Option<Undo>,
    pub until: f64,
}

/// The preview's own text box, where the system has none.
pub struct TextBox {
    pub title: &'static str,
    /// What is written above the field; may be empty.
    pub caption: &'static str,
    pub ok: &'static str,
    pub text: String,
    /// Focus the field: true at first for a new name, not for one that is there already.
    pub fresh: bool,
}

/// The preview's own "Task adjustments". On Android it is `MainActivity.adjustTask`.
pub struct TaskBox {
    pub name: String,
    /// The date and time as typed; empty for none.
    pub when: String,
}

pub struct App {
    pub doc: Document,
    store: Store,
    /// Saving would destroy a stored file that could not be read.
    read_only: bool,
    pub system_lang: Lang,
    pub icons: Icons,
    pub tab: Tab,
    pub selected: Option<Item>,
    pub double_tap: DoubleTap,
    /// The task or group being dragged in the tree.
    pub drag: Option<Drag>,
    /// Where the tree scrolls to next.
    pub tree_scroll: Option<f32>,
    /// The checked rows of the History panel, by task.
    pub checked: HashSet<u64>,
    /// The row checked by the last tap: holding another one checks all between them.
    pub range_start: Option<u64>,
    pub canvas: Canvas,
    /// Whether the tips in Info are unfolded.
    pub tips_open: bool,
    pub licenses_open: bool,
    /// The full licence texts, while Info shows them.
    pub license_page: Option<LicensePage>,
    /// One at a time: see `App::can_open`.
    pub dialog: Option<Dialog>,
    pub toast: Option<Toast>,
    pending_toast: Option<Msg>,
    /// The theme the system bars and egui's own widgets were last set to.
    shown_theme: Option<ThemeId>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, dir: &Path, system_lang: Lang) -> Self {
        platform::set_context(&cc.egui_ctx);
        cc.egui_ctx.set_fonts(fonts());
        let store = Store::new(dir);
        let (mut doc, recovered, read_only) = match store.load(system_lang) {
            Ok(l) => (l.document, l.recovered, false),
            Err(e) => {
                log::error!("reading tasks: {e}");
                (Document::sample(system_lang), false, true)
            }
        };
        // For files from before there was a canvas.
        doc.lay_out();
        let pending_toast = if read_only { Some(Msg::SaveFailed) } else { recovered.then_some(Msg::Recovered) };
        App {
            doc,
            store,
            read_only,
            system_lang,
            icons: Icons::default(),
            tab: Tab::Actions,
            selected: None,
            double_tap: DoubleTap::default(),
            drag: None,
            tree_scroll: None,
            checked: HashSet::new(),
            range_start: None,
            canvas: Canvas::default(),
            tips_open: false,
            licenses_open: false,
            license_page: None,
            dialog: None,
            toast: None,
            pending_toast,
            shown_theme: None,
        }
    }

    pub fn lang(&self) -> Lang {
        self.doc.settings.language.unwrap_or(self.system_lang)
    }

    pub fn t(&self, msg: Msg) -> &'static str {
        msg.text(self.lang())
    }

    pub fn theme(&self) -> theme::Theme {
        theme::theme(self.doc.settings.theme)
    }

    /// Stores the document. To be called after every change.
    pub fn save(&mut self) {
        self.doc.lay_out();
        if !self.try_save(&self.doc) {
            self.pending_toast = Some(Msg::SaveFailed);
        }
    }

    fn try_save(&self, doc: &Document) -> bool {
        !self.read_only && self.store.save(doc).inspect_err(|e| log::error!("saving tasks: {e}")).is_ok()
    }

    pub fn export(&mut self) {
        // The tasks on screen are not the user's then: they must not pass for a backup.
        if self.read_only {
            self.pending_toast = Some(Msg::ExportFailed);
        } else {
            platform::pick_export();
        }
    }

    /// Goes on with an export or import once the system has answered.
    fn continue_files(&mut self) {
        if let Some(target) = platform::take_export_target() {
            match store::to_json(&self.doc) {
                Ok(data) if !self.read_only => platform::write_export(&target, &data),
                _ => self.pending_toast = Some(Msg::ExportFailed),
            }
        }
        if let Some(ok) = platform::take_exported() {
            self.pending_toast = Some(if ok { Msg::Exported } else { Msg::ExportFailed });
        }
        // A file that arrives while a dialog is open waits until that is closed.
        if self.can_open()
            && let Some(data) = platform::take_import()
        {
            match data.map(|d| store::parse(&d)) {
                Some(Ok(doc)) => self.dialog = Some(Dialog::Import(doc)),
                Some(Err(Unusable::Unreadable)) => self.pending_toast = Some(Msg::ImportUnreadable),
                Some(Err(Unusable::Newer)) => self.pending_toast = Some(Msg::ImportNewer),
                None => self.pending_toast = Some(Msg::ImportFailed),
            }
        }
    }

    /// Replaces everything, once the new document is safely stored.
    pub fn import(&mut self, mut doc: Document) {
        doc.lay_out();
        if !self.try_save(&doc) {
            self.pending_toast = Some(Msg::SaveFailed);
            return;
        }
        self.doc = doc;
        // These belong to the old document, whose ids mean other items in the new one.
        self.selected = None;
        self.checked.clear();
        self.canvas = Canvas::default();
        self.toast = None;
        self.pending_toast = Some(Msg::Imported);
    }

    pub fn say(&mut self, ctx: &egui::Context, msg: Msg, undo: Option<Undo>) {
        self.say_text(ctx, self.t(msg).to_owned(), undo);
    }

    /// Says what happened to a number of tasks, with Undo.
    fn say_count(&mut self, ctx: &egui::Context, msg: Msg, n: usize, undo: Undo) {
        self.say_text(ctx, format!("{}: {}", self.t(msg), task_count(self.lang(), n)), Some(undo));
    }

    /// Says how many tasks a schedule added and deleted.
    pub fn say_scheduled(&mut self, ctx: &egui::Context, scheduled: Scheduled) {
        let text = added_and_deleted(self.lang(), scheduled.added.len(), scheduled.deleted());
        self.say_text(ctx, text, Some(Undo::Schedule(scheduled)));
    }

    fn say_text(&mut self, ctx: &egui::Context, text: String, undo: Option<Undo>) {
        let seconds = if undo.is_some() { 6.0 } else { 3.0 };
        self.toast = Some(Toast { text, undo, until: ctx.input(|i| i.time) + seconds });
    }

    /// Whether no dialog is open. A second one would take the answer meant for the first, and on Android quick
    /// taps can ask for one before the first is on screen.
    fn can_open(&self) -> bool {
        self.dialog.is_none()
    }

    pub fn ask(&mut self, what: Ask) {
        if !self.can_open() {
            return;
        }
        let (title, caption, initial, ok) = match what {
            Ask::AddTask(..) => (Msg::NewTask, "", "", Msg::Ok),
            Ask::AddGroup => (Msg::NewGroup, "", "", Msg::Ok),
            Ask::AdjustGroup(id) => match self.doc.group(id) {
                Some(g) => (Msg::GroupAdjustments, self.t(Msg::Name), g.name.as_str(), Msg::Save),
                None => return,
            },
        };
        let (title, ok, text) = (self.t(title), self.t(ok), initial.to_owned());
        let native = platform::ask_text(&self.theme(), title, caption, &text, ok, self.t(Msg::Cancel));
        let text_box = (!native).then_some(TextBox { title, caption, ok, fresh: text.is_empty(), text });
        self.dialog = Some(Dialog::Name(what, text_box));
    }

    /// Opens "Task adjustments", a window of its own, for the name and the date.
    pub fn adjust_task(&mut self, id: u64) {
        if !self.can_open() {
            return;
        }
        let Some((name, when)) = self.doc.task(id).map(|t| (t.title.clone(), t.when)) else { return };
        let texts = platform::TaskTexts {
            title: self.t(Msg::TaskAdjustments),
            name: self.t(Msg::NameContent),
            date: self.t(Msg::DateTime),
            no_date: self.t(Msg::NoDate),
            clear_date: self.t(Msg::ClearDate),
            save: self.t(Msg::Save),
            cancel: self.t(Msg::Cancel),
        };
        let native = platform::adjust_task(&self.theme(), &texts, &name, when, self.lang(), self.doc.settings.time_format);
        let task_box = (!native).then(|| TaskBox { name, when: when.map_or(String::new(), |w| w.to_string().replace('T', " ")) });
        self.dialog = Some(Dialog::Task(id, task_box));
    }

    /// Does what the name was asked for.
    pub fn answer(&mut self, asked: Ask, text: &str) {
        let text = tidy_name(text);
        if text.is_empty() {
            return;
        }
        match asked {
            Ask::AddTask(group, status) => self.selected = self.doc.add_task(group, status, &text).map(Item::Task),
            Ask::AddGroup => self.selected = Some(Item::Group(self.doc.add_group(&text))),
            Ask::AdjustGroup(id) => self.doc.rename(Item::Group(id), &text),
        }
        self.save();
    }

    /// Saves what was entered in "Task adjustments".
    pub fn answer_task(&mut self, id: u64, name: &str, when: Option<DateTime>) {
        let name = tidy_name(name);
        // A task can't be without a name: it keeps the old one.
        if !name.is_empty() {
            self.doc.rename(Item::Task(id), &name);
        }
        self.doc.set_when(id, when);
        self.save();
    }

    /// Where a new task goes: the selected status, or the ideas of the selected group.
    pub fn add_target(&self) -> Option<(u64, Status)> {
        match self.selected? {
            Item::Group(g) => Some((g, Status::Ideas)),
            Item::List(g, s) => Some((g, s)),
            Item::Task(t) => self.doc.locate(t).map(|(g, s, _)| (g, s)),
        }
    }

    pub fn move_selected(&mut self, ctx: &egui::Context, to: Status) {
        match self.selected {
            Some(Item::Task(t)) => {
                if self.doc.move_task(t, to) {
                    self.save();
                }
            }
            // The status stays selected: following the tasks would mix them with those already there.
            Some(item @ Item::List(group, from)) => {
                if self.doc.count(item) == 0 {
                    self.say(ctx, Msg::StatusEmpty, None);
                } else if let Some(moved) = self.doc.move_all(group, from, to) {
                    self.save();
                    self.say_count(ctx, Msg::Moved, moved.tasks.len(), Undo::Move(moved));
                }
            }
            _ => self.say(ctx, Msg::SelectTask, None),
        }
    }

    /// The half-filled circle: the settings of the selected group or task.
    pub fn adjust_selected(&mut self, ctx: &egui::Context) {
        match self.selected {
            Some(Item::Group(id)) => self.ask(Ask::AdjustGroup(id)),
            Some(Item::Task(id)) => self.adjust_task(id),
            _ => self.say(ctx, Msg::SelectGroupOrTask, None),
        }
    }

    pub fn delete_selected(&mut self, ctx: &egui::Context) {
        match self.selected {
            None => self.say(ctx, Msg::SelectTask, None),
            Some(item @ Item::List(..)) => {
                let n = self.doc.count(item);
                if let Some(removed) = self.doc.remove(item) {
                    self.save();
                    self.say_count(ctx, Msg::Deleted, n, Undo::Delete(removed));
                } else {
                    self.say(ctx, Msg::StatusEmpty, None);
                }
            }
            Some(Item::Group(id)) if self.can_open() => self.dialog = Some(Dialog::DeleteGroup(id)),
            Some(Item::Group(_)) => {}
            Some(item @ Item::Task(_)) => self.delete(ctx, item),
        }
    }

    pub fn delete(&mut self, ctx: &egui::Context, item: Item) {
        if let Some(removed) = self.doc.remove(item) {
            self.selected = match &removed {
                Removed::Task { group, status, index, .. } => self.doc.neighbour(*group, *status, *index),
                _ => None,
            };
            self.save();
            self.say(ctx, Msg::Deleted, Some(Undo::Delete(removed)));
        }
    }

    pub fn undo(&mut self) {
        match self.toast.take().and_then(|t| t.undo) {
            Some(Undo::Delete(removed)) => {
                if let Some(item) = self.doc.restore(removed) {
                    // Rows may have left the history.
                    let history = &self.doc.history;
                    self.checked.retain(|id| history.iter().any(|d| d.task.id == *id));
                    self.selected = Some(item);
                    self.save();
                }
            }
            Some(Undo::Restore(restored)) => {
                if self.doc.undo_restore_all(restored) {
                    self.save();
                }
            }
            Some(Undo::Erase(erased)) => {
                self.doc.undo_erase(erased);
                self.save();
            }
            Some(Undo::Move(moved)) => {
                if self.doc.undo_move(&moved) {
                    self.save();
                }
            }
            Some(Undo::Schedule(scheduled)) => {
                if self.doc.undo_schedule(scheduled) {
                    self.save();
                }
            }
            None => {}
        }
    }

    /// Puts the checked tasks of the History panel back. The first becomes the selected one, to be seen in Actions.
    pub fn restore_checked(&mut self, ctx: &egui::Context) {
        let checked = std::mem::take(&mut self.checked);
        let restored = self.doc.restore_all_deleted(|id| checked.contains(&id));
        let Some(first) = restored.first() else {
            self.say(ctx, Msg::CheckDeleted, None);
            return;
        };
        self.selected = Some(Item::Task(first.task));
        self.save();
        // Also replaces the Undo of a deletion, which could put the same tasks back a second time.
        self.say_count(ctx, Msg::Restored, restored.len(), Undo::Restore(restored));
    }

    /// Checks every row of the History panel, or none if all were checked.
    pub fn check_all_deleted(&mut self) {
        if self.checked.len() == self.doc.history.len() {
            self.checked.clear();
        } else {
            self.checked = self.doc.history.iter().map(|d| d.task.id).collect();
        }
    }

    /// Puts a dragged task or group in its new place.
    pub fn drop_at(&mut self, item: Item, place: Place) {
        let changed = match (item, place) {
            (Item::Task(id), Place::Task(group, status, index)) => self.doc.place_task(id, group, status, index),
            (Item::Group(id), Place::Group(index)) => self.doc.place_group(id, index),
            _ => false,
        };
        if changed {
            self.save();
        }
    }

    /// Checks or unchecks a row of the History panel.
    pub fn toggle_deleted(&mut self, task: u64) {
        if self.checked.remove(&task) {
            self.range_start = None;
        } else {
            self.checked.insert(task);
            self.range_start = Some(task);
        }
    }

    /// Checks the rows of the History panel from the last tapped one to this one, or only this one if
    /// that one is no longer checked.
    pub fn check_deleted_range(&mut self, task: u64) {
        let start = *self.range_start.get_or_insert(task);
        let start = if self.checked.contains(&start) { start } else { task };
        self.range_start = Some(start);
        self.checked.extend(self.doc.deleted_range(start, task));
    }

    /// Deletes the checked tasks of the History panel for good, without asking, but with Undo.
    pub fn erase_checked(&mut self, ctx: &egui::Context) {
        if self.checked.is_empty() {
            self.say(ctx, Msg::CheckDeleted, None);
            return;
        }
        let checked = std::mem::take(&mut self.checked);
        let erased = self.doc.erase_deleted(|id| checked.contains(&id));
        self.save();
        // Also replaces an earlier Undo still on screen, which would bring erased tasks back.
        self.say_count(ctx, Msg::Deleted, erased.count(), Undo::Erase(erased));
    }

    /// Closes what is open on top, or else leaves the app.
    fn back(&mut self, ctx: &egui::Context) {
        if egui::Popup::is_any_open(ctx) {
            egui::Popup::close_all(ctx);
        } else if self.drag.take().is_some() {
            // Nothing moves.
        } else if matches!(self.dialog, Some(Dialog::DeleteGroup(_) | Dialog::Import(_) | Dialog::ResetDay)) {
            self.dialog = None;
        } else if matches!(self.dialog, Some(Dialog::Day(_) | Dialog::ReplaceDay(_))) {
            self.back_from_day();
        } else if self.tab == Tab::Info && self.license_page.take().is_some() {
            // Back to the rest of Info.
        } else {
            platform::leave();
        }
    }

    pub fn set_theme(&mut self, theme: ThemeId) {
        self.doc.settings.theme = theme;
        self.save();
    }

    pub fn set_time_format(&mut self, format: TimeFormat) {
        self.doc.settings.time_format = format;
        self.save();
    }

    pub fn set_language(&mut self, lang: Option<Lang>) {
        self.doc.settings.language = lang;
        self.save();
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some(text) = platform::take_text() {
            let asked = self.dialog.take_if(|d| matches!(d, Dialog::Name(..)));
            if let (Some(Dialog::Name(ask, _)), Some(text)) = (asked, text) {
                self.answer(ask, &text);
            }
        }
        if let Some(answer) = platform::take_task() {
            let asked = self.dialog.take_if(|d| matches!(d, Dialog::Task(..)));
            if let (Some(Dialog::Task(id, _)), Some((name, when))) = (asked, answer) {
                self.answer_task(id, &name, when);
            }
        }
        if let Some(when) = platform::take_date() {
            self.answer_date(when);
        }
        self.continue_files();
        // Android's Back.
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::BrowserBack)) {
            self.back(&ctx);
        }
        if self.selected.is_some_and(|s| !self.doc.exists(s)) {
            self.selected = None;
        }
        if let Some(msg) = self.pending_toast.take() {
            self.say(&ctx, msg, None);
        }
        let now = ctx.input(|i| i.time);
        match &self.toast {
            Some(t) if t.until <= now => self.toast = None,
            Some(t) => ctx.request_repaint_after(Duration::from_secs_f64(t.until - now)),
            None => {}
        }
        if self.shown_theme != Some(self.doc.settings.theme) {
            self.shown_theme = Some(self.doc.settings.theme);
            platform::set_light_bars(self.theme().light);
            ctx.set_visuals(visuals(&self.theme()));
        }
        // A press held longer is no tap. Shorter in the panels where holding a row does something.
        let max_tap = if matches!(self.tab, Tab::Actions | Tab::History) { 0.5 } else { 0.8 };
        ctx.options_mut(|o| o.input_options.max_click_duration = max_tap);
        let screen = ui.max_rect();
        ui.painter().rect_filled(screen, 0.0, self.theme().panel);
        let ppp = ctx.pixels_per_point();
        let [l, t, r, b] = platform::insets().map(|v| v as f32 / ppp);
        let safe = Rect::from_min_max(pos2(screen.left() + l, screen.top() + t), pos2(screen.right() - r, screen.bottom() - b));
        if safe.width() > 0.0 && safe.height() > 0.0 {
            self.show(ui, safe);
        }
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        crate::touch::repair(&mut raw.events, ctx.pointer_latest_pos());
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        self.theme().panel.to_normalized_gamma_f32()
    }
}

/// The theme for what egui draws itself: menus, dialogs and their buttons.
fn visuals(th: &theme::Theme) -> egui::Visuals {
    let mut v = if th.light { egui::Visuals::light() } else { egui::Visuals::dark() };
    v.override_text_color = Some(th.text);
    v.window_fill = th.panel;
    v.panel_fill = th.panel;
    v.window_stroke = egui::Stroke::new(1.0, th.edge);
    v.widgets.inactive.weak_bg_fill = th.sunken;
    v.widgets.hovered.weak_bg_fill = th.selected;
    v.widgets.active.weak_bg_fill = th.pressed;
    v.widgets.open.weak_bg_fill = th.selected;
    v
}

pub fn medium() -> FontFamily {
    FontFamily::Name("medium".into())
}

pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

fn fonts() -> FontDefinitions {
    let mut f = FontDefinitions::default();
    let regular: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
    for (name, bytes) in [
        ("inter", regular),
        ("inter-medium", include_bytes!("../assets/fonts/Inter-Medium.ttf")),
        ("inter-semibold", include_bytes!("../assets/fonts/Inter-SemiBold.ttf")),
        ("jetbrains", include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf")),
    ] {
        f.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    }
    // egui's own fonts stay behind ours, for emoji.
    let fallback = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let chain = |first: &str| std::iter::once(first.to_owned()).chain(fallback.iter().cloned()).collect::<Vec<_>>();
    f.families.insert(FontFamily::Proportional, chain("inter"));
    f.families.insert(medium(), chain("inter-medium"));
    f.families.insert(semibold(), chain("inter-semibold"));
    f.families.insert(FontFamily::Monospace, chain("jetbrains"));
    f
}
