//! The day schedule: meals and their cooking, counted from the time of waking up.
use crate::{DateTime, Document, Lang, Msg, Removed, Status, Task};
use serde::{Deserialize, Serialize};

/// An interval of hours and minutes, up to 9:59: three digits. Stored in minutes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "u16", into = "u16")]
pub struct Span(u16);

impl Span {
    pub const fn new(hours: u16, minutes: u16) -> Span {
        let all = hours * 60 + minutes;
        Span(if all < 600 { all } else { 599 })
    }

    pub fn minutes(self) -> i64 {
        i64::from(self.0)
    }

    /// The hour, the tens of minutes, and the minutes.
    pub fn digits(self) -> [u8; 3] {
        [self.0 / 60, self.0 % 60 / 10, self.0 % 10].map(|d| d as u8)
    }

    /// The interval with another digit in this place, or `None` if there is no such time: an hour has 60 minutes.
    pub fn with_digit(self, place: usize, digit: u8) -> Option<Span> {
        let mut digits = self.digits();
        *digits.get_mut(place)? = digit;
        let [h, tens, ones] = digits.map(u16::from);
        (h < 10 && tens < 6 && ones < 10).then(|| Span::new(h, tens * 10 + ones))
    }
}

impl From<u16> for Span {
    fn from(minutes: u16) -> Span {
        Span::new(0, minutes)
    }
}

impl From<Span> for u16 {
    fn from(span: Span) -> u16 {
        span.0
    }
}

/// What the form says about one meal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meal {
    /// How long after waking up, or after the meal before.
    pub after: Span,
    /// The food is there already and needs only preparing. Otherwise it is cooked.
    pub cooked: bool,
    /// How long before the meal each of them starts. Both are kept, whichever is used.
    pub prepare: Span,
    pub cook: Span,
}

impl Meal {
    const fn after(hours: u16) -> Meal {
        Meal { after: Span::new(hours, 0), cooked: false, prepare: Span::new(0, 20), cook: Span::new(1, 0) }
    }

    /// The interval before the meal that is used now.
    pub fn before(&mut self) -> &mut Span {
        if self.cooked { &mut self.prepare } else { &mut self.cook }
    }
}

/// The form as it was last confirmed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DaySchedule {
    /// Where the tasks go. The group may be gone by now.
    pub group: Option<u64>,
    pub lunch: Meal,
    pub dinner: Meal,
}

impl Default for DaySchedule {
    fn default() -> Self {
        DaySchedule { group: None, lunch: Meal::after(7), dinner: Meal::after(5) }
    }
}

/// The names of all tasks a schedule can have.
const NAMES: [Msg; 6] = [Msg::CookLunch, Msg::PrepareLunch, Msg::Lunch, Msg::CookDinner, Msg::PrepareDinner, Msg::Dinner];

impl DaySchedule {
    /// The four tasks of a day: the work for lunch, lunch, the work for dinner, dinner.
    pub fn tasks(&self, wake_up: DateTime) -> [(Msg, DateTime); 4] {
        let meal = |meal: Meal, from: DateTime, cook: Msg, prepare: Msg| {
            let (work, before) = if meal.cooked { (prepare, meal.prepare) } else { (cook, meal.cook) };
            let at = from.plus_minutes(meal.after.minutes());
            (work, at.plus_minutes(-before.minutes()), at)
        };
        let (lunch_work, lunch_start, lunch) = meal(self.lunch, wake_up, Msg::CookLunch, Msg::PrepareLunch);
        let (dinner_work, dinner_start, dinner) = meal(self.dinner, lunch, Msg::CookDinner, Msg::PrepareDinner);
        [(lunch_work, lunch_start), (Msg::Lunch, lunch), (dinner_work, dinner_start), (Msg::Dinner, dinner)]
    }
}

/// A schedule that was added, with what is needed to undo that.
#[derive(Clone, Debug, PartialEq)]
pub struct Scheduled {
    pub added: Vec<u64>,
    /// The tasks it replaced, in the order of their removal.
    replaced: Vec<Removed>,
}

impl Scheduled {
    /// How many tasks of an earlier schedule were deleted.
    pub fn deleted(&self) -> usize {
        self.replaced.len()
    }
}

impl Document {
    /// The tasks of a group that a new schedule replaces: all with the name of one of its tasks, in any language,
    /// whatever their status and date.
    pub fn scheduled(&self, group: u64) -> Vec<&Task> {
        let tasks = self.group(group).into_iter().flat_map(|g| Status::ALL.into_iter().flat_map(|s| &g.list(s).tasks));
        let is_name = |title: &str| NAMES.iter().any(|n| Lang::ALL.iter().any(|lang| n.text(*lang) == title));
        tasks.filter(|t| is_name(t.title.trim())).collect()
    }

    /// Adds the tasks of a day to the ideas of the form's group, in the order of their times, and moves those of an
    /// earlier schedule to the history. Keeps the form for the next time. `None` when the group is gone.
    pub fn add_schedule(&mut self, form: DaySchedule, wake_up: DateTime, lang: Lang) -> Option<Scheduled> {
        let group = form.group.filter(|g| self.group(*g).is_some())?;
        let old: Vec<u64> = self.scheduled(group).iter().map(|t| t.id).collect();
        let replaced = old.into_iter().filter_map(|id| self.remove(crate::Item::Task(id))).collect();
        let mut tasks = form.tasks(wake_up);
        tasks.sort_by_key(|(_, when)| *when);
        let mut added = Vec::new();
        for (name, when) in tasks {
            let id = self.add_task(group, Status::Ideas, name.text(lang))?;
            self.set_when(id, Some(when));
            added.push(id);
        }
        self.settings.day_schedule = form;
        Some(Scheduled { added, replaced })
    }

    /// Takes the tasks of a schedule away again, without a trace in the history, and puts back those it replaced.
    /// The form stays as it is. False when nothing of that is left to do.
    pub fn undo_schedule(&mut self, scheduled: Scheduled) -> bool {
        let Scheduled { added, replaced } = scheduled;
        let mut changed = false;
        for id in added {
            changed |= self.remove(crate::Item::Task(id)).is_some();
            self.history.retain(|d| d.task.id != id);
        }
        // Backwards, so that each finds the place it had.
        for removed in replaced.into_iter().rev() {
            changed |= self.restore(removed).is_some();
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Item, store};

    fn at(s: &str) -> DateTime {
        s.parse().unwrap()
    }

    fn names(d: &Document, group: u64, status: Status) -> Vec<String> {
        d.group(group).unwrap().list(status).tasks.iter().map(|t| t.title.clone()).collect()
    }

    #[test]
    fn digits_are_replaced_one_by_one() {
        let s = Span::new(7, 5);
        assert_eq!(s.digits(), [7, 0, 5]);
        assert_eq!(s.with_digit(0, 9), Some(Span::new(9, 5)));
        assert_eq!(s.with_digit(1, 5), Some(Span::new(7, 55)));
        assert_eq!(s.with_digit(2, 9), Some(Span::new(7, 9)));
        for (place, digit) in [(1, 6), (0, 10), (2, 10), (3, 1)] {
            assert_eq!(s.with_digit(place, digit), None);
        }
        assert_eq!(Span::from(60_000), Span::new(9, 59));
    }

    #[test]
    fn times_count_from_waking_up() {
        let mut form = DaySchedule::default();
        let want = [
            (Msg::CookLunch, at("2026-12-31T22:30")),
            (Msg::Lunch, at("2026-12-31T23:30")),
            (Msg::CookDinner, at("2027-01-01T03:30")),
            (Msg::Dinner, at("2027-01-01T04:30")),
        ];
        assert_eq!(form.tasks(at("2026-12-31T16:30")), want);
        form.dinner.cooked = true;
        assert_eq!(form.tasks(at("2026-12-31T16:30"))[2], (Msg::PrepareDinner, at("2027-01-01T04:10")));
        // Each has an interval of its own.
        *form.dinner.before() = Span::new(0, 5);
        form.dinner.cooked = false;
        assert_eq!(*form.dinner.before(), Span::new(1, 0));
        assert_eq!(form.dinner.prepare, Span::new(0, 5));
    }

    #[test]
    fn a_new_schedule_replaces_the_old_one_and_undo_brings_it_back() {
        let mut d = Document::sample(Lang::En);
        let (group, other) = (d.groups[0].id, d.groups[2].id);
        let yesterday = DaySchedule { group: Some(group), ..Default::default() };
        d.add_schedule(yesterday.clone(), at("2027-01-01T08:00"), Lang::En).unwrap();
        // Some were done or moved, and others only look alike.
        let old = d.group(group).unwrap().ideas.tasks[1].id;
        d.move_task(old, Status::Active);
        d.add_task(group, Status::Ideas, "Lunch with Kim").unwrap();
        d.add_task(other, Status::Ideas, "Lunch").unwrap();
        d.lay_out();
        let before = d.clone();

        let mut today = yesterday;
        today.lunch.cooked = true;
        // Dinner is cooked before lunch here.
        today.dinner.after = Span::new(0, 30);
        assert_eq!(d.scheduled(group).len(), 4);
        let scheduled = d.add_schedule(today.clone(), at("2027-01-02T08:00"), Lang::En).unwrap();
        assert_eq!((scheduled.added.len(), scheduled.deleted()), (4, 4));
        assert_eq!(names(&d, group, Status::Active), [""; 0]);
        assert_eq!(names(&d, group, Status::Ideas), ["Lunch with Kim", "Cook dinner", "Prepare lunch", "Lunch", "Dinner"]);
        assert_eq!(names(&d, other, Status::Ideas), ["Lunch"]);
        assert_eq!(d.history.len(), 4);
        assert_eq!(d.settings.day_schedule, today);

        assert!(d.undo_schedule(scheduled));
        d.lay_out();
        assert_eq!((d.groups, d.history), (before.groups, before.history));
    }

    #[test]
    fn a_schedule_in_another_language_is_replaced_too() {
        let mut d = Document::sample(Lang::En);
        let group = d.groups[0].id;
        let form = DaySchedule { group: Some(group), ..Default::default() };
        for lang in [Lang::En, Lang::Ru, Lang::En] {
            d.add_schedule(form.clone(), at("2027-01-01T08:00"), lang).unwrap();
            let want = [Msg::CookLunch, Msg::Lunch, Msg::CookDinner, Msg::Dinner].map(|m| m.text(lang));
            assert_eq!(names(&d, group, Status::Ideas), want);
        }
    }

    #[test]
    fn without_its_group_nothing_is_added() {
        let mut d = Document::sample(Lang::En);
        let group = d.groups[0].id;
        d.remove(Item::Group(group));
        let before = d.clone();
        let form = DaySchedule { group: Some(group), ..Default::default() };
        assert_eq!(d.add_schedule(form, at("2027-01-01T08:00"), Lang::En), None);
        assert_eq!(d, before);
    }

    #[test]
    fn the_form_is_stored_and_may_be_missing() {
        let mut d = Document::sample(Lang::En);
        d.settings.day_schedule.lunch.cooked = true;
        d.settings.day_schedule.dinner.cook = Span::new(1, 15);
        assert_eq!(store::parse(&store::to_json(&d).unwrap()), Ok(d));
        let old = store::parse(br#"{"version":1,"next_id":1,"groups":[],"settings":{"theme":"Dark"}}"#).unwrap();
        assert_eq!(old.settings.day_schedule, DaySchedule::default());
    }
}
