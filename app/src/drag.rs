//! Dragging tasks and groups in the tree: where the finger would drop them.
use eframe::egui::Pos2;
use organizer_core::{Document, Item, Status};

/// A task or group held by a finger.
pub struct Drag {
    pub item: Item,
    /// Where the finger was when the hold began.
    pub from: Pos2,
    /// The finger has left that place: until then nothing would move.
    pub moved: bool,
    /// How far the tree is scrolled. The drag sets it, not egui.
    pub scroll: f32,
    /// Empty space above the tree, which keeps a group near the finger when all groups fold.
    pub pad: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Before the task that has this index now.
    Task(u64, Status, usize),
    /// Before the group that has this index now.
    Group(usize),
}

/// What shows where the item will land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// A line above the row with this index.
    Line(usize),
    /// A frame around this row: a folded group, whose tasks have no rows.
    Into(usize),
}

/// The rows of the tree. While a group is dragged, all groups look folded.
pub fn rows(doc: &Document, only_groups: bool) -> Vec<Item> {
    let mut rows = Vec::new();
    for g in &doc.groups {
        rows.push(Item::Group(g.id));
        if !g.open || only_groups {
            continue;
        }
        for s in Status::ALL {
            rows.push(Item::List(g.id, s));
            rows.extend(g.list(s).tasks.iter().map(|t| Item::Task(t.id)));
        }
    }
    rows
}

/// A height in the tree counted in rows, which can differ in height: 2.5 is the middle of the third. `tops` has the top
/// of each row and the bottom of the last one.
pub fn in_rows(tops: &[f32], y: f32) -> f32 {
    let row = tops.partition_point(|top| *top <= y);
    match (row.checked_sub(1).and_then(|i| tops.get(i)), tops.get(row)) {
        (Some(top), Some(bottom)) => (row - 1) as f32 + (y - top) / (bottom - top),
        (None, _) => 0.0,
        (_, None) => tops.len().saturating_sub(1) as f32,
    }
}

/// Where a task or group lands when dropped at `y`, counted in rows from the top of the tree.
pub fn target(doc: &Document, rows: &[Item], item: Item, y: f32) -> Option<(Place, Mark)> {
    let last = rows.len().checked_sub(1)?;
    let edge = (y.max(0.0).round() as usize).min(rows.len());
    match item {
        Item::Group(_) => return Some((Place::Group(edge), Mark::Line(edge))),
        Item::List(..) => return None,
        Item::Task(_) => {}
    }
    let under = (y.max(0.0) as usize).min(last);
    if let Item::Group(id) = rows[under] {
        let g = doc.group(id)?;
        // Its first row for tasks is two rows down, below its first status.
        return Some(if g.open {
            above_group(doc, rows, under, edge).unwrap_or((Place::Task(id, Status::ALL[0], 0), Mark::Line(under + 2)))
        } else {
            (Place::Task(id, Status::Ideas, g.ideas.tasks.len()), Mark::Into(under))
        });
    }
    // Not the first row, which is a group.
    after(doc, rows, edge)
}

/// The end of the list above a group, for its upper half.
fn above_group(doc: &Document, rows: &[Item], group: usize, edge: usize) -> Option<(Place, Mark)> {
    if edge == group { after(doc, rows, edge) } else { None }
}

/// The place right below the row before `edge`.
fn after(doc: &Document, rows: &[Item], edge: usize) -> Option<(Place, Mark)> {
    match *rows.get(edge.checked_sub(1)?)? {
        Item::Task(id) => {
            let (group, status, index) = doc.locate(id)?;
            Some((Place::Task(group, status, index + 1), Mark::Line(edge)))
        }
        Item::List(group, status) => Some((Place::Task(group, status, 0), Mark::Line(edge))),
        // Between a group and its first status there is no place for a task.
        Item::Group(id) if doc.group(id)?.open => Some((Place::Task(id, Status::ALL[0], 0), Mark::Line(edge + 1))),
        Item::Group(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use organizer_core::Lang;

    /// Two open groups, a folded one and an open one; the first has tasks a and b in its first status.
    fn doc() -> (Document, Vec<u64>, [u64; 2]) {
        let mut d = Document::sample(Lang::En);
        d.groups.clear();
        let g: Vec<u64> = ["One", "Two", "Folded", "Last"].map(|n| d.add_group(n)).to_vec();
        let tasks = ["a", "b"].map(|t| d.add_task(g[0], Status::ALL[0], t).unwrap());
        d.toggle_open(g[2]);
        (d, g, tasks)
    }

    #[test]
    fn a_task_lands_at_the_nearest_edge_of_a_row() {
        let (d, g, [a, b]) = doc();
        // 0 One, 1 status, 2 a, 3 b, 4 status, 5 status, 6 Two, 7 8 9 statuses, 10 Folded, 11 Last, 12 13 14 statuses
        let rows = rows(&d, false);
        assert_eq!(rows.len(), 15);
        assert_eq!(rows[2..4], [Item::Task(a), Item::Task(b)]);
        let at = |y| target(&d, &rows, Item::Task(a), y).unwrap();
        let [first, second, third] = Status::ALL;
        for (y, place, mark) in [
            (-3.0, Place::Task(g[0], first, 0), Mark::Line(2)),
            (0.7, Place::Task(g[0], first, 0), Mark::Line(2)),
            (1.2, Place::Task(g[0], first, 0), Mark::Line(2)),
            (2.4, Place::Task(g[0], first, 0), Mark::Line(2)),
            (2.6, Place::Task(g[0], first, 1), Mark::Line(3)),
            (4.3, Place::Task(g[0], first, 2), Mark::Line(4)),
            (4.7, Place::Task(g[0], second, 0), Mark::Line(5)),
            (6.2, Place::Task(g[0], third, 0), Mark::Line(6)),
            (6.8, Place::Task(g[1], first, 0), Mark::Line(8)),
            (10.1, Place::Task(g[2], Status::Ideas, 0), Mark::Into(10)),
            (10.9, Place::Task(g[2], Status::Ideas, 0), Mark::Into(10)),
            (11.1, Place::Task(g[3], first, 0), Mark::Line(13)),
            (99.0, Place::Task(g[3], third, 0), Mark::Line(15)),
        ] {
            assert_eq!(at(y), (place, mark), "at {y}");
        }
    }

    #[test]
    fn a_height_is_counted_in_rows_of_any_height() {
        let tops = [0.0, 40.0, 140.0, 180.0];
        for (y, row) in [(-5.0, 0.0), (0.0, 0.0), (20.0, 0.5), (40.0, 1.0), (90.0, 1.5), (160.0, 2.5), (180.0, 3.0), (999.0, 3.0)]
        {
            assert_eq!(in_rows(&tops, y), row, "at {y}");
        }
        assert_eq!(in_rows(&[0.0], 7.0), 0.0);
    }

    #[test]
    fn a_group_lands_between_groups() {
        let (d, g, _) = doc();
        let rows = rows(&d, true);
        assert_eq!(rows, g.iter().map(|g| Item::Group(*g)).collect::<Vec<_>>());
        for (y, edge) in [(-1.0, 0), (0.4, 0), (0.6, 1), (2.5, 3), (50.0, 4)] {
            assert_eq!(target(&d, &rows, Item::Group(g[0]), y), Some((Place::Group(edge), Mark::Line(edge))));
        }
    }
}
