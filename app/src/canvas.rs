//! The canvas in the Navigator: what it shows, how it is zoomed, and the cards of active tasks on it.
use crate::app::{App, Tab};
use crate::panels::{font, text};
use crate::theme::{self, ACCENT, VIEW_FRAME};
use eframe::egui::{
    self, Align2, Color32, Id, Painter, Popup, Pos2, Rect, Sense, SetOpenCommand, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use organizer_core::{Area, Item, Label, Msg, Status, ThemeId};

const MAX_ZOOM: f32 = 3.0;
/// The width of the palette: six colours, and its edges.
const PALETTE: f32 = 6.0 * 44.0 + 18.0;
const ASPECT: f32 = 16.0 / 10.0;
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
            // Layers will show the selected layer, once there are any.
            Tab::Layers | Tab::History | Tab::Info | Tab::Settings => None,
        }
    }
}

/// The part of the canvas on screen. The canvas is 1 × 1 in its own measure, and 16:10 on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    zoom: f32,
    /// The point of the canvas in the middle of the frame.
    center: Vec2,
}

impl Default for View {
    fn default() -> Self {
        View { zoom: 1.0, center: Vec2::splat(0.5) }
    }
}

impl View {
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// Zooms around the middle of the frame.
    pub fn zoom_by(&mut self, factor: f32) {
        self.zoom = (self.zoom * factor).clamp(1.0, MAX_ZOOM);
    }

    /// Zooms, and keeps the point of the canvas in place that is at `at` on screen.
    fn zoom_at(&mut self, frame: Rect, at: Pos2, factor: f32) {
        let off = at - frame.center();
        let old = off / self.size(frame);
        self.zoom_by(factor);
        self.center += old - off / self.size(frame);
        self.settle(frame);
    }

    /// Moves the canvas on screen, as far as its edges.
    fn pan(&mut self, frame: Rect, by: Vec2) {
        self.center -= by / self.size(frame);
        self.settle(frame);
    }

    /// Leaves no empty space beside the canvas that it could fill. Where it is smaller than the frame, it is in the middle.
    fn settle(&mut self, frame: Rect) {
        let half = (frame.size() / self.size(frame) / 2.0).min(Vec2::splat(0.5));
        self.center = self.center.clamp(half, Vec2::splat(1.0) - half);
    }

    /// Where the slider is, from 0 to 1. Logarithmic, so that each part of it zooms by the same factor.
    pub fn slider(&self) -> f32 {
        self.zoom.ln() / MAX_ZOOM.ln()
    }

    pub fn set_slider(&mut self, at: f32) {
        self.zoom = MAX_ZOOM.powf(at.clamp(0.0, 1.0));
    }

    /// How strong the red border is: the more, the further the view is zoomed in. Logarithmic, so that it is soon
    /// easy to see: half as strong as it gets at a tenth of the slider.
    fn border(&self) -> f32 {
        (1.0 + 99.0 * self.slider()).log(100.0)
    }

    /// The size of the whole canvas on screen. Zoomed out, it just fits into the frame.
    fn size(&self, frame: Rect) -> Vec2 {
        let width = frame.width().min(frame.height() * ASPECT);
        vec2(width, width / ASPECT) * self.zoom
    }

    fn rect(&self, frame: Rect, a: &Area) -> Rect {
        let size = self.size(frame);
        Rect::from_min_size(frame.center() + (vec2(a.x, a.y) - self.center) * size, vec2(a.w, a.h) * size)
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

/// The round handle for the colour: on the left edge, a third down from the top, or as near to it as is visible.
fn color_handle(frame: Rect, r: Rect) -> Pos2 {
    frame.shrink(11.0).clamp(pos2(r.left(), r.top() + r.height() / 3.0))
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
    /// The selected task, if its handles are shown: after a touch on its card that did not move it.
    pub handles: Option<u64>,
}

impl Default for Canvas {
    fn default() -> Self {
        Canvas { content: Content::Actions, view: View::default(), group: None, grab: None, handles: None }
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
        let p = ui.painter().with_clip_rect(frame);
        p.rect_filled(frame, 0.0, self.theme().sunken);
        match self.canvas.content {
            Content::Actions => self.task_canvas(ui, frame, &p),
        }
        let border = VIEW_FRAME.gamma_multiply(self.canvas.view.border());
        p.rect_stroke(frame, 0.0, Stroke::new(2.0, border), StrokeKind::Inside);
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
        self.canvas.handles = self.canvas.handles.filter(|t| self.selected == Some(Item::Task(*t)));
        self.canvas.view.settle(frame);
        self.touch_cards(ui, frame);
        // The canvas is a page with colours of its own, whatever the theme of the panels is.
        let page = self.canvas.view.rect(frame, &Area { x: 0.0, y: 0.0, w: 1.0, h: 1.0 });
        let (fill, line) = (theme::theme(ThemeId::Light).panel, Stroke::new(1.0, self.theme().line));
        p.rect(page, 0.0, fill, line, StrokeKind::Inside);

        let cards = self.cards();
        if cards.is_empty() {
            let msg = if group.is_some() { Msg::CanvasEmpty } else { Msg::CanvasNoGroup };
            let color = theme::theme(ThemeId::Light).muted;
            let g = text(ui, self.t(msg), font(14.0), color, page.width() - 24.0, 2);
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
        if let Some(card) = cards.last().filter(|c| self.canvas.handles == Some(c.task)) {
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
            // Far enough to the left for the palette to fit below.
            let handle = Rect::from_center_size(color_handle(frame, r), Vec2::splat(20.0));
            let left = handle.left().min(frame.right() - PALETTE).max(frame.left());
            self.palette(ui, card, handle.with_min_x(left).with_max_x(left + 20.0));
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
            self.canvas.view.pan(frame, touch.translation_delta);
            self.canvas.view.zoom_at(frame, touch.center_pos, touch.zoom_delta);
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
                _ => view.pan(frame, delta),
            }
        } else if let (true, None, Some(at)) =
            // egui doesn't count a finger held in place as a click, nor lets it drag afterwards.
            (re.clicked() || re.long_touched(), self.canvas.grab, re.interact_pointer_pos().or(origin))
        {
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

    /// The selected card, if its handles are shown.
    fn card_with_handles(&self) -> Option<Shown> {
        self.cards().pop().filter(|c| self.canvas.handles == Some(c.task))
    }

    /// The top card under a finger.
    fn card_at(&self, frame: Rect, at: Pos2) -> Option<Shown> {
        self.cards().into_iter().rev().find(|c| self.canvas.view.rect(frame, &c.area).contains(at))
    }

    /// What a finger takes that begins to move here. A card becomes the selected one.
    fn grab_at(&mut self, frame: Rect, start: Pos2) -> Grab {
        if let Some(card) = self.card_with_handles()
            && let Some(part) = corner_at(self.canvas.view.rect(frame, &card.area), start)
        {
            return Grab::Card { task: card.task, part, from: card.area, start };
        }
        let Some(card) = self.card_at(frame, start) else { return Grab::View };
        let task = Some(Item::Task(card.task));
        if self.selected != task {
            self.selected = task;
            self.canvas.handles = None;
        }
        Grab::Card { task: card.task, part: Part::Inside, from: card.area, start }
    }

    fn tap_card(&mut self, ui: &Ui, frame: Rect, at: Pos2) {
        // This tap only closes the palette, which egui does.
        if Popup::is_id_open(ui.ctx(), palette_id()) {
            return;
        }
        let handles = self.card_with_handles();
        if handles.is_some_and(|c| on_color_handle(frame, self.canvas.view.rect(frame, &c.area), at)) {
            Popup::open_id(ui.ctx(), palette_id());
        } else if let Some(card) = self.card_at(frame, at) {
            let task = Some(Item::Task(card.task));
            // The first tap shows the handles, another one hides them.
            let show = self.canvas.handles != Some(card.task);
            self.selected = task;
            self.canvas.handles = show.then_some(card.task);
        } else if let Some(group) = self.canvas.group {
            // Nothing selected would empty the canvas.
            self.selected = Some(Item::List(group, Status::Active));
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

    const WHOLE: Area = Area { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };

    #[test]
    fn zooming_keeps_the_point_between_the_fingers() {
        let mut v = View::default();
        // The frame is wider than 16:10, so first zoom until the canvas fills it.
        v.zoom_by(1.5);
        let at = pos2(110.0, 170.0);
        let under = |v: &View| {
            let r = v.rect(FRAME, &WHOLE);
            (at - r.min) / r.size()
        };
        for factor in [1.5, 1.5, 0.9] {
            let point = under(&v);
            v.zoom_at(FRAME, at, factor);
            assert!((under(&v) - point).length() < 1e-5);
        }
        v.zoom_at(FRAME, at, 99.0);
        assert_eq!(v.zoom, MAX_ZOOM);
    }

    #[test]
    fn the_canvas_is_16_by_10_and_leaves_no_space_it_could_fill() {
        let tall = Rect::from_min_size(Pos2::ZERO, vec2(300.0, 300.0));
        for frame in [FRAME, tall] {
            let mut v = View::default();
            v.pan(frame, vec2(50.0, -50.0));
            let r = v.rect(frame, &WHOLE);
            assert!((r.aspect_ratio() - ASPECT).abs() < 1e-3);
            assert!((r.center() - frame.center()).length() < 1e-3 && frame.expand(0.01).contains_rect(r));
            v.zoom_by(3.0);
            for by in [vec2(9999.0, 9999.0), vec2(-9999.0, -9999.0)] {
                v.pan(frame, by);
                assert!(v.rect(frame, &WHOLE).expand(0.01).contains_rect(frame));
            }
        }
    }

    #[test]
    fn the_border_grows_with_the_slider() {
        let mut v = View::default();
        for (slider, border) in [(-1.0, 0.0), (0.0, 0.0), (0.1, 0.519), (0.5, 0.851), (1.0, 1.0)] {
            v.set_slider(slider);
            assert!((v.border() - border).abs() < 1e-3, "{slider}");
            assert!((v.slider() - slider.clamp(0.0, 1.0)).abs() < 1e-4);
        }
    }

    #[test]
    fn corners_leave_room_to_move_a_small_card() {
        let r = Rect::from_min_size(pos2(100.0, 100.0), vec2(40.0, 30.0));
        assert_eq!(corner_at(r, r.center()), None);
        assert_eq!(corner_at(r, r.min + vec2(3.0, 3.0)), Some(Part::Corner { right: false, bottom: false }));
        assert_eq!(corner_at(r, r.max + vec2(15.0, 15.0)), Some(Part::Corner { right: true, bottom: true }));
        assert!(on_color_handle(FRAME, r, r.left_top() + vec2(-5.0, 10.0)));
        assert!(!on_color_handle(FRAME, r, r.left_top()));
    }
}
