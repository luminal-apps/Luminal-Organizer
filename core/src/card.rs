//! Cards: how active tasks look on the canvas. Each has a colour and an area, chosen when the task becomes active.
use crate::model::Task;
use serde::{Deserialize, Serialize};

/// PhotoCraft's label colours for layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Label {
    Red,
    Orange,
    Yellow,
    Green,
    Seafoam,
    Blue,
    Indigo,
    Magenta,
    Fuchsia,
    Violet,
    Gray,
}

impl Label {
    /// In the order of PhotoCraft's menu.
    pub const ALL: [Label; 11] = [
        Label::Red,
        Label::Orange,
        Label::Yellow,
        Label::Green,
        Label::Seafoam,
        Label::Blue,
        Label::Indigo,
        Label::Magenta,
        Label::Fuchsia,
        Label::Violet,
        Label::Gray,
    ];

    /// The order in which a group uses them: neighbours are easy to tell apart.
    const ORDER: [Label; 11] = [
        Label::Red,
        Label::Blue,
        Label::Yellow,
        Label::Violet,
        Label::Green,
        Label::Magenta,
        Label::Seafoam,
        Label::Orange,
        Label::Indigo,
        Label::Gray,
        Label::Fuchsia,
    ];

    /// One of the colours used least. That is `own` if possible, or else the next one in the group's order.
    fn pick(group: u64, own: Option<Label>, used: &[Label]) -> Label {
        let uses = |label: Label| used.iter().filter(|u| **u == label).count();
        let least = Label::ORDER.into_iter().map(uses).min().unwrap_or(0);
        // Each group starts at another colour.
        let start = (group % Label::ORDER.len() as u64) as usize;
        let order = Label::ORDER.into_iter().cycle().skip(start).take(Label::ORDER.len());
        own.into_iter().chain(order).find(|l| uses(*l) == least).unwrap_or(Label::Gray)
    }
}

/// A rectangle on the canvas, in parts of its width and height: the canvas is 1 × 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// The smallest area a card can have: still big enough to be taken by a finger when zoomed in.
const MIN: (f32, f32) = (0.06, 0.08);
/// The size of a new card.
const SIZE: (f32, f32) = (0.27, 0.25);
/// How near to the edge of the canvas a new card can be.
const MARGIN: f32 = 0.02;

impl Area {
    /// The nearest area that is inside the canvas and not too small.
    pub fn fit(self) -> Area {
        let (w, h) = (self.w.clamp(MIN.0, 1.0), self.h.clamp(MIN.1, 1.0));
        Area { x: self.x.clamp(0.0, 1.0 - w), y: self.y.clamp(0.0, 1.0 - h), w, h }
    }

    pub fn moved(self, dx: f32, dy: f32) -> Area {
        Area { x: self.x + dx, y: self.y + dy, ..self }.fit()
    }

    /// Moves one corner: the right one or the left one, at the bottom or at the top. The opposite one stays.
    pub fn resized(self, right: bool, bottom: bool, dx: f32, dy: f32) -> Area {
        let side = |start: f32, size: f32, far: bool, by: f32, min: f32| {
            let end = start + size;
            if far {
                (start, (end + by).clamp((start + min).min(1.0), 1.0) - start)
            } else {
                let start = (start + by).clamp(0.0, (end - min).max(0.0));
                (start, end - start)
            }
        };
        let ((x, w), (y, h)) = (side(self.x, self.w, right, dx, MIN.0), side(self.y, self.h, bottom, dy, MIN.1));
        Area { x, y, w, h }
    }

    /// How far apart two areas are: the distance of their centres, where 1 or less can mean that they overlap.
    fn distance(&self, other: &Area) -> f32 {
        let dx = (self.x + self.w / 2.0 - other.x - other.w / 2.0) * 2.0 / (self.w + other.w);
        let dy = (self.y + self.h / 2.0 - other.y - other.h / 2.0) * 2.0 / (self.h + other.h);
        dx.abs().max(dy.abs())
    }

    /// A place for a new card. Truly random places form clumps and gaps, which people don't take for random. So this
    /// tries several and takes the one farthest from the other cards (Mitchell's best candidate). The same seed
    /// gives the same place.
    fn spread(seed: u64, others: &[Area]) -> Area {
        let mut random = Random(seed);
        let mut best = Area { x: 0.0, y: 0.0, w: SIZE.0, h: SIZE.1 };
        // On a full canvas new cards get smaller.
        for scale in [1.0, 0.85, 0.7, 0.55] {
            let mut room = -1.0;
            // Few tries at first: with many, the first cards would always take the corners.
            for _ in 0..4 + 8 * others.len().min(20) {
                // Slightly different sizes look more natural too.
                let w = SIZE.0 * scale * (0.9 + 0.2 * random.next());
                let h = SIZE.1 * scale * (0.9 + 0.2 * random.next());
                let x = MARGIN + random.next() * (1.0 - w - 2.0 * MARGIN);
                let y = MARGIN + random.next() * (1.0 - h - 2.0 * MARGIN);
                let area = Area { x, y, w, h };
                let nearest = others.iter().map(|o| area.distance(o)).fold(f32::INFINITY, f32::min);
                if nearest > room {
                    (room, best) = (nearest, area);
                }
            }
            if room > 1.05 {
                break;
            }
        }
        best
    }
}

/// SplitMix64: a small generator of pseudo-random numbers.
struct Random(u64);

impl Random {
    /// From 0 to 1, without 1.
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        // As many bits as fit in an `f32`.
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// How a task looks on the canvas. A task that stops being active keeps it for its return.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Card {
    pub label: Label,
    /// The user has picked the colour: it stays, even if another task has the same.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) picked: bool,
    pub area: Area,
    /// The group whose canvas the area is on.
    group: u64,
    /// The task is not active now: others can take the colour.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    away: bool,
}

impl Card {
    /// Whether the card is on this group's canvas now.
    fn is_on(&self, group: u64) -> bool {
        self.group == group && !self.away
    }
}

/// Gives each active task of a group that has just become one a card, and leaves the other cards as they are.
pub(crate) fn lay_out(group: u64, tasks: &mut [Task]) {
    let here = tasks.iter_mut().filter_map(|t| t.card.as_mut()).filter(|c| c.is_on(group));
    let (mut labels, mut areas): (Vec<Label>, Vec<Area>) = here
        .map(|c| {
            c.area = c.area.fit();
            (c.label, c.area)
        })
        .unzip();
    for task in tasks {
        let old = task.card.as_ref();
        if old.is_some_and(|c| c.is_on(group)) {
            continue;
        }
        let picked = old.is_some_and(|c| c.picked);
        let label = match old {
            Some(c) if picked => c.label,
            _ => Label::pick(group, old.map(|c| c.label), &labels),
        };
        // Back in its group, a card returns to its place.
        let area = match old.filter(|c| c.group == group) {
            Some(c) => c.area.fit(),
            None => Area::spread(task.id ^ (group << 32), &areas),
        };
        labels.push(label);
        areas.push(area);
        task.card = Some(Card { label, picked, area, group, away: false });
    }
}

/// Notes that these tasks are not active.
pub(crate) fn put_away<'a>(tasks: impl IntoIterator<Item = &'a mut Task>) {
    for card in tasks.into_iter().filter_map(|t| t.card.as_mut()) {
        card.away = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Document, Item, Lang, Status};

    fn doc(tasks: usize) -> (Document, u64, Vec<u64>) {
        let mut d = Document::sample(Lang::En);
        let g = d.add_group("Trip");
        let t = (0..tasks).map(|_| d.add_task(g, Status::Active, "Task").unwrap()).collect();
        d.lay_out();
        (d, g, t)
    }

    fn cards(d: &Document, g: u64) -> Vec<Card> {
        d.group(g).unwrap().active.tasks.iter().map(|t| t.card.clone().unwrap()).collect()
    }

    fn overlap(a: &Area, b: &Area) -> bool {
        a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
    }

    #[test]
    fn only_active_tasks_get_cards_and_their_colours_differ() {
        let (d, g, _) = doc(11);
        let labels: Vec<Label> = cards(&d, g).iter().map(|c| c.label).collect();
        assert!(Label::ORDER.iter().all(|l| labels.contains(l)));
        assert!(d.groups.iter().all(|g| g.ideas.tasks.iter().chain(&g.backlog.tasks).all(|t| t.card.is_none())));
    }

    #[test]
    fn new_cards_stay_inside_and_apart() {
        for seed in 0..200 {
            let mut areas: Vec<Area> = Vec::new();
            for i in 0..6 {
                areas.push(Area::spread(seed * 100 + i, &areas));
            }
            for (i, a) in areas.iter().enumerate() {
                assert_eq!(*a, a.fit());
                assert!(areas[..i].iter().all(|b| !overlap(a, b)), "seed {seed}: {areas:?}");
            }
        }
    }

    #[test]
    fn a_new_task_leaves_the_other_cards_alone() {
        let (mut d, g, t) = doc(4);
        d.set_area(t[0], Area { x: 0.5, y: 0.5, w: 0.4, h: 0.4 });
        let before = cards(&d, g);
        d.add_task(g, Status::Active, "New");
        d.lay_out();
        assert_eq!(cards(&d, g)[..4], before);
        // Nothing more changes, and a file keeps it all.
        let again = d.clone();
        d.lay_out();
        assert_eq!(d, again);
        assert_eq!(crate::store::parse(&crate::store::to_json(&d).unwrap()).ok().unwrap(), d);
    }

    #[test]
    fn a_task_returns_to_its_place_with_a_free_colour() {
        let (mut d, g, t) = doc(3);
        let before = cards(&d, g);
        // All at once, as Undo does it.
        let moved = d.move_all(g, Status::Active, Status::Backlog).unwrap();
        d.lay_out();
        d.undo_move(&moved);
        d.lay_out();
        assert_eq!(cards(&d, g), before);

        // While it is away, new tasks take all colours.
        d.move_task(t[0], Status::Ideas);
        d.lay_out();
        for _ in 0..9 {
            d.add_task(g, Status::Active, "New");
        }
        d.remove(Item::Task(t[1]));
        d.lay_out();
        d.move_task(t[0], Status::Active);
        d.lay_out();
        let card = d.task(t[0]).unwrap().card.clone().unwrap();
        assert_eq!(card.area, before[0].area);
        assert_eq!(cards(&d, g).iter().filter(|c| c.label == card.label).count(), 1);
    }

    #[test]
    fn a_picked_colour_stays() {
        let (mut d, g, t) = doc(3);
        let taken = cards(&d, g)[1].label;
        d.set_label(t[0], taken);
        d.move_task(t[0], Status::Ideas);
        d.lay_out();
        d.move_task(t[0], Status::Active);
        d.lay_out();
        assert_eq!(d.task(t[0]).unwrap().card.as_ref().unwrap().label, taken);
    }

    #[test]
    fn in_another_group_a_card_gets_a_new_place() {
        let (mut d, g, t) = doc(2);
        let other = d.add_group("Other");
        let old = cards(&d, g)[0].clone();
        d.place_task(t[0], other, Status::Active, 0);
        d.lay_out();
        let new = &cards(&d, other)[0];
        assert!(new.is_on(other));
        assert_ne!(new.area, old.area);
    }

    #[test]
    fn moving_and_resizing_stop_at_the_edges() {
        let close = |a: Area, b: [f32; 4]| [a.x, a.y, a.w, a.h].iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
        let a = Area { x: 0.4, y: 0.4, w: 0.2, h: 0.2 };
        assert!(close(a.moved(9.0, -9.0), [0.8, 0.0, 0.2, 0.2]));
        assert!(close(a.resized(true, true, 0.1, 9.0), [0.4, 0.4, 0.3, 0.6]));
        assert!(close(a.resized(false, false, -9.0, 0.1), [0.0, 0.5, 0.6, 0.1]));
        // The opposite corner stays when it gets too small.
        assert!(close(a.resized(true, true, -9.0, -9.0), [0.4, 0.4, MIN.0, MIN.1]));
        assert!(close(a.resized(false, false, 9.0, 9.0), [0.6 - MIN.0, 0.6 - MIN.1, MIN.0, MIN.1]));
    }

    /// The smallest cards, in the corner where rounding could break the limits.
    #[test]
    fn resizing_any_corner_never_panics() {
        for i in 0..1000 {
            let mut r = Random(i);
            let mut a = Area { x: r.next(), y: r.next(), w: r.next() * 0.1, h: r.next() * 0.1 }.fit();
            for _ in 0..20 {
                a = a.resized(r.next() < 0.5, r.next() < 0.5, r.next() * 3.0 - 1.5, r.next() * 3.0 - 1.5);
                assert!(a.x >= 0.0 && a.y >= 0.0 && a.x + a.w <= 1.0001 && a.y + a.h <= 1.0001, "{a:?}");
            }
        }
    }
}
