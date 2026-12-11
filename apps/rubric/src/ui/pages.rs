//! Pages sidebar: page thumbnails and click-to-jump navigation (spec F-404).
//!
//! The sidebar only renders when a document is open and has pages; a project
//! with no PDF still shows numbered placeholders so navigation stays available.

use cpui::{Color, Rect};
use crate::data::render_worker::RenderWorker;
use crate::domain::thumb_layout;
use std::collections::HashMap;
use std::path::Path;

#[derive(Default)]
pub(crate) struct ThumbCache {
    textures: HashMap<String, cpui::Bitmap>,
    failed: std::collections::HashSet<String>,
    pending: std::collections::HashSet<String>,
}

impl ThumbCache {
    pub(crate) fn absorb_result(&mut self, key_str: &str, pixels: &crate::data::render_worker::ThumbPixels, ctx: &cpui::Context) {
        self.pending.remove(key_str);
        if pixels.outcome.is_ok() {
            let image = cpui::ColorImage::from_rgba_unmultiplied([pixels.width as usize, pixels.height as usize], &pixels.rgba);
            let texture = ctx.load_texture(key_str.to_owned(), image, cpui::TextureOptions::LINEAR);
            self.textures.insert(key_str.to_owned(), texture);
        } else {
            self.failed.insert(key_str.to_owned());
        }
    }
}

// Other function definitions for `draw_pages`, etc.
