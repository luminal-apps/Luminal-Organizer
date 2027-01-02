//! SVG icons, rasterised in white at the exact pixel size and tinted when painted.
use eframe::egui::{Color32, ColorImage, Painter, Rect, TextureHandle, TextureOptions, Vec2, pos2};
use resvg::{tiny_skia, usvg};
use std::collections::HashMap;

macro_rules! icons {
    ($($id:ident $file:literal),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Icon { $($id),* }
        impl Icon {
            fn svg(self) -> &'static str {
                match self { $(Icon::$id => include_str!(concat!("../assets/icons/", $file, ".svg"))),* }
            }
        }
    };
}
icons! {
    Play "player-play", Record "circle", Stop "square", Folder "folder", FolderOpen "folder-open",
    Plus "plus", Trash "trash", Restore "rotate-clockwise", Frame "frame-corners", Properties "adjustment-layer", Layers "stack-2", History "clock", Info "info-circle", Settings "adjustments-horizontal",
}

#[derive(Default)]
pub struct Icons {
    cache: HashMap<(Icon, u32), TextureHandle>,
}

impl Icons {
    pub fn paint(&mut self, painter: &Painter, icon: Icon, center: eframe::egui::Pos2, size: f32, color: Color32) {
        let ppp = painter.ctx().pixels_per_point();
        let px = ((size * ppp).round() as u32).max(1);
        let texture = self.cache.entry((icon, px)).or_insert_with(|| {
            painter.ctx().load_texture("icon", raster(icon.svg(), px).unwrap_or_default(), TextureOptions::LINEAR)
        });
        let snap = |v: f32| (v * ppp).round() / ppp;
        let half = size / 2.0;
        let min = pos2(snap(center.x - half), snap(center.y - half));
        let rect = Rect::from_min_size(min, Vec2::splat(px as f32 / ppp));
        painter.image(texture.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), color);
    }
}

fn raster(svg: &str, px: u32) -> Option<ColorImage> {
    // Thinner than Tabler's 2 units, to match the draft.
    let svg = svg.replace("currentColor", "#fff").replace("stroke-width=\"2\"", "stroke-width=\"1.5\"");
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(px, px)?;
    let scale = tiny_skia::Transform::from_scale(px as f32 / tree.size().width(), px as f32 / tree.size().height());
    resvg::render(&tree, scale, &mut pixmap.as_mut());
    Some(ColorImage::from_rgba_premultiplied([px as usize; 2], pixmap.data()))
}
