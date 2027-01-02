//! The window "Day schedule": a form for the meals of a day, counted from the time of waking up.
use crate::app::{App, Dialog, Undo};
use crate::panels::{Frame, field_caption, font, label, paragraph, text};
use crate::theme::Theme;
use crate::widgets::{FIELD, check_row, clear_button, dropdown, field_box, small_button};
use crate::{clock, platform, theme};
use eframe::egui::{self, Align2, Color32, FontId, Id, Rect, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};
use organizer_core::{DateTime, DaySchedule, Item, Msg, Span, Status, brief, i18n};

/// The width of the cross in the field of the wake-up time.
const CLEAR: f32 = 34.0;

/// An interval of the form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Lunch,
    LunchWork,
    Dinner,
    DinnerWork,
}

/// The open window.
pub struct DayBox {
    form: DaySchedule,
    group: u64,
    wake_up: DateTime,
    /// The time was changed: a cross brings the present one back.
    changed: bool,
    /// The digit being typed: 0 is the hour, 1 and 2 are the minutes. The number pad is there as long.
    typing: Option<(Field, usize)>,
    /// The typed digit has just changed: bring it into view.
    follow: bool,
    /// The last tap was on an interval or the number pad. Any other one closes the pad.
    in_field: bool,
}

impl DayBox {
    fn span(&mut self, field: Field) -> &mut Span {
        match field {
            Field::Lunch => &mut self.form.lunch.after,
            Field::LunchWork => self.form.lunch.before(),
            Field::Dinner => &mut self.form.dinner.after,
            Field::DinnerWork => self.form.dinner.before(),
        }
    }

    /// Puts a digit in the marked place and marks the next one. Nothing happens if there is no such time.
    fn type_digit(&mut self, digit: u8) {
        let Some((field, place)) = self.typing else { return };
        if let Some(span) = self.span(field).with_digit(place, digit) {
            *self.span(field) = span;
            self.typing = Some((field, (place + 1).min(2)));
        }
    }

    /// Clears the marked digit and marks the one before it.
    fn erase_digit(&mut self) {
        let Some((field, place)) = self.typing else { return };
        if let Some(span) = self.span(field).with_digit(place, 0) {
            *self.span(field) = span;
        }
        self.typing = Some((field, place.saturating_sub(1)));
    }
}

/// A key of the number pad.
#[derive(Clone, Copy)]
enum Key {
    Digit(u8),
    Erase,
    Done,
}

use Key::{Digit, Done, Erase};
const PAD: [Key; 12] =
    [Digit(1), Digit(2), Digit(3), Digit(4), Digit(5), Digit(6), Digit(7), Digit(8), Digit(9), Done, Digit(0), Erase];
/// For a phone held sideways.
const FLAT_PAD: [Key; 12] =
    [Digit(1), Digit(2), Digit(3), Digit(4), Digit(5), Erase, Digit(6), Digit(7), Digit(8), Digit(9), Digit(0), Done];

impl App {
    /// Opens the window, with the form as it was confirmed last and the present time.
    pub fn open_day(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let form = self.doc.settings.day_schedule.clone();
        let selected = match self.selected {
            Some(Item::Group(g) | Item::List(g, _)) => Some(g),
            Some(Item::Task(t)) => self.doc.locate(t).map(|l| l.0),
            None => None,
        };
        let saved = form.group.filter(|g| self.doc.group(*g).is_some());
        let first = self.doc.groups.first().map(|g| g.id);
        let (Some(group), Some(wake_up)) = (saved.or(selected).or(first), clock::now()) else { return };
        self.dialog =
            Some(Dialog::Day(DayBox { form, group, wake_up, changed: false, typing: None, follow: false, in_field: false }));
    }

    /// Takes the time picked in Android's own windows.
    pub fn answer_date(&mut self, when: DateTime) {
        if let Some(Dialog::Day(day)) = &mut self.dialog {
            (day.wake_up, day.changed) = (when, true);
        }
    }

    /// Back in the window: closes the number pad first, then the window.
    pub fn back_from_day(&mut self) {
        self.dialog = match self.dialog.take() {
            Some(Dialog::Day(mut day)) => day.typing.take().map(|_| Dialog::Day(day)),
            Some(Dialog::ReplaceDay(day)) => Some(Dialog::Day(day)),
            other => other,
        };
    }

    pub fn day_dialog(&mut self, ui: &Ui, mut day: DayBox) -> Option<Dialog> {
        let screen = ui.ctx().content_rect().size();
        let width = (screen.x - 24.0).clamp(280.0, 384.0);
        let inner = width - 32.0;
        let flat = screen.y < 560.0;
        let pad = if flat { &FLAT_PAD } else { &PAD };
        let columns = if flat { 6 } else { 3 };
        let pad_height = if day.typing.is_some() { 12.0 + (pad.len() / columns) as f32 * FIELD } else { 0.0 };
        // What the title, the margins, the buttons and the system bars leave.
        let room = (screen.y - 200.0 - pad_height).max(FIELD);
        // A real keyboard works too.
        let typed = ui.input(|i| i.events.clone());
        for event in typed {
            match event {
                egui::Event::Text(s) => s.bytes().filter(u8::is_ascii_digit).for_each(|b| day.type_digit(b - b'0')),
                egui::Event::Key { key: egui::Key::Backspace, pressed: true, .. } => day.erase_digit(),
                _ => {}
            }
        }
        day.in_field = false;
        let th = self.theme();
        let frame = Frame { width, stray: false };
        let ((), cancel, ok) = self.dialog_frame(ui, "day", self.t(Msg::DaySchedule), self.t(Msg::Ok), frame, |ui| {
            egui::ScrollArea::vertical().max_height(room).show(ui, |ui| self.day_form(ui, &th, inner, &mut day));
            if day.typing.is_some() {
                ui.add_space(12.0);
                number_pad(ui, &th, inner, pad, columns, &mut day);
            }
        });
        // Not when a finger only scrolls.
        if day.typing.is_some() && !day.in_field && ui.input(|i| i.pointer.any_click()) {
            day.typing = None;
            ui.ctx().request_repaint();
        }
        if ok {
            if !self.doc.scheduled(day.group, self.lang()).is_empty() {
                day.typing = None;
                ui.ctx().request_repaint();
                return Some(Dialog::ReplaceDay(day));
            }
            self.add_day(ui.ctx(), day);
            return None;
        }
        (!cancel).then_some(Dialog::Day(day))
    }

    fn day_form(&self, ui: &mut Ui, th: &Theme, width: f32, day: &mut DayBox) {
        let format = self.doc.settings.time_format;
        field_caption(ui, self.t(Msg::Group), th.text);
        let groups: Vec<(u64, String)> = self.doc.groups.iter().map(|g| (g.id, brief(&g.name))).collect();
        if let Some(group) = dropdown(ui, th, "day-group", width, day.group, &groups) {
            day.group = group;
        }
        ui.add_space(10.0);
        field_caption(ui, self.t(Msg::WakeUpTime), th.text);
        let (row, _) = ui.allocate_exact_size(vec2(width, FIELD), Sense::hover());
        let button = vec2(68.0, FIELD);
        let field = row.with_max_x(row.right() - 2.0 * (button.x + 4.0));
        let re = ui.interact(field, Id::unique("day-wake-up"), Sense::click());
        field_box(ui, th, field, re.is_pointer_button_down_on(), false);
        let when = i18n::date_time(self.lang(), format, day.wake_up, false);
        label(ui, field.left_center() + vec2(10.0, 0.0), &when, font(15.0), th.text, field.width() - 10.0 - CLEAR, 1);
        if day.changed
            && clear_button(ui, th, field.with_min_x(field.right() - CLEAR), Id::unique("day-now"))
            && let Some(now) = clock::now()
        {
            (day.wake_up, day.changed) = (now, false);
        }
        if re.clicked() {
            platform::pick_date(day.wake_up, self.lang(), th.light, format);
        }
        for (i, (msg, minutes)) in [(Msg::Minus30, -30), (Msg::Minus10, -10)].into_iter().enumerate() {
            let at = pos2(field.right() + 4.0 + i as f32 * (button.x + 4.0), row.top());
            if small_button(ui, th, Rect::from_min_size(at, button), Id::unique(("day-minus", i)), self.t(msg)) {
                (day.wake_up, day.changed) = (day.wake_up.plus_minutes(minutes), true);
            }
        }
        ui.add_space(12.0);
        let (line, _) = ui.allocate_exact_size(vec2(width, 8.0), Sense::hover());
        ui.painter().hline(line.x_range(), line.top(), Stroke::new(1.0, th.line));

        let (lunch, dinner) = (Msg::LunchCooked, Msg::DinnerCooked);
        for (i, field, after, cooked) in [
            (0, Field::LunchWork, Msg::BeforeLunch, Some(lunch)),
            (1, Field::Lunch, Msg::AfterWakingUp, None),
            (2, Field::DinnerWork, Msg::BeforeDinner, Some(dinner)),
            (3, Field::Dinner, Msg::AfterLunch, None),
        ] {
            if let Some(msg) = cooked {
                let meal = if msg == lunch { &mut day.form.lunch } else { &mut day.form.dinner };
                if check_row(ui, th, width, self.t(msg), meal.cooked) {
                    meal.cooked = !meal.cooked;
                }
            }
            // After the checkbox, which changes it.
            let (name, at) = day.form.tasks(day.wake_up)[i];
            let time =
                if at.same_day(day.wake_up) { i18n::time(format, at) } else { i18n::date_time(self.lang(), format, at, false) };
            let texts = [self.t(name), self.t(after), &format!("→ {time}")];
            interval_row(ui, th, width, field, texts, day);
        }
    }

    /// Asks before tasks are replaced. Cancel leads back to the form.
    pub fn replace_day_dialog(&mut self, ui: &Ui, day: DayBox) -> Option<Dialog> {
        let (lang, format, color) = (self.lang(), self.doc.settings.time_format, self.theme().text);
        let line = |t: &organizer_core::Task| match t.when {
            Some(when) => format!("•  {}, {}", brief(&t.title), i18n::date_time(lang, format, when, false)),
            None => format!("•  {}", brief(&t.title)),
        };
        let found = self.doc.scheduled(day.group, lang);
        let list = found.into_iter().map(line).collect::<Vec<_>>().join("\n");
        let group = self.doc.name(Item::Group(day.group)).map(brief).unwrap_or_default();
        let (title, replace) = (self.t(Msg::ReplaceTasks), self.t(Msg::Replace));
        let ((), cancel, ok) = self.dialog_frame(ui, "replace-day", title, replace, Frame::default(), |ui| {
            paragraph(ui, &group, FontId::new(15.0, crate::app::medium()), color, 1);
            paragraph(ui, self.t(Msg::ReplaceTasksQuestion), font(15.0), color, 4);
            paragraph(ui, &list, font(15.0), color, 10);
        });
        if ok {
            self.add_day(ui.ctx(), day);
            return None;
        }
        Some(if cancel { Dialog::Day(day) } else { Dialog::ReplaceDay(day) })
    }

    fn add_day(&mut self, ctx: &egui::Context, day: DayBox) {
        let form = DaySchedule { group: Some(day.group), ..day.form };
        if let Some(scheduled) = self.doc.add_schedule(form, day.wake_up, self.lang()) {
            self.selected = Some(Item::List(day.group, Status::Ideas));
            self.save();
            self.say_count(ctx, Msg::Added, scheduled.added.len(), Undo::Schedule(scheduled));
        }
    }

    pub fn reset_day_dialog(&mut self, ui: &Ui) -> Option<Dialog> {
        let color = self.theme().text;
        let (title, reset) = (self.t(Msg::DaySchedule), self.t(Msg::Reset));
        let ((), cancel, ok) = self.dialog_frame(ui, "reset-day", title, reset, Frame::default(), |ui| {
            paragraph(ui, self.t(Msg::ResetQuestion), font(15.0), color, 6);
        });
        if ok {
            self.doc.settings.day_schedule = DaySchedule::default();
            self.save();
            self.say(ui.ctx(), Msg::ResetDone, None);
        }
        (!cancel && !ok).then_some(Dialog::ResetDay)
    }
}

/// A row of the form: the name of the task, its interval, what that counts from, and at the right the time it gives.
fn interval_row(ui: &mut Ui, th: &Theme, width: f32, field: Field, texts: [&str; 3], day: &mut DayBox) {
    const DIGIT: f32 = 16.0;
    const COLON: f32 = 8.0;
    const BOX: f32 = 3.0 * DIGIT + COLON + 12.0;
    const GAP: f32 = 8.0;
    let (row, _) = ui.allocate_exact_size(vec2(width, 50.0), Sense::hover());
    let [name, after, time] = texts;
    let mid = row.center().y;
    let name = text(ui, name, font(15.0), th.text, width * 0.42, 2);
    let r = Rect::from_min_size(pos2(row.left() + name.size().x + GAP, mid - 19.0), vec2(BOX, 38.0));
    ui.painter().galley(pos2(row.left(), mid - name.size().y / 2.0), name, th.text);
    // Higher than the box, for fingers.
    let re =
        ui.interact(r.with_min_y(row.top()).with_max_y(row.bottom()), Id::unique(("day-interval", field as u8)), Sense::click());
    let place = day.typing.filter(|t| t.0 == field).map(|t| t.1);
    field_box(ui, th, r, re.is_pointer_button_down_on(), place.is_some());
    let mono = FontId::monospace(18.0);
    let left = |i: usize| r.left() + 6.0 + i as f32 * DIGIT + if i > 0 { COLON } else { 0.0 };
    for (i, digit) in day.span(field).digits().into_iter().enumerate() {
        let cell = Rect::from_min_size(pos2(left(i), mid - 13.0), vec2(DIGIT, 26.0));
        let mut ink = th.text;
        if place == Some(i) {
            ui.painter().rect_filled(cell, 3.0, theme::BUTTON);
            ink = Color32::WHITE;
        }
        ui.painter().text(cell.center(), Align2::CENTER_CENTER, digit, mono.clone(), ink);
    }
    let colon = pos2(left(1) - COLON / 2.0, mid);
    ui.painter().text(colon, Align2::CENTER_CENTER, ":", mono, th.muted);
    if re.clicked() {
        // The hour, or the first digit of the minutes.
        let minutes = re.interact_pointer_pos().is_some_and(|p| p.x > colon.x);
        day.typing = Some((field, usize::from(minutes)));
        day.follow = true;
        day.in_field = true;
    } else if place.is_some() && std::mem::take(&mut day.follow) {
        // A frame later, when the number pad has taken its room.
        ui.scroll_to_rect(row, None);
    }

    let x = r.right() + GAP;
    let after = text(ui, after, font(13.0), th.muted, row.right() - x, 1);
    let time = text(ui, time, font(14.0), th.text, row.right() - x, 1);
    // In one line if there is room for both.
    let apart = if x + after.size().x + GAP + time.size().x <= row.right() { 0.0 } else { 9.0 };
    ui.painter().galley(pos2(x, mid - apart - after.size().y / 2.0), after, th.muted);
    let at = pos2(row.right() - time.size().x, mid + apart - time.size().y / 2.0);
    ui.painter().galley(at, time, th.text);
}

/// The digits to type an interval with. Android's keyboard doesn't work well with egui.
fn number_pad(ui: &mut Ui, th: &Theme, width: f32, keys: &[Key], columns: usize, day: &mut DayBox) {
    let size = vec2(width / columns as f32, FIELD);
    for row in keys.chunks(columns) {
        let (r, _) = ui.allocate_exact_size(vec2(width, FIELD), Sense::hover());
        day.in_field |= ui.input(|i| i.pointer.interact_pos().is_some_and(|p| r.contains(p)));
        for (i, key) in row.iter().enumerate() {
            let b = Rect::from_min_size(r.min + vec2(i as f32 * size.x, 0.0), size);
            // A digit that can't be in the marked place is dim.
            let live = match (key, day.typing) {
                (Digit(digit), Some((field, place))) => day.span(field).with_digit(place, *digit).is_some(),
                _ => true,
            };
            let id = match key {
                Digit(d) => *d,
                Erase => 10,
                Done => 11,
            };
            let re = ui.interact(b, Id::unique(("number-pad", id)), Sense::click());
            let face = b.shrink(2.0);
            let fill = if live && re.is_pointer_button_down_on() { th.pressed } else { th.field };
            ui.painter().rect(face, 6.0, fill, Stroke::new(1.0, th.field_edge), egui::StrokeKind::Inside);
            let ink = if live { th.text } else { th.text.gamma_multiply(0.35) };
            let c = face.center();
            match key {
                Digit(d) => {
                    ui.painter().text(c, Align2::CENTER_CENTER, d, font(19.0), ink);
                }
                Erase => erase_sign(ui, c, ink),
                Done => crate::widgets::check_mark(ui, c, ink),
            }
            if re.clicked() {
                match key {
                    Digit(d) => day.type_digit(*d),
                    Erase => day.erase_digit(),
                    Done => day.typing = None,
                }
            }
        }
    }
}

/// The sign of a Backspace key.
fn erase_sign(ui: &Ui, c: egui::Pos2, ink: Color32) {
    let stroke = Stroke::new(1.5, ink);
    let outline = [(-10.0, 0.0), (-4.0, -7.0), (10.0, -7.0), (10.0, 7.0), (-4.0, 7.0)];
    ui.painter().add(Shape::closed_line(outline.map(|(x, y)| c + vec2(x, y)).to_vec(), stroke));
    for y in [-3.0, 3.0] {
        let cross = c + Vec2::X * 3.0;
        ui.painter().line_segment([cross + vec2(-3.0, y), cross + vec2(3.0, -y)], stroke);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day() -> DayBox {
        let wake_up = "2027-01-02T08:00".parse().unwrap();
        DayBox { form: DaySchedule::default(), group: 1, wake_up, changed: false, typing: None, follow: false, in_field: false }
    }

    #[test]
    fn digits_go_from_place_to_place() {
        let mut d = day();
        d.type_digit(3);
        assert_eq!(d.form, DaySchedule::default());
        d.typing = Some((Field::Lunch, 0));
        // 8 can't be the first digit of the minutes.
        for digit in [6, 8, 4, 5] {
            d.type_digit(digit);
        }
        assert_eq!(d.form.lunch.after, Span::new(6, 45));
        assert_eq!(d.typing, Some((Field::Lunch, 2)));
        for _ in 0..4 {
            d.erase_digit();
        }
        assert_eq!(d.form.lunch.after, Span::new(0, 0));
        assert_eq!(d.typing, Some((Field::Lunch, 0)));
    }

    #[test]
    fn the_checkbox_changes_which_interval_is_typed() {
        let mut d = day();
        d.typing = Some((Field::DinnerWork, 1));
        d.type_digit(3);
        d.form.dinner.cooked = true;
        d.typing = Some((Field::DinnerWork, 1));
        d.type_digit(1);
        assert_eq!((d.form.dinner.cook, d.form.dinner.prepare), (Span::new(1, 30), Span::new(0, 10)));
    }
}
