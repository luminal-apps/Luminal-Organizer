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
    Task { group: u64, status: Status, index: usize, task: Task },
    Group { index: usize, group: Box<Group> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub version: u32,
    next_id: u64,
    pub groups: Vec<Group>,
    #[serde(default)]
    pub settings: Settings,
}

impl Document {
    /// The document of a first launch.
    pub fn sample(lang: Lang) -> Self {
        let mut doc = Document { version: VERSION, next_id: 1, groups: Vec::new(), settings: Settings::default() };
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

    fn new_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Makes ids handed out from now on differ from every stored one, whatever the file said.
    pub(crate) fn repair_ids(&mut self) {
        let tasks = self.groups.iter().flat_map(|g| Status::ALL.iter().flat_map(|s| g.list(*s).tasks.iter().map(|t| t.id)));
        let max = tasks.chain(self.groups.iter().map(|g| g.id)).max().unwrap_or(0);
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
        id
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

    /// Deletes a group or task. Statuses cannot be deleted.
    pub fn remove(&mut self, item: Item) -> Option<Removed> {
        match item {
            Item::Task(id) => {
                let (group, status, index) = self.locate(id)?;
                let task = self.group_mut(group)?.list_mut(status).tasks.remove(index);
                Some(Removed::Task { group, status, index, task })
            }
            Item::Group(id) => {
                let index = self.groups.iter().position(|g| g.id == id)?;
                Some(Removed::Group { index, group: Box::new(self.groups.remove(index)) })
            }
            Item::List(..) => None,
        }
    }

    /// Puts back what `remove` took. `None` when the task's group is gone too.
    pub fn restore(&mut self, removed: Removed) -> Option<Item> {
        match removed {
            Removed::Task { group, status, index, task } => {
                let id = task.id;
                let tasks = &mut self.group_mut(group)?.list_mut(status).tasks;
                tasks.insert(index.min(tasks.len()), task);
                Some(Item::Task(id))
            }
            Removed::Group { index, group } => {
                let id = group.id;
                self.groups.insert(index.min(self.groups.len()), *group);
                Some(Item::Group(id))
            }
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
        let before = d.clone();
        assert_eq!(d.restore(gone), None);
        assert_eq!(d, before);
    }

    #[test]
    fn statuses_cannot_be_deleted() {
        let (mut d, g, _) = doc();
        assert_eq!(d.remove(Item::List(g, Status::Ideas)), None);
    }
}
