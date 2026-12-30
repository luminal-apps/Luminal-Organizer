use crate::i18n::{Lang, Msg};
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
    pub title: String,
    #[serde(default)]
    pub dimmed: bool,
}

/// The tasks of one group that share a status.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct List {
    pub open: bool,
    pub dimmed: bool,
    pub tasks: Vec<Task>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub open: bool,
    #[serde(default)]
    pub dimmed: bool,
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

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeId,
    /// `None` follows the phone's language.
    pub language: Option<Lang>,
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
        let open = || List { open: true, ..List::default() };
        self.groups.push(Group {
            id,
            name: name.to_owned(),
            open: true,
            dimmed: false,
            active: open(),
            ideas: open(),
            backlog: open(),
        });
    }

    /// Adds a task at the end of a list and unfolds the way to it.
    pub fn add_task(&mut self, group: u64, status: Status, title: &str) -> Option<u64> {
        self.group(group)?;
        let id = self.new_id();
        self.push(group, status, Task { id, title: title.to_owned(), dimmed: false });
        Some(id)
    }

    fn push(&mut self, group: u64, status: Status, task: Task) {
        if let Some(g) = self.group_mut(group) {
            g.open = true;
            let list = g.list_mut(status);
            list.open = true;
            list.tasks.push(task);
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
        let list = g.list_mut(moved.from);
        list.open |= found;
        // The status was empty after the move, so what it has now is newer.
        list.tasks.splice(0..0, back);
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

    fn dimmed_mut(&mut self, item: Item) -> Option<&mut bool> {
        match item {
            Item::Group(g) => self.group_mut(g).map(|g| &mut g.dimmed),
            Item::List(g, s) => self.group_mut(g).map(|g| &mut g.list_mut(s).dimmed),
            Item::Task(t) => self.task_mut(t).map(|t| &mut t.dimmed),
        }
    }

    /// Dims or undims one row. Rows inside keep their own mark.
    pub fn toggle_dimmed(&mut self, item: Item) {
        if let Some(d) = self.dimmed_mut(item) {
            *d = !*d;
        }
    }

    pub fn toggle_open(&mut self, item: Item) {
        match item {
            Item::Group(g) => {
                if let Some(g) = self.group_mut(g) {
                    g.open = !g.open;
                }
            }
            Item::List(g, s) => {
                if let Some(g) = self.group_mut(g) {
                    let list = g.list_mut(s);
                    list.open = !list.open;
                }
            }
            Item::Task(_) => {}
        }
    }

    pub fn set_all_open(&mut self, open: bool) {
        for g in &mut self.groups {
            g.open = open;
            for s in Status::ALL {
                g.list_mut(s).open = open;
            }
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

    /// Moves a task from the history back to its group and status, and unfolds the way to it.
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

    /// Removes tasks from the history for good.
    pub fn erase_deleted(&mut self, erase: impl Fn(u64) -> bool) {
        self.history.retain(|d| !erase(d.task.id));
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
    fn moving_keeps_the_task_and_its_mark_and_unfolds_the_target() {
        let (mut d, g, t) = doc();
        d.toggle_dimmed(Item::Task(t));
        d.set_all_open(false);
        assert!(d.move_task(t, Status::Active));
        assert_eq!(d.locate(t).map(|l| (l.0, l.1)), Some((g, Status::Active)));
        assert!(d.task(t).unwrap().dimmed);
        assert!(d.group(g).unwrap().open && d.group(g).unwrap().active.open);
        assert!(d.group(g).unwrap().backlog.tasks.is_empty());
        assert!(!d.move_task(t, Status::Active));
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
        d.toggle_dimmed(Item::Task(t));
        d.remove(Item::Task(t));
        d.set_all_open(false);
        assert_eq!(d.history.len(), 1);
        assert_eq!(d.restore_deleted(t).map(|r| r.task), Some(t));
        assert_eq!(d.locate(t), Some((g, Status::Backlog, 0)));
        assert!(d.task(t).unwrap().dimmed);
        assert!(d.group(g).unwrap().open && d.group(g).unwrap().backlog.open);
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
    fn erasing_takes_only_the_given_tasks_out_of_the_history() {
        let (mut d, g, t) = doc();
        let second = d.add_task(g, Status::Ideas, "Second").unwrap();
        d.remove(Item::Task(t));
        d.remove(Item::Task(second));
        d.erase_deleted(|id| id == t);
        assert_eq!(d.history.iter().map(|x| x.task.id).collect::<Vec<_>>(), [second]);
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
