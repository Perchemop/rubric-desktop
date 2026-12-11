//! Headless rendering of a canvas page to a PNG image (spec F-505).
//!
//! The canvas is drawn inside a headless `cpui` frame; the resulting
//! bitmap is encoded as PNG, so the exported image matches the page content
//! (page background + markup overlays, including text labels and stamps)
//! without any GPU or display. The export is view-independent: it rasterises
//! the page at a fixed [`EXPORT_DPI`], not the user's current pan/zoom editor
//! view.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use cpui::{Bitmap, Color, Point, Rect, Vec2};
use image::ImageFormat;

use crate::data::error::DataError;
use crate::data::pdf;
use crate::domain::geom::Pt;
use crate::domain::Project;
use crate::domain::session::{DrawState, UiState};
use crate::ui::canvas;

/// Dots per inch used by page-image export and print rasterisation.
///
/// 150 DPI keeps a Letter/A4 page at a comfortable few-megapixel surface while
/// staying well inside the engines' `u16` pixmap limits. Exports must not
/// depend on the live editor view, so [`render_page_to_png_bytes`] pins this
/// zoom and zeroes pan/page origin on its `UiState` clone: the page is drawn
/// from the origin, filling the off-screen surface edge-to-edge.
const EXPORT_DPI: f32 = 150.0;

/// Rasterise a page to PNG bytes using cpui's headless rendering.
pub(crate) fn render_page_to_png_bytes(
    project: &mut Project,
    ui_state: &UiState,
    draw_state: &DrawState,
    page_textures: &mut HashMap<String, Bitmap>,
    failed_page_textures: &mut HashSet<String>,
    bg_error: &mut Option<String>,
    last_page_pos: &mut Option<Pt>,
) -> Result<Vec<u8>, DataError> {
    let doc = project
        .active()
        .ok_or_else(|| DataError::NotFound("no document open".into()))?;
    let page_count = doc.page_count();
    if page_count == 0 || ui_state.current_page >= page_count {
        return Err(DataError::NotFound("no page to export".into()));
    }
    let page = doc
        .pages
        .get(ui_state.current_page)
        .cloned()
        .ok_or_else(|| DataError::NotFound("page out of range".into()))?;

    // Page background texture (loaded now that we have a ctx). A failure here
    // is reported instead of silently exporting a blank page (audit M4).
    if let Some(pdf_path) = &project.source_pdf {
        load_page_background(
            pdf_path,
            ui_state.current_page,
            page.width,
            page_textures,
        )?;
    }

    // Export/print must rasterise the page itself, not the editor view: the
    // live `UiState` carries the user's zoom and pan, and the canvas draws the
    // page at `page_origin` with chrome around it, so an export built from the
    // live state would be a pan/zoom-dependent screen-DPI screenshot that can
    // even crop the page. Pin an explicit, view-independent transform instead:
    // the page is drawn at [`EXPORT_DPI`] from the origin, filling the
    // off-screen surface edge-to-edge.
    let zoom = EXPORT_DPI / 72.0;
    let w = (page.width * zoom).round().max(1.0);
    let h = (page.height * zoom).round().max(1.0);
    let width = w as u32;
    let height = h as usize;

    let mut ui_state = ui_state.clone();
    ui_state.zoom = zoom;
    ui_state.pan = Vec2::ZERO;
    ui_state.page_origin = Point::ZERO;
    let mut draw_state = draw_state.clone();

    // Create a cpui bitmap for rendering
    let mut bitmap = Bitmap::new(width, height);

    // Paint the canvas onto the bitmap
    canvas::paint_canvas_export(
        &mut bitmap,
        project,
        &mut ui_state,
        &mut draw_state,
        last_page_pos,
        page_textures,
        failed_page_textures,
        bg_error,
        None, // worker: the export harness keeps the synchronous raster
        &mut std::collections::HashSet::new(), // canvas bg pending (unused here)
        true, // is_export: suppress chrome (grid, rulers, backdrop)
        false, // show_minimap: minimap not used in export
    );

    // Encode PNG
    let mut rgba = image::RgbaImage::new(width, height as u32);
    let pixels = bitmap.pixels();
    for (i, px) in pixels.iter().enumerate() {
        let x = (i % width as usize) as u32;
        let y = (i / width as usize) as u32;
        rgba.put_pixel(x, y, image::Rgba([px.r, px.g, px.b, px.a]));
    }
    let mut buf = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut buf);
    rgba.write_to(&mut cursor, ImageFormat::Png)
        .map_err(|e| DataError::Io(std::io::Error::other(e.to_string())))?;
    Ok(buf)
}

/// Load (and cache) the PDF page-background texture used by an export or print.
///
/// Returns an error when the page background cannot be produced — a missing
/// PDF, an engine failure, or an undecodable PNG — so the caller reports the
/// problem instead of silently emitting a blank white page (audit M4).
fn load_page_background(
    pdf_path: impl AsRef<Path>,
    page_index: usize,
    page_width: f32,
    page_textures: &mut HashMap<String, Bitmap>,
) -> Result<(), DataError> {
    let target_width = ((page_width * 2.0).round() as u32).max(64);
    let cache_path =
        pdf::render_page_to_cache(pdf_path, page_index, target_width).map_err(|e| {
            DataError::Pdf(format!(
                "could not render the PDF page background for export: {e}"
            ))
        })?;

    // Reuse an already-loaded texture for this render; otherwise read, decode
    // and register it.
    let key = cache_path.to_string_lossy().to_string();
    if !page_textures.contains_key(&key) {
        let bytes = std::fs::read(&cache_path).map_err(DataError::Io)?;
        let img = image::load_from_memory(&bytes).map_err(|e| {
            DataError::Pdf(format!(
                "could not decode the rendered page background {}: {e}",
                cache_path.display()
            ))
        })?;
        let rgba = img.to_rgba8();
        let bitmap = Bitmap::from_rgba(rgba.width(), rgba.height(), rgba.into_raw())
            .map_err(|e| DataError::Pdf(format!("invalid bitmap: {e}")))?;
        page_textures.insert(key, bitmap);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_page_background_missing_pdf_fails() {
        let missing = std::env::temp_dir().join(format!(
            "rubric_missing_background_{}_{:?}.pdf",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_file(&missing);

        let mut textures: HashMap<String, Bitmap> = HashMap::new();
        let err = load_page_background(&missing, 0, 612.0, &mut textures)
            .expect_err("a missing PDF must fail the export background");
        assert!(matches!(err, DataError::Pdf(_)), "got {err:?}");
    }
}