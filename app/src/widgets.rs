//! Controls for dialogs and panels, in PhotoCraft's look and sized for fingers.
use crate::app::medium;
use crate::panels::{checkbox, font, label, menu_frame};
use crate::theme::{BUTTON, Theme};
use eframe::egui::{
    self, Color32, FontId, Id, Popup, PopupCloseBehavior, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

/// The height of a field or button in a dialog.
pub const FIELD: f32 = 44.0;

/// The box of a field that is tapped rather than typed in.
pub fn field_box(ui: &Ui, th: &Theme, r: Rect, pressed: bool, focused: bool) {
    let fill = if pressed { th.pressed } else { th.field };
    let edge = if focused { th.focus } else { th.field_edge };
    ui.painter().rect(r, 6.0, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
}

/// A dropdown like PhotoCraft's (craft-libs' `Select`): a field with a thin chevron. Its list is as wide as the field,
/// with a check mark at the current entry. Returns the entry that was tapped.
pub fn dropdown<T: Copy + PartialEq>(
    ui: &mut Ui,
    th: &Theme,
    id: &str,
    width: f32,
    current: T,
    entries: &[(T, String)],
) -> Option<T> {
    /// Where the check mark is.
    const SLOT: f32 = 30.0;
    /// A half row at the end shows that the list goes on.
    const MOST: f32 = 5.5 * FIELD;
    let (r, _) = ui.allocate_exact_size(vec2(width, FIELD), Sense::hover());
    let re = ui.interact(r, Id::unique(id), Sense::click());
    let open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&re));
    field_box(ui, th, r, re.is_pointer_button_down_on() || open, open);
    let name = entries.iter().find(|e| e.0 == current).map_or("", |e| e.1.as_str());
    label(ui, r.left_center() + vec2(10.0, 0.0), name, font(16.0), th.text, width - 44.0, 1);
    let c = pos2(r.right() - 20.0, r.center().y);
    let chevron = vec![c + vec2(-5.0, -2.5), c + vec2(0.0, 2.5), c + vec2(5.0, -2.5)];
    ui.painter().add(Shape::line(chevron, Stroke::new(1.5, th.text)));

    let inner = width - 2.0 * 9.0;
    let popup = Popup::menu(&re).gap(2.0).frame(menu_frame(th)).close_behavior(PopupCloseBehavior::CloseOnClick);
    let picked = popup.show(|ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let mut picked = None;
        let mut area = egui::ScrollArea::vertical().max_height(MOST);
        if re.clicked() {
            // Just opened: with the current entry in view, and those around it.
            let index = entries.iter().position(|e| e.0 == current).unwrap_or(0);
            area = area.vertical_scroll_offset((index as f32 - 2.0).max(0.0) * FIELD);
        }
        area.show(ui, |ui| {
            for (value, name) in entries {
                let (row, re) = ui.allocate_exact_size(vec2(inner, FIELD), Sense::click());
                let mut ink = th.text;
                if re.is_pointer_button_down_on() {
                    ui.painter().rect_filled(row, 0.0, BUTTON);
                    ink = Color32::WHITE;
                }
                if *value == current {
                    check_mark(ui, row.left_center() + vec2(SLOT / 2.0, 0.0), ink);
                }
                label(ui, row.left_center() + vec2(SLOT, 0.0), name, font(15.0), ink, inner - SLOT - 6.0, 1);
                if re.clicked() {
                    picked = Some(*value);
                }
            }
        });
        picked
    });
    picked.and_then(|p| p.inner)
}

pub fn check_mark(ui: &Ui, c: egui::Pos2, color: Color32) {
    let points = vec![c + vec2(-4.5, 0.5), c + vec2(-1.5, 3.5), c + vec2(4.5, -3.5)];
    ui.painter().add(Shape::line(points, Stroke::new(2.0, color)));
}

/// A checkbox with its text: the whole row can be tapped. True when it was.
pub fn check_row(ui: &mut Ui, th: &Theme, width: f32, name: &str, on: bool) -> bool {
    let (row, re) = ui.allocate_exact_size(vec2(width, FIELD), Sense::click());
    if re.is_pointer_button_down_on() {
        ui.painter().rect_filled(row, 4.0, th.pressed.gamma_multiply(0.5));
    }
    checkbox(ui, row.left_center() + vec2(9.0, 0.0), on, th.faint);
    label(ui, row.left_center() + vec2(28.0, 0.0), name, font(15.0), th.text, width - 28.0, 2);
    re.clicked()
}

/// The cross at the end of a field, which takes its content back. True when tapped.
pub fn clear_button(ui: &Ui, th: &Theme, r: Rect, id: Id) -> bool {
    let re = ui.interact(r, id, Sense::click());
    if re.is_pointer_button_down_on() {
        ui.painter().rect_filled(r.shrink(1.0), 5.0, th.pressed);
    }
    for side in [-5.0, 5.0] {
        let ends = [r.center() + vec2(-5.0, side), r.center() + vec2(5.0, -side)];
        ui.painter().line_segment(ends, Stroke::new(1.5, th.text));
    }
    re.clicked()
}

/// A small outlined button of a dialog. True when tapped.
pub fn small_button(ui: &Ui, th: &Theme, r: Rect, id: Id, name: &str) -> bool {
    let re = ui.interact(r, id, Sense::click());
    let fill = if re.is_pointer_button_down_on() { th.pressed } else { th.panel };
    ui.painter().rect(r, 6.0, fill, Stroke::new(1.0, th.button_edge), StrokeKind::Inside);
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, name, FontId::new(13.0, medium()), th.text);
    re.clicked()
}
