//! The canvas in the Navigator: what it shows, how it is zoomed, and the cards of active tasks on it.
use crate::app::{App, Tab};
use crate::panels::{font, text};
use crate::theme::{self, ACCENT, VIEW_FRAME};
use eframe::egui::{
    self, Align2, Color32, Id, Painter, Popup, Pos2, Rect, Sense, SetOpenCommand, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use organizer_core::{Area, Item, Label, Msg, ThemeId};

const MAX_ZOOM: f32 = 4.0;
/// How far the slider goes until the red border is gone.
const BORDER_FADE: f32 = 0.2;
/// How near a finger must be to a handle.
const REACH: f32 = 20.0;

/// What the canvas shows. Tabs without a canvas of their own leave the last one in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Content {
    /// The active tasks of the selected group, as cards.
    Actions,
}

impl Content {
    fn of(tab: Tab) -> Option<Content> {
        match tab {
            Tab::Actions => Some(Content::Actions),
            Tab::History | Tab::Info | Tab::Settings => None,
        }
    }
}

/// The part of the canvas on screen. The canvas is 1 × 1 and fills the frame it is drawn in when zoomed out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    zoom: f32,
    /// The point of the canvas at the left top of the frame.
    origin: Vec2,
}

impl Default for View {
    fn default() -> Self {
        View { zoom: 1.0, origin: Vec2::ZERO }
    }
}

impl View {
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// Zooms, and keeps the point in place that is at `at`, counted in parts of the frame.
    pub fn zoom_by(&mut self, at: Vec2, factor: f32) {
        let old = self.zoom;
        self.zoom = (old * factor).clamp(1.0, MAX_ZOOM);
        self.shift(at / old - at / self.zoom);
    }

    /// Moves the view, in parts of the canvas, as far as its edges.
    fn shift(&mut self, by: Vec2) {
        self.origin = (self.origin + by).clamp(Vec2::ZERO, Vec2::splat(1.0 - 1.0 / self.zoom));
    }

    /// Where the slider is, from 0 to 1. Logarithmic, so that each part of it zooms by the same factor.
    pub fn slider(&self) -> f32 {
        self.zoom.ln() / MAX_ZOOM.ln()
    }

    /// Zooms around the middle of the frame.
    pub fn set_slider(&mut self, at: f32) {
        self.zoom_by(Vec2::splat(0.5), MAX_ZOOM.powf(at.clamp(0.0, 1.0)) / self.zoom);
    }

    /// How strong the border is: it shows that the whole canvas is visible.
    fn border(&self) -> f32 {
        (1.0 - self.slider() / BORDER_FADE).clamp(0.0, 1.0)
    }

    /// The size of the whole canvas on screen.
    fn size(&self, frame: Rect) -> Vec2 {
        frame.size() * self.zoom
    }

    fn rect(&self, frame: Rect, a: &Area) -> Rect {
        let size = self.size(frame);
        Rect::from_min_size(frame.min + (vec2(a.x, a.y) - self.origin) * size, vec2(a.w, a.h) * size)
    }
}

/// A part of the selected card that a finger can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Inside,
    Corner { right: bool, bottom: bool },
}

const CORNERS: [(bool, bool); 4] = [(false, false), (true, false), (true, true), (false, true)];

fn corner(r: Rect, (right, bottom): (bool, bool)) -> Pos2 {
    pos2(if right { r.right() } else { r.left() }, if bottom { r.bottom() } else { r.top() })
}

/// The corner of the selected card under a finger. On a small card, most of the inside is left for moving it.
fn corner_at(r: Rect, at: Pos2) -> Option<Part> {
    let reach = if r.contains(at) { (r.size() * 0.3).min(Vec2::splat(REACH)) } else { Vec2::splat(REACH) };
    let (right, bottom) = (at.x > r.center().x, at.y > r.center().y);
    let off = (at - corner(r, (right, bottom))).abs();
    (off.x <= reach.x && off.y <= reach.y).then_some(Part::Corner { right, bottom })
}

/// The round handle for the colour: in the middle of the upper edge, or as near to it as is visible.
fn color_handle(frame: Rect, r: Rect) -> Pos2 {
    frame.shrink(11.0).clamp(r.center_top())
}

fn on_color_handle(frame: Rect, r: Rect, at: Pos2) -> bool {
    let d = at.distance(color_handle(frame, r));
    d <= REACH && CORNERS.iter().all(|c| d < at.distance(corner(r, *c)))
}

/// What the fingers on the canvas are doing.
#[derive(Clone, Copy, Debug)]
enum Grab {
    /// Moving the canvas.
    View,
    /// Moving or resizing a card that was here before.
    Card { task: u64, part: Part, from: Area, start: Pos2 },
}

pub struct Canvas {
    content: Content,
    pub view: View,
    /// The group on the canvas.
    group: Option<u64>,
    grab: Option<Grab>,
}

impl Default for Canvas {
    fn default() -> Self {
        Canvas { content: Content::Actions, view: View::default(), group: None, grab: None }
    }
}

/// A card as it is drawn.
struct Shown {
    task: u64,
    title: String,
    label: Label,
    area: Area,
}

impl App {
    /// Draws the canvas in its frame and answers the fingers on it.
    pub fn canvas(&mut self, ui: &mut Ui, frame: Rect) {
        if let Some(content) = Content::of(self.tab) {
            self.canvas.content = content;
        }
        // The canvas is a page with colours of its own, whatever the theme of the panels is.
        let p = ui.painter().with_clip_rect(frame);
        p.rect_filled(frame, 2.0, theme::theme(ThemeId::Light).sunken);
        match self.canvas.content {
            Content::Actions => self.task_canvas(ui, frame, &p),
        }
        let border = VIEW_FRAME.gamma_multiply(self.canvas.view.border());
        p.rect_stroke(frame, 3.0, Stroke::new(2.0, border), StrokeKind::Inside);
    }

    /// The active tasks of the selected group, the top one last.
    fn cards(&self) -> Vec<Shown> {
        let Some(group) = self.canvas.group.and_then(|g| self.doc.group(g)) else { return Vec::new() };
        let shown = |t: &organizer_core::Task| {
            let card = t.card.as_ref()?;
            Some(Shown { task: t.id, title: t.title.clone(), label: card.label, area: card.area })
        };
        let mut cards: Vec<Shown> = group.active.tasks.iter().filter_map(shown).collect();
        // The selected one is above the others.
        cards.sort_by_key(|c| self.selected == Some(Item::Task(c.task)));
        cards
    }

    fn task_canvas(&mut self, ui: &mut Ui, frame: Rect, p: &Painter) {
        let group = match self.selected {
            Some(Item::Group(g) | Item::List(g, _)) => Some(g),
            Some(Item::Task(t)) => self.doc.locate(t).map(|l| l.0),
            None => None,
        };
        if self.canvas.group != group {
            // Each group has a canvas of its own, seen as a whole at first.
            self.canvas = Canvas { group, ..Canvas::default() };
        }
        self.touch_cards(ui, frame);

        let cards = self.cards();
        if cards.is_empty() {
            let msg = if group.is_some() { Msg::CanvasEmpty } else { Msg::CanvasNoGroup };
            let color = theme::theme(ThemeId::Light).muted;
            let g = text(ui, self.t(msg), font(14.0), color, frame.width() - 24.0, 2);
            p.galley(Align2::CENTER_CENTER.anchor_size(frame.center(), g.size()).min, g, color);
        }
        for card in &cards {
            let r = self.canvas.view.rect(frame, &card.area);
            if !r.intersects(frame) {
                continue;
            }
            let (fill, edge) = theme::label(card.label);
            p.rect(r, 2.0, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
            // The text grows slower than the card, so that zooming in shows more of it. In half points, because every
            // size is drawn anew for the screen.
            let size = (22.0 * self.canvas.view.zoom().sqrt()).round() / 2.0;
            let inside = r.shrink(4.0);
            let rows = (inside.height() / (size * 1.25)).max(1.0) as usize;
            let ink = theme::ink_on(fill);
            if inside.is_positive() {
                let g = text(ui, &card.title, font(size), ink, inside.width(), rows);
                p.with_clip_rect(r.intersect(frame)).galley(inside.min, g, ink);
            }
        }
        if let Some(card) = cards.last().filter(|c| self.selected == Some(Item::Task(c.task))) {
            let r = self.canvas.view.rect(frame, &card.area);
            p.rect_stroke(r, 0.0, Stroke::new(1.5, ACCENT), StrokeKind::Middle);
            for c in CORNERS {
                let handle = Rect::from_center_size(corner(r, c), Vec2::splat(9.0));
                p.rect(handle, 0.0, Color32::WHITE, Stroke::new(1.5, ACCENT), StrokeKind::Inside);
            }
            if r.intersects(frame) {
                let at = color_handle(frame, r);
                p.circle(at, 8.0, theme::label(card.label).0, Stroke::new(2.0, Color32::WHITE));
                p.circle_stroke(at, 9.5, Stroke::new(1.5, ACCENT));
            }
            self.palette(ui, card, Rect::from_center_size(color_handle(frame, r), Vec2::splat(20.0)));
        }
    }

    fn touch_cards(&mut self, ui: &Ui, frame: Rect) {
        let re = ui.interact(frame, Id::unique("canvas"), Sense::click_and_drag());
        let (touch, origin, delta, cancelled) = ui.input(|i| {
            let cancelled = i.events.iter().any(|e| matches!(e, egui::Event::Touch { phase: egui::TouchPhase::Cancel, .. }));
            (i.multi_touch(), i.pointer.press_origin(), i.pointer.delta(), cancelled)
        });
        if cancelled {
            self.put_card_back();
        } else if let Some(touch) = touch.filter(|_| re.is_pointer_button_down_on()) {
            // The first finger may have begun to move a card.
            self.put_card_back();
            self.canvas.grab = Some(Grab::View);
            let view = &mut self.canvas.view;
            view.shift(-touch.translation_delta / view.size(frame));
            view.zoom_by((touch.center_pos - frame.min) / frame.size(), touch.zoom_delta);
        } else if re.dragged() || re.drag_stopped() {
            if self.canvas.grab.is_none() {
                let start = origin.or(re.interact_pointer_pos()).unwrap_or(frame.center());
                self.canvas.grab = Some(self.grab_at(frame, start));
            }
            let view = &mut self.canvas.view;
            match self.canvas.grab {
                Some(Grab::Card { task, part, from, start }) => {
                    if let Some(at) = re.interact_pointer_pos() {
                        let by = (at - start) / view.size(frame);
                        let area = match part {
                            Part::Inside => from.moved(by.x, by.y),
                            Part::Corner { right, bottom } => from.resized(right, bottom, by.x, by.y),
                        };
                        self.doc.set_area(task, area);
                    }
                }
                _ => view.shift(-delta / view.size(frame)),
            }
        } else if let (true, None, Some(at)) = (re.clicked(), self.canvas.grab, re.interact_pointer_pos()) {
            self.tap_card(ui, frame, at);
        }
        if !re.is_pointer_button_down_on()
            && let Some(Grab::Card { task, from, .. }) = self.canvas.grab.take()
            && self.doc.task(task).and_then(|t| t.card.as_ref()).is_some_and(|c| c.area != from)
        {
            self.save();
        }
    }

    /// Ends the moving of a card as if it had not begun.
    fn put_card_back(&mut self) {
        if let Some(Grab::Card { task, from, .. }) = self.canvas.grab {
            self.doc.set_area(task, from);
            self.canvas.grab = Some(Grab::View);
        }
    }

    /// The selected card, if it is on the canvas.
    fn selected_card(&self) -> Option<Shown> {
        self.cards().pop().filter(|c| self.selected == Some(Item::Task(c.task)))
    }

    /// The top card under a finger.
    fn card_at(&self, frame: Rect, at: Pos2) -> Option<Shown> {
        self.cards().into_iter().rev().find(|c| self.canvas.view.rect(frame, &c.area).contains(at))
    }

    /// What a finger takes that begins to move here. A card becomes the selected one.
    fn grab_at(&mut self, frame: Rect, start: Pos2) -> Grab {
        if let Some(card) = self.selected_card()
            && let Some(part) = corner_at(self.canvas.view.rect(frame, &card.area), start)
        {
            return Grab::Card { task: card.task, part, from: card.area, start };
        }
        let Some(card) = self.card_at(frame, start) else { return Grab::View };
        self.selected = Some(Item::Task(card.task));
        Grab::Card { task: card.task, part: Part::Inside, from: card.area, start }
    }

    fn tap_card(&mut self, ui: &Ui, frame: Rect, at: Pos2) {
        // This tap only closes the palette, which egui does.
        if Popup::is_id_open(ui.ctx(), palette_id()) {
            return;
        }
        let selected = self.selected_card();
        if selected.is_some_and(|c| on_color_handle(frame, self.canvas.view.rect(frame, &c.area), at)) {
            Popup::open_id(ui.ctx(), palette_id());
        } else if let Some(card) = self.card_at(frame, at) {
            self.selected = Some(Item::Task(card.task));
        } else if let (Some(Item::Task(_)), Some(group)) = (self.selected, self.canvas.group) {
            // Nothing selected would empty the canvas.
            self.selected = Some(Item::Group(group));
        }
    }

    /// The label colours, to choose one for a card. It looks like the "…" menu.
    fn palette(&mut self, ui: &Ui, card: &Shown, handle: Rect) {
        let th = self.theme();
        let popup = Popup::new(palette_id(), ui.ctx().clone(), handle, ui.layer_id())
            .open_memory(None::<SetOpenCommand>)
            .gap(4.0)
            .frame(crate::panels::menu_frame(&th));
        let picked = popup.show(|ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let mut picked = None;
            for row in Label::ALL.chunks(6) {
                ui.horizontal(|ui| {
                    for &label in row {
                        let (r, re) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::click());
                        if re.is_pointer_button_down_on() {
                            ui.painter().rect_filled(r, 4.0, th.pressed);
                        }
                        let ring = Color32::from_gray(0xee);
                        ui.painter().circle(r.center(), 13.0, theme::label(label).0, Stroke::new(1.5, ring));
                        if label == card.label {
                            ui.painter().circle_stroke(r.center(), 17.0, Stroke::new(2.0, ACCENT));
                        }
                        if re.clicked() {
                            picked = Some(label);
                        }
                    }
                });
            }
            picked
        });
        if let Some(label) = picked.and_then(|p| p.inner) {
            self.doc.set_label(card.task, label);
            self.save();
            Popup::close_id(ui.ctx(), palette_id());
        }
    }
}

fn palette_id() -> Id {
    Id::unique("palette")
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Rect = Rect { min: pos2(10.0, 20.0), max: pos2(410.0, 220.0) };

    #[test]
    fn zooming_keeps_the_point_between_the_fingers() {
        let mut v = View::default();
        let at = vec2(0.25, 0.75);
        for factor in [1.5, 2.0, 0.9] {
            let point = v.origin + at / v.zoom;
            v.zoom_by(at, factor);
            assert!((v.origin + at / v.zoom - point).length() < 1e-5);
        }
        v.zoom_by(at, 99.0);
        assert_eq!(v.zoom, MAX_ZOOM);
        // Zoomed out, the canvas fills the frame again.
        v.zoom_by(at, 0.001);
        assert_eq!(v, View::default());
        v.shift(vec2(0.3, -0.3));
        assert_eq!(v, View::default());
    }

    #[test]
    fn the_border_fades_over_the_first_fifth_of_the_slider() {
        let mut v = View::default();
        for (slider, border) in [(0.0, 1.0), (0.1, 0.5), (0.2, 0.0), (1.0, 0.0), (-1.0, 1.0)] {
            v.set_slider(slider);
            assert!((v.border() - border).abs() < 1e-4, "{slider}");
            assert!((v.slider() - slider.clamp(0.0, 1.0)).abs() < 1e-4);
        }
    }

    #[test]
    fn corners_leave_room_to_move_a_small_card() {
        let r = Rect::from_min_size(pos2(100.0, 100.0), vec2(40.0, 30.0));
        assert_eq!(corner_at(r, r.center()), None);
        assert_eq!(corner_at(r, r.min + vec2(3.0, 3.0)), Some(Part::Corner { right: false, bottom: false }));
        assert_eq!(corner_at(r, r.max + vec2(15.0, 15.0)), Some(Part::Corner { right: true, bottom: true }));
        assert!(on_color_handle(FRAME, r, r.center_top() - vec2(0.0, 5.0)));
        assert!(!on_color_handle(FRAME, r, r.left_top()));
    }
}
