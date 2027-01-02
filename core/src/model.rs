use crate::card::{self, Area, Card, Label};
use crate::i18n::{Lang, Msg};
use crate::{DateTime, DaySchedule};
use serde::{Deserialize, Serialize};

pub const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    Active,
    Ideas,
    Backlog,
}

impl Status {
    pub const ALL: [Status; 3] = [Status::Active, Status::Ideas, Status::Backlog];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: u64,
    /// The name, or all of the content: it can have several lines.
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<DateTime>,
    /// How it looks on the canvas, once it has been active. See `Document::lay_out`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<Card>,
}

/// A name for a place with little room, such as a row of a list: without empty lines.
pub fn brief(name: &str) -> String {
    name.lines().filter(|l| !l.trim().is_empty()).collect::<Vec<_>>().join("\n")
}

/// A name as typed, with its line breaks, but without empty space around it and at the ends of lines.
pub fn tidy_name(text: &str) -> String {
    text.lines().map(str::trim_end).collect::<Vec<_>>().join("\n").trim().to_owned()
}

/// The tasks of one group that share a status.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct List {
    pub tasks: Vec<Task>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub open: bool,
    #[serde(default)]
    pub active: List,
    #[serde(default)]
    pub ideas: List,
    #[serde(default)]
    pub backlog: List,
}

impl Group {
    pub fn list(&self, status: Status) -> &List {
        match status {
            Status::Active => &self.active,
            Status::Ideas => &self.ideas,
            Status::Backlog => &self.backlog,
        }
    }

    pub fn list_mut(&mut self, status: Status) -> &mut List {
        match status {
            Status::Active => &mut self.active,
            Status::Ideas => &mut self.ideas,
            Status::Backlog => &mut self.backlog,
        }
    }

    pub fn task_count(&self) -> usize {
        Status::ALL.iter().map(|s| self.list(*s).tasks.len()).sum()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeId {
    Dark,
    #[default]
    MediumGray,
    LightGray,
    Light,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimeFormat {
    #[default]
    H24,
    H12,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeId,
    /// `None` follows the phone's language.
    pub language: Option<Lang>,
    pub time_format: TimeFormat,
    pub day_schedule: DaySchedule,
}

/// A row of the task tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    Group(u64),
    List(u64, Status),
    Task(u64),
}

impl std::hash::Hash for Status {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (*self as u8).hash(state);
    }
}

/// Something deleted, with what is needed to put it back.
#[derive(Clone, Debug, PartialEq)]
pub enum Removed {
    Task {
        group: u64,
        status: Status,
        index: usize,
        task: Task,
    },
    Group {
        index: usize,
        group: Box<Group>,
    },
    /// All tasks of a status.
    Tasks {
        group: u64,
        status: Status,
        tasks: Vec<Task>,
    },
}

/// All tasks of a status moved to another one, with what is needed to undo that.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    pub tasks: Vec<u64>,
    group: u64,
    from: Status,
    to: Status,
}

/// A deleted task in the history, with where it was.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Deleted {
    pub task: Task,
    pub group: u64,
    /// To make the group again if it was deleted too.
    pub group_name: String,
    pub status: Status,
}

/// Tasks taken out of the history for good, each with its place there, to undo that while the message is shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Erased(Vec<(usize, Deleted)>);

impl Erased {
    /// How many tasks were erased.
    pub fn count(&self) -> usize {
        self.0.len()
    }
}

/// A task put back from the history, with what is needed to undo that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Restored {
    pub task: u64,
    /// Its place in the history.
    index: usize,
    status: Status,
    /// The group was gone, and made again for the task.
    made_group: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub version: u32,
    next_id: u64,
    pub groups: Vec<Group>,
    /// Deleted tasks, the latest last.
    #[serde(default)]
    pub history: Vec<Deleted>,
    #[serde(default)]
    pub settings: Settings,
}

impl Document {
    /// The document of a first launch.
    pub fn sample(lang: Lang) -> Self {
        let mut doc =
            Document { version: VERSION, next_id: 1, groups: Vec::new(), history: Vec::new(), settings: Settings::default() };
        doc.add_group(Msg::GroupWork.text(lang));
        let life = doc.add_group(Msg::GroupLife.text(lang));
        doc.add_group(Msg::GroupHobby.text(lang));
        for (status, title) in
            [(Status::Active, Msg::SampleClub), (Status::Active, Msg::SampleDinner), (Status::Ideas, Msg::SampleCafe)]
        {
            doc.add_task(life, status, title.text(lang));
        }
        for group in &mut doc.groups {
            group.open = group.id == life;
        }
        doc
    }

    pub fn task_count(&self) -> usize {
        self.groups.iter().map(Group::task_count).sum()
    }

    /// How many tasks a row stands for.
    pub fn count(&self, item: Item) -> usize {
        match item {
            Item::Group(g) => self.group(g).map_or(0, Group::task_count),
            Item::List(g, s) => self.group(g).map_or(0, |g| g.list(s).tasks.len()),
            Item::Task(t) => usize::from(self.locate(t).is_some()),
        }
    }

    fn new_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Makes ids handed out from now on differ from every stored one, whatever the file said.
    pub(crate) fn repair_ids(&mut self) {
        let tasks = self.groups.iter().flat_map(|g| Status::ALL.iter().flat_map(|s| g.list(*s).tasks.iter().map(|t| t.id)));
        let deleted = self.history.iter().flat_map(|d| [d.task.id, d.group]);
        let max = tasks.chain(self.groups.iter().map(|g| g.id)).chain(deleted).max().unwrap_or(0);
        self.next_id = self.next_id.max(max.saturating_add(1));
    }

    pub fn group(&self, id: u64) -> Option<&Group> {
        self.groups.iter().find(|g| g.id == id)
    }

    fn group_mut(&mut self, id: u64) -> Option<&mut Group> {
        self.groups.iter_mut().find(|g| g.id == id)
    }

    /// Where a task is: its group, status and index.
    pub fn locate(&self, task: u64) -> Option<(u64, Status, usize)> {
        self.groups.iter().find_map(|g| {
            Status::ALL.iter().find_map(|s| {
                let index = g.list(*s).tasks.iter().position(|t| t.id == task)?;
                Some((g.id, *s, index))
            })
        })
    }

    pub fn task(&self, id: u64) -> Option<&Task> {
        let (group, status, index) = self.locate(id)?;
        self.group(group)?.list(status).tasks.get(index)
    }

    fn task_mut(&mut self, id: u64) -> Option<&mut Task> {
        let (group, status, index) = self.locate(id)?;
        self.group_mut(group)?.list_mut(status).tasks.get_mut(index)
    }

    pub fn exists(&self, item: Item) -> bool {
        match item {
            Item::Group(g) | Item::List(g, _) => self.group(g).is_some(),
            Item::Task(t) => self.locate(t).is_some(),
        }
    }

    pub fn add_group(&mut self, name: &str) -> u64 {
        let id = self.new_id();
        self.push_group(id, name);
        id
    }

    fn push_group(&mut self, id: u64, name: &str) {
        self.groups.push(Group {
            id,
            name: name.to_owned(),
            open: true,
            active: List::default(),
            ideas: List::default(),
            backlog: List::default(),
        });
    }

    /// Adds a task at the end of a list and unfolds its group.
    pub fn add_task(&mut self, group: u64, status: Status, title: &str) -> Option<u64> {
        self.group(group)?;
        let id = self.new_id();
        self.push(group, status, Task { id, title: title.to_owned(), when: None, card: None });
        Some(id)
    }

    fn push(&mut self, group: u64, status: Status, task: Task) {
        if let Some(g) = self.group_mut(group) {
            g.open = true;
            g.list_mut(status).tasks.push(task);
        }
    }

    /// Moves a task to another status of its group. False when it is already there.
    pub fn move_task(&mut self, id: u64, to: Status) -> bool {
        let Some((group, from, index)) = self.locate(id) else { return false };
        if from == to {
            return false;
        }
        let Some(g) = self.group_mut(group) else { return false };
        let task = g.list_mut(from).tasks.remove(index);
        self.push(group, to, task);
        true
    }

    /// Moves a task before the one that has this index now, in any group and status. Folded groups stay
    /// folded. False when that changes nothing.
    pub fn place_task(&mut self, id: u64, group: u64, status: Status, index: usize) -> bool {
        let Some((from_group, from, old)) = self.locate(id) else { return false };
        let same_list = (from_group, from) == (group, status);
        let Some(target) = self.group(group) else { return false };
        let index = index.min(target.list(status).tasks.len());
        // Taking the task out moves those after it up.
        let index = if same_list && old < index { index - 1 } else { index };
        if same_list && old == index {
            return false;
        }
        let Some(g) = self.group_mut(from_group) else { return false };
        let task = g.list_mut(from).tasks.remove(old);
        if let Some(g) = self.group_mut(group) {
            g.list_mut(status).tasks.insert(index, task);
        }
        true
    }

    /// Moves a group before the one that has this index now. False when that changes nothing.
    pub fn place_group(&mut self, id: u64, index: usize) -> bool {
        let Some(old) = self.groups.iter().position(|g| g.id == id) else { return false };
        let index = index.min(self.groups.len());
        let index = if old < index { index - 1 } else { index };
        if old == index {
            return false;
        }
        let group = self.groups.remove(old);
        self.groups.insert(index, group);
        true
    }

    /// Moves all tasks of a status to the end of another one. `None` when there is nothing to move.
    pub fn move_all(&mut self, group: u64, from: Status, to: Status) -> Option<Moved> {
        if from == to {
            return None;
        }
        let tasks: Vec<u64> = self.group(group)?.list(from).tasks.iter().map(|t| t.id).collect();
        for &task in &tasks {
            self.move_task(task, to);
        }
        (!tasks.is_empty()).then_some(Moved { tasks, group, from, to })
    }

    /// Moves those tasks back that are still where `move_all` put them. False when none are.
    pub fn undo_move(&mut self, moved: &Moved) -> bool {
        let Some(g) = self.group_mut(moved.group) else { return false };
        let back: Vec<Task> = g.list_mut(moved.to).tasks.extract_if(.., |t| moved.tasks.contains(&t.id)).collect();
        let found = !back.is_empty();
        // The status was empty after the move, so what it has now is newer.
        g.list_mut(moved.from).tasks.splice(0..0, back);
        found
    }

    /// The name of a group or task; statuses have fixed, translated names.
    pub fn name(&self, item: Item) -> Option<&str> {
        match item {
            Item::Group(g) => self.group(g).map(|g| g.name.as_str()),
            Item::Task(t) => self.task(t).map(|t| t.title.as_str()),
            Item::List(..) => None,
        }
    }

    pub fn rename(&mut self, item: Item, name: &str) {
        match item {
            Item::Group(g) => {
                if let Some(g) = self.group_mut(g) {
                    name.clone_into(&mut g.name);
                }
            }
            Item::Task(t) => {
                if let Some(t) = self.task_mut(t) {
                    name.clone_into(&mut t.title);
                }
            }
            Item::List(..) => {}
        }
    }

    /// Sets the date and time of a task, or takes them away.
    pub fn set_when(&mut self, task: u64, when: Option<DateTime>) {
        if let Some(t) = self.task_mut(task) {
            t.when = when;
        }
    }

    /// Gives each task that has become active a colour and a place on the canvas. To be called after any change.
    pub fn lay_out(&mut self) {
        for g in &mut self.groups {
            card::put_away(&mut g.ideas.tasks);
            card::put_away(&mut g.backlog.tasks);
            card::lay_out(g.id, &mut g.active.tasks);
        }
        card::put_away(self.history.iter_mut().map(|d| &mut d.task));
    }

    /// The colour of a task: only active ones have it.
    pub fn label(&self, task: u64) -> Option<Label> {
        let (group, status, index) = self.locate(task)?;
        let task = self.group(group)?.list(status).tasks.get(index)?;
        if status == Status::Active { task.card.as_ref().map(|c| c.label) } else { None }
    }

    /// Moves or resizes the card of a task.
    pub fn set_area(&mut self, task: u64, area: Area) {
        if let Some(card) = self.task_mut(task).and_then(|t| t.card.as_mut()) {
            card.area = area.fit();
        }
    }

    /// Gives the card of a task the colour the user has picked.
    pub fn set_label(&mut self, task: u64, label: Label) {
        if let Some(card) = self.task_mut(task).and_then(|t| t.card.as_mut()) {
            (card.label, card.picked) = (label, true);
        }
    }

    /// Folds or unfolds a group. Statuses are always unfolded.
    pub fn toggle_open(&mut self, group: u64) {
        if let Some(g) = self.group_mut(group) {
            g.open = !g.open;
        }
    }

    pub fn set_all_open(&mut self, open: bool) {
        for g in &mut self.groups {
            g.open = open;
        }
    }

    /// Deletes a group, a task, or all tasks of a status, and keeps the tasks in the history.
    /// The statuses themselves stay. `None` when there is nothing to delete.
    pub fn remove(&mut self, item: Item) -> Option<Removed> {
        match item {
            Item::Task(id) => {
                let (group, status, index) = self.locate(id)?;
                let g = self.group_mut(group)?;
                let task = g.list_mut(status).tasks.remove(index);
                let group_name = g.name.clone();
                self.history.push(Deleted { task: task.clone(), group, group_name, status });
                Some(Removed::Task { group, status, index, task })
            }
            Item::Group(id) => {
                let index = self.groups.iter().position(|g| g.id == id)?;
                let group = self.groups.remove(index);
                // Backwards, so that the history, read from its end, lists them in their order.
                for status in Status::ALL.into_iter().rev() {
                    self.history.extend(group.list(status).tasks.iter().rev().map(|task| Deleted {
                        task: task.clone(),
                        group: id,
                        group_name: group.name.clone(),
                        status,
                    }));
                }
                Some(Removed::Group { index, group: Box::new(group) })
            }
            Item::List(group, status) => {
                let g = self.group_mut(group)?;
                let tasks = std::mem::take(&mut g.list_mut(status).tasks);
                if tasks.is_empty() {
                    return None;
                }
                let group_name = g.name.clone();
                // Backwards, as for a group.
                self.history.extend(tasks.iter().rev().map(|task| Deleted {
                    task: task.clone(),
                    group,
                    group_name: group_name.clone(),
                    status,
                }));
                Some(Removed::Tasks { group, status, tasks })
            }
        }
    }

    /// What to select once the task that was at `index` is gone: the one that took its place, or the one before it.
    /// With none left in the status, the nearest task of the group, first below, then above. In an empty group, the
    /// status itself.
    pub fn neighbour(&self, group: u64, status: Status, index: usize) -> Option<Item> {
        let g = self.group(group)?;
        let same = &g.list(status).tasks;
        let below = || Status::ALL.into_iter().skip_while(|s| *s != status).find_map(|s| g.list(s).tasks.first());
        let above = || Status::ALL.into_iter().take_while(|s| *s != status).filter_map(|s| g.list(s).tasks.last()).last();
        let task = same.get(index).or(same.last()).or_else(below).or_else(above);
        Some(task.map_or(Item::List(group, status), |t| Item::Task(t.id)))
    }

    /// Puts back what `remove` took, right after it. `None` when the task's group is gone too.
    pub fn restore(&mut self, removed: Removed) -> Option<Item> {
        match removed {
            Removed::Task { group, status, index, task } => {
                let id = task.id;
                let tasks = &mut self.group_mut(group)?.list_mut(status).tasks;
                tasks.insert(index.min(tasks.len()), task);
                self.history.retain(|d| d.task.id != id);
                Some(Item::Task(id))
            }
            Removed::Tasks { group, status, tasks } => {
                let list = self.group_mut(group)?.list_mut(status);
                let ids: Vec<u64> = tasks.iter().map(|t| t.id).collect();
                // The status was left empty, so what it has now is newer.
                list.tasks.splice(0..0, tasks);
                self.history.retain(|d| !ids.contains(&d.task.id));
                Some(Item::List(group, status))
            }
            Removed::Group { index, group } => {
                let id = group.id;
                self.groups.insert(index.min(self.groups.len()), *group);
                let Document { groups, history, .. } = self;
                if let Some(g) = groups.iter().find(|g| g.id == id) {
                    history.retain(|d| !Status::ALL.iter().any(|s| g.list(*s).tasks.iter().any(|t| t.id == d.task.id)));
                }
                Some(Item::Group(id))
            }
        }
    }

    /// Moves a task from the history back to its group and status, and unfolds the group.
    /// A group that is gone is made again, so that its other tasks can follow.
    pub fn restore_deleted(&mut self, task: u64) -> Option<Restored> {
        let index = self.history.iter().position(|d| d.task.id == task)?;
        let Deleted { task, group, group_name, status } = self.history.remove(index);
        let made_group = self.group(group).is_none().then_some(group);
        if made_group.is_some() {
            self.push_group(group, &group_name);
        }
        let restored = Restored { task: task.id, index, status, made_group };
        self.push(group, status, task);
        Some(restored)
    }

    /// Puts a restored task back in its place in the history, and removes the group made for it
    /// unless that has other tasks by now. False when the task is gone.
    pub fn undo_restore(&mut self, restored: Restored) -> bool {
        let Restored { task, index, status, made_group } = restored;
        let Some((group, from, at)) = self.locate(task) else { return false };
        let Some(g) = self.group_mut(group) else { return false };
        let task = g.list_mut(from).tasks.remove(at);
        let deleted = Deleted { task, group, group_name: g.name.clone(), status };
        self.history.insert(index.min(self.history.len()), deleted);
        self.groups.retain(|g| made_group != Some(g.id) || g.task_count() > 0);
        true
    }

    /// Puts several tasks of the history back, the latest first: the order in which the history shows them, and
    /// which those of a deleted group had there.
    pub fn restore_all_deleted(&mut self, restore: impl Fn(u64) -> bool) -> Vec<Restored> {
        let ids: Vec<u64> = self.history.iter().rev().map(|d| d.task.id).filter(|id| restore(*id)).collect();
        ids.into_iter().filter_map(|id| self.restore_deleted(id)).collect()
    }

    /// Takes back `restore_all_deleted`. False when none of the tasks is there any more.
    pub fn undo_restore_all(&mut self, restored: Vec<Restored>) -> bool {
        // Backwards: each place in the history was noted after the tasks before it had left.
        let undone = restored.into_iter().rev().filter(|r| self.undo_restore(*r)).count();
        undone > 0
    }

    /// The deleted tasks from one to another in the history, with both, whichever comes first.
    /// Only `to` if `from` is not in the history.
    pub fn deleted_range(&self, from: u64, to: u64) -> Vec<u64> {
        let place = |id| self.history.iter().position(|d| d.task.id == id);
        let Some(to) = place(to) else { return Vec::new() };
        let from = place(from).unwrap_or(to);
        self.history[from.min(to)..=from.max(to)].iter().map(|d| d.task.id).collect()
    }

    /// Removes tasks from the history for good. Only what it returns can bring them back.
    pub fn erase_deleted(&mut self, erase: impl Fn(u64) -> bool) -> Erased {
        let all = std::mem::take(&mut self.history).into_iter().enumerate();
        let (erased, kept): (Vec<_>, Vec<_>) = all.partition(|(_, d)| erase(d.task.id));
        self.history = kept.into_iter().map(|(_, d)| d).collect();
        Erased(erased)
    }

    /// Puts erased tasks back in their places in the history, right after `erase_deleted`.
    pub fn undo_erase(&mut self, erased: Erased) {
        // From the first place on, so that those before each one are there already.
        for (index, deleted) in erased.0 {
            self.history.insert(index.min(self.history.len()), deleted);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc() -> (Document, u64, u64) {
        let mut d = Document::sample(Lang::En);
        let g = d.groups[0].id;
        let t = d.add_task(g, Status::Backlog, "Report").unwrap();
        (d, g, t)
    }

    #[test]
    fn a_name_keeps_its_lines_and_a_row_leaves_out_the_empty_ones() {
        let name = tidy_name(" \n Shop  \r\n\n- milk\n  - oat \n\n");
        assert_eq!(name, "Shop\n\n- milk\n  - oat");
        assert_eq!(tidy_name(" \n "), "");
        assert_eq!(brief(&name), "Shop\n- milk\n  - oat");
    }

    #[test]
    fn moving_keeps_the_task_and_unfolds_the_group() {
        let (mut d, g, t) = doc();
        d.set_all_open(false);
        assert!(d.move_task(t, Status::Active));
        assert_eq!(d.locate(t).map(|l| (l.0, l.1)), Some((g, Status::Active)));
        assert_eq!(d.task(t).unwrap().title, "Report");
        assert!(d.group(g).unwrap().open);
        assert!(d.group(g).unwrap().backlog.tasks.is_empty());
        assert!(!d.move_task(t, Status::Active));
    }

    #[test]
    fn a_task_can_be_placed_anywhere() {
        let (mut d, g, a) = doc();
        let [b, c] = ["b", "c"].map(|t| d.add_task(g, Status::Backlog, t).unwrap());
        let ids = |d: &Document, g, s| d.group(g).unwrap().list(s).tasks.iter().map(|t| t.id).collect::<Vec<_>>();
        // Right before or after itself nothing changes.
        assert!(!d.place_task(b, g, Status::Backlog, 1));
        assert!(!d.place_task(b, g, Status::Backlog, 2));
        assert!(d.place_task(a, g, Status::Backlog, 3));
        assert_eq!(ids(&d, g, Status::Backlog), [b, c, a]);
        assert!(d.place_task(a, g, Status::Backlog, 1));
        assert_eq!(ids(&d, g, Status::Backlog), [b, a, c]);
        // To a folded group, which stays folded.
        let other = d.add_group("Trip");
        d.toggle_open(other);
        assert!(d.place_task(a, other, Status::Ideas, 99));
        assert_eq!(ids(&d, g, Status::Backlog), [b, c]);
        assert_eq!(ids(&d, other, Status::Ideas), [a]);
        assert!(!d.group(other).unwrap().open);
        // A group that is gone takes nothing.
        assert!(!d.place_task(a, 999, Status::Ideas, 0));
        assert!(d.exists(Item::Task(a)));
    }

    #[test]
    fn a_group_can_be_placed_anywhere() {
        let mut d = Document::sample(Lang::En);
        let before: Vec<(u64, bool)> = d.groups.iter().map(|g| (g.id, g.open)).collect();
        let [a, b, c] = before[..] else { panic!("three sample groups") };
        let now = |d: &Document| d.groups.iter().map(|g| (g.id, g.open)).collect::<Vec<_>>();
        assert!(!d.place_group(b.0, 1));
        assert!(!d.place_group(b.0, 2));
        assert!(d.place_group(a.0, 3));
        assert_eq!(now(&d), [b, c, a]);
        assert!(d.place_group(a.0, 0));
        assert_eq!(now(&d), before);
    }

    #[test]
    fn undo_puts_a_task_and_a_group_back_in_place() {
        let (mut d, g, t) = doc();
        d.add_task(g, Status::Backlog, "Second");
        let before = d.clone();
        let gone = d.remove(Item::Task(t)).unwrap();
        assert!(!d.exists(Item::Task(t)));
        assert_eq!(d.restore(gone), Some(Item::Task(t)));
        assert_eq!(d, before);
        let gone = d.remove(Item::Group(g)).unwrap();
        assert!(!d.exists(Item::Task(t)));
        d.restore(gone);
        assert_eq!(d, before);
    }

    #[test]
    fn after_a_deletion_the_nearest_task_is_next_with_its_status_first() {
        let mut d = Document::sample(Lang::En);
        let g = d.add_group("Trip");
        let [a, i1, i2, i3, b] = [Status::Active, Status::Ideas, Status::Ideas, Status::Ideas, Status::Backlog]
            .map(|s| d.add_task(g, s, "x").unwrap());
        let order: Vec<u64> = d.group(g).unwrap().ideas.tasks.iter().map(|t| t.id).collect();
        assert_eq!(order.len(), [i1, i2, i3].len());
        let mut delete = |id| {
            let (group, status, index) = d.locate(id).unwrap();
            d.remove(Item::Task(id)).unwrap();
            d.neighbour(group, status, index)
        };
        // The one below, then the one above, then the other statuses: below first.
        assert_eq!(delete(order[1]), Some(Item::Task(order[2])));
        assert_eq!(delete(order[2]), Some(Item::Task(order[0])));
        assert_eq!(delete(order[0]), Some(Item::Task(b)));
        assert_eq!(delete(b), Some(Item::Task(a)));
        // Other groups have tasks, but are left alone.
        assert_eq!(delete(a), Some(Item::List(g, Status::Active)));
        assert_eq!(d.neighbour(999, Status::Active, 0), None);
    }

    #[test]
    fn undo_after_the_group_is_gone_changes_nothing() {
        let (mut d, g, t) = doc();
        let gone = d.remove(Item::Task(t)).unwrap();
        d.remove(Item::Group(g));
        assert_eq!(d.history.len(), 1);
        let before = d.clone();
        assert_eq!(d.restore(gone), None);
        assert_eq!(d, before);
    }

    #[test]
    fn a_deleted_task_returns_from_the_history_to_its_status() {
        let (mut d, g, t) = doc();
        d.remove(Item::Task(t));
        d.set_all_open(false);
        assert_eq!(d.history.len(), 1);
        assert_eq!(d.restore_deleted(t).map(|r| r.task), Some(t));
        assert_eq!(d.locate(t), Some((g, Status::Backlog, 0)));
        assert_eq!(d.task(t).unwrap().title, "Report");
        assert!(d.group(g).unwrap().open);
        assert!(d.history.is_empty());
        assert_eq!(d.restore_deleted(t), None);
    }

    #[test]
    fn tasks_of_a_deleted_group_return_to_one_new_group() {
        let (mut d, g, t) = doc();
        let second = d.add_task(g, Status::Active, "Second").unwrap();
        let name = d.group(g).unwrap().name.clone();
        d.remove(Item::Group(g));
        assert_eq!(d.history.iter().rev().map(|x| x.task.id).collect::<Vec<_>>(), [second, t]);
        let groups = d.groups.len();
        d.restore_deleted(t);
        d.restore_deleted(second);
        assert_eq!(d.groups.len(), groups + 1);
        assert_eq!(d.group(g).unwrap().name, name);
        assert_eq!(d.locate(t).map(|l| (l.0, l.1)), Some((g, Status::Backlog)));
        assert_eq!(d.locate(second).map(|l| (l.0, l.1)), Some((g, Status::Active)));
    }

    #[test]
    fn undoing_a_restore_puts_the_task_back_in_its_place_in_the_history() {
        let (mut d, g, t) = doc();
        let second = d.add_task(g, Status::Active, "Second").unwrap();
        d.remove(Item::Task(t));
        d.remove(Item::Task(second));
        let before = d.clone();
        let restored = d.restore_deleted(t).unwrap();
        assert!(d.undo_restore(restored));
        assert_eq!(d.history, before.history);
        assert!(!d.exists(Item::Task(t)));
        assert!(d.exists(Item::Group(g)));
        assert!(!d.undo_restore(restored));

        // The group is gone too: undo takes away the one made again, but not with other tasks in it.
        d.remove(Item::Group(g));
        let before = d.clone();
        let restored = d.restore_deleted(t).unwrap();
        assert!(d.undo_restore(restored));
        assert_eq!(d, before);
        let restored = d.restore_deleted(t).unwrap();
        d.restore_deleted(second);
        assert!(d.undo_restore(restored));
        assert!(d.exists(Item::Task(second)));
    }

    #[test]
    fn several_tasks_return_from_the_history_in_order_and_undo_puts_them_back() {
        let (mut d, g, t) = doc();
        let second = d.add_task(g, Status::Backlog, "Second").unwrap();
        let third = d.add_task(g, Status::Backlog, "Third").unwrap();
        let other = d.add_task(g, Status::Active, "Other").unwrap();
        d.remove(Item::Group(g));
        let before = d.clone();
        let restored = d.restore_all_deleted(|id| id != second);
        assert_eq!(restored.iter().map(|r| r.task).collect::<Vec<_>>(), [other, t, third]);
        assert_eq!(d.group(g).unwrap().backlog.tasks.iter().map(|x| x.id).collect::<Vec<_>>(), [t, third]);
        assert_eq!(d.history.iter().map(|x| x.task.id).collect::<Vec<_>>(), [second]);
        assert!(d.undo_restore_all(restored.clone()));
        assert_eq!(d, before);
        assert!(!d.undo_restore_all(restored));
        assert!(d.restore_all_deleted(|_| false).is_empty());
    }

    #[test]
    fn a_range_of_the_history_has_both_ends_in_either_direction() {
        let mut d = Document::sample(Lang::En);
        let group = d.add_group("Trip");
        let t: Vec<u64> = (0..5).map(|_| d.add_task(group, Status::Active, "Task").unwrap()).collect();
        for id in &t {
            d.remove(Item::Task(*id));
        }
        assert_eq!(d.deleted_range(t[1], t[3]), t[1..=3]);
        assert_eq!(d.deleted_range(t[3], t[1]), t[1..=3]);
        assert_eq!(d.deleted_range(t[2], t[2]), [t[2]]);
        // The first one is gone, or the last one is.
        d.erase_deleted(|id| id == t[0]);
        assert_eq!(d.deleted_range(t[0], t[2]), [t[2]]);
        assert!(d.deleted_range(t[2], t[0]).is_empty());
    }

    #[test]
    fn erasing_takes_only_the_given_tasks_out_of_the_history() {
        let (mut d, g, t) = doc();
        let second = d.add_task(g, Status::Ideas, "Second").unwrap();
        d.remove(Item::Task(t));
        d.remove(Item::Task(second));
        d.erase_deleted(|id| id == t);
        assert_eq!(d.history.iter().map(|x| x.task.id).collect::<Vec<_>>(), [second]);
    }

    #[test]
    fn undoing_an_erasure_puts_the_tasks_back_in_their_places_in_the_history() {
        let mut d = Document::sample(Lang::En);
        let group = d.add_group("Trip");
        let t: Vec<u64> = (0..5).map(|_| d.add_task(group, Status::Active, "Task").unwrap()).collect();
        for id in &t {
            d.remove(Item::Task(*id));
        }
        let before = d.clone();
        for erase in [vec![t[0], t[1], t[3]], vec![t[2], t[4]], t.clone(), vec![]] {
            let erased = d.erase_deleted(|id| erase.contains(&id));
            assert_eq!(erased.count(), erase.len());
            assert_eq!(d.history.len(), t.len() - erase.len());
            d.undo_erase(erased);
            assert_eq!(d, before);
        }
    }

    #[test]
    fn deleting_a_status_takes_its_tasks_and_undo_brings_them_back() {
        let (mut d, g, t) = doc();
        assert_eq!(d.remove(Item::List(g, Status::Ideas)), None);
        let second = d.add_task(g, Status::Backlog, "Second").unwrap();
        let other = d.add_task(g, Status::Active, "Other").unwrap();
        let before = d.clone();
        let gone = d.remove(Item::List(g, Status::Backlog)).unwrap();
        assert!(d.exists(Item::List(g, Status::Backlog)) && d.exists(Item::Task(other)));
        assert!(d.group(g).unwrap().backlog.tasks.is_empty());
        assert_eq!(d.history.iter().rev().map(|x| x.task.id).collect::<Vec<_>>(), [t, second]);
        assert_eq!(d.restore(gone), Some(Item::List(g, Status::Backlog)));
        assert_eq!(d, before);
    }

    #[test]
    fn moving_a_status_moves_all_its_tasks_and_undo_only_those() {
        let (mut d, g, t) = doc();
        let second = d.add_task(g, Status::Backlog, "Second").unwrap();
        let own = d.add_task(g, Status::Active, "Own").unwrap();
        let before = d.clone();
        let ids = |d: &Document, s| d.group(g).unwrap().list(s).tasks.iter().map(|t| t.id).collect::<Vec<_>>();
        assert_eq!(d.move_all(g, Status::Backlog, Status::Backlog), None);
        assert_eq!(d.move_all(g, Status::Ideas, Status::Active), None);
        let moved = d.move_all(g, Status::Backlog, Status::Active).unwrap();
        assert_eq!(ids(&d, Status::Active), [own, t, second]);
        assert!(ids(&d, Status::Backlog).is_empty());
        assert!(d.undo_move(&moved));
        assert_eq!(d, before);

        // A task moved on by hand stays there.
        let moved = d.move_all(g, Status::Backlog, Status::Active).unwrap();
        d.move_task(t, Status::Ideas);
        assert!(d.undo_move(&moved));
        assert_eq!(ids(&d, Status::Backlog), [second]);
        assert_eq!(ids(&d, Status::Ideas), [t]);
        assert!(!d.undo_move(&moved));
    }
}
