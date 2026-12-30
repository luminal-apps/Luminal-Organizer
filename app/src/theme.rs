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
    pub light: bool,
}

pub const ACCENT: Color32 = Color32::from_rgb(0x37, 0x8e, 0xf0);
/// The main button of a dialog: dark enough for white text.
pub const BUTTON: Color32 = Color32::from_rgb(0x14, 0x73, 0xe6);
pub const VIEW_FRAME: Color32 = Color32::from_rgb(0xff, 0x50, 0x50);
pub const ALL: [ThemeId; 4] = [ThemeId::Dark, ThemeId::MediumGray, ThemeId::LightGray, ThemeId::Light];

pub fn theme(id: ThemeId) -> Theme {
    let g = Color32::from_gray;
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
            light: true,
        },
    }
}
