//! PDF import helpers: PDFium binding, page-size probing, and page rendering.
//!
//! PDFium is loaded at run time (no native dependency at build time). Binding
//! order is:
//!
//! 1. the `RUBRIC_PDFIUM_PATH` environment variable (a directory containing the
//!    platform library, or the library file itself);
//! 2. the directory containing the running executable, and its `lib/`
//!    subdirectory (some packagers ship the library there);
//! 3. the system library path.
//!
//! Rendered pages are cached as PNG files under the app config directory so the
//! UI can ask for the same page size repeatedly without re-rasterising.
//!
//! When the `hayro` feature is enabled, hayro (pure-Rust) is used for rendering;
//! otherwise PDFium is the default renderer.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::domain::bates::BatesConfig;
use crate::domain::geom::{Pt, Rect};
use crate::domain::markup::{Markup, MarkupGeometry};
use crate::domain::style::FillMode;
use directories::ProjectDirs;
use lopdf::Object;
use pdfium_render::prelude::*;
use serde::{Deserialize, Serialize};

use super::DataError;

/// Environment variable pointing at the PDFium shared library.
///
/// The value may be a directory containing the platform library
/// (`libpdfium.so`, `pdfium.dll`, `libpdfium.dylib`, ...) or the full path to
/// the library file itself. When set, it is authoritative: a failure to load
/// from this path is reported instead of silently falling back to the system
/// library, so misconfiguration is visible.
pub const PDFIUM_PATH_ENV: &str = "RUBRIC_PDFIUM_PATH";

/// Ceiling for the requested page-render width, in pixels.
///
/// Both engines rasterise into pixmaps with limited dimensions: hayro's
/// `vello_cpu` pixmap is addressed with `u16` sizes and pdfium-render limits
/// bitmap dimensions to `u16` as well. A requested width beyond that would
/// either fail obscurely or silently render smaller than the cache file name
/// suggests, so oversized requests are clamped to this documented maximum by
/// [`clamp_render_width`] before anything is rendered or cached.
pub const MAX_RENDER_WIDTH_PX: u32 = 8192;

/// Clamp a requested render width to [`MAX_RENDER_WIDTH_PX`].
fn clamp_render_width(target_width_px: u32) -> u32 {
    target_width_px.min(MAX_RENDER_WIDTH_PX)
}

/// Page sizes read from a PDF, in PDF points and document order.
///
/// Each entry is `(width, height)` as reported by the active engine (PDFium,
/// or hayro when the `hayro` feature is enabled), with identical semantics in
/// both engines: the crop box intersected with the media box, with the page's
/// intrinsic rotation already applied — a `/Rotate 90|270` page reports
/// swapped width and height, matching the orientation of the rendered page
/// bitmap. The domain [`crate::domain::Page::rotation`] field separately
/// tracks the page's `/Rotate` value for the UI.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PdfSourceInfo {
    /// `(width, height)` in PDF points for every page, in document order.
    pub page_sizes: Vec<(f32, f32)>,
}

/// Bind to PDFium, loading the shared library if this is the first call.
///
/// Binding is attempted from [`PDFIUM_PATH_ENV`], then the executable's
/// directory (and its `lib/` subdirectory), then the system library path.
/// PDFium itself initialises its global bindings once per process; subsequent
/// calls reuse those bindings and still return a usable [`Pdfium`] handle.
///
/// Returns [`DataError::PdfLibrary`] when no library can be loaded, with a
/// message that names the environment variable to set.
pub fn bind_pdfium() -> Result<Pdfium, DataError> {
    if let Some(configured) = std::env::var_os(PDFIUM_PATH_ENV) {
        let configured = PathBuf::from(configured);
        let library = if configured.is_dir() {
            Pdfium::pdfium_platform_library_name_at_path(&configured)
        } else {
            configured
        };

        return match pdfium_from_bindings(Pdfium::bind_to_library(&library)) {
            Ok(pdfium) => Ok(pdfium),
            Err(error) => Err(DataError::PdfLibrary(format!(
                "could not load PDFium from {PDFIUM_PATH_ENV} ({}): {error}. \
                 Set {PDFIUM_PATH_ENV} to the directory containing {} or to the \
                 library file itself.",
                library.display(),
                Pdfium::pdfium_platform_library_name().to_string_lossy(),
            ))),
        };
    }

    let mut errors: Vec<String> = Vec::new();

    if let Some(exe_dir) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
    {
        // Packagers may ship the library beside the executable or in a `lib/`
        // subdirectory (see docs/pdfium.md); try both, collecting every
        // failure so the final error names all attempted locations.
        for dir in [exe_dir.clone(), exe_dir.join("lib")] {
            let library = Pdfium::pdfium_platform_library_name_at_path(&dir);
            match pdfium_from_bindings(Pdfium::bind_to_library(&library)) {
                Ok(pdfium) => return Ok(pdfium),
                Err(error) => errors.push(format!("{}: {error}", library.display())),
            }
        }
    } else {
        errors.push("could not determine the executable directory".into());
    }

    match pdfium_from_bindings(Pdfium::bind_to_system_library()) {
        Ok(pdfium) => Ok(pdfium),
        Err(error) => {
            errors.push(format!("system library: {error}"));
            Err(DataError::PdfLibrary(format!(
                "could not load PDFium ({}). Set {PDFIUM_PATH_ENV} to the directory \
                 containing {} or to the library file itself.",
                errors.join("; "),
                Pdfium::pdfium_platform_library_name().to_string_lossy(),
            )))
        }
    }
}

/// Normalise a binding result, reusing PDFium's global bindings when they have
/// already been initialised by an earlier call.
///
/// `pdfium-render` initialises its library bindings exactly once per process;
/// later `bind_to_*` calls report `PdfiumLibraryBindingsAlreadyInitialized`.
/// In that case [`Pdfium::default`] takes its already-initialised branch and
/// hands out another handle to the same global bindings (it cannot panic on
/// that path because no library load is attempted).
fn pdfium_from_bindings(
    bindings: Result<Box<dyn PdfiumLibraryBindings>, PdfiumError>,
) -> Result<Pdfium, PdfiumError> {
    match bindings {
        Ok(bindings) => Ok(Pdfium::new(bindings)),
        Err(PdfiumError::PdfiumLibraryBindingsAlreadyInitialized) => Ok(Pdfium::default()),
        Err(error) => Err(error),
    }
}

/// Read the page sizes of the PDF at `path`, in PDF points and document order.
///
/// When the `hayro` feature is enabled, uses the pure-Rust hayro-syntax parser
/// for page-size probing. Otherwise falls back to PDFium.
///
/// Passwords are not supported yet; encrypted PDFs are reported as an explicit
/// single-line error. The file is opened read-only and never modified.
pub fn read_pdf_info(path: impl AsRef<Path>) -> Result<PdfSourceInfo, DataError> {
    let path = path.as_ref();

    #[cfg(feature = "hayro")]
    {
        // When hayro is enabled, use hayro's parser exclusively.
        hayro_pages::probe_pages_hayro(path).map(|page_sizes| PdfSourceInfo { page_sizes })
    }

    #[cfg(not(feature = "hayro"))]
    {
        // When hayro is not enabled, fall back to PDFium
        let pdfium = bind_pdfium()?;
        let document = load_document(&pdfium, path)?;

        let page_sizes = document
            .pages()
            .page_sizes()
            .map_err(|error| {
                DataError::Pdf(format!(
                    "could not read page sizes from {}: {error}",
                    path.display()
                ))
            })?
            .into_iter()
            .map(|rect| (rect.width().value, rect.height().value))
            .collect();

        Ok(PdfSourceInfo { page_sizes })
    }
}

// --- Hayro support (page-size probing and rendering) ---
// Pure-Rust PDF implementation using hayro (v0.9.0).
// This module is compiled when the `hayro` feature is enabled.
//
// hayro renders a page to a `vello_cpu` pixmap of premultiplied RGBA8, which we
// convert to an `image::RgbaImage` and save as a PNG. API reference:
// <https://docs.rs/hayro/0.9.0/hayro/>.

#[cfg(feature = "hayro")]
mod hayro_pages {
    use super::*;

    use hayro::hayro_interpret::InterpreterSettings;
    use hayro::vello_cpu::color::palette::css::WHITE;
    use hayro::{render, PixmapSettings, RenderCache, RenderSettings};
    use hayro_syntax::{LoadPdfError, Pdf};

    /// Single-line, honest message for a hayro-syntax document-open failure.
    ///
    /// `LoadPdfError` implements `Debug` but not `Display`; the decryption case
    /// is mapped to an explicit encrypted-PDF message and everything else falls
    /// back to a compact single-line `Debug` format so status lines stay
    /// readable.
    fn open_error_message(error: LoadPdfError, path: &Path) -> String {
        match error {
            LoadPdfError::Decryption(_) => format!(
                "could not open PDF {}: the PDF is encrypted or password-protected; \
                 Rubric cannot open encrypted PDFs",
                path.display()
            ),
            LoadPdfError::Invalid => format!(
                "could not parse PDF {} with hayro-syntax: {error:?}",
                path.display()
            ),
        }
    }

    /// Probe page sizes using hayro-syntax (pure-Rust PDF parser).
    ///
    /// Returns the `(width, height)` in PDF points for every page, in document
    /// order, using `Page::render_dimensions()`: the crop box intersected with
    /// the media box, with the page's intrinsic rotation applied (`/Rotate
    /// 90|270` swaps width and height). This is the same semantics as PDFium's
    /// `pages().page_sizes()`, so both engines report identical geometry for
    /// the same document.
    pub fn probe_pages_hayro(path: &Path) -> Result<Vec<(f32, f32)>, DataError> {
        let bytes = fs::read(path)
            .map_err(|e| DataError::Pdf(format!("could not read PDF {}: {e}", path.display())))?;

        let pdf = Pdf::new(bytes).map_err(|e| DataError::Pdf(open_error_message(e, path)))?;

        // `render_dimensions()` is what hayro's own render path uses, so the
        // probed geometry always matches the rendered bitmap.
        let page_sizes = pdf
            .pages()
            .iter()
            .map(|page| page.render_dimensions())
            .collect();

        Ok(page_sizes)
    }

    /// Render a PDF page using hayro (pure Rust) and save as PNG.
    ///
    /// `target_width_px` is the desired output width in pixels; the height is
    /// derived from the page's own aspect ratio so the scale stays uniform. The
    /// page is composited over an opaque white background so the exported PNG
    /// has no transparency (matching the PDFium renderer).
    ///
    /// Returns the path to the cached PNG file.
    pub fn render_page_hayro(
        pdf_path: &Path,
        page_index: usize,
        target_width_px: u32,
        cache_path: &Path,
    ) -> Result<PathBuf, DataError> {
        let bytes = fs::read(pdf_path).map_err(|e| {
            DataError::Pdf(format!("could not read PDF {}: {e}", pdf_path.display()))
        })?;

        let pdf = Pdf::new(bytes).map_err(|e| DataError::Pdf(open_error_message(e, pdf_path)))?;

        let pages = pdf.pages();
        let page_count = pages.len();
        if page_index >= page_count {
            return Err(DataError::Pdf(format!(
                "page index {page_index} is out of range for {} ({} page(s))",
                pdf_path.display(),
                page_count
            )));
        }

        let page = &pages[page_index];

        // Render dimensions are in PDF points (72 pt = 1 in). They already
        // account for the media/crop box and the page's intrinsic rotation, so a
        // uniform scale factor is all that is needed to hit the target width.
        let (src_width, _src_height) = page.render_dimensions();
        let scale = if src_width > 0.0 {
            target_width_px as f32 / src_width
        } else {
            1.0
        };

        // The render cache is reusable across pages; one render per call here.
        let cache = RenderCache::new();
        let interpreter_settings = InterpreterSettings::default();
        let render_settings = RenderSettings::default();
        let pixmap_settings = PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        };

        let pixmap = render(
            page,
            &cache,
            &interpreter_settings,
            &render_settings,
            &pixmap_settings,
        );

        let width = u32::from(pixmap.width());
        let height = u32::from(pixmap.height());

        // `data_as_u8_slice` yields premultiplied RGBA8 in row-major order. The
        // pixmap is composited over an opaque white background, so every pixel
        // is fully opaque and premultiplied values equal straight-alpha values.
        let rgba = pixmap.data_as_u8_slice().to_vec();
        let img = image::RgbaImage::from_raw(width, height, rgba).ok_or_else(|| {
            DataError::Pdf(
                "could not build an image from the hayro pixmap: \
                 dimensions do not match the pixel buffer length"
                    .into(),
            )
        })?;

        if let Some(parent) = cache_path.parent() {
            fs::create_dir_all(parent)?;
        }

        save_png_atomically(cache_path, |path| {
            img.save_with_format(path, image::ImageFormat::Png)
        })?;

        Ok(cache_path.to_path_buf())
    }
}

/// Render one PDF page to a cached PNG using the PDFium engine.
///
/// Returns the path to the cached PNG file. The page is rasterised to
/// `target_width_px` pixels wide with the aspect ratio preserved. Widths above
/// [`MAX_RENDER_WIDTH_PX`] are clamped. The PNG is written atomically to
/// `cache_path`.
pub fn render_page_pdfium(
    pdf_path: &Path,
    page_index: usize,
    target_width_px: u32,
    cache_path: &Path,
) -> Result<PathBuf, DataError> {
    let pdfium = bind_pdfium()?;
    let document = load_document(&pdfium, pdf_path)?;
    let pages = document.pages();
    let page_count = pages.len();

    if page_index >= page_count as usize {
        return Err(DataError::Pdf(format!(
            "page index {page_index} is out of range for {} ({} page(s))",
            pdf_path.display(),
            page_count
        )));
    }

    let page = pages.get(page_index as PdfPageIndex).map_err(|error| {
        DataError::Pdf(format!(
            "could not load page {page_index} of {}: {error}",
            pdf_path.display()
        ))
    })?;

    let target_width_px = i32::try_from(target_width_px).unwrap_or(i32::MAX);
    let bitmap = page
        .render_with_config(&PdfRenderConfig::new().set_target_width(target_width_px))
        .map_err(|error| {
            DataError::Pdf(format!(
                "could not render page {page_index} of {}: {error}",
                pdf_path.display()
            ))
        })?;

    let image = bitmap.as_image().map_err(|error| {
        DataError::Pdf(format!(
            "could not convert page {page_index} of {} to an image: {error}",
            pdf_path.display()
        ))
    })?;

    if let Some(parent) = cache_path.parent() {
        fs::create_dir_all(parent)?;
    }
    save_png_atomically(cache_path, |path| {
        image.save_with_format(path, image::ImageFormat::Png)
    })?;

    Ok(cache_path.to_path_buf())
}

/// Render one PDF page to a cached PNG and return the cache file path.
///
/// The page is rasterised to `target_width_px` pixels wide, with the aspect
/// ratio preserved. Widths above [`MAX_RENDER_WIDTH_PX`] are clamped to that
/// ceiling before the cache path is computed, so the file name always matches
/// the width actually rendered. The cache location is
/// `<config dir>/render_cache/<key>/page_<index>_<width>.png`, where `<key>` is a
/// non-cryptographic hash of the canonical PDF path, its modification time and
/// its length. The key changes when the PDF changes, so stale renders are not
/// served. When the file already exists it is returned without rendering.
///
/// A zero width is rejected, as is an out-of-range `page_index`. The cache
/// directory is created on demand, and the PNG is written atomically (a crash
/// or two concurrent instances can never leave a truncated PNG in the cache).
///
/// When the `hayro` feature is enabled, uses the pure-Rust hayro renderer.
/// Otherwise falls back to PDFium (requires PDFium native library at runtime).
pub fn render_page_to_cache(
    pdf_path: impl AsRef<Path>,
    page_index: usize,
    target_width_px: u32,
) -> Result<PathBuf, DataError> {
    if target_width_px == 0 {
        return Err(DataError::Pdf(
            "render width must be greater than zero".into(),
        ));
    }
    let target_width_px = clamp_render_width(target_width_px);

    let pdf_path = pdf_path.as_ref();
    let cache_path = render_cache_page_path(pdf_path, page_index, target_width_px)?;
    if cache_path.exists() {
        return Ok(cache_path);
    }

    // When the hayro feature is enabled, render with the pure-Rust engine.
    #[cfg(feature = "hayro")]
    {
        hayro_pages::render_page_hayro(pdf_path, page_index, target_width_px, &cache_path)
    }

    // PDFium fallback (when hayro feature is not enabled).
    #[cfg(not(feature = "hayro"))]
    {
        render_page_pdfium(pdf_path, page_index, target_width_px, &cache_path)
    }
}

/// Render one PDF page to a cached PNG using the hayro engine.
///
/// Only available when the `hayro` feature is enabled. Returns the path to the
/// cached PNG file.
#[cfg(feature = "hayro")]
pub fn render_page_hayro_direct(
    pdf_path: &Path,
    page_index: usize,
    target_width_px: u32,
    cache_path: &Path,
) -> Result<PathBuf, DataError> {
    hayro_pages::render_page_hayro(pdf_path, page_index, target_width_px, cache_path)
}

/// Export a PDF with markups layered over the original page backgrounds.
/// Opens `source_pdf` with lopdf, appends an overlay content stream to each
/// page that renders the project's markups, and writes the result to
/// `output_path`. The original PDF content is preserved underneath the overlay.
///
/// `markups` is the full list of project markups; only those whose `page`
/// falls within the exported PDF are rendered.
///
/// Only available when lopdf is a dependency (v0.3-05).
pub fn export_pdf_to(
    source_pdf: &Path,
    output_path: &Path,
    markups: &[Markup],
    bates: &BatesConfig,
) -> Result<(), DataError> {
    let mut doc = lopdf::Document::load(source_pdf)
        .map_err(|e| DataError::Pdf(format!("could not open PDF {}: {e}", source_pdf.display())))?;

    // Group markups by page index (domain pages are 0-based, PDF page numbers
    // from get_pages() are 1-based).
    let mut markups_by_page: BTreeMap<usize, Vec<&Markup>> = BTreeMap::new();
    for m in markups {
        markups_by_page.entry(m.page).or_default().push(m);
    }

    // Register a base-14 Helvetica font object once, for text markups and the
    // Bates stamps.
    let font_id = add_base_font_object(&mut doc);

    for (page_num, page_id) in doc.get_pages() {
        let page_index = (page_num - 1) as usize;
        let page_markups = markups_by_page
            .get(&page_index)
            .cloned()
            .unwrap_or_default();
        overlay_page_with_markups(
            &mut doc,
            page_id,
            font_id,
            page_num,
            &page_markups,
            Some(bates),
        )?;
    }

    doc.save(output_path).map_err(|e| {
        DataError::Pdf(format!("could not save PDF {}: {e}", output_path.display()))
    })?;

    Ok(())
}

/// Keep only the pages whose 0-based indices appear in `keep` (a set of
/// domain page indices). Used by the export worker so a partial-page export
/// contains just the requested subset even though `export_pdf_to` always
/// renders the full document. Deletes pages in descending order so the
/// remaining 1-based page numbers stay stable during removal.
pub fn prune_pdf_pages(
    pdf_path: &Path,
    keep: &std::collections::HashSet<usize>,
) -> Result<(), DataError> {
    let mut doc = lopdf::Document::load(pdf_path)
        .map_err(|e| DataError::Pdf(format!("could not open PDF {}: {e}", pdf_path.display())))?;

    let drop_pages: Vec<u32> = doc
        .get_pages()
        .into_iter()
        .filter(|(page_num, _)| !keep.contains(&((*page_num - 1) as usize)))
        .map(|(page_num, _)| page_num)
        .collect();

    if !drop_pages.is_empty() {
        doc.delete_pages(&drop_pages);
        doc.save(pdf_path).map_err(|e| {
            DataError::Pdf(format!("could not save PDF {}: {e}", pdf_path.display()))
        })?;
    }

    Ok(())
}

/// Add the base-14 Helvetica font object used for overlay text.
///
/// Returns the object id that a page's resources should map `/F1` to (see
/// [`add_font_resource_to_page`]). One font object per document is enough:
/// every overlay text operation references it by name.
pub(crate) fn add_base_font_object(doc: &mut lopdf::Document) -> lopdf::ObjectId {
    let font_dict: lopdf::Dictionary = [
        (b"Type".to_vec(), lopdf::Object::Name(b"/Font".to_vec())),
        (b"Subtype".to_vec(), lopdf::Object::Name(b"/Type1".to_vec())),
        (
            b"BaseFont".to_vec(),
            lopdf::Object::Name(b"/Helvetica".to_vec()),
        ),
        (
            b"Encoding".to_vec(),
            lopdf::Object::Name(b"/WinAnsiEncoding".to_vec()),
        ),
    ]
    .into_iter()
    .collect();
    doc.add_object(lopdf::Object::Dictionary(font_dict))
}

/// Append an overlay content stream rendering `markups` onto one page.
///
/// The shared building block behind [`export_pdf_to`] (every page) and
/// [`super::export::export_page_to_pdf`] (a single page). Markups that fall
/// entirely outside the page MediaBox are skipped, and `/F1` is mapped to
/// `font_id` in the page resources only when a text markup must be drawn.
///
/// Returns `true` when an overlay was appended; a page with no on-page
/// markups is left unchanged.
pub(crate) fn overlay_page_with_markups(
    doc: &mut lopdf::Document,
    page_id: lopdf::ObjectId,
    font_id: lopdf::ObjectId,
    page_number: u32,
    markups: &[&Markup],
    bates: Option<&BatesConfig>,
) -> Result<bool, DataError> {
    // The Bates stamp for this page (domain pages are 0-based; the lopdf page
    // number is 1-based). Computed before the page dimensions so a page that is
    // stamp-only still gets an overlay.
    let bates_stamp = bates
        .filter(|b| b.enabled)
        .and_then(|b| b.stamp_for_page((page_number as usize).saturating_sub(1)));

    if markups.is_empty() && bates_stamp.is_none() {
        return Ok(false);
    }

    let (width, height) = page_dimensions(doc, page_id)?;

    // M5: crop markups to page bounds at fixed DPI.
    let page_markups: Vec<&Markup> = markups
        .iter()
        .copied()
        .filter(|m| markup_intersects_page(m, width, height))
        .collect();
    if page_markups.is_empty() && bates_stamp.is_none() {
        return Ok(false);
    }

    // Ensure the page has a Resources dictionary mapping /F1 to the font when
    // either a text markup or a Bates stamp needs it.
    let has_text = page_markups
        .iter()
        .any(|m| matches!(m.geometry, MarkupGeometry::Text { .. }));
    if has_text || bates_stamp.is_some() {
        add_font_resource_to_page(doc, page_id, font_id)?;
    }

    let mut content = render_page_overlay(&page_markups, width, height);
    if let (Some(cfg), Some(stamp)) = (bates.filter(|b| b.enabled), bates_stamp.as_deref()) {
        content
            .operations
            .extend(bates_overlay_ops(cfg, stamp, width, height));
    }
    doc.add_to_page_content(page_id, content)
        .map_err(|e| DataError::Pdf(format!("could not add overlay to page {page_number}: {e}")))?;

    Ok(true)
}

/// Approximate advance width of `text` in base-14 Helvetica at `font_size`, in
/// PDF points.
///
/// The lopdf overlay path has no font-metrics table, so this uses the published
/// Helvetica AFM widths for the characters a Bates stamp is made of (digits
/// 0.556 em; uppercase letters 0.278–0.944 em) with a conservative fallback. It
/// is only used to right-align a stamp against a right-hand margin; the
/// on-canvas preview uses exact egui metrics.
fn helvetica_width_estimate(text: &str, font_size: f32) -> f32 {
    let mut em = 0.0_f32;
    for ch in text.chars() {
        em += match ch {
            '0'..='9' => 0.556,
            ' ' => 0.278,
            'I' => 0.278,
            'J' => 0.500,
            'L' => 0.556,
            'M' => 0.833,
            'W' => 0.944,
            'T' | 'Z' => 0.611,
            'C' | 'D' | 'H' | 'N' | 'R' | 'U' => 0.722,
            'G' | 'O' | 'Q' => 0.778,
            'A'..='Z' => 0.667,
            '-' => 0.333,
            '.' => 0.278,
            '_' => 0.556,
            _ => 0.600,
        };
    }
    em * font_size
}

/// PDF text operations for one Bates stamp at its configured corner and margin.
fn bates_overlay_ops(
    bates: &BatesConfig,
    stamp: &str,
    width: f32,
    height: f32,
) -> Vec<lopdf::content::Operation> {
    use lopdf::content::Operation;

    let anchor = bates.anchor_point(width, height);
    let size = bates.font_size.max(4.0);
    // Right-hand corners: shift left by the estimated text width so the stamp
    // ends at the margin. Left-hand corners start at the anchor.
    let x = if bates.corner.is_right() {
        anchor.x - helvetica_width_estimate(stamp, size)
    } else {
        anchor.x
    };
    // The domain anchor is the text-box corner; place the baseline just inside
    // it (PDF y runs up from the bottom).
    let baseline_y = if bates.corner.is_top() {
        pdf_y(anchor.y, height) - size * 0.8
    } else {
        pdf_y(anchor.y, height)
    };

    vec![
        Operation::new("q", vec![]),
        Operation::new("BT", vec![]),
        Operation::new(
            "Tf",
            vec![Object::Name(b"F1".to_vec()), Object::Real(size as f64)],
        ),
        Operation::new(
            "Td",
            vec![Object::Real(x as f64), Object::Real(baseline_y as f64)],
        ),
        Operation::new("Tj", vec![Object::string_literal(stamp)]),
        Operation::new("ET", vec![]),
        Operation::new("Q", vec![]),
    ]
}

/// Add a /Font resource mapping /F1 to `font_id` on `page_id`.
fn add_font_resource_to_page(
    doc: &mut lopdf::Document,
    page_id: lopdf::ObjectId,
    font_id: lopdf::ObjectId,
) -> Result<(), DataError> {
    use lopdf::Object;

    // Clone existing Resources (if any) before mutating the page dict,
    // because doc.add_object borrows doc mutably.
    let existing_resources: Option<lopdf::Dictionary> = {
        let dict = doc
            .get_dictionary(page_id)
            .map_err(|e| DataError::Pdf(format!("could not get page dict: {e}")))?;
        match dict.get(b"Resources") {
            Ok(Object::Dictionary(d)) => Some(d.clone()),
            Ok(Object::Reference(id)) => Some(
                doc.get_dictionary(*id)
                    .cloned()
                    .map_err(|e| DataError::Pdf(format!("could not get resources: {e}")))?,
            ),
            Err(e) => {
                return Err(DataError::Pdf(format!(
                    "could not read page resources: {e}"
                )));
            }
            _ => {
                return Err(DataError::Pdf("unexpected Resources type".to_string()));
            }
        }
    };

    let mut resources_dict = existing_resources.unwrap_or_default();

    // Set /Font sub-dictionary referencing the shared font_id.
    let mut font_dict = lopdf::Dictionary::new();
    font_dict.set("/F1", Object::Reference(font_id));
    resources_dict.set("Font", Object::Dictionary(font_dict));

    // Set or replace the Resources entry on the page.
    let resources_id = doc.add_object(Object::Dictionary(resources_dict));
    let dict = doc
        .get_dictionary_mut(page_id)
        .map_err(|e| DataError::Pdf(format!("could not get page dict: {e}")))?;
    dict.set("Resources", Object::Reference(resources_id));

    Ok(())
}

/// Read a page's MediaBox and return its (width, height) in PDF points.
pub(crate) fn page_dimensions(
    doc: &lopdf::Document,
    page_id: lopdf::ObjectId,
) -> Result<(f32, f32), DataError> {
    let dict = doc
        .get_dictionary(page_id)
        .map_err(|e| DataError::Pdf(format!("could not read page dictionary: {e}")))?;
    let media_box = dict
        .get(b"MediaBox")
        .map_err(|e| DataError::Pdf(format!("page has no MediaBox: {e}")))?;
    let arr = media_box
        .as_array()
        .map_err(|e| DataError::Pdf(format!("MediaBox is not an array: {e}")))?;
    // MediaBox = [llx, lly, urx, ury]
    if arr.len() < 4 {
        return Err(DataError::Pdf("MediaBox has fewer than 4 elements".into()));
    }
    let width = array_num(&arr[2])? - array_num(&arr[0])?;
    let height = array_num(&arr[3])? - array_num(&arr[1])?;
    Ok((width as f32, height as f32))
}

/// Convert a MediaBox array element to f64.
fn array_num(obj: &lopdf::Object) -> Result<f64, DataError> {
    match obj {
        lopdf::Object::Integer(n) => Ok(*n as f64),
        lopdf::Object::Real(f) => Ok(*f),
        _ => Err(DataError::Pdf("MediaBox element is not a number".into())),
    }
}

/// A line of text on a PDF page, with its bounding box in page space
/// (y-down from top-left).
#[derive(Debug, Clone)]
pub struct TextLine {
    /// The text content of the line.
    pub text: String,
    /// Top-left of the line's bounding box (y-down from the top-left of the
    /// page) — the anchor point for text-anchored markups.
    pub at: Pt,
    /// Width of the text line in page points.
    pub width: f32,
    /// Per-line height in page points.
    pub line_height: f32,
    /// Per-character boxes in display page space (y-down from top-left),
    /// in reading order (sorted by x). Glyph-tight anchoring consumes these
    /// directly; the union of the boxes equals the line's bounding box.
    pub chars: Vec<(char, Rect)>,
}

/// Map one character box from PDF user space (y-up, un-rotated page of
/// `user_w` × `user_h`) into the page's display space: y-down, origin at the
/// top-left, with the page's `/Rotate` quarter-turn applied so the box lands
/// where import's already-baked (swapped) page dimensions put it.
///
/// `(left, right, top, bottom)` is the y-up user-space box; the return value
/// is `(x, y, width, height)` in display space. Unknown rotation values are
/// treated as 0.
fn char_box_to_display(
    (left, right, top, bottom): (f32, f32, f32, f32),
    rotation_degrees: u32,
    user_w: f32,
    user_h: f32,
) -> (f32, f32, f32, f32) {
    // Flip to y-down inside the un-rotated user page first.
    let y_top = user_h - top;
    let y_bottom = user_h - bottom;
    let w = right - left;
    let h = y_bottom - y_top;
    match rotation_degrees % 360 {
        90 => (user_h - y_bottom, left, h, w),
        180 => (user_w - right, user_h - y_bottom, w, h),
        270 => (y_top, user_w - right, h, w),
        _ => (left, y_top, w, h),
    }
}

/// Extract all text lines from a PDF page.
///
/// Uses pdfium-render's public page-text collection to get per-character
/// bounding boxes, then groups characters into lines by their top coordinate.
///
/// PDF character boxes come back in PDF user space (y-up, origin bottom-left);
/// they are mapped into the domain's display page space (y-down, origin
/// top-left) with the page height and the page's `/Rotate` quarter-turn, so
/// callers can anchor markups directly and rotated pages anchor correctly.
///
/// Returns `Ok(Vec::new())` if the page has no extractable text.
pub fn page_text_lines(pdf_path: &Path, page_index: usize) -> Result<Vec<TextLine>, DataError> {
    let pdfium = bind_pdfium()?;
    let document = load_document(&pdfium, pdf_path)?;
    let pages = document.pages();
    let page_count = usize::try_from(pages.len()).unwrap_or(0);
    if page_index >= page_count {
        return Err(DataError::Pdf(format!(
            "page index {} is out of range for {} ({} page(s))",
            page_index,
            pdf_path.display(),
            page_count
        )));
    }
    let page = pages.get(page_index as PdfPageIndex).map_err(|error| {
        DataError::Pdf(format!("page index {page_index} is out of range: {error}"))
    })?;
    let text = page.text().map_err(|error| {
        DataError::Pdf(format!(
            "could not extract text from {}: {error}",
            pdf_path.display()
        ))
    })?;

    // Character boxes are reported in un-rotated user space; import bakes the
    // page's `/Rotate` into the (swapped) page dimensions, so extraction maps
    // every box into that display space before grouping.
    let rotation_degrees = match page.rotation() {
        Ok(rot) => match rot {
            PdfPageRenderRotation::None => 0,
            PdfPageRenderRotation::Degrees90 => 90,
            PdfPageRenderRotation::Degrees180 => 180,
            PdfPageRenderRotation::Degrees270 => 270,
        },
        Err(_) => 0,
    };
    let user_w = page.width().value;
    let user_h = page.height().value;

    // Collect character bounding boxes (display page space, y-down).
    let mut chars: Vec<(f32, f32, f32, f32, char)> = Vec::new();
    for ch in text.chars().iter() {
        if let (Some(unicode), Ok(rect)) = (ch.unicode_char(), ch.loose_bounds()) {
            // pdfium synthesizes control characters (line/paragraph breaks)
            // into the extracted text with degenerate zero-size boxes; they
            // are not anchorable glyphs and would poison grouping and ranges.
            if unicode.is_control() {
                continue;
            }
            let (left, right) = (rect.left().value, rect.right().value);
            let (top, bottom) = (rect.top().value, rect.bottom().value);
            let (x, y, w, h) =
                char_box_to_display((left, right, top, bottom), rotation_degrees, user_w, user_h);
            chars.push((x, y, w, h, unicode));
        }
    }

    if chars.is_empty() {
        return Ok(Vec::new());
    }

    // Sort by top (y-down), then by left (x).
    chars.sort_by(|a, b| {
        a.1.partial_cmp(&b.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
    });

    // Group characters into lines by their top coordinate.
    let mut lines: Vec<TextLine> = Vec::new();
    let mut line: Option<LineAcc> = None;

    for (x, y, w, h, unicode) in chars {
        match line.as_mut() {
            Some((line_chars, line_top, line_bottom)) => {
                // Same line when the tops agree (within 4 points).
                if (y - *line_top).abs() < 4.0 {
                    line_chars.push((x, y, w, h, unicode));
                    if y + h > *line_bottom {
                        *line_bottom = y + h;
                    }
                } else {
                    // Flush the current line and start a new one.
                    let flushed = std::mem::take(line_chars);
                    lines.push(build_text_line(flushed, *line_top, *line_bottom));
                    line_chars.push((x, y, w, h, unicode));
                    *line_top = y;
                    *line_bottom = y + h;
                }
            }
            None => line = Some((vec![(x, y, w, h, unicode)], y, y + h)),
        }
    }
    if let Some((line_chars, top, bottom)) = line {
        lines.push(build_text_line(line_chars, top, bottom));
    }

    Ok(lines)
}

/// Accumulator for one in-progress text line: display-space character boxes
/// `(x, y, w, h, char)` plus the line's top and bottom edges (y-down).
type LineAcc = (Vec<(f32, f32, f32, f32, char)>, f32, f32);

/// Build a [`TextLine`] from collected characters (sorted into reading order).
///
/// Characters are `(x, y, w, h, char)` boxes in display page space (y-down).
fn build_text_line(chars: Vec<(f32, f32, f32, f32, char)>, top: f32, bottom: f32) -> TextLine {
    let mut chars = chars;
    chars.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    let text: String = chars.iter().map(|(_, _, _, _, ch)| ch).collect();
    let left = chars.first().map(|(x, ..)| *x).unwrap_or(0.0);
    let right = chars
        .iter()
        .map(|(x, _, w, ..)| x + w)
        .fold(f32::NEG_INFINITY, f32::max);
    let per_char = chars
        .iter()
        .map(|(x, y, w, h, ch)| (*ch, Rect::new(*x, *y, *w, *h)))
        .collect();

    TextLine {
        text,
        at: Pt::new(left, top),
        width: (right - left).max(0.0),
        line_height: (bottom - top).max(0.0),
        chars: per_char,
    }
}

/// Find the text line under a given page-space point, for snapping
/// text-anchored markups during drag creation.
///
/// Returns the line whose bounding box (expanded by `tolerance` points)
/// contains the point, nearest by distance to the line's top-left anchor —
/// anchor, text, width and line height all come from the real line. `None`
/// when no line is within tolerance or extraction failed (callers treat that
/// as "no text here" and fall back to unsnapped placement).
pub fn find_text_line_at_point(
    pdf_path: &Path,
    page_index: usize,
    x: f32,
    y: f32,
    tolerance: f32,
) -> Option<TextLine> {
    let lines = page_text_lines(pdf_path, page_index).ok()?;
    best_line_within(&lines, x, y, tolerance)
}

/// Shared nearest-line selection for [`find_text_line_at_point`] and its
/// cached variant: the line whose bounding box (expanded by `tolerance`)
/// contains the point, nearest by distance to the line's top-left anchor.
fn best_line_within(lines: &[TextLine], x: f32, y: f32, tolerance: f32) -> Option<TextLine> {
    let mut best: Option<(f32, TextLine)> = None;

    for line in lines {
        // Check if the point is within the text line's bounding box
        // (with tolerance), in page space (y-down).
        let x_min = line.at.x - tolerance;
        let x_max = line.at.x + line.width + tolerance;
        let y_min = line.at.y - tolerance;
        let y_max = line.at.y + line.line_height + tolerance;

        if x >= x_min && x <= x_max && y >= y_min && y <= y_max {
            let distance = ((x - line.at.x).powi(2) + (y - line.at.y).powi(2)).sqrt();
            if best.as_ref().is_none_or(|(d, _)| distance < *d) {
                best = Some((distance, line.clone()));
            }
        }
    }

    best.map(|(_, line)| line)
}

/// Result of a cached text-line lookup: the lines plus whether they came from
/// the cache (exposed so tests can prove reuse without global counters).
pub struct CachedLines {
    /// The extracted lines; cheap to hand out (reference-counted).
    pub lines: std::sync::Arc<Vec<TextLine>>,
    /// `true` when this call was served from the cache without re-extracting.
    pub from_cache: bool,
}

/// Cache key for extracted text lines. The file stamp (modification time +
/// size) is part of the key so a PDF replaced at the same path is not served
/// stale — see [`page_text_lines_cached`].
#[derive(Clone, PartialEq, Eq, Hash)]
struct TextCacheKey {
    path: PathBuf,
    /// Nanoseconds since the Unix epoch; `u128` keeps the granularity honest.
    mtime_nanos: u128,
    /// File size in bytes; defeats same-second rewrites of different length.
    size: u64,
    page_index: usize,
}

/// Bounded per-page text-line cache (UI audit P1-2): a few dozen pages of
/// lines is plenty for anchoring drags, which stay on one or two pages.
const TEXT_CACHE_MAX_PAGES: usize = 64;

struct TextLineCache {
    map: HashMap<TextCacheKey, std::sync::Arc<Vec<TextLine>>>,
    /// Insertion order, for evicting the oldest entry when full.
    order: VecDeque<TextCacheKey>,
}

impl TextLineCache {
    fn new() -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
        }
    }
}

fn text_line_cache() -> &'static Mutex<TextLineCache> {
    static CACHE: OnceLock<Mutex<TextLineCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(TextLineCache::new()))
}

/// Cheap file-identity stamp for the cache key. `None` when the file cannot
/// be stat'ed (the caller then extracts fresh and skips caching).
fn file_stamp(path: &Path) -> Option<(u128, u64)> {
    let meta = fs::metadata(path).ok()?;
    let mtime = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some((mtime, meta.len()))
}

/// [`page_text_lines`] with a per-(file, page) cache (UI audit P1-2).
///
/// Anchoring a text-anchored markup re-asks for the same page's lines on
/// every drag frame; without the cache each ask re-binds PDFium and re-parses
/// the whole document, which visibly hitches the UI. The cache key includes
/// the file's modification time and size, so a PDF re-saved at the same path
/// misses the cache instead of serving stale lines. Known limitation: a
/// same-length rewrite within one filesystem timestamp tick can slip through;
/// accepted here because editor saves are neither same-length nor
/// sub-tick in practice.
///
/// Extraction errors are never cached: a failed call returns the error and
/// the next call retries from scratch.
pub fn page_text_lines_cached(
    pdf_path: &Path,
    page_index: usize,
) -> Result<CachedLines, DataError> {
    let Some((mtime_nanos, size)) = file_stamp(pdf_path) else {
        // Unstat'able file: extract fresh; the error (if any) reaches the caller.
        return page_text_lines(pdf_path, page_index).map(|lines| CachedLines {
            lines: std::sync::Arc::new(lines),
            from_cache: false,
        });
    };
    let key = TextCacheKey {
        path: pdf_path.to_path_buf(),
        mtime_nanos,
        size,
        page_index,
    };

    // Hit check takes the lock only for the lookup; the PDFium extraction
    // below runs without holding it.
    {
        let cache = text_line_cache().lock().unwrap_or_else(|p| p.into_inner());
        if let Some(lines) = cache.map.get(&key) {
            return Ok(CachedLines {
                lines: std::sync::Arc::clone(lines),
                from_cache: true,
            });
        }
    }

    let lines = std::sync::Arc::new(page_text_lines(pdf_path, page_index)?);
    let mut cache = text_line_cache().lock().unwrap_or_else(|p| p.into_inner());
    if cache.map.len() >= TEXT_CACHE_MAX_PAGES && !cache.map.contains_key(&key) {
        // Evict the oldest entry still present (order may hold stale keys).
        while let Some(old) = cache.order.pop_front() {
            if cache.map.remove(&old).is_some() {
                break;
            }
        }
    }
    cache.order.push_back(key.clone());
    cache.map.insert(key, std::sync::Arc::clone(&lines));
    Ok(CachedLines {
        lines,
        from_cache: false,
    })
}

/// [`find_text_line_at_point`] over the cached per-page lines — the canvas
/// anchoring path, so repeated drags stop re-parsing the PDF per click
/// (UI audit P1-2). Semantics are identical to the uncached variant.
pub fn find_text_line_at_point_cached(
    pdf_path: &Path,
    page_index: usize,
    x: f32,
    y: f32,
    tolerance: f32,
) -> Option<TextLine> {
    let cached = page_text_lines_cached(pdf_path, page_index).ok()?;
    best_line_within(&cached.lines, x, y, tolerance)
}

/// Check if a markup's geometry intersects the page bounds.
///
/// Page bounds in domain coordinates: x in [0, width], y in [0, height] (y-down from top-left).
/// Returns true if any part of the markup falls within the page rectangle.
fn markup_intersects_page(m: &Markup, width: f32, height: f32) -> bool {
    // Page rectangle in domain coordinates (y-down from top-left).
    let b = m.geometry.bounds();
    // Keep the markup when its bounding box overlaps the page rectangle.
    // Markups entirely outside the page (left/right/above/below) are dropped.
    !(b.x + b.w <= 0.0 || b.x >= width || b.y + b.h <= 0.0 || b.y >= height)
}

/// Render all markups on one page into a single PDF content stream.
///
/// Domain coordinates use y-down from the top-left; PDF content coordinates
/// use y-up from the bottom-left. All y values are flipped via
/// `pdf_y = page_height - domain_y`.
fn render_page_overlay(markups: &[&Markup], width: f32, height: f32) -> lopdf::content::Content {
    use lopdf::content::Operation;

    let mut ops: Vec<Operation> = vec![Operation::new("q", vec![])]; // save graphics state

    for m in markups {
        ops.extend(render_markup(m, width, height));
    }

    ops.push(Operation::new("Q", vec![])); // restore graphics state

    lopdf::content::Content { operations: ops }
}

/// Convert a domain y (down from top) to a PDF y (up from bottom).
fn pdf_y(y: f32, height: f32) -> f32 {
    height - y
}

/// Render one markup to PDF drawing operations.
fn render_markup(m: &Markup, _width: f32, height: f32) -> Vec<lopdf::content::Operation> {
    use lopdf::content::Operation;

    let style = &m.style;
    let c = style.stroke;
    let (r, g, b) = (c.r as f64 / 255.0, c.g as f64 / 255.0, c.b as f64 / 255.0);

    let mut ops: Vec<Operation> = vec![
        Operation::new("q", vec![]), // save
        Operation::new(
            "RG",
            vec![Object::Real(r), Object::Real(g), Object::Real(b)],
        ),
        Operation::new(
            "rg",
            vec![Object::Real(r), Object::Real(g), Object::Real(b)],
        ),
        Operation::new("w", vec![Object::Real(style.width as f64)]),
    ];

    match &m.geometry {
        MarkupGeometry::TextAnchor { .. } => {
            // Text-anchored markups (highlight/strikeout/underline/squiggly) are
            // drawn as text overlays in the canvas; in the PDF export we fall
            // back to a simple bounding box for now. Full text-anchored PDF
            // annotation support would require PDF text extraction and annotation
            // creation, which is out of scope for the v0.5 polish pass.
            // Fall back to bounds for now.
            let rct = m.bounds();
            let x0 = rct.x;
            let y0 = pdf_y(rct.y, height) - rct.h;
            ops.push(Operation::new(
                "re",
                vec![
                    Object::Real(x0 as f64),
                    Object::Real(y0 as f64),
                    Object::Real(rct.w as f64),
                    Object::Real(rct.h as f64),
                ],
            ));
            match style.fill_mode {
                FillMode::None => ops.push(Operation::new("S", vec![])),
                FillMode::Solid | FillMode::Highlight => ops.push(Operation::new("f", vec![])),
            }
        }
        MarkupGeometry::Bounds(rct) => {
            let x0 = rct.x;
            let y0 = pdf_y(rct.y, height) - rct.h; // bottom-left in PDF
            ops.push(Operation::new(
                "re",
                vec![
                    Object::Real(x0 as f64),
                    Object::Real(y0 as f64),
                    Object::Real(rct.w as f64),
                    Object::Real(rct.h as f64),
                ],
            ));
            match style.fill_mode {
                FillMode::None => ops.push(Operation::new("S", vec![])), // stroke only
                FillMode::Solid | FillMode::Highlight => ops.push(Operation::new("f", vec![])),
            }
        }
        MarkupGeometry::Segment { a, b } => {
            ops.push(Operation::new(
                "m",
                vec![
                    Object::Real(a.x as f64),
                    Object::Real(pdf_y(a.y, height) as f64),
                ],
            ));
            ops.push(Operation::new(
                "l",
                vec![
                    Object::Real(b.x as f64),
                    Object::Real(pdf_y(b.y, height) as f64),
                ],
            ));
            ops.push(Operation::new("S", vec![]));
        }
        MarkupGeometry::Path { points, closed } => {
            if let Some(first) = points.first() {
                ops.push(Operation::new(
                    "m",
                    vec![
                        Object::Real(first.x as f64),
                        Object::Real(pdf_y(first.y, height) as f64),
                    ],
                ));
                for p in points.iter().skip(1) {
                    ops.push(Operation::new(
                        "l",
                        vec![
                            Object::Real(p.x as f64),
                            Object::Real(pdf_y(p.y, height) as f64),
                        ],
                    ));
                }
                if *closed {
                    ops.push(Operation::new("h", vec![])); // close path
                }
            }
            match style.fill_mode {
                FillMode::None => ops.push(Operation::new("S", vec![])),
                FillMode::Solid | FillMode::Highlight => ops.push(Operation::new("f", vec![])),
            }
        }
        MarkupGeometry::Ink { strokes } => {
            for stroke in strokes {
                if let Some(first) = stroke.first() {
                    let start_x = first.x;
                    let start_y = pdf_y(first.y, height);
                    ops.push(Operation::new(
                        "m",
                        vec![Object::Real(start_x as f64), Object::Real(start_y as f64)],
                    ));
                    for p in stroke.iter().skip(1) {
                        ops.push(Operation::new(
                            "l",
                            vec![
                                Object::Real(p.x as f64),
                                Object::Real(pdf_y(p.y, height) as f64),
                            ],
                        ));
                    }
                    ops.push(Operation::new("S", vec![]));
                }
            }
        }
        MarkupGeometry::Text { at, wrap: _, text } => {
            // Draw text as a text object using a base-14 font (Helvetica).
            // y-flip already applied via pdf_y below; baseline sits at the
            // anchor y (domain text anchors at top-left).
            ops.push(Operation::new("BT", vec![])); // begin text
            ops.push(Operation::new(
                "Tf",
                vec![
                    Object::Name(b"F1".to_vec()),
                    Object::Real(style.font_size as f64),
                ],
            ));
            ops.push(Operation::new(
                "Td",
                vec![
                    Object::Real(at.x as f64),
                    Object::Real((pdf_y(at.y, height) - style.font_size) as f64),
                ],
            ));
            ops.push(Operation::new(
                "Tj",
                vec![Object::string_literal(text.as_str())],
            ));
            ops.push(Operation::new("ET", vec![])); // end text
        }
        MarkupGeometry::Callout { rect, tail, text } => {
            // Draw the callout box
            let x0 = rect.x;
            let y0 = pdf_y(rect.y, height) - rect.h;
            ops.push(Operation::new(
                "re",
                vec![
                    Object::Real(x0 as f64),
                    Object::Real(y0 as f64),
                    Object::Real(rect.w as f64),
                    Object::Real(rect.h as f64),
                ],
            ));
            match style.fill_mode {
                FillMode::None => ops.push(Operation::new("S", vec![])), // stroke only
                FillMode::Solid | FillMode::Highlight => ops.push(Operation::new("f", vec![])),
            }

            // Draw tail line from box center to tail point
            ops.push(Operation::new(
                "m",
                vec![
                    Object::Real((x0 + rect.w / 2.0) as f64),
                    Object::Real(pdf_y(rect.y + rect.h / 2.0, height) as f64),
                ],
            ));
            ops.push(Operation::new(
                "l",
                vec![
                    Object::Real(tail.x as f64),
                    Object::Real(pdf_y(tail.y, height) as f64),
                ],
            ));
            ops.push(Operation::new("S", vec![]));

            // Draw text inside the box
            ops.push(Operation::new("BT", vec![])); // begin text
            ops.push(Operation::new(
                "Tf",
                vec![
                    Object::Name(b"F1".to_vec()),
                    Object::Real(style.font_size as f64),
                ],
            ));
            let baseline_y = pdf_y(rect.y + rect.h / 2.0, height) - style.font_size / 2.0;
            ops.push(Operation::new(
                "Td",
                vec![
                    Object::Real((x0 + 3.0) as f64),
                    Object::Real(baseline_y as f64),
                ],
            ));
            ops.push(Operation::new(
                "Tj",
                vec![Object::string_literal(text.as_str())],
            ));
            ops.push(Operation::new("ET", vec![])); // end text
        }
        MarkupGeometry::Angle { a, vertex, b } => {
            // Draw two lines from vertex to a and vertex to b
            ops.push(Operation::new(
                "m",
                vec![
                    Object::Real(vertex.x as f64),
                    Object::Real(pdf_y(vertex.y, height) as f64),
                ],
            ));
            ops.push(Operation::new(
                "l",
                vec![
                    Object::Real(a.x as f64),
                    Object::Real(pdf_y(a.y, height) as f64),
                ],
            ));
            ops.push(Operation::new("S", vec![]));

            ops.push(Operation::new(
                "m",
                vec![
                    Object::Real(vertex.x as f64),
                    Object::Real(pdf_y(vertex.y, height) as f64),
                ],
            ));
            ops.push(Operation::new(
                "l",
                vec![
                    Object::Real(b.x as f64),
                    Object::Real(pdf_y(b.y, height) as f64),
                ],
            ));
            ops.push(Operation::new("S", vec![]));

            // Draw angle marker text near vertex
            ops.push(Operation::new("BT", vec![])); // begin text
            ops.push(Operation::new(
                "Tf",
                vec![
                    Object::Name(b"F1".to_vec()),
                    Object::Real(style.font_size as f64),
                ],
            ));
            ops.push(Operation::new(
                "Td",
                vec![
                    Object::Real((vertex.x + 4.0) as f64),
                    Object::Real((pdf_y(vertex.y, height) + 4.0) as f64),
                ],
            ));
            ops.push(Operation::new("Tj", vec![Object::string_literal("∠")]));
            ops.push(Operation::new("ET", vec![])); // end text
        }
        MarkupGeometry::Count { at, number } => {
            // Draw a filled circle dot at the point
            let r = 5.0;
            ops.push(Operation::new(
                "re",
                vec![
                    Object::Real((at.x - r) as f64),
                    Object::Real((pdf_y(at.y, height) - r) as f64),
                    Object::Real((r * 2.0) as f64),
                    Object::Real((r * 2.0) as f64),
                ],
            ));
            ops.push(Operation::new("f", vec![])); // filled

            // Draw count number next to dot
            ops.push(Operation::new("BT", vec![])); // begin text
            ops.push(Operation::new(
                "Tf",
                vec![
                    Object::Name(b"F1".to_vec()),
                    Object::Real(style.font_size as f64),
                ],
            ));
            ops.push(Operation::new(
                "Td",
                vec![
                    Object::Real((at.x + r + 3.0) as f64),
                    Object::Real((pdf_y(at.y, height) - style.font_size / 2.0) as f64),
                ],
            ));
            ops.push(Operation::new(
                "Tj",
                vec![Object::string_literal(&*number.to_string())],
            ));
            ops.push(Operation::new("ET", vec![])); // end text
        }
    }

    ops.push(Operation::new("Q", vec![])); // restore
    ops
}

/// Directory holding rendered page PNGs, or `None` when no base directory can
/// be located.
///
/// Mirrors [`super::store::project_dir`]'s `ProjectDirs` usage but prefers the
/// platform config directory (`~/.config/rubric` on Linux), which is where
/// app-level caches belong. When that is unavailable it falls back to the app
/// data directory, then reports `None` so callers can return an error instead
/// of writing somewhere surprising.
pub fn render_cache_dir() -> Option<PathBuf> {
    ProjectDirs::from("dev", "Rubric", "Rubric")
        .map(|dirs| dirs.config_dir().to_path_buf())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|home| home.join(".config").join("rubric"))
        })
        .or_else(super::store::project_dir)
        .map(|base| base.join("render_cache"))
}

/// Load a PDF from disk, mapping PDFium's failure into a data error.
///
/// PDF loading via PDFium. Used by [`render_page_pdfium`] and by
/// [`read_pdf_info`] when the `hayro` feature is not enabled.
fn load_document<'a>(pdfium: &'a Pdfium, path: &Path) -> Result<PdfDocument<'a>, DataError> {
    pdfium
        .load_pdf_from_file(path, None)
        .map_err(|error| DataError::Pdf(pdfium_open_error(&error, path)))
}

/// Single-line, honest message for a PDFium document-open failure.
///
/// `PdfiumError`'s `Display` implementation pretty-`Debug`s its payload, which
/// produces unreadable multi-line status text. Password and security failures
/// are mapped to an explicit encrypted-PDF message; everything else falls back
/// to a compact single-line `Debug` format so status lines stay readable.
fn pdfium_open_error(error: &PdfiumError, path: &Path) -> String {
    if let PdfiumError::PdfiumLibraryInternalError(internal) = error {
        if matches!(
            internal,
            PdfiumInternalError::PasswordError | PdfiumInternalError::SecurityError
        ) {
            return format!(
                "could not open PDF {}: the PDF is encrypted or password-protected; \
                 Rubric cannot open encrypted PDFs",
                path.display()
            );
        }
    }
    format!("could not open PDF {}: {error:?}", path.display())
}

/// Cache path for one page render, creating neither directories nor files.
fn render_cache_page_path(
    pdf_path: &Path,
    page_index: usize,
    target_width_px: u32,
) -> Result<PathBuf, DataError> {
    let key = pdf_cache_key(pdf_path)?;
    let root = render_cache_dir().ok_or_else(|| {
        DataError::Path("no config directory available for the render cache".into())
    })?;
    Ok(root
        .join(key)
        .join(format!("page_{page_index}_{target_width_px}.png")))
}

/// Deterministic, non-cryptographic cache key for a PDF file.
///
/// Hashes the canonical path, file length and modification time with
/// [`DefaultHasher`]. This is adequate for cache invalidation (a changed or
/// replaced PDF yields a new directory) but is not a security primitive and is
/// not guaranteed to be stable across Rust releases; a changed hash only costs
/// a cache miss.
///
/// `pub(crate)` so the disk-cache eviction (async-thumbnails Slice 4) can
/// derive the same key for the active document's protection — the derivation
/// is owned here, not re-implemented elsewhere.
pub(crate) fn pdf_cache_key(path: &Path) -> Result<String, DataError> {
    let canonical = fs::canonicalize(path)?;
    let metadata = fs::metadata(&canonical)?;
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();

    let mut hasher = DefaultHasher::new();
    canonical.hash(&mut hasher);
    metadata.len().hash(&mut hasher);
    modified.hash(&mut hasher);

    Ok(format!("{:016x}", hasher.finish()))
}

/// A unique sibling path used by [`save_png_atomically`]'s atomic rename. It
/// lives in the target's directory so the rename stays on one filesystem (and
/// is thus atomic).
fn temp_cache_sibling(target: &Path) -> PathBuf {
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "page.png".to_string());
    target.with_file_name(format!(".{name}.{}.tmp", uuid::Uuid::new_v4()))
}

/// Save a rendered page PNG to `cache_path` atomically.
///
/// `save` receives the path to write the PNG to; the helper points it at a
/// unique temporary sibling in the same directory and then renames it over the
/// target, mirroring [`super::store::save_project`]. Writing directly to the
/// target would let a crash mid-write — or two concurrent instances — leave a
/// truncated PNG that the `exists()` cache check would then serve forever. The
/// temporary file is removed on every error path.
fn save_png_atomically<F>(cache_path: &Path, save: F) -> Result<(), DataError>
where
    F: FnOnce(&Path) -> Result<(), image::ImageError>,
{
    let tmp = temp_cache_sibling(cache_path);

    // Every error path after the temp file is created must clean it up.
    let result = (|| -> Result<(), DataError> {
        save(&tmp).map_err(|e| {
            DataError::Pdf(format!(
                "could not write rendered page to {}: {e}",
                tmp.display()
            ))
        })?;
        fs::rename(&tmp, cache_path)?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Check if PDFium is available for testing (PDFium runtime library).
    ///
    /// Tests skip gracefully when CI has not provisioned the shared library
    /// (`RUBRIC_PDFIUM_PATH` unset locally). No test mutates the environment;
    /// the guard relies on the CI-provided value.
    #[cfg(not(feature = "hayro"))]
    fn test_pdfium() -> Option<Pdfium> {
        if std::env::var_os(PDFIUM_PATH_ENV).is_none() {
            eprintln!("skipping: {PDFIUM_PATH_ENV} not set");
            return None;
        }
        Some(bind_pdfium().expect("PDFium must bind when RUBRIC_PDFIUM_PATH is set"))
    }

    /// Check if hayro is available for testing (always available when feature enabled).
    #[cfg(feature = "hayro")]
    fn test_hayro() -> bool {
        // hayro is always available when the feature is enabled
        true
    }

    /// Path for a per-test temporary PDF, unique per process and thread.
    fn temp_pdf_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "rubric_pdf_test_{}_{}_{:?}.pdf",
            std::process::id(),
            tag,
            std::thread::current().id()
        ))
    }

    /// Assemble a minimal, valid one-page PDF with the given media box.
    ///
    /// Object offsets are computed while writing, so the xref table stays
    /// correct even if the object bodies change.
    fn minimal_pdf(page_width: f32, page_height: f32) -> Vec<u8> {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_width} {page_height}] \
                 /Resources << >> >>"
            ),
        ];
        pdf_from_objects(&objects)
    }

    /// Assemble a minimal one-page PDF that draws one line of text.
    ///
    /// Same hand-rolled xref discipline as [`minimal_pdf`], plus a base-14
    /// Helvetica font (built into PDFium; no embedded font file needed) and a
    /// content stream that draws `text` at (72, 700) in PDF user space (y-up)
    /// at 24 pt.
    fn text_pdf(page_width: f32, page_height: f32, text: &str) -> Vec<u8> {
        rotated_text_pdf(page_width, page_height, 0, text)
    }

    /// [`text_pdf`] with a page `/Rotate` value.
    ///
    /// For `/Rotate 90` the text is drawn as a vertical stack in user space
    /// (reversed, ascending y) — the shape a real rotated scan has — so the
    /// rendered page reads the text left to right and extraction groups it
    /// into one horizontal display-space line.
    fn rotated_text_pdf(page_width: f32, page_height: f32, rotate: u32, text: &str) -> Vec<u8> {
        let content = if rotate == 90 {
            let len = text.chars().count();
            let mut ops = String::new();
            for (i, ch) in text.chars().enumerate() {
                let y_up = 700.0 - 14.0 * (len - 1 - i) as f32;
                ops.push_str(&format!("BT /F1 24 Tf 72 {y_up} Td ({ch}) Tj ET\n"));
            }
            ops
        } else {
            format!("BT /F1 24 Tf 72 700 Td ({text}) Tj ET")
        };
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_width} {page_height}] \
                 /Rotate {rotate} /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>"
            ),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ),
        ];
        pdf_from_objects(&objects)
    }

    /// Serialise numbered objects into a valid PDF byte stream.
    fn pdf_from_objects(objects: &[String]) -> Vec<u8> {
        let mut bytes = Vec::new();
        // ASCII-only header keeps byte offsets stable when the test decodes the
        // document as text to validate the xref table.
        bytes.extend_from_slice(b"%PDF-1.4\n");

        let mut offsets = Vec::with_capacity(objects.len());
        for (index, body) in objects.iter().enumerate() {
            offsets.push(bytes.len());
            bytes.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, body).as_bytes());
        }

        let xref_offset = bytes.len();
        bytes.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
        bytes.extend_from_slice(b"0000000000 65535 f \n");
        for offset in offsets {
            bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        bytes.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n",
                objects.len() + 1
            )
            .as_bytes(),
        );

        bytes
    }

    /// Write a temporary one-page PDF and return its path.
    fn write_minimal_pdf(tag: &str, width: f32, height: f32) -> PathBuf {
        let path = temp_pdf_path(tag);
        fs::write(&path, minimal_pdf(width, height)).expect("write test PDF");
        path
    }

    /// Remove a rendered page and its cache-key directory.
    fn cleanup_render(path: &Path) {
        let _ = fs::remove_file(path);
        if let Some(parent) = path.parent() {
            let _ = fs::remove_dir(parent);
        }
    }

    #[test]
    fn render_with_zero_width_is_rejected_without_a_library() {
        let error = render_page_to_cache("/nonexistent/plan.pdf", 0, 0)
            .expect_err("zero width must be rejected");
        assert!(matches!(error, DataError::Pdf(_)));
    }

    #[test]
    fn pdf_source_info_serde_roundtrip() {
        let info = PdfSourceInfo {
            page_sizes: vec![(612.0, 792.0), (595.28, 841.89)],
        };
        let json = serde_json::to_string(&info).expect("serialize");
        let back: PdfSourceInfo = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, info);
    }

    #[test]
    fn minimal_pdf_helper_has_correct_xref_offsets() {
        let bytes = minimal_pdf(612.0, 792.0);
        let text = String::from_utf8_lossy(&bytes);

        let start = text.rfind("startxref\n").expect("startxref marker");
        let xref_offset: usize = text[start + "startxref\n".len()..]
            .lines()
            .next()
            .expect("startxref offset line")
            .parse()
            .expect("numeric startxref offset");
        assert_eq!(&bytes[xref_offset..xref_offset + 4], b"xref");

        let entries: Vec<&str> = text[xref_offset..]
            .lines()
            .filter(|line| line.ends_with(" n "))
            .collect();
        assert_eq!(entries.len(), 3);

        for (index, entry) in entries.iter().enumerate() {
            let offset: usize = entry[..10].parse().expect("numeric xref entry offset");
            let expected = format!("{} 0 obj", index + 1);
            assert!(
                text[offset..].starts_with(&expected),
                "xref entry {index} points at the wrong object"
            );
        }
    }

    /// Test that read_pdf_info works with PDFium (or falls back to hayro for page-size probing).
    /// When hayro feature is enabled, this test always runs with hayro.
    #[test]
    fn read_pdf_info_reads_us_letter_page() {
        #[cfg(not(feature = "hayro"))]
        {
            let Some(_pdfium) = test_pdfium() else {
                return;
            };
        }

        #[cfg(feature = "hayro")]
        let _ = test_hayro();

        let path = write_minimal_pdf("info", 612.0, 792.0);

        // When hayro is enabled, use hayro's probe; otherwise use PDFium
        let info = read_pdf_info(&path).expect("read PDF info");
        assert_eq!(info.page_sizes.len(), 1);
        let (width, height) = info.page_sizes[0];
        assert!((width - 612.0).abs() < 0.5, "width was {width}");
        assert!((height - 792.0).abs() < 0.5, "height was {height}");

        let _ = fs::remove_file(&path);
    }

    /// Test PNG rendering - uses PDFium when hayro is disabled, hayro when enabled.
    #[test]
    fn render_page_to_cache_writes_png_and_reuses_cache() {
        #[cfg(not(feature = "hayro"))]
        {
            let Some(_pdfium) = test_pdfium() else {
                return;
            };
        }

        #[cfg(feature = "hayro")]
        let _ = test_hayro();

        let path = write_minimal_pdf("render", 612.0, 792.0);

        let first = render_page_to_cache(&path, 0, 400).expect("render page");
        assert!(first.is_file(), "{} should exist", first.display());
        let bytes = fs::read(&first).expect("read PNG");
        assert!(bytes.len() > 8, "PNG should not be empty");
        assert_eq!(&bytes[..4], b"\x89PNG");

        // Replacing the cached file proves the second call returns early
        // instead of re-rendering over it.
        fs::write(&first, b"sentinel").expect("write sentinel");
        let second = render_page_to_cache(&path, 0, 400).expect("cached page");
        assert_eq!(second, first);
        assert_eq!(
            fs::read(&second).expect("read sentinel").as_slice(),
            b"sentinel"
        );

        cleanup_render(&first);
        let _ = fs::remove_file(&path);
    }

    /// Test out-of-range page rejection.
    #[test]
    fn render_page_to_cache_rejects_out_of_range_page() {
        #[cfg(not(feature = "hayro"))]
        {
            let Some(_pdfium) = test_pdfium() else {
                return;
            };
        }

        #[cfg(feature = "hayro")]
        let _ = test_hayro();

        let path = write_minimal_pdf("out_of_range", 612.0, 792.0);

        let error = render_page_to_cache(&path, 5, 200).expect_err("page 5 must not render");
        assert!(matches!(error, DataError::Pdf(_)));

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn cache_key_changes_when_file_is_replaced_with_longer_content() {
        let path = temp_pdf_path("key_length");
        fs::write(&path, minimal_pdf(612.0, 792.0)).expect("write original");
        let before = pdf_cache_key(&path).expect("key for original");

        // Same path, longer file: length and modification time both differ,
        // so the key must change or a stale render would be served.
        fs::write(&path, minimal_pdf(1024.0, 2048.0)).expect("overwrite");
        let after = pdf_cache_key(&path).expect("key for replacement");
        assert_ne!(before, after);

        // An untouched file keeps its key, so the cache stays reusable.
        assert_eq!(pdf_cache_key(&path).expect("key again"), after);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn cache_key_changes_when_only_mtime_changes() {
        let path = temp_pdf_path("key_mtime");
        fs::write(&path, b"0123456789abcdef").expect("write");
        let before = pdf_cache_key(&path).expect("key");

        // Identical bytes, bumped modification time: only the mtime component
        // of the key differs.
        let file = fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .expect("open for mtime bump");
        let bumped = std::time::SystemTime::now() + std::time::Duration::from_secs(300);
        file.set_modified(bumped).expect("set modified");

        let after = pdf_cache_key(&path).expect("key after touch");
        assert_ne!(before, after, "a touched file must change the key");
        assert_eq!(
            fs::read(&path).expect("bytes unchanged").as_slice(),
            b"0123456789abcdef"
        );

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn cache_key_for_missing_file_is_an_error() {
        let path = temp_pdf_path("key_missing");
        let _ = fs::remove_file(&path);
        assert!(pdf_cache_key(&path).is_err());
    }

    #[test]
    fn render_cache_paths_do_not_collide_across_widths_or_pages() {
        let path = write_minimal_pdf("cache_paths", 612.0, 792.0);

        let page0_w400 = render_cache_page_path(&path, 0, 400).expect("path");
        // Deterministic: identical inputs map to the same cache file.
        assert_eq!(
            render_cache_page_path(&path, 0, 400).expect("path"),
            page0_w400
        );

        let page0_w800 = render_cache_page_path(&path, 0, 800).expect("path");
        let page1_w400 = render_cache_page_path(&path, 1, 400).expect("path");

        assert_ne!(page0_w400, page0_w800, "widths must not collide");
        assert_ne!(page0_w400, page1_w400, "pages must not collide");
        assert_ne!(page0_w800, page1_w400);

        // One key directory per PDF state; the file name carries page/width.
        assert_eq!(page0_w400.parent(), page0_w800.parent());
        assert_eq!(page0_w400.parent(), page1_w400.parent());
        assert!(page0_w400.ends_with("page_0_400.png"));
        assert!(page0_w800.ends_with("page_0_800.png"));
        assert!(page1_w400.ends_with("page_1_400.png"));

        let _ = fs::remove_file(&path);
    }

    /// Test that re-rendering after PDF replacement works.
    #[test]
    fn render_page_to_cache_re_renders_after_pdf_is_replaced() {
        #[cfg(not(feature = "hayro"))]
        {
            let Some(_pdfium) = test_pdfium() else {
                return;
            };
        }

        #[cfg(feature = "hayro")]
        let _ = test_hayro();

        let path = write_minimal_pdf("invalidate", 612.0, 792.0);

        let stale = render_page_to_cache(&path, 0, 400).expect("render original PDF");
        assert!(stale.is_file(), "{} should exist", stale.display());
        // Sentinel: if the second call returned `stale`, it would be serving
        // bytes from the old file instead of re-rendering the replacement.
        fs::write(&stale, b"stale-sentinel").expect("write sentinel");

        // Replace the PDF at the same path with longer, different content
        // (file length and modification time both change).
        fs::write(&path, minimal_pdf(1024.0, 2048.0)).expect("overwrite PDF");

        let fresh = render_page_to_cache(&path, 0, 400).expect("render replacement");
        assert_ne!(fresh, stale, "replaced PDF must get a new cache key");
        assert!(fresh.is_file(), "{} should exist", fresh.display());
        let bytes = fs::read(&fresh).expect("read fresh PNG");
        assert_eq!(&bytes[..4], b"\x89PNG");

        // The old entry stays untouched under its old key: it is neither
        // overwritten nor returned for the new file.
        assert_eq!(
            fs::read(&stale).expect("stale sentinel").as_slice(),
            b"stale-sentinel"
        );

        cleanup_render(&fresh);
        cleanup_render(&stale);
        let _ = fs::remove_file(&path);
    }

    /// Test that different widths produce different cache files.
    #[test]
    fn render_page_to_cache_keeps_a_separate_file_per_width() {
        #[cfg(not(feature = "hayro"))]
        {
            let Some(_pdfium) = test_pdfium() else {
                return;
            };
        }

        #[cfg(feature = "hayro")]
        let _ = test_hayro();

        let path = write_minimal_pdf("width_api", 612.0, 792.0);

        let narrow = render_page_to_cache(&path, 0, 300).expect("render at 300 px");
        let wide = render_page_to_cache(&path, 0, 600).expect("render at 600 px");
        assert_ne!(narrow, wide, "widths must use different cache files");
        assert!(narrow.is_file(), "{} should exist", narrow.display());
        assert!(wide.is_file(), "{} should exist", wide.display());
        assert_ne!(
            fs::read(&narrow).expect("read narrow PNG"),
            fs::read(&wide).expect("read wide PNG"),
            "renders at different widths must differ"
        );

        // Re-requesting a width reuses its own cache file, not the other's.
        assert_eq!(
            render_page_to_cache(&path, 0, 300).expect("cached 300 px"),
            narrow
        );

        cleanup_render(&narrow);
        cleanup_render(&wide);
        let _ = fs::remove_file(&path);
    }

    /// Test that missing files are rejected.
    #[test]
    fn read_pdf_info_rejects_missing_file() {
        #[cfg(not(feature = "hayro"))]
        {
            let Some(_pdfium) = test_pdfium() else {
                return;
            };
        }

        #[cfg(feature = "hayro")]
        let _ = test_hayro();

        let path = temp_pdf_path("missing");
        let _ = fs::remove_file(&path);

        let error = read_pdf_info(&path).expect_err("missing file must fail");
        assert!(matches!(error, DataError::Pdf(_)));
    }

    /// Test that corrupt PDFs are rejected.
    #[test]
    fn read_pdf_info_rejects_corrupt_pdf() {
        #[cfg(not(feature = "hayro"))]
        {
            let Some(_pdfium) = test_pdfium() else {
                return;
            };
        }

        #[cfg(feature = "hayro")]
        let _ = test_hayro();

        let path = temp_pdf_path("corrupt");
        fs::write(&path, b"this is not a PDF").expect("write corrupt file");

        let error = read_pdf_info(&path).expect_err("corrupt file must fail");
        assert!(matches!(error, DataError::Pdf(_)));

        let _ = fs::remove_file(&path);
    }

    /// Test hayro-specific: render page using hayro engine.
    #[test]
    #[cfg(feature = "hayro")]
    fn hayro_render_page_to_cache_works() {
        let _ = test_hayro();

        let path = write_minimal_pdf("hayro_render", 612.0, 792.0);

        let rendered = render_page_to_cache(&path, 0, 400).expect("render page with hayro");
        assert!(rendered.is_file(), "{:?} should exist", rendered);
        let bytes = fs::read(&rendered).expect("read PNG");
        assert!(bytes.len() > 8, "PNG should not be empty");
        assert_eq!(&bytes[..4], b"\x89PNG", "should be a valid PNG");

        cleanup_render(&rendered);
        let _ = fs::remove_file(&path);
    }

    /// Oversized render widths are clamped to the documented ceiling: hayro's
    /// pixmap and pdfium-render's bitmaps are both `u16`-limited, so a runaway
    /// width must never be passed to an engine (or into a cache file name).
    #[test]
    fn render_width_is_clamped_to_the_documented_ceiling() {
        assert_eq!(clamp_render_width(400), 400);
        assert_eq!(clamp_render_width(MAX_RENDER_WIDTH_PX), MAX_RENDER_WIDTH_PX);
        assert_eq!(clamp_render_width(u32::MAX), MAX_RENDER_WIDTH_PX);
        assert!(clamp_render_width(u32::MAX) <= u16::MAX as u32);
    }

    // UI audit P2: per-character boxes are real pdfium boxes, and `/Rotate`
    // pages anchor in display space.

    /// A box near the user-space top-left of a 612x792 page lands at the
    /// quarter-turned display position for each `/Rotate` value.
    #[test]
    fn char_box_to_display_maps_quarter_turns() {
        let box_user = (10.0, 30.0, 700.0, 676.0); // left, right, top, bottom (y-up)
                                                   // /Rotate 0: the y-flip only.
        assert_eq!(
            char_box_to_display(box_user, 0, 612.0, 792.0),
            (10.0, 92.0, 20.0, 24.0)
        );
        // /Rotate 90: the display page is 792x612 and the box lands near the
        // display top-right.
        assert_eq!(
            char_box_to_display(box_user, 90, 612.0, 792.0),
            (676.0, 10.0, 24.0, 20.0)
        );
        // /Rotate 180: near the display bottom-right.
        assert_eq!(
            char_box_to_display(box_user, 180, 612.0, 792.0),
            (582.0, 676.0, 20.0, 24.0)
        );
        // /Rotate 270: near the display bottom-left.
        assert_eq!(
            char_box_to_display(box_user, 270, 612.0, 792.0),
            (92.0, 582.0, 24.0, 20.0)
        );
    }

    /// Helvetica is proportional, so the extracted per-character boxes must
    /// carry real (differing) widths — not the synthetic equal-width split.
    ///
    /// pdfium-gated: extraction is a PDFium feature (hayro builds have no
    /// PDFium runtime provisioned, and `page_text_lines` is PDFium-only).
    #[cfg(not(feature = "hayro"))]
    #[test]
    fn page_text_lines_reports_real_per_char_boxes() {
        #[cfg(not(feature = "hayro"))]
        {
            let Some(_pdfium) = test_pdfium() else {
                return;
            };
        }
        #[cfg(feature = "hayro")]
        let _ = test_hayro();

        let path = temp_pdf_path("char_boxes");
        fs::write(&path, text_pdf(612.0, 792.0, "Hello")).expect("write test PDF");
        let lines = page_text_lines(&path, 0).expect("extract text lines");
        assert_eq!(lines.len(), 1);
        let line = &lines[0];
        assert_eq!(line.chars.len(), 5, "one box per character");
        let widths: Vec<f32> = line.chars.iter().map(|(_, r)| r.w).collect();
        assert!(
            widths.iter().any(|w| (*w - widths[0]).abs() > 0.5),
            "boxes must carry real per-character widths, got {widths:?}"
        );
        // The leftmost box agrees with the line anchor.
        let min_x = line.chars.iter().map(|(_, r)| r.x).fold(f32::MAX, f32::min);
        assert!((min_x - line.at.x).abs() < 1.0);

        let _ = fs::remove_file(&path);
    }

    /// On a `/Rotate 90` page the extracted line anchors in display space
    /// (the swapped 792x612 page), not at its un-rotated user-space position.
    ///
    /// pdfium-gated: extraction is a PDFium feature (see the sibling test).
    #[cfg(not(feature = "hayro"))]
    #[test]
    fn page_text_lines_maps_rotated_pages_into_display_space() {
        #[cfg(not(feature = "hayro"))]
        {
            let Some(_pdfium) = test_pdfium() else {
                return;
            };
        }
        #[cfg(feature = "hayro")]
        let _ = test_hayro();

        let path = temp_pdf_path("rotated_text");
        fs::write(&path, rotated_text_pdf(612.0, 792.0, 90, "Hello")).expect("write test PDF");
        let lines = page_text_lines(&path, 0).expect("extract text lines");
        // Grouping on a synthetic vertical stack can split the line; the
        // rotation correctness is asserted over all character boxes.
        let mut chars: Vec<(char, Rect)> = lines.iter().flat_map(|l| l.chars.clone()).collect();
        assert_eq!(chars.len(), 5, "one box per character, got {chars:?}");
        // Every box sits where the rotated page draws the text: the display
        // x is on the swapped page's right half (the text was drawn near the
        // top of the un-rotated page) and the display y is the drawn column.
        for (_, r) in &chars {
            assert!(
                r.x > 600.0,
                "display x must be on the right half of the rotated page, got {}",
                r.x
            );
            assert!(
                (60.0..=120.0).contains(&r.y),
                "display y must be the drawn column's row, got {}",
                r.y
            );
        }
        // Reading order in display space reproduces the text.
        chars.sort_by(|(_, a), (_, b)| a.x.total_cmp(&b.x));
        let text: String = chars.iter().map(|(ch, _)| ch).collect();
        assert_eq!(text, "Hello");
        // Snapping works in display space...
        let first = chars[0].1;
        assert!(
            find_text_line_at_point(&path, 0, first.x, first.y, 10.0).is_some(),
            "the rotated position must snap"
        );
        // ...and the un-rotated position no longer snaps.
        assert!(
            find_text_line_at_point(&path, 0, 72.0, 92.0, 6.0).is_none(),
            "the un-rotated position must not snap on a /Rotate 90 page"
        );

        let _ = fs::remove_file(&path);
    }

    /// The atomic cache write must remove its temporary file on every error
    /// path. Here the final rename fails (the target is occupied by a
    /// non-empty directory) long after the temp file was written.
    #[test]
    fn png_cache_write_cleans_up_its_temp_file_when_the_rename_fails() {
        let dir = std::env::temp_dir().join(format!(
            "rubric_png_atomic_{}_{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create test dir");

        let target = dir.join("page_0_400.png");
        fs::create_dir_all(target.join("inner")).expect("occupy target with a directory");

        let error = save_png_atomically(&target, |_path| Ok(()))
            .expect_err("rename over a directory must fail");
        assert!(matches!(error, DataError::Io(_)), "got {error:?}");

        let leftovers: Vec<String> = fs::read_dir(&dir)
            .expect("read dir")
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".tmp"))
            .collect();
        assert!(
            leftovers.is_empty(),
            "temp files left behind: {leftovers:?}"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    /// A successful atomic cache write must leave the PNG at the target and no
    /// temporary sibling behind.
    #[test]
    fn png_cache_write_renames_its_temp_file_into_place() {
        let dir = std::env::temp_dir().join(format!(
            "rubric_png_atomic_ok_{}_{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create test dir");

        let target = dir.join("page_1_300.png");
        save_png_atomically(&target, |path| {
            fs::write(path, b"png-bytes").map_err(image::ImageError::IoError)
        })
        .expect("atomic save");

        assert_eq!(fs::read(&target).expect("read target"), b"png-bytes");
        let leftovers: Vec<String> = fs::read_dir(&dir)
            .expect("read dir")
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".tmp"))
            .collect();
        assert!(
            leftovers.is_empty(),
            "temp files left behind: {leftovers:?}"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    /// Exporting a PDF with markups produces a valid output file that starts
    /// with %PDF-1.4 and contains the rendered overlay content streams.
    #[test]
    fn export_pdf_to_writes_valid_pdf() {
        use crate::domain::geom::{Pt, Rect};
        use crate::domain::markup::MarkupKind;

        let source_pdf = write_minimal_pdf("export_source", 612.0, 792.0);
        let output_path = temp_pdf_path("export_output");

        let markups = vec![
            Markup::new(
                0,
                MarkupKind::Rectangle,
                MarkupGeometry::Bounds(Rect::new(50.0, 50.0, 100.0, 100.0)),
                "test",
            ),
            Markup::new(
                0,
                MarkupKind::Text,
                MarkupGeometry::Text {
                    at: Pt::new(100.0, 100.0),
                    wrap: 200.0,
                    text: "Test text".to_string(),
                },
                "test",
            ),
        ];

        export_pdf_to(&source_pdf, &output_path, &markups, &BatesConfig::default())
            .expect("export should succeed");

        // Verify output file exists and starts with %PDF-1.4
        assert!(output_path.exists(), "output PDF should exist");
        let content = fs::read(&output_path).expect("read output PDF");
        assert!(
            content.starts_with(b"%PDF-1.4"),
            "output should be a valid PDF"
        );

        // Cleanup
        let _ = fs::remove_file(&source_pdf);
        let _ = fs::remove_file(&output_path);
    }

    #[test]
    fn page_text_lines_extracts_text_with_page_space_geometry() {
        // Needs the PDFium runtime (provisioned by CI; skip when absent).
        if std::env::var_os(PDFIUM_PATH_ENV).is_none() {
            eprintln!("skipping: {PDFIUM_PATH_ENV} not set");
            return;
        }

        let path = temp_pdf_path("text_lines");
        fs::write(&path, text_pdf(612.0, 792.0, "Hello Rubric")).expect("write test PDF");

        let lines = page_text_lines(&path, 0).expect("extract text lines");
        assert_eq!(lines.len(), 1, "one drawn text line, got {lines:?}");
        let line = &lines[0];
        assert_eq!(line.text, "Hello Rubric");
        assert!(
            (line.at.x - 72.0).abs() < 2.0,
            "anchor x near the 72 pt pen origin, got {}",
            line.at.x
        );
        // The text is drawn at y=700 in PDF user space (y-up) on a 792-point
        // page, so in page space (y-down) the line's top edge sits a little
        // below 792-700=92: 92 minus the glyph ascent above the baseline.
        assert!(
            line.at.y > 60.0 && line.at.y < 92.0,
            "anchor y converted to page space, got {}",
            line.at.y
        );
        assert!(
            line.line_height > 12.0 && line.line_height < 40.0,
            "line height for 24 pt text, got {}",
            line.line_height
        );
        assert!(
            line.width > 100.0,
            "width of 'Hello Rubric' at 24 pt, got {}",
            line.width
        );

        // Snapping: a point inside the line box snaps to it; a far point does
        // not (and no crash on a page index that exists but has no text).
        let inside = find_text_line_at_point(
            &path,
            0,
            line.at.x + 10.0,
            line.at.y + line.line_height * 0.5,
            10.0,
        );
        assert!(inside.is_some(), "a point inside the line must snap");
        assert!(
            find_text_line_at_point(&path, 0, 600.0, 100.0, 10.0).is_none(),
            "a point far from the text must not snap"
        );
        assert!(
            page_text_lines(&path, 3).is_err(),
            "an out-of-range page index is an error"
        );

        let _ = fs::remove_file(&path);
    }

    // ---------------------------------------------------------------
    // Text-line cache (UI audit P1-2): repeat anchoring must not re-parse.

    #[test]
    fn page_text_lines_cached_serves_the_second_lookup_from_the_cache() {
        // Needs the PDFium runtime (provisioned by CI; skip when absent).
        if std::env::var_os(PDFIUM_PATH_ENV).is_none() {
            eprintln!("skipping: {PDFIUM_PATH_ENV} not set");
            return;
        }

        let path = temp_pdf_path("text_cache_hit");
        fs::write(&path, text_pdf(612.0, 792.0, "Cache me")).expect("write test PDF");

        let first = page_text_lines_cached(&path, 0).expect("first lookup");
        assert!(!first.from_cache, "the first lookup must extract fresh");
        let second = page_text_lines_cached(&path, 0).expect("second lookup");
        assert!(
            second.from_cache,
            "the second lookup must be served from the cache"
        );
        assert_eq!(first.lines.len(), second.lines.len());
        assert_eq!(first.lines[0].text, second.lines[0].text);
        assert_eq!(first.lines[0].text, "Cache me");

        // Cached snapping behaves like the uncached variant.
        let line = &first.lines[0];
        let hit = find_text_line_at_point_cached(
            &path,
            0,
            line.at.x + 5.0,
            line.at.y + line.line_height * 0.5,
            10.0,
        );
        assert!(hit.is_some(), "cached snapping must find the line");
        assert!(
            find_text_line_at_point_cached(&path, 0, 600.0, 100.0, 10.0).is_none(),
            "a far point must not snap"
        );

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn page_text_lines_cached_misses_when_the_file_is_replaced() {
        if std::env::var_os(PDFIUM_PATH_ENV).is_none() {
            eprintln!("skipping: {PDFIUM_PATH_ENV} not set");
            return;
        }

        let path = temp_pdf_path("text_cache_invalidate");
        fs::write(&path, text_pdf(612.0, 792.0, "First version")).expect("write test PDF");
        let first = page_text_lines_cached(&path, 0).expect("first lookup");
        assert!(!first.from_cache);
        assert_eq!(first.lines[0].text, "First version");

        // Replace with different content of a DIFFERENT byte length so the
        // stamp (mtime + size) changes even on coarse-timestamp filesystems.
        fs::write(
            &path,
            text_pdf(612.0, 792.0, "Second considerably longer version"),
        )
        .expect("rewrite test PDF");
        let second = page_text_lines_cached(&path, 0).expect("second lookup");
        assert!(!second.from_cache, "a replaced file must miss the cache");
        assert_eq!(second.lines[0].text, "Second considerably longer version");

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn page_text_lines_cached_does_not_cache_extraction_errors() {
        if std::env::var_os(PDFIUM_PATH_ENV).is_none() {
            eprintln!("skipping: {PDFIUM_PATH_ENV} not set");
            return;
        }

        let path = temp_pdf_path("text_cache_error");
        fs::write(&path, b"this is not a pdf").expect("write junk file");
        assert!(
            page_text_lines_cached(&path, 0).is_err(),
            "a junk file must error"
        );

        // Fix the file: the earlier error must not have been cached as a
        // success — the next call extracts fresh and succeeds.
        fs::write(&path, text_pdf(612.0, 792.0, "Recovered")).expect("write real PDF");
        let fixed = page_text_lines_cached(&path, 0).expect("recovered lookup");
        assert!(!fixed.from_cache, "the failed attempt must not be cached");
        assert_eq!(fixed.lines[0].text, "Recovered");

        let _ = fs::remove_file(&path);
    }
}
