//! Drawing. Each panel gets a rectangle and paints itself in it, sized for fingers.
use crate::app::{App, Ask, Dialog, Tab, TaskBox, TextBox, medium, semibold};
use crate::clock;
use crate::drag::{self, Drag, Mark};
use crate::icons::Icon;
use crate::platform;
use crate::theme::{self, ACCENT, BUTTON, CLOSE};
use crate::widgets::check_mark;
use eframe::egui::emath::GuiRounding;
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    self, Align2, Color32, FontFamily, FontId, Id, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};
use organizer_core::i18n::{date_time, task_count};
use organizer_core::{DateTime, Document, Item, Lang, Msg, Status, TimeFormat, brief};

const ROW: f32 = 44.0;
/// Where the name of a task begins in its row of the tree, and the space right of the row's last text.
const TASK_NAME: f32 = 84.0;
const ROW_END: f32 = 12.0;
const TAB: f32 = 38.0;
/// The title row of a dialog.
const TITLE: f32 = 40.0;
const STRIP: f32 = 50.0;
const BAR: f32 = 50.0;
/// The flyout buttons. The panels of one group share a tab bar, and a grip separates the groups.
const GROUPS: [&[Tab]; 2] = [&[Tab::Actions, Tab::Layers, Tab::History], &[Tab::Info, Tab::Settings]];
/// The tips in Info. `TipButtons` begins with the buttons it is about.
const TIPS: [Msg; 10] = [
    Msg::TipTask,
    Msg::TipGroup,
    Msg::TipHold,
    Msg::TipButtons,
    Msg::TipDone,
    Msg::TipDragCard,
    Msg::TipTapCard,
    Msg::TipFingers,
    Msg::TipRange,
    Msg::TipDay,
];

const GITHUB: &str = "https://github.com/luminal-apps/Luminal-Organizer";
/// Made by `scripts/licenses.py`.
const LICENSES: &str = include_str!("../assets/LICENSES.txt");

/// The open licence texts: where each line of the file ends, at this width of the panel.
pub struct LicensePage {
    width: f32,
    bottoms: Vec<f32>,
}

/// How a dialog differs from the others.
pub struct Frame {
    pub width: f32,
    /// A tap beside it closes it.
    pub stray: bool,
}

impl Default for Frame {
    fn default() -> Self {
        Frame { width: 300.0, stray: true }
    }
}

pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// PhotoCraft's mark for where a drop lands (`mark_rects` in craft-libs' `ghost.rs`): bands 2 points wide with
/// square ends, on a halo of the panel's colour that is 1 point wider on each side.
fn drop_mark(painter: &egui::Painter, bands: &[[Pos2; 2]], panel: Color32) {
    for (half, color) in [(2.0, panel), (1.0, ACCENT)] {
        for [from, to] in bands {
            let band = Rect::from_two_pos(*from, *to).expand(half).round_to_pixels(painter.pixels_per_point());
            painter.rect_filled(band, 0.0, color);
        }
    }
}

/// The card of a menu.
pub fn menu_frame(th: &theme::Theme) -> egui::Frame {
    let shadow = egui::Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(th.shadow) };
    let stroke = Stroke::new(1.0, th.border);
    egui::Frame::NONE.fill(th.panel).stroke(stroke).corner_radius(8.0).shadow(shadow).inner_margin(8.0)
}

fn split_top(r: Rect, h: f32) -> (Rect, Rect) {
    r.split_top_bottom_at_y((r.top() + h).min(r.bottom()))
}

/// Text of at most `rows` lines, ending in "…" when it does not fit.
pub fn text(ui: &Ui, s: &str, font: FontId, color: Color32, width: f32, rows: usize) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::simple(s.to_owned(), font, color, width);
    job.wrap = TextWrapping { max_width: width.max(1.0), max_rows: rows, ..Default::default() };
    ui.painter().layout_job(job)
}

/// Text at the right end of a row, placed by its right middle, on a plate if it has a colour. Returns where the space
/// before it ends.
fn end_text(ui: &Ui, end: Pos2, s: &str, ink: Color32, plate: Option<Color32>) -> f32 {
    let g = text(ui, s, font(13.0), ink, 120.0, 1);
    let place = Rect::from_min_size(pos2(end.x - g.size().x, end.y - g.size().y / 2.0), g.size());
    if let Some(fill) = plate {
        // Around the text, which stays in line with that of the other rows.
        ui.painter().rect_filled(place.expand2(vec2(5.0, 3.0)), 2.0, fill);
    }
    ui.painter().galley(place.min, g, ink);
    end.x - end_space(ui, s, ink, plate)
}

/// The width that `end_text` takes, with the gap before it.
fn end_space(ui: &Ui, s: &str, ink: Color32, plate: Option<Color32>) -> f32 {
    text(ui, s, font(13.0), ink, 120.0, 1).size().x + if plate.is_some() { 13.0 } else { 8.0 }
}

/// Text placed by its left middle.
pub fn label(ui: &Ui, at: Pos2, s: &str, font: FontId, color: Color32, width: f32, rows: usize) {
    let g = text(ui, s, font, color, width, rows);
    ui.painter().galley(pos2(at.x, at.y - g.size().y / 2.0), g, color);
}

impl App {
    pub fn show(&mut self, ui: &mut Ui, safe: Rect) {
        let main = if safe.width() > safe.height() {
            let (nav, main) = safe.split_left_right_at_x(safe.left() + safe.width() * 0.42);
            self.navigator(ui, nav);
            ui.painter().vline(main.left(), main.y_range(), Stroke::new(1.0, self.theme().line));
            main
        } else {
            let (nav, main) = split_top(safe, (safe.height() * 0.35).min(300.0));
            self.navigator(ui, nav);
            main
        };
        let (panel, strip) = main.split_left_right_at_x(main.right() - STRIP);
        self.strip(ui, strip);
        let (tabs, body) = split_top(panel, TAB);
        self.panel_tabs(ui, tabs);
        match self.tab {
            Tab::Actions => {
                self.panel_menu(ui, tabs);
                let (list, bar) = body.split_top_bottom_at_y((body.bottom() - BAR).max(body.top()));
                self.tree(ui, list);
                self.toolbar(ui, bar);
            }
            Tab::Layers => self.empty(ui, body, Msg::LayersSoon),
            Tab::History => {
                let (list, bar) = body.split_top_bottom_at_y((body.bottom() - BAR).max(body.top()));
                self.history(ui, list);
                self.history_bar(ui, bar);
            }
            Tab::Info => self.info(ui, body),
            Tab::Settings => self.settings(ui, body),
        }
        self.toast_bar(ui, panel);
        self.dialogs(ui);
    }

    /// The open panel's tab, next to those of the other panels in its group.
    fn panel_tabs(&mut self, ui: &Ui, r: Rect) {
        let th = self.theme();
        self.tab_bar(ui, r);
        let mut left = r.left();
        for &tab in GROUPS.into_iter().find(|g| g.contains(&self.tab)).unwrap_or_default() {
            let rect = self.tab_title(ui, r.with_min_x(left), self.t(tab_name(tab)), self.tab == tab);
            let re = ui.interact(rect, Id::unique(("tab-title", tab as u8)), Sense::click());
            if re.clicked() {
                self.tab = tab;
            } else if re.is_pointer_button_down_on() && self.tab != tab {
                ui.painter().rect_filled(rect, 0.0, th.pressed.gamma_multiply(0.5));
            }
            left = rect.right();
        }
    }

    /// The empty bar behind tab titles.
    fn tab_bar(&self, ui: &Ui, r: Rect) {
        let th = self.theme();
        ui.painter().rect_filled(r, 0.0, th.sunken);
        ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, th.line));
    }

    /// Draws one tab at the left of `r`, and returns its place.
    fn tab_title(&self, ui: &Ui, r: Rect, title: &str, open: bool) -> Rect {
        let th = self.theme();
        let p = ui.painter();
        let color = if open { th.text } else { th.muted };
        let g = text(ui, title, FontId::new(15.0, medium()), color, r.width() - 80.0, 1);
        let tab = Rect::from_min_size(r.min, vec2(g.size().x + 24.0, r.height()));
        if open {
            p.rect_filled(tab, 0.0, th.panel);
            p.hline(tab.x_range(), tab.top(), Stroke::new(1.0, th.line));
        }
        p.vline(tab.right(), tab.y_range(), Stroke::new(1.0, th.line));
        p.galley(pos2(tab.left() + 12.0, tab.center().y - g.size().y / 2.0), g, color);
        tab
    }

    fn navigator(&mut self, ui: &mut Ui, r: Rect) {
        let th = self.theme();
        let (tabs, body) = split_top(r, TAB);
        self.tab_bar(ui, tabs);
        self.tab_title(ui, tabs, self.t(Msg::Navigator), true);
        let (view, controls) = body.split_top_bottom_at_y((body.bottom() - 46.0).max(body.top()));
        let view = view.shrink2(vec2(8.0, 6.0));
        if view.is_positive() {
            self.canvas(ui, view);
        }

        let mid = controls.center().y - 2.0;
        let field = Rect::from_min_size(pos2(controls.left() + 8.0, mid - 15.0), vec2(82.0, 30.0));
        ui.painter().rect(field, 6.0, th.field, Stroke::new(1.0, th.field_edge), StrokeKind::Inside);
        let percent = format!("{:.0}", self.canvas.view.zoom() * 100.0);
        let mono = FontId::new(14.0, FontFamily::Monospace);
        // The number in the middle of what the unit leaves.
        let unit = ui.painter().text(field.right_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, "%", font(13.0), th.faint);
        let number = field.with_max_x(unit.left());
        ui.painter().text(number.center(), Align2::CENTER_CENTER, percent, mono, th.text);
        let minus = Rect::from_center_size(pos2(field.right() + 24.0, mid), Vec2::splat(44.0));
        let plus = Rect::from_center_size(pos2(controls.right() - 24.0, mid), Vec2::splat(44.0));
        for (rect, name, factor) in [(minus, "zoom-out", 1.0 / 1.25), (plus, "zoom-in", 1.25)] {
            let re = ui.interact(rect, Id::unique(name), Sense::click());
            let c = rect.center();
            let stroke = Stroke::new(1.5, th.text);
            ui.painter().hline(c.x - 6.0..=c.x + 6.0, c.y, stroke);
            if factor > 1.0 {
                ui.painter().vline(c.x, c.y - 6.0..=c.y + 6.0, stroke);
            }
            if re.clicked() {
                self.canvas.view.zoom_by(factor);
                // The canvas is drawn already.
                ui.ctx().request_repaint();
            }
        }
        let track = Rect::from_x_y_ranges(minus.right() + 6.0..=plus.left() - 6.0, mid - 20.0..=mid + 20.0);
        if track.width() > 20.0 {
            let re = ui.interact(track, Id::unique("zoom"), Sense::click_and_drag());
            if let Some(at) = re.interact_pointer_pos() {
                self.canvas.view.set_slider((at.x - track.left()) / track.width());
                ui.ctx().request_repaint();
            }
            let x = track.left() + self.canvas.view.slider() * track.width();
            ui.painter().hline(track.x_range(), mid, Stroke::new(3.0, th.edge));
            ui.painter().hline(track.left()..=x, mid, Stroke::new(3.0, th.text));
            ui.painter().circle(pos2(x, mid), 8.0, Color32::from_gray(0xee), Stroke::new(1.5, Color32::from_gray(0x28)));
        }
    }

    fn strip(&mut self, ui: &mut Ui, r: Rect) {
        let th = self.theme();
        ui.painter().vline(r.left(), r.y_range(), Stroke::new(1.0, th.line));
        ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, th.line));
        let mut y = r.top() + 8.0;
        for group in GROUPS {
            for i in 0..8 {
                let x = r.center().x - 12.25 + i as f32 * 3.5;
                ui.painter().vline(x, y..=y + 6.0, Stroke::new(1.0, th.edge));
            }
            y += 8.0;
            for &tab in group {
                let b = Rect::from_min_size(pos2(r.left() + 2.0, y), vec2(r.width() - 4.0, 46.0));
                let re = ui.interact(b, Id::unique(("tab", tab as u8)), Sense::click());
                if re.clicked() {
                    self.tab = tab;
                }
                if self.tab == tab {
                    ui.painter().rect(b, 3.0, th.selected, Stroke::new(1.5, ACCENT), StrokeKind::Inside);
                } else if re.is_pointer_button_down_on() {
                    ui.painter().rect_filled(b, 3.0, th.pressed);
                }
                self.icons.paint(ui.painter(), tab_icon(tab), b.center(), 26.0, th.text);
                y = b.bottom();
            }
            y += 8.0;
        }
    }

    /// The "…" button at the end of the tabs, and its menu. Both look like PhotoCraft's (craft-libs' `Menu` in its
    /// comfortable sizes), with rows sized for fingers.
    fn panel_menu(&mut self, ui: &mut Ui, tabs: Rect) {
        let th = self.theme();
        let b = Rect::from_min_max(pos2(tabs.right() - 48.0, tabs.top()), tabs.max);
        let re = ui.interact(b, Id::unique("panel-menu"), Sense::click());
        // The button stays pressed while its menu is open.
        if re.is_pointer_button_down_on() || egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&re)) {
            ui.painter().rect_filled(b.shrink2(vec2(4.0, 3.0)), 6.0, th.pressed);
        }
        for dx in [-5.0, 0.0, 5.0] {
            ui.painter().circle_filled(b.center() + vec2(dx, 0.0), 1.5, th.text);
        }
        let frame = menu_frame(&th);
        // Right under the button's face, and in line with the end of the tabs.
        let menu = egui::Popup::menu(&re).align(egui::RectAlign::BOTTOM_END).gap(-3.0).frame(frame);
        menu.show(|ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            for (msg, open) in [(Msg::ExpandAll, true), (Msg::CollapseAll, false)] {
                if self.menu_row(ui, msg, true) {
                    self.doc.set_all_open(open);
                    self.save();
                }
            }
            let (line, _) = ui.allocate_exact_size(vec2(ui.min_rect().width(), 9.0), Sense::hover());
            ui.painter().hline(line.x_range(), line.center().y, Stroke::new(1.0, th.line));
            // It needs a group to put its tasks in.
            if self.menu_row(ui, Msg::DaySchedule, !self.doc.groups.is_empty()) {
                self.open_day();
            }
        });
    }

    /// One row of a menu, dim if it can't be used now. Returns whether it was tapped.
    fn menu_row(&self, ui: &mut Ui, msg: Msg, live: bool) -> bool {
        // PhotoCraft's least width of a menu, without the padding, and its empty slot for a check mark at both ends.
        const WIDTH: f32 = 224.0;
        const SLOT: f32 = 24.0;
        let (r, re) = ui.allocate_exact_size(vec2(WIDTH, ROW), if live { Sense::click() } else { Sense::hover() });
        let mut ink = self.theme().text.gamma_multiply(if live { 1.0 } else { 0.4 });
        if live && re.is_pointer_button_down_on() {
            ui.painter().rect_filled(r, 0.0, BUTTON);
            ink = Color32::WHITE;
        }
        label(ui, r.left_center() + vec2(SLOT, 0.0), self.t(msg), font(15.0), ink, WIDTH - 2.0 * SLOT, 1);
        re.clicked()
    }

    fn tree(&mut self, ui: &mut Ui, r: Rect) {
        let mark = self.continue_drag(ui, r);
        // The rows are listed first: tapping one changes the tree.
        let rows = drag::rows(&self.doc, self.drags_group());
        let tops = self.row_tops(ui, &rows, r.width());
        let (pad, scroll) = match &self.drag {
            Some(d) => (d.pad, Some(d.scroll)),
            None => (0.0, self.tree_scroll.take()),
        };
        let view = Rect::from_min_max(r.min + vec2(0.0, pad), r.max);
        let mut held = None;
        let offset = ui
            .scope_builder(UiBuilder::new().max_rect(view), |ui| {
                ui.set_clip_rect(view);
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                // By default egui lets a finger scroll only once it has seen a touch, so the first swipe would do nothing.
                let source = egui::scroll_area::ScrollSource::ALL;
                let mut area = egui::ScrollArea::vertical().id_salt("tree").auto_shrink(false).scroll_source(source);
                if let Some(y) = scroll {
                    area = area.vertical_scroll_offset(y);
                }
                let output = area.show_viewport(ui, |ui, seen| {
                    ui.set_height(tops[rows.len()]);
                    let origin = ui.max_rect().min;
                    for (item, edges) in rows.iter().zip(tops.windows(2)) {
                        if edges[1] < seen.top() || edges[0] > seen.bottom() {
                            continue;
                        }
                        let size = vec2(r.width(), edges[1] - edges[0]);
                        let rect = Rect::from_min_size(origin + vec2(0.0, edges[0]), size);
                        if self.row(ui, rect, *item) {
                            held = Some((*item, rect));
                        }
                    }
                });
                output.state.clamped_offset().y
            })
            .inner;
        if let Some(mark) = mark {
            let top = view.top() - scroll.unwrap_or(offset);
            let (left, right) = (r.left() + 4.0, r.right() - 4.0);
            let at = |row: usize| top + tops[row.min(rows.len())];
            let bands = match mark {
                Mark::Line(row) => {
                    // At the very top or bottom the line stays whole.
                    let y = at(row).clamp(r.top() + 2.0, r.bottom() - 2.0);
                    // Indented like the rows it lands between.
                    let indent = if self.drags_group() { 0.0 } else { 44.0 };
                    vec![[pos2(left + indent, y), pos2(right, y)]]
                }
                Mark::Into(row) => {
                    let row = Rect::from_x_y_ranges(left..=right, at(row)..=at(row + 1)).shrink(2.0);
                    let corners = [row.left_top(), row.right_top(), row.right_bottom(), row.left_bottom()];
                    (0..4).map(|i| [corners[i], corners[(i + 1) % 4]]).collect()
                }
            };
            drop_mark(&ui.painter().with_clip_rect(r), &bands, self.theme().panel);
        }
        if let (Some((item, row)), None) = (held, &self.drag) {
            self.start_drag(ui, r, item, row, offset);
        }
    }

    /// The top of each row of the tree, and the bottom of the last one, from the top of the tree.
    fn row_tops(&self, ui: &Ui, rows: &[Item], width: f32) -> Vec<f32> {
        let mut y = 0.0;
        let mut tops = vec![y];
        for item in rows {
            y += match item {
                Item::Task(id) => self.doc.task(*id).map_or(ROW, |t| {
                    let name = self.task_name(ui, &brief(&t.title), t.when, width);
                    // Two lines fit in a common row.
                    (name.size().y + 8.0).ceil().max(ROW)
                }),
                _ => ROW,
            };
            tops.push(y);
        }
        tops
    }

    /// All lines of a task's name, as wide as its date leaves room for. The height of the row comes from it.
    fn task_name(&self, ui: &Ui, name: &str, when: Option<DateTime>, width: f32) -> std::sync::Arc<egui::Galley> {
        let date = when.map_or(0.0, |when| {
            let (s, ink, plate) = self.date_look(when);
            end_space(ui, &s, ink, plate)
        });
        text(ui, name, font(15.0), self.theme().text, width - TASK_NAME - ROW_END - date, usize::MAX)
    }

    fn drags_group(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| matches!(d.item, Item::Group(_)))
    }

    /// Lifts a held row.
    fn start_drag(&mut self, ui: &Ui, r: Rect, item: Item, row: Rect, offset: f32) {
        let Some(from) = ui.input(|i| i.pointer.interact_pos()) else { return };
        let (mut scroll, mut pad) = (offset, 0.0);
        match item {
            Item::List(..) => return,
            Item::Task(_) => {}
            Item::Group(id) => {
                // All groups fold: keep this one under the finger, as far as the others still fit.
                let index = self.doc.groups.iter().position(|g| g.id == id).unwrap_or(0);
                let hidden = (self.doc.groups.len() as f32 * ROW - r.height()).max(0.0);
                let free = (r.height() - self.doc.groups.len() as f32 * ROW).max(0.0);
                let wanted = index as f32 * ROW - (row.top() - r.top());
                scroll = wanted.clamp(0.0, hidden);
                pad = (-wanted).clamp(0.0, free);
            }
        }
        self.selected = Some(item);
        self.double_tap.reset();
        self.drag = Some(Drag { item, from, moved: false, scroll, pad });
        ui.ctx().request_repaint();
    }

    /// Follows the finger of a drag, scrolls near the edges, and drops the item when the finger lifts.
    fn continue_drag(&mut self, ui: &Ui, r: Rect) -> Option<Mark> {
        let mut drag = self.drag.take()?;
        let (pos, down, dt, cancelled) = ui.input(|i| {
            let cancelled = i.events.iter().any(|e| matches!(e, egui::Event::Touch { phase: egui::TouchPhase::Cancel, .. }));
            (i.pointer.interact_pos().unwrap_or(drag.from), i.pointer.primary_down(), i.stable_dt.min(0.1), cancelled)
        });
        let is_group = matches!(drag.item, Item::Group(_));
        let rows = drag::rows(&self.doc, is_group);
        let tops = self.row_tops(ui, &rows, r.width());
        drag.moved |= pos.distance(drag.from) > 8.0;
        if drag.moved && down {
            // The nearer to the edge, the faster.
            let down = ((pos.y - (r.bottom() - ROW)) / ROW).clamp(0.0, 1.0);
            let up = ((r.top() + ROW - pos.y) / ROW).clamp(0.0, 1.0);
            let hidden = (tops[rows.len()] - r.height()).max(0.0);
            let scroll = (drag.scroll + (down - up) * 600.0 * dt).clamp(0.0, hidden);
            if scroll != drag.scroll {
                drag.scroll = scroll;
                ui.ctx().request_repaint();
            }
        }
        let y = drag::in_rows(&tops, pos.y - r.top() - drag.pad + drag.scroll);
        let target = if drag.moved { drag::target(&self.doc, &rows, drag.item, y) } else { None };
        if down && !cancelled && self.doc.exists(drag.item) {
            self.drag = Some(drag);
            return target.map(|(_, mark)| mark);
        }
        if let (Some((place, _)), false) = (target, cancelled) {
            self.drop_at(drag.item, place);
        }
        if is_group {
            // The groups unfold again: keep the dragged one where the finger was.
            let rows = drag::rows(&self.doc, false);
            let index = rows.iter().position(|i| *i == drag.item).unwrap_or(0);
            let tops = self.row_tops(ui, &rows, r.width());
            let hidden = (tops[rows.len()] - r.height()).max(0.0);
            let below_top = (pos.y - r.top() - ROW / 2.0).clamp(0.0, (r.height() - ROW).max(0.0));
            self.tree_scroll = Some((tops[index] - below_top).clamp(0.0, hidden));
        }
        ui.ctx().request_repaint();
        None
    }

    /// Draws a row and answers taps on it. Returns whether a hold on it has just begun.
    fn row(&mut self, ui: &mut Ui, r: Rect, item: Item) -> bool {
        let th = self.theme();
        let lang = self.lang();
        let row = ui.interact(r, Id::unique(("row", item)), Sense::click());

        // What the row says, copied out so that the taps below can change the document.
        let mut date = None;
        let (name, side, open, indent, color_label) = match item {
            Item::Group(id) => {
                let Some(g) = self.doc.group(id) else { return false };
                (brief(&g.name), Some(task_count(lang, g.task_count())), Some(g.open && !self.drags_group()), 0.0, None)
            }
            Item::List(id, s) => {
                let Some(g) = self.doc.group(id) else { return false };
                let l = g.list(s);
                (status_name(s, lang).to_owned(), Some(task_count(lang, l.tasks.len())), None, 22.0, None)
            }
            Item::Task(id) => {
                let Some(t) = self.doc.task(id) else { return false };
                date = t.when;
                (brief(&t.title), None, None, 22.0, self.doc.label(id))
            }
        };

        if self.selected == Some(item) {
            ui.painter().rect_filled(r.shrink2(vec2(4.0, 0.0)), 0.0, th.selected);
        } else if row.is_pointer_button_down_on() {
            ui.painter().rect_filled(r.shrink2(vec2(4.0, 0.0)), 0.0, th.pressed.gamma_multiply(0.5));
        }

        let color = th.text;
        let mid = r.center().y;
        let left = r.left() + 14.0 + indent;
        let mut x = left;
        let mut right = r.right() - ROW_END;
        if let Some(side) = side {
            right = end_text(ui, pos2(right, mid), &side, th.muted, None);
        }
        if let Some(when) = date {
            self.date_plate(ui, pos2(right, mid), when);
        }
        // Only groups fold.
        if let Some(open) = open {
            triangle(ui, pos2(x + 6.0, mid), open, color);
        }
        let icon = match item {
            Item::Group(_) if open == Some(true) => Some(Icon::FolderOpen),
            Item::Group(_) => Some(Icon::Folder),
            Item::List(_, s) => Some(status_icon(s)),
            Item::Task(_) => None,
        };
        if let Some(icon) = icon {
            self.icons.paint(ui.painter(), icon, pos2(x + 30.0, mid), 22.0, color);
        } else {
            if let Some(label) = color_label {
                // From the line to just before the name.
                let block = Rect::from_x_y_ranges(x + 30.0..=x + 44.0, r.y_range());
                ui.painter().rect_filled(block, 0.0, theme::row_label(label, &th));
            }
            // Ties the tasks to their status: a line down from its icon, a little past the row at both ends.
            ui.painter().vline(x + 30.0, r.y_range().expand(5.0), Stroke::new(1.0, th.line));
        }
        if let Item::Task(_) = item {
            let name = self.task_name(ui, &name, date, r.width());
            ui.painter().galley(pos2(r.left() + TASK_NAME, mid - name.size().y / 2.0), name, color);
        } else {
            x += 48.0;
            label(ui, pos2(x, mid), &name, font(16.0), color, right - x, 1);
        }

        if row.clicked() {
            let on_arrow = open.is_some() && row.interact_pointer_pos().is_some_and(|p| p.x < left + 20.0);
            let (time, max_delay) = (ui.input(|i| i.time), ui.ctx().options(|o| o.input_options.max_double_click_delay));
            let double = !on_arrow && self.double_tap.tap(item, time, max_delay);
            if on_arrow {
                self.double_tap.reset();
            } else {
                self.selected = Some(item);
                self.canvas.handles = None;
            }
            // The arrow folds on every tap, the rest of the row on a double tap.
            match item {
                Item::Group(id) if on_arrow || double => {
                    self.doc.toggle_open(id);
                    self.save();
                }
                Item::Task(id) if double => self.adjust_task(id),
                _ => {}
            }
        }
        row.long_touched()
    }

    fn toolbar(&mut self, ui: &mut Ui, r: Rect) {
        let th = self.theme();
        ui.painter().hline(r.left() + 6.0..=r.right() - 6.0, r.top(), Stroke::new(1.0, th.line));
        let buttons = [Icon::Stop, Icon::Record, Icon::Play, Icon::Folder, Icon::Plus, Icon::Trash, Icon::Properties];
        // Where the tasks are that the selected row stands for, if it has any.
        let filled = self.selected.is_some_and(|s| self.doc.count(s) > 0);
        let from = match self.selected {
            Some(Item::Task(t)) => self.doc.locate(t).map(|l| l.1),
            Some(Item::List(_, s)) if filled => Some(s),
            _ => None,
        };
        let w = (r.width() - 8.0) / buttons.len() as f32;
        let ctx = ui.ctx().clone();
        for (i, icon) in buttons.into_iter().enumerate() {
            let b = Rect::from_min_size(pos2(r.left() + 4.0 + i as f32 * w, r.top() + 1.0), vec2(w, r.height() - 1.0));
            let target = match icon {
                Icon::Stop => Some(Status::Backlog),
                Icon::Record => Some(Status::Ideas),
                Icon::Play => Some(Status::Active),
                _ => None,
            };
            let live = match icon {
                Icon::Stop | Icon::Record | Icon::Play => from.is_some() && from != target,
                Icon::Plus => self.selected.is_some(),
                Icon::Trash => filled || matches!(self.selected, Some(Item::Group(_))),
                Icon::Properties => matches!(self.selected, Some(Item::Group(_) | Item::Task(_))),
                _ => true,
            };
            if !self.tool(ui, b, Id::unique(("tool", i)), icon, live) {
                continue;
            }
            match (icon, target) {
                (_, Some(to)) => self.move_selected(&ctx, to),
                (Icon::Folder, _) => self.ask(Ask::AddGroup),
                (Icon::Plus, _) => match self.add_target() {
                    Some((g, s)) => self.ask(Ask::AddTask(g, s)),
                    None => self.say(&ctx, Msg::SelectStatus, None),
                },
                (Icon::Trash, _) => self.delete_selected(&ctx),
                _ => self.adjust_selected(&ctx),
            }
        }
    }

    /// One button of a bottom row, pale when it has nothing to work on. True when tapped.
    fn tool(&mut self, ui: &Ui, b: Rect, id: Id, icon: Icon, live: bool) -> bool {
        let th = self.theme();
        let re = ui.interact(b, id, Sense::click());
        if re.is_pointer_button_down_on() {
            ui.painter().rect_filled(b.shrink(3.0), 3.0, th.pressed);
        }
        let color = if live { th.text } else { th.text.gamma_multiply(0.42) };
        self.icons.paint(ui.painter(), icon, b.center(), 24.0, color);
        re.clicked()
    }

    /// The date of a task at the right end of its row, on a plate that says how near it is. Returns where the space
    /// for the name ends.
    fn date_plate(&self, ui: &Ui, end: Pos2, when: DateTime) -> f32 {
        // The colour changes as time passes.
        ui.ctx().request_repaint_after(clock::until_next_minute());
        let (s, ink, plate) = self.date_look(when);
        end_text(ui, end, &s, ink, plate)
    }

    /// The text of a date in a row, its colour, and that of the plate if it has one.
    fn date_look(&self, when: DateTime) -> (String, Color32, Option<Color32>) {
        let th = self.theme();
        let plate = clock::nearness(when).map(|label| theme::row_label(label, &th));
        let s = date_time(self.lang(), self.doc.settings.time_format, when, false);
        (s, plate.map_or(th.muted, theme::ink_on), plate)
    }

    /// The deleted tasks, the latest on top. A tap anywhere on a row checks it, and holding one checks a range.
    fn history(&mut self, ui: &mut Ui, r: Rect) {
        if self.doc.history.is_empty() {
            self.empty(ui, r, Msg::HistoryEmpty);
            return;
        }
        let th = self.theme();
        let count = self.doc.history.len();
        let (mut toggle, mut held) = (None, None);
        ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
            ui.set_clip_rect(r);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            egui::ScrollArea::vertical().id_salt("history").auto_shrink(false).show_rows(ui, ROW, count, |ui, range| {
                for deleted in self.doc.history.iter().rev().skip(range.start).take(range.len()) {
                    let id = deleted.task.id;
                    let (r, _) = ui.allocate_exact_size(vec2(r.width(), ROW), Sense::hover());
                    let row = ui.interact(r, Id::unique(("deleted", id)), Sense::click());
                    let check_area = Rect::from_min_size(r.min, vec2(44.0, r.height()));
                    if row.is_pointer_button_down_on() {
                        ui.painter().rect_filled(r.shrink2(vec2(4.0, 0.0)), 0.0, th.pressed.gamma_multiply(0.5));
                    }
                    if row.clicked() {
                        toggle = Some(id);
                    }
                    if row.long_touched() {
                        held = Some(id);
                    }
                    checkbox(ui, check_area.center(), self.checked.contains(&id), th.edge);
                    let x = r.left() + 50.0;
                    let mut end = pos2(r.right() - 12.0, r.center().y);
                    if let Some(when) = deleted.task.when {
                        end.x = self.date_plate(ui, end, when);
                    }
                    label(ui, pos2(x, end.y), &brief(&deleted.task.title), font(15.0), th.text, end.x - x, 2);
                }
            });
        });
        if let Some(id) = toggle {
            self.toggle_deleted(id);
            ui.ctx().request_repaint();
        }
        if let Some(id) = held {
            self.check_deleted_range(id);
            ui.ctx().request_repaint();
        }
    }

    fn history_bar(&mut self, ui: &mut Ui, r: Rect) {
        ui.painter().hline(r.left() + 6.0..=r.right() - 6.0, r.top(), Stroke::new(1.0, self.theme().line));
        let size = vec2(52.0, r.height() - 1.0);
        let trash = Rect::from_min_size(pos2(r.right() - 4.0 - size.x, r.top() + 1.0), size);
        let frame = trash.translate(vec2(-size.x, 0.0));
        // Not beside the bin, so that a missed tap deletes nothing.
        let restore = frame.translate(vec2(-size.x, 0.0));
        if self.tool(ui, restore, Id::unique("history-restore"), Icon::Restore, !self.checked.is_empty()) {
            let ctx = ui.ctx().clone();
            self.restore_checked(&ctx);
            ctx.request_repaint();
        }
        if self.tool(ui, frame, Id::unique("history-all"), Icon::Frame, !self.doc.history.is_empty()) {
            self.check_all_deleted();
            ui.ctx().request_repaint();
        }
        if self.tool(ui, trash, Id::unique("history-erase"), Icon::Trash, !self.checked.is_empty()) {
            let ctx = ui.ctx().clone();
            self.erase_checked(&ctx);
            ctx.request_repaint();
        }
    }

    fn empty(&self, ui: &Ui, r: Rect, msg: Msg) {
        ui.painter().text(r.center(), Align2::CENTER_CENTER, self.t(msg), font(15.0), self.theme().muted);
    }

    /// The title of a section in a panel.
    fn heading(&self, ui: &mut Ui, msg: Msg) {
        let (h, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
        let font = FontId::new(14.0, medium());
        label(ui, h.left_center() + vec2(0.0, 4.0), self.t(msg), font, self.theme().muted, h.width(), 1);
    }

    /// A button as wide as the panel: an outlined pill, like PhotoCraft's Quick Actions.
    fn panel_button(&self, ui: &mut Ui, name: &str) -> egui::Response {
        let th = self.theme();
        // The gap between buttons belongs to them, for fingers.
        let (row, re) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
        let pill = row.shrink2(vec2(0.0, 4.0));
        let fill = if re.is_pointer_button_down_on() { th.pressed } else { th.panel };
        ui.painter().rect(pill, pill.height() / 2.0, fill, Stroke::new(1.5, th.text), StrokeKind::Inside);
        ui.painter().text(pill.center(), Align2::CENTER_CENTER, name, font(16.0), th.text);
        re
    }

    fn info(&mut self, ui: &mut Ui, r: Rect) {
        if self.license_page.is_some() {
            return self.license_texts(ui, r);
        }
        ui.scope_builder(UiBuilder::new().max_rect(r.shrink2(vec2(14.0, 0.0))), |ui| {
            ui.set_clip_rect(r);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                self.heading(ui, Msg::AppData);
                for (msg, run) in [(Msg::Export, App::export as fn(&mut App)), (Msg::Import, |_| platform::pick_import())] {
                    let re = self.panel_button(ui, self.t(msg));
                    if re.clicked() {
                        run(self);
                    }
                }
                ui.add_space(8.0);
                if self.section(ui, Msg::Tips, self.tips_open) {
                    self.tips_open = !self.tips_open;
                }
                if self.tips_open {
                    self.tips(ui);
                }
                if self.section(ui, Msg::Licenses, self.licenses_open) {
                    self.licenses_open = !self.licenses_open;
                }
                if self.licenses_open {
                    for credit in [Msg::CreditLook, Msg::CreditIcons, Msg::CreditFonts, Msg::CreditCode] {
                        self.bullet(ui, credit, &[]);
                    }
                    if self.panel_button(ui, self.t(Msg::LicenseTexts)).clicked() {
                        // The next frame finds its lines' places.
                        self.license_page = Some(LicensePage { width: 0.0, bottoms: Vec::new() });
                        ui.ctx().request_repaint();
                    }
                    ui.add_space(8.0);
                }
                let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
                ui.painter().hline(row.x_range(), row.top(), Stroke::new(1.0, self.theme().line));
                let version = format!("{} v{} · ", self.t(Msg::AppName), env!("CARGO_PKG_VERSION"));
                let g = text(ui, &version, font(14.0), self.theme().muted, row.width(), 1);
                let end = row.left_center() + vec2(g.size().x, 0.0);
                ui.painter().galley(row.left_center() - vec2(0.0, g.size().y / 2.0), g, self.theme().muted);
                if self.link(ui, end, row, Msg::GitHub) && !platform::open_page(GITHUB) {
                    self.say(&ui.ctx().clone(), Msg::NoBrowser, None);
                }
            });
        });
    }

    /// A link placed by its left middle, underlined as in PhotoCraft's About box. True when tapped: the whole height of
    /// the row counts, and a little beside the text.
    fn link(&self, ui: &Ui, at: Pos2, row: Rect, msg: Msg) -> bool {
        let th = self.theme();
        let g = text(ui, self.t(msg), font(14.0), th.link, row.right() - at.x, 1);
        let r = Rect::from_min_size(at - vec2(0.0, g.size().y / 2.0), g.size());
        let re = ui.interact(
            r.with_min_y(row.top()).with_max_y(row.bottom()).expand2(vec2(10.0, 0.0)),
            Id::unique(("link", msg as u32)),
            Sense::click(),
        );
        if re.is_pointer_button_down_on() {
            ui.painter().rect_filled(r.expand2(vec2(3.0, 2.0)), 3.0, th.pressed);
        }
        ui.painter().galley(r.min, g, th.link);
        ui.painter().hline(r.x_range(), r.bottom() + 1.0, Stroke::new(1.0, th.link));
        re.clicked()
    }

    /// The title of a section that folds, like those of PhotoCraft's Properties panel (craft-libs' `Section`): a line
    /// above, a triangle and a strong title. True when tapped.
    fn section(&self, ui: &mut Ui, msg: Msg, open: bool) -> bool {
        let th = self.theme();
        let (row, re) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
        if re.is_pointer_button_down_on() {
            ui.painter().rect_filled(row, 0.0, th.pressed.gamma_multiply(0.5));
        }
        ui.painter().hline(row.x_range(), row.top(), Stroke::new(1.0, th.line));
        triangle(ui, pos2(row.left() + 6.0, row.center().y), open, th.text);
        let at = row.left_center() + vec2(22.0, 0.0);
        label(ui, at, self.t(msg), FontId::new(16.0, semibold()), th.text, row.width() - 22.0, 1);
        re.clicked()
    }

    /// What the interface doesn't show by itself, as a list.
    fn tips(&mut self, ui: &mut Ui) {
        for tip in TIPS {
            let icons: &[Icon] = match tip {
                Msg::TipButtons => &[Icon::Stop, Icon::Record, Icon::Play],
                _ => &[],
            };
            self.bullet(ui, tip, icons);
        }
        ui.add_space(4.0);
    }

    /// One entry of a list, with the icons of buttons before its text.
    fn bullet(&mut self, ui: &mut Ui, msg: Msg, icons: &[Icon]) {
        const INDENT: f32 = 16.0;
        const ICON: f32 = 22.0;
        let color = self.theme().text;
        let width = ui.available_width();
        let mut job = LayoutJob::simple(self.t(msg).to_owned(), font(15.0), color, width - INDENT);
        // Room for the icons in the first line.
        job.sections[0].leading_space = icons.len() as f32 * ICON;
        let g = ui.painter().layout_job(job);
        let (r, _) = ui.allocate_exact_size(vec2(width, g.size().y + 10.0), Sense::hover());
        let at = r.min + vec2(INDENT, 0.0);
        let middle = at.y + g.rows.first().map_or(0.0, |row| row.height() / 2.0);
        ui.painter().circle_filled(pos2(r.left() + 5.0, middle), 2.0, color);
        for (i, icon) in icons.iter().enumerate() {
            let center = pos2(at.x + 9.0 + i as f32 * ICON, middle);
            self.icons.paint(ui.painter(), *icon, center, 18.0, color);
        }
        ui.painter().galley(at, g, color);
    }

    /// The full licence texts, in place of the rest of Info. Only what is on screen is laid out: it is a long text.
    fn license_texts(&mut self, ui: &mut Ui, r: Rect) {
        let th = self.theme();
        let (bar, body) = split_top(r, ROW);
        let back = ui.interact(bar, Id::unique("licenses-back"), Sense::click());
        if back.is_pointer_button_down_on() {
            ui.painter().rect_filled(bar, 0.0, th.pressed.gamma_multiply(0.5));
        }
        let tip = pos2(bar.left() + 16.0, bar.center().y);
        let arrow = vec![tip + vec2(5.0, -6.0), tip + vec2(-1.0, 0.0), tip + vec2(5.0, 6.0)];
        ui.painter().add(Shape::line(arrow, Stroke::new(2.0, th.text)));
        let at = bar.left_center() + vec2(36.0, 0.0);
        label(ui, at, self.t(Msg::LicenseTexts), FontId::new(16.0, semibold()), th.text, bar.width() - 50.0, 1);
        ui.painter().hline(bar.x_range(), bar.bottom(), Stroke::new(1.0, th.line));
        if back.clicked() {
            self.license_page = None;
            ui.ctx().request_repaint();
            return;
        }

        let width = body.width() - 28.0;
        // A line of the file is a paragraph, and one with "#" names what the text below it is for.
        let paragraph = |ui: &Ui, line: &str| match line.strip_prefix("# ") {
            Some(title) => text(ui, title, FontId::new(14.0, semibold()), th.text, width, usize::MAX),
            None => text(ui, line, font(13.0), th.muted, width, usize::MAX),
        };
        if self.license_page.as_ref().is_none_or(|page| page.width != width) {
            let mut bottom = 10.0;
            let bottoms = LICENSES.lines().map(|line| {
                bottom += match line {
                    "" => 8.0,
                    _ => paragraph(ui, line).size().y + 2.0,
                };
                bottom
            });
            self.license_page = Some(LicensePage { width, bottoms: bottoms.collect() });
        }
        let Some(page) = &self.license_page else { return };
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            ui.set_clip_rect(body);
            egui::ScrollArea::vertical().id_salt("licenses").auto_shrink(false).show_viewport(ui, |ui, view| {
                let height = page.bottoms.last().copied().unwrap_or(0.0) + 14.0;
                let (r, _) = ui.allocate_exact_size(vec2(body.width(), height), Sense::hover());
                let first = page.bottoms.partition_point(|bottom| *bottom < view.top());
                for (i, line) in LICENSES.lines().enumerate().skip(first) {
                    let top = if i == 0 { 10.0 } else { page.bottoms[i - 1] };
                    if top > view.bottom() {
                        break;
                    }
                    if !line.is_empty() {
                        ui.painter().galley(r.min + vec2(14.0, top), paragraph(ui, line), th.text);
                    }
                }
            });
        });
    }

    /// One of several choices in a panel, with PhotoCraft's radio button (craft-libs' `Radio` in its comfortable
    /// size). True when tapped and not the current one yet.
    fn choice(&self, ui: &mut Ui, name: &str, current: bool) -> bool {
        const SIDE: f32 = 18.0;
        const EDGE: f32 = 1.5;
        let th = self.theme();
        let (row, re) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
        let c = pos2(row.left() + SIDE / 2.0, row.center().y);
        let pressed = re.is_pointer_button_down_on();
        if current {
            ui.painter().circle_filled(c, SIDE / 2.0, ACCENT);
            ui.painter().circle_filled(c, SIDE * 0.25, Color32::WHITE);
        } else {
            // The ring stays inside the button's size.
            let (fill, edge) = if pressed { (th.pressed, th.muted) } else { (th.field, th.faint) };
            ui.painter().circle(c, (SIDE - EDGE) / 2.0, fill, Stroke::new(EDGE, edge));
        }
        let left = SIDE + 13.0;
        label(ui, pos2(row.left() + left, c.y), name, font(16.0), th.text, row.width() - left, 1);
        re.clicked() && !current
    }

    fn settings(&mut self, ui: &mut Ui, r: Rect) {
        let th = self.theme();
        ui.scope_builder(UiBuilder::new().max_rect(r.shrink2(vec2(14.0, 0.0))), |ui| {
            ui.set_clip_rect(r);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                self.heading(ui, Msg::Theme);
                let (swatches, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
                let size = ((swatches.width() - 24.0) / 4.0).min(48.0);
                for (i, id) in theme::ALL.into_iter().enumerate() {
                    let at = swatches.min + vec2(i as f32 * (size + 8.0), 2.0);
                    let s = Rect::from_min_size(at, Vec2::splat(size));
                    let current = self.doc.settings.theme == id;
                    let stroke = if current { Stroke::new(3.0, ACCENT) } else { Stroke::new(1.0, th.edge) };
                    ui.painter().rect(s, 3.0, theme::theme(id).panel, stroke, StrokeKind::Inside);
                    if ui.interact(s, Id::unique(("theme", i)), Sense::click()).clicked() && !current {
                        self.set_theme(id);
                    }
                }
                self.heading(ui, Msg::Language);
                // Each in its own language, so that it can be found in an interface one can't read.
                let phone = Msg::LanguageSystem.text(self.system_lang);
                for (name, value) in [(phone, None), ("English", Some(Lang::En)), ("Русский", Some(Lang::Ru))] {
                    if self.choice(ui, name, self.doc.settings.language == value) {
                        self.set_language(value);
                    }
                }
                self.heading(ui, Msg::TimeFormat);
                for (msg, value) in [(Msg::Hours24, TimeFormat::H24), (Msg::Hours12, TimeFormat::H12)] {
                    if self.choice(ui, self.t(msg), self.doc.settings.time_format == value) {
                        self.set_time_format(value);
                    }
                }
                ui.add_space(12.0);
                if self.panel_button(ui, self.t(Msg::ResetForm)).clicked() && self.dialog.is_none() {
                    self.dialog = Some(Dialog::ResetDay);
                }
                ui.add_space(8.0);
            });
        });
    }

    fn toast_bar(&mut self, ui: &mut Ui, panel: Rect) {
        let Some(toast) = &self.toast else { return };
        let th = self.theme();
        // A strip docked to the buttons below, like the rest of the panel.
        let r = Rect::from_min_max(
            pos2(panel.left() + 4.0, panel.bottom() - BAR - 46.0),
            pos2(panel.right() - 4.0, panel.bottom() - BAR),
        );
        let (message, undo) = (toast.text.clone(), toast.undo.is_some());
        let undo_text = self.t(Msg::Undo);
        let area = egui::Area::new(Id::unique("toast")).fixed_pos(r.min).order(egui::Order::Foreground);
        let tapped = area.show(ui.ctx(), |ui| {
            let (_, re) = ui.allocate_exact_size(r.size(), Sense::click());
            ui.painter().rect(r, 3.0, th.sunken, Stroke::new(1.0, th.edge), StrokeKind::Inside);
            let mut width = r.width() - 24.0;
            if undo {
                let g = text(ui, undo_text, font(14.0), th.text, 120.0, 1);
                let b = Rect::from_min_max(pos2(r.right() - g.size().x - 34.0, r.top() + 7.0), r.max - vec2(8.0, 7.0));
                let fill = if re.is_pointer_button_down_on() { th.pressed } else { th.panel };
                ui.painter().rect(b, 3.0, fill, Stroke::new(1.0, th.edge), StrokeKind::Inside);
                ui.painter().galley(b.center() - g.size() / 2.0, g, th.text);
                width -= b.width() + 8.0;
            }
            label(ui, r.left_center() + vec2(12.0, 0.0), &message, font(14.0), th.text, width, 2);
            // The right half is the Undo button: a target no finger misses.
            re.clicked().then(|| re.interact_pointer_pos().is_some_and(|p| p.x > r.center().x))
        });
        match tapped.inner {
            Some(true) if undo => self.undo(),
            Some(_) => self.toast = None,
            None => {}
        }
    }

    /// A dialog like PhotoCraft's (`DialogHeaderLook::Flat` in craft-libs), with buttons sized for fingers.
    /// `MainActivity.showDialog` draws the same in Java.
    /// Returns what the body returned, then whether Cancel (or the cross) or the main button was tapped.
    pub fn dialog_frame<R>(
        &self,
        ui: &Ui,
        id: &str,
        title: &str,
        main: &str,
        look: Frame,
        body: impl FnOnce(&mut Ui) -> R,
    ) -> (R, bool, bool) {
        let th = self.theme();
        let Frame { width, stray } = look;
        let shadow = egui::Shadow { offset: [0, 10], blur: 32, spread: 0, color: Color32::from_black_alpha(th.shadow) };
        let frame = egui::Frame::NONE.fill(th.panel).stroke(Stroke::new(1.0, th.border)).corner_radius(8.0).shadow(shadow);
        let modal = egui::Modal::new(Id::unique(id)).frame(frame).show(ui.ctx(), |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let (bar, _) = ui.allocate_exact_size(vec2(width, TITLE), Sense::hover());
            // Inside the edge, so with a smaller radius.
            let top = egui::CornerRadius { nw: 7, ne: 7, sw: 0, se: 0 };
            ui.painter().rect_filled(bar, top, th.title);
            label(ui, bar.left_center() + vec2(13.0, 0.0), title, FontId::new(17.0, semibold()), th.text, width - 64.0, 1);
            let close = bar.with_min_x(bar.right() - 44.0);
            let cross = ui.interact(close, Id::unique((id, "close")), Sense::click());
            let mut ink = th.text;
            if cross.is_pointer_button_down_on() {
                ui.painter().rect_filled(close, egui::CornerRadius { nw: 0, ..top }, CLOSE);
                ink = Color32::WHITE;
            }
            for side in [-6.0, 6.0] {
                let ends = [close.center() + vec2(-6.0, side), close.center() + vec2(6.0, -side)];
                ui.painter().line_segment(ends, Stroke::new(1.5, ink));
            }
            let result = egui::Frame::NONE.inner_margin(16.0).show(ui, body).inner;
            let (row, _) = ui.allocate_exact_size(vec2(width, 56.0), Sense::hover());
            let size = vec2(104.0, 40.0);
            let right = Rect::from_min_size(pos2(row.right() - 16.0 - size.x, row.top()), size);
            let left = right.translate(vec2(-size.x - 6.0, 0.0));
            let mut tapped = [cross.clicked(), false];
            for (i, (r, s)) in [(left, self.t(Msg::Cancel)), (right, main)].into_iter().enumerate() {
                let re = ui.interact(r, Id::unique((id, i)), Sense::click());
                let (mut fill, ink) = if i == 1 { (BUTTON, Color32::WHITE) } else { (th.panel, th.text) };
                if re.is_pointer_button_down_on() {
                    fill = if i == 1 { th.main_pressed } else { th.pressed };
                }
                let stroke = if i == 1 { Stroke::NONE } else { Stroke::new(1.0, th.button_edge) };
                ui.painter().rect(r, size.y / 2.0, fill, stroke, StrokeKind::Inside);
                ui.painter().text(r.center(), Align2::CENTER_CENTER, s, font(15.0), ink);
                tapped[i] |= re.clicked();
            }
            (result, tapped)
        });
        let close = modal.should_close();
        let (result, [cancel, ok]) = modal.inner;
        (result, cancel || (close && stray && !ok), ok)
    }

    /// Draws the open dialog. Each one returns itself while it stays open.
    fn dialogs(&mut self, ui: &Ui) {
        self.dialog = match self.dialog.take() {
            Some(Dialog::DeleteGroup(id)) => self.delete_dialog(ui, id),
            Some(Dialog::Import(doc)) => self.import_dialog(ui, doc),
            Some(Dialog::Name(ask, Some(text_box))) => self.name_dialog(ui, ask, text_box),
            Some(Dialog::Task(id, Some(task_box))) => self.task_dialog(ui, id, task_box),
            Some(Dialog::Day(day)) => self.day_dialog(ui, day),
            Some(Dialog::ReplaceDay(day)) => self.replace_day_dialog(ui, day),
            Some(Dialog::ResetDay) => self.reset_day_dialog(ui),
            // None, or one that Java shows.
            other => other,
        };
    }

    fn delete_dialog(&mut self, ui: &Ui, id: u64) -> Option<Dialog> {
        let item = Item::Group(id);
        let question = self.t(if self.doc.count(item) > 0 { Msg::DeleteFullGroup } else { Msg::DeleteEmptyGroup });
        let name = &brief(self.doc.name(item).unwrap_or_default());
        let color = self.theme().text;
        let ((), cancel, delete) =
            self.dialog_frame(ui, "confirm", self.t(Msg::DeleteGroup), self.t(Msg::Delete), Frame::default(), |ui| {
                paragraph(ui, name, FontId::new(15.0, medium()), color, 3);
                paragraph(ui, question, font(15.0), color, 3);
            });
        if delete {
            self.delete(ui.ctx(), item);
        }
        (!cancel && !delete).then_some(Dialog::DeleteGroup(id))
    }

    fn import_dialog(&mut self, ui: &Ui, doc: Document) -> Option<Dialog> {
        let color = self.theme().text;
        let count = |msg, doc: &Document| format!("{}: {}", self.t(msg), task_count(self.lang(), doc.task_count()));
        let lines = [count(Msg::ImportInFile, &doc), count(Msg::ImportInApp, &self.doc), self.t(Msg::ImportQuestion).to_owned()];
        let ((), cancel, replace) =
            self.dialog_frame(ui, "import", self.t(Msg::Import), self.t(Msg::Replace), Frame::default(), |ui| {
                for s in &lines {
                    paragraph(ui, s, font(15.0), color, 4);
                }
            });
        if replace {
            self.import(doc);
            ui.ctx().request_repaint();
            return None;
        }
        (!cancel).then_some(Dialog::Import(doc))
    }

    /// The preview's box for a name. `MainActivity.askText` draws the same in Java.
    fn name_dialog(&mut self, ui: &Ui, ask: Ask, mut text_box: TextBox) -> Option<Dialog> {
        let th = self.theme();
        let TextBox { title, caption, ok: main, text: value, fresh } = &mut text_box;
        let (_, cancel, ok) = self.dialog_frame(ui, "text", title, main, Frame::default(), |ui| {
            if !caption.is_empty() {
                field_caption(ui, caption, th.text);
            }
            text_field(ui, &th, value, *fresh, true)
        });
        *fresh = false;
        if ok {
            self.answer(ask, &text_box.text);
            return None;
        }
        (!cancel).then_some(Dialog::Name(ask, Some(text_box)))
    }

    /// "Task adjustments" of the preview. `MainActivity.adjustTask` draws the same in Java, but with Android's
    /// date and time pickers: here the date is typed, as 2027-01-07 14:00.
    fn task_dialog(&mut self, ui: &Ui, id: u64, mut task_box: TaskBox) -> Option<Dialog> {
        let th = self.theme();
        let TaskBox { name, when } = &mut task_box;
        let (enter, cancel, save) =
            self.dialog_frame(ui, "task", self.t(Msg::TaskAdjustments), self.t(Msg::Save), Frame::default(), |ui| {
                field_caption(ui, self.t(Msg::NameContent), th.text);
                // Enter makes a new line in it.
                text_field(ui, &th, name, false, true);
                ui.add_space(12.0);
                field_caption(ui, self.t(Msg::DateTime), th.text);
                text_field(ui, &th, when, false, false)
            });
        let typed = when.trim();
        let date = if typed.is_empty() { Some(None) } else { typed.parse::<DateTime>().ok().map(Some) };
        match date {
            Some(date) if save || enter => {
                self.answer_task(id, name, date);
                None
            }
            _ if cancel => None,
            // Also when the date can't be read.
            _ => Some(Dialog::Task(id, Some(task_box))),
        }
    }
}

/// A paragraph of a dialog.
pub fn paragraph(ui: &mut Ui, s: &str, font: FontId, color: Color32, rows: usize) {
    let g = text(ui, s, font, color, 268.0, rows);
    let (r, _) = ui.allocate_exact_size(vec2(268.0, g.size().y + 6.0), Sense::hover());
    ui.painter().galley(r.min, g, color);
}

/// The name of a field in a dialog, above it.
pub fn field_caption(ui: &mut Ui, s: &str, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(268.0, 24.0), Sense::hover());
    label(ui, pos2(r.left(), r.top() + 9.0), s, font(14.0), color, r.width(), 1);
}

/// The text field of a dialog, focused when `fresh`. True when Enter was pressed in it, unless it has several `lines`.
fn text_field(ui: &mut Ui, th: &theme::Theme, value: &mut String, fresh: bool, lines: bool) -> bool {
    let edit = if lines { egui::TextEdit::multiline(value).desired_rows(1) } else { egui::TextEdit::singleline(value) };
    let edit = edit.font(font(16.0)).margin(10.0).desired_width(f32::INFINITY);
    let edit = ui
        .scope(|ui| {
            let v = ui.visuals_mut();
            v.text_edit_bg_color = Some(th.field);
            v.selection = egui::style::Selection { bg_fill: theme::SELECTION, stroke: Stroke::new(1.0, th.focus) };
            for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
                w.bg_stroke = Stroke::new(1.0, th.field_edge);
                w.corner_radius = 6.0.into();
                w.expansion = 0.0;
            }
            ui.add(edit)
        })
        .inner;
    if fresh {
        edit.request_focus();
    }
    !lines && edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

fn tab_name(tab: Tab) -> Msg {
    match tab {
        Tab::Actions => Msg::Actions,
        Tab::Layers => Msg::Layers,
        Tab::History => Msg::History,
        Tab::Info => Msg::Info,
        Tab::Settings => Msg::Settings,
    }
}

fn tab_icon(tab: Tab) -> Icon {
    match tab {
        Tab::Actions => Icon::Play,
        Tab::Layers => Icon::Layers,
        Tab::History => Icon::History,
        Tab::Info => Icon::Info,
        Tab::Settings => Icon::Settings,
    }
}

fn status_name(s: Status, lang: Lang) -> &'static str {
    match s {
        Status::Active => Msg::Active,
        Status::Ideas => Msg::Ideas,
        Status::Backlog => Msg::Backlog,
    }
    .text(lang)
}

/// The same symbols as the buttons that move a task there.
fn status_icon(s: Status) -> Icon {
    match s {
        Status::Active => Icon::Play,
        Status::Ideas => Icon::Record,
        Status::Backlog => Icon::Stop,
    }
}

fn triangle(ui: &Ui, c: Pos2, open: bool, color: Color32) {
    let points = if open {
        vec![c + vec2(-6.0, -3.5), c + vec2(6.0, -3.5), c + vec2(0.0, 4.5)]
    } else {
        vec![c + vec2(-3.5, -6.0), c + vec2(4.5, 0.0), c + vec2(-3.5, 6.0)]
    };
    ui.painter().add(Shape::convex_polygon(points, color, Stroke::NONE));
}

pub fn checkbox(ui: &Ui, c: Pos2, on: bool, edge: Color32) {
    let b = Rect::from_center_size(c, Vec2::splat(18.0));
    if on {
        ui.painter().rect_filled(b, 4.0, ACCENT);
        check_mark(ui, c, Color32::WHITE);
    } else {
        ui.painter().rect_stroke(b, 4.0, Stroke::new(1.5, edge), StrokeKind::Inside);
    }
}
