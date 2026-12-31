//! The four interface brightnesses. Colours are from craft-libs' `pro`, `artcraft` and `pro-light-gray` themes.
use eframe::egui::Color32;
use organizer_core::ThemeId;

#[derive(Clone, Copy)]
pub struct Theme {
    pub panel: Color32,
    /// Behind the panel tabs, and the well of the navigator.
    pub sunken: Color32,
    pub line: Color32,
    pub edge: Color32,
    pub selected: Color32,
    pub pressed: Color32,
    pub text: Color32,
    pub muted: Color32,
    /// Inside a field for text, a number or a date.
    pub field: Color32,
    pub field_edge: Color32,
    /// The edge of the field being typed in.
    pub focus: Color32,
    /// The unit after a number, and what stands in an empty field.
    pub faint: Color32,
    /// The strip behind a dialog's title.
    pub title: Color32,
    /// The edge of a dialog.
    pub border: Color32,
    /// The outline of a dialog's Cancel button.
    pub button_edge: Color32,
    pub main_pressed: Color32,
    /// How dark the shadow of a dialog is.
    pub shadow: u8,
    pub light: bool,
}

pub const ACCENT: Color32 = Color32::from_rgb(0x37, 0x8e, 0xf0);
/// The main button of a dialog, and the pressed row of a menu: dark enough for white text.
pub const BUTTON: Color32 = Color32::from_rgb(0x1b, 0x77, 0xd7);
/// The cross of a dialog while it is pressed.
pub const CLOSE: Color32 = Color32::from_rgb(0xc4, 0x2b, 0x1c);
/// Behind selected text.
pub const SELECTION: Color32 = Color32::from_rgba_unmultiplied_const(0x37, 0x8e, 0xf0, 0x46);
pub const VIEW_FRAME: Color32 = Color32::from_rgb(0xff, 0x50, 0x50);
pub const ALL: [ThemeId; 4] = [ThemeId::Dark, ThemeId::MediumGray, ThemeId::LightGray, ThemeId::Light];

pub fn theme(id: ThemeId) -> Theme {
    let g = Color32::from_gray;
    let (dark_blue, light_blue) = (Color32::from_rgb(0x00, 0x5a, 0xac), Color32::from_rgb(0x00, 0x55, 0xa3));
    match id {
        ThemeId::Dark => Theme {
            panel: g(0x32),
            sunken: g(0x24),
            line: g(0x1e),
            edge: g(0x6a),
            selected: g(0x52),
            pressed: g(0x4e),
            text: g(0xde),
            muted: g(0xbf),
            field: g(0x24),
            field_edge: g(0x4a),
            focus: Color32::from_rgb(0x35, 0x84, 0xf4),
            faint: g(0xbf),
            title: g(0x3c),
            border: g(0x1e),
            button_edge: g(0xd5),
            main_pressed: dark_blue,
            shadow: 0x96,
            light: false,
        },
        ThemeId::MediumGray => Theme {
            panel: g(0x53),
            sunken: g(0x42),
            line: g(0x3e),
            edge: g(0x8a),
            selected: g(0x6b),
            pressed: g(0x70),
            text: g(0xee),
            muted: g(0xdf),
            field: g(0x45),
            field_edge: g(0x68),
            focus: Color32::from_rgb(0x7d, 0xb3, 0xfc),
            faint: g(0xc8),
            title: g(0x5e),
            border: g(0x42),
            button_edge: g(0xdf),
            main_pressed: dark_blue,
            shadow: 0x96,
            light: false,
        },
        ThemeId::LightGray => Theme {
            panel: g(0xb8),
            sunken: g(0xa0),
            line: g(0x9e),
            edge: g(0x6c),
            selected: g(0xd4),
            pressed: g(0xaa),
            text: g(0x14),
            muted: g(0x2e),
            field: g(0xd6),
            field_edge: g(0x8c),
            focus: Color32::from_rgb(0x13, 0x51, 0xa2),
            faint: g(0x3a),
            title: g(0xbd),
            border: g(0xa0),
            button_edge: g(0x2e),
            main_pressed: light_blue,
            shadow: 0x46,
            light: true,
        },
        ThemeId::Light => Theme {
            panel: g(0xf0),
            sunken: g(0xd6),
            line: g(0xd6),
            edge: g(0x8a),
            selected: g(0xcc),
            pressed: g(0xce),
            text: g(0x14),
            muted: g(0x40),
            field: g(0xff),
            field_edge: g(0xba),
            focus: Color32::from_rgb(0x1e, 0x76, 0xe3),
            faint: g(0x58),
            title: g(0xf6),
            border: g(0xd6),
            button_edge: g(0x40),
            main_pressed: light_blue,
            shadow: 0x32,
            light: true,
        },
    }
}
