//! Built-in stamp presets.
//!
//! Stamps convey a review verdict from a fixed library rather than free text.
//! The set mixes status marks (`Approved`, `Rejected`, `Draft`), which draw
//! their word, with utility marks (`Check`, `Cross`), which draw a glyph.

use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine as _};
use image::GenericImageView;
use serde::{Deserialize, Serialize};

use super::style::{palette, Color};

/// Maximum length of a custom stamp text (spec R6).
pub const CUSTOM_STAMP_MAX_CHARS: usize = 32;

/// Colour a custom-text stamp draws with: the amber the built-in presets use
/// for in-progress marks (spec R8).
pub const CUSTOM_STAMP_COLOR: Color = palette::AMBER;

/// Maximum file size for an image stamp (512 KB).
pub const IMAGE_STAMP_MAX_BYTES: usize = 512 * 1024;

/// Default width for image stamps in points.
pub const IMAGE_STAMP_DEFAULT_W: f32 = 120.0;

/// Default height for image stamps in points.
pub const IMAGE_STAMP_DEFAULT_H: f32 = 80.0;

/// Supported MIME types for image stamps.
pub const IMAGE_STAMP_MIME_TYPES: &[&str] = &["image/png", "image/svg+xml"];

/// Why custom stamp text was rejected (spec R6 / AC6).
///
/// Returned by [`validate_custom_stamp_text`] and [`StampContent::custom`];
/// the picker shows the message inline and never panics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StampValidationError {
    /// The text is empty (or only whitespace).
    Empty,
    /// The text exceeds [`CUSTOM_STAMP_MAX_CHARS`] characters.
    TooLong { len: usize },
    /// The text contains a newline, carriage return or other control character.
    ControlChars,
}

impl std::fmt::Display for StampValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StampValidationError::Empty => {
                write!(f, "stamp text must not be empty")
            }
            StampValidationError::TooLong { len } => write!(
                f,
                "stamp text is {len} characters (maximum {CUSTOM_STAMP_MAX_CHARS})"
            ),
            StampValidationError::ControlChars => {
                write!(
                    f,
                    "stamp text must not contain newlines or control characters"
                )
            }
        }
    }
}

/// Why an image stamp was rejected (v0.8.6 spec R1, AC4).
///
/// Returned by [`validate_image_stamp`]; the picker shows the message inline
/// and never panics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageStampError {
    /// The file is empty.
    Empty,
    /// The file exceeds [`IMAGE_STAMP_MAX_BYTES`] bytes.
    TooLarge { len: usize },
    /// The MIME type is not PNG or SVG.
    UnsupportedMime { mime: String },
    /// The file could not be read.
    IoError,
}

impl std::fmt::Display for ImageStampError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImageStampError::Empty => write!(f, "image file must not be empty"),
            ImageStampError::TooLarge { len } => write!(
                f,
                "image file is {len} bytes (maximum {IMAGE_STAMP_MAX_BYTES} bytes)"
            ),
            ImageStampError::UnsupportedMime { mime } => write!(
                f,
                "unsupported image format: {mime} (only PNG and SVG are allowed)"
            ),
            ImageStampError::IoError => write!(f, "failed to read image file"),
        }
    }
}

impl std::error::Error for ImageStampError {}

/// Trim and validate custom stamp text (spec R6).
///
/// Accepts 1..=[`CUSTOM_STAMP_MAX_CHARS`] characters after trimming, with no
/// newline, carriage return or other control character. Returns the trimmed
/// text to store, or the reason the picker must reject it inline.
pub fn validate_custom_stamp_text(text: &str) -> Result<String, StampValidationError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(StampValidationError::Empty);
    }
    let len = trimmed.chars().count();
    if len > CUSTOM_STAMP_MAX_CHARS {
        return Err(StampValidationError::TooLong { len });
    }
    if trimmed
        .chars()
        .any(|c| c == '\n' || c == '\r' || c.is_control())
    {
        return Err(StampValidationError::ControlChars);
    }
    Ok(trimmed.to_string())
}

/// Validate and encode an image file as a base64 data URL for use as an image
/// stamp (v0.8.6 spec R1, AC4).
///
/// Accepts PNG or SVG files up to [`IMAGE_STAMP_MAX_BYTES`] bytes. Returns a
/// tuple of (base64_data_url, mime_type, width, height, name) suitable for
/// constructing a `StampPreset::Image` variant, or the reason the picker must
/// reject it inline.
///
/// Note: Width/height are the image's intrinsic dimensions in pixels; the
/// default stamp bounds use [`IMAGE_STAMP_DEFAULT_W`] x
/// [`IMAGE_STAMP_DEFAULT_H`] points on the canvas.
pub fn validate_image_stamp(
    bytes: &[u8],
    mime: &str,
    name: &str,
) -> Result<(String, String, u32, u32, String), ImageStampError> {
    if bytes.is_empty() {
        return Err(ImageStampError::Empty);
    }
    if bytes.len() > IMAGE_STAMP_MAX_BYTES {
        return Err(ImageStampError::TooLarge { len: bytes.len() });
    }
    if !IMAGE_STAMP_MIME_TYPES.contains(&mime) {
        return Err(ImageStampError::UnsupportedMime {
            mime: mime.to_string(),
        });
    }

    // Decode to get intrinsic dimensions (best effort; fall back to defaults)
    let (width, height) = match mime {
        "image/png" => {
            use std::io::Cursor;
            let img = image::ImageReader::new(Cursor::new(bytes))
                .with_guessed_format()
                .map_err(|_| ImageStampError::IoError)?
                .decode()
                .map_err(|_| ImageStampError::IoError)?;
            (img.width(), img.height())
        }
        "image/svg+xml" => {
            // For SVG, try to parse width/height attributes
            use std::str::from_utf8;
            let svg_text = from_utf8(bytes).map_err(|_| ImageStampError::IoError)?;
            // Simple heuristic: look for width/height attributes
            let mut w = IMAGE_STAMP_DEFAULT_W as u32;
            let mut h = IMAGE_STAMP_DEFAULT_H as u32;
            for attr in ["width", "height"] {
                if let Some(pos) = svg_text.find(attr) {
                    let after = &svg_text[pos + attr.len()..];
                    if let Some(eq_pos) = after.find('=') {
                        let val_start = eq_pos + 1;
                        let val_str = &after[val_start..];
                        let end = val_str
                            .find(|c: char| !c.is_ascii_digit() && c != '.')
                            .unwrap_or(val_str.len());
                        if let Ok(parsed) = val_str[..end].parse::<f32>() {
                            if attr == "width" {
                                w = parsed as u32;
                            } else {
                                h = parsed as u32;
                            }
                        }
                    }
                }
            }
            (w, h)
        }
        _ => (IMAGE_STAMP_DEFAULT_W as u32, IMAGE_STAMP_DEFAULT_H as u32),
    };

    let base64 = BASE64_STANDARD.encode(bytes);
    let data_url = format!("data:{};base64,{}", mime, base64);
    Ok((data_url, mime.to_string(), width, height, name.to_string()))
}

/// Token a custom stamp text may carry for render-time date expansion
/// (v0.8.4 spec R7).
pub const DATE_TOKEN: &str = "%DATE%";

/// Expand `%DATE%` tokens to the stamp markup's creation date (v0.8.4 spec
/// R7 / NFR5).
///
/// Pure and deterministic: the same stored text and creation date always
/// produce the same drawn string, so every renderer (canvas screen draw,
/// export, future surfaces) can call this single helper. The stored text
/// itself is never rewritten: callers keep the literal `%DATE%` token and
/// expand only at paint time.
pub fn expand_stamp_date(text: &str, created: chrono::DateTime<chrono::Utc>) -> String {
    text.replace(DATE_TOKEN, &created.format("%Y-%m-%d").to_string())
}

/// What a stamp markup draws (spec R6-R8): one of the five built-in presets,
/// reviewer-supplied text, or an image (v0.8.6).
///
/// The stored representation on [`super::markup::Markup`] keeps the two parts
/// in separate fields (`stamp: Option<StampPreset>` plus the custom text), so
/// v0.8.2 project JSON loads unchanged; this enum is the single domain view
/// renderers and the inspector consume, and its serialisation is the stable
/// tagged form if a standalone value is ever persisted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StampContent {
    /// One of the five built-in presets (unchanged from v0.8.2).
    Preset { preset: StampPreset },
    /// Reviewer-supplied text, validated by [`StampContent::custom`].
    Custom { text: String },
    /// User-loaded image stamp (v0.8.6), holding the Image variant of
    /// StampPreset with its base64 data and metadata.
    Image { preset: StampPreset },
}

impl StampContent {
    /// Wrap a built-in preset.
    pub fn from_preset(preset: StampPreset) -> Self {
        Self::Preset { preset }
    }

    /// Validate and wrap custom stamp text (spec R6).
    pub fn custom(text: &str) -> Result<Self, StampValidationError> {
        Ok(Self::Custom {
            text: validate_custom_stamp_text(text)?,
        })
    }

    /// Wrap an image stamp preset (v0.8.6).
    ///
    /// The preset must be a `StampPreset::Image` variant.
    pub fn image(preset: StampPreset) -> Result<Self, ImageStampError> {
        if !preset.is_image() {
            return Err(ImageStampError::UnsupportedMime {
                mime: "not an image preset".to_string(),
            });
        }
        Ok(Self::Image { preset })
    }

    /// Content a renderer draws, centred in the stamp bounds.
    pub fn drawn_text(&self) -> &str {
        match self {
            StampContent::Preset { preset } => preset.glyph(),
            StampContent::Custom { text } => text,
            StampContent::Image { preset } => "", // image data in preset
        }
    }

    /// Colour the drawn content uses (spec R8: custom/image stamps are amber).
    pub fn color(&self) -> Color {
        match self {
            StampContent::Preset { preset } => preset.color(),
            StampContent::Custom { .. } => CUSTOM_STAMP_COLOR,
            StampContent::Image { preset } => preset.color(),
        }
    }

    /// Returns true if this content is an image stamp.
    pub fn is_image(&self) -> bool {
        matches!(self, StampContent::Image { .. })
    }

    /// Returns the image preset for Image variants.
    pub fn image_preset(&self) -> Option<&StampPreset> {
        match self {
            StampContent::Image { preset } => Some(preset),
            _ => None,
        }
    }
}

/// Built-in stamp presets (spec F-111).
///
/// Colours are grouped by meaning rather than being pairwise-distinct:
/// affirmative marks are green, negative marks red, and in-progress marks
/// amber. This mirrors the visual convention of check/cross marks and does
/// not try to give every preset a unique hue (contrast
/// [`crate::domain::ReviewStatus`]).
///
/// The Image variant (v0.8.6) holds a base64-encoded data URL plus metadata
/// for user-loaded images. It is not Copy because it owns heap data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StampPreset {
    /// Signed-off status mark; draws its word.
    Approved,
    /// Not-accepted status mark; draws its word.
    Rejected,
    /// Work-in-progress status mark; draws its word.
    Draft,
    /// Affirmative utility mark; draws a tick glyph.
    Check,
    /// Negative utility mark; draws a cross glyph.
    Cross,
    /// User-loaded image stamp (v0.8.6): base64 data URL, MIME type,
    /// default width/height in points, and a display name.
    Image {
        /// Base64-encoded data URL (data:mime;base64,...) of the image.
        data: String,
        /// MIME type (image/png or image/svg+xml).
        mime: String,
        /// Default width in points for initial placement.
        default_w: f32,
        /// Default height in points for initial placement.
        default_h: f32,
        /// Display name (file name without extension).
        name: String,
    },
}

impl StampPreset {
    /// All presets in display order (stamp picker).
    ///
    /// Note: Image presets are user-created and not included in this static array.
    /// The inspector builds the full list dynamically.
    pub const ALL: [StampPreset; 5] = [
        StampPreset::Approved,
        StampPreset::Rejected,
        StampPreset::Draft,
        StampPreset::Check,
        StampPreset::Cross,
    ];

    /// Word label used in menus, pickers and accessibility text.
    ///
    /// Always a word, even for [`StampPreset::Check`] and
    /// [`StampPreset::Cross`], so UI controls stay readable. Use
    /// [`StampPreset::glyph`] for the content a renderer draws.
    pub fn label(&self) -> &str {
        match self {
            StampPreset::Approved => "APPROVED",
            StampPreset::Rejected => "REJECTED",
            StampPreset::Draft => "DRAFT",
            StampPreset::Check => "CHECK",
            StampPreset::Cross => "CROSS",
            StampPreset::Image { name, .. } => name.as_str(),
        }
    }

    /// Content a renderer draws for this preset.
    ///
    /// Status marks draw their word; check/cross draw a glyph. Renderers should
    /// centre this within the stamp's bounds. For Image, returns an empty string
    /// since the image data is in the data field.
    pub fn glyph(&self) -> &str {
        match self {
            StampPreset::Approved => "APPROVED",
            StampPreset::Rejected => "REJECTED",
            StampPreset::Draft => "DRAFT",
            StampPreset::Check => "✓",
            StampPreset::Cross => "✗",
            StampPreset::Image { .. } => "",
        }
    }

    /// Stamp colour, grouped by meaning (not pairwise-distinct).
    /// Image stamps use the custom stamp colour (amber).
    pub fn color(&self) -> Color {
        match self {
            StampPreset::Approved => palette::GREEN,
            StampPreset::Rejected => palette::RED,
            StampPreset::Draft => palette::AMBER,
            StampPreset::Check => palette::GREEN,
            StampPreset::Cross => palette::RED,
            StampPreset::Image { .. } => CUSTOM_STAMP_COLOR,
        }
    }

    /// Returns true if this preset is an Image variant.
    pub fn is_image(&self) -> bool {
        matches!(self, StampPreset::Image { .. })
    }

    /// Returns the base64 data URL for Image variants.
    pub fn image_data(&self) -> Option<&str> {
        match self {
            StampPreset::Image { data, .. } => Some(data.as_str()),
            _ => None,
        }
    }

    /// Returns the MIME type for Image variants.
    pub fn image_mime(&self) -> Option<&str> {
        match self {
            StampPreset::Image { mime, .. } => Some(mime.as_str()),
            _ => None,
        }
    }

    /// Returns the default width for Image variants.
    pub fn image_default_w(&self) -> Option<f32> {
        match self {
            StampPreset::Image { default_w, .. } => Some(*default_w),
            _ => None,
        }
    }

    /// Returns the default height for Image variants.
    pub fn image_default_h(&self) -> Option<f32> {
        match self {
            StampPreset::Image { default_h, .. } => Some(*default_h),
            _ => None,
        }
    }

    /// Returns the display name for Image variants.
    pub fn image_name(&self) -> Option<&str> {
        match self {
            StampPreset::Image { name, .. } => Some(name.as_str()),
            _ => None,
        }
    }

    /// Returns the intrinsic aspect ratio (width / height) for Image variants.
    /// Returns None for non-image presets.
    pub fn image_aspect_ratio(&self) -> Option<f32> {
        match self {
            StampPreset::Image {
                default_w,
                default_h,
                ..
            } => {
                if *default_h > 0.0 {
                    Some(default_w / default_h)
                } else {
                    None
                }
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamp_preset_all_matches_spec_set() {
        assert_eq!(
            StampPreset::ALL,
            [
                StampPreset::Approved,
                StampPreset::Rejected,
                StampPreset::Draft,
                StampPreset::Check,
                StampPreset::Cross,
            ]
        );
        assert_eq!(StampPreset::ALL.len(), 5);
    }

    #[test]
    fn stamp_preset_labels_are_words_glyphs_are_drawn_content() {
        for preset in StampPreset::ALL {
            assert!(!preset.label().is_empty());
            assert!(!preset.glyph().is_empty());
        }
        assert_eq!(StampPreset::Approved.label(), "APPROVED");
        assert_eq!(StampPreset::Rejected.label(), "REJECTED");
        assert_eq!(StampPreset::Draft.label(), "DRAFT");
        assert_eq!(StampPreset::Check.label(), "CHECK");
        assert_eq!(StampPreset::Cross.label(), "CROSS");
        // Status marks draw their word; utility marks draw a glyph.
        assert_eq!(StampPreset::Approved.glyph(), "APPROVED");
        assert_eq!(StampPreset::Rejected.glyph(), "REJECTED");
        assert_eq!(StampPreset::Draft.glyph(), "DRAFT");
        assert_eq!(StampPreset::Check.glyph(), "✓");
        assert_eq!(StampPreset::Cross.glyph(), "✗");
    }

    #[test]
    fn stamp_preset_colors_group_by_meaning() {
        // Affirmative green, negative red, in-progress amber. Unlike
        // ReviewStatus, stamp presets are intentionally not pairwise-distinct.
        assert_eq!(StampPreset::Approved.color(), palette::GREEN);
        assert_eq!(StampPreset::Check.color(), palette::GREEN);
        assert_eq!(StampPreset::Rejected.color(), palette::RED);
        assert_eq!(StampPreset::Cross.color(), palette::RED);
        assert_eq!(StampPreset::Draft.color(), palette::AMBER);
    }

    #[test]
    fn stamp_preset_serde_uses_snake_case() {
        let cases = [
            (StampPreset::Approved, "\"approved\""),
            (StampPreset::Rejected, "\"rejected\""),
            (StampPreset::Draft, "\"draft\""),
            (StampPreset::Check, "\"check\""),
            (StampPreset::Cross, "\"cross\""),
        ];
        for (preset, json) in cases {
            assert_eq!(serde_json::to_string(&preset).expect("serialize"), json);
            let back: StampPreset = serde_json::from_str(json).expect("deserialize");
            assert_eq!(back, preset);
        }
    }

    #[test]
    fn image_stamp_preset_serde_uses_snake_case() {
        let img = StampPreset::Image {
            data: "data:image/png;base64,abc".to_string(),
            mime: "image/png".to_string(),
            default_w: 120.0,
            default_h: 80.0,
            name: "test_image".to_string(),
        };
        let json = serde_json::to_string(&img).expect("serialize image preset");
        assert!(json.contains("\"type\":\"image\""));
        assert!(json.contains("\"data\":\"data:image/png;base64,abc\""));
        assert!(json.contains("\"mime\":\"image/png\""));
        assert!(json.contains("\"default_w\":120.0"));
        assert!(json.contains("\"default_h\":80.0"));
        assert!(json.contains("\"name\":\"test_image\""));
        let back: StampPreset = serde_json::from_str(&json).expect("deserialize image preset");
        assert_eq!(back, img);
    }

    // =========================================================================
    // v0.8.3 P3: custom text stamp (spec R6-R8, AC5/AC6)
    // =========================================================================

    #[test]
    fn custom_stamp_validation_accepts_trimmed_text() {
        // Whitespace is trimmed before storing (spec R6).
        assert_eq!(
            validate_custom_stamp_text("  AS NOTED  ").expect("valid text"),
            "AS NOTED"
        );
        // The maximum is inclusive: exactly 32 characters is accepted.
        let at_max = "x".repeat(CUSTOM_STAMP_MAX_CHARS);
        assert_eq!(
            validate_custom_stamp_text(&at_max).expect("32 chars is accepted"),
            at_max
        );
        // Non-ASCII counts by characters, not bytes.
        let unicode = "NCR \u{2013} 2";
        assert_eq!(
            validate_custom_stamp_text(unicode).expect("unicode text is accepted"),
            unicode
        );
    }

    #[test]
    fn custom_stamp_validation_rejects_empty_long_and_control() {
        // AC6: empty, >32 chars, newline; no panic on any of them.
        assert_eq!(
            validate_custom_stamp_text(""),
            Err(StampValidationError::Empty)
        );
        assert_eq!(
            validate_custom_stamp_text("   "),
            Err(StampValidationError::Empty)
        );
        let too_long = "x".repeat(CUSTOM_STAMP_MAX_CHARS + 1);
        assert_eq!(
            validate_custom_stamp_text(&too_long),
            Err(StampValidationError::TooLong {
                len: CUSTOM_STAMP_MAX_CHARS + 1
            })
        );
        assert_eq!(
            validate_custom_stamp_text("two\nlines"),
            Err(StampValidationError::ControlChars)
        );
        assert_eq!(
            validate_custom_stamp_text("two\rlines"),
            Err(StampValidationError::ControlChars)
        );
        assert_eq!(
            validate_custom_stamp_text("tab\there"),
            Err(StampValidationError::ControlChars)
        );
        // Errors render as readable inline feedback.
        assert_eq!(
            StampValidationError::Empty.to_string(),
            "stamp text must not be empty"
        );
    }

    #[test]
    fn stamp_content_view_maps_preset_and_custom() {
        // Built-in presets keep their word/glyph and colour through the view.
        let preset = StampContent::from_preset(StampPreset::Approved);
        assert_eq!(preset.drawn_text(), "APPROVED");
        assert_eq!(preset.color(), StampPreset::Approved.color());

        // Check/Cross keep drawing their glyph through the view.
        let check = StampContent::from_preset(StampPreset::Check);
        assert_eq!(check.drawn_text(), "\u{2713}");

        // Custom stamps draw the stored text in amber (spec R8).
        let custom = StampContent::custom("NCR-2").expect("valid custom text");
        assert_eq!(custom.drawn_text(), "NCR-2");
        assert_eq!(custom.color(), palette::AMBER);
        assert_eq!(custom.color(), StampPreset::Draft.color());
    }

    #[test]
    fn stamp_content_rejects_invalid_text() {
        assert!(StampContent::custom("").is_err());
        assert!(StampContent::custom("   ").is_err());
        assert!(StampContent::custom("line\nbreak").is_err());
        assert!(StampContent::custom(&"x".repeat(CUSTOM_STAMP_MAX_CHARS + 1)).is_err());
    }

    #[test]
    fn stamp_content_serialises_as_tagged_variants() {
        // Preset variant: stable tagged form.
        let preset = StampContent::from_preset(StampPreset::Draft);
        let json = serde_json::to_string(&preset).expect("serialize preset content");
        assert_eq!(json, "{\"type\":\"preset\",\"preset\":\"draft\"}");
        let back: StampContent = serde_json::from_str(&json).expect("deserialize preset content");
        assert_eq!(back, preset);

        // Custom variant roundtrips through save/load (spec R7).
        let custom = StampContent::custom("AS NOTED").expect("valid custom text");
        let json = serde_json::to_string(&custom).expect("serialize custom content");
        assert_eq!(json, "{\"type\":\"custom\",\"text\":\"AS NOTED\"}");
        let back: StampContent = serde_json::from_str(&json).expect("deserialize custom content");
        assert_eq!(back, custom);
    }

    #[test]
    fn v082_stamp_preset_json_still_deserializes() {
        // Spec R7 / AC5: a v0.8.2 project stores plain preset strings; they
        // must keep deserialising unchanged (StampPreset itself is untouched).
        let cases = [
            ("\"approved\"", StampPreset::Approved),
            ("\"rejected\"", StampPreset::Rejected),
            ("\"draft\"", StampPreset::Draft),
            ("\"check\"", StampPreset::Check),
            ("\"cross\"", StampPreset::Cross),
        ];
        for (json, expected) in cases {
            let back: StampPreset = serde_json::from_str(json).expect("v0.8.2 stamp string");
            assert_eq!(back, expected);
        }
    }

    // =========================================================================
    // v0.8.4 P3: %DATE% render-time expansion (spec R7, AC7-AC8)
    // =========================================================================

    fn fixed_created() -> chrono::DateTime<chrono::Utc> {
        "2026-12-16T23:45:00Z".parse().expect("fixed created date")
    }

    #[test]
    fn custom_stamp_with_date_token_draws_creation_date() {
        // AC7: "CHECKED %DATE%" created 2026-12-16 draws "CHECKED 2026-12-16".
        assert_eq!(
            expand_stamp_date("CHECKED %DATE%", fixed_created()),
            "CHECKED 2026-12-16"
        );
        // The UTC date is used regardless of the time of day (error-handling
        // table: same-day renders are identical).
        let morning = "2026-12-16T00:30:00Z".parse().expect("morning stamp");
        assert_eq!(
            expand_stamp_date("CHECKED %DATE%", morning),
            "CHECKED 2026-12-16"
        );
    }

    #[test]
    fn custom_stamp_with_multiple_date_tokens_expands_every_occurrence() {
        // Spec section 7 P3 checklist: multiple tokens all expand.
        assert_eq!(
            expand_stamp_date("%DATE% / %DATE%", fixed_created()),
            "2026-12-16 / 2026-12-16"
        );
        // A bare token alone still expands.
        assert_eq!(expand_stamp_date("%DATE%", fixed_created()), "2026-12-16");
    }

    #[test]
    fn custom_stamp_without_date_token_is_drawn_unchanged() {
        // Text without the token passes through byte-for-byte; partial
        // overlaps like "%DATA%" or a lowercase token are not expanded.
        assert_eq!(expand_stamp_date("AS NOTED", fixed_created()), "AS NOTED");
        assert_eq!(expand_stamp_date("", fixed_created()), "");
        assert_eq!(expand_stamp_date("%DATA%", fixed_created()), "%DATA%");
        assert_eq!(expand_stamp_date("%date%", fixed_created()), "%date%");
    }

    #[test]
    fn custom_stamp_validation_limit_counts_the_token() {
        // AC7 / error-handling table: the 32-character limit applies to the
        // raw stored text including the token ("X%DATE%" at 33 raw chars is
        // rejected at creation exactly like any other long text).
        let mut at_limit = String::from("X");
        at_limit.push_str(DATE_TOKEN); // "X%DATE%" = 7 chars
        while at_limit.chars().count() < CUSTOM_STAMP_MAX_CHARS {
            at_limit.push('y');
        }
        assert_eq!(at_limit.chars().count(), CUSTOM_STAMP_MAX_CHARS);
        assert!(validate_custom_stamp_text(&at_limit).is_ok());

        let over = format!("{at_limit}z"); // 33 raw chars including the token
        assert_eq!(
            validate_custom_stamp_text(&over),
            Err(StampValidationError::TooLong {
                len: CUSTOM_STAMP_MAX_CHARS + 1
            })
        );
    }

    #[test]
    fn v083_project_json_roundtrips_date_token_intact() {
        // AC8: a v0.8.3 project whose stored text already contains the literal
        // characters %DATE% loads unchanged (stored text is never rewritten,
        // so expansion happens at paint time and old files stay byte-stable).
        let mut m = crate::domain::Markup::new(
            0,
            crate::domain::MarkupKind::Stamp,
            crate::domain::MarkupGeometry::Bounds(crate::domain::Rect::new(0.0, 0.0, 40.0, 24.0)),
            "t",
        );
        m.stamp = Some(StampPreset::Approved);
        m.custom_stamp = Some("CHECKED %DATE%".to_string());
        let json = serde_json::to_string(&m).expect("serialize markup");
        assert!(
            json.contains("CHECKED %DATE%"),
            "token stays literal on disk"
        );
        let back: crate::domain::Markup = serde_json::from_str(&json).expect("deserialize markup");
        assert_eq!(back.custom_stamp.as_deref(), Some("CHECKED %DATE%"));

        // A hand-written v0.8.3 markup JSON with the token (as the feature
        // predates v0.8.4) also deserialises with the token intact.
        let v083 = format!(
            "{{\"id\":\"{}\",\"page\":0,\"kind\":\"stamp\",\"geometry\":{{\"bounds\":{{\"x\":0.0,\"y\":0.0,\"w\":40.0,\"h\":24.0}}}},\"style\":{},\"author\":\"t\",\"subject\":\"Stamp\",\"stamp\":\"approved\",\"custom_stamp\":\"CHECKED %DATE%\",\"created\":\"2026-12-15T12:00:00Z\",\"modified\":\"2026-12-15T12:00:00Z\"}}",
            uuid::Uuid::new_v4(),
            serde_json::to_string(&crate::domain::MarkupKind::Stamp.default_style())
                .expect("style json")
        );
        let back: crate::domain::Markup = serde_json::from_str(&v083).expect("v0.8.3 markup");
        assert_eq!(back.custom_stamp.as_deref(), Some("CHECKED %DATE%"));
        // ...and now renders the creation date (AC8).
        assert_eq!(
            expand_stamp_date(
                back.custom_stamp.as_deref().expect("custom stamp"),
                back.created
            ),
            "CHECKED 2026-12-15"
        );
    }

    // =========================================================================
    // v0.8.6 P1: image stamp validation (spec R1, AC4)
    // =========================================================================

    #[test]
    fn validate_image_stamp_accepts_png() {
        // Minimal 1x1 PNG (valid, tiny).
        let png = base64::engine::general_purpose::STANDARD
            .decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==")
            .expect("valid base64");
        let (data_url, mime, w, h, name) =
            validate_image_stamp(&png, "image/png", "tiny.png").expect("valid png");
        assert_eq!(mime, "image/png");
        assert!(data_url.starts_with("data:image/png;base64,"));
        assert_eq!(w, 1);
        assert_eq!(h, 1);
        assert_eq!(name, "tiny.png");
    }

    #[test]
    fn validate_image_stamp_accepts_svg() {
        let svg = b"<svg width=\"100\" height=\"50\"></svg>";
        let (data_url, mime, w, h, name) =
            validate_image_stamp(svg, "image/svg+xml", "box.svg").expect("valid svg");
        assert_eq!(mime, "image/svg+xml");
        assert!(data_url.starts_with("data:image/svg+xml;base64,"));
        assert_eq!(w, 100);
        assert_eq!(h, 50);
        assert_eq!(name, "box.svg");
    }

    #[test]
    fn validate_image_stamp_rejects_empty() {
        assert_eq!(
            validate_image_stamp(b"", "image/png", "empty.png"),
            Err(ImageStampError::Empty)
        );
    }

    #[test]
    fn validate_image_stamp_rejects_too_large() {
        let large = vec![0u8; IMAGE_STAMP_MAX_BYTES + 1];
        assert_eq!(
            validate_image_stamp(&large, "image/png", "large.png"),
            Err(ImageStampError::TooLarge {
                len: IMAGE_STAMP_MAX_BYTES + 1
            })
        );
    }

    #[test]
    fn validate_image_stamp_rejects_unsupported_mime() {
        let png = base64::engine::general_purpose::STANDARD
            .decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==")
            .expect("valid base64");
        assert_eq!(
            validate_image_stamp(&png, "image/jpeg", "photo.jpg"),
            Err(ImageStampError::UnsupportedMime {
                mime: "image/jpeg".to_string()
            })
        );
    }

    #[test]
    fn image_stamp_preset_is_image() {
        let png = base64::engine::general_purpose::STANDARD
            .decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==")
            .expect("valid base64");
        let (data_url, mime, _, _, name) =
            validate_image_stamp(&png, "image/png", "tiny.png").expect("valid png");
        let preset = StampPreset::Image {
            data: data_url,
            mime,
            default_w: IMAGE_STAMP_DEFAULT_W,
            default_h: IMAGE_STAMP_DEFAULT_H,
            name,
        };
        assert!(preset.is_image());
        assert!(!StampPreset::Approved.is_image());
    }

    #[test]
    fn image_stamp_preset_accessors() {
        let png = base64::engine::general_purpose::STANDARD
            .decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==")
            .expect("valid base64");
        let (data_url, mime, _, _, name) =
            validate_image_stamp(&png, "image/png", "tiny.png").expect("valid png");
        let preset = StampPreset::Image {
            data: data_url.clone(),
            mime: mime.clone(),
            default_w: 150.0,
            default_h: 100.0,
            name: name.clone(),
        };
        assert_eq!(preset.image_data(), Some(data_url.as_str()));
        assert_eq!(preset.image_mime(), Some(mime.as_str()));
        assert_eq!(preset.image_default_w(), Some(150.0));
        assert_eq!(preset.image_default_h(), Some(100.0));
        assert_eq!(preset.image_name(), Some(name.as_str()));
        assert_eq!(preset.label(), name.as_str());
        assert_eq!(preset.glyph(), "");
        assert_eq!(preset.color(), CUSTOM_STAMP_COLOR);
    }
}
